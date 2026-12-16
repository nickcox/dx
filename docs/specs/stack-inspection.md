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

Listing, completion and previews do not create directories, lock files or cleanup markers. They read existing history even if it is more than seven days old or a writer holds the lock. They do not run cleanup.
