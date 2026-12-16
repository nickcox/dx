//! Reading and writing the bookmarks TOML file.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{BookmarkStore, validate_name};
use crate::common;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("failed to acquire bookmark writer lock {path}: {source}")]
    Lock { path: String, source: io::Error },
    #[error("failed to read bookmark store {path}: {source}")]
    ReadStore { path: String, source: io::Error },
    #[error("failed to parse bookmark store {path}: {source}")]
    ParseStore {
        path: String,
        source: toml::de::Error,
    },
    #[error("failed to create bookmark store directory {path}: {source}")]
    CreateStoreDir { path: String, source: io::Error },
    #[error("failed to serialize bookmark store: {0}")]
    SerializeStore(toml::ser::Error),
    #[error("failed to write bookmark store {path}: {source}")]
    WriteStore { path: String, source: io::Error },
    #[error("failed to replace bookmark store {to} from {from}: {source}")]
    ReplaceStore {
        from: String,
        to: String,
        source: io::Error,
    },
    #[error("{0}")]
    Bookmark(#[from] super::BookmarkError),
    #[error("invalid bookmark {name:?} in store {path}: {reason}")]
    InvalidBookmark {
        path: String,
        name: String,
        reason: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BookmarkFile {
    #[serde(default)]
    pub bookmarks: BTreeMap<String, String>,
}

pub fn bookmark_file_path() -> PathBuf {
    bookmark_override_path()
        .or_else(bookmark_xdg_data_home_path)
        .or_else(bookmark_data_dir_path)
        .unwrap_or_else(|| env::temp_dir().join("dx").join("bookmarks.toml"))
}

pub fn read_store() -> Result<BookmarkStore, StorageError> {
    read_at(&bookmark_file_path())
}

fn read_at(path: &Path) -> Result<BookmarkStore, StorageError> {
    let raw = match fs::read_to_string(path) {
        Ok(value) => value,
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            return Ok(BookmarkStore::default());
        }
        Err(source) => {
            return Err(StorageError::ReadStore {
                path: path.display().to_string(),
                source,
            });
        }
    };

    let parsed =
        toml::from_str::<BookmarkFile>(&raw).map_err(|source| StorageError::ParseStore {
            path: path.display().to_string(),
            source,
        })?;

    let mut bookmarks = BTreeMap::new();
    for (name, value) in parsed.bookmarks {
        validate_name(&name).map_err(|error| StorageError::InvalidBookmark {
            path: path.display().to_string(),
            name: name.clone(),
            reason: error.to_string(),
        })?;
        let bookmark_path = PathBuf::from(value);
        if !bookmark_path.is_absolute() {
            return Err(StorageError::InvalidBookmark {
                path: path.display().to_string(),
                name,
                reason: "path must be absolute".to_string(),
            });
        }
        bookmarks.insert(name, bookmark_path);
    }

    Ok(BookmarkStore::from_paths(bookmarks))
}

pub fn update_store<T>(
    mutate: impl FnOnce(&mut BookmarkStore) -> Result<T, super::BookmarkError>,
) -> Result<T, StorageError> {
    update_at(
        &bookmark_file_path(),
        |path| common::lock::acquire(path, Duration::from_secs(2)),
        mutate,
    )
}

fn update_at<T>(
    target: &Path,
    acquire: impl FnOnce(&Path) -> io::Result<common::lock::Guard>,
    mutate: impl FnOnce(&mut BookmarkStore) -> Result<T, super::BookmarkError>,
) -> Result<T, StorageError> {
    let guard = lock_store(target, acquire);
    match guard {
        Ok(_) => {}
        // A read-only snapshot can answer a no-op or report a semantic error.
        Err(
            StorageError::Lock { ref source, .. } | StorageError::CreateStoreDir { ref source, .. },
        ) if matches!(
            source.kind(),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
        ) => {}
        Err(error) => return Err(error),
    }
    let original = read_at(target)?;
    let mut store = original.clone();
    let result = mutate(&mut store)?;
    if store != original {
        let _guard = guard?;
        write_at(target, &store)?;
    }
    Ok(result)
}

fn lock_store(
    target: &Path,
    acquire: impl FnOnce(&Path) -> io::Result<common::lock::Guard>,
) -> Result<common::lock::Guard, StorageError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|source| StorageError::CreateStoreDir {
            path: parent.display().to_string(),
            source,
        })?;
    }

    let mut sibling = target.as_os_str().to_owned();
    sibling.push(".lock");
    let lock_path = Path::new(&sibling);
    acquire(lock_path).map_err(|source| StorageError::Lock {
        path: lock_path.display().to_string(),
        source,
    })
}

