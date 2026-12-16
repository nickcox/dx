use std::fs;
use std::path::{Path, PathBuf};

use dx::stacks::SessionStack;

mod common;

#[test]
fn complete_ancestors_lists_nearest_first() {
    let temp = common::temp_dir("complete-ancestors");
    let cwd = temp.path().join("a/b/c");
    fs::create_dir_all(&cwd).expect("create nested");

    let output = common::dx()
        .args(["complete", "ancestors"])
        .current_dir(&cwd)
        .output()
        .expect("run complete ancestors");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines = stdout.lines().collect::<Vec<_>>();
    common::assert_same_path(lines[0], cwd.parent().expect("parent"));
    common::assert_same_path(
        lines
            .last()
            .expect("ancestor output includes filesystem root"),
        cwd.ancestors().last().expect("filesystem root"),
    );
}

#[test]
fn complete_ancestors_filter_returns_matching_entry() {
    let temp = common::temp_dir("complete-ancestors-filter");
    let cwd = temp.path().join("code/projects/dx");
    fs::create_dir_all(&cwd).expect("create nested");

    let output = common::dx()
        .args(["complete", "ancestors", "code"])
        .current_dir(&cwd)
        .output()
        .expect("run complete ancestors filter");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines = stdout.lines().collect::<Vec<_>>();
    assert!(!lines.is_empty());
    common::assert_same_path(lines[0], temp.path().join("code"));
    assert!(lines.iter().any(|line| {
        common::canonical(Path::new(line)) == common::canonical(&temp.path().join("code/projects"))
    }));
}

#[test]
fn complete_ancestors_at_root_returns_empty() {
    let root = PathBuf::from(std::path::MAIN_SEPARATOR.to_string());
    let output = common::dx()
        .args(["complete", "ancestors"])
        .current_dir(root)
        .output()
        .expect("run complete ancestors root");

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).trim().is_empty());
}

#[test]
fn complete_filesystem_filters_files_and_directories() {
    let temp = common::temp_dir("complete-filesystem-kinds");
    fs::create_dir(temp.path().join("alpha-dir")).expect("create directory");
    fs::write(temp.path().join("alpha-file.txt"), "fixture").expect("create file");

    let directories = common::dx()
        .args(["complete", "filesystem", "directory", "alpha", "--json"])
        .current_dir(temp.path())
        .output()
        .expect("complete filesystem directories");
    let files = common::dx()
        .args(["complete", "filesystem", "file", "alpha", "--json"])
        .current_dir(temp.path())
        .output()
        .expect("complete filesystem files");

    assert!(directories.status.success());
    assert!(files.status.success());
    let directories: serde_json::Value =
        serde_json::from_slice(&directories.stdout).expect("directory completion JSON");
    let files: serde_json::Value =
        serde_json::from_slice(&files.stdout).expect("file completion JSON");

    assert_eq!(directories.as_array().expect("directory array").len(), 1);
    assert!(
        directories[0]["label"]
            .as_str()
            .expect("directory label")
            .ends_with("/alpha-dir")
    );
    assert_eq!(directories[0]["rank"], 1);
    assert_eq!(files.as_array().expect("file array").len(), 1);
    assert!(
        files[0]["label"]
            .as_str()
            .expect("file label")
            .ends_with("/alpha-file.txt")
    );
    assert_eq!(files[0]["rank"], 1);
}

#[test]
fn complete_limit_caps_results_and_list_is_not_an_alias() {
    let temp = common::temp_dir("complete-ancestors-limit");
    let cwd = temp.path().join("a/b/c/d");
    fs::create_dir_all(&cwd).expect("create nested");

    let limited = common::dx()
        .args(["complete", "ancestors", "--limit", "1"])
        .current_dir(&cwd)
        .output()
        .expect("run complete ancestors --limit");
    assert!(limited.status.success());
    let limited_stdout = String::from_utf8_lossy(&limited.stdout);
    let limited_lines = limited_stdout.lines().collect::<Vec<_>>();
    assert_eq!(limited_lines.len(), 1);

    // `--list` is a boolean elsewhere in the CLI, so it is not accepted here.
    let rejected = common::dx()
        .args(["complete", "ancestors", "--list", "1"])
        .current_dir(&cwd)
        .output()
        .expect("run complete ancestors --list");
    assert!(!rejected.status.success());
}

