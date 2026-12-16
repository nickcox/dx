use std::fs;
use std::path::Path;

mod common;

#[cfg(unix)]
#[test]
fn non_utf8_override_never_prunes_or_locks_the_fallback_store() {
    use std::os::unix::ffi::OsStrExt;

    let temp = common::temp_dir("bookmarks-native-override");
    let fallback = temp.path().join("dx/bookmarks.toml");
    fs::create_dir_all(fallback.parent().unwrap()).unwrap();
    let sentinel = format!(
        "[bookmarks]\nsentinel = '{}/missing'\n",
        temp.path().display()
    );
    fs::write(&fallback, &sentinel).unwrap();
    let file = temp.path().join(std::ffi::OsStr::from_bytes(b"store-\xff"));
    // Probe the fixture filesystem rather than assuming support by OS.
    let seed = fs::write(&file, &sentinel);
    let output = common::dx()
        .args(["bookmarks", "prune"])
        .current_dir(temp.path())
        .env("DX_BOOKMARKS_FILE", &file)
        .env("XDG_DATA_HOME", temp.path())
        .output()
        .unwrap();
    assert_eq!(
        fs::read_to_string(&fallback).unwrap(),
        sentinel,
        "{output:?}"
    );
    assert!(
        !fallback.with_extension("toml.lock").try_exists().unwrap(),
        "{output:?}"
    );
    match seed {
        Ok(()) => {
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("sentinel = "));
            let store = fs::read_to_string(file)
                .unwrap()
                .parse::<toml::Table>()
                .unwrap();
            assert!(store["bookmarks"].as_table().unwrap().is_empty());
        }
        Err(error) => {
            assert_eq!(output.status.code(), Some(1), "{output:?}");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                stderr.contains(&format!(
                    "failed to acquire bookmark writer lock {}.lock",
                    file.display()
                )),
                "{stderr}"
            );
            assert!(stderr.contains(&error.to_string()), "{stderr}");
        }
    }
}

#[test]
fn listing_a_missing_store_succeeds_without_output() {
    let temp = common::temp_dir("missing-list");
    let output = common::dx()
        .current_dir(temp.path())
        .env("DX_BOOKMARKS_FILE", temp.path().join("bookmarks.toml"))
        .args(["bookmarks", "list"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty());
}

#[test]
fn listing_reads_the_store_while_a_writer_holds_the_lock() {
    let temp = common::temp_dir("bookmarks-locked-list");
    let store = temp.path().join("bookmarks.toml");
    let added = add_bookmark(&store, temp.path(), "proj", temp.path());
    let lock = store.with_extension("toml.lock");
    #[cfg(unix)]
    let _guard = {
        use nix::fcntl::{Flock, FlockArg};
        Flock::lock(
            fs::File::open(lock).unwrap(),
            FlockArg::LockExclusiveNonblock,
        )
        .unwrap()
    };
    #[cfg(windows)]
    let _guard = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(lock)
            .unwrap()
    };
    let output = common::dx()
        .args(["bookmarks", "list"])
        .env("DX_BOOKMARKS_FILE", &store)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("proj = {added}")
    );
}

#[test]
fn listing_rejects_corrupt_and_invalid_stores() {
    let temp = common::temp_dir("bookmarks-invalid-list");
    let store = temp.path().join("bookmarks.toml");
    for (contents, message) in [
        ("{invalid toml", "failed to parse bookmark store"),
        (
            "[bookmarks]\n'bad name' = 'relative'",
            "invalid bookmark \"bad name\"",
        ),
        ("[bookmarks]\nvalid = 'relative'", "path must be absolute"),
    ] {
        fs::write(&store, contents).unwrap();
        let output = common::dx()
            .args(["bookmarks", "list"])
            .env("DX_BOOKMARKS_FILE", &store)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(message),
            "{output:?}"
        );
    }
}

#[test]
fn pruning_a_missing_store_creates_only_the_lock() {
    let temp = common::temp_dir("bookmarks-missing-prune");
    let store = temp.path().join("nested/bookmarks.toml");
    let output = common::dx()
        .args(["bookmarks", "prune"])
        .env("DX_BOOKMARKS_FILE", &store)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty());
    assert!(!store.try_exists().unwrap());
    assert!(store.with_extension("toml.lock").is_file());
}

