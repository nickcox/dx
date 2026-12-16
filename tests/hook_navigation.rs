#![cfg(unix)]

mod common;

use std::{
    ffi::OsStr,
    fs,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
};

#[test]
fn generated_hooks_use_one_checked_destination() {
    for shell in ["bash", "zsh", "fish"] {
        if !common::optional_tool_available(shell) {
            continue;
        }
        let tmp = common::temp_dir("hook-navigation");
        let root = common::canonical(tmp.path());
        let hook = common::dx()
            .env("DX_FRECENCY", "1")
            .args(["init", shell, "--command-not-found"])
            .output()
            .unwrap();
        assert!(hook.status.success());
        fs::write(root.join("hook"), hook.stdout).unwrap();
        let provider = root.join("zoxide");
        fs::write(&provider, "#!/bin/sh\ncat \"$ROOT/result\"\n").unwrap();
        fs::set_permissions(provider, fs::Permissions::from_mode(0o755)).unwrap();
        let file = root.join("dx-sessions/test.json");
        let safe = root.join("match λ  ");
        let sibling = root.join("match");
        for dir in [
            "match",
            "match x",
            "match λ",
            "match λ  ",
            "match�",
            "stale",
        ] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        let run = |start: &std::path::Path,
                   action: &str,
                   code: i32,
                   end: &std::path::Path,
                   saved: bool| {
            let before = fs::read(&file).unwrap();
            let (flags, status) = match shell {
                "bash" => (&["--noprofile", "--norc"][..], "$?"),
                "zsh" => (&["-f"][..], "$?"),
                _ => (&["-N"][..], "$status"),
            };
            let out = common::command(shell)
                .args(flags)
                .arg("-c")
                .arg(format!(
                    "source \"$ROOT/hook\"; {action}; printf '%s:%s' \"{status}\" \"$PWD\""
                ))
                .current_dir(start)
                .env_remove("PWD")
                .env_remove("CDPATH")
                .env_remove("ENV")
                .env(
                    "PATH",
                    format!(
                        "{}:{}:{}",
                        root.display(),
                        common::dx_bin().parent().unwrap().display(),
                        std::env::var("PATH").unwrap()
                    ),
                )
                .env("ROOT", &root)
                .env("HOME", root.join("match\nx"))
                .env("REAL_DX", common::dx_bin())
                .env("INVALID", OsStr::from_bytes(b"match\xff"))
                .env("ZDOTDIR", &root)
                .env("XDG_RUNTIME_DIR", &root)
                .env("DX_SESSION", "test")
                .output()
                .unwrap();
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                format!("{code}:{}", end.display()),
                "{shell} {action}: {out:?}"
            );
            if !saved {
                assert_eq!(fs::read(&file).unwrap(), before, "{shell} {action}");
            } else {
                let state: dx::internal::SessionStack =
                    serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
                assert_eq!(state.cwd.as_deref(), Some(end));
            }
        };
        for name in ["match\nx", "match\n", "match\rx"] {
            let bad = root.join(name);
            let child = bad.join("child");
            fs::create_dir_all(&child).unwrap();
            let history = vec![sibling.clone(), bad.clone()];
            common::write_session(
                &root,
                "test",
                &dx::internal::SessionStack {
                    cwd: Some(root.join("stale")),
                    undo: history.clone(),
                    redo: history,
                },
            );
            fs::write(root.join("result"), format!("{}\n", bad.display())).unwrap();
            for action in ["cdr mat", "cdf", "back", "back 1", "forward", "forward 1"] {
                run(&root, action, 3, &root, false);
            }
            run(&child, "up 1", 3, &child, false);
            run(&bad, "cd \"$ROOT\"", 0, &root, false);
            if shell == "fish" {
                run(
                    &root,
                    &format!("fish_command_not_found './{name}'"),
                    127,
                    &root,
                    false,
                );
            }
        }
        fs::write(
            root.join("result"),
            [sibling.as_os_str().as_encoded_bytes(), b"\xff\n"].concat(),
        )
        .unwrap();
        run(&root, "z", 3, &root, false);
        run(&root, "cd", 0, &root.join("match\nx"), false);
        if fs::create_dir(root.join(OsStr::from_bytes(b"match\xff"))).is_ok() {
            run(&root, "cd \"$INVALID\"", 3, &root, false);
        }
        run(&root, "up 999", 1, &root, false);
        fs::write(root.join("result"), format!("{}/missing\n", root.display())).unwrap();
        run(&root, "cdf", 1, &root, false);
        fs::write(root.join("result"), format!("{}\n", safe.display())).unwrap();
        for action in ["cdr match", "cdf --help", "back 1", "forward"] {
            common::write_session(
                &root,
                "test",
                &dx::internal::SessionStack {
                    cwd: Some(root.clone()),
                    undo: vec![safe.clone()],
                    redo: vec![safe.clone()],
                },
            );
            run(&root, action, 0, &safe, true);
        }
        let child = safe.join("child");
        fs::create_dir(&child).unwrap();
        run(&child, "up 1", 0, &safe, true);
        let state: dx::internal::SessionStack =
            serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(state.undo.last(), Some(&child));

        // Fail only the targeted apply, after a real preview and directory change.
        let shim = root.join("dx");
        fs::write(
            &shim,
            r#"#!/bin/sh
if [ "$1 $2 $3 $4" = '--hook-path stack back --target' ]; then
    exit 23
fi
exec "$REAL_DX" "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(shim, fs::Permissions::from_mode(0o755)).unwrap();
        run(&safe, "back 1", 23, &safe, false);
    }
}
