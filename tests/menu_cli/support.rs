//! Helpers shared by the `dx menu` integration tests.

#[cfg(unix)]
use std::io::Write;
#[cfg(unix)]
use std::process::Stdio;

use super::common;
pub(crate) use common::dx;

pub(crate) fn pwsh_available() -> bool {
    common::optional_tool_available("pwsh")
}

#[cfg(unix)]
pub(crate) fn assert_hook_parses_with(shell: &str, command: &str, args: &[&str]) {
    if command == "bash" {
        assert!(
            common::tool_available(command),
            "bash is required for syntax checks"
        );
    } else if !common::optional_tool_available(command) {
        return;
    }

    let generated = dx()
        .args(["init", shell, "--menu"])
        .env(
            "DX_MENU_COMMAND_MAPPINGS",
            "Get-ChildItem=path,git.status=file",
        )
        .output()
        .expect("generate hook for syntax check");
    assert!(
        generated.status.success(),
        "failed to generate {shell} hook: {}",
        String::from_utf8_lossy(&generated.stderr)
    );

    let mut child = common::command(command)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn shell syntax checker");
    child
        .stdin
        .take()
        .expect("syntax checker stdin")
        .write_all(&generated.stdout)
        .expect("write generated hook");
    let checked = child.wait_with_output().expect("wait for syntax checker");
    assert!(
        checked.status.success(),
        "generated {shell} hook failed syntax check: {}",
        String::from_utf8_lossy(&checked.stderr)
    );
}
