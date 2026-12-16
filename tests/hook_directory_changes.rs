#![cfg(unix)]

mod common;

use std::{
    fs,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn run(root: &Path, cmd: &mut Command, stdout: &str) {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(fs::File::create(root.join(stdout)).unwrap())
        .stderr(fs::File::create(root.join("errors")).unwrap())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(
                status.success(),
                "{cmd:?} {status}: {}",
                fs::read_to_string(root.join("errors")).unwrap()
            );
            return;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{cmd:?} timed out");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn hook(root: &Path, shell: &str) {
    run(root, common::dx().args(["init", shell]), "hook");
}

#[test]
fn history_only_notifies_watchers_for_real_changes() {
    for shell in ["fish", "zsh"] {
        if !common::optional_tool_available(shell) {
            continue;
        }
        let tmp = tempfile::Builder::new()
            .prefix("hook-watch-")
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in(env!("CARGO_MANIFEST_DIR"))
            .unwrap();
        let root = common::canonical(tmp.path());
        hook(&root, shell);
        let dest = root.join("destination");
        fs::create_dir(&dest).unwrap();
        let (flag, watch, status) = if shell == "fish" {
            (
                "-N",
                "function watch_pwd --on-variable PWD; echo \"$PWD\" >> \"$ROOT/events\"; end",
                "$status",
            )
        } else {
            ("-f", "chpwd() { echo \"$PWD\" >> \"$ROOT/events\"; }", "$?")
        };
        for (action, expected, deleted) in [
            ("forward 1", 3, false),
            ("back 1", 0, false),
            ("forward 1", 3, true),
            ("back 1", 0, true),
        ] {
            let origin = root.join(if deleted { "disposable" } else { "restricted" });
            common::create_private_dir(&origin);
            let setup = if deleted {
                r#"rmdir "$ROOT/disposable""#
            } else {
                r#"chmod 600 "$ROOT/restricted""#
            };
            let mut state = dx::internal::SessionStack {
                cwd: Some(origin.clone()),
                undo: vec![dest.clone()],
                redo: vec![root.join("bad\n")],
            };
            common::write_session(&root, "test", &state);
            let session = root.join("dx-sessions/test.json");
            let before = fs::read(&session).unwrap();
            fs::write(root.join("events"), "").unwrap();
            let script = format!(
                r#"
source "$ROOT/hook"
{watch}
{setup} || exit 10
{action}
printf '%s:%s' "{status}" "$PWD"
"#
            );
            run(
                &root,
                common::command(shell)
                    .args([flag, "-c", &script])
                    .env_remove("PWD")
                    .env("ROOT", &root)
                    .env("XDG_RUNTIME_DIR", &root)
                    .env("DX_SESSION", "test")
                    .current_dir(&origin),
                "output",
            );
            if deleted {
                assert!(!origin.exists());
            } else {
                fs::set_permissions(&origin, fs::Permissions::from_mode(0o700)).unwrap();
            }
            let out = fs::read_to_string(root.join("output")).unwrap();
            let after = fs::read(&session).unwrap();
            let (end, events) = if expected == 0 {
                state.undo().unwrap();
                assert_eq!(
                    serde_json::from_slice::<dx::internal::SessionStack>(&after).unwrap(),
                    state
                );
                (&dest, format!("{}\n", dest.display()))
            } else {
                assert_eq!(after, before);
                (&origin, String::new())
            };
            assert_eq!(
                fs::read_to_string(root.join("events")).unwrap(),
                events,
                "{shell} {action}: {out:?}"
            );
            assert_eq!(
                out,
                format!("{expected}:{}", end.display()),
                "{shell} {action}: {out:?}"
            );
        }
    }
}

#[test]
fn bash_only_corrects_spelling_for_native_operands() {
    if !common::optional_tool_available("bash") {
        return;
    }
    for bash in ["bash", "/bin/bash"] {
        if !common::tool_available(bash) {
            continue;
        }
        let tmp = common::temp_dir("hook-cdspell");
        let root = common::canonical(tmp.path());
        hook(&root, "bash");
        fs::create_dir(root.join("src")).unwrap();
        fs::create_dir(root.join("target")).unwrap();
        let mut cmd = common::command(bash);
        // SAFETY: setsid is async-signal-safe. Do not attach interactive Bash to the caller's tty.
        unsafe {
            cmd.pre_exec(|| {
                if nix::libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        cmd.args([
            "--noprofile",
            "--norc",
            "-i",
            "-c",
            r#"
source "$ROOT/hook"
set -u
shopt -u cdspell
cd sr || exit 10
[[ $PWD == "$ROOT/src" ]] || exit 11
shopt -q cdspell && exit 12
builtin cd "$ROOT" || exit 13
shopt -s cdspell
dx() {
  case "$*" in
    '--hook-path stack back --target '*) echo applied >> "$ROOT/events"; return 23;;
    '--hook-path stack push '*) return 0;;
    *) printf '%s\n' "$ROOT/srx";;
  esac
}
for action in 'back 1' 'up' 'cdr' 'cd missing-query'; do
  $action
  [[ $? == 1 && $PWD == "$ROOT" ]] || exit 14
  shopt -q cdspell || exit 15
done
[[ ! -e "$ROOT/events" ]] || exit 16
cd srx || exit 17
[[ $PWD == "$ROOT/src" ]] || exit 18
shopt -q cdspell || exit 19
# Lose the origin during apply. Rollback must not substitute src for srx.
mkdir "$ROOT/srx" && builtin cd "$ROOT/srx" || exit 20
dx() {
  case "$*" in
    '--hook-path stack back --target '*) mv "$ROOT/srx" "$ROOT/away" || return 22; return 23;;
    *) printf '%s\n' "$ROOT/target";;
  esac
}
back
[[ $? == 23 && $PWD == "$ROOT/target" ]] || exit 24
shopt -q cdspell || exit 25
exit 0
"#,
        ])
        .current_dir(&root)
        .env_remove("PWD")
        .env_remove("CDPATH")
        .env("ROOT", &root)
        .env("HISTFILE", "/dev/null")
        .env_remove("PROMPT_COMMAND")
        .env_remove("ENV");
        run(&root, &mut cmd, "output");
    }
}
