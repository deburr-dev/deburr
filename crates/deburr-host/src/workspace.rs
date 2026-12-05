//! Linux read authority for a caller-selected workspace. `openat2` and a trusted procfs
//! fd view are required; there is no pathname-open fallback. A plan cannot authenticate
//! the checkout, freeze concurrent in-place writes, or attest the caller's mount namespace.
use crate::filesystem::{absolute, contents, regular_file, utf8};
use deburr_engine::WorkspaceRead;
use rustix::fs::{self as rfs, Mode, OFlags, ResolveFlags};
use std::{
    env,
    fs::{File, Metadata},
    io,
    os::{fd::AsFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
};

const CONFINED: ResolveFlags = ResolveFlags::BENEATH
    .union(ResolveFlags::NO_SYMLINKS)
    .union(ResolveFlags::NO_MAGICLINKS)
    .union(ResolveFlags::NO_XDEV);

fn pin(dir: impl AsFd, path: &Path, flags: OFlags, resolve: ResolveFlags) -> io::Result<File> {
    Ok(rfs::openat2(
        dir,
        path,
        OFlags::PATH | OFlags::CLOEXEC | flags,
        Mode::empty(),
        resolve,
    )?
    .into())
}

/// Open a caller-named plan, relative to the invocation, never a stream or device.
/// Stdin is a separate CLI capability, not a path through `/proc`.
pub fn open_plan_file(path: &str) -> Result<File, String> {
    pin(
        rfs::CWD,
        Path::new(path),
        OFlags::empty(),
        ResolveFlags::NO_MAGICLINKS,
    )
    .and_then(|p| regular_file(&p))
    .map_err(|e| format!("cannot open Gripsack plan file: {e}"))
}

fn identity(meta: &Metadata) -> (u64, u64) {
    (meta.dev(), meta.ino())
}

// The 1.0 producer's `gripsack_engine::state::location`: only an absolute override
// counts; its default is the conventional XDG data path, not an XDG_DATA_HOME override.
fn state_location() -> Result<PathBuf, String> {
    let absolute_var = |key| {
        env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    absolute_var("GRIPSACK_HOME")
        .or_else(|| absolute_var("HOME").map(|home| home.join(".local/share/gripsack")))
        .ok_or_else(|| {
            "cannot identify Gripsack state: need an absolute GRIPSACK_HOME or HOME".into()
        })
}

struct State {
    path: PathBuf,
    // Retain the descriptor, not just its number or inode: an unlinked inode can be recycled.
    dir: Option<File>,
}

fn state_dir(path: &Path) -> io::Result<Option<File>> {
    match pin(
        rfs::CWD,
        path,
        OFlags::DIRECTORY,
        ResolveFlags::NO_MAGICLINKS,
    ) {
        Ok(f) => Ok(Some(f)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl State {
    fn open(path: PathBuf) -> io::Result<Self> {
        let dir = state_dir(&path)?;
        Ok(Self { path, dir })
    }

    fn unchanged(&self) -> io::Result<()> {
        let now = state_dir(&self.path)?;
        match (&self.dir, now) {
            (None, None) => Ok(()),
            (Some(pin), Some(dir)) if identity(&dir.metadata()?) == identity(&pin.metadata()?) => {
                Ok(())
            }
            _ => Err(io::Error::other("Gripsack state directory changed")),
        }
    }

    // Follow actual directory handles upwards, including the parents of a workspace
    // selected through a symlink. No opened parent is ever used to read source bytes.
    fn exclude_ancestors(&self, start: &File) -> io::Result<()> {
        let Some(state) = &self.dir else {
            return Ok(());
        };
        let state_id = identity(&state.metadata()?);
        let mut dir = start;
        let mut id = identity(&dir.metadata()?);
        let mut next;
        loop {
            if id == state_id {
                return Err(io::Error::other("workspace input is inside Gripsack state"));
            }
            next = pin(
                dir,
                Path::new(".."),
                OFlags::DIRECTORY,
                ResolveFlags::NO_SYMLINKS,
            )?;
            let parent_id = identity(&next.metadata()?);
            if parent_id == id {
                return Ok(());
            }
            dir = &next;
            id = parent_id;
        }
    }
}

pub struct Workspace {
    root: File,
    label: PathBuf,
    state: State,
}

// Keep the user's logical symlink spelling, but normalize a real `..` according to
// filesystem semantics. This name is for reports only, never for opening source bytes.
fn label(root: &Path) -> Result<PathBuf, String> {
    let project =
        env::current_dir().map_err(|e| format!("cannot identify invocation directory: {e}"))?;
    let full = absolute(&project, root)?;
    if root.is_absolute() {
        return Ok(full);
    }
    let mut relative = PathBuf::new();
    for ancestor in project.ancestors() {
        if let Ok(suffix) = full.strip_prefix(ancestor) {
            relative.push(suffix);
            return Ok(relative);
        }
        relative.push("..");
    }
    Err("cannot express workspace relative to invocation directory".into())
}

fn source_path(source: &str) -> Result<&Path, String> {
    if source.contains('\0')
        || source
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
    {
        return Err("invalid workspace-relative source path".into());
    }
    Ok(Path::new(source))
}

impl Workspace {
    pub fn open(root: &str) -> Result<Self, String> {
        Self::open_with_state(Path::new(root), state_location()?)
    }

    fn open_with_state(root: &Path, state: PathBuf) -> Result<Self, String> {
        let root_file = pin(
            rfs::CWD,
            root,
            OFlags::DIRECTORY,
            ResolveFlags::NO_MAGICLINKS,
        )
        .map_err(|e| format!("cannot open workspace directory: {e}"))?;
        let state =
            State::open(state).map_err(|e| format!("cannot identify Gripsack state: {e}"))?;
        state
            .exclude_ancestors(&root_file)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            root: root_file,
            label: label(root)?,
            state,
        })
    }

    fn identify(&self, source: &Path) -> io::Result<File> {
        self.state.unchanged()?;
        let Some(state) = &self.state.dir else {
            return pin(&self.root, source, OFlags::empty(), CONFINED);
        };
        self.state.exclude_ancestors(&self.root)?;
        let state_id = identity(&state.metadata()?);
        let mut parts = source.iter();
        let leaf = parts
            .next_back()
            .ok_or_else(|| io::Error::other("missing source name"))?;
        let mut dir = &self.root;
        let mut next;
        for part in parts {
            next = pin(dir, Path::new(part), OFlags::DIRECTORY, CONFINED)?;
            if identity(&next.metadata()?) == state_id {
                return Err(io::Error::other("workspace input is inside Gripsack state"));
            }
            dir = &next;
        }
        pin(dir, Path::new(leaf), OFlags::empty(), CONFINED)
    }

    fn checked_bytes(&self, source: &Path, selected: &File) -> io::Result<Vec<u8>> {
        // Do one whole-path, beneath-root lookup as well: a parent from a component
        // walk could have been renamed outside the root. Never reopen the source by name
        // for data, even after this check: it could be swapped for a device or FIFO.
        let current = pin(&self.root, source, OFlags::empty(), CONFINED)?;
        let meta = current.metadata()?;
        if !meta.is_file() {
            return Err(io::Error::other("not a regular file"));
        }
        if meta.nlink() != 1 {
            return Err(io::Error::other(
                "workspace source is unlinked or has hard-link aliases",
            ));
        }
        if identity(&selected.metadata()?) != identity(&meta) {
            return Err(io::Error::other(
                "workspace source changed during identification",
            ));
        }
        self.state.unchanged()?;
        contents(&regular_file(selected)?)
    }
}

impl WorkspaceRead for Workspace {
    fn display(&self, source: &str) -> Result<String, String> {
        utf8(&self.label.join(source_path(source)?)).map(str::to_owned)
    }

    fn read_source(&self, source: &str) -> Result<Vec<u8>, String> {
        let path = source_path(source)?;
        self.identify(path)
            .and_then(|selected| self.checked_bytes(path, &selected))
            .map_err(|e| format!("cannot read workspace source {source:?}: {e}"))
    }
}

#[cfg(test)]
mod tests;
