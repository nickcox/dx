# Scripting

This guide describes the development checkout. For v0.13.0, see the
[tagged guides](https://github.com/nickcox/dx/tree/v0.13.0/docs) and the
[session option warning](#dx-stack) before writing history.

Check the exit status and read stdout according to the command and output mode.
For `dx resolve`, only `--list` and `--json` report ambiguity on stdout.
Plain mode reports it on stderr.

See the [behaviour reference](./specs/README.md) for matching rules, session
storage and shell integration. For everyday interactive use, start with the
[Navigation Guide](./navigation.md).

## Exit Codes

| Code | Meaning |
|---|---|
| `0` | The command succeeded. For `dx resolve`, that means **exactly one** directory resolved. |
| `1` | The command failed. Expect a diagnostic on stderr unless the failure is reported on stdout in a machine-readable mode or the output pipe closed. |
| `2` | Usage error: unknown subcommand, missing argument, bad flag value. Emitted by the argument parser before `dx` runs. |

`--list` and `--json` choose how an outcome is presented. They never change
whether the command succeeded. An ambiguous query has not resolved to one
directory, so it exits non-zero in every mode.

In the development checkout, if Rust reports an error when `dx` writes or flushes a command result to
stdout, `dx` exits `1`. A broken pipe is silent. For other write or flush
errors, `dx` tries to write one diagnostic to stderr. Partial output on stdout
can accompany an error. This rule does not cover Clap's help, version or
parser output, or writes to invalid descriptors or handles that Rust treats
as successful.

A stack or bookmark change may already be saved. `dx` does not retry or
undo it. Check the saved state before retrying:
running `dx stack back` again could move back a second time.

When output succeeds, `dx resolve` reports ambiguity on stderr in plain mode
and on stdout with `--list` or `--json`. If the search finds no match,
`--json` reports `not_found` on stdout. Plain mode and `--list` report the
miss on stderr. A missing explicit path with no name left to abbreviate is a
separate error. It and all other resolution errors go to stderr even with
`--json`.

## Output Streams

Keep stderr separate when capturing stdout. In the development checkout,
`dx init bash --command-not-found` and `dx init zsh --command-not-found`
print a script on stdout and warn on stderr that the flag is ignored.
v0.13.0 generated command lookup handlers for both shells.
`dx menu` can write debug traces to stderr alongside an action on stdout.

For `dx resolve`, use the table below rather than testing whether stderr is
empty. In particular, `--json` can report both ambiguity and a miss on stdout.

## dx resolve

Turns one query into one directory.

```bash
dx resolve pr/dx           # /home/me/projects/dx
```

### --list

Prints every candidate, one per line, when a query is ambiguous. This is the
flag for inspecting *why* a query did not resolve:

```bash
dx resolve pro/al --list
```

A miss has nothing to list, so it still reports on stderr.

### --json

Success, ambiguity and an exhausted search each produce one object with all
four keys. Here is one example per outcome:

```json
{"status":"ok","reason":null,"path":"/home/me/projects/dx","candidates":null}
{"status":"error","reason":"ambiguous","path":null,"candidates":["/a/x","/b/x"]}
{"status":"error","reason":"not_found","path":null,"candidates":null}
```

| Field | Type |
|---|---|
| `status` | `"ok"` or `"error"` |
| `reason` | `null`, `"ambiguous"`, or `"not_found"` |
| `path` | absolute path string, or `null` |
| `candidates` | array of path strings, or `null` |

Errors before output, including configuration errors and a missing explicit
path with no name left to abbreviate, leave stdout empty and report on stderr
even under `--json`. See [path resolution](./specs/path-resolution.md).

For the three represented outcomes when output succeeds:

| Query | Mode | Exit | stdout | stderr |
|---|---|---|---|---|
| resolves | plain or `--list` | `0` | the path | empty |
| resolves | `--json` | `0` | JSON | empty |
| ambiguous | plain | `1` | empty | diagnostic |
| ambiguous | `--list` | `1` | candidates | empty |
| ambiguous | `--json` | `1` | JSON | empty |
| not found | plain | `1` | empty | diagnostic |
| not found | `--list` | `1` | empty | diagnostic |
| not found | `--json` | `1` | JSON | empty |

## dx complete

[Completion](./specs/completions.md) can return multiple candidates or skip
unreadable directories. A successful empty result exits `0` with no plain
output or `[]` followed by a newline in JSON mode. Invalid arguments or a
malformed configuration can fail before any candidates are printed.

### Modes

```text
dx complete paths [query]
dx complete ancestors [query]
dx complete frecents [query]
dx complete recents [query] [--session ID]
dx complete stack --direction back|forward [query] [--session ID]
dx complete filesystem path|directory|file [query]
```

### --json

An array of objects, `rank` counting from 1:

```json
[{"path":"/home/me/projects","label":"me/projects","rank":1}]
```

`label` is a shortened display form: the last one or two path components. It is
for showing to a person; use `path` for anything else.

### --limit

`--limit N` caps the number of candidates:

```bash
dx complete paths --limit 20 project
```

`--list` is not accepted here. It is a boolean on `dx resolve` and `dx stack`,
and a flag that means two different things depending on the subcommand is worse
than one spelling.

## dx navigate

`dx navigate` selects and prints one absolute path. It does not change the
shell directory or update history. The `back` and `forward` hooks preview a
`dx stack` step, change directory and apply the step. They call `dx navigate`
first only when selecting a target. For example, `dx navigate up` prints the
nearest ancestor if there is one.

```text
dx navigate up [selector]
dx navigate back [selector] [--session ID]
dx navigate forward [selector] [--session ID]
```

The selector grammar is shared with every command that takes one:

- Omitted or empty: the first candidate.
- A positive integer: the Nth candidate, counting from 1. Zero and numeric
  indices too large to represent fail rather than becoming text queries.
- Text: the closest match, ranked exact path, then exact basename,
  then path prefix, then basename prefix, then substring. Existing candidate
  order breaks ties.

Prints one path and exits `0`, or writes a diagnostic and exits `1` when there
are no candidates, the index is out of range, or nothing matches.

## dx stack

Inspects and edits the current session's directory history.

**For compatibility with v0.13.0, put `--session ID` once, after `push`,
`back` or `forward`**, as in `dx stack back --session abc --preview`.
v0.13.0 ignores the parent option for these steps and can change the history
named by `DX_SESSION` instead. For listing and clearing, use the parent
option, as in `dx stack --session abc --list`.

In the development checkout a non-blank `--session ID` overrides `DX_SESSION`.
Blank IDs are ignored. You can put `--session ID` before or after `push`, `back` or `forward`,
including when using `--preview`. If the two positions specify different
non-blank IDs, `dx stack` writes a diagnostic to stderr and exits with status
`1` without accessing either session.

```text
dx stack [--session ID] --list [--direction back|forward|both] [--json]
dx stack [--session ID] --clear [--direction back|forward|both]
dx stack [--session ID] push <path> [--session ID]
dx stack [--session ID] back [--target PATH] [--preview] [--session ID]
dx stack [--session ID] forward [--target PATH] [--preview] [--session ID]
```

`--list --json` emits the same array shape as `dx complete`, byte for byte.
`--preview` prints where the move would land without performing it.
`--clear` retains the current path and can create a file. See [history
retention and migration](configuration.md#session-storage).

`--target` selects an absolute path in the requested direction. Only stack
listing and clearing accept `--direction both`, not `dx complete stack`.

One difference is deliberate: **`dx stack --list` reports the raw stack, while
`dx complete stack` collapses repeat visits**, keeping each directory at its most
recent position. Selection wants places, so `back 3` means three *places* back
rather than three entries; inspection wants what is actually stored.

## dx bookmarks

Names use one or more ASCII letters, digits, hyphens or underscores. `add`
**replaces an existing name without prompting**. Check `dx bookmarks list`
first. Omitting the path saves the current directory.

```text
dx bookmarks [list] [--json]
dx bookmarks add <name> [path] [--json]
dx bookmarks remove <name> [--json]
dx bookmarks prune [--json]
```

Operations over many bookmarks emit an array; single-bookmark operations emit
one object with the same keys:

```json
[{"name":"work","path":"/home/me/code/acme","exists":true}]
{"name":"work","path":"/home/me/code/acme","exists":true}
```

`exists` reports whether the target is still a directory. On `remove` it tells
you whether you dropped a live bookmark or one that had already gone stale.

`--json` is accepted on either side of the subcommand. Without it, `add` and
`remove` print the bare absolute path, which is what a shell wants to capture.

## Sessions

Back, forward and recent directories use [the selected session](#dx-stack).
Hooks preserve an inherited `DX_SESSION`, so nested shells can share history.
When it is unset, hooks use the shell's process ID.

The two families differ when no session is set, deliberately:

- `dx stack` fails with a diagnostic, because you asked about a specific
  session's history.
- `dx complete recents` and `dx complete stack` return nothing, because a
  completion that errors would break the shell binding it feeds.

## Stability

**Stable.** The plain and `--json` output of `dx resolve`, `dx complete`,
`dx stack` and `dx bookmarks`, and the plain output of `dx navigate`. Interpret
exit status and streams for the chosen command and mode.

**Internal.** The [menu actions](./specs/dx-menu.md), `--hook-path` interface,
generated `dx init` scripts and hook variables such as `DX_RESOLVE_GUARD` can
change with the hooks. Do not depend on them in scripts.

## Worked Examples

These Bash scripts expect one query as `$1`. Put flags before `--` so a
query like `--help` is treated as input. The plain path examples assume
ordinary single-line paths. Use `builtin cd` to avoid invoking a hook.

Fall back to home on **any** failure, including ambiguity or a config error:

```bash
target=$(dx resolve -- "$1") || target=$HOME
builtin cd -- "$target" || exit 1
```

Print the first completion candidate if present. This requires `jq`.
Check `dx` succeeded before parsing its output:

```bash
results=$(dx complete paths --json --limit 1 -- "$1") || exit 1
jq -r '.[0].path // empty' <<<"$results" || exit 1
```

Show possible matches without `jq`. Non-empty output on failure means
ambiguity only if output delivery succeeded. Never use it as a destination:

```bash
if out=$(dx resolve --list -- "$1"); then
  builtin cd -- "$out" || exit 1
else
  if [ -n "$out" ]; then
    printf 'possible matches (output may be incomplete):\n%s\n' "$out" >&2
  fi
  exit 1
fi
```

## Related Guides

- [Navigation Guide](./navigation.md)
- [Configuration Reference](./configuration.md)
- [Interactive Menu](./menu.md)
- [Troubleshooting](./troubleshooting.md)
