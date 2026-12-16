mod common;
#[path = "../src/common/lock.rs"]
mod lock;

use dx::internal::{DEFAULT_STALE_TTL, SessionStack, StorageError, cleanup_stale, write_session};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

#[cfg(unix)]
#[test]
fn seeded_session_is_private() {
    use std::os::unix::fs::PermissionsExt;

    let root = common::temp_dir("session-modes");
    let runtime = root.path().join("runtime");
    common::write_session(&runtime, "a", &SessionStack::default());
    let sessions = runtime.join("dx-sessions");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    for dir in [root.path(), &runtime, &sessions] {
        assert_eq!(mode(dir), 0o700, "{}", dir.display());
    }
    assert_eq!(mode(&sessions.join("a.json")), 0o600);
}

fn stack(root: &Path, id: &str) -> std::process::Command {
    let mut cmd = common::dx();
    cmd.env("XDG_RUNTIME_DIR", root)
        .env("DX_SESSION", id)
        .arg("stack");
    cmd
}

fn seed(root: &Path) -> PathBuf {
    assert!(
        stack(root, "a")
            .arg("push")
            .arg(root)
            .output()
            .unwrap()
            .status
            .success()
    );
    root.join("dx-sessions")
        .read_dir()
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|s| s == "lock"))
        .expect("stable lock")
}

#[test]
fn concurrent_pushes_preserve_every_visit() {
    let temp = common::temp_dir("writers");
    let root = temp.path();
    let file = root.join("dx-sessions/a.json");
    let guard = lock::acquire_private(&seed(root), Duration::ZERO).unwrap();
    let mut writers = Vec::new();
    for i in 0..12 {
        writers.push(
            stack(root, "a")
                .arg("push")
                .arg(root.join(i.to_string()))
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
    }
    assert!(
        writers
            .iter_mut()
            .all(|child| child.try_wait().unwrap().is_none())
    );
    drop(guard);
    for child in writers {
        let result = child.wait_with_output().unwrap();
        assert!(result.status.success(), "{result:?}");
        serde_json::from_slice::<SessionStack>(&fs::read(&file).unwrap()).unwrap();
    }
    let state: SessionStack = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    let mut visits = state.undo;
    visits.extend(state.cwd);
    assert_eq!(visits.len(), 13);
    for i in 0..12 {
        assert!(visits.contains(&root.join(i.to_string())));
    }
}

#[test]
fn busy_session_skips_cleanup_times_out_then_recovers() {
    let temp = common::temp_dir("busy");
    let root = temp.path();
    let sibling = seed(root);
    let dir = root.join("dx-sessions");
    let file = dir.join("a.json");
    let before = fs::read(&file).unwrap();
    let guard = lock::acquire(&sibling, Duration::ZERO).unwrap();
    assert!(
        stack(root, "b")
            .arg("push")
            .arg(root)
            .output()
            .unwrap()
            .status
            .success()
    );
    cleanup_stale(&dir, Duration::ZERO);
    assert_eq!(fs::read(&file).unwrap(), before);
    let result = stack(root, "a").arg("--clear").output().unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("timed out"));
    assert_eq!(fs::read(&file).unwrap(), before);
    drop(guard);
    assert!(
        stack(root, "a")
            .arg("--clear")
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn list_and_preview_create_nothing() {
    let temp = common::temp_dir("no-write");
    let root = temp.path();
    let list = stack(root, "a")
        .args(["--list", "--json"])
        .output()
        .unwrap();
    assert!(list.status.success());
    assert_eq!(list.stdout, b"[]\n");
    let preview = stack(root, "a")
        .args(["back", "--preview"])
        .output()
        .unwrap();
    assert!(!preview.status.success());
    assert!(preview.stdout.is_empty());
    assert!(String::from_utf8_lossy(&preview.stderr).contains("nothing to undo"));
    assert!(!root.join("dx-sessions").exists());
}

fn expired(root: &Path, id: &str) -> PathBuf {
    let mut state = SessionStack::default();
    state.push(root.join("first")).unwrap();
    state.push(root.join("second")).unwrap();
    common::write_session(root, id, &state);
    let file = root.join(format!("dx-sessions/{id}.json"));
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(8 * 86400))
        .unwrap();
    file
}

fn assert_reads(root: &Path) {
    for args in [
        &["stack", "--list", "--direction", "back"][..],
        &["complete", "stack", "--direction", "back"],
        &["--hook-path", "stack", "back", "--preview"],
    ] {
        let out = common::dx()
            .env("XDG_RUNTIME_DIR", root)
            .env("DX_SESSION", "a")
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            out.stdout,
            format!("{}\n", root.join("first").display()).as_bytes()
        );
    }
}

#[test]
fn expired_reads_work_without_creating_files_or_waiting_for_a_writer() {
    let temp = common::temp_dir("expired-reads");
    let root = temp.path();
    let file = expired(root, "a");
    let before = fs::read(&file).unwrap();
    let dir = file.parent().unwrap();
    assert_reads(root);
    assert_eq!(dir.read_dir().unwrap().count(), 1);
    let guard = lock::acquire_private(&dir.join(".session-61.lock"), Duration::ZERO).unwrap();
    assert_reads(root);
    assert_eq!(dir.read_dir().unwrap().count(), 2);
    assert_eq!(fs::read(&file).unwrap(), before);
    drop(guard);
    cleanup_stale(dir, DEFAULT_STALE_TTL);
    assert!(!file.exists());
}

#[test]
fn checked_apply_keeps_previewed_expired_history_but_sweeps_other_sessions() {
    let temp = common::temp_dir("expired-apply");
    let root = temp.path();
    let file = expired(root, "A");
    let other = expired(root, "b");
    let id = if root.join("dx-sessions/a.json").exists() {
        "a"
    } else {
        "A"
    };
    let target = root.join("first");
    for preview in [true, false] {
        let mut cmd = common::dx();
        cmd.env("XDG_RUNTIME_DIR", root)
            .env("DX_SESSION", id)
            .args(["--hook-path", "stack", "back", "--target"])
            .arg(&target);
        if preview {
            cmd.arg("--preview");
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, format!("{}\n", target.display()).as_bytes());
        assert_eq!(other.exists(), preview);
    }
    let state: SessionStack = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(state.cwd, Some(target));
    assert_eq!(state.redo, [root.join("second")]);
}

#[test]
fn invalid_snapshot_has_no_storage_side_effects() {
    let temp = common::temp_dir("invalid-write");
    let root = temp.path();
    let dir = root.join("dx-sessions");
    let invalid = SessionStack {
        cwd: Some("relative".into()),
        ..Default::default()
    };
    let reject = || {
        assert!(matches!(
            write_session(&dir, "a", &invalid),
            Err(StorageError::InvalidSession { .. })
        ))
    };
    reject();
    assert!(!dir.exists());
    let file = expired(root, "a");
    let before = fs::read(&file).unwrap();
    reject();
    assert_eq!(fs::read(file).unwrap(), before);
    assert_eq!(dir.read_dir().unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn refuses_dangling_lock_link() {
    let temp = common::temp_dir("link");
    let root = temp.path();
    let sibling = seed(root);
    let outside = root.join("outside");
    fs::remove_file(&sibling).unwrap();
    std::os::unix::fs::symlink(&outside, sibling).unwrap();
    assert!(
        !stack(root, "a")
            .arg("push")
            .arg(root)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!outside.exists());
}
