# dx

`dx` adds path shortening and completion to `cd` in Bash, Zsh, Fish and
PowerShell. You can abbreviate each directory name separately.

```text
projects/
├── dashboard/
├── design-system/
└── devtools/
```

`cd pr/da` takes you to `projects/dashboard` and `cd pr/d-s` to
`projects/design-system`. `cd pr/d` is ambiguous, but completion offers
all three directories.

With the optional [inline menu](./docs/menu.md), type `cd pr/d` and press
Tab. Type `-s` to narrow the list to `design-system`. Press Enter to
insert the path and Enter again to run the command.

[Quickstart](./docs/quickstart.md) · [Install](#install) · [Set up your shell](#set-up-your-shell)

<p align="center">
  <img src="docs/assets/menu-demo.gif" width="900" alt="dx interactive menu filtering and selecting a directory">
</p>

## Navigation

| Command | Behaviour |
|---|---|
| `cd P..Shell` | Match a gap in a name, e.g. `PowerShell` |
| `up 3`, `up project` | Move up three levels or to the nearest matching ancestor |
| `back` (`cd-`), `forward` (`cd+`) | Undo or redo directory changes |
| `cdr` | Revisit a recent directory in this session |
| `z`, `cdf` | Jump to the first match from zoxide, if installed |

Completion for `up` lists ancestors. For `back` and `forward`, it lists
entries from your directory history.

Set [search roots](./docs/navigation.md#search-roots) to reach directories
from anywhere, or save [bookmarks](./docs/navigation.md#bookmarks) and
complete them by name.

For scripts, `dx resolve pr/da` prints the path to `projects/dashboard`
without changing directory. See [Scripting](./docs/scripting.md) for output
formats and exit codes.

## Install

Read the [changelog](./CHANGELOG.md) before upgrading,
particularly if you share history or script `dx stack`.

### Homebrew

```bash
brew install nickcox/dx/dx
```

Upgrade with:

```bash
brew upgrade nickcox/dx/dx
```

### Nix

From this repository on Linux or macOS with `nix-command` and `flakes`
enabled, try `nix run .#dx -- --help` or build with `nix build .#dx`.
Neither adds `dx` to your profile. To install it, run:

```bash
nix profile install .#dx
```

### Direct download

Download the binary for your platform from [Releases](https://github.com/nickcox/dx/releases)
and put it on your `PATH` as `dx` (`dx.exe` on Windows).

### Cargo

Run `cargo install cdex` for the published crate or `cargo install --path .`
from this checkout. The executable is `dx`; put Cargo's bin directory on `PATH`.

## Set Up Your Shell

Run `dx --help` in a new shell. For interactive navigation and completion,
add the block for your shell to its profile.

To enable an [interactive completion menu](./docs/menu.md), add one of
these flags to `dx init`:

- `--menu` – Use the inline, filterable menu shown above. Available in all
  supported shells on Unix.
- `--native-menu` – Use PowerShell's built-in PSReadLine completion menu,
  preserving your existing key bindings. Available in PowerShell on Windows
  and Unix.

```bash
# Bash (~/.bashrc)
eval "$(dx init bash)"
```

```zsh
# Zsh (~/.zshrc), after any framework that initialises completion
if ! (( $+functions[compdef] )); then autoload -Uz compinit && compinit; fi
eval "$(dx init zsh)"
```

```fish
# Fish (~/.config/fish/config.fish)
dx init fish | source
```

```powershell
# PowerShell ($PROFILE)
Invoke-Expression ((& dx init pwsh | Out-String))
```

Restart the shell and try the [Quickstart practice tree](./docs/quickstart.md#3-try-abbreviated-paths).
In Fish and PowerShell, enable [`--command-not-found`](./docs/shell-setup.md#command-not-found-integration)
to type `pr/dx` without `cd`.

## Documentation

- [Quickstart](./docs/quickstart.md)
- [Shell Setup](./docs/shell-setup.md)
- [Navigation Guide](./docs/navigation.md)
- [Interactive Menu](./docs/menu.md)
- [Configuration Reference](./docs/configuration.md)
- [Scripting](./docs/scripting.md)
- [Behaviour reference](./docs/specs/README.md)
- [Troubleshooting](./docs/troubleshooting.md)
- [Developer verification](./CONTRIBUTING.md)

## License

[MIT](./LICENSE)
