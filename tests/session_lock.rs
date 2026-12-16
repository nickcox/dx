mod common;
#[path = "../src/common/lock.rs"]
mod lock;

use dx::stacks::{SessionStack, storage};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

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
    storage::cleanup_stale(&dir, Duration::ZERO);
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
    for args in [&["--list"][..], &["back", "--preview"]] {
        stack(temp.path(), "a").args(args).output().unwrap();
        assert!(!temp.path().join("dx-sessions").exists());
    }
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
