use deburr_engine::{FsRead, Layout};
use rustix::fs::{self as rfs, AtFlags, Dir, FileType, Mode, OFlags, ResolveFlags};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    io::{self, Read},
    os::fd::AsRawFd,
    path::{Component, Path, PathBuf},
};

pub struct Filesystem {
    project: PathBuf,
    // Keep descriptors to the submitted roots: reads must not re-resolve an ancestor by name.
    roots: RefCell<BTreeMap<PathBuf, Root>>,
}

enum Root {
    Directory(File),
    File(File),
}

pub(super) fn utf8(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| "input path is not valid UTF-8".into())
}

fn failure(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}

// Preserve logical symlink names for matching. A real `..`, however, follows the preceding
// component on the filesystem; blindly removing that component would change the user's path.
pub(super) fn absolute(project: &Path, path: &Path) -> Result<PathBuf, String> {
    let joined = project.join(path);
    let mut out = PathBuf::new();
    for part in joined.components() {
        if part == Component::ParentDir {
            out = fs::canonicalize(out.join("..")).map_err(|e| failure(&joined, e))?;
        } else {
            out.push(part.as_os_str());
        }
    }
    Ok(out)
}

impl Filesystem {
    pub fn new() -> Result<Self, String> {
        let project =
            env::current_dir().map_err(|e| format!("cannot identify invocation directory: {e}"))?;
        utf8(&project)?;
        Ok(Self {
            project,
            roots: RefCell::default(),
        })
    }

    pub fn layout(&self, home_override: Option<&str>) -> Result<Layout, String> {
        let home = match home_override {
            Some(dir) => PathBuf::from(dir),
            None => env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .ok_or("live layout needs an absolute HOME")?,
        };
        let home = absolute(&self.project, &home)?;
        let config = if home_override.is_none() {
            env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        } else {
            None
        }
        .unwrap_or_else(|| home.join(".config"));
        let config = absolute(&self.project, &config)?;
        Ok(Layout {
            project: utf8(&self.project)?.into(),
            home: utf8(&home)?.into(),
            config: utf8(&config)?.into(),
        })
    }

    fn display(&self, path: &Path) -> Result<String, String> {
        utf8(path.strip_prefix(&self.project).unwrap_or(path)).map(str::to_owned)
    }
}

const WITHIN: ResolveFlags = ResolveFlags::BENEATH.union(ResolveFlags::NO_MAGICLINKS);

// Reopen only a pinned regular inode. A rename or symlink replacement cannot swap in a FIFO,
// terminal or device between classification and open. /proc/self/fd is Linux's own fd view.
pub(super) fn regular_file(pin: &File) -> io::Result<File> {
    if !pin.metadata()?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    File::open(format!("/proc/self/fd/{}", pin.as_raw_fd()))
}

fn descendants(
    host: &Filesystem,
    base: &Path,
    root: &File,
    paths: &mut BTreeSet<String>,
) -> Result<(), String> {
    let mut pending = vec![PathBuf::from(".")];
    while let Some(relative) = pending.pop() {
        let logical = base.join(&relative);
        let dir = rfs::openat2(
            root,
            &relative,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
            WITHIN | ResolveFlags::NO_SYMLINKS,
        )
        .map_err(|e| failure(&logical, e))?;
        let entries = Dir::read_from(&dir).map_err(|e| failure(&logical, e))?;
        for item in entries {
            let item = item.map_err(|e| failure(&logical, e))?;
            let name = item
                .file_name()
                .to_str()
                .map_err(|e| format!("input path is not valid UTF-8: {e}"))?;
            if matches!(name, "." | "..") {
                continue;
            }
            let child = if relative == Path::new(".") {
                PathBuf::from(name)
            } else {
                relative.join(name)
            };
            let ty = match item.file_type() {
                FileType::Unknown => FileType::from_raw_mode(
                    rfs::statat(&dir, item.file_name(), AtFlags::SYMLINK_NOFOLLOW)
                        .map_err(|e| failure(&base.join(&child), e))?
                        .st_mode,
                ),
                ty => ty,
            };
            if ty == FileType::Directory {
                pending.push(child);
            } else if ty != FileType::Symlink
                || rfs::openat2(
                    root,
                    &child,
                    OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
                    Mode::empty(),
                    WITHIN,
                )
                .is_err()
            {
                // Do not recurse into or count directory links. Leave other links as
                // candidates; a matched link that does not securely resolve is an error.
                paths.insert(host.display(&base.join(child))?);
            }
        }
    }
    Ok(())
}

impl FsRead for Filesystem {
    fn discover(&self, requested: &[String]) -> Result<Vec<String>, String> {
        let mut roots = BTreeMap::new();
        let mut paths = BTreeSet::new();
        for request in requested {
            // Open the user's spelling before deduplication. Normalizing `file/` or `file/.`
            // first would discard Linux's directory requirement and report a false clean run.
            let raw = self.project.join(request);
            let pin: File = rfs::open(&raw, OFlags::PATH | OFlags::CLOEXEC, Mode::empty())
                .map_err(|e| failure(&raw, e))?
                .into();
            let input = absolute(&self.project, &raw)?;
            if roots.contains_key(&input) {
                continue;
            }
            let meta = pin.metadata().map_err(|e| failure(&input, e))?;
            let root = if meta.is_dir() {
                descendants(self, &input, &pin, &mut paths)?;
                Root::Directory(pin)
            } else {
                // An explicitly requested file must be readable even if no pack matches it.
                let f = regular_file(&pin).map_err(|e| failure(&input, e))?;
                paths.insert(self.display(&input)?);
                Root::File(f)
            };
            roots.insert(input, root);
        }
        self.roots.replace(roots);
        Ok(paths.into_iter().collect())
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let input = self.project.join(path);
        let roots = self.roots.borrow();
        for ancestor in input.ancestors() {
            let Some(root) = roots.get(ancestor) else {
                continue;
            };
            let file = match root {
                Root::File(f) if input == ancestor => f,
                Root::File(_) => continue,
                Root::Directory(dir) => {
                    let rel = input
                        .strip_prefix(ancestor)
                        .map_err(|e| format!("DBR-I001: path outside submitted root: {e}"))?;
                    let pin: File = rfs::openat2(
                        dir,
                        rel,
                        OFlags::PATH | OFlags::CLOEXEC,
                        Mode::empty(),
                        WITHIN,
                    )
                    .map_err(|e| failure(&input, e))?
                    .into();
                    &regular_file(&pin).map_err(|e| failure(&input, e))?
                }
            };
            return contents(file).map_err(|e| failure(&input, e));
        }
        Err("DBR-I001: read outside submitted paths".into())
    }
}

pub(super) fn contents(mut file: &File) -> io::Result<Vec<u8>> {
    use std::io::Seek;
    file.rewind()?;
    let max = u64::from(u32::MAX);
    if file.metadata()?.len() > max {
        return Err(io::Error::other("input exceeds 32-bit byte spans"));
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if u32::try_from(bytes.len()).is_err() {
        return Err(io::Error::other("input exceeds 32-bit byte spans"));
    }
    Ok(bytes)
}