#[test]
fn concurrent_bookmark_writers_preserve_each_others_changes() {
    use std::sync::Barrier;

    let temp = common::temp_dir("bookmarks-concurrent");
    let store = temp.path().join("bookmarks.toml");
    let stale = temp.path().join("stale");
    fs::create_dir(&stale).unwrap();
    add_bookmark(&store, temp.path(), "stale", &stale);
    fs::remove_dir(stale).unwrap();
    add_bookmark(&store, temp.path(), "remove", temp.path());

    const ADDS: usize = 12;
    let start = Barrier::new(ADDS + 2);
    std::thread::scope(|scope| {
        for i in 0..ADDS + 2 {
            let mut command = common::dx();
            command
                .arg("bookmarks")
                .current_dir(temp.path())
                .env("DX_BOOKMARKS_FILE", &store);
            if i < ADDS {
                command.arg("add").arg(format!("proj{i}"));
            } else if i == ADDS {
                command.args(["remove", "remove"]);
            } else {
                command.arg("prune");
            }
            let start = &start;
            scope.spawn(move || {
                start.wait();
                let output = command.output().unwrap();
                assert!(output.status.success(), "{output:?}");
            });
        }
    });
    let data: toml::Table = fs::read_to_string(store).unwrap().parse().unwrap();
    let entries = data["bookmarks"].as_table().unwrap();
    assert_eq!(entries.len(), ADDS);
    for i in 0..ADDS {
        assert!(entries.contains_key(&format!("proj{i}")));
    }
}

#[test]
fn bookmarks_add_then_list_shows_entry() {
    let temp = common::temp_dir("bookmarks-add-list");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);

    let store = temp.path().join("bookmarks.toml");

    let add = common::dx()
        .args([
            "bookmarks",
            "add",
            "proj",
            target.to_str().expect("utf8 path"),
        ])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks add");
    assert!(add.status.success());

    let list = common::dx()
        .arg("bookmarks")
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run list");

    assert!(list.status.success());
    assert_eq!(
        String::from_utf8_lossy(&list.stdout).trim(),
        format!("proj = {}", target.display())
    );
    assert!(String::from_utf8_lossy(&list.stderr).trim().is_empty());
}

