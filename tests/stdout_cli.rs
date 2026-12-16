mod common;

use dx::stacks::SessionStack;
use std::fs;
use std::io::pipe;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

fn closed(root: &Path, args: &[&str], status: i32) {
    let (reader, writer) = pipe().unwrap();
    drop(reader);
    let mut child = common::dx()
        .current_dir(root)
        .env("DX_BOOKMARKS_FILE", root.join("bookmarks.toml"))
        .env("XDG_RUNTIME_DIR", root)
        .env("DX_SESSION", "test")
        .env("DX_SEARCH_ROOTS", root.join("search"))
        .args(args)
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("timed out: {args:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(status), "{args:?}: {result:?}");
    assert!(result.stderr.is_empty(), "{args:?}: {result:?}");
}

#[test]
fn broken_pipe_is_quiet_and_empty_output_succeeds() {
    let temp = common::temp_dir("closed");
    fs::create_dir_all(temp.path().join("search/proj/alpha")).unwrap();
    fs::create_dir_all(temp.path().join("search/prod/alpha")).unwrap();
    for args in [
        &["resolve", "."][..],
        &["resolve", "--json", "./missing"],
        &["resolve", "--list", "pro/al"],
        &["complete", "ancestors"],
        &["init", "bash"],
        &["menu", "--buffer", "ls -la", "--cursor", "5"],
    ] {
        closed(temp.path(), args, 1);
    }
    closed(temp.path(), &["complete", "paths", "zzz"], 0);
}

#[test]
fn delivery_failure_does_not_undo_saved_changes() {
    let temp = common::temp_dir("closed-state");
    let root = temp.path();
    let mut stack = SessionStack {
        cwd: Some(root.to_owned()),
        undo: vec![root.join("a"), root.join("b")],
        redo: vec![],
    };
    common::write_session(root, "test", &stack);
    let file = root.join("dx-sessions/test.json");
    let before = fs::read(&file).unwrap();
    closed(root, &["stack", "--list"], 1);
    closed(root, &["stack", "back", "--preview"], 1);
    assert_eq!(fs::read(&file).unwrap(), before);
    closed(root, &["stack", "back"], 1);
    stack.undo().unwrap();
    assert_eq!(
        serde_json::from_slice::<SessionStack>(&fs::read(file).unwrap()).unwrap(),
        stack
    );
    closed(root, &["stack", "--clear"], 0);
    let entries = || {
        fs::read_to_string(root.join("bookmarks.toml"))
            .unwrap()
            .parse::<toml::Table>()
            .unwrap()
    };
    closed(root, &["bookmarks", "add", "proj"], 1);
    assert!(entries()["bookmarks"].get("proj").is_some());
    closed(root, &["bookmarks", "remove", "proj"], 1);
    assert!(entries()["bookmarks"].get("proj").is_none());
    fs::create_dir(root.join("old")).unwrap();
    closed(root, &["bookmarks", "add", "stale", "./old"], 1);
    fs::rename(root.join("old"), root.join("new")).unwrap();
    closed(root, &["bookmarks", "prune"], 1);
    assert!(entries()["bookmarks"].get("stale").is_none());
}
