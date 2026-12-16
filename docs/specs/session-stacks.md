# Session history

How `dx stack` records visits in the development checkout. See the
[upgrade notes](../../CHANGELOG.md#unreleased) for differences from v0.13.0.

## Storage directory

Stack writes create `dx-sessions` under an absolute `XDG_RUNTIME_DIR`. Otherwise they use `dx-sessions-<effective UID>` in the Unix temporary directory or `dx-sessions-local` under `LOCALAPPDATA` on Windows. Listing, completion and previews do not create files or directories. See [storage requirements and upgrade behaviour](../configuration.md#xdg_runtime_dir).

## Session identity

For scripts that also run on v0.13.0, use `dx stack push --session 123 /src`
and put the option once after `back` or `forward` too. The release ignores
an ID before these subcommands and can use `DX_SESSION` instead. For listing
and clearing, use `dx stack --session 123 --list` or `dx stack --session 123 --clear`.

In the development checkout, `dx stack --session 123 push /src` and `dx stack push /src --session 123` both use `123.json`. The same rule applies to `back` and `forward`, including `--preview`. A non-blank explicit ID takes priority over `DX_SESSION`. If both positions specify different non-blank IDs, the command fails before accessing either file. Use ASCII letters, digits, hyphens and underscores. Stack commands fail without an ID rather than guessing the parent process.

## Session data

A missing file means an empty session. With no current location, the saved form omits `cwd`: `{"undo":[],"redo":[]}`. After two visits it might be `{"cwd":"/b","undo":["/a"],"redo":[]}`. The nearest entry is last in each array. Invalid JSON or relative paths fail validation without replacement.

A corrupt file stops history recording for that session. Shell wrappers discard push errors, history completion returns no candidates and `dx stack --clear` fails because it reads the file first. To start fresh, stop writers and move the affected `<id>.json` aside. The backup still contains paths. Otherwise, stale session cleanup can remove it after seven days.

## Record a visit

`dx stack push <path>` rejects an empty path. It joins relative input to the process directory without normalising it or checking that the destination exists. From `/cwd`, pushing `../x` stores `/cwd/../x`. The shell hooks supply absolute paths.

A push moves the previous `cwd`, if present, to undo history and sets the new `cwd`. A new visit retains the newest 5,000 undo entries. Pushing the same path again prints it without adding history or clearing redo.

## Go back

`dx stack back` moves `cwd` to redo and restores the last undo entry. Repeated steps build forward history. `--target /absolute/path` takes as many steps as needed to reach the first occurrence. Empty history or an unreachable target fails without saving partial progress.

## Go forward

`dx stack forward` reverses the move, restoring the last redo entry and saving the previous location on undo. Empty redo fails. Both directions support `--target` and `--preview`; preview prints the destination without saving the move.

## Start a different route

After visiting A, B and C, going back to B makes C available again. Pushing D from B clears C. Pushing B instead preserves C.

## File replacement

Write JSON to a temporary file alongside the session file and rename it over the old version. This avoids exposing partial writes. A failed replacement leaves the old version available.

Push, clear, back and forward lock before reading and release after replacement or failure. A writer tries immediately, then retries a busy lock every 10 ms. It checks the two-second deadline before each retry, including after a pause. A timeout fails the command without saving the change. Shell hooks may silently miss that visit. In one local macOS debug build, 50 uncontended pushes after warm-up took a median of 5.1 ms per command including process startup. This is not a latency guarantee.

Session IDs share 256 possible `.session-xx.lock` files. Different IDs can wait on the same lock but keep separate histories where the filesystem distinguishes their names. Locks require a filesystem that supports local locking and atomic replacement. Existing JSON needs no migration. Upgrade all writers together: older binaries and manual edits ignore the locks. Leave lock files in place, even after a crash. The OS releases the lock when the process exits.

Reads do not wait for writers. Preview and apply are separate commands. No lock covers the shell changing directory. Apply checks that the target is still reachable, not that the history is identical to the preview.

## Output

Push, back and forward print one absolute path and a newline on success (exit 0). Failures before output leave stdout empty and report on stderr with non-zero status. A [write or flush failure](../scripting.md#exit-codes) can leave partial output and an already saved change. Check history before retrying. [List](stack-inspection.md) and [clear](stack-maintenance.md) are separate operations, not flags to combine with a step.

## Stale sessions

Before taking its own lock, a writer can sweep other session files last modified more than seven days ago. It skips its own session, including names that differ only in case, so applying a preview does not delete the history it just read. An independent cleanup has no exemption. Another session's sweep can still remove old history between preview and apply.

A process checks once and a `.last-cleanup` marker normally limits scans to hourly. Cleanup skips busy locks and checks file safety and age again under the writer lock before deletion. Cleanup errors do not fail the command.
