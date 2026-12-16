# Shell Setup

Shell integration is required for `dx` to change the current shell directory,
record navigation history, and install completions. The `dx init` command emits
shell code; it does not modify profile files itself.

## Initialization Options

| Option | Behavior |
|---|---|
| No flag | Directory wrappers, navigation commands, and completions |
| `--menu` | Adds the interactive completion menu |
| `--command-not-found` | Resolves path-like unknown commands in Fish and PowerShell |

You can combine the flags. In Bash and Zsh, `dx init` warns and ignores
`--command-not-found` but still enables the menu:

```text
dx init <shell> --menu --command-not-found
```

Generated hooks capture settings such as menu command mappings and the
PowerShell menu key. Re-run `dx init`, then reload the profile, after changing
those settings or upgrading `dx`.

## Bash

Add to `~/.bashrc`:

```bash
eval "$(dx init bash)"
```

With the interactive menu:

```bash
eval "$(dx init bash --menu)"
```

Bash runs command-not-found handlers in a subshell, so they cannot change
your shell’s directory. `dx init bash` warns on stderr if you request
`--command-not-found` and leaves any existing handler alone. If you used an
earlier dx handler, remove the flag from your profile and start a new shell.

Reload the profile:

```bash
source ~/.bashrc
```

## Zsh

Add to `~/.zshrc`:

```zsh
eval "$(dx init zsh)"
```

With the interactive menu:

```zsh
eval "$(dx init zsh --menu)"
```

Zsh runs command-not-found handlers in a subshell, so they cannot change
your shell’s directory. `dx init zsh` warns on stderr if you request
`--command-not-found` and leaves any existing handler alone. If you used an
earlier dx handler, remove the flag from your profile and start a new shell.

Reload the profile:

```zsh
source ~/.zshrc
```

## Fish

Add to `~/.config/fish/config.fish`:

```fish
dx init fish | source
```

With all optional integrations:

```fish
dx init fish --menu --command-not-found | source
```

With `--menu`, Tab tries the menu for navigation commands and mapped commands.
Fish uses its usual completion for multiline input and when the menu fails or
returns no action. Cancelling leaves the line unchanged and moves the cursor to
the end.

Reload the profile:

```fish
source ~/.config/fish/config.fish
```

## PowerShell

Find the active profile path:

```powershell
$PROFILE
```

Create the file if needed:

```powershell
New-Item -ItemType File -Path $PROFILE -Force
```

Add this initialization command:

```powershell
Invoke-Expression ((& dx init pwsh | Out-String))
```

On Windows, enable the native PSReadLine menu with the optional
command-not-found integration:

```powershell
Invoke-Expression ((& dx init pwsh --native-menu --command-not-found | Out-String))
```

On Unix, PowerShell can instead use the Rust TUI:

```powershell
Invoke-Expression ((& dx init pwsh --menu --command-not-found | Out-String))
```

Reload the profile:

```powershell
. $PROFILE
```

PowerShell must evaluate the generated output as a single script block. Do not
pipe `dx init pwsh` directly to `Invoke-Expression`; line-by-line evaluation can
break multiline constructs in the generated module.

PowerShell users on Windows should use `--native-menu` when they want a menu.
The Rust TUI installed by `--menu` is Unix-only. `--native-menu` also works on
Unix, registers structured argument completers, and uses the user's existing
PSReadLine completion key bindings. The two flags are mutually exclusive.

The integration loads an in-memory module named `dx`. `Remove-Module dx`
removes it and restores replaced aliases where possible.

When `up` fails, use `up 9999 2>&1` to capture the diagnostic or `up 9999 2>$null`
to suppress it. A suppressed diagnostic can still appear in `$Error`. A displayed
one may include the hook's source line. If native command errors are enabled and
the host restricts access to the `NativeCommandExitException` constructor, the
hook reports a standard PowerShell error instead.

## What Gets Installed

The generated hooks provide these interactive commands:

| Command | Purpose |
|---|---|
| `cd` | Native directory change with `dx` path resolution |
| `up` | Move to an ancestor (`..` is also installed in PowerShell) |
| `back` / `cd-` | Undo directory navigation |
| `forward` / `cd+` | Redo directory navigation |
| `z` / `cdf` | Jump using zoxide frecency results, when zoxide is installed |
| `cdr` | Jump to a directory recently visited in this shell session |

`z` and `cdf` are the only commands that need anything beyond `dx` itself. If
zoxide is not on `PATH` when `dx init` runs, they are left out rather than
installed as commands that could only ever find nothing — which also means a `z`
from another tool keeps working. Install zoxide and re-run `dx init` (a new
shell is enough) to pick them up. `DX_FRECENCY` overrides the detection.

The hooks also set `DX_SESSION` when it is not already present. This session ID
keeps each shell's back, forward, and recent-directory state separate.

`dx` command completion is generated from its Clap command definition. It
completes subcommands, options, enum values, and ordinary filesystem paths.
The navigation wrappers retain their runtime-aware directory, history, and
frecency candidates. Completing `cd` also offers bookmarks whose name starts
with what you have typed, after the filesystem candidates. Session IDs are not
completed yet.

## Loading Alongside Other `cd` Wrappers

`dx` replaces `cd` with a shell function. So does zoxide when initialised with
`--cmd cd`, and so do some prompt and directory tools. Whichever loads **last**
wins, which makes the order in your profile significant.

**Initialise `dx` last.**

```zsh
eval "$(zoxide init zsh --cmd cd)"
eval "$(dx init zsh)"          # dx last, so its cd is the one that survives
```

