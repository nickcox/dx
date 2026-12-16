//! Writer locks for files that are replaced by rename. Never unlink the sibling:
//! another writer may already have opened it and be waiting on that inode.
use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

#[cfg(unix)]
pub(crate) type Guard = nix::fcntl::Flock<File>;
#[cfg(windows)]
pub(crate) type Guard = File;

pub(crate) fn acquire(path: &Path, timeout: Duration) -> io::Result<Guard> {
    acquire_with(OpenOptions::new(), path, timeout)
}

pub(crate) fn acquire_private(path: &Path, timeout: Duration) -> io::Result<Guard> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(nix::libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT);
    }
    acquire_with(options, path, timeout)
}

fn acquire_with(mut options: OpenOptions, path: &Path, timeout: Duration) -> io::Result<Guard> {
    let start = Instant::now();
    options.create(true).truncate(false).read(true).write(true);
    loop {
        match try_lock(&mut options, path) {
            Ok(guard) => return Ok(guard),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
            Err(e) => return Err(e),
        }
        let remaining = timeout.saturating_sub(start.elapsed());
        if !remaining.is_zero() {
            std::thread::sleep(remaining.min(Duration::from_millis(10)));
        }
        // A suspended writer may resume long after its requested sleep.
        // Only the initial attempt is unconditional, even with zero timeout.
        if start.elapsed() >= timeout {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "timed out waiting for another writer",
            ));
        }
    }
}

#[cfg(unix)]
fn try_lock(options: &mut OpenOptions, path: &Path) -> io::Result<Guard> {
    use nix::fcntl::{Flock, FlockArg};
    Flock::lock(options.open(path)?, FlockArg::LockExclusiveNonblock)
        .map_err(|(_, error)| error.into())
}

#[cfg(windows)]
fn try_lock(options: &mut OpenOptions, path: &Path) -> io::Result<Guard> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION;
    match options.share_mode(0).open(path) {
        Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) => {
            Err(io::ErrorKind::WouldBlock.into())
        }
        result => result,
    }
}
