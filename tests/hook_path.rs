mod common;

use std::{fs, path::Path, process::Output};

fn checked(root: &Path, args: &[&str]) -> Output {
    common::dx()
        .current_dir(root)
        .env("XDG_RUNTIME_DIR", root)
        .env("DX_SESSION", "test")
        .arg("--hook-path")
        .args(args)
        .output()
        .unwrap()
}

fn rejected(output: Output) {
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert!(output.stdout.is_empty());
}

#[test]
fn hook_syntax_errors_and_help_never_emit_a_destination() {
    let tmp = common::temp_dir("hook-syntax");
    for args in [
        &[][..],
        &["--help"],
        &["--version"],
        &["help", "resolve"],
        &["resolve", "--help"],
        &["resolve"],
        &["resolve", "--list", "x"],
        &["complete", "paths", "x"],
        &["complete", "frecents", "--limit", "1"],
        &["bookmarks"],
        &["stack", "--list"],
        &["stack", "--clear", "back"],
    ] {
        let out = checked(tmp.path(), args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    for flag in ["--help", "--version"] {
        let ordinary = common::dx().arg(flag).output().unwrap();
        assert!(ordinary.status.success());
        assert!(!ordinary.stdout.is_empty());
        let path = tmp.path().join(flag);
        fs::create_dir(&path).unwrap();
        let out = checked(tmp.path(), &["resolve", "--", flag]);
        assert!(out.status.success(), "{out:?}");
        let stdout = std::str::from_utf8(&out.stdout).unwrap();
        let destination = stdout.strip_suffix('\n').expect("missing final LF");
        assert!(!destination.contains(['\r', '\n']));
        let actual = Path::new(destination);
        assert!(actual.is_absolute());
        assert!(destination.ends_with(flag));
        // Windows may report the working directory using short names.
        assert_eq!(common::canonical(actual), common::canonical(&path));
    }
}

#[test]
fn checked_steps_preserve_spaces_and_commit_only_after_preview() {
    let tmp = common::temp_dir("hook-steps");
    let root = tmp.path();
    let file = root.join("dx-sessions/test.json");
    let a = root.join("a ü  ");
    let b = root.join("b  ");
    let c = root.join("c  ");
    let expect = |args: &[&str], path: &Path| {
        let out = checked(root, args);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, format!("{}\n", path.display()).as_bytes());
    };
    for path in [&a, &b, &c] {
        expect(&["stack", "push", "--", path.to_str().unwrap()], path);
    }
    let before = fs::read(&file).unwrap();
    let target = a.to_str().unwrap();
    expect(&["stack", "back", "--target", target, "--preview"], &a);
    assert_eq!(fs::read(&file).unwrap(), before);
    expect(&["stack", "back", "--target", target], &a);
    let state =
        || serde_json::from_slice::<dx::internal::SessionStack>(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(state().redo, [c.as_path(), b.as_path()]);
    expect(&["stack", "forward"], &b);
    assert_eq!(state().cwd.as_ref(), Some(&b));
    expect(&["stack", "forward", "--target", c.to_str().unwrap()], &c);
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn unsafe_first_match_and_stack_writes_fail_without_changing_history() {
    let tmp = common::temp_dir("checked");
    let root = tmp.path();
    let file = root.join("dx-sessions/test.json");
    let bad = root.join("match\nx");
    let safe = root.join("match ü  ");
    let data = serde_json::json!({"cwd":root,"undo":[safe,bad],"redo":[bad]});
    let before = serde_json::to_vec_pretty(&data).unwrap();
    use std::io::Write;
    common::create_session_file(root, "test")
        .write_all(&before)
        .unwrap();
    let path = bad.to_str().unwrap();
    rejected(checked(root, &["complete", "recents", "match"]));
    rejected(checked(root, &["stack", "push", path]));
    assert_eq!(fs::read(&file).unwrap(), before);
    let missing = checked(root, &["complete", "recents", "absent"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    for direction in ["back", "forward"] {
        rejected(checked(root, &["navigate", direction, "1"]));
        for options in [
            &[][..],
            &["--preview"],
            &["--target", path],
            &["--target", path, "--preview"],
        ] {
            rejected(checked(
                root,
                &[&["stack", direction][..], options].concat(),
            ));
            assert_eq!(fs::read(&file).unwrap(), before);
        }
    }
    for args in [
        ["complete", "recents", "ü"],
        ["navigate", "back", "2"],
        ["stack", "push", safe.to_str().unwrap()],
    ] {
        let output = checked(root, &args);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stdout, format!("{}\n", safe.display()).as_bytes());
    }
}

#[cfg(unix)]
#[test]
fn resolve_checks_the_selected_directory_only_in_hook_mode() {
    let tmp = common::temp_dir("resolve");
    for name in ["bad\rname", "bad\n"] {
        let child = tmp.path().join(name).join("child");
        fs::create_dir_all(&child).unwrap();
        rejected(checked(&child, &["navigate", "up"]));
        rejected(checked(tmp.path(), &["resolve", name]));
        let out = common::dx()
            .current_dir(tmp.path())
            .args(["resolve", name, "--json"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(json["path"].as_str().unwrap().ends_with(name));
    }
}

#[cfg(unix)]
#[test]
fn frecents_requires_one_intact_provider_record() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = common::path_temp_dir("provider");
    let bin = tmp.path().join("zoxide");
    fs::write(
        &bin,
        r#"#!/bin/sh
[ "$1" = --version ] && exit 0
[ "$#" = 3 ] && [ "$*" = 'query -- two words' ] || exit 1
/bin/cat record
"#,
    )
    .unwrap();
    fs::set_permissions(bin, fs::Permissions::from_mode(0o755)).unwrap();
    let query = |bytes: &[u8]| {
        fs::write(tmp.path().join("record"), bytes).unwrap();
        common::dx()
            .env("PATH", tmp.path())
            .current_dir(tmp.path())
            .args(["--hook-path", "complete", "frecents", " two words "])
            .output()
            .unwrap()
    };
    for record in [
        b"/a\n/b\n".as_slice(),
        b"/bad\xff\n",
        b"/bad\n\n",
        b"/bad\r\n",
        b"/bad\0x\n",
        b"relative\n",
    ] {
        rejected(query(record));
    }
    let empty = query(b"");
    assert_eq!(empty.status.code(), Some(1));
    assert!(empty.stdout.is_empty());
    let valid = "/a ü  \n".as_bytes();
    assert_eq!(query(valid).stdout, valid);
}
