# Interactive menu

How `dx menu` interprets a command line and returns one JSON action.

## Inputs and actions

Pass `--buffer` and a zero-based UTF-8 byte `--cursor`. A cursor past the end or inside a character produces `noop`, not a clamped edit. `--cwd` and `--session` default to the process directory and `DX_SESSION`. `--shell` defaults to `bash`; `--prompt-row` supplies a known terminal row.

For example, a single match for `cd sr` can produce `{"action":"replace","replaceStart":3,"replaceEnd":5,"value":"src/","terminal":"clean"}`. The other actions are `cancel` (leave the line alone) and `noop` (allow fallback).

## Navigation commands

`cd` uses `paths`, `up` uses `ancestors`, `cdf` and `z` use `frecents`, `cdr` uses `recents`. `back` and `cd-` use stack back; `forward` and `cd+` use stack forward. Unsupported or empty input gives `noop` without an explicit mode.

## Explicit mode

[Mapped commands](menu-command-mappings.md) pass `--mode path`, `directory` or `file`. This overrides command inference. The menu does not read the mapping list again.

## Mapped candidates

Use the matching `dx complete filesystem` source, including directory expansion and kind filtering. No initial candidates means `noop`, not an empty interactive menu.

## Filesystem input

Interpret home, roots, explicit relatives, separators and trailing separators using native rules. Preserve whitespace within the parsed query and keep native paths until formatting. Unreadable entries need not prevent other results. **Windows caveat:** the style check recognises `../` but not `..\` as a parent prefix.

## Candidate order

Use [completion](completions.md) order, with `./` for an empty `cd` query. The Rust menu takes its result limit from `DX_MAX_MENU_RESULTS`, then `menu.max_results`, then the default of 1,000. [Native PowerShell](shell-hooks.md#native-powershell-menu) captures the file setting at init. Remove duplicate paths. For ancestors, frecents, recents and stack, the Rust menu excludes the current directory and symlinks to it, then counts distinct paths in completion order towards the limit. It reports overflow only if another eligible path exists. The same rules apply after a filter edit. Filesystem modes keep their source limits and do not exclude the current directory. Session sources use the selected session. `--cwd` sets filesystem context; ancestors still start at the process directory.

## One result

On every platform, one initial result with no hidden matches can return `replace` without opening a terminal. `terminal: clean` means no prompt redraw or geometry is needed.

## Unavailable interaction

Unix setup, draw or input failure gives `{"action":"noop"}` with status 0. Diagnostics are normally silent; `DX_MENU_DEBUG` enables tracing. Non-Unix builds return `noop` when choosing a result would require interaction. PowerShell also offers `--native-menu`.

## Captured output

Capturing stdout does not preclude interaction. Unix input can use `/dev/tty`; drawing uses stderr or the terminal directly for PowerShell. After drawing, replacements and cancellations include `terminal: dirty`, `redrawRow` (zero-based command row after reserving space) and `scrollRows` (lines scrolled). The hook can then repaint at the new position.

## Terminal cleanup

The menu draws inline below the prompt. On selection, cancellation or failure it attempts to release mouse tracking, clear reserved rows, restore the cursor and disable raw mode as applicable. A failed mouse capture need not prevent keyboard use.

## While the menu is open

[Typing](dx-menu-filtering.md) can shrink and expand the list within the reserved area. Keep the status row and clear vacated rows in either border style. Narrowing to one result does not confirm it automatically.

## Page keys

Page Down and Page Up move by the current visible row count in a single column, or by [grid capacity](dx-menu-multicolumn.md). Stop at either end without wrapping. Paging changes selection, not the query, ordering or output format.

## Status row

Show the selected full path on the left, not its shortened label. Show hidden-result information after it when space permits. Only newly typed characters appear on the right, prefixed by `/`, not `filter:`. Do not repeat the initial query.

## Narrow displays

Omit overflow information first. Cap the width of the refinement and truncate the two strings independently. Hide the refinement when space is too tight to retain useful selection text.

## Path labels

For `paths`, `path`, `directory` and `file`, show local children without `./` for empty or bare input. Preserve explicit `./`, parent-relative, `~/` and absolute styles where representable. Labels do not determine identity, ranking, status text or what gets inserted.

## Colours

To colour labels in lists and grids, populate `LS_COLORS` and set `ls_colors = true` under `[menu]`. The environment override `DX_MENU_LS_COLORS` accepts `1`, `true`, `yes` or `on` (case-insensitive) to enable colours. Otherwise labels are monochrome. Selection highlighting wins. Colours never enter the status text, action or inserted value.

## Resizing

A terminal resize cancels the menu, including during a burst of wheel events. A failed redraw while changing list height instead yields `noop` and triggers cleanup. Neither uses stdout for drawing.

## Replacement range

For built-in `cd` completion, every shell gets `noop` for `cd -`, an unknown flag such as `cd -x foo`, or a cursor still on `-L`, `-P` or `--`. After a recognised flag and a space, Bash, Zsh and Fish can complete the path. PowerShell still returns `noop`.

Replace from `replaceStart` inclusive to `replaceEnd` exclusive. Returned offsets are bytes for Bash, Unicode scalar counts for Zsh and Fish and UTF-16 units for PowerShell. The range ends at the cursor, not the end of the word. Preserve the command and recognised `cd` flags. A command without a following space gets a space before the value. For example, with the cursor after `pr` in `cd pr --flag`, selecting `projects` gives `cd projects/ --flag`. See [mapped commands with multiple arguments](menu-command-mappings.md#multiple-arguments).

## Path formatting

Keep explicit anchors when possible, otherwise use an absolute path. Keep drive and UNC prefixes. Use shell-specific quoting or escaping, leaving a home prefix expandable. A directory with spaces might become `'my project/'` in Bash; the parser also accepts `'my project'/`. Invalid UTF-8 or control characters give `noop` rather than an unsafe replacement.

## Directory separators

Append a native separator for `paths`, mapped `directory` and directories in mapped `path`. Do not add one to files or navigation selectors. When quoting the directory, include the separator inside the quotes.
