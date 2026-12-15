# Menu columns

How the [interactive menu](dx-menu.md) lays out and navigates results.

## Item width

In the Rust menu, `DX_MENU_ITEM_MAX_LEN` overrides the [configuration file](../configuration.md). [Native PowerShell](shell-hooks.md#native-powershell-menu) reads the file at init and the environment at completion time. A positive value caps label width for layout. Zero or less selects one column. Missing, blank or unparseable input leaves the file setting or built-in default of 80.

## Column count

Take the lesser of the longest label width and the positive cap, then add two cells of padding. Divide available content width by this cell width, rounding down. Use at least one column and no more than the number of results for a non-empty list. Distribute extra space across columns.

## Reading order

Fill rows from left to right without changing source order. With three columns, the fourth item starts the second row.

## Arrow keys and wheel

Left and Right move by one item, like Shift+Tab and Tab. All four wrap between the first and last items. Up and Down move within a column and wrap into an adjacent column, skipping empty cells. Wheel movement stops at the ends. Enter confirms the highlighted path.

## Page keys

A page is visible rows times columns: four rows of three move twelve positions. Page Up and Page Down clamp at the first and last items without wrapping.

## Long labels

Measure terminal cells, not bytes. Keep the tail after an ellipsis without splitting a grapheme cluster. The status row uses the selected path rather than the shortened label. Neither truncation changes the replacement.

## Changing height

Recompute the row count as filtering changes the grid. Shrink to fit within the row limit, keeping at least a minimal empty state. Redraw borders or the borderless separator and clear leftover rows and scrollbar marks.

## Row limit

`DX_MENU_MAX_ROWS` controls visible candidate rows, not the result count. A whole number from 1 to 65,535 overrides the file setting. Blank, non-numeric, zero, negative or larger values leave the file setting or the default of 20 in effect.

## Shell actions

The layout never changes the protocol: accept returns `replace`, explicit cancellation returns `cancel`, and unavailable interaction can return `noop`.
