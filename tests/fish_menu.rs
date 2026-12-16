//! Run the generated Tab handler with a controlled Fish editor and menu.
#![cfg(unix)]

mod common;

use dx::menu::{MenuAction, TerminalGeometry, TerminalState};
use dx::shell::{Shell, quote_path};
use std::fs;
use std::time::{Duration, Instant};

#[test]
fn fish_tab_menu() {
    if !common::optional_tool_available("fish") {
        return;
    }
    let dir = common::temp_dir("fish-tab");
    let root = dir.path();
    let hook = common::dx()
        .args(["init", "fish", "--menu"])
        .env("DX_MENU_COMMAND_MAPPINGS", "pick=file")
        .output()
        .unwrap();
    assert!(hook.status.success());
    // The test has no controlling terminal. Only change the menu's redirections.
    let script = String::from_utf8(hook.stdout)
        .unwrap()
        .replace("</dev/tty 2>/dev/tty", "</dev/null");
    fs::write(root.join("hook.fish"), script).unwrap();
    let replace = |path: &str, terminal, geometry| {
        let value = quote_path(Shell::Fish, path).unwrap();
        MenuAction::replace(5, 9, value, terminal, geometry).to_json()
    };
    let geometry = TerminalGeometry {
        redraw_row: 3,
        scroll_rows: 1,
    };
    let valid = replace("résumé", TerminalState::Clean, None);
    let mut cases = vec![
        ("mapped", valid.clone(), "11 pick résumé tail"),
        (
            "plaincancel",
            MenuAction::cancel(None).to_json(),
            "14 pick café tail repaint",
        ),
        (
            "quote",
            replace("a\"b", TerminalState::Clean, None),
            r#"9 pick a\"b tail"#,
        ),
        (
            "slash",
            replace("end\\", TerminalState::Clean, None),
            r"10 pick end\\ tail",
        ),
        (
            "dirty",
            replace("-dir", TerminalState::Dirty, Some(geometry)),
            "9 pick -dir tail repaint",
        ),
        (
            "cancel",
            MenuAction::cancel(Some(geometry)).to_json(),
            "14 pick café tail repaint",
        ),
        (
            "noop",
            MenuAction::noop().to_json(),
            "9 pick café tail complete",
        ),
        ("fail", valid.clone(), "9 pick café tail complete"),
        ("multi", valid.clone(), "9 pick café\nnext complete"),
        ("trailing", valid.clone(), "9 pick café\n complete"),
    ];
    for (name, payload) in [
        ("two", format!("{valid}\n{valid}")),
        ("joined", format!("{valid}{valid}")),
        ("fraction", valid.replace(":9,", ":9.5,")),
        ("fractionstart", valid.replace(":5,", ":5.5,")),
        ("negative", valid.replace(":5,", ":-1,")),
        (
            "overflow",
            valid.replace(":9,", ":99999999999999999999999,"),
        ),
        ("reversed", valid.replace(":9,", ":4,")),
        ("outside", valid.replace(":9,", ":15,")),
        ("pastcursor", valid.replace(":9,", ":14,")),
        ("bytecursor", valid.replace(":9,", ":10,")),
        ("beforecursor", valid.replace(":9,", ":8,")),
        (
            "duplicate",
            valid.replace("\"value\":", "\"value\":\"x\",\"value\":"),
        ),
        ("escape", valid.replace("résumé", r"\q")),
    ] {
        cases.push((name, payload, "9 pick café tail complete"));
    }
    for (name, payload, _) in &cases {
        fs::write(root.join(format!("{name}.json")), payload).unwrap();
    }
    let mut child = common::command("fish")
        .current_dir(root)
        .args(["--no-config", "-c", r#"
source ./hook.fish
string match -q '* __dx_menu_complete' -- (bind --user \t); or exit 1
function commandline
    switch "$argv[1]"
        case ''
            printf '%s\n' "$line"
        case -C
            if test (count $argv) -eq 1
                echo $pos
            else
                set -g pos $argv[2]
            end
        case -r
            set -g line $argv[-1]
        case -f
            set -ga events $argv[2]
    end
end
function dx
    echo $argv >> calls
    if test "$scenario" = builtin
        echo '{"action":"replace","replaceStart":3,"replaceEnd":7,"value":"résumé","terminal":"clean"}'
    else
        cat "$scenario.json"
        if test "$scenario" = fail
            return 1
        end
    end
end
for file in *.json builtin.json
    set -g scenario (string replace .json '' -- $file)
    set -g pos 9
    set -g line 'pick café tail'
    switch $scenario
        case multi
            set line 'pick café'\n'next'
        case trailing
            set line 'pick café'\n
        case builtin
            set pos 7
            set line 'cd café tail'
    end
    set -g events
    __dx_menu_complete
    string join ' ' -- $pos "$line" $events > "$scenario.result"
end
"#]).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            child.wait().unwrap();
            panic!("Fish did not exit");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let calls = fs::read_to_string(root.join("calls")).unwrap();
    for (name, _, expected) in &cases {
        let actual = fs::read_to_string(root.join(format!("{name}.result"))).unwrap();
        assert_eq!(actual, format!("{expected}\n"), "{name}");
    }
    assert_eq!(
        fs::read_to_string(root.join("builtin.result")).unwrap(),
        "9 cd résumé tail\n"
    );
    let mut lines = calls.lines().rev();
    assert!(
        lines
            .next()
            .unwrap()
            .starts_with("menu --shell fish --buffer cd café tail --cursor 8 ")
    );
    // Multiline commands fall back before invoking dx.
    for _ in 0..cases.len() - 2 {
        assert!(
            lines
                .next()
                .unwrap()
                .starts_with("menu --shell fish --mode file --buffer pick café tail --cursor 10 ")
        );
    }
    assert!(lines.next().is_none());
}
