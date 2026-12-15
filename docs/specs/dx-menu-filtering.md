# Menu filtering

How edits affect the [interactive menu](dx-menu.md) without editing the shell buffer.

## Type to search

Each printable character, including `j` and `k`, extends the initial query. Re-run the same candidate source rather than filtering the displayed strings. This lets `~/D`, abbreviations and matches hidden by the result limit work. Case rules depend on the source.

## Backspace and empty results

Backspace removes one newly typed character, never part of the initial query. Starting with `sr`, typing `c` and pressing Backspace returns to `sr`. At that point Backspace does not search again. An empty starting query can return to empty. A search with no matches keeps a minimal interactive list and status area so you can edit or cancel.

## Leaving the menu

Only the final action goes to stdout. Escape or Ctrl+C returns `cancel` with redraw information after rendering. Discard any refinement, even after typing and deleting it. `noop` is distinct: the hook may try normal completion.

## Choosing a match

Up, Down, Tab and Shift+Tab wrap through the current results. Page keys and the mouse wheel stop at the ends. Enter accepts the selected path as a `replace` action, not the filter text. With no selected result there is nothing to insert.
