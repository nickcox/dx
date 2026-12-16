# Shell Hook Guarding Strategy

This document describes the guard and fallback behavior implemented by generated hooks from `dx init`.

For a full list of user configuration options (config file keys, env vars, and per-command overrides), see the [configuration reference](../docs/configuration.md).

## Goals

- Preserve native shell behavior for non-path-like command typos.
- Attempt `dx resolve` only when the token looks path-like.
- Prevent command-not-found recursion loops.
- Keep directory-changing semantics in shell wrappers, not in `dx`.

## Path-Like Heuristic

Bash and Zsh run handlers in a subshell. For both shells, `dx init` warns on stderr and ignores `--command-not-found` without replacing an existing handler. This prevents dx from recording a directory the shell never entered.

Fish and PowerShell command-not-found handlers only attempt `dx resolve` when the command token:

- contains `/`, `-`, `_` or `..`
- starts with `.` or `~`

For non-path-like tokens, the Fish handler prints `command not found` to stderr and returns 127. PowerShell returns control to normal lookup.

After a successful move, the Fish handler returns 0. Fish reports status 127 after the handler runs, whatever the handler returns. Use explicit `cd` when checking status.

## Recursion Guard

- Handlers check `DX_RESOLVE_GUARD` first.
- If already set, they do not call `dx resolve` and return native command-not-found behavior.
- For guarded resolve calls, handlers set `DX_RESOLVE_GUARD=1` only for the nested resolve invocation, then clear it.

## cd Wrapper Contract

- Wrappers call native shell directory-change primitives (`builtin cd` / `Set-Location`) and record stack state via `dx stack push`.
- `dx` never changes the shell process directory itself; it only returns paths/state transitions.
- For `/`, `./`, `../`, `~`, and `~/` prefixes, `dx resolve` tries direct filesystem resolution first.
- For leading `/` misses, fallback resolution remains rooted at `/` (root-anchored semantics).
- For `./`, `../` and `~/` misses, abbreviations stay under the indicated directory. Other search roots and bookmarks do not participate.
- If `dx resolve` fails, wrappers fall back to native `cd` behavior with original arguments.

## Navigation Wrapper Contract

- Selector resolution for `up|back|forward` is delegated to Rust via `dx navigate`.
- Forward-navigation wrappers seed and record via `dx stack push` around successful navigation.
- Stack-transition wrappers (`back`/`forward`/`cd-`/`cd+`) use `dx stack undo`/`dx stack redo` (and `--target` for selector-based jumps) and must not call extra `dx stack push` operations as part of the transition itself.

## Source of Truth

The [hook generators](../src/hooks/) assemble shell scripts from [shell-specific templates](../src/hooks/templates/).

## Menu Integration

The `dx menu` command provides an interactive TUI selection menu for directory navigation. It is **opt-in** and disabled by default.

### Enabling

Pass `--menu` to `dx init` to generate hooks with menu support:

```sh
# Zsh
eval "$(dx init zsh --menu)"

# Bash
eval "$(dx init bash --menu)"

# Fish
dx init fish --menu | source

# PowerShell
Invoke-Expression ((& dx init pwsh --menu | Out-String))
```

### How It Works

When menu mode is enabled, pressing Tab on a dx navigation command (`cd`, `up`, `cdf`, `z`, `cdr`, `back`, `forward`, `cd-`, `cd+`) opens an interactive TUI list of candidates. Use arrow keys, Tab, or Shift+Tab to move selection, type characters to filter candidates (including lowercase `j`/`k`), Enter to select, and Esc or Ctrl+C to cancel.

- **Select**: replaces the query in the command buffer with the chosen path
- **Cancel after typing**: preserves typed filter refinement by applying a final `replace` action
- **Cancel without typing**: falls back to native completion / noop semantics

For unmapped non-dx commands, Tab behaves normally (native completion). If `DX_MENU_COMMAND_MAPPINGS` is set before `dx init <shell> --menu` runs, generated hooks can route mapped external commands through the same menu path with an explicit `dx menu --mode <mode>` invocation. Mapped modes are `path` for files and directories, `directory` for directories only, and `file` for regular files only.

Mapped command registrations are captured in generated hook output. After changing `DX_MENU_COMMAND_MAPPINGS`, re-run `dx init <shell> --menu` and reload the regenerated hooks. Noop, error, invalid payload, no candidate, or runtime-disabled paths still fall back to native shell completion behavior.

