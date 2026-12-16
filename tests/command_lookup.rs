#![cfg(unix)]

mod common;

use std::fs;

use serde_json::json;

enum Setup {
    Plain,
    Guarded,
    ExistingHandler,
}

// Only real command lookup exercises Zsh's subshell and Fish's lookup status.
fn lookup(shell: &str, token: &str, setup: Setup, status: i32, destination: Option<&str>) {
    let fixture = common::temp_dir("command-lookup");
    let root = fixture.path().canonicalize().unwrap();
    let start = root.join("start");
    fs::create_dir_all(start.join("code-extras")).unwrap();
    fs::create_dir_all(start.join("projects/dx")).unwrap();
    let hook = common::dx()
        .current_dir(&start)
        .env("DX_FRECENCY", "0")
        .args(["init", shell, "--command-not-found"])
        .output()
        .unwrap();
    assert!(hook.status.success(), "{hook:?}");
    fs::write(start.join("hook"), hook.stdout).unwrap();
    common::write_session(
        &root,
        "lookup",
        &dx::internal::SessionStack {
            cwd: Some(start.clone()),
            ..Default::default()
        },
    );

    let mut cmd = common::command(shell);
    cmd.current_dir(&start)
        .env("DX_TEST_BIN", common::dx_bin().parent().unwrap())
        .env("ZDOTDIR", &root)
        .env("XDG_RUNTIME_DIR", &root)
        .env("DX_SESSION", "lookup")
        .env("DX_FRECENCY", "0")
        .env("TERM", "dumb");
    if matches!(setup, Setup::Guarded) {
        cmd.env("DX_RESOLVE_GUARD", "1");
    }
    let existing = matches!(setup, Setup::ExistingHandler);
    let script = match shell {
        "zsh" => {
            cmd.arg("-fc");
            let before = if existing {
                r#"command_not_found_handler() { printf 'original:%s:' "$1"; return 42; }"#
            } else {
                ":"
            };
            format!(
                r#"PATH="$DX_TEST_BIN"; unset CDPATH; compdef() {{ :; }}; {before}; source ./hook || exit 1; {token}; printf '%s:%s' "$?" "$PWD""#
            )
        }
        "fish" => {
            cmd.arg("-Nc");
            format!(
                r#"set -gx PATH "$DX_TEST_BIN"; set -e CDPATH; source ./hook; or exit 1; {token}; printf '%s:%s' $status "$PWD""#
            )
        }
        _ => unreachable!(),
    };
    let output = cmd.arg(script).output().unwrap();
    let expected = destination.map_or_else(|| start.clone(), |dir| start.join(dir));
    let prefix = if existing {
        format!("original:{token}:")
    } else {
        String::new()
    };
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("{prefix}{status}:{}", expected.display()),
        "{shell} {token}: {output:?}"
    );
    let session = root.join("dx-sessions/lookup.json");
    let history: serde_json::Value = serde_json::from_slice(&fs::read(session).unwrap()).unwrap();
    let undo: Vec<_> = destination.map(|_| &start).into_iter().collect();
    assert_eq!(
        history,
        json!({"cwd": expected, "undo": undo, "redo": []}),
        "{shell} {token}"
    );
}

#[test]
fn zsh_leaves_unknown_commands_and_history_alone() {
    if common::optional_tool_available("zsh") {
        lookup("zsh", "no-match-here", Setup::Plain, 127, None);
        lookup("zsh", "pr/dx", Setup::Plain, 127, None);
        lookup("zsh", "co-e", Setup::Plain, 127, None);
        lookup("zsh", "co-e", Setup::ExistingHandler, 42, None);
        lookup("zsh", "cd co-e", Setup::Plain, 0, Some("code-extras"));
    }
}

#[test]
fn fish_lookup_records_only_actual_moves_despite_status_127() {
    if common::optional_tool_available("fish") {
        lookup("fish", "no-match-here", Setup::Plain, 127, None);
        lookup("fish", "co-e", Setup::Guarded, 127, None);
        lookup("fish", "co-e", Setup::Plain, 127, Some("code-extras"));
        lookup("fish", "pr/dx", Setup::Plain, 127, Some("projects/dx"));
        lookup("fish", "cd co-e", Setup::Plain, 0, Some("code-extras"));
    }
}