#[test]
fn complete_paths_returns_abbreviation_matches() {
    let temp = common::temp_dir("complete-paths");
    let root = temp.path().join("root");
    fs::create_dir_all(root.join("projects/alpha")).expect("create projects");
    fs::create_dir_all(root.join("presentations/alpha")).expect("create presentations");

    let output = common::dx()
        .args(["complete", "paths", "pr/al"])
        .env("DX_SEARCH_ROOTS", root.display().to_string())
        .current_dir(temp.path())
        .output()
        .expect("run complete paths");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let paths = stdout.lines().map(Path::new).collect::<Vec<_>>();
    assert_eq!(paths.len(), 2);
    assert!(
        paths
            .iter()
            .any(|path| common::canonical(path) == common::canonical(&root.join("projects/alpha")))
    );
    assert!(paths.iter().any(|path| {
        common::canonical(path) == common::canonical(&root.join("presentations/alpha"))
    }));
}

#[test]
fn complete_paths_no_match_returns_empty() {
    let temp = common::temp_dir("complete-paths-empty");
    let root = temp.path().join("root");
    fs::create_dir_all(&root).expect("create root");

    let output = common::dx()
        .args(["complete", "paths", "zzz"])
        .env("DX_SEARCH_ROOTS", root.display().to_string())
        .current_dir(temp.path())
        .output()
        .expect("run complete paths empty");

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).trim().is_empty());
}