#[test]
fn bookmarks_add_then_remove_then_list_is_empty() {
    let temp = common::temp_dir("bookmarks-add-remove");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");

    let add = common::dx()
        .args([
            "bookmarks",
            "add",
            "proj",
            target.to_str().expect("utf8 path"),
        ])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks add");
    assert!(add.status.success());

    let remove = common::dx()
        .args(["bookmarks", "remove", "proj"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks remove");
    assert!(remove.status.success());

    let list = common::dx()
        .arg("bookmarks")
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run list");

    assert!(list.status.success());
    assert!(String::from_utf8_lossy(&list.stdout).trim().is_empty());
}

#[test]
fn bookmarks_add_then_resolve_returns_bookmarked_path() {
    let temp = common::temp_dir("bookmarks-add-resolve");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");

    let add = common::dx()
        .args([
            "bookmarks",
            "add",
            "proj",
            target.to_str().expect("utf8 path"),
        ])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks add");
    assert!(add.status.success());

    let resolve = common::dx()
        .args(["resolve", "proj"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run resolve");

    assert!(resolve.status.success());
    let actual = common::canonical(Path::new(String::from_utf8_lossy(&resolve.stdout).trim()));
    assert_eq!(actual, target);
}

#[test]
fn bookmarks_remove_nonexistent_and_invalid_name_fail() {
    let temp = common::temp_dir("bookmarks-errors");
    let store = temp.path().join("bookmarks.toml");

    let remove = common::dx()
        .args(["bookmarks", "remove", "missing"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks remove missing");
    assert!(!remove.status.success());
    assert!(String::from_utf8_lossy(&remove.stderr).contains("bookmark not found"));

    let invalid = common::dx()
        .args(["bookmarks", "add", "bad/name"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks add invalid");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid bookmark name"));
}

#[test]
fn bookmarks_json_and_env_override_work() {
    let temp = common::temp_dir("bookmarks-json-env");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("custom/store.toml");

    let add = common::dx()
        .args([
            "bookmarks",
            "add",
            "proj",
            target.to_str().expect("utf8 path"),
        ])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks add");
    assert!(add.status.success());
    assert!(store.exists());

    let list = common::dx()
        .args(["bookmarks", "--json"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run list json");
    assert!(list.status.success());

    let json = serde_json::from_slice::<serde_json::Value>(&list.stdout).expect("parse json");
    let entries = json.as_array().expect("json is an array of entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["name"], "proj");
    assert_eq!(entries[0]["path"], target.display().to_string());
    assert_eq!(entries[0]["exists"], true);
}

/// Adds a bookmark through the CLI, returning what `add` printed.
fn add_bookmark(store: &Path, cwd: &Path, name: &str, target: &Path) -> String {
    let add = common::dx()
        .args([
            "bookmarks",
            "add",
            name,
            target.to_str().expect("utf8 path"),
        ])
        .env("DX_BOOKMARKS_FILE", store)
        .current_dir(cwd)
        .output()
        .expect("run bookmarks add");
    assert!(add.status.success());
    String::from_utf8_lossy(&add.stdout).trim().to_string()
}

#[test]
fn bookmarks_add_echoes_canonical_path() {
    let temp = common::temp_dir("bookmarks-add-echo");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");

    let echoed = add_bookmark(&store, temp.path(), "proj", &target);
    assert_eq!(common::canonical(Path::new(&echoed)), target);
}

#[cfg(unix)]
#[test]
fn bookmarks_add_echoes_the_target_a_symlink_points_at() {
    use std::os::unix::fs::symlink;

    let temp = common::temp_dir("bookmarks-add-echo-symlink");
    let target = temp.path().join("real");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let link = temp.path().join("link");
    symlink(&target, &link).expect("create symlink");
    let store = temp.path().join("bookmarks.toml");

    // Canonicalization is invisible until it surprises you, so `add` says where
    // the bookmark actually points.
    let echoed = add_bookmark(&store, temp.path(), "proj", &link);
    assert_eq!(common::canonical(Path::new(&echoed)), target);
}

#[test]
fn bookmarks_remove_echoes_removed_path() {
    let temp = common::temp_dir("bookmarks-remove-echo");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");
    let _ = add_bookmark(&store, temp.path(), "proj", &target);

    let remove = common::dx()
        .args(["bookmarks", "remove", "proj"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks remove");

    assert!(remove.status.success());
    let echoed = String::from_utf8_lossy(&remove.stdout).trim().to_string();
    assert_eq!(common::canonical(Path::new(&echoed)), target);
}

#[test]
fn bookmarks_list_marks_stale_entries() {
    let temp = common::temp_dir("bookmarks-list-stale");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");
    let _ = add_bookmark(&store, temp.path(), "proj", &target);
    fs::remove_dir_all(&target).expect("remove target");

    let list = common::dx()
        .arg("bookmarks")
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run list");

    assert!(list.status.success());
    assert_eq!(
        String::from_utf8_lossy(&list.stdout).trim(),
        format!("proj = {} (missing)", target.display())
    );
}

#[test]
fn bookmarks_prune_reports_and_removes_stale_entries() {
    let temp = common::temp_dir("bookmarks-prune");
    let live = temp.path().join("live");
    let stale = temp.path().join("stale");
    for dir in [&live, &stale] {
        fs::create_dir_all(dir).expect("create dir");
    }
    let live = common::canonical(&live);
    let stale = common::canonical(&stale);
    let store = temp.path().join("bookmarks.toml");

    let _ = add_bookmark(&store, temp.path(), "live", &live);
    let _ = add_bookmark(&store, temp.path(), "stale", &stale);
    fs::remove_dir_all(&stale).expect("remove stale target");
    let file = live.join("file");
    fs::create_dir(&file).unwrap();
    let _ = add_bookmark(&store, temp.path(), "file", &file);
    fs::remove_dir(&file).unwrap();
    fs::write(&file, "regular file").unwrap();

    let prune = common::dx()
        .args(["bookmarks", "prune"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run prune");

    assert!(prune.status.success());
    assert_eq!(
        String::from_utf8_lossy(&prune.stdout).trim(),
        format!(
            "file = {} (missing)\nstale = {} (missing)",
            file.display(),
            stale.display()
        )
    );

    let list = common::dx()
        .arg("bookmarks")
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run list");

    assert!(list.status.success());
    assert_eq!(
        String::from_utf8_lossy(&list.stdout).trim(),
        format!("live = {}", live.display())
    );
}

#[cfg(unix)]
#[test]
fn bookmarks_prune_metadata_error_preserves_entire_store() {
    let temp = common::temp_dir("bookmarks-prune-error");
    let store = temp.path().join("bookmarks.toml");
    for name in ["gone", "file", "live", "loop"] {
        let path = temp.path().join(name);
        fs::create_dir(&path).unwrap();
        let _ = add_bookmark(&store, temp.path(), name, &path);
        if name != "live" {
            fs::remove_dir(&path).unwrap();
        }
    }
    fs::write(temp.path().join("file"), "regular file").unwrap();
    // A symlink loop fails metadata lookup even when running as root.
    std::os::unix::fs::symlink("loop", temp.path().join("loop")).unwrap();
    let before = fs::read(&store).unwrap();
    let prune = common::dx()
        .args(["bookmarks", "prune", "--json"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .unwrap();

    assert_eq!(fs::read(&store).unwrap(), before);
    assert!(!prune.status.success());
    assert!(prune.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&prune.stderr);
    assert!(
        stderr.contains("failed to inspect bookmark") && stderr.contains("/loop"),
        "{stderr}"
    );
}

#[test]
fn bookmarks_prune_with_nothing_stale_is_silent_and_succeeds() {
    let temp = common::temp_dir("bookmarks-prune-noop");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");
    let _ = add_bookmark(&store, temp.path(), "proj", &target);
    let original = format!(
        "# preserve formatting\n{}",
        fs::read_to_string(&store).unwrap()
    );
    fs::write(&store, &original).unwrap();

    let prune = common::dx()
        .args(["bookmarks", "prune"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run prune");

    assert!(prune.status.success());
    assert!(String::from_utf8_lossy(&prune.stdout).trim().is_empty());
    assert!(String::from_utf8_lossy(&prune.stderr).trim().is_empty());
    assert_eq!(fs::read_to_string(store).unwrap(), original);
}

#[test]
fn bookmarks_add_json_emits_single_object() {
    let temp = common::temp_dir("bookmarks-add-json");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");

    let add = common::dx()
        .args([
            "bookmarks",
            "add",
            "proj",
            target.to_str().expect("utf8 path"),
            "--json",
        ])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks add json");

    assert!(add.status.success());
    // A single-bookmark operation reports one object; `list` and `prune` report
    // an array of the same shape.
    let json = serde_json::from_slice::<serde_json::Value>(&add.stdout).expect("parse json");
    assert!(json.is_object());
    assert_eq!(json["name"], "proj");
    assert_eq!(
        common::canonical(Path::new(json["path"].as_str().expect("path string"))),
        target
    );
    assert_eq!(json["exists"], true);
}

#[test]
fn bookmarks_remove_json_reports_whether_the_target_was_live() {
    let temp = common::temp_dir("bookmarks-remove-json");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");
    let _ = add_bookmark(&store, temp.path(), "proj", &target);
    fs::remove_dir_all(&target).expect("remove target");

    let remove = common::dx()
        .args(["bookmarks", "--json", "remove", "proj"])
        .env("DX_BOOKMARKS_FILE", &store)
        .current_dir(temp.path())
        .output()
        .expect("run bookmarks remove json");

    assert!(remove.status.success());
    let json = serde_json::from_slice::<serde_json::Value>(&remove.stdout).expect("parse json");
    assert_eq!(json["name"], "proj");
    // The bookmark had already gone stale, and removal says so.
    assert_eq!(json["exists"], false);
}

#[test]
fn bookmarks_add_plain_still_prints_bare_path() {
    let temp = common::temp_dir("bookmarks-add-plain");
    let target = temp.path().join("proj");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);
    let store = temp.path().join("bookmarks.toml");

    let echoed = add_bookmark(&store, temp.path(), "proj", &target);
    assert_eq!(common::canonical(Path::new(&echoed)), target);
    assert!(!echoed.starts_with('{'));
}
