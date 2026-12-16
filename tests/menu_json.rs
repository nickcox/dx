#![cfg(unix)]

mod common;

#[test]
fn bash_menu_json() {
    check_menu(
        "bash",
        "__dx_try_menu",
        r#"
COMP_LINE='cd p'
COMP_POINT=4
COMPREPLY=()
if __dx_try_menu; then
  [[ -n $expected && ${#COMPREPLY[@]} == 1 && ${COMPREPLY[0]} == "$expected" ]]
else
  [[ -z $expected && ${#COMPREPLY[@]} == 0 ]]
fi
"#,
    );
}

#[test]
fn zsh_menu_json() {
    check_menu(
        "zsh",
        "__dx_menu_widget",
        r#"
BUFFER='cd p'
CURSOR=4
fallback=''
zle() { fallback=$1; }
__dx_menu_widget
if [[ -n $expected ]]; then
  [[ -z $fallback && $BUFFER == "cd $expected" && $CURSOR == ${#BUFFER} ]]
else
  [[ $fallback == expand-or-complete && $BUFFER == 'cd p' && $CURSOR == 4 ]]
fi
"#,
    );
}

fn check_menu(shell: &str, helper: &str, assertions: &str) {
    if !common::optional_tool_available(shell) {
        return;
    }
    let init = common::dx()
        .args(["init", shell, "--menu"])
        .output()
        .unwrap();
    assert!(init.status.success());
    let hook = String::from_utf8(init.stdout).unwrap();
    // Run only the generated helper, without requiring a controlling terminal.
    let start = hook.find(&format!("{helper}() {{")).unwrap();
    let body = hook[start..]
        .split_once("\n}")
        .unwrap()
        .0
        .replace("/dev/tty", "/dev/null");
    let script = format!("{body}\n}}\ndx() {{ printf '%s' \"$payload\"; }}\n{assertions}");
    let check = |payload: &str, expected: &str| {
        let output = common::command(shell)
            .args(["-fc", &script])
            .env("payload", payload)
            .env("expected", expected)
            .output()
            .unwrap();
        assert!(output.status.success(), "{shell}: {payload}: {output:?}");
    };
    check(
        r#"{"action":"replace","replaceStart":3,"replaceEnd":4,"value":"bad\q","terminal":"clean"}"#,
        "",
    );
    for name in ["plain", "p\"quoted\"", "p's here", r"p\path"] {
        let cwd = common::temp_dir("menu-json");
        std::fs::create_dir(cwd.path().join(name)).unwrap();
        let menu = common::dx()
            .current_dir(cwd.path())
            .args([
                "menu", "--shell", shell, "--buffer", "cd p", "--cursor", "4", "--cwd",
            ])
            .arg(cwd.path())
            .output()
            .unwrap();
        assert!(menu.status.success(), "{menu:?}");
        let payload = String::from_utf8(menu.stdout).unwrap();
        let action: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(action["action"], "replace");
        let value = action["value"].as_str().unwrap();
        assert!(!value.is_empty());
        check(&payload, value);
    }
}
