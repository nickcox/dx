#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

pub use tempfile::TempDir;

pub fn temp_dir(label: &str) -> TempDir {
    temp_dir_in(label, &std::env::temp_dir())
}

/// Unix PATH cannot represent a directory containing a colon.
pub fn path_temp_dir(label: &str) -> TempDir {
    let tmp = std::env::temp_dir();
    if tmp.is_absolute() && std::env::join_paths([&tmp]).is_ok() {
        temp_dir_in(label, &tmp)
    } else {
        temp_dir_in(label, dx_bin().parent().unwrap())
    }
}

fn temp_dir_in(label: &str, parent: &Path) -> TempDir {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    builder
        .prefix(&format!("dx-it-{label}-"))
        .tempdir_in(parent)
        .expect("create temporary directory")
}

/// Shells need the built dx and the host's shell tools.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut child = fixture_command(program);
    let binary = dx_bin();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let paths =
        std::iter::once(binary.parent().unwrap().to_owned()).chain(std::env::split_paths(&path));
    child.env("PATH", std::env::join_paths(paths).expect("join PATH"));
    child
}

// Stateful tests must supply their own paths if a thread runs several tests.
fn fixture_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    thread_local! {
        static FIXTURE: TempDir = {
            let dir = temp_dir("child");
            std::fs::write(dir.path().join("config.toml"), "").unwrap();
            std::fs::create_dir(dir.path().join("cwd")).unwrap();
            dir
        };
    }
    let mut child = Command::new(program);
    for (key, _) in std::env::vars_os() {
        let key_bytes = key.as_encoded_bytes();
        if key_bytes.starts_with(b"DX_")
            || (cfg!(windows)
                && key_bytes
                    .get(..3)
                    .is_some_and(|s| s.eq_ignore_ascii_case(b"DX_")))
        {
            child.env_remove(key);
        }
    }
    FIXTURE.with(|dir| {
        let root = dir.path();
        child
            .current_dir(root.join("cwd"))
            .env_remove("CDPATH")
            .env("HOME", root)
            .env("USERPROFILE", root)
            .env("XDG_RUNTIME_DIR", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_CACHE_HOME", root.join("cache"))
            .env("DX_CONFIG", root.join("config.toml"))
            .env("_ZO_DATA_DIR", root.join("zoxide"))
            .env_remove("BASH_ENV");
    });
    child
}

pub fn dx() -> Command {
    thread_local! {
        static BIN: TempDir = path_temp_dir("bin");
    }
    let mut child = fixture_command(dx_bin());
    BIN.with(|bin| {
        child.env(
            "PATH",
            std::env::join_paths([bin.path()]).expect("fixture PATH"),
        );
    });
    child
}

pub fn assert_same_path(actual: impl AsRef<Path>, expected: impl AsRef<Path>) {
    assert_eq!(canonical(actual.as_ref()), canonical(expected.as_ref()));
}

pub fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path)
        .unwrap_or_else(|source| panic!("canonicalize {}: {source}", path.display()))
}

/// The binary under test. `dx()` builds a `Command`; this is for callers that
/// need the path itself.
pub fn dx_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_dx"))
}

pub fn create_private_dir(path: &Path) {
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .recursive(true)
        .create(path)
        .expect("create private directory");
}

/// Writes a session file the way `dx stack` would, for tests that need a stack
/// in place before invoking the binary.
pub fn write_session(runtime: &Path, session: &str, state: &dx::internal::SessionStack) {
    let file = create_session_file(runtime, session);
    serde_json::to_writer(file, state).expect("write session");
}

pub fn create_session_file(runtime: &Path, session: &str) -> std::fs::File {
    let dir = runtime.join("dx-sessions");
    create_private_dir(&dir);
    let mut options = std::fs::File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .write(true)
        .create(true)
        .truncate(true)
        .open(dir.join(format!("{session}.json")))
        .expect("open session")
}

pub fn optional_tool_available(command: &str) -> bool {
    if tool_available(command) {
        return true;
    }

    let diagnostic =
        format!("{command} is required for this external-shell test but is unavailable");
    if std::env::var_os("CI").is_some() || std::env::var_os("DX_REQUIRE_EXTERNAL_TOOLS").is_some() {
        panic!("{diagnostic}");
    }

    eprintln!("skipping external-shell test: {diagnostic}");
    false
}

pub fn tool_available(tool: &str) -> bool {
    command(tool)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

#[cfg(unix)]
pub struct PermissionGuard {
    path: PathBuf,
    original: std::fs::Permissions,
}

#[cfg(unix)]
impl PermissionGuard {
    pub fn new(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let original = std::fs::metadata(&path)
            .unwrap_or_else(|source| panic!("read permissions for {}: {source}", path.display()))
            .permissions();
        Self { path, original }
    }
}

#[cfg(unix)]
impl Drop for PermissionGuard {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.path, self.original.clone());
    }
}
