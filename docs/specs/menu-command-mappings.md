# Command mappings

How to enable filesystem completion for other commands.

## Mapping syntax

For example, set `DX_MENU_COMMAND_MAPPINGS` to `ls=path,cat=file,open=directory`. Separate pairs with commas. Start command names with an ASCII letter, digit or underscore. Later characters may also include `-` and `.`. Modes ignore case. Unsafe names, unknown modes and empty entries such as the trailing comma in `ls=path,` are errors. An entirely empty value registers nothing.

**Possible inconsistency:** dx rejects duplicate command names but distinguishes case, so it accepts `ls=path,LS=file`. PowerShell treats those names as identical and silently keeps the last mode, `file`.

## When changes apply

Generate and load `dx init <shell> --menu` or `dx init pwsh --native-menu` again after changing mappings. Without these flags, mappings are ignored. The environment overrides `menu.command_mappings` in the configuration file.

## PowerShell aliases

At load time both PowerShell variants also map visible aliases whose definition matches a configured name. Mapping `Get-ChildItem` can include `gci`, not vice versa. Explicit entries win, then the first derived mapping. Reload to pick up alias changes. Other shells use literal command names only.

## Native PowerShell registration

Use `Register-ArgumentCompleter -Native` for applications. For PowerShell commands prefer `Path`, then `LiteralPath`, then the first positional string or string-array parameter. Warn if there is no suitable parameter.

## Kinds

`directory` offers directories, `file` regular files and `path` both. The unrestricted scan can also include other directory entries. The Rust menu appends a separator to selected directories in `path` mode; the native PowerShell mapped `path` completer does not request one.

## Rooted queries

On Unix `/` lists the root and `/us` matches names there, not local children. Empty input lists the current directory. Bare prefixes scan there and can also produce directory matches from search roots.

## Directory expansion

For a non-empty plain query, `path` and `directory` can offer resolver directories before the child scan. A shortened parent can expand to several directories even in `file` mode. Explicit prefixes use filesystem parents. Child names match an ASCII case-insensitive prefix.

## Multiple arguments

**Possible bug:** the Rust menu is meant to replace only the active argument. It actually treats everything after the command and separating spaces up to the cursor as one query. In `cat first se`, that is `first se`, not `se`. Earlier arguments can prevent a match or be replaced. Text after the cursor is outside the range. Native PowerShell completers receive a completion word instead.
