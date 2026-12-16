//! Reading and writing per-session stack files, and pruning stale ones.

mod directory;
pub use directory::session_directory;
use std::fs;
use std::fs::DirEntry;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use thiserror::Error;

use super::SessionStack;
use crate::common;

pub const DEFAULT_STALE_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

const CLEANUP_INTERVAL: Duration = Duration::from_secs(60 * 60);
const CLEANUP_MARKER: &str = ".last-cleanup";

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("invalid session id: {0}")]
    InvalidSessionId(String),
    #[error("failed to create session directory {path}: {source}")]
    CreateSessionDir { path: String, source: io::Error },
    #[error("failed to lock session file {path}: {source}")]
    LockSession { path: String, source: io::Error },
    #[error("failed to read session file {path}: {source}")]
    ReadSession { path: String, source: io::Error },
    #[error("failed to write session file {path}: {source}")]
    WriteSession { path: String, source: io::Error },
    #[error("failed to replace session file {to} from {from}: {source}")]
    ReplaceSession {
        from: String,
        to: String,
        source: io::Error,
    },
    #[error("failed to serialize session json: {0}")]
    SerializeSession(serde_json::Error),
    #[error("failed to parse session file {path}: {source}")]
    ParseSession {
        path: String,
        source: serde_json::Error,
    },
    #[error("invalid session data in {path}: {source}")]
    InvalidSession {
        path: String,
        source: super::StackError,
    },
}

fn ensure_dir(dir: &Path) -> Result<(), StorageError> {
    directory::check(dir, true).map_err(|source| StorageError::CreateSessionDir {
        path: dir.display().to_string(),
        source,
    })
}

pub fn read_session(dir: &Path, session_id: &str) -> Result<SessionStack, StorageError> {
    let path = session_file_path(dir, session_id)?;
    if let Err(source) = directory::check(dir, false) {
        if source.kind() == io::ErrorKind::NotFound {
            return Ok(SessionStack::default());
        }
        return Err(StorageError::ReadSession {
            path: dir.display().to_string(),
            source,
        });
    }
    if let Err(source) = directory::check_file(&path)
        && source.kind() != io::ErrorKind::NotFound
    {
        return Err(StorageError::ReadSession {
            path: path.display().to_string(),
            source,
        });
    }
    read_session_file(&path)
}

/// Sweeps at most once per process and once per [`CLEANUP_INTERVAL`] across
/// them; `dx stack push` runs on every prompt.
fn maybe_cleanup_stale(dir: &Path, target: &Path) {
    static SWEPT: AtomicBool = AtomicBool::new(false);
    if SWEPT.swap(true, Ordering::Relaxed) {
        return;
    }
    if !cleanup_is_due(dir) {
        return;
    }
    cleanup_except(dir, DEFAULT_STALE_TTL, Some(target));
}

/// Touches the marker before sweeping so concurrent shells do not all sweep.
fn cleanup_is_due(dir: &Path) -> bool {
    let marker = dir.join(CLEANUP_MARKER);
    match directory::check_file(&marker).and_then(|meta| meta.modified()) {
        Ok(modified) if modified.elapsed().is_ok_and(|age| age < CLEANUP_INTERVAL) => return false,
        Err(err) if err.kind() != io::ErrorKind::NotFound => return false,
        _ => {}
    }
    let _ = common::write_private_atomic(&marker, b"");
    true
}

fn read_session_file(path: &Path) -> Result<SessionStack, StorageError> {
    let path_text = path.display().to_string();

    let raw = match fs::read_to_string(path) {
        Ok(value) => value,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(SessionStack::default()),
        Err(source) => {
            return Err(StorageError::ReadSession {
                path: path_text,
                source,
            });
        }
    };

    let stack = serde_json::from_str::<SessionStack>(&raw).map_err(|source| {
        StorageError::ParseSession {
            path: path_text.clone(),
            source,
        }
    })?;
    stack
        .validate()
        .map_err(|source| StorageError::InvalidSession {
            path: path_text,
            source,
        })?;
    Ok(stack)
}

// Stable across processes and releases. Fold case for case-insensitive filesystems.
// Never remove a lock file: a waiter may already have it open.
fn lock_session(target: &Path, timeout: Duration) -> io::Result<common::lock::Guard> {
    let id = target.file_stem().unwrap().to_str().unwrap();
    let slot = id.bytes().fold(0u8, |hash, byte| {
        hash.wrapping_mul(31)
            .wrapping_add(byte.to_ascii_lowercase())
    });
    let sibling = target.with_file_name(format!(".session-{slot:02x}.lock"));
    check_optional_file(&sibling)?;
    common::lock::acquire_private(&sibling, timeout)
}