#[test]
fn complete_recents_and_stack_use_session_state() {
    let temp = common::temp_dir("complete-recents-stack");
    let runtime = temp.path().join("runtime");
    let now = temp.path().join("now");
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let x = temp.path().join("x");
    for path in [&now, &a, &b, &x] {
        fs::create_dir_all(path).expect("create session path");
    }

    let state = SessionStack {
        cwd: Some(now),
        undo: vec![a.clone(), b.clone()],
        redo: vec![x.clone()],
    };
    common::write_session(&runtime, "s1", &state);

    let recents = common::dx()
        .args(["complete", "recents", "--session", "s1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .current_dir(temp.path())
        .output()
        .expect("run recents");
    assert!(recents.status.success());
    let recents_lines = String::from_utf8_lossy(&recents.stdout)
        .lines()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    assert_eq!(
        recents_lines,
        vec![b.display().to_string(), a.display().to_string()]
    );

    let stack_back = common::dx()
        .args([
            "complete",
            "stack",
            "--direction",
            "back",
            "--session",
            "s1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .current_dir(temp.path())
        .output()
        .expect("run stack back");
    assert!(stack_back.status.success());
    let back_lines = String::from_utf8_lossy(&stack_back.stdout)
        .lines()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    assert_eq!(
        back_lines,
        vec![b.display().to_string(), a.display().to_string()]
    );

    let stack_forward = common::dx()
        .args([
            "complete",
            "stack",
            "--direction",
            "forward",
            "--session",
            "s1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .current_dir(temp.path())
        .output()
        .expect("run stack forward");
    assert!(stack_forward.status.success());
    let forward_lines = String::from_utf8_lossy(&stack_forward.stdout)
        .lines()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    assert_eq!(forward_lines, vec![x.display().to_string()]);
}

fn session_paths(runtime: &Path, args: &[&str]) -> Vec<PathBuf> {
    let output = common::dx()
        .arg("complete")
        .args(args)
        .args(["--session", "s1"])
        .env("XDG_RUNTIME_DIR", runtime)
        .current_dir(runtime)
        .output()
        .expect("run session completion");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(PathBuf::from)
        .collect()
}

#[test]
fn missing_session_does_not_create_storage_and_empty_history_returns_nothing() {
    let temp = common::temp_dir("complete-empty-session");
    let runtime = temp.path();
    assert!(session_paths(runtime, &["recents"]).is_empty());
    assert!(!runtime.join("dx-sessions").exists());

    common::write_session(runtime, "s1", &SessionStack::default());
    assert!(session_paths(runtime, &["recents"]).is_empty());
    for direction in ["back", "forward"] {
        assert!(session_paths(runtime, &["stack", "--direction", direction]).is_empty());
    }
}

#[test]
fn recents_keeps_only_the_latest_visit_to_each_destination() {
    let temp = common::temp_dir("complete-session-dedup");
    let a = temp.path().join("alpha");
    let b = temp.path().join("beta");
    let state = SessionStack {
        cwd: Some(temp.path().join("now")),
        undo: vec![a.clone(), b.clone(), a.clone(), b.clone(), a.clone()],
        redo: Vec::new(),
    };
    common::write_session(temp.path(), "s1", &state);
    assert_eq!(session_paths(temp.path(), &["recents"]), vec![a, b]);
}

#[test]
fn session_completion_orders_and_filters_each_history() {
    let temp = common::temp_dir("complete-session-filter");
    let runtime = temp.path();
    let root = Path::new(if cfg!(windows) { "C:/" } else { "/" });
    let history = |names: &[&str]| names.iter().map(|name| root.join(name)).collect::<Vec<_>>();
    let mut state = SessionStack {
        cwd: Some(root.join("now")),
        undo: history(&["a", "b", "c"]),
        redo: history(&["x", "y"]),
    };
    common::write_session(runtime, "s1", &state);
    assert_eq!(
        session_paths(runtime, &["recents"]),
        history(&["c", "b", "a"])
    );
    assert_eq!(
        session_paths(runtime, &["stack", "--direction", "forward"]),
        history(&["y", "x"])
    );

    state.undo = history(&["scratch", "projects/dx"]);
    state.redo = history(&["redo/a", "redo/b"]);
    common::write_session(runtime, "s1", &state);
    assert_eq!(
        session_paths(runtime, &["recents"]),
        history(&["projects/dx", "scratch"])
    );
    assert_eq!(
        session_paths(runtime, &["recents", "proj"]),
        history(&["projects/dx"])
    );
    let forward = |query| session_paths(runtime, &["stack", "--direction", "forward", query]);
    assert_eq!(forward("redo/b"), history(&["redo/b"]));

    state.redo = state.undo.clone();
    common::write_session(runtime, "s1", &state);
    assert_eq!(forward("proj"), history(&["projects/dx"]));

    state.redo = history(&[" project ", "project"]);
    common::write_session(runtime, "s1", &state);
    assert_eq!(forward(" project "), history(&[" project "]));
}

#[test]
fn complete_recents_missing_session_returns_empty_and_zero() {
    let temp = common::temp_dir("complete-recents-missing");

    let output = common::dx()
        .args(["complete", "recents"])
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("run recents missing");

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).trim().is_empty());
}

#[test]
fn complete_frecents_without_zoxide_returns_empty() {
    let temp = common::temp_dir("complete-frecents-empty");
    let empty_path = common::temp_dir("complete-empty-path");

    let output = common::dx()
        .args(["complete", "frecents", "proj"])
        .env("PATH", empty_path.path())
        .current_dir(temp.path())
        .output()
        .expect("run frecents");

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).trim().is_empty());
}

#[test]
fn complete_json_output_has_path_label_rank() {
    let temp = common::temp_dir("complete-json");
    let cwd = temp.path().join("home/user/code");
    fs::create_dir_all(&cwd).expect("create cwd");

    let output = common::dx()
        .args(["complete", "ancestors", "--json"])
        .current_dir(&cwd)
        .output()
        .expect("run complete json");

    assert!(output.status.success());
    let json = serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("parse json");
    let entries = json.as_array().expect("JSON output is an array");
    assert!(!entries.is_empty());
    for (index, entry) in entries.iter().enumerate() {
        let object = entry.as_object().expect("completion is an object");
        let mut keys = object.keys().map(String::as_str).collect::<Vec<_>>();
        keys.sort_unstable();
        assert_eq!(keys, ["label", "path", "rank"]);
        assert!(object["path"].is_string());
        assert!(object["label"].is_string());
        assert_eq!(object["rank"].as_u64(), Some(index as u64 + 1));
    }
}

#[test]
fn complete_error_cases_return_non_zero() {
    let missing_mode = common::dx()
        .args(["complete"])
        .output()
        .expect("run complete missing mode");
    assert!(!missing_mode.status.success());

    let invalid_mode = common::dx()
        .args(["complete", "bogus"])
        .output()
        .expect("run complete invalid mode");
    assert!(!invalid_mode.status.success());

    let stack_missing_direction = common::dx()
        .args(["complete", "stack"])
        .output()
        .expect("run complete stack missing direction");
    assert!(!stack_missing_direction.status.success());
}

#[test]
fn complete_paths_uses_cwd_as_implicit_root_when_unset() {
    let temp = common::temp_dir("complete-paths-implicit-cwd-root");
    let cwd = temp.path().join("work");
    let target = cwd.join("workspace/project");
    fs::create_dir_all(&target).expect("create target");

    let output = common::dx()
        .args(["complete", "paths", "wo/pr"])
        .env_remove("DX_SEARCH_ROOTS")
        .current_dir(&cwd)
        .output()
        .expect("run complete paths implicit cwd root");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout
            .lines()
            .map(Path::new)
            .any(|path| common::canonical(path) == common::canonical(&target)),
        "expected implicit cwd-root abbreviation candidate, got: {stdout}"
    );
}

#[test]
fn complete_paths_returns_delimiter_aware_matches() {
    let temp = common::temp_dir("complete-paths-delimiter-aware");
    let root = temp.path().join("root");
    fs::create_dir_all(root.join("cd-extras")).expect("create cd-extras");
    fs::create_dir_all(root.join("cd-editor")).expect("create cd-editor");

    let output = common::dx()
        .args(["complete", "paths", "cd-e"])
        .env("DX_SEARCH_ROOTS", root.display().to_string())
        .current_dir(temp.path())
        .output()
        .expect("run complete paths delimiter-aware");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cd-extras"));
    assert!(stdout.contains("cd-editor"));
}

#[test]
fn complete_paths_returns_doubled_period_matches() {
    let temp = common::temp_dir("complete-paths-gap-aware");
    let root = temp.path().join("root");
    fs::create_dir_all(root.join("PowerShell")).expect("create powershell");

    let output = common::dx()
        .args(["complete", "paths", "p..shell"])
        .env("DX_SEARCH_ROOTS", root.display().to_string())
        .env("DX_CASE_SENSITIVE", "false")
        .current_dir(temp.path())
        .output()
        .expect("run complete paths gap-aware");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("PowerShell"));
}

