# Bookmarks

Where named directories are stored and how lookup, completion and pruning differ.

## Store location

Use the first available location: `DX_BOOKMARKS_FILE`, `$XDG_DATA_HOME/dx/bookmarks.toml`, then `dx/bookmarks.toml` under the platform data directory or, failing that, the temporary directory. Blank overrides are ignored. A missing TOML file means an empty store.

## Names

Use one or more ASCII letters, digits, hyphens or underscores. `work_2` is valid; an empty name, `a/b`, `a.b`, `~` and names containing spaces are not.

## Add or update

`dx bookmarks add work [path]` stores the current directory if no path is given. It creates missing store directories and replaces any previous `work` entry. Only existing directories with UTF-8 canonical paths are accepted. Symlinks resolve to their targets.

## Remove

`dx bookmarks remove work` deletes the name, not the directory. An unknown or invalid name fails.

## List

`dx bookmarks` and `dx bookmarks list` print `name = path` in name order, one entry per line. A target that is no longer a directory gets ` (missing)`. An empty list prints nothing in plain mode.

## Resolve a name

[Resolution](path-resolution.md) checks the exact name only after filesystem matching fails. An [explicit filesystem prefix](path-resolution.md#after-a-direct-miss) rules out bookmarks: `../work` and `~/work` never look up `work`. An absent name, missing target or target that became a file gives no match.

## Replacing the store

`add`, `remove` and `prune` use a sibling lock file, for example `bookmarks.toml.lock`. Only writers that use the same lock are protected against lost updates. A writer waits up to two seconds to acquire the lock before reporting a timeout. It holds the lock from before it reads the store until the update finishes. Ordinary reads do not take the lock.

Even a failed command or a no-op can create the directory and lock file. Leave the file in place. The operating system releases the lock when the writer exits. If permissions or a read-only filesystem prevent locking, the command can still inspect the store and report a no-op or an error, such as a missing bookmark. It never writes without the lock.

An unchanged store is not rewritten. Writes use a temporary file in the same directory and rename it over the target. Failure before replacement leaves the previous store intact. This avoids partial reads but does not guarantee protection against power loss.

## Output

Add prints the canonical path, remove the stored path. Success exits 0; failure reports on stderr and exits non-zero. `--json` works before or after the operation. Add and remove return one object, for example `{"name":"work","path":"/src","exists":true}`. `exists` describes the directory, even after removing the name. List and prune return arrays, including `[]`.

## Complete a prefix

`dx complete paths wo` can offer the target of `work` without making `dx resolve wo` resolve that bookmark. Live prefix matches follow filesystem results in name order and respect case settings. Explicit filesystem queries exclude bookmarks, even exact names.

## Prune

`dx bookmarks prune` removes entries whose targets are missing or no longer directories and prints them in list format. If any target cannot be checked because of a permission or other unexpected I/O error, prune reports the bookmark, path and error on stderr, exits non-zero and leaves the entire store unchanged. No stale entries means success with no plain output. Neither reading nor adding a bookmark implicitly prunes others.

## Unreadable stores

Resolution and completion load bookmarks lazily, at most once per invocation, and silently treat errors as an empty store. Explicit bookmark commands report malformed data with the store path rather than overwriting it.
