#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

fn compare(shell: &str, options: &[&str]) {
    if !common::optional_tool_available(shell) {
        return;
    }
    let fixture = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let root = common::canonical(fixture.path());
    for dir in [
        "logical/projects",
        "other",
        "target/sub/child",
        "target/projects-other",
        "logical/logical",
        "logical/-dir",
        "lookup/proj",
        "logical/real/deep",
        "logical/real/projects",
        "logical/collision-in-logical",
        "target/coll",
        "logical/twinname",
        "target/twinname",
        "logical/+1foo",
        "logical/unsafe\nname",
        "lookup/unsafe",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    symlink(root.join("target/sub"), root.join("logical/link")).unwrap();
    symlink(root.join("logical/real"), root.join("alias")).unwrap();
    let hook = common::dx().args(["init", shell]).output().unwrap();
    assert!(hook.status.success());
    fs::write(root.join("hook"), hook.stdout).unwrap();
    // Observe pushes without replacing the resolver or sharing a session file.
    let shim = root.join("dx");
    fs::write(
        &shim,
        r#"#!/bin/sh
if [ "$1 $2 $3 $4" = '--hook-path stack push --' ]; then
    printf '%s\n' "$5" >> "$ROOT/visits"
    exit 0
fi
exec "$REAL_DX" "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(shim, fs::Permissions::from_mode(0o755)).unwrap();
    // Let the host find the shell, then restrict command lookup to the fixture.
    let fixture_path = std::env::join_paths([&root])
        .expect("native cd fixture requires a checkout path without ':'");
    let set_path = if shell == "fish" {
        "set -gx PATH \"$FIXTURE_PATH\""
    } else {
        "export PATH=\"$FIXTURE_PATH\""
    };
    let visits = root.join("visits");
    let mut failures = Vec::new();
    let mut cases: Vec<_> = [
        ("logical", "", ""),
        ("logical", "projects extra", "projects extra"),
        ("logical", "proj extra", "proj extra"),
        ("logical", "-- proj extra", "-- proj extra"),
        ("logical", "logical other", "logical other"),
        ("logical", "projects extra third", "projects extra third"),
        ("logical/link", "..", ".."),
        ("logical/link", ".", "."),
        ("logical/link", "../projects", "../projects"),
        ("logical/link", "../proj", "../projects"),
        ("logical/link", "-L ../proj", "-L ../projects"),
        ("logical/link", "-P ../proj", "-P ../projects-other"),
        ("logical/link", "-- ../proj", "-- ../projects"),
        ("logical/link/child", "../../proj", "../../projects"),
        ("logical/link/child", "..//.//..//proj", "../../projects"),
        ("alias/deep", "../proj", "../projects"),
        // Bash and Zsh accept the physical match, but Fish needs the abbreviation.
        (
            "logical/link",
            "../coll",
            if shell == "fish" {
                "../collision-in-logical"
            } else {
                "../coll"
            },
        ),
        ("logical", "+1f", "+1foo"),
        ("logical", "-P ./link/../projects", "-P ./link/../projects"),
        ("logical", "-P ./link/../coll", "-P ./link/../coll"),
        ("logical/link/child", "..//..//proj", "..//..//projects"),
        (
            "logical/link/child",
            "-L ..///..//proj",
            "-L ..///..//projects",
        ),
        (
            "logical/link/child",
            "-P ..//..///proj",
            "-P ..//..///projects-other",
        ),
        ("logical/link", "child", "child"),
        ("logical/link", "-L child", "-L child"),
        ("logical/link", "-P child", "-P child"),
        ("logical/link", "-L ..", "-L .."),
        ("logical/link", "-P ..", "-P .."),
        ("logical", "-P link/..", "-P link/.."),
        ("logical/link", "-- ..", "-- .."),
        ("logical", "-- -dir", "-- -dir"),
        ("logical", "-- -di", "-- -di"),
        ("logical", "-", "-"),
        ("logical", "missing", "missing"),
        ("logical", "proj", "projects"),
        ("logical/logical", "../proj", "../projects"),
        ("logical", "-- proj", "-- projects"),
        ("logical", "-P proj", "-P projects"),
    ]
    .into_iter()
    .map(|(start, args, native)| (start, args, native, "", ""))
    .collect();
    let cdpath = if shell == "fish" {
        "set -gx CDPATH \"$ROOT/lookup\""
    } else {
        "CDPATH=\"$ROOT/lookup\""
    };
    cases.push(("logical", "proj", "proj", "", cdpath));
    cases.push(("logical", "proje", "projects", "", cdpath));
    // A checked refusal must not retry the otherwise valid CDPATH match.
    cases.push(("logical", "unsafe", ".", "", cdpath));
    if shell == "zsh" {
        cases.push(("logical", "+1", "+1", "", "setopt autopushd"));
        for option in [
            "",
            "setopt chasedots",
            "setopt chaselinks",
            "setopt chaselinks chasedots",
        ] {
            for (short, full) in [
                ("../twin", "../twinname"),
                ("-L ../twin", "-L ../twinname"),
                ("-P -L ../twin", "-P -L ../twinname"),
                ("-L -P ../twin", "-L -P ../twinname"),
            ] {
                cases.push(("logical/link", short, full, "", option));
            }
        }
    }
    if shell == "fish" {
        // Simulate an upgrade from a hook that recorded visits around builtin cd.
        let old = "function cd; __dx_push_pwd; __dx_cd_native $argv; or return $status; __dx_push_pwd; end;";
        for before in [old, "source \"$ROOT/hook\";"] {
            cases.push(("logical", "proj", "projects", before, ""));
            cases.push(("logical", "projects extra", "projects extra", before, ""));
            cases.push(("logical", "-", "-", before, ""));
        }
    } else {
        let vars = if shell == "bash" {
            "shopt -s cdable_vars; proj=\"$ROOT/other\""
        } else {
            "setopt cdablevars; proj=\"$ROOT/other\""
        };
        cases.push(("logical", "proj", "proj", "", vars));
    }
    for (start, args, native, before_hook, lookup_setup) in cases {
        let run = |wrapped: bool| {
            let setup = if wrapped {
                format!("{before_hook} source \"$ROOT/hook\"")
            } else {
                String::from("true")
            };
            let operands = if wrapped { args } else { native };
            let status = if shell == "fish" { "$status" } else { "$?" };
            let script = format!(
                "{set_path}; {setup}; cd {start} || exit 90; printf '%s\\n' \"$PWD\"; true > \"$ROOT/visits\"; {lookup_setup}\ncd {operands} >/dev/null; printf '%s\\n%s\\n' {status} \"$PWD\"; /bin/pwd -P"
            );
            let out = common::command(shell)
                .args(options)
                .arg(script)
                .current_dir(&root)
                .env("ROOT", &root)
                .env("REAL_DX", common::dx_bin())
                .env("FIXTURE_PATH", &fixture_path)
                .env("HOME", &root)
                .env("ZDOTDIR", &root)
                .env_remove("CDPATH")
                .env_remove("ENV")
                .env_remove("PWD")
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{shell}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap()
        };
        let mut expected = run(false);
        if args == "unsafe" {
            expected = expected.replacen("\n0\n", "\n3\n", 1);
        }
        let actual = run(true);
        let fields: Vec<_> = expected.lines().collect();
        assert_eq!(fields.len(), 4);
        let history = if fields[1] == "0" && fields[0] != fields[2] {
            format!("{}\n{}\n", fields[0], fields[2])
        } else {
            String::new()
        };
        let recorded = fs::read_to_string(&visits).unwrap();
        if actual != expected || recorded != history {
            failures.push(format!(
                "{before_hook} {lookup_setup} {start}: cd {args}: expected {expected:?}, got {actual:?}, pushes {recorded:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn zsh_cd_runs_chpwd_once_with_stderr_visible() {
    if !common::optional_tool_available("zsh") {
        return;
    }
    let fixture = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let root = common::canonical(fixture.path());
    fs::create_dir(root.join("projects")).unwrap();
    fs::create_dir_all(root.join("lookup/proj")).unwrap();
    let hook = common::dx().args(["init", "zsh"]).output().unwrap();
    assert!(hook.status.success());
    fs::write(root.join("hook"), hook.stdout).unwrap();
    for cmd in ["cd projects", "cd proj", "CDPATH=$PWD/lookup; cd proj"] {
        let out = common::command("zsh")
            .args(["-f", "-c"])
            .arg(format!(
                r#"
                compdef() {{ :; }}
                source ./hook || exit 1
                calls=$PWD/calls
                : > "$calls"
                chpwd() {{ print hook-message >&2; print called >> "$calls"; }}
                {cmd}
            "#
            ))
            .current_dir(&root)
            .env("ZDOTDIR", &root)
            .env_remove("CDPATH")
            .env_remove("PWD")
            .output()
            .unwrap();
        assert!(out.status.success(), "{cmd}: {out:?}");
        assert_eq!(
            String::from_utf8(out.stderr).unwrap(),
            "hook-message\n",
            "{cmd}"
        );
        assert_eq!(
            fs::read_to_string(root.join("calls")).unwrap(),
            "called\n",
            "{cmd}"
        );
    }
}

#[test]
fn only_checked_cd_uses_a_valid_logical_pwd() {
    let fixture = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let root = common::canonical(fixture.path());
    for dir in [
        "target/sub",
        "target/projects",
        "logical/projects",
        "unrelated",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    symlink(root.join("target/sub"), root.join("logical/link")).unwrap();
    for (checked, mode, pwd, expected) in [
        (true, "logical", "logical/link", "logical/projects"),
        (true, "logical", "unrelated", "target/projects"),
        (true, "physical", "logical/link", "target/projects"),
        (false, "logical", "logical/link", "target/projects"),
    ] {
        let mut cmd = common::dx();
        if checked {
            cmd.arg("--hook-path");
        }
        let out = cmd
            .current_dir(root.join("target/sub"))
            .env("PWD", root.join(pwd))
            .env("DX_CD_MODE", mode)
            .args(["resolve", "--", "../proj"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            format!("{}\n", root.join(expected).display())
        );
    }
}

#[test]
fn bash_cd() {
    compare("bash", &["--noprofile", "--norc", "-c"]);
}
#[test]
fn zsh_cd() {
    compare("zsh", &["-f", "-c"]);
}
#[test]
fn fish_cd() {
    compare("fish", &["--no-config", "-c"]);
}
