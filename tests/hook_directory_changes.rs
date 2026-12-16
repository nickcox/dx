#![cfg(unix)]

mod common;

use std::{
    fs,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};

fn hook(root: &Path, shell: &str) {
    let out = common::dx().args(["init", shell]).output().unwrap();
    assert!(out.status.success());
    fs::write(root.join("hook"), out.stdout).unwrap();
}

#[test]
fn history_only_notifies_watchers_for_real_changes() {
    for shell in ["fish", "zsh"] {
        if !common::optional_tool_available(shell) {
            continue;
        }
        let tmp = common::temp_dir("hook-watch");
        let root = common::canonical(tmp.path());
        hook(&root, shell);
        let origin = root.join("origin");
        let dest = root.join("destination");
        fs::create_dir(&origin).unwrap();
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
        for (action, expected) in [("forward 1", 3), ("back 1", 0)] {
            common::write_session(
                &root,
                "test",
                &dx::stacks::SessionStack {
                    cwd: Some(origin.clone()),
                    undo: vec![dest.clone()],
                    redo: vec![root.join("bad\n")],
                },
            );
            fs::write(root.join("events"), "").unwrap();
            let script = format!(
                r#"
source "$ROOT/hook"
{watch}
chmod 600 "$PWD" || exit 10
{action}
printf '%s:%s' "{status}" "$PWD"
"#
            );
            let out = common::command(shell)
                .args([flag, "-c", &script])
                .env_remove("PWD")
                .env("ROOT", &root)
                .env("XDG_RUNTIME_DIR", &root)
                .env("DX_SESSION", "test")
                .current_dir(&origin)
                .output()
                .unwrap();
            fs::set_permissions(&origin, fs::Permissions::from_mode(0o700)).unwrap();
            let (end, events) = if expected == 0 {
                (&dest, format!("{}\n", dest.display()))
            } else {
                (&origin, String::new())
            };
            assert_eq!(
                fs::read_to_string(root.join("events")).unwrap(),
                events,
                "{shell} {action}: {out:?}"
            );
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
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
        let mut child = cmd
            .args([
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
            .env_remove("ENV")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(root.join("errors")).unwrap())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(
                    status.success(),
                    "{bash} {status}: {}",
                    fs::read_to_string(root.join("errors")).unwrap()
                );
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{bash} timed out");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