fn write_at(target: &Path, store: &BookmarkStore) -> Result<(), StorageError> {
    let payload = BookmarkFile {
        bookmarks: store.to_serializable_map()?,
    };
    let raw = toml::to_string(&payload).map_err(StorageError::SerializeStore)?;

    common::write_atomic_replace(target, raw.as_bytes(), common::Durability::Flush).map_err(|err| {
        common::map_atomic_write_error(
            err,
            |source| StorageError::WriteStore {
                path: target.display().to_string(),
                source,
            },
            |source| StorageError::ReplaceStore {
                from: target.display().to_string(),
                to: target.display().to_string(),
                source,
            },
        )
    })
}

fn non_empty_env_path(name: &str) -> Option<PathBuf> {
    let value = env::var_os(name)?;
    match value.to_str() {
        Some(text) => {
            let trimmed = text.trim();
            (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
        }
        None => Some(PathBuf::from(value)),
    }
}

fn bookmark_override_path() -> Option<PathBuf> {
    non_empty_env_path("DX_BOOKMARKS_FILE")
}

fn bookmark_xdg_data_home_path() -> Option<PathBuf> {
    non_empty_env_path("XDG_DATA_HOME").map(|path| path.join("dx").join("bookmarks.toml"))
}

fn bookmark_data_dir_path() -> Option<PathBuf> {
    dirs::data_dir().map(|path| path.join("dx").join("bookmarks.toml"))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::test_support::{self, TempDir};

    use super::*;

    fn make_temp_dir(label: &str) -> TempDir {
        test_support::temp_dir(&format!("bookmark-store-{label}"))
    }

    #[test]
    #[ignore = "run by check_path with an isolated environment"]
    fn path_child() {
        let Some(expected) = env::var_os("EXPECTED_BOOKMARK_PATH") else {
            return;
        };
        assert_eq!(bookmark_file_path(), PathBuf::from(expected));
        println!("bookmark path checked");
    }

    fn check_path(file: Option<&Path>, data: &Path, expected: &Path) {
        let temp = make_temp_dir("discovery");
        let mut child = std::process::Command::new(env::current_exe().unwrap());
        child
            .current_dir(temp.path())
            .args([
                "--ignored",
                "--nocapture",
                "--exact",
                "bookmarks::storage::tests::path_child",
            ])
            .env("HOME", temp.path())
            .env_remove("DX_BOOKMARKS_FILE")
            .env("XDG_DATA_HOME", data)
            .env("EXPECTED_BOOKMARK_PATH", expected);
        if let Some(file) = file {
            child.env("DX_BOOKMARKS_FILE", file);
        }
        let output = child.output().unwrap();
        assert!(
            output.status.success()
                && String::from_utf8_lossy(&output.stdout).contains("bookmark path checked"),
            "{output:?}"
        );
    }

    #[test]
    fn bookmark_file_path_trims_valid_paths_and_skips_blank_overrides() {
        let data = Path::new(" data ");
        let fallback = Path::new("data/dx/bookmarks.toml");
        check_path(
            Some(Path::new(" custom/store ")),
            data,
            Path::new("custom/store"),
        );
        check_path(Some(Path::new(" \t")), data, fallback);
        check_path(None, data, fallback);
    }

    #[cfg(unix)]
    #[test]
    fn bookmark_file_path_preserves_native_bytes() {
        use std::os::unix::ffi::OsStrExt;
        let path = Path::new(std::ffi::OsStr::from_bytes(b"bad-\xff"));
        check_path(Some(path), Path::new("data"), path);
        check_path(None, path, &path.join("dx/bookmarks.toml"));
    }

    fn acquire(path: &Path) -> io::Result<common::lock::Guard> {
        common::lock::acquire(path, Duration::ZERO)
    }

    #[test]
    fn read_missing_file_returns_empty_store() {
        let temp = make_temp_dir("read-missing");
        let file = temp.path().join("bookmarks.toml");

        let store = read_at(&file).expect("read missing store");
        assert!(store.entries().is_empty());
    }

    #[test]
    fn write_then_read_round_trip_preserves_bookmarks() {
        let temp = make_temp_dir("round-trip");
        let file = temp.path().join("bookmarks.toml");

        let first = temp.path().join("a");
        let second = temp.path().join("b");
        fs::create_dir_all(&first).expect("create first");
        fs::create_dir_all(&second).expect("create second");

        let mut map = BTreeMap::new();
        map.insert(
            "alpha".to_string(),
            fs::canonicalize(&first).expect("canonical first"),
        );
        map.insert(
            "beta".to_string(),
            fs::canonicalize(&second).expect("canonical second"),
        );
        let store = BookmarkStore::from_paths(map);

        write_at(&file, &store).expect("write store");
        let loaded = read_at(&file).expect("read store");

        assert_eq!(loaded, store);
    }

    #[test]
    fn read_corrupt_file_returns_error() {
        let temp = make_temp_dir("corrupt");
        let file = temp.path().join("bookmarks.toml");
        fs::write(&file, "{invalid toml").expect("write corrupt file");

        let err = read_at(&file).expect_err("corrupt file should fail");
        assert!(matches!(err, StorageError::ParseStore { .. }));
    }

    #[test]
    fn read_store_rejects_invalid_names_and_relative_paths() {
        let temp = make_temp_dir("invalid-values");
        let file = temp.path().join("bookmarks.toml");

        fs::write(&file, "[bookmarks]\n'bad name' = '/tmp'\n").expect("write invalid name store");
        assert!(matches!(
            read_at(&file),
            Err(StorageError::InvalidBookmark { .. })
        ));

        fs::write(&file, "[bookmarks]\nvalid = 'relative/path'\n")
            .expect("write relative path store");
        assert!(matches!(
            read_at(&file),
            Err(StorageError::InvalidBookmark { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn write_store_refuses_a_non_utf8_path_instead_of_corrupting_it() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let temp = make_temp_dir("non-utf8");
        let file = temp.path().join("bookmarks.toml");

        let mut map = BTreeMap::new();
        map.insert(
            "weird".to_string(),
            PathBuf::from(OsString::from_vec(b"/tmp/bad-\xff-name".to_vec())),
        );

        let error = write_at(&file, &BookmarkStore::from_paths(map))
            .expect_err("writing a non-UTF-8 path must fail loudly");

        assert!(matches!(error, StorageError::Bookmark(_)));
        assert!(!file.exists(), "nothing should be written");
    }

    #[test]
    fn read_only_lock_failure_allows_inspection_but_not_changes() {
        let temp = make_temp_dir("read-only");
        let file = temp.path().join("bookmarks.toml");
        let original = "# unchanged\n[bookmarks]\n";
        fs::write(&file, original).unwrap();
        for kind in [
            io::ErrorKind::PermissionDenied,
            io::ErrorKind::ReadOnlyFilesystem,
        ] {
            let deny = |_: &Path| Err(io::Error::new(kind, "injected lock failure"));
            assert!(
                update_at(&file, deny, BookmarkStore::prune_stale)
                    .unwrap()
                    .is_empty()
            );
            assert!(matches!(
                update_at(&file, deny, |store| store.remove("missing")),
                Err(StorageError::Bookmark(
                    crate::bookmarks::BookmarkError::NotFound(_)
                ))
            ));
            let err = update_at(&file, deny, |store| store.set("proj", temp.path())).unwrap_err();
            assert!(
                matches!(err, StorageError::Lock { source, .. } if source.kind() == kind && source.to_string() == "injected lock failure")
            );
            assert_eq!(fs::read_to_string(&file).unwrap(), original);
        }
    }

    #[test]
    fn writer_contention_times_out_but_reads_do_not_lock() {
        let temp = make_temp_dir("contention");
        let file = temp.path().join("custom.toml");
        let sibling = temp.path().join("custom.toml.lock");
        let guard = common::lock::acquire(&sibling, Duration::ZERO).unwrap();
        assert_eq!(read_at(&file).unwrap(), BookmarkStore::default());
        let err = update_at(
            &file,
            |path| common::lock::acquire(path, Duration::from_millis(20)),
            BookmarkStore::prune_stale,
        )
        .unwrap_err();
        assert!(
            matches!(err, StorageError::Lock { source, .. } if source.kind() == io::ErrorKind::TimedOut)
        );
        assert!(!file.exists());
        drop(guard);
        assert!(sibling.exists());
        update_at(&file, acquire, |store| store.set("proj", temp.path())).unwrap();
    }

    #[test]
    fn update_creates_parent_but_only_writes_changes() {
        let temp = make_temp_dir("create-parent");
        let file = temp.path().join("nested/path/bookmarks.toml");

        update_at(&file, acquire, BookmarkStore::prune_stale).unwrap();
        assert!(!file.exists());
        update_at(&file, acquire, |store| store.set("proj", temp.path())).unwrap();

        assert!(file.exists());
    }

    #[test]
    fn write_store_replace_failure_preserves_last_known_good_target() {
        let temp = make_temp_dir("replace-failure");
        let file = temp.path().join("bookmarks.toml");
        let original = "# persisted\n[bookmarks]\n";
        fs::write(&file, original).expect("seed existing bookmark store");

        let target = temp.path().join("next");
        fs::create_dir_all(&target).expect("create bookmark target");

        let add = || update_at(&file, acquire, |store| store.set("beta", &target));

        let err = crate::common::with_replace_failure_injection_for_tests(add)
            .expect_err("replace failure should surface");
        assert!(matches!(err, StorageError::ReplaceStore { .. }));

        let raw = fs::read_to_string(&file).expect("read persisted target after failure");
        assert_eq!(raw, original);
        add().expect("lock released after failure");
    }
}
