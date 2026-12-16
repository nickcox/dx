# Cross-shell navigation contracts

## 1. Overview

These contracts apply to Bash, Zsh, Fish and PowerShell. Rust resolves paths, selects candidates and manages stack state. Shell hooks change the current directory and update the command line.

## 2. Architecture Contract

`dx` uses a two-layer architecture:

1. **Core CLI binary** (Rust): resolves paths, computes candidates, applies stack transitions, and emits machine-readable outputs.
2. **Shell hooks** (Bash/Zsh/Fish/PowerShell): call CLI commands, apply local shell buffer updates and directory changes, and route completion/menu interactions.

### 2.1 Core contract boundaries

- `dx resolve` returns one resolved path on success.
- `dx complete paths` and peer completion modes return completion candidates for shell consumption.
- `dx navigate` performs selector resolution for `up|back|forward` in Rust.
- `dx stack` handles `push`, `back` and `forward` operations.
- `dx menu` returns JSON actions for shell buffer replacement logic.

## 3. Commands

## 3.1 Path resolution

- `dx resolve <query>`
- For queries starting with `/`, `./`, `../`, `~`, or `~/`, resolution first uses filesystem/direct-path semantics.
- For leading `/` queries: if direct resolution misses, abbreviation/fallback remains rooted at `/` (filesystem root semantics), without generic search-root/cwd fallback.
- For `./`, `../` and `~/`, abbreviate only under the indicated directory. Do not try other roots, step-up aliases or bookmarks.
- After a direct miss, resolution reports `PathNotFound` if it cannot determine the home directory for a home-relative query or there is no name left to abbreviate (for example `~/` when the home directory does not exist).

## 3.2 Completions

- `dx complete paths [query]`
- For `paths` queries starting with `/`, `./`, `../`, `~`, or `~/`, completion first uses filesystem/direct-path semantics; if that pass has matches, they are returned.
- For leading `/` queries with no expansion results, abbreviation/fallback completion remains rooted at `/` (filesystem root semantics) rather than using generic search roots/cwd injection.
- For `./`, `../` and `~/` with no expansion results, completion searches for abbreviations only under the indicated directory, without bookmarks.
- If direct expansion finds nothing and the home directory cannot be determined for a home-relative query, or there is no remaining name to abbreviate, `paths` returns no candidates. It does not search elsewhere.
- `dx complete ancestors [query]`
- `dx complete frecents [query]`
- `dx complete recents [query]`
- `dx complete stack --direction <back|forward> [query]`

## 3.3 Navigation and stack

- `dx navigate <up|back|forward> [selector]`
- `dx stack push <path>`
- `dx stack back [--target <absolute-path>] [--preview]`
- `dx stack forward [--target <absolute-path>] [--preview]`

## 3.4 Menu boundary

- `dx menu --buffer <line> --cursor <byte-offset> [--cwd <path>] [--session <id>] [--prompt-row <row>]`
- stdout emits machine-readable JSON action payloads (`noop` or `replace`).

## 3.5 Initialization

- `dx init <bash|zsh> [--menu]` warns on stderr and ignores `--command-not-found` if requested. Existing handlers are unchanged.
- `dx init <fish|pwsh> [--menu] [--command-not-found]`
- PowerShell also supports `--native-menu` instead of `--menu`.

## 4. Shell Hook Integration

### Internal single-path interface

Put `--hook-path` immediately after `dx`. This prefix is not part of public completion or help output.

```text
dx --hook-path resolve -- QUERY
dx --hook-path navigate up|back|forward [--session ID] [-- SELECTOR]
dx --hook-path complete recents [--session ID] [-- QUERY]
dx --hook-path complete frecents [-- QUERY]
dx --hook-path stack push [--session ID] -- PATH
dx --hook-path stack back|forward [--session ID] [--preview] [--target PATH]
```

- Status 0: read one absolute UTF-8 path. Remove only the final LF. Preserve spaces and other Unicode. Do not split or trim the result.
- Status 3: unsafe path or invalid UTF-8 input. Stdout is empty. Stop without retrying native resolution, selecting another candidate or changing history. Stack commands check the destination before changing the stack.
- Status 1: ordinary failure, including no match. Status 2: invalid syntax, unsupported hook commands and help or version requests. These requests leave stdout empty. Never navigate using stdout from a failed command.

Recent and frecent jumps request the first match, not a list. Do not pass `--limit`, `--json` or `--list`. Both frecent modes trim the query and pass it as one argument if non-empty. Jumps use `zoxide query --`, so a leading hyphen is literal. Ordinary completion uses `zoxide query --list` without the delimiter, so zoxide can interpret that query as an option. Only one trailing LF is removed. CR, LF or NUL anywhere in the remaining path is unsafe. dx cannot detect paths omitted or altered by zoxide before it writes the record.

## 4.1 Thin-wrapper model

- Hooks call native shell primitives (`builtin cd` / `Set-Location`) for directory changes.
- Hooks call `dx stack push` around successful transitions where required by mode semantics.
- `back` and `forward` call `dx stack back` and `dx stack forward` respectively, with `--target` when a selector specifies the destination.

## 4.2 Selector and completion model

- Completion mode routing is explicit and command-bound.
- Selector resolution for navigation remains in Rust via `dx navigate`.

## 4.3 Menu split I/O model

- stdout is reserved for machine-readable JSON action payloads.
- The inline menu uses the terminal for input and rendering. In PowerShell, the PSReadLine key handler calls `dx menu --shell pwsh` and applies the returned action. With `--native-menu`, PSReadLine handles completion without calling `dx menu`.
- Shell wrappers may parse payloads differently per shell, but must remain dependency-free and adhere to the same action contract.

## 5. PowerShell Initialization Contract

PowerShell init output must be evaluated as a single script block, using `Out-String`:

```powershell
Invoke-Expression ((& dx init pwsh | Out-String))
```

For menu mode:

```powershell
Invoke-Expression ((& dx init pwsh --menu | Out-String))
```
