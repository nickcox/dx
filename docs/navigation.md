# Navigation Guide

Without a hook, `dx resolve` prints a destination. The [shell integration](./shell-setup.md)
changes directory and tries to record the move in the session history.
These examples describe this checkout, not the [v0.13.0 release](https://github.com/nickcox/dx/tree/v0.13.0/docs).

## Path Resolution

Continue using `cd` as usual:

```text
cd /absolute/path
cd ./relative/path
cd ../sibling
cd ~/code
```

Direct paths take precedence. If the path does not resolve literally, `dx`
tries its shortening rules and configured search roots.

Use `./`, `../` or `~/` to restrict both resolution and completion to the
current, parent or home directory. For example, `../pr/so` can match
`../projects/source`. These prefixes exclude other search roots and bookmarks.
Do not rely on that restriction in v0.13.0: `./pr/dx` can still find a
configured external root in both resolution and completion.

### One segment, one level

This is the rule everything else builds on: **each `/`-separated piece of your
query matches exactly one level of directory.** `pr/dx` means "a directory whose
name starts with `pr`, containing one whose name starts with `dx`".

The consequence is worth stating outright, because it is easy to trip over: a
query with no separator only matches directories sitting *directly* inside a
search root. `dx` on its own will not find `projects/dx`, however unique that
name is. Use `pr/dx` to include the level in between.

### A worked example

Start each query in `~/code`, with no other roots or bookmarks and default
case sensitivity. Try `dx resolve pro` first:

```text
~/code
├── projects
│   ├── dx
│   └── dx-extras
├── presentations
├── PowerShell
├── System32
├── cd-extras
├── my_module
└── .config
```

| Query | Resolves to | Why |
|---|---|---|
| `pro` | `projects` | prefix of a directory in the root |
| `pre` | `presentations` | prefix; `pro` and `pre` pick different ones |
| `pro/dx-e` | `projects/dx-extras` | one segment per level |
| `p/dx-e` | `projects/dx-extras` | segments can be as short as you like |
| `cd-e` | `cd-extras` | `-` is a boundary: starts `cd`, then `e` after a `-` |
| `my_mod` | `my_module` | `_` works the same way |
| `.con` | `.config` | so does a leading `.` |
| `P..Shell` | `PowerShell` | `..` is a gap: starts `P`, then `Shell` somewhere later |
| `S..32` | `System32` | same, mid-name |
| `dx` | *nothing* | one segment never descends past the root's children |
| `pro/dx` | *ambiguous* | matches both `dx` and `dx-extras` |

### What a segment can contain

A segment with none of `.`, `_` or `-` in it is a plain **prefix**: `pro`
matches `projects`.

Adding any of those characters switches the segment into a more precise mode:

- **`.`, `_` and `-` are boundaries.** They must appear literally in the name,
  and text after one is matched anywhere following it rather than immediately.
  So `cd-e` requires a name starting `cd`, containing `-`, with an `e` after it.
- **`..` is a gap.** Whatever follows may appear anywhere later in the name, with
  no boundary character required. For example, `P..Shell` matches `PowerShell`.
- Only a segment starting with literal text requires a match at the start of
  the name. A leading delimiter can occur anywhere. Operators alone do not
  match a name. A standalone `...` goes up two levels.

### Case sensitivity

Matching is case-sensitive by default, so `P..Shell` finds `PowerShell` while
`p..shell` does not. That keeps queries precise in trees holding many
similarly-named directories, at the cost of having to reproduce capitalisation.

Set `DX_CASE_SENSITIVE=false` if you would rather type everything lowercase:

```bash
export DX_CASE_SENSITIVE=false
```

### Hidden directories and symlinks

Hidden directories are included. Both `.con` and `..config` can match
**both** `.config` and `my.config`:

| Query | Matches `.config`? |
|---|---|
| `.con` | yes |
| `.c` | yes |
| `con` | no |

Directory symlinks are followed and broken links are skipped. Each query
segment descends one level, even through a link to the same directory.
Completion can suggest paths for unfinished queries that do not yet resolve.

### Ambiguous results

Normal resolution fails instead of guessing when multiple paths match. To
inspect candidates directly, use:

```bash
dx resolve --list -- pro/dx
```

`--list` changes how the outcome is presented, not whether it succeeded: an
ambiguous query still exits non-zero, with the candidates on stdout and nothing
on stderr. See [Scripting](./scripting.md#exit-codes).

## Search Roots

To search outside the current directory, set `search_roots` at the top of
`config.toml` or [set `DX_SEARCH_ROOTS` in your shell](./quickstart.md#4-point-dx-at-the-directories-you-live-in).

```toml
search_roots = ["/home/me/code", "/home/me/work"]
```

Configured roots are considered in order, and the current working directory is
also included unless it duplicates a configured root. Matches across all roots
still must be unambiguous. See
[Configuration Reference](./configuration.md).

## Ancestor Navigation

`dx complete ancestors` lists ancestors nearest first. `up` moves to one:

```text
up             # nearest ancestor
up 3           # third ancestor
up project     # closest matching ancestor
```

PowerShell installs `..` as an alias for `up`. In POSIX shells, use `up` as the
command; `..` remains a path passed to `cd`.

## Back and Forward

The hook tries to record successful changes under `DX_SESSION`. Shells that
inherit the same ID share history. Recording can fail silently even when the
move succeeds. Check `dx stack --list` for errors and a non-zero exit status;
see [Session Storage](./configuration.md#session-storage) and the
[upgrade notes](../CHANGELOG.md) if entries seem to be missing.

```text
back
forward
```

Equivalent aliases are:

```text
cd-
cd+
```

`cd -` (with a space) uses native previous-directory behaviour, not `cd-`.
Selectors work with stack navigation too:

```text
back 2
back project
forward 1
```

Stack transitions consume history up to the selected destination. They do not
add a new navigation entry while traversing.

## Selector Rules

Commands that accept selectors use the same rules:

- No selector chooses the first candidate.
- A positive integer chooses the Nth candidate, starting at 1.
- Text chooses the closest path match.

Unlike default path abbreviations, text selectors ignore ASCII case. They
prefer exact paths and basenames, then prefixes, then substring matches.
Existing candidate order breaks ties. Zero and out-of-range numbers fail.

## Recent Directories

`cdr` jumps to directories recorded in the current shell session:

```text
cdr
cdr project
```

`dx complete recents` can include the current directory after a return visit.
The Rust menu filters it out, including aliases of the same directory.

## Frecent Directories

`z` and `cdf` query zoxide and jump to its first matching result:

```text
z project
cdf project
```

Avoid installing zoxide as `cd`. In Fish, even loading dx last can leave
zoxide handling a query before dx. See
[Loading Alongside Other `cd` Wrappers](./shell-setup.md#loading-alongside-other-cd-wrappers).

`dx` does not maintain a separate frecency database. Install zoxide and use it
normally to populate its history.

If zoxide is not installed when `dx init` runs, `z` and `cdf` are not created at
all by default. Existing commands with those names may still run. `cdr` is
unaffected because it reads session history.
See [What Gets Installed](./shell-setup.md#what-gets-installed).

## Bookmarks

**`add` replaces an existing name without confirmation.** Run `dx bookmarks`
first and use unused names below. For a private practice file, follow the
[Quickstart](./quickstart.md#5-bookmark-a-directory).

Save the current directory under a name:

```bash
dx bookmarks add work
```

Save a specific directory:

```bash
dx bookmarks add docs /path/to/documentation
```

Both `add` and `remove` print the absolute path they acted on. Paths are
canonicalised when saved, so the printed path shows the target of a symlink.

List bookmarks:

```bash
dx bookmarks
dx bookmarks --json
```

If you created `work` above, remove it with `dx bookmarks remove work`.

`--json` emits an array of objects:

```json
[{"name": "work", "path": "/home/me/code/acme", "exists": true}]
```

### Resolution and completion

The two behave differently, on purpose:

- **Resolution** requires an exact bookmark name. `cd work` reaches the `work`
  bookmark only when higher-priority direct and abbreviation matches do not
  resolve first. `cd wo` does not, so a partial name can never quietly land you
  somewhere you did not ask for.
- **Completion** matches by name prefix. Typing `cd wo` and pressing the
  completion key offers the `work` bookmark's target, listed after any
  filesystem candidates.

Bookmarks whose target no longer exists are excluded from completion and never
resolve.

### Stale bookmarks

A bookmark whose directory has been deleted or unmounted is marked in the
listing:

```text
work = /home/me/code/acme
old  = /mnt/archive/project (missing)
```

Remove all of them with:

```bash
dx bookmarks prune
```

`prune` prints each bookmark it removed and does nothing when every target is
present. If a permission or other lookup error prevents `prune` from checking
a target, it stops without changing the store. Pruning is never automatic
because a missing target is often just an unmounted volume rather than a
bookmark you want to lose.

## Inspect or Clear Session History

Generated hooks manage the stack automatically, but maintenance commands are
available:

```bash
dx stack --list
dx stack --list --direction back
dx stack --list --direction forward --json
```

To discard only forward history, run `dx stack --clear --direction forward`.
`dx stack --clear` discards both directions but retains the current directory.

[Scripting](./scripting.md#dx-stack) documents the `--json` shape and the two
ways `dx stack` differs from `dx complete stack`.

## Related Guides

- [Quickstart](./quickstart.md)
- [Shell Setup](./shell-setup.md)
- [Interactive Menu](./menu.md)
- [Configuration Reference](./configuration.md)
- [Scripting](./scripting.md)
