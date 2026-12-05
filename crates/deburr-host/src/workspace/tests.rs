use super::*;
use std::{
    fs,
    io::Read,
    os::unix::fs::symlink,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Tree(PathBuf);

impl Tree {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = env::temp_dir().join(format!(
                "deburr-workspace-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
    fn open(&self) -> Workspace {
        Workspace::open_with_state(&self.0, self.0.join("state")).unwrap()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn selected_root_symlink_pins_one_workspace_and_keeps_its_logical_name() {
    let tree = Tree::new();
    let real = tree.0.join("real");
    let other = tree.0.join("other");
    let alias = tree.0.join("alias");
    for (dir, data) in [(&real, "selected"), (&other, "replacement")] {
        fs::create_dir(dir).unwrap();
        fs::write(dir.join("config"), data).unwrap();
    }
    symlink(&real, &alias).unwrap();
    let workspace = Workspace::open_with_state(&alias, tree.0.join("state")).unwrap();
    fs::remove_file(&alias).unwrap();
    symlink(&other, &alias).unwrap();
    assert_eq!(
        workspace.display("config").unwrap(),
        alias.join("config").to_str().unwrap()
    );
    assert_eq!(workspace.read_source("config").unwrap(), b"selected");
    let relative = Workspace::open_with_state(Path::new("./."), tree.0.join("state")).unwrap();
    assert_eq!(relative.display("conf/x").unwrap(), "conf/x");
}

#[test]
fn missing_files_symlink_components_and_special_files_are_not_workspace_inputs() {
    let tree = Tree::new();
    let dir = tree.0.join("dir");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("config"), "config").unwrap();
    symlink("dir", tree.0.join("linkdir")).unwrap();
    symlink("dir/config", tree.0.join("linkfile")).unwrap();
    rfs::mkfifoat(rfs::CWD, tree.0.join("pipe"), Mode::RUSR).unwrap();
    let workspace = tree.open();
    for path in [
        "missing",
        "linkdir/config",
        "linkfile",
        "dir",
        "pipe",
        "dir/../dir/config",
        "/etc/passwd",
        "dir//config",
        "dir/./config",
    ] {
        assert!(workspace.read_source(path).is_err(), "{path}");
    }
}

#[test]
fn substitution_after_identification_cannot_supply_replacement_bytes() {
    let tree = Tree::new();
    let source = tree.0.join("source");
    fs::write(&source, b"original").unwrap();
    let workspace = tree.open();
    let path = Path::new("source");
    let selected = workspace.identify(path).unwrap();
    fs::rename(&source, tree.0.join("original")).unwrap();
    fs::write(&source, b"replacement").unwrap();
    assert!(workspace.checked_bytes(path, &selected).is_err());
    fs::remove_file(&source).unwrap();
    symlink("original", &source).unwrap();
    assert!(workspace.checked_bytes(path, &selected).is_err());
}

#[test]
fn state_is_an_identity_boundary_even_for_workspace_and_state_aliases() {
    let tree = Tree::new();
    let state = tree.0.join("actual");
    let state_alias = tree.0.join("state-alias");
    let root_alias = tree.0.join("root-alias");
    fs::create_dir_all(state.join("store")).unwrap();
    fs::write(state.join("store/object"), "not config").unwrap();
    symlink(&state, &state_alias).unwrap();
    symlink(state.join("store"), &root_alias).unwrap();
    assert!(Workspace::open_with_state(&root_alias, state_alias.clone()).is_err());
    let workspace = Workspace::open_with_state(&tree.0, state_alias.clone()).unwrap();
    assert!(workspace.read_source("actual/store/object").is_err());
    fs::hard_link(state.join("store/object"), tree.0.join("outside-name")).unwrap();
    assert!(workspace.read_source("outside-name").is_err());
    // If the caller's configured link changes, neither the new nor old tree is a fallback.
    fs::create_dir(tree.0.join("replacement")).unwrap();
    fs::write(tree.0.join("replacement/path"), "new state").unwrap();
    fs::remove_file(&state_alias).unwrap();
    symlink("replacement", state_alias).unwrap();
    assert!(workspace.read_source("replacement/path").is_err());
}

#[test]
fn state_absent_at_open_cannot_appear_as_a_source_later() {
    let tree = Tree::new();
    let workspace = tree.open();
    fs::create_dir(tree.0.join("state")).unwrap();
    fs::write(tree.0.join("state/value"), "new state").unwrap();
    assert!(workspace.read_source("state/value").is_err());
}

#[test]
fn named_plan_is_a_regular_file_not_a_stream_or_device() {
    let tree = Tree::new();
    let input = tree.0.join("plan");
    fs::write(&input, b"plan bytes").unwrap();
    let mut plan = open_plan_file(input.to_str().unwrap()).unwrap();
    fs::rename(&input, tree.0.join("old")).unwrap();
    rfs::mkfifoat(rfs::CWD, &input, Mode::RUSR).unwrap();
    let mut bytes = Vec::new();
    plan.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"plan bytes");
    assert!(open_plan_file(input.to_str().unwrap()).is_err());
    assert!(open_plan_file("/dev/null").is_err());
}

#[test]
fn a_matched_source_cannot_cross_the_procfs_mount() {
    let tree = Tree::new();
    let workspace = Workspace::open_with_state(Path::new("/"), tree.0.join("state")).unwrap();
    assert!(workspace.read_source("proc/version").is_err());
}
