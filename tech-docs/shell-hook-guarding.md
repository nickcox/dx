# Shell hook guards and fallback

The [hook generators](../src/hooks/) assemble `dx init` output from
[shell-specific templates](../src/hooks/templates/). The [shell hook spec](../docs/specs/shell-hooks.md)
describes each shell's behaviour. The guards below keep command lookup,
directory changes and completion separate.

## Unknown commands

Bash and Zsh run command-not-found handlers in a subshell. Changing directory
there would leave the parent shell in place but could record a visit in shared
history. `dx init` therefore warns on stderr and ignores `--command-not-found`
for these shells, leaving existing handlers unchanged.

Fish and PowerShell check for [path-like tokens](../docs/specs/shell-hooks.md#path-like-unknown-commands)
so a mistyped command does not normally trigger a directory search. They set
`DX_RESOLVE_GUARD=1` around `dx resolve` to prevent recursive lookup. Fish skips
resolution if the variable exists. PowerShell skips it if the value is non-empty.

On skipped or failed resolution Fish reports command not found and PowerShell
returns control to normal lookup. Fish reports command status 127 even when the
handler changed directory successfully. Use explicit `cd` when checking status.

## Directory changes and history

A failed `dx resolve` does not mean the shell will reject the original input.
On a resolution miss, the `cd` wrappers can still try native navigation with the
original arguments. All four shells stop without retrying if
`dx --hook-path resolve` returns status 3 (unsafe path). PowerShell reports
`UnsafeHookPath` for `cd` in this case.

All four shells use the checked interface for `cd`, `up`, recent and frequent
jumps, and history recording and traversal. Fish and PowerShell also use it to
resolve unknown commands. Interactive completion still requests lists.

PowerShell decodes paths as UTF-8 regardless of the console encoding. See the
[PowerShell setup notes](../docs/shell-setup.md) for `up` error redirection
and behaviour in restricted hosts.

PowerShell keeps native parameter binding and wildcard handling for original
input but treats a resolved destination as a literal path. See the
[PowerShell binding rules](../docs/specs/shell-hooks.md#powershell-location-binding).

New visits and history traversal have different effects. A jump records its
origin so the first jump can be undone. Only a successful move should record a
destination. `dx stack back` and `dx stack forward` traverse existing history
without extra pushes. See [navigation contracts](./navigation-contracts.md) for
why wrappers preview the move before applying it.

## Menu cancellation and fallback

The inline menu is [opt-in](../docs/specs/shell-hooks.md#rust-menu). The hooks
need to distinguish a user declining a selection from a menu that could not
handle the request:

- Esc or Ctrl+C returns `cancel`, even after [filter edits](../docs/specs/dx-menu-filtering.md).
  Discard the filter, leave the original command line unchanged and suppress
  native completion. A redraw may still be needed to restore the prompt.
- `noop`, a failed invocation or an unusable edit allows fallback. This lets the
  shell offer its own completions when the menu cannot help.
- `replace` applies the selected edit after validation.

See [menu commands and actions](../docs/specs/dx-menu.md),
[external command mappings](../docs/specs/menu-command-mappings.md) and
[shell fallback rules](../docs/specs/shell-hooks.md#actions-and-fallback).
PowerShell saves the previous key binding so it can replay supported functions.
PSReadLine does not expose a previous `CustomAction` script block for replay,
so the hook warns at load time and uses `TabCompleteNext` instead.

For setup, runtime disabling and diagnostics, see the [menu guide](../docs/menu.md),
[configuration reference](../docs/configuration.md) and
[troubleshooting guide](../docs/troubleshooting.md).
