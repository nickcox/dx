use std::fs;

use dx::internal::SessionStack;

mod common;

#[test]
fn navigate_up_without_selector_returns_first_ancestor() {
    let temp = common::temp_dir("navigate-up-default");
    let cwd = temp.path().join("a/b/c");
    fs::create_dir_all(&cwd).expect("create cwd");

    let output = common::dx()
        .args(["navigate", "up"])
        .current_dir(&cwd)
        .output()
        .expect("run navigate up");

    assert!(output.status.success());
    common::assert_same_path(
        String::from_utf8_lossy(&output.stdout).trim(),
        cwd.parent().expect("parent"),
    );
}

#[test]
fn navigate_up_numeric_selector_returns_nth_ancestor() {
    let temp = common::temp_dir("navigate-up-numeric");
    let cwd = temp.path().join("a/b/c");
    fs::create_dir_all(&cwd).expect("create cwd");

    let output = common::dx()
        .args(["navigate", "up", "2"])
        .current_dir(&cwd)
        .output()
        .expect("run navigate up 2");

    assert!(output.status.success());
    common::assert_same_path(
        String::from_utf8_lossy(&output.stdout).trim(),
        cwd.parent()
            .and_then(|value| value.parent())
            .expect("second parent"),
    );
}

#[test]
fn navigate_up_path_selector_uses_best_match() {
    let temp = common::temp_dir("navigate-up-path");
    let cwd = temp.path().join("code/projects/dx");
    fs::create_dir_all(&cwd).expect("create cwd");

    let output = common::dx()
        .args(["navigate", "up", "code"])
        .current_dir(&cwd)
        .output()
        .expect("run navigate up code");

    assert!(output.status.success());
    common::assert_same_path(
        String::from_utf8_lossy(&output.stdout).trim(),
        temp.path().join("code"),
    );
}

#[test]
fn navigate_back_and_forward_use_stack_entries() {
    let temp = common::temp_dir("navigate-back-forward");
    let runtime = temp.path().join("runtime");
    let now = temp.path().join("now");
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let x = temp.path().join("x");
    let y = temp.path().join("y");
    for path in [&now, &a, &b, &x, &y] {
        fs::create_dir_all(path).expect("create session path");
    }

    let state = SessionStack {
        cwd: Some(now),
        undo: vec![a, b.clone()],
        redo: vec![x, y.clone()],
    };
    common::write_session(&runtime, "s1", &state);

    let back = common::dx()
        .args(["navigate", "back", "--session", "s1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .current_dir(temp.path())
        .output()
        .expect("run navigate back");
    assert!(back.status.success());
    common::assert_same_path(String::from_utf8_lossy(&back.stdout).trim(), &b);

    let forward = common::dx()
        .args(["navigate", "forward", "--session", "s1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .current_dir(temp.path())
        .output()
        .expect("run navigate forward");
    assert!(forward.status.success());
    common::assert_same_path(String::from_utf8_lossy(&forward.stdout).trim(), &y);
}

#[test]
fn navigate_fails_for_out_of_range_and_no_match() {
    let temp = common::temp_dir("navigate-errors");
    let runtime = temp.path().join("runtime");
    let now = temp.path().join("now");
    let a = temp.path().join("a");
    fs::create_dir_all(&now).expect("create current path");
    fs::create_dir_all(&a).expect("create stack path");

    // Matching includes the full temporary path, so use a longer selector.
    let selector = "z".repeat(a.as_os_str().len() + 1);
    let state = SessionStack {
        cwd: Some(now),
        undo: vec![a],
        redo: vec![],
    };
    common::write_session(&runtime, "s1", &state);

    let out_of_range = common::dx()
        .args(["navigate", "back", "2", "--session", "s1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .current_dir(temp.path())
        .output()
        .expect("run out of range");
    assert!(!out_of_range.status.success());
    assert!(
        String::from_utf8_lossy(&out_of_range.stderr)
            .contains("selector index 2 out of range (1..=1)")
    );

    let no_match = common::dx()
        .args(["navigate", "back", &selector, "--session", "s1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .current_dir(temp.path())
        .output()
        .expect("run no match");
    assert!(!no_match.status.success());
    assert!(String::from_utf8_lossy(&no_match.stderr).contains("did not match any candidate"));
}
