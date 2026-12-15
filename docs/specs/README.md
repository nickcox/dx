# Behaviour reference

These pages describe the commands and generated hooks. For setup and defaults, see [Shell setup](../shell-setup.md) and [Configuration](../configuration.md).

- [Path resolution](path-resolution.md) – how `dx resolve` chooses one directory or reports a failure.
- [Bookmarks](bookmarks.md) – where named directories are stored and how lookup, completion and pruning differ.
- [Completion and selectors](completions.md) – candidate sources, filtering, output and `dx navigate`.
- [Session history](session-stacks.md) – how `dx stack` records visits and moves through them.
- [Inspect history](stack-inspection.md) – what `dx stack --list` returns for a [session](session-stacks.md).
- [Clear history](stack-maintenance.md) – how `dx stack --clear` affects a [session](session-stacks.md).
- [Interactive menu](dx-menu.md) – how `dx menu` interprets a command line and returns one JSON action.
- [Menu filtering](dx-menu-filtering.md) – how edits affect the [interactive menu](dx-menu.md) without editing the shell buffer.
- [Menu columns](dx-menu-multicolumn.md) – how the [interactive menu](dx-menu.md) lays out and navigates results.
- [Command mappings](menu-command-mappings.md) – how to enable filesystem completion for other commands.
- [Shell hooks](shell-hooks.md) – what `dx init` installs and how the wrappers interact with the shell.
