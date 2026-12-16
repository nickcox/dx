//! Run the generated Tab handler with a controlled Fish editor and menu.
#![cfg(unix)]

mod common;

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
    let mut child = common::command("fish")
        .current_dir(root)
        .args(["--no-config", "-c", r#"
source ./hook.fish
string match -q '* __dx_menu_complete' -- (bind --user \t); or exit 1
function commandline
    switch "$argv[1]"
        case ''
            echo "$line"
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
    switch $scenario
        case noop
            echo '{"action":"noop"}'
        case cancel
            echo '{"action":"cancel"}'
        case '*'
            printf '{"action":"replace","replaceStart":%s,"replaceEnd":%s,"value":"résumé","terminal":"clean"}\n' $start $pos
            if test "$scenario" = fail
                return 1
            end
    end
end
for item in builtin mapped noop fail cancel
    set -g scenario $item
    set cmd pick
    if test "$scenario" = builtin
        set cmd cd
    end
    set -g start (math (string length $cmd) + 1)
    set -g pos (math $start + 4)
    set -g line "$cmd café tail"
    set -g events
    __dx_menu_complete
    echo $scenario $pos $line $events >> results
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
    let results = fs::read_to_string(root.join("results")).unwrap();
    assert_eq!(
        results,
        "builtin 9 cd résumé tail\nmapped 11 pick résumé tail\nnoop 9 pick café tail complete\nfail 9 pick café tail complete\ncancel 14 pick café tail repaint\n",
        "{calls}"
    );
    let mut lines = calls.lines();
    assert!(
        lines
            .next()
            .unwrap()
            .starts_with("menu --shell fish --buffer cd café tail --cursor 8 ")
    );
    for _ in 0..4 {
        assert!(
            lines
                .next()
                .unwrap()
                .starts_with("menu --shell fish --mode file --buffer pick café tail --cursor 10 ")
        );
    }
    assert!(lines.next().is_none());
}
