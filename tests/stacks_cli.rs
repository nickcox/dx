use std::fs;
use std::path::Path;

use dx::stacks::SessionStack;

mod common;

fn read_session(path: &Path) -> SessionStack {
    let raw = fs::read_to_string(path).expect("read session file");
    serde_json::from_str::<SessionStack>(&raw).expect("parse session json")
}

#[test]
fn full_push_undo_redo_push_cycle_updates_session_file() {
    let temp = common::temp_dir("stacks-cycle");
    let runtime = temp.path().join("runtime");
    common::create_private_dir(&runtime);

    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let d = temp.path().join("d");
    fs::create_dir_all(&a).expect("create a");
    fs::create_dir_all(&b).expect("create b");
    fs::create_dir_all(&d).expect("create d");

    let a = common::canonical(&a);
    let b = common::canonical(&b);
    let d = common::canonical(&d);

    let push_a = common::dx()
        .args([
            "stack",
            "push",
            a.to_str().expect("utf8 path"),
            "--session",
            "s1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("push a");
    assert!(push_a.status.success());
    assert_eq!(
        String::from_utf8_lossy(&push_a.stdout).trim(),
        a.display().to_string()
    );

    let push_b = common::dx()
        .args([
            "stack",
            "push",
            b.to_str().expect("utf8 path"),
            "--session",
            "s1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("push b");
    assert!(push_b.status.success());
    assert_eq!(
        String::from_utf8_lossy(&push_b.stdout).trim(),
        b.display().to_string()
    );

    let undo = common::dx()
        .args(["stack", "back", "--session", "s1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("undo");
    assert!(undo.status.success());
    assert_eq!(
        String::from_utf8_lossy(&undo.stdout).trim(),
        a.display().to_string()
    );

    let redo = common::dx()
        .args(["stack", "forward", "--session", "s1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("redo");
    assert!(redo.status.success());
    assert_eq!(
        String::from_utf8_lossy(&redo.stdout).trim(),
        b.display().to_string()
    );

    let push_d = common::dx()
        .args([
            "stack",
            "push",
            d.to_str().expect("utf8 path"),
            "--session",
            "s1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("push d");
    assert!(push_d.status.success());
    assert_eq!(
        String::from_utf8_lossy(&push_d.stdout).trim(),
        d.display().to_string()
    );

    let state = read_session(&runtime.join("dx-sessions").join("s1.json"));
    assert_eq!(state.cwd, Some(d));
    assert_eq!(state.undo, vec![a, b]);
    assert!(state.redo.is_empty());
}

#[test]
fn stack_preview_reports_destination_without_mutating_history() {
    let temp = common::temp_dir("stacks-preview");
    let runtime = temp.path().join("runtime");
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    fs::create_dir_all(&a).expect("create a");
    fs::create_dir_all(&b).expect("create b");
    common::create_private_dir(&runtime);

    for path in [&a, &b] {
        let output = common::dx()
            .args([
                "stack",
                "push",
                path.to_str().expect("utf8 path"),
                "--session",
                "preview",
            ])
            .env("XDG_RUNTIME_DIR", &runtime)
            .output()
            .expect("push stack entry");
        assert!(output.status.success());
    }

    let session_file = runtime.join("dx-sessions/preview.json");
    let before = fs::read(&session_file).expect("read session before preview");
    let preview = common::dx()
        .args(["stack", "back", "--preview", "--session", "preview"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .output()
        .expect("preview undo");
    assert!(preview.status.success());
    common::assert_same_path(String::from_utf8_lossy(&preview.stdout).trim(), &a);
    assert_eq!(
        fs::read(&session_file).expect("read session after preview"),
        before
    );
}

#[test]
fn explicit_stack_session_selects_only_the_requested_file() {
    for before in [true, false] {
        for env in [Some("other"), None] {
            for action in ["push", "back", "forward"] {
                for preview in [false, true] {
                    if preview && action == "push" {
                        continue;
                    }
                    let temp = common::temp_dir("stack-session-position");
                    let runtime = temp.path().join("runtime");
                    let dir = |name: &str| {
                        let path = temp.path().join(name);
                        fs::create_dir(&path).unwrap();
                        common::canonical(&path)
                    };
                    let mut expected = SessionStack {
                        cwd: Some(dir("current")),
                        undo: vec![dir("previous")],
                        redo: vec![dir("next")],
                    };
                    let other = SessionStack {
                        cwd: Some(dir("other-current")),
                        undo: vec![dir("other-previous")],
                        redo: vec![dir("other-next")],
                    };
                    common::write_session(&runtime, "selected", &expected);
                    common::write_session(&runtime, "other", &other);
                    let selected_file = runtime.join("dx-sessions/selected.json");
                    let other_file = runtime.join("dx-sessions/other.json");
                    let selected_bytes = fs::read(&selected_file).unwrap();
                    let other_bytes = fs::read(&other_file).unwrap();

                    let mut cmd = common::dx();
                    cmd.env("XDG_RUNTIME_DIR", &runtime)
                        .env_remove("DX_SESSION");
                    if let Some(id) = env {
                        cmd.env("DX_SESSION", id);
                    }
                    cmd.arg("stack");
                    if before {
                        cmd.args(["--session", "selected"]);
                    }
                    cmd.arg(action);
                    let destination = match action {
                        "push" => {
                            let path = dir("new");
                            cmd.arg(&path);
                            expected.push(path).unwrap()
                        }
                        "back" => expected.undo().unwrap(),
                        "forward" => expected.redo().unwrap(),
                        _ => unreachable!(),
                    };
                    if preview {
                        cmd.arg("--preview");
                    }
                    if !before {
                        cmd.args(["--session", "selected"]);
                    }
                    let output = cmd.output().unwrap();
                    assert!(output.status.success(), "{cmd:?}: {output:?}");
                    assert_eq!(fs::read(&other_file).unwrap(), other_bytes, "{cmd:?}");
                    common::assert_same_path(
                        String::from_utf8_lossy(&output.stdout).trim(),
                        destination,
                    );
                    if preview {
                        assert_eq!(fs::read(&selected_file).unwrap(), selected_bytes);
                    } else {
                        assert_eq!(read_session(&selected_file), expected);
                    }
                }
            }
        }
    }
}

#[test]
fn matching_and_blank_stack_session_ids_select_the_non_blank_id_or_environment() {
    for (parent, child, expected) in [
        ("same", "same", "same"),
        ("same", " ", "same"),
        ("", "same", "same"),
        (" ", "", "fallback"),
    ] {
        let temp = common::temp_dir("stack-session-pair");
        let runtime = temp.path().join("runtime");
        common::create_private_dir(&runtime);
        let path = common::canonical(temp.path());
        let output = common::dx()
            .args(["stack", "--session", parent, "push", "--session", child])
            .arg(&path)
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("DX_SESSION", "fallback")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let sessions = runtime.join("dx-sessions");
        assert_eq!(
            read_session(&sessions.join(format!("{expected}.json"))).cwd,
            Some(path)
        );
        let other = if expected == "same" {
            "fallback"
        } else {
            "same"
        };
        assert!(!sessions.join(format!("{other}.json")).exists());
    }
}

#[test]
fn conflicting_stack_sessions_fail_before_writing() {
    let temp = common::temp_dir("stack-session-conflict");
    let runtime = temp.path().join("runtime");
    common::create_private_dir(&runtime);
    for (action, preview) in [
        ("push", false),
        ("back", false),
        ("back", true),
        ("forward", false),
        ("forward", true),
    ] {
        let mut cmd = common::dx();
        cmd.args(["stack", "--session", "first", action, "--session", "second"]);
        if action == "push" {
            cmd.arg(temp.path());
        } else if preview {
            cmd.arg("--preview");
        }
        let output = cmd
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("DX_SESSION", "third")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&output.stderr).trim(),
            "dx stack: conflicting --session IDs before and after the stack subcommand"
        );
        assert!(!runtime.join("dx-sessions").exists());
    }
}

#[test]
fn missing_session_id_returns_error() {
    let temp = common::temp_dir("stacks-missing-session");
    let runtime = temp.path().join("runtime");
    common::create_private_dir(&runtime);

    let target = temp.path().join("target");
    fs::create_dir_all(&target).expect("create target");
    let target = common::canonical(&target);

    let output = common::dx()
        .args(["stack", "push", target.to_str().expect("utf8 path")])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("run dx stack push");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).trim().is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing session id"));
}

#[test]
fn dx_session_env_is_used_and_cli_flag_overrides() {
    let temp = common::temp_dir("stacks-session-source");
    let runtime = temp.path().join("runtime");
    common::create_private_dir(&runtime);

    let env_dir = temp.path().join("env-dir");
    let cli_dir = temp.path().join("cli-dir");
    fs::create_dir_all(&env_dir).expect("create env dir");
    fs::create_dir_all(&cli_dir).expect("create cli dir");

    let env_dir = common::canonical(&env_dir);
    let cli_dir = common::canonical(&cli_dir);

    let by_env = common::dx()
        .args(["stack", "push", env_dir.to_str().expect("utf8 path")])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("DX_SESSION", "env-session")
        .current_dir(temp.path())
        .output()
        .expect("push by env session");
    assert!(by_env.status.success());

    let by_cli = common::dx()
        .args([
            "stack",
            "push",
            cli_dir.to_str().expect("utf8 path"),
            "--session",
            "cli-session",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("DX_SESSION", "env-session")
        .current_dir(temp.path())
        .output()
        .expect("push by cli session");
    assert!(by_cli.status.success());

    let env_state = read_session(&runtime.join("dx-sessions").join("env-session.json"));
    let cli_state = read_session(&runtime.join("dx-sessions").join("cli-session.json"));

    assert_eq!(env_state.cwd, Some(env_dir));
    assert_eq!(cli_state.cwd, Some(cli_dir));
}

fn fallback_command(root: &Path) -> std::process::Command {
    #[cfg(unix)]
    let mut cmd = {
        let mut cmd = common::command("/bin/sh");
        cmd.args(["-c", "umask 000; exec \"$@\"", "sh"])
            .arg(common::dx_bin());
        cmd
    };
    #[cfg(windows)]
    let mut cmd = common::dx();
    set_fallback_paths(&mut cmd, root);
    cmd
}

fn set_fallback_paths(cmd: &mut std::process::Command, root: &Path) {
    cmd.current_dir(root)
        .env_remove("XDG_RUNTIME_DIR")
        .env("HOME", root)
        .env("USERPROFILE", root)
        .env("LOCALAPPDATA", root.join("local"))
        .env("TMPDIR", root)
        .env("TEMP", root)
        .env("TMP", root)
        .env("DX_SESSION", "fallback");
}

#[test]
fn session_directory_prefers_runtime_and_checks_platform_fallbacks() {
    let temp = common::temp_dir("session-directory");
    let root = temp.path();
    let check = |runtime: bool, profile: Option<&Path>, expected: &Path| {
        let mut cmd = common::command(std::env::current_exe().unwrap());
        set_fallback_paths(&mut cmd, root);
        if runtime {
            cmd.env("XDG_RUNTIME_DIR", root.join("runtime"));
        }
        if let Some(profile) = profile {
            cmd.env("LOCALAPPDATA", profile);
        } else {
            cmd.env_remove("LOCALAPPDATA");
        }
        let output = cmd
            .env("DX_EXPECTED_DIRECTORY", expected)
            .args([
                "--ignored",
                "--exact",
                "check_session_directory",
                "--nocapture",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("session-directory-checked"));
    };
    let local = root.join("local");
    check(true, Some(&local), &root.join("runtime/dx-sessions"));
    #[cfg(unix)]
    check(false, Some(&local), &fallback_dir(root));
    #[cfg(windows)]
    {
        check(false, Some(&local), &local.join("dx-sessions-local"));
        check(false, Some(Path::new("relative")), Path::new(""));
        check(false, None, Path::new(""));
    }
}

#[test]
#[ignore = "run by session_directory_prefers_runtime_and_checks_platform_fallbacks"]
fn check_session_directory() {
    let Some(expected) = std::env::var_os("DX_EXPECTED_DIRECTORY") else {
        return;
    };
    assert_eq!(
        dx::stacks::storage::session_directory(),
        Path::new(&expected)
    );
    println!("session-directory-checked");
}

#[cfg(unix)]
fn fallback_dir(root: &Path) -> std::path::PathBuf {
    use std::os::unix::fs::MetadataExt;
    root.join(format!("dx-sessions-{}", root.metadata().unwrap().uid()))
}

#[test]
fn private_fallback_leaves_legacy_sessions_untouched() {
    let temp = common::temp_dir("private-fallback");
    let root = temp.path();
    let legacy = root.join("dx-sessions");
    fs::create_dir(&legacy).unwrap();
    fs::write(legacy.join("fallback.json"), "legacy").unwrap();
    #[cfg(unix)]
    let dir = {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(root, fs::Permissions::from_mode(0o1777)).unwrap();
        fallback_dir(root)
    };
    #[cfg(windows)]
    let dir = {
        fs::create_dir(root.join("local")).unwrap();
        root.join("local/dx-sessions-local")
    };
    let query = fallback_command(root)
        .args(["complete", "recents"])
        .output()
        .unwrap();
    assert!(query.status.success() && query.stdout.is_empty());
    assert!(!dir.exists());
    let push = fallback_command(root)
        .args(["stack", "push"])
        .arg(root)
        .output()
        .unwrap();
    assert!(push.status.success(), "{push:?}");
    read_session(&dir.join("fallback.json"));
    assert_eq!(
        fs::read_to_string(legacy.join("fallback.json")).unwrap(),
        "legacy"
    );
    assert!(!legacy.join(".last-cleanup").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(dir.metadata().unwrap().mode() & 0o777, 0o700);
        for name in ["fallback.json", ".last-cleanup"] {
            assert_eq!(dir.join(name).metadata().unwrap().mode() & 0o777, 0o600);
        }
    }
}

#[cfg(unix)]
#[test]
fn unsafe_fallback_is_not_read_written_or_swept() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    for case in ["link", "permissions", "parent", "file"] {
        let temp = common::temp_dir(case);
        let root = temp.path();
        let dir = fallback_dir(root);
        let target = root.join("target");
        fs::create_dir(&target).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o700)).unwrap();
        match case {
            "link" => symlink(&target, &dir).unwrap(),
            "file" => fs::write(&dir, "not a directory").unwrap(),
            _ => {
                fs::rename(&target, &dir).unwrap();
                let unsafe_path = if case == "parent" { root } else { &dir };
                fs::set_permissions(unsafe_path, fs::Permissions::from_mode(0o777)).unwrap();
            }
        }
        if case != "file" {
            let stale = dir.join("old.json");
            fs::write(&stale, "preserve").unwrap();
            fs::set_permissions(&stale, fs::Permissions::from_mode(0o600)).unwrap();
            fs::File::open(&stale)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH)
                .unwrap();
            dx::stacks::storage::cleanup_stale(&dir, std::time::Duration::ZERO);
            assert!(stale.exists(), "{case}");
        }
        let query = fallback_command(root)
            .args(["complete", "recents"])
            .output()
            .unwrap();
        assert!(query.status.success() && query.stdout.is_empty(), "{case}");
        let push = fallback_command(root)
            .args(["stack", "push"])
            .arg(root)
            .output()
            .unwrap();
        assert!(!push.status.success(), "{case}");
        assert!(!dir.join(".last-cleanup").exists());
        assert!(!dir.join("fallback.json").exists());
    }
}

#[cfg(unix)]
#[test]
fn fallback_rejects_linked_history_and_skips_linked_marker() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let temp = common::temp_dir("linked-history");
    let root = temp.path();
    let dir = fallback_dir(root);
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let outside = root.join("outside");
    fs::write(&outside, r#"{"undo":[],"redo":[]}"#).unwrap();
    fs::set_permissions(&outside, fs::Permissions::from_mode(0o600)).unwrap();
    fs::File::open(&outside)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    for name in ["fallback.json", ".last-cleanup"] {
        symlink(&outside, dir.join(name)).unwrap();
    }
    let push = fallback_command(root)
        .args(["stack", "push"])
        .arg(root)
        .output()
        .unwrap();
    assert!(!push.status.success());
    assert!(dir.join("fallback.json").is_symlink());
    assert!(dir.join(".last-cleanup").is_symlink());
    assert_eq!(
        fs::read_to_string(outside).unwrap(),
        r#"{"undo":[],"redo":[]}"#
    );
}

#[cfg(unix)]
#[test]
fn unsafe_xdg_is_not_read_written_or_swept() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    for case in [
        "shared",
        "parent-dir",
        "runtime-link",
        "session-link",
        "session-mode",
        "file-mode",
    ] {
        let temp = common::temp_dir(case);
        let root = temp.path();
        let runtime = root.join("runtime");
        let dir = runtime.join("dx-sessions");
        fs::create_dir_all(&dir).unwrap();
        let planted = root.join("planted");
        fs::create_dir(&planted).unwrap();
        let mut state = SessionStack::default();
        state.push(planted).unwrap();
        state.push(root.to_owned()).unwrap();
        common::write_session(&runtime, "fallback", &state);
        let history = dir.join("fallback.json");
        let before = fs::read(&history).unwrap();
        let mode = |path: &Path, bits| {
            fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap()
        };
        mode(root, 0o700);
        mode(&runtime, 0o700);
        mode(&dir, 0o755);
        mode(&history, 0o644);
        let mut xdg = runtime.clone();
        match case {
            "shared" | "parent-dir" => {
                mode(&runtime, 0o1777);
                if case == "parent-dir" {
                    xdg = dir.join("..");
                }
            }
            "runtime-link" => {
                xdg = root.join("alias");
                symlink(&runtime, &xdg).unwrap();
            }
            "session-link" => {
                fs::rename(&dir, root.join("outside")).unwrap();
                symlink(root.join("outside"), &dir).unwrap();
            }
            "session-mode" => mode(&dir, 0o775),
            _ => mode(&history, 0o666),
        }
        let query = fallback_command(root)
            .env("XDG_RUNTIME_DIR", &xdg)
            .args(["complete", "recents"])
            .output()
            .unwrap();
        assert!(
            query.status.success() && query.stdout.is_empty(),
            "{case}: {query:?}"
        );
        let push = fallback_command(root)
            .env("XDG_RUNTIME_DIR", &xdg)
            .args(["stack", "push"])
            .arg(&runtime)
            .output()
            .unwrap();
        assert!(!push.status.success(), "{case}");
        fs::File::open(&history)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH)
            .unwrap();
        dx::stacks::storage::cleanup_stale(&xdg.join("dx-sessions"), std::time::Duration::ZERO);
        assert_eq!(fs::read(&history).unwrap(), before, "{case}");
        assert!(!dir.join(".last-cleanup").exists(), "{case}");
        assert!(!fallback_dir(root).exists());
    }
}

#[cfg(unix)]
#[test]
fn shared_runtime_stays_empty_and_private_runtime_accepts_old_session_modes() {
    use std::os::unix::fs::PermissionsExt;
    let temp = common::temp_dir("xdg-modes");
    let root = temp.path();
    let dir = root.join("dx-sessions");
    let command = || {
        let mut cmd = fallback_command(root);
        cmd.env("XDG_RUNTIME_DIR", root);
        cmd
    };
    fs::set_permissions(root, fs::Permissions::from_mode(0o1777)).unwrap();
    assert!(
        command()
            .args(["complete", "recents"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        !command()
            .args(["stack", "push"])
            .arg(root)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!dir.exists());
    fs::set_permissions(root, fs::Permissions::from_mode(0o700)).unwrap();
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        command()
            .args(["stack", "push"])
            .arg(root)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(dir.metadata().unwrap().permissions().mode() & 0o777, 0o755);
    assert_eq!(
        dir.join("fallback.json")
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}

#[cfg(windows)]
#[test]
fn profile_fallback_rejects_junctions() {
    for link in [
        r"local",
        r"local\dx-sessions-local",
        r"local\dx-sessions-local\fallback.json",
    ] {
        let temp = common::temp_dir("profile-junction");
        let root = temp.path();
        let target = root.join("outside");
        let junction = root.join(link);
        fs::create_dir(&target).unwrap();
        fs::create_dir_all(junction.parent().unwrap()).unwrap();
        let result = common::command("cmd.exe")
            .current_dir(root)
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&target)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let query = fallback_command(root)
            .args(["complete", "recents"])
            .output()
            .unwrap();
        assert!(query.status.success() && query.stdout.is_empty());
        let push = fallback_command(root)
            .args(["stack", "push"])
            .arg(root)
            .output()
            .unwrap();
        assert!(!push.status.success());
        assert!(target.read_dir().unwrap().next().is_none());
    }
}

#[cfg(windows)]
#[test]
fn missing_profile_does_not_use_temp_or_cwd() {
    let temp = common::temp_dir("missing-profile");
    let push = fallback_command(temp.path())
        .env_remove("LOCALAPPDATA")
        .env_remove("USERPROFILE")
        .args(["stack", "push"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(!push.status.success());
    assert!(!temp.path().join("dx-sessions").exists());
    assert!(!temp.path().join("fallback.json").exists());
}

#[test]
fn undo_with_target_jumps_multiple_entries() {
    let temp = common::temp_dir("stacks-undo-target");
    let runtime = temp.path().join("runtime");
    common::create_private_dir(&runtime);

    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let c = temp.path().join("c");
    let d = temp.path().join("d");
    for dir in [&a, &b, &c, &d] {
        fs::create_dir_all(dir).expect("create dir");
    }
    let a = common::canonical(&a);
    let b = common::canonical(&b);
    let c = common::canonical(&c);
    let d = common::canonical(&d);

    // push a -> b -> c -> d
    for dir in [&a, &b, &c, &d] {
        let out = common::dx()
            .args([
                "stack",
                "push",
                dir.to_str().unwrap(),
                "--session",
                "target1",
            ])
            .env("XDG_RUNTIME_DIR", &runtime)
            .env_remove("DX_SESSION")
            .output()
            .unwrap();
        assert!(out.status.success());
    }

    // undo --target a (should consume c, b, reach a)
    let undo = common::dx()
        .args([
            "stack",
            "back",
            "--session",
            "target1",
            "--target",
            a.to_str().unwrap(),
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .output()
        .unwrap();
    assert!(undo.status.success());
    assert_eq!(
        String::from_utf8_lossy(&undo.stdout).trim(),
        a.display().to_string()
    );

    // verify session state: cwd=a, undo=[], redo=[d, c, b] (each undo pushes old cwd onto redo)
    let state = read_session(&runtime.join("dx-sessions").join("target1.json"));
    assert_eq!(state.cwd, Some(a));
    assert!(state.undo.is_empty());
    assert_eq!(state.redo, vec![d.clone(), c.clone(), b.clone()]);
}

#[test]
fn redo_with_target_jumps_multiple_entries() {
    let temp = common::temp_dir("stacks-redo-target");
    let runtime = temp.path().join("runtime");
    common::create_private_dir(&runtime);

    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let c = temp.path().join("c");
    for dir in [&a, &b, &c] {
        fs::create_dir_all(dir).expect("create dir");
    }
    let a = common::canonical(&a);
    let b = common::canonical(&b);
    let c = common::canonical(&c);

    // push a -> b -> c
    for dir in [&a, &b, &c] {
        let out = common::dx()
            .args([
                "stack",
                "push",
                dir.to_str().unwrap(),
                "--session",
                "target2",
            ])
            .env("XDG_RUNTIME_DIR", &runtime)
            .env_remove("DX_SESSION")
            .output()
            .unwrap();
        assert!(out.status.success());
    }

    // undo --target a (go back to beginning)
    let undo = common::dx()
        .args([
            "stack",
            "back",
            "--session",
            "target2",
            "--target",
            a.to_str().unwrap(),
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .output()
        .unwrap();
    assert!(
        undo.status.success(),
        "undo setup failed: {}",
        String::from_utf8_lossy(&undo.stderr)
    );

    // redo --target c (skip b, jump to c)
    let redo = common::dx()
        .args([
            "stack",
            "forward",
            "--session",
            "target2",
            "--target",
            c.to_str().unwrap(),
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .output()
        .unwrap();
    assert!(redo.status.success());
    assert_eq!(
        String::from_utf8_lossy(&redo.stdout).trim(),
        c.display().to_string()
    );

    // verify: cwd=c, undo=[a, b], redo=[]
    let state = read_session(&runtime.join("dx-sessions").join("target2.json"));
    assert_eq!(state.cwd, Some(c));
    assert_eq!(state.undo, vec![a, b]);
    assert!(state.redo.is_empty());
}

#[test]
fn undo_with_unreachable_target_fails() {
    let temp = common::temp_dir("stacks-undo-unreachable");
    let runtime = temp.path().join("runtime");
    common::create_private_dir(&runtime);

    let a = temp.path().join("a");
    let b = temp.path().join("b");
    for dir in [&a, &b] {
        fs::create_dir_all(dir).expect("create dir");
    }
    let a = common::canonical(&a);
    let b = common::canonical(&b);

    // push a -> b
    for dir in [&a, &b] {
        let out = common::dx()
            .args([
                "stack",
                "push",
                dir.to_str().unwrap(),
                "--session",
                "target3",
            ])
            .env("XDG_RUNTIME_DIR", &runtime)
            .env_remove("DX_SESSION")
            .output()
            .unwrap();
        assert!(out.status.success());
    }

    let missing = temp.path().join("nonexistent/path");
    // undo --target missing path should fail
    let undo = common::dx()
        .args([
            "stack",
            "back",
            "--session",
            "target3",
            "--target",
            missing.to_str().expect("utf8 path"),
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .output()
        .unwrap();
    assert!(!undo.status.success());
    assert!(String::from_utf8_lossy(&undo.stderr).contains("target not reachable"));
}

#[test]
fn stack_list_plain_supports_directions_and_ordering() {
    let temp = common::temp_dir("stacks-list-plain");
    let runtime = temp.path().join("runtime");

    let cwd = temp.path().join("x");
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let c = temp.path().join("c");
    let d = temp.path().join("d");
    let state = SessionStack {
        cwd: Some(cwd),
        undo: vec![a.clone(), b.clone()],
        redo: vec![c.clone(), d.clone()],
    };
    common::write_session(&runtime, "list1", &state);

    let both = common::dx()
        .args([
            "stack",
            "--list",
            "--direction",
            "both",
            "--session",
            "list1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("list both");
    assert!(both.status.success());
    assert_eq!(
        String::from_utf8_lossy(&both.stdout),
        format!(
            "{}\n{}\n{}\n{}\n",
            b.display(),
            a.display(),
            d.display(),
            c.display()
        )
    );

    let undo = common::dx()
        .args([
            "stack",
            "--list",
            "--direction",
            "back",
            "--session",
            "list1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("list undo");
    assert!(undo.status.success());
    assert_eq!(
        String::from_utf8_lossy(&undo.stdout),
        format!("{}\n{}\n", b.display(), a.display())
    );

    let redo = common::dx()
        .args([
            "stack",
            "--list",
            "--direction",
            "forward",
            "--session",
            "list1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("list redo");
    assert!(redo.status.success());
    assert_eq!(
        String::from_utf8_lossy(&redo.stdout),
        format!("{}\n{}\n", d.display(), c.display())
    );
}

#[test]
fn stack_list_json_and_read_only_contract() {
    let temp = common::temp_dir("stacks-list-json");
    let runtime = temp.path().join("runtime");

    let cwd = temp.path().join("x");
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let state = SessionStack {
        cwd: Some(cwd),
        undo: vec![a.clone(), b.clone()],
        redo: Vec::new(),
    };
    common::write_session(&runtime, "list2", &state);
    let session_file = runtime.join("dx-sessions/list2.json");

    let before = fs::read(&session_file).expect("read before bytes");

    let out = common::dx()
        .args([
            "stack",
            "--list",
            "--direction",
            "back",
            "--json",
            "--session",
            "list2",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .current_dir(temp.path())
        .output()
        .expect("list json");
    assert!(out.status.success());

    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("parse json output");
    let items = parsed.as_array().expect("json array");
    for (item, (path, rank)) in items.iter().zip([
        (b.display().to_string(), 1_u64),
        (a.display().to_string(), 2_u64),
    ]) {
        let object = item.as_object().expect("stack item object");
        assert_eq!(object.len(), 3, "stack item must have exactly three keys");
        assert_eq!(
            object.get("path").and_then(serde_json::Value::as_str),
            Some(path.as_str())
        );
        assert!(
            object
                .get("label")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|label| !label.is_empty())
        );
        assert_eq!(
            object.get("rank").and_then(serde_json::Value::as_u64),
            Some(rank)
        );
    }

    let after = fs::read(&session_file).expect("read after bytes");
    assert_eq!(before, after, "stack --list must not mutate session file");
}

#[test]
fn stack_clear_scope_idempotent_and_preserves_cwd() {
    let temp = common::temp_dir("stacks-clear");
    let runtime = temp.path().join("runtime");

    let cwd = temp.path().join("x");
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    let c = temp.path().join("c");
    let state = SessionStack {
        cwd: Some(cwd.clone()),
        undo: vec![a, b],
        redo: vec![c.clone()],
    };
    common::write_session(&runtime, "clear1", &state);
    let session_file = runtime.join("dx-sessions/clear1.json");

    let clear_undo = common::dx()
        .args([
            "stack",
            "--clear",
            "--direction",
            "back",
            "--session",
            "clear1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .output()
        .expect("clear undo");
    assert!(clear_undo.status.success());
    assert!(String::from_utf8_lossy(&clear_undo.stdout).is_empty());

    let mid = read_session(&session_file);
    assert_eq!(mid.cwd, Some(cwd.clone()));
    assert!(mid.undo.is_empty());
    assert_eq!(mid.redo, vec![c]);

    let clear_undo_again = common::dx()
        .args([
            "stack",
            "--clear",
            "--direction",
            "back",
            "--session",
            "clear1",
        ])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .output()
        .expect("clear undo again");
    assert!(clear_undo_again.status.success());

    let clear_both = common::dx()
        .args(["stack", "--clear", "--session", "clear1"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env_remove("DX_SESSION")
        .output()
        .expect("clear both");
    assert!(clear_both.status.success());

    let end = read_session(&session_file);
    assert_eq!(end.cwd, Some(cwd));
    assert!(end.undo.is_empty());
    assert!(end.redo.is_empty());
}

/// `dx stack --list --json` and `dx complete stack --json` share a formatter, so
/// they must stay byte-identical. They print through different call sites, which
/// is exactly how they diverged before.
#[test]
fn stack_list_json_matches_complete_json_bytes() {
    let temp = common::temp_dir("stack-json-parity");
    let session = "stack-json-parity";
    let first = temp.path().join("first");
    let second = temp.path().join("second");
    for dir in [&first, &second] {
        fs::create_dir_all(dir).expect("create dir");
    }

    for dir in [&first, &second] {
        let push = common::dx()
            .args(["stack", "push", dir.to_str().expect("utf8 path")])
            .env("DX_SESSION", session)
            .env("XDG_RUNTIME_DIR", temp.path())
            .current_dir(temp.path())
            .output()
            .expect("run stack push");
        assert!(push.status.success());
    }

    let from_stack = common::dx()
        .args(["stack", "--list", "--direction", "back", "--json"])
        .env("DX_SESSION", session)
        .env("XDG_RUNTIME_DIR", temp.path())
        .current_dir(temp.path())
        .output()
        .expect("run stack list json");

    let from_complete = common::dx()
        .args(["complete", "stack", "--direction", "back", "--json"])
        .env("DX_SESSION", session)
        .env("XDG_RUNTIME_DIR", temp.path())
        .current_dir(temp.path())
        .output()
        .expect("run complete stack json");

    assert!(from_stack.status.success());
    assert!(from_complete.status.success());
    assert_eq!(from_stack.stdout, from_complete.stdout);
}
