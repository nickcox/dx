use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt};

/// Returns a candidate only. An empty path means no local profile is available.
/// Storage operations check the directory before accessing its contents.
pub fn session_directory() -> PathBuf {
    if let Some(runtime) = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
        && runtime.is_absolute()
    {
        return runtime.join("dx-sessions");
    }
    #[cfg(unix)]
    {
        env::temp_dir().join(format!("dx-sessions-{}", nix::unistd::geteuid()))
    }
    #[cfg(windows)]
    {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|base| base.is_absolute())
            .map(|base| base.join("dx-sessions-local"))
            .unwrap_or_default()
    }
}

fn unsafe_path() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "unsafe or unavailable session location",
    )
}

// Public storage functions also accept a previously resolved path. Check the
// reserved fallback name even if the process environment has since changed.
fn is_fallback(dir: &Path) -> bool {
    let Some(name) = dir.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    #[cfg(unix)]
    {
        name.strip_prefix("dx-sessions-")
            .is_some_and(|id| id.parse::<u32>().is_ok())
    }
    #[cfg(windows)]
    name.eq_ignore_ascii_case("dx-sessions-local")
}

#[cfg(unix)]
fn check_parent(parent: &Path, fallback: bool) -> io::Result<()> {
    let uid = nix::unistd::geteuid().as_raw();
    let mut path = PathBuf::new();
    for part in parent.components() {
        path.push(part);
        let mut meta = path.symlink_metadata()?;
        // macOS provides /var and /tmp as root-owned links.
        if meta.is_symlink() && meta.uid() == 0 && matches!(path.to_str(), Some("/var" | "/tmp")) {
            meta = path.metadata()?;
        }
        if path == parent && !fallback && (meta.uid() != uid || meta.mode() & 0o022 != 0) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "XDG_RUNTIME_DIR must belong to the effective user and not be writable by group or others",
            ));
        }
        if !meta.is_dir()
            || (meta.uid() != uid && meta.uid() != 0)
            || (meta.mode() & 0o022 != 0 && meta.mode() & 0o1000 == 0)
        {
            return Err(unsafe_path());
        }
    }
    Ok(())
}

#[cfg(windows)]
fn check_parent(parent: &Path, _fallback: bool) -> io::Result<()> {
    let mut path = PathBuf::new();
    for part in parent.components() {
        path.push(part);
        if path.is_absolute() {
            let meta = path.symlink_metadata()?;
            if !meta.is_dir() || is_link(&meta) {
                return Err(unsafe_path());
            }
        }
    }
    Ok(())
}

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(unix)]
    meta.is_symlink()
}

pub(super) fn check(dir: &Path, create: bool) -> io::Result<()> {
    if dir.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "no session directory available; set an absolute XDG_RUNTIME_DIR or LOCALAPPDATA",
        ));
    }
    let fallback = is_fallback(dir);
    let managed = fallback || dir.ends_with("dx-sessions");
    if managed {
        if !dir.is_absolute()
            || dir
                .components()
                .any(|part| part == std::path::Component::ParentDir)
        {
            return Err(unsafe_path());
        }
        check_parent(dir.parent().ok_or_else(unsafe_path)?, fallback)?;
    }
    if create {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(!managed);
        #[cfg(unix)]
        builder.mode(0o700);
        if let Err(err) = builder.create(dir)
            && err.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(err);
        }
    }
    let meta = dir.symlink_metadata()?;
    if !meta.is_dir() || is_link(&meta) {
        return Err(unsafe_path());
    }
    #[cfg(unix)]
    if managed
        && (meta.uid() != nix::unistd::geteuid().as_raw()
            || meta.mode() & 0o022 != 0
            || (fallback && meta.mode() & 0o777 != 0o700))
    {
        return Err(unsafe_path());
    }
    Ok(())
}

pub(super) fn check_file(path: &Path) -> io::Result<fs::Metadata> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || is_link(&meta) {
        return Err(unsafe_path());
    }
    #[cfg(unix)]
    if meta.uid() != nix::unistd::geteuid().as_raw()
        || meta.nlink() != 1
        || meta.mode() & 0o022 != 0
        || (path.parent().is_some_and(is_fallback) && meta.mode() & 0o077 != 0)
    {
        return Err(unsafe_path());
    }
    Ok(meta)
}
