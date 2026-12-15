# Inspect history

What `dx stack --list` returns for a [session](session-stacks.md).

## List entries

Use `dx stack --list`, optionally with `--session ID`. Do not combine it with `--clear` or a stack subcommand.

## Choose a direction

`--direction back` lists undo history, `forward` lists redo history and `both` (the default) lists undo then redo.

## Plain output

Each direction starts with its nearest entry. Print one absolute path per line, including repeated visits, without a heading or the current position as a separate row. For example, `undo: [A, B]` and `redo: [C, D]` give B, A, D, C on separate lines. Empty history prints nothing and succeeds.

## JSON

`dx stack --list --json` uses the [completion format](completions.md): `path`, `label` and a continuous one-based `rank` across both directions. Empty history produces `[]`.

## Effect on history

Listing does not save changes to the stack. Creating the storage directory and cleaning up expired sessions are still possible.
