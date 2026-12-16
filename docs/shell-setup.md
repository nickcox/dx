# Shell Setup

`dx init` prints shell code. It does not edit your profile. Check that
`dx --help` works in a new shell, then add **one** of the examples for your
shell to its startup file. Start a fresh shell to test it.

These instructions describe this checkout. The [v0.13.0 release](https://github.com/nickcox/dx/tree/v0.13.0/docs)
can report the same version number but generates different hooks. After an
upgrade, regenerate any saved hook files or start a new shell if your profile
runs `dx init` directly.

## Initialization Options

| Option | Behaviour |
|---|---|
| No flag | Navigation commands and ordinary completion |
| `--menu` | Rust menu on Unix, bound to Tab by default |
| `--native-menu` | PowerShell on Windows or Unix, using existing completion keys |
| `--command-not-found` | Try path-like unknown commands in Fish or PowerShell |

Choose at most one menu flag. In Fish and PowerShell you can add
`--command-not-found` with or without a menu. On this checkout Bash and Zsh
warn and ignore that flag. v0.13.0 generated handlers, but changes in the
handler's subshell do not change the parent shell's directory.

## Bash

Add to `~/.bashrc`. For a login shell, check that the startup file Bash
actually reads (often `~/.bash_profile`) sources `~/.bashrc`.

```bash
eval "$(dx init bash)"
```

With the interactive menu instead:

```bash
eval "$(dx init bash --menu)"
```

## Zsh

Add to `~/.zshrc` after your framework initialises completion. If `compdef`
is not yet available, initialise completion first:

```zsh
if ! (( $+functions[compdef] )); then
  autoload -Uz compinit && compinit
fi
eval "$(dx init zsh)"
```

For the menu, replace only the `eval` line with `eval "$(dx init zsh --menu)"`.

## Fish

Add to `~/.config/fish/config.fish`:

```fish
dx init fish | source
```

With the menu and command-not-found integration instead:

```fish
dx init fish --menu --command-not-found | source
```

With `--menu`, Tab tries the menu for navigation commands and mapped commands.
Fish uses its usual completion for multiline input and when the menu fails or
returns no action. Cancelling leaves the line unchanged and moves the cursor to
the end.

## PowerShell

Use modern PowerShell (`pwsh`, not Windows PowerShell 5.1). In the host you
want to configure, find the profile and create it only if it is missing:

```powershell
$PROFILE
if (-not (Test-Path -LiteralPath $PROFILE)) {
    [System.IO.Directory]::CreateDirectory((Split-Path -Parent $PROFILE)) | Out-Null
    New-Item -ItemType File -Path $PROFILE | Out-Null
}
```

Open the file in an editor. Keep its existing contents and append one of the
following commands. `Out-String` lets PowerShell evaluate the multiline module
as one script rather than line by line.

Ordinary completion:

```powershell
Invoke-Expression ((& dx init pwsh | Out-String))
```

Native completion on Windows or Unix, with command-not-found integration:

```powershell
Invoke-Expression ((& dx init pwsh --native-menu --command-not-found | Out-String))
```

Rust menu on Unix only, with command-not-found integration. Load PSReadLine
before the hook so it can register the menu key:

```powershell
Import-Module PSReadLine
Invoke-Expression ((& dx init pwsh --menu --command-not-found | Out-String))
```

## Verify Setup

1. Open a new shell and check for startup errors. Run `dx --help`.
2. From a directory with a parent, run `cd ..`, then `back` to return to
   the original directory and `forward` to revisit its parent.
3. Type `cd ` followed by part of a directory name and try completion.
   Navigation can work even if completion failed to load.

In PowerShell on this checkout, try `Get-Help Set-DxLocation -Examples`.
If any check fails, see [Troubleshooting](./troubleshooting.md).

## What Gets Installed

| Command | Purpose |
|---|---|
| `cd` | Native directory change with `dx` path resolution |
| `up` | Move to an ancestor (`..` is also installed in PowerShell) |
| `back` / `cd-` | Undo directory navigation |
| `forward` / `cd+` | Redo directory navigation |
| `z` / `cdf` | Jump using zoxide frecency results |
| `cdr` | Jump to a recently visited directory in this session |

By default `dx init` includes `z` and `cdf` only when it finds zoxide on
`PATH`. Check [DX_FRECENCY](./configuration.md#dx_frecency) for overrides.
After installing zoxide, regenerate the hooks. `cdr` does not require zoxide.

The hooks set `DX_SESSION` if absent. A child shell that inherits it shares
the same back, forward and recent-directory history.

`dx` completion offers subcommands, options, enum values and filesystem paths.
Navigation commands have their own candidates. Completing `cd` also offers
bookmarks whose names start with what you typed, after filesystem candidates.

## Loading Alongside Other `cd` Wrappers

Avoid giving two tools the same command. A later wrapper can replace `dx`'s
`cd`. Loading `dx` last is not always enough: on this checkout Fish saves
and tries the previous `cd` function, which may resolve a different directory.

### Why this is safe for zoxide

Use zoxide's `--no-cmd` option to keep its tracking hook without installing
competing commands. For example, in Fish:

```fish
zoxide init fish --no-cmd | source
dx init fish | source
```

`dx` queries zoxide for matches. It does not add directories to the database
itself, so keep zoxide's tracking hook if you want it to record visits.

### Overlapping command names

By default zoxide also defines `z`. If you want its commands as well, choose
a distinct prefix such as `--cmd zo` rather than `--cmd cd`.

## Command-Not-Found Integration

In Fish and PowerShell, `--command-not-found` tries to resolve unknown commands
that look like paths. Examples include `pr/dx`, `...`, `cd-e` and `P..Shell`.

Fish reports `$status` 127 after the handler runs, even after a successful
move. Use explicit `cd` when you need to check the result.

The integration replaces an existing custom command-not-found handler rather
than calling it. PowerShell installs this option only when the host exposes
`CommandNotFoundAction`.

## Menu-Backed External Commands

Set `DX_MENU_COMMAND_MAPPINGS` before the menu hook in your startup file.
For example, add this line before the `eval` line in Bash or Zsh:

```bash
export DX_MENU_COMMAND_MAPPINGS="ls=path,open=path,cat=file"
```

Fish:

```fish
set -gx DX_MENU_COMMAND_MAPPINGS "ls=path,open=path,cat=file"
```

PowerShell (either menu):

```powershell
$env:DX_MENU_COMMAND_MAPPINGS = "ls=path,open=path,cat=file"
```

See [Interactive Menu](./menu.md#map-external-commands) for mapping modes.

## Removing the Integration

Remove only the `dx init` line or the line loading your saved dx hook from
its startup file. Close the old shell and open a fresh one. Keep shared setup
such as `compinit` and PSReadLine. Do not clear lists of functions, aliases or
variables: another tool may own `z`, and `DX_SESSION` may be inherited.

To uninstall the executable too, use the package manager that installed it
or remove the specific binary you downloaded. Neither disabling the hook nor
removing the binary requires deleting bookmarks, settings or history.

If you also want to remove data, first identify your own files using the
[Configuration Reference](./configuration.md) and back up anything you need.
Check overrides before acting. Never delete a shared temporary directory.
This checkout does not migrate or remove the old v0.13.0 fallback history
when switching to [private session storage](configuration.md#xdg_runtime_dir).

## Related Guides

- [Quickstart](./quickstart.md)
- [Navigation Guide](./navigation.md)
- [Interactive Menu](./menu.md)
- [Configuration Reference](./configuration.md)
- [Scripting](./scripting.md)