fn check_optional_file(path: &Path) -> io::Result<()> {
    match directory::check_file(path) {
        Ok(_) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

fn begin_write(dir: &Path, target: &Path) -> Result<common::lock::Guard, StorageError> {
    ensure_dir(dir)?;
    check_optional_file(target).map_err(|source| StorageError::WriteSession {
        path: target.display().to_string(),
        source,
    })?;
    // Cleanup takes one lock at a time, before this writer owns any lock.
    maybe_cleanup_stale(dir, target);
    lock_session(target, Duration::from_secs(2)).map_err(|source| StorageError::LockSession {
        path: target.display().to_string(),
        source,
    })
}

pub(crate) fn update_session<T, E: From<StorageError>>(
    dir: &Path,
    session_id: &str,
    change: impl FnOnce(&mut SessionStack) -> Result<T, E>,
) -> Result<T, E> {
    let target = session_file_path(dir, session_id)?;
    let _guard = begin_write(dir, &target)?;
    let mut stack = read_session(dir, session_id)?;
    let result = change(&mut stack)?;
    validate_snapshot(&target, &stack)?;
    replace_session(&target, &stack)?;
    Ok(result)
}

/// Validate before touching storage, then replace the entire snapshot under lock.
/// A separate `read_session` call is not part of this operation.
pub fn write_session(
    dir: &Path,
    session_id: &str,
    stack: &SessionStack,
) -> Result<(), StorageError> {
    let target = session_file_path(dir, session_id)?;
    validate_snapshot(&target, stack)?;
    let _guard = begin_write(dir, &target)?;
    replace_session(&target, stack)
}

fn validate_snapshot(target: &Path, stack: &SessionStack) -> Result<(), StorageError> {
    stack
        .validate()
        .map_err(|source| StorageError::InvalidSession {
            path: target.display().to_string(),
            source,
        })
}

fn replace_session(target: &Path, stack: &SessionStack) -> Result<(), StorageError> {
    check_optional_file(target).map_err(|source| StorageError::WriteSession {
        path: target.display().to_string(),
        source,
    })?;

    let payload = serde_json::to_vec(stack).map_err(StorageError::SerializeSession)?;

    common::write_private_atomic(target, &payload).map_err(|err| {
        common::map_atomic_write_error(
            err,
            |source| StorageError::WriteSession {
                path: target.display().to_string(),
                source,
            },
            |source| StorageError::ReplaceSession {
                from: target.display().to_string(),
                to: target.display().to_string(),
                source,
            },
        )
    })
}

pub fn cleanup_stale(dir: &Path, ttl: Duration) {
    cleanup_except(dir, ttl, None);
}

fn cleanup_except(dir: &Path, ttl: Duration, target: Option<&Path>) {
    if directory::check(dir, false).is_err() {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(value) => value,
        Err(_) => return,
    };

    let now = SystemTime::now();
    for path in stale_session_paths(entries, now, ttl) {
        // The shell may have just previewed this history. Session names are
        // ASCII and may refer to the same file despite different casing.
        if target.is_some_and(|target| {
            path.file_name()
                .unwrap()
                .eq_ignore_ascii_case(target.file_name().unwrap())
        }) {
            continue;
        }
        remove_if_stale(&path, ttl);
    }
}

fn remove_if_stale(path: &Path, ttl: Duration) {
    let Ok(_guard) = lock_session(path, Duration::ZERO) else {
        return;
    };
    if is_stale(path, SystemTime::now(), ttl) {
        let _ = fs::remove_file(path);
    }
}

fn stale_session_paths(entries: fs::ReadDir, now: SystemTime, ttl: Duration) -> Vec<PathBuf> {
    let mut stale = Vec::new();

    for entry in entries.flatten() {
        if let Some(path) = stale_session_path(entry, now, ttl) {
            stale.push(path);
        }
    }

    stale
}

fn stale_session_path(entry: DirEntry, now: SystemTime, ttl: Duration) -> Option<PathBuf> {
    let path = entry.path();
    if !is_session_file(&path) {
        return None;
    }

    is_stale(&path, now, ttl).then_some(path)
}

fn is_stale(path: &Path, now: SystemTime, ttl: Duration) -> bool {
    directory::check_file(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| now.duration_since(modified).ok())
        .is_some_and(|age| age > ttl)
}

fn session_file_path(dir: &Path, session_id: &str) -> Result<PathBuf, StorageError> {
    if !is_valid_session_id(session_id) {
        return Err(StorageError::InvalidSessionId(session_id.to_string()));
    }
    Ok(dir.join(format!("{session_id}.json")))
}

fn is_session_file(path: &Path) -> bool {
    if path.extension().and_then(|value| value.to_str()) != Some("json") {
        return false;
    }
    path.file_stem()
        .and_then(|value| value.to_str())
        .map(is_valid_session_id)
        .unwrap_or(false)
}

fn is_valid_session_id(value: &str) -> bool {
    common::is_valid_identifier(value)
}

#[cfg(test)]
mod tests {
    use std::thread;

    use crate::test_support::{self, TempDir};

    use super::*;

    fn seed_file(path: &Path, contents: &str) -> fs::File {
        use std::io::Write;

        let mut options = fs::File::options();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.write(true).create_new(true).open(path).unwrap();
        file.write_all(contents.as_bytes()).unwrap();
        file
    }

    fn make_temp_dir(label: &str) -> TempDir {
        test_support::temp_dir(&format!("stacks-{label}"))
    }

    #[test]
    fn read_missing_file_returns_empty_session() {
        let dir = make_temp_dir("read-missing");
        let stack = read_session(dir.path(), "123").expect("read session");
        assert_eq!(stack, SessionStack::default());
    }

    #[test]
    fn read_corrupt_file_returns_error_without_overwriting() {
        let dir = make_temp_dir("read-corrupt");
        let file = dir.path().join("123.json");
        seed_file(&file, "{invalid json");

        let error = read_session(dir.path(), "123").expect_err("corrupt session fails");
        assert!(matches!(error, StorageError::ParseSession { .. }));
        assert_eq!(
            fs::read_to_string(&file).expect("read corrupt file"),
            "{invalid json"
        );
    }

    #[test]
    fn read_rejects_relative_paths_in_each_session_field() {
        let dir = make_temp_dir("read-relative");
        for (id, contents) in [
            ("1", r#"{"cwd":"relative"}"#),
            ("2", r#"{"undo":["relative"]}"#),
            ("3", r#"{"redo":["relative"]}"#),
        ] {
            let file = dir.path().join(format!("{id}.json"));
            seed_file(&file, contents);
            assert!(matches!(
                read_session(dir.path(), id),
                Err(StorageError::InvalidSession {
                    source: crate::stacks::StackError::PathNotAbsolute(_),
                    ..
                })
            ));
            assert_eq!(fs::read_to_string(file).unwrap(), contents);
        }
    }

    #[test]
    fn oversized_history_survives_read_and_redo_until_a_new_push() {
        use crate::stacks::MAX_DEPTH;

        let dir = make_temp_dir("read-oversized");
        let stack = SessionStack {
            cwd: Some(dir.path().join("current")),
            undo: (0..=MAX_DEPTH)
                .map(|i| dir.path().join(i.to_string()))
                .collect(),
            redo: vec![dir.path().join("next")],
        };
        let file = dir.path().join("123.json");
        let contents = serde_json::to_string(&stack).unwrap();
        seed_file(&file, &contents);

        let mut loaded = read_session(dir.path(), "123").unwrap();
        assert_eq!(loaded, stack);
        assert_eq!(fs::read_to_string(file).unwrap(), contents);
        loaded.redo().unwrap();
        assert_eq!(loaded.undo.len(), MAX_DEPTH + 2);
        loaded.push(dir.path().join("new")).unwrap();
        assert_eq!(loaded.undo.len(), MAX_DEPTH);
        assert_eq!(loaded.undo[0], dir.path().join("3"));
    }

    #[test]
    fn write_then_read_round_trip_succeeds() {
        let dir = make_temp_dir("write-read");
        let mut stack = SessionStack::default();
        stack.push(dir.path().join("a")).expect("push cwd");
        stack.push(dir.path().join("b")).expect("push cwd");

        write_session(dir.path(), "200", &stack).expect("write session");
        let loaded = read_session(dir.path(), "200").expect("read session");

        assert_eq!(loaded, stack);
    }

    #[test]
    fn cleanup_is_rate_limited_by_the_marker_file() {
        let dir = make_temp_dir("cleanup-rate-limit");

        assert!(
            cleanup_is_due(dir.path()),
            "first check with no marker should sweep"
        );
        assert!(
            dir.path().join(CLEANUP_MARKER).exists(),
            "the marker is written before sweeping so concurrent shells do not pile up"
        );
        assert!(
            !cleanup_is_due(dir.path()),
            "a fresh marker should suppress the next sweep"
        );
    }

    #[test]
    fn cleanup_check_never_creates_the_session_directory() {
        let temp = make_temp_dir("cleanup-no-mkdir");
        let missing = temp.path().join("absent");

        assert!(cleanup_is_due(&missing));
        assert!(
            !missing.exists(),
            "reading a session must not create the session directory"
        );
    }

    #[test]
    fn cleanup_marker_is_not_treated_as_a_session_file() {
        let dir = make_temp_dir("cleanup-marker-skipped");
        let marker = dir.path().join(CLEANUP_MARKER);
        seed_file(&marker, "");

        thread::sleep(Duration::from_millis(5));
        cleanup_stale(dir.path(), Duration::from_secs(0));

        assert!(marker.exists(), "the sweep must not delete its own marker");
    }

    #[test]
    fn cleanup_removes_files_older_than_ttl() {
        let dir = make_temp_dir("cleanup-old");
        let stale = dir.path().join("old_1.json");
        seed_file(&stale, "{}");

        thread::sleep(Duration::from_millis(5));
        cleanup_stale(dir.path(), Duration::from_secs(0));

        assert!(!stale.exists());
    }

    #[test]
    fn cleanup_rechecks_a_candidate_replaced_after_the_scan() {
        let dir = make_temp_dir("cleanup-refreshed");
        let path = dir.path().join("a.json");
        let old = seed_file(&path, "");
        old.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1))
            .unwrap();
        drop(old);
        let ttl = Duration::from_secs(3600);
        let candidates =
            stale_session_paths(fs::read_dir(dir.path()).unwrap(), SystemTime::now(), ttl);
        assert_eq!(candidates, std::slice::from_ref(&path));
        write_session(dir.path(), "a", &SessionStack::default()).unwrap();
        remove_if_stale(&candidates[0], ttl);
        assert!(path.exists());
    }

    #[test]
    fn cleanup_preserves_recent_files() {
        let dir = make_temp_dir("cleanup-recent");
        let recent = dir.path().join("recent_1.json");
        seed_file(&recent, "{}");

        cleanup_stale(dir.path(), Duration::from_secs(60 * 60));

        assert!(recent.exists());
    }

    #[test]
    fn cleanup_skips_non_session_files() {
        let dir = make_temp_dir("cleanup-pattern");
        let non_session_json = dir.path().join("bad$.json");
        let lock_file = dir.path().join("active.lock");
        let temp_file = dir.path().join("session.tmp");

        seed_file(&non_session_json, "{}");
        seed_file(&lock_file, "lock");
        seed_file(&temp_file, "tmp");

        thread::sleep(Duration::from_millis(5));
        cleanup_stale(dir.path(), Duration::from_secs(0));

        assert!(non_session_json.exists());
        assert!(lock_file.exists());
        assert!(temp_file.exists());
    }

    #[test]
    fn cleanup_permission_errors_do_not_propagate() {
        let dir = make_temp_dir("cleanup-perm");
        let file = dir.path().join("not-a-dir");
        fs::write(&file, "x").expect("write file");

        cleanup_stale(&file, Duration::from_secs(0));

        assert!(file.exists());
    }

    #[test]
    fn write_session_replace_failure_preserves_last_known_good_target() {
        let dir = make_temp_dir("replace-failure");
        let session_id = "123";
        let file = dir.path().join(format!("{session_id}.json"));
        let original = "{\"cwd\":\"/persisted\",\"undo\":[],\"redo\":[]}";
        seed_file(&file, original);

        let mut next = SessionStack::default();
        next.push(dir.path().join("next")).expect("push next cwd");

        // Keep marker replacement from consuming the injected failure.
        seed_file(&dir.path().join(CLEANUP_MARKER), "");
        let err = crate::common::with_replace_failure_injection_for_tests(|| {
            write_session(dir.path(), session_id, &next)
        })
        .expect_err("replace failure should surface");
        assert!(matches!(err, StorageError::ReplaceSession { .. }));

        let raw = fs::read_to_string(&file).expect("read persisted target after failure");
        assert_eq!(raw, original);
        write_session(dir.path(), session_id, &next).expect("failed writer released the lock");
        assert_eq!(read_session(dir.path(), session_id).unwrap(), next);
    }
}