#[test]
fn complete_paths_offers_bookmark_by_prefix_and_exact_name() {
    let temp = common::temp_dir("complete-paths-bookmark-prefix");
    let cwd = temp.path().join("cwd");
    let target = temp.path().join("acme");
    fs::create_dir_all(&cwd).expect("create cwd");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);

    let store = temp.path().join("bookmarks.toml");
    fs::write(
        &store,
        format!(
            "[bookmarks]\nwork = \"{}\"\n",
            target.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write bookmarks file");

    for query in ["wo", "work"] {
        let output = common::dx()
            .args(["complete", "paths", query])
            .env("DX_BOOKMARKS_FILE", store.display().to_string())
            .current_dir(&cwd)
            .output()
            .expect("run complete paths with bookmark prefix");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        let found = stdout
            .lines()
            .any(|line| common::canonical(Path::new(line.trim())) == target);
        assert!(found, "expected bookmark target in: {stdout}");
    }
}

#[test]
fn complete_json_output_ends_with_single_newline() {
    let temp = common::temp_dir("complete-json-newline");
    fs::create_dir_all(temp.path().join("alpha")).expect("create alpha");

    let output = common::dx()
        .args(["complete", "paths", "al", "--json"])
        .current_dir(temp.path())
        .output()
        .expect("run complete paths json");

    assert!(output.status.success());
    assert!(
        output.stdout.ends_with(b"]\n"),
        "expected a single trailing newline, got {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(!output.stdout.ends_with(b"]\n\n"));
}

#[test]
fn empty_json_result_is_bracket_pair_and_newline() {
    let temp = common::temp_dir("complete-json-empty");

    let output = common::dx()
        .args(["complete", "paths", "nothing-matches-this", "--json"])
        .current_dir(temp.path())
        .output()
        .expect("run complete paths json empty");

    assert!(output.status.success());
    assert_eq!(output.stdout, b"[]\n");
}
