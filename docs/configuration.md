# Configuration Reference

This guide describes the development checkout. If upgrading from v0.13.0,
see the [migration notes](../CHANGELOG.md#unreleased) before changing history storage.

## Precedence

When multiple sources configure the same behaviour, precedence is:

1. Command-line flags, where supported
2. Environment variables
3. Config file values
4. Built-in defaults

Use `true` or `false` for TOML booleans. Boolean environment settings accept `1/0`, `true/false`, `yes/no`, and `on/off`, in any case
and with surrounding whitespace ignored. [Invalid
Values](#invalid-values) covers what happens when a setting cannot be read.

## Config File

The default file is `dx/config.toml` beneath the platform configuration
directory. Common locations are:

- macOS: `~/Library/Application Support/dx/config.toml`
- Linux: `${XDG_CONFIG_HOME:-~/.config}/dx/config.toml`
- Windows: typically `%APPDATA%\dx\config.toml`

Set `DX_CONFIG` to use an explicit file:

```bash
export DX_CONFIG="$HOME/.config/dx-work.toml"
```

An explicitly configured file must exist and contain valid TOML.

### Supported keys

```toml
search_roots = ["/home/me/code", "/home/me/work"]

[resolve]
case_sensitive = true

[menu]
item_max_len = 80
border = false
max_rows = 20
max_results = 1000
ls_colors = false
command_mappings = "ls=path,open=path,cat=file"
pwsh_key = "Tab"
```

`search_roots` is an ordered list used for abbreviation and fallback matching.
The current working directory is appended unless it duplicates a configured
root. Matches collected across all effective roots must still be unambiguous.

Relative roots in either `search_roots` or `DX_SEARCH_ROOTS` are relative to the
query's working directory, not the config file. This defaults to the process
working directory. A relative `menu --cwd` starts there too. For example, with
`DX_SEARCH_ROOTS=roots`, `menu --cwd /work` searches `/work/roots` and `/work`.
On Windows, `\roots` uses the query's drive or share. Drive-relative roots such
as `C:roots` are ignored.

`resolve.case_sensitive` defaults to `true`.

Each `[menu]` key has an equivalent environment variable, documented under
[Menu Runtime Settings](#menu-runtime-settings) and
[Hook Generation Settings](#hook-generation-settings).

## Core Environment Variables

### `DX_CONFIG`

Explicit config file path. An empty value is treated as unset.

### `DX_SEARCH_ROOTS`

Replaces config-file search roots if at least one non-empty entry is present.
The value is a platform path list, using `:` on Unix-like systems and `;` on
Windows. Empty entries are ignored.

```bash
export DX_SEARCH_ROOTS="$HOME/code:$HOME/work"
```

### `DX_CASE_SENSITIVE`

Overrides matching case behaviour. Accepted values are `1/0`, `true/false`,
`yes/no`, and `on/off`.

```bash
export DX_CASE_SENSITIVE=false
```

### `DX_FRECENCY`

Whether the generated hooks install `z` and `cdf`. By default `dx init` decides
by looking for zoxide on `PATH`, since those commands are useless without it.

Set it to force the answer, which is worth doing if `PATH` gains zoxide only
after the line that runs `dx init`:

```bash
export DX_FRECENCY=1
```

Read when hooks are generated, so re-run `dx init` after changing it. An
unrecognised value leaves automatic detection in effect.

## Bookmark Storage

### `DX_BOOKMARKS_FILE`

Explicit bookmarks TOML path.

### `XDG_DATA_HOME`

`dx` uses the first available location, ignoring empty overrides:

1. `DX_BOOKMARKS_FILE`
2. `$XDG_DATA_HOME/dx/bookmarks.toml`
3. `dx/bookmarks.toml` under the platform data directory, typically
   `~/.local/share` on Linux, `~/Library/Application Support` on macOS or
   `%APPDATA%` on Windows
4. `dx/bookmarks.toml` under the system temporary directory if no data
   directory can be determined

Changing the location does not move or delete existing bookmarks. Writes can
leave a sibling lock file, for example `bookmarks.toml.lock`. Leave it in
place while using the store. Removing hooks does not remove saved data.

## Session Storage

### `DX_SESSION`

Session identifier used by back/forward stacks and recent directories. Generated
shell hooks set it to the shell process ID when it is not already present.
A child shell that inherits the ID shares the history. For explicit IDs, see
[session selection across versions](scripting.md#dx-stack).

### `XDG_RUNTIME_DIR`

With an absolute `XDG_RUNTIME_DIR`, `dx` stores one JSON file per session ID in
`$XDG_RUNTIME_DIR/dx-sessions`. The runtime directory must already exist.
On Unix, it and `dx-sessions` must belong to the effective user and must not
allow group or other users to write. Use a private runtime directory (`0700`),
not `/tmp`. Existing `0755` session directories and `0644` files are accepted
if owned by the user. `dx` rejects paths containing `..` and unsafe links.
It does not change existing permissions.

If `XDG_RUNTIME_DIR` is unset or not absolute, the development checkout uses
these locations instead of the v0.13.0 temporary `dx-sessions` directory:

- Unix: `dx-sessions-<effective UID>` under the system temporary directory
  (usually `$TMPDIR` or `/tmp`). The directory must belong to the effective
  user and have mode `0700`. New session files use mode `0600`. `dx` rejects
  untrusted parent directories, but accepts shared sticky directories such as `/tmp`.
- Windows: `%LOCALAPPDATA%\dx-sessions-local`, inheriting the local profile's
  permissions. Without an absolute, accessible `LOCALAPPDATA`, history is unavailable.

If the location is unsafe, stack commands fail and history completion returns
no candidates. `dx` does not repair permissions or switch to a shared store.
Upgrading starts fresh history for fallback users. `dx` does not read, migrate
or delete the old `dx-sessions` fallback in the temporary directory. That data
may still be readable by others. Windows history can now survive temporary
file cleanup; the usual seven-day stale session cleanup still applies.

Most users should let generated hooks manage session identity.

### Session file lifecycle

A session write can remove other sessions' history last modified more than
seven days ago. Cleanup skips busy sessions and the session being updated.
A marker normally limits scans to once an hour.
Reads and previews do not run cleanup.

Existing session JSON needs no conversion. Upgrade all writers together and
leave `.session-*.lock` files in place. A writer waits up to two seconds for
a busy lock. See [session locking and limitations](specs/session-stacks.md#file-replacement).

Closing a shell does not delete its history. Reusing an ID can recover old
paths even after seven days if no sweep has removed the file. `dx stack --clear`
clears both directions by default but retains `cwd` and can create a session
file. It is not a data wipe. For complete removal, stop all writers first and
check which stores belong to you, including any old temporary fallback.

Each direction of a session's history is capped at 5000 entries. Beyond that the
oldest are dropped.

## Menu Runtime Settings

### `DX_MENU`

Set to `0` to bypass the Rust `--menu` binding while keeping hooks loaded.
It does not disable PowerShell `--native-menu`. Native completion also ignores
Rust menu rows, borders, colours and debug tracing.

This one is read by the generated shell hook rather than by `dx`, so it has no
config-file equivalent.

### `DX_MAX_MENU_RESULTS`

Config key: `menu.max_results`.

Maximum candidates sourced for a Rust TUI or native PowerShell menu invocation.
Default: `1000`. Native PowerShell captures `menu.max_results` and
`menu.item_max_len` when you run `dx init pwsh --native-menu`. Regenerate and
reload the hook after changing the file. Environment overrides apply at each
completion. Removing them restores the captured values. PSReadLine’s
`CompletionQueryItems` does not set the candidate limit.

### `DX_MENU_MAX_ROWS`

Config key: `menu.max_rows`.

Maximum visible candidate rows: `1` to `65535`. A missing or out-of-range
file value uses `20`. An invalid environment override keeps the file value
or, if none applies, `20`.

### `DX_MENU_ITEM_MAX_LEN`

Config key: `menu.item_max_len`.

Maximum candidate cell width or native PowerShell list-item length. Default:
`80`. Native PowerShell captures `menu.item_max_len` at `dx init pwsh --native-menu`
and checks `DX_MENU_ITEM_MAX_LEN` at each completion. Reload regenerated hooks
after editing the file. Native truncation keeps the end of the label and
prefixes it with `…`.

The Rust TUI counts terminal cells, so a double-width character such as a CJK
ideograph uses two of the budget. Native PowerShell counts text elements
instead, which means a wide label can render up to twice this many cells.

- Positive values enable multicolumn layout with that width.
- Zero or negative values disable multicolumn layout and native label truncation.
- Empty or invalid values leave the file setting or default in effect.

### `DX_MENU_BORDER`

Config key: `menu.border`. Enables the menu border. The default is off.

### `DX_MENU_LS_COLORS`

Config key: `menu.ls_colors`. Enable it to style unselected filesystem
candidates using `LS_COLORS`; both this setting and a non-empty `LS_COLORS` are
required. The selected item always uses the menu highlight.

### `DX_MENU_DEBUG`

Enable to print Rust menu diagnostics to stderr. Traces can include the full
command line, paths and session ID. Use synthetic inputs or redact traces
before sharing. There is no config-file equivalent.

## Hook Generation Settings

Regenerate hooks and start a new shell after changing these settings.
`dx init` warns and uses defaults if it cannot load the file. For applicable
menu modes it warns and ignores invalid mappings or PowerShell keys from the
file, but rejects invalid values supplied through the environment. Plain
`dx init` does not validate menu mappings.

### `DX_MENU_COMMAND_MAPPINGS`

Config key: `menu.command_mappings`.

Comma-separated external command mappings:

```text
ls=path,open=path,cat=file
```

Valid modes are:

- `path`: files and directories
- `directory`: directories only
- `file`: regular files only

Mappings apply when hooks are generated with `--menu`, or with PowerShell's
`--native-menu`. Invalid or duplicate entries fail hook generation when they come
from the environment, and are reported and ignored when they come from the config
file.

### `DX_PWSH_MENU_KEY`

Config key: `menu.pwsh_key`.

PowerShell-only PSReadLine key for the Rust TUI mode. Default: `Tab`. It does not
affect `--native-menu`, which preserves the existing PSReadLine key map.

```powershell
$env:DX_PWSH_MENU_KEY = "F12"
Invoke-Expression ((& dx init pwsh --menu | Out-String))
```

## Command-Level Limits

Completion commands accept a per-invocation limit:

```bash
dx complete paths --limit 20 project
```

`--limit` is accepted by every completion subcommand.

## Invalid Values

An unrecognised boolean or unparsable numeric environment override leaves the
file value or default in effect. TOML types still matter: `case_sensitive = 1`
is a file error even if `DX_CASE_SENSITIVE=true` is set.

A missing default file is fine. A missing explicit file, unreadable file or
invalid TOML configuration stops `resolve`, `complete` and `menu`. `navigate`,
`bookmarks` and `stack` do not load this file. A successful [hook generation](#hook-generation-settings)
does not fix the error for subsequent commands.

## Internal Variables

Variables such as `DX_RESOLVE_GUARD` are managed by generated hooks and are not
stable user configuration.

## Related Guides

- [Navigation Guide](./navigation.md)
- [Interactive Menu](./menu.md)
- [Scripting](./scripting.md)
- [Troubleshooting](./troubleshooting.md)
