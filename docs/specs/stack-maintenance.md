# Clear history

How `dx stack --clear` affects a [session](session-stacks.md).

## Clear entries

`dx stack --clear` clears history for the selected session. Do not combine it with `--list` or a stack subcommand.

## Choose a direction

`--direction back` clears only undo entries. `--direction forward` clears only redo entries. `both` or no direction clears both.

## Current directory

Clearing keeps `cwd` and the session identity. It does not change the shell’s working directory.

## Empty history

Repeating a clear succeeds even if the selected history is empty. The operation still writes session state and can create a missing file.

## Output

Success exits 0 with no stdout. Failure reports on stderr and exits non-zero.