PowerShell menu mode binds `Tab` by default. `DX_PWSH_MENU_KEY` can be set before `dx init pwsh --menu` to bind a different PSReadLine key. Generated PowerShell hooks capture the configured key's previous PSReadLine function before installing dx's handler and use that previous function for fallback when it can be replayed safely. If the previous function is `CustomAction`, hook evaluation prints a stderr warning because PSReadLine does not expose the original scriptblock for replay; fallback uses `TabCompleteNext`.

### Runtime Disable

Set `DX_MENU=0` to disable the menu at runtime without regenerating hooks:

```sh
export DX_MENU=0
```

### Fallback Behavior

The menu boundary contract uses split I/O:

- `dx menu` writes machine-readable JSON actions to stdout (`noop` or `replace` with `replaceStart`/`replaceEnd`/`value`).
- When hooks capture stdout, the interactive menu needs a separate terminal for input and rendering. On POSIX shells, use `/dev/tty`.
- Once the menu opens with candidates, it must wait for selection, cancellation or an unrecoverable error. On every exit, restore terminal settings and release any mouse capture acquired by the menu.

Current runtime behavior:

- **Menu disabled (`DX_MENU=0`)**: hooks use native completion paths.
- **Successful replace/select**: hooks apply the returned replace action.
- **Cancel with query change**: `dx menu` may return replace to preserve typed refinement.
- **No candidates**: `dx menu` returns noop and hooks follow fallback behavior.
- **No TTY / degraded path**: `dx menu` returns noop and hooks follow fallback behavior.
- **Non-Unix builds**: the inline `dx menu` TUI is currently Unix-only. PowerShell users on Windows who want a menu should generate structured native completion providers with `dx init pwsh --native-menu` instead.
- **Noop/error/non-replace fallback**: Bash and Fish use their native completion fallback; Zsh uses `zle expand-or-complete` (native completion-equivalent); PowerShell attempts to invoke the configured key's previous PSReadLine function and falls back to `TabCompleteNext` if that function cannot be replayed.
- **dx not found or invalid JSON**: hooks follow fallback behavior.
- **POSIX payload parsing hardening**: Bash/Zsh/Fish wrappers deterministically extract and validate `action`, `replaceStart`, `replaceEnd`, and escaped `value`; invalid payloads (including non-replace actions when replace is required) take native completion fallback paths.
- **PowerShell payload parsing**: remains structured JSON parsing via `ConvertFrom-Json`.

### Path replacement

`dx menu` resolves relative paths against the directory the hook passes in `--cwd`. In Bash, Zsh and Fish, the menu preserves `cd` flags and replaces only the path. For POSIX-style `cd` flags, `dx menu --shell pwsh` returns `noop` so PSReadLine can handle completion.

PowerShell uses an explicit `cd` wrapper rather than `ProxyCommand` to keep unsupported flags separate from path arguments and preserve the existing JSON parsing and completion fallback.

### Troubleshooting

If the menu doesn't appear when pressing Tab:

1. Verify `--menu` was passed to `dx init`
2. Check that `dx` is on your PATH: `command -v dx`
3. Verify candidates exist: `dx complete paths <query>`
4. By default, path completion includes the current directory as an implicit root; set `DX_SEARCH_ROOTS` to add or override broader roots
5. Check runtime disable: `echo $DX_MENU` (should not be `0`)
6. Enable debug diagnostics: `export DX_MENU_DEBUG=1` — this emits per-invocation trace on stderr showing buffer, cursor, parsed mode, candidate count, and action taken


### Multicolumn Menu (Optional)

`DX_MENU_ITEM_MAX_LEN` controls optional multicolumn rendering for `dx menu`:

- unset / empty / non-numeric: multicolumn default behavior
- `>= 1`: multicolumn enabled with dynamic columns computed from terminal width and max cell text length
- `<= 0`: single-column behavior

`DX_MENU_BORDER` controls whether a border is drawn around the menu list/grid:

- truthy (`1` / `true` / `yes` / `on`): border enabled
- unset / empty / `0` / `false` / `no` / `off`: border off (default)

The selected full path remains visible in the status line even when grid cells are truncated.
