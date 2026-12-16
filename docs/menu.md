# Interactive Menu

Choose one completion mode for `dx init`:

| Mode | Where | Completion key |
|---|---|---|
| No menu flag | All supported shells | Existing shell bindings |
| `--menu` (Rust TUI) | Bash, Zsh, Fish or PowerShell on Unix | Binds Tab by default |
| `--native-menu` | PowerShell on Windows or Unix | Keeps existing bindings |

This guide describes the current checkout. See also the
[v0.13.0 guide](https://github.com/nickcox/dx/blob/v0.13.0/docs/menu.md) and
[Configuration Reference](./configuration.md).

## Enable Menu Mode

Use the example for your shell in place of the ordinary hook in
[Shell Setup](./shell-setup.md). Start a fresh shell after editing the profile.

Bash:

```bash
eval "$(dx init bash --menu)"
```

Zsh (after any framework that initialises completion):

```zsh
if ! (( $+functions[compdef] )); then
  autoload -Uz compinit && compinit
fi
eval "$(dx init zsh --menu)"
```

Fish:

```fish
dx init fish --menu | source
```

Modern PowerShell (`pwsh`) on Windows or Unix, using PSReadLine:

```powershell
Invoke-Expression ((& dx init pwsh --native-menu | Out-String))
```

PowerShell on Unix can use the Rust TUI instead. Load PSReadLine first:

```powershell
Import-Module PSReadLine
Invoke-Expression ((& dx init pwsh --menu | Out-String))
```

`--native-menu` registers structured `CompletionResult` providers and respects
the existing PSReadLine key map. It also works on Unix. To explicitly show the
native menu with Tab:

```powershell
Set-PSReadLineKeyHandler -Key Tab -Function MenuComplete
```

`--menu` and `--native-menu` are mutually exclusive.

To test, start in a directory containing two directories with the same prefix,
such as `demo-one` and `demo-two`. Type `cd demo`, press Tab (or your menu
key), choose a path and then run the edited command. A single match may be
inserted directly.

Regenerate the hooks after upgrading `dx`, changing command mappings or
changing the PowerShell TUI key.

## Supported Navigation Commands

Menu mode recognises these generated navigation commands:

| Commands | Candidate source |
|---|---|
| `cd` | Paths |
| `up` | Ancestors |
| `z`, `cdf` | zoxide results, if the hook includes these commands |
| `cdr` | Session recents |
| `back`, `cd-` | Back stack |
| `forward`, `cd+` | Forward stack |

By default `dx init` includes `z` and `cdf` only if zoxide is on `PATH`.

## Rust TUI Controls

| Key | Action |
|---|---|
| Arrow keys | Move selection |
| Mouse wheel / trackpad scroll | Move selection by one row, stopping at either end |
| `Tab` / `Shift-Tab` | Move forward or backward |
| `PageDown` / `PageUp` | Move by one visible page |
| Printable characters | Refine the current query |
| `Backspace` | Remove menu-entered refinement |
| `Enter` | Accept selection |
| `Escape` / `Ctrl+C` | Cancel without changing the buffer |

While the menu is open dx captures the mouse so it receives scroll events. Text
selection with the mouse is unavailable for that moment and returns as soon as
the menu closes; most terminals still allow it if you hold `Shift` or `Option`.

Arrow keys and `Tab` wrap around the ends of the list. Scrolling and the page
keys stop at the first and last candidate instead.

Backspace cannot broaden the query beyond the text that was present when the
menu opened. The status row shows the selected resolved path and any refinement
typed during the current menu session.

## Map External Commands

`DX_MENU_COMMAND_MAPPINGS` adds menu-backed filesystem completion to other
commands. Set it before generating hooks. For example, in Bash:

```bash
export DX_MENU_COMMAND_MAPPINGS="ls=path,open=path,cat=file"
eval "$(dx init bash --menu)"
```

For other shells see [mapping examples](./shell-setup.md#menu-backed-external-commands).

Mapping syntax is `<command>=<mode>,...`.

| Mode | Candidates |
|---|---|
| `path` | Files and directories |
| `directory` | Directories only |
| `file` | Regular files only |

Mappings are captured in generated hook code. Changing the variable without
rerunning `dx init <shell> --menu` or `dx init pwsh --native-menu` does not
update active bindings. Invalid or duplicate environment entries make menu
initialisation fail. On this checkout `dx init` warns and ignores invalid
`menu.command_mappings` in the configuration file instead.

Native PowerShell mappings register against `Path`, then `LiteralPath`, then the
first positional string parameter. Native applications use native command
completion. A warning is emitted when a mapped PowerShell command has no
suitable path-like parameter.

## PowerShell TUI Key

On Unix, PowerShell's Rust TUI mode binds to `Tab` by default. Set `DX_PWSH_MENU_KEY`
before generating `--menu` hooks to choose another PSReadLine key:

```powershell
Import-Module PSReadLine
$env:DX_PWSH_MENU_KEY = "F12"
Invoke-Expression ((& dx init pwsh --menu | Out-String))
```

When `dx` falls back, it attempts to invoke the key's previous PSReadLine
function. If the previous binding is a custom scriptblock, initialisation emits
a warning because PSReadLine does not expose that scriptblock for replay;
fallback uses `TabCompleteNext`.

`DX_PWSH_MENU_KEY` does not affect `--native-menu`; native mode preserves the
user's PSReadLine bindings.

## Appearance

Rows, column layout, borders and colours below apply only to the Rust TUI.
The `export` examples use Bash or Zsh syntax.

Native PowerShell reads `menu.max_results` and `menu.item_max_len` from the
configuration file at init. Regenerate and reload the hook after editing the
file. Environment overrides take effect at the next completion.

### Rows

`DX_MENU_MAX_ROWS` controls visible candidate rows. The default is `20`.

```bash
export DX_MENU_MAX_ROWS=12
```

### Columns and item width

`DX_MENU_ITEM_MAX_LEN` caps how wide a candidate may be. The default is `80`.
A positive value allows multiple columns in the Rust TUI. Zero or a negative
value selects one column there and disables label truncation in native mode.

```bash
export DX_MENU_ITEM_MAX_LEN=40
```

How the width is counted differs slightly between the Rust TUI and native
PowerShell completion; the
[Configuration Reference](./configuration.md#dx_menu_item_max_len) has the
details.

### Border

Enable a border with:

```bash
export DX_MENU_BORDER=1
```

### File colors

Use `LS_COLORS` for unselected filesystem candidates:

```bash
export DX_MENU_LS_COLORS=1
```

This requires `LS_COLORS` to be present. The selected item retains the menu's
selection highlight.

### Candidate limit

`DX_MAX_MENU_RESULTS` caps candidate sourcing for both the Rust TUI and native
PowerShell completion. The default is `1000`. PSReadLine's
`CompletionQueryItems` controls its confirmation prompt and is not treated as a
candidate limit. When more candidates exist, both menus append
`| showing first N` to the selected path in their status or tooltip line.

## Disable Menu Mode Temporarily

`DX_MENU=0` bypasses the Rust TUI only. It does not disable native PowerShell
completers. To return to ordinary completion in either mode, remove the menu
flag from your profile and open a fresh shell. Restore any PSReadLine binding
you changed separately.

Bash or Zsh:

```bash
export DX_MENU=0
```

Fish:

```fish
set -gx DX_MENU 0
```

PowerShell on Unix:

```powershell
$env:DX_MENU = "0"
```

Unset the variable or change it to another value to re-enable menu handling.

## Terminal Requirements

Only the Rust TUI needs these terminal features. It requires a TTY for keyboard input and rendering. POSIX
shells also query the terminal cursor position before reserving menu space. If
TTY access or cursor reporting is unavailable, `dx` returns control to native
completion rather than guessing a screen position.

Menu rendering keeps stdout reserved for the final shell action. This allows
hooks to capture the result while interaction continues through the TTY.

The reproducible VHS source for the documentation animation is in
[demo/README.md](./demo/README.md).

## Diagnostics

Rust TUI traces can contain the entire command line, sensitive arguments,
query, session ID and replacement text. Reproduce with dummy input in a
throwaway shell. For example, in Bash or Zsh:

```bash
export DX_MENU_DEBUG=1
```

Trigger completion, then close that shell. Inspect stderr and redact sensitive
values before sharing any excerpt. Native PowerShell does not use this trace;
check [PSReadLine bindings](./troubleshooting.md#powershell-native-menu-does-not-open) instead.

## Related Guides

- [Shell Setup](./shell-setup.md)
- [Navigation Guide](./navigation.md)
- [Configuration Reference](./configuration.md)
- [Scripting](./scripting.md)
- [Troubleshooting](./troubleshooting.md)
