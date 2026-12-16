# Quickstart

This guide describes this checkout. For a downloaded v0.13.0 binary, see the
[tagged guides](https://github.com/nickcox/dx/tree/v0.13.0/docs). Check the
[changelog](../CHANGELOG.md) before upgrading and restart with freshly
generated hooks.

## 1. Install dx

Choose [Homebrew, Nix, a release download or Cargo](../README.md#install).
Open a new shell and check that the executable is on `PATH`:

```text
dx --help
```

No hook is needed to print a destination. Skip to the [practice tree](#3-try-abbreviated-paths)
for a `dx resolve` example, or see [Scripting](./scripting.md).

## 2. Load the shell integration

To change directory with abbreviations, run **one** block in a fresh shell.
For permanent setup, append it to the indicated profile and start a new shell.
See [Shell Setup](./shell-setup.md) for profile creation and verification.

### Bash

`~/.bashrc`:

```bash
eval "$(dx init bash)"
```

### Zsh

`~/.zshrc`, after any framework that initialises completion:

```zsh
if ! (( $+functions[compdef] )); then autoload -Uz compinit && compinit; fi
eval "$(dx init zsh)"
```

### Fish

`~/.config/fish/config.fish`:

```fish
dx init fish | source
```

### PowerShell

`$PROFILE`:

```powershell
Invoke-Expression ((& dx init pwsh | Out-String))
```

## 3. Try abbreviated paths

Start in a **new, empty directory** with default settings. Create this tree
once. In Bash, Zsh or Fish:

```sh
mkdir -p projects/dx
```

In PowerShell:

```powershell
New-Item -ItemType Directory -Path projects/dx
```

From the empty directory you started in (now the practice root), run:

```text
dx resolve pr/dx
```

This prints the path to `projects/dx` and leaves you in the practice root.
With the hook loaded, run these in order, checking `pwd` after each:

| Command | Where you should be, relative to the practice root |
|---|---|
| `cd pr/dx` | `projects/dx` |
| `up` | `projects` |
| `back` | `projects/dx` |
| `forward` | `projects` |

Each abbreviation matches one directory level. See the [larger example](./navigation.md#a-worked-example)
for gaps, punctuation and ambiguous matches.

## 4. Point `dx` at the directories you live in

To search outside the current directory, choose one example and substitute
existing absolute directories. These settings apply to the current shell.

Bash or Zsh:

```bash
export DX_SEARCH_ROOTS="$HOME/code:$HOME/work"
```

Fish:

```fish
set -gx DX_SEARCH_ROOTS "$HOME/code:$HOME/work"
```

PowerShell (`PathSeparator` is `;` on Windows and `:` on Unix):

```powershell
$env:DX_SEARCH_ROOTS = @("$HOME/code", "$HOME/work") -join [IO.Path]::PathSeparator
```

If `~/code/projects/dx` exists, `dx resolve pr/dx` can now find it from
elsewhere. A direct path wins. Otherwise the abbreviation must be unique
across the roots **and** the current directory. See [Configuration](./configuration.md#dx_search_roots)
for permanent settings.

## 5. Bookmark a directory

`add` replaces an existing name without asking. This Bash or Zsh exercise
uses a private [bookmark file](./configuration.md#dx_bookmarks_file) and
[session history](./configuration.md#session-storage) inside a subshell. Start at the practice root with the hook loaded and
default search roots. Run the **whole block**:

```bash
(
  demo=$(mktemp -d "$PWD/dx-demo.XXXXXXXX") || exit 1
  mkdir -m 700 "$demo/runtime" || exit 1
  export XDG_RUNTIME_DIR="$demo/runtime" || exit 1
  export DX_SESSION=demo || exit 1
  export DX_BOOKMARKS_FILE="$demo/bookmarks.toml" || exit 1
  cd projects/dx || exit 1
  dx bookmarks add demo || exit 1
  up || exit 1
  cd demo || exit 1
  pwd
  dx bookmarks remove demo
)
```

`pwd` should end in `projects/dx`. The subshell removes the demo bookmark
but leaves `bookmarks.toml`, session history and any lock files under the
new `dx-demo.*` directory. Your original bookmarks and back and forward
history stay unchanged. See
[Bookmarks](./navigation.md#bookmarks) for name precedence and completion.

## 6. Navigate history and ancestors

`cd-` means `back` and `cd+` means `forward`. Try `up 2` from `projects/dx`
to return to the practice root. See [Back and Forward](./navigation.md#back-and-forward)
if the history steps did not work.

## 7. Optional frecent navigation

By default, `dx init` defines `z` and `cdf` only if it finds zoxide. They
use zoxide's database. Prefer its no-command setup to avoid competing `cd`
wrappers. See [Shell Setup](./shell-setup.md#loading-alongside-other-cd-wrappers).

## 8. Optional: drop the `cd`

In Fish or PowerShell, `--command-not-found` lets you type `pr/dx` at the
practice root. It replaces an existing handler. Fish reports status 127 even
after a successful jump. Use explicit `cd` in scripts. Unlike v0.13.0, this
checkout ignores the flag in Bash and Zsh. See [Command-not-found integration](./shell-setup.md#command-not-found-integration).

## 9. Optional interactive menu

On Unix, add `--menu` to your existing `dx init` command for the inline
selector. In PowerShell on Windows or Unix, use `--native-menu` instead for
PSReadLine completion. See [Interactive Menu](./menu.md).

## Next Steps

- [Shell Setup](./shell-setup.md)
- [Navigation Guide](./navigation.md)
- [Interactive Menu](./menu.md)
- [Configuration Reference](./configuration.md)
- [Scripting](./scripting.md)
- [Troubleshooting](./troubleshooting.md)