Reversed, zoxide's `cd` replaces the one `dx` installed, and `dx` quietly stops
working: abbreviated paths no longer resolve, and because nothing records the
move, `back` and `forward` stay empty. Nothing reports an error — `cd pr/dx`
simply fails as an unknown directory.

### Why this is safe for zoxide

`dx` changes directory with the shell builtin, which bypasses zoxide's `cd`
function. That does not cost zoxide anything, because zoxide does not record
directories from its `cd` shim: it registers a hook that fires on any directory
change — `chpwd_functions` in Zsh, `PROMPT_COMMAND` in Bash, and a `PWD` watcher
in Fish. Those still run, so zoxide's database keeps up to date with directories
you reach through `dx`.

`dx` only ever reads from zoxide, by running `zoxide query`. It never adds,
removes, or reweights entries.

### Overlapping command names

Plain `zoxide init <shell>`, without `--cmd cd`, defines `z` and `zi`. `dx` also
defines `z`. With `dx` loaded last its version wins, which is usually what you
want: it queries the same zoxide database, but also records the jump in the
back/forward stack and can open the interactive menu. Use `zoxide init --cmd cd`
if you would rather keep the two sets of commands distinct.

## Command-Not-Found Integration

In Fish and PowerShell, `--command-not-found` enables directory resolution for unknown commands that
look path-like. It is deliberately conservative and ignores ordinary misspelled
commands.

Examples that can trigger resolution:

```text
pr/dx
...
cd-e
P..Shell
```

Fish reports `$status` 127 after the handler runs, whatever the handler
returns. This includes successful moves that update dx history. Use explicit
`cd pr/dx` in scripts or whenever you need to check whether the shell changed
directory.

The generated integration replaces
rather than chains an existing custom command-not-found handler, so review your
profile before enabling it. PowerShell installs this option only when the host
exposes `CommandNotFoundAction`.

## Menu-Backed External Commands

Menu mode handles the built-in navigation commands automatically. You can also
map external commands such as `ls`, `open`, or `cat` by setting
`DX_MENU_COMMAND_MAPPINGS` before running `dx init`.

Bash or Zsh:

```bash
export DX_MENU_COMMAND_MAPPINGS="ls=path,open=path,cat=file"
eval "$(dx init zsh --menu)"
```

Fish:

```fish
set -gx DX_MENU_COMMAND_MAPPINGS "ls=path,open=path,cat=file"
dx init fish --menu | source
```

PowerShell:

```powershell
$env:DX_MENU_COMMAND_MAPPINGS = "ls=path,open=path,cat=file"
Invoke-Expression ((& dx init pwsh --menu | Out-String))
```

Use `--native-menu` in that command to route mapped commands through native
PowerShell completion instead. Native PowerShell commands are registered
against a `Path` or `LiteralPath` parameter when present, otherwise their first
positional string parameter; native applications use native command completion.

Valid mapping modes are `path`, `directory`, and `file`. See
[Interactive Menu](./menu.md) for details.

## Removing the Integration

`dx init` only ever prints shell code; it does not edit your profile, so
removing it is a matter of deleting the line you added and starting a new shell.

To remove the navigation functions without restarting, run the commands for
your shell. Restart to remove completion and menu bindings too.

Bash and Zsh:

```bash
unset -f cd up back forward cd- cd+ cdf z cdr 2>/dev/null
unset -f __dx_record_visit __dx_visit __dx_nav_wrapper __dx_jump_mode \
         __dx_stack_run __dx_stack_wrapper 2>/dev/null
if [ -n "${BASH_VERSION:-}" ]; then unset -f __dx_cd_exact; fi
unset DX_SESSION
```

Fish: if you enabled `--command-not-found`, run `functions -e fish_command_not_found`
first. Then restore the saved `cd` function and remove the navigation helpers:

```fish
functions -e cd up back forward cd- cd+ cdf z cdr
functions -c __dx_fish_cd cd
functions -e __dx_fish_cd __dx_cd_native __dx_is_path_like __dx_record_visit \
    __dx_visit __dx_nav_wrapper __dx_jump_mode __dx_stack_run __dx_stack_wrapper
set -e DX_SESSION
```

PowerShell:

```powershell
Remove-Module dx
```

`Remove-Module dx` also restores aliases the module replaced, where it can.

Anything `dx` stored outside the shell survives on purpose, so reinstalling
picks up where you left off. To remove that too:

- Bookmarks: the file named by `DX_BOOKMARKS_FILE`, otherwise
  `dx/bookmarks.toml` under your platform data directory.
- Session history: `dx-sessions` under `XDG_RUNTIME_DIR`, or the
  [per-user fallback](configuration.md#xdg_runtime_dir). `dx` removes stale
  sessions after seven days but leaves the old shared fallback untouched.
- Configuration: `dx/config.toml` under your platform configuration directory,
  or wherever `DX_CONFIG` points.

[Configuration Reference](./configuration.md) gives the exact locations.

## Verify Setup

After reloading the profile:

1. Run `dx --help` and confirm it prints help.
2. Run `Get-Command dx` in PowerShell or `command -v dx` in POSIX shells.
3. Change between two directories and run `back`, then `forward`.
4. Type a partial path and use the shell's completion key.

If the executable works but the navigation commands are missing, the generated
hook has not been loaded. See [Troubleshooting](./troubleshooting.md).

## Related Guides

- [Quickstart](./quickstart.md)
- [Navigation Guide](./navigation.md)
- [Interactive Menu](./menu.md)
- [Configuration Reference](./configuration.md)
- [Scripting](./scripting.md)
