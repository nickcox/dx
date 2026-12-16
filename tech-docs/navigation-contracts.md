# Cross-shell navigation contracts

## Responsibilities

Rust resolves paths, ranks candidates, selects destinations and updates session
history. Only the calling shell can change its own directory and edit its command
line. Bash, Zsh, Fish and PowerShell therefore delegate matching to the same CLI
but apply the results with native shell operations.

See [scripting](../docs/scripting.md) for public commands and output modes.
The [behaviour reference](../docs/specs/README.md) describes the decisions that
must agree across shells:

- [Path resolution](../docs/specs/path-resolution.md) requires one destination.
  [Completion](../docs/specs/completions.md) can offer several. Both respect an
  explicit starting directory so an abbreviation cannot silently jump elsewhere.
- [Navigation wrappers](../docs/specs/shell-hooks.md#navigation-wrappers) use
  `dx navigate` for selectors. A new visit can use `dx stack push`, but history
  traversal must not push another visit. The wrappers preview `dx stack back`
  or `dx stack forward`, change directory, then apply the move with `--target`.
  This avoids advancing [history](../docs/specs/session-stacks.md) when the
  shell cannot enter the destination.
- [Shell initialisation](../docs/specs/shell-hooks.md) installs the wrappers.
  PowerShell needs the generated script as a single block, so pass it through
  `Out-String` before evaluation.

## Internal single-path interface

The CLI also accepts `--hook-path` immediately after `dx`. This is not a public
scripting option. All four shells use it for `cd`, `up`, recent and frequent
directory jumps, and history recording and traversal. Fish and PowerShell also
use it for unknown-command resolution. Interactive completion still requests
lists through ordinary CLI calls.

Bash, Zsh and Fish save the origin locally until the native change succeeds.
If the new `PWD` differs from the checked destination (for example, after a
`CDPATH` match), they check it before pushing the origin. If the origin push
fails, they skip the destination push. These are separate writes, not an
atomic pair. Recording failures do not change the native command status.

```text
dx --hook-path resolve -- QUERY
dx --hook-path navigate up|back|forward [--session ID] [-- SELECTOR]
dx --hook-path complete recents [--session ID] [-- QUERY]
dx --hook-path complete frecents [-- QUERY]
dx --hook-path stack push [--session ID] -- PATH
dx --hook-path stack back|forward [--session ID] [--preview] [--target PATH]
```

For `cd` only, Bash, Zsh and Fish set `DX_CD_MODE` for the checked `resolve` call. In `logical` mode, dx keeps the spelling of an absolute `PWD` without `..` if it names the process directory. Otherwise dx uses the process directory. In `physical` mode, leading `..` components use the process directory. If `..` follows a directory name, dx checks the literal path through the filesystem instead of removing the name lexically. Ordinary `dx resolve` ignores `DX_CD_MODE`.

- Status 0: read one absolute UTF-8 path. Remove only the final LF. Preserve spaces and other Unicode. Do not split or trim the result.
- Status 3: unsafe path or invalid UTF-8 input. Stdout is empty. Stop without retrying native resolution, selecting another candidate or changing history. Stack commands check the destination before changing the stack.
- Status 1: ordinary failure, including no match. Status 2: invalid syntax, unsupported hook commands and help or version requests. A write or flush failure can leave partial output and return status 1 after a stack change was saved. Never navigate using stdout from a failed command.

Recent and frecent jumps request the first match, not a list. Do not pass `--limit`, `--json` or `--list`. Both frecent modes trim the query and pass it as one argument if non-empty. Jumps use `zoxide query --`, so a leading hyphen is literal. Ordinary completion uses `zoxide query --list` without the delimiter, so zoxide can interpret that query as an option. Only one trailing LF is removed. CR, LF or NUL anywhere in the remaining path is unsafe. dx cannot detect paths omitted or altered by zoxide before it writes the record.

## Menu input and output

Hooks capture stdout to read a single [JSON action](../docs/specs/dx-menu.md#inputs-and-actions).
The inline menu therefore reads input from the terminal and draws on stderr or
the terminal, not stdout. Debug traces can also appear on stderr.

`replace` edits the buffer, `cancel` preserves it without native completion and
`noop` allows fallback. See [actions and fallback](../docs/specs/shell-hooks.md#actions-and-fallback)
for validation and redraw rules. PowerShell's [native menu](../docs/specs/shell-hooks.md#native-powershell-menu)
uses PSReadLine completion instead of calling `dx menu`.
