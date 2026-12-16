# dx

`dx resolve pr/dx` prints a matching directory such as `projects/dx` without
changing your shell. Load the Bash, Zsh, Fish or PowerShell integration to
jump there with `cd pr/dx`, use directory history and complete paths.
Try the [Quickstart](./docs/quickstart.md) or see [Scripting](./docs/scripting.md)
for output formats and exit codes.

These guides describe this checkout, not [v0.13.0](https://github.com/nickcox/dx/tree/v0.13.0/docs).
Both can report 0.13.0. Check the [changelog](./CHANGELOG.md) before upgrading,
particularly if you share history or script `dx stack`.

<p align="center">
  <img src="docs/assets/menu-demo.gif" width="900" alt="dx interactive menu filtering and selecting a directory">
</p>

## Highlights

- Jump through abbreviated directory names: `cd pr/dx`
- Match word boundaries and gaps: `cd cd-e`, `cd P..Shell`
- Reach the same names from anywhere by naming search roots
- Move to an ancestor: `up`, `up 3`, or `up project`
- Undo and redo directory changes: `back` / `cd-` and `forward` / `cd+`
- Jump to recent or frecent directories: `cdr` and `z` / `cdf`
- Save named directory bookmarks, completed by name prefix
- In Fish and PowerShell, enable `--command-not-found` to type `pr/dx` without `cd`
- Opt into an inline, keyboard-driven completion menu

## Install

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

Download one file from [Releases](https://github.com/nickcox/dx/releases):

| Platform | x86_64 (Intel or AMD) | ARM64 |
|---|---|---|
| Linux | `dx-linux-x86_64` | `dx-linux-arm64` |
| macOS | `dx-macos-x86_64` | `dx-macos-arm64` (Apple silicon) |
| Windows | `dx-windows-x86_64.exe` | Not provided |

Rename the download to `dx` and run `chmod +x ./dx` on Linux or macOS.
On Windows rename it to `dx.exe`. Move it to a directory on your user
`PATH`, such as `~/.local/bin` or `%USERPROFILE%\bin` respectively.
Create the directory and add it to `PATH` if needed. Check for an existing
`dx` before renaming or moving the file.

### Cargo

Run `cargo install cdex` for the published crate or `cargo install --path .`
from this checkout. The executable is `dx`; put Cargo's bin directory on `PATH`.

## Set Up Your Shell

Open a new shell and run `dx --help` first. For [CLI use](./docs/scripting.md)
you can stop here. For interactive navigation, add only your shell's block
to its profile:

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
For an interactive menu on Windows, use [PowerShell's native menu](./docs/menu.md).

See [Shell Setup](./docs/shell-setup.md) for menu mode, command-not-found
integration, and verification steps.

## Documentation

- [Quickstart](./docs/quickstart.md)
- [Shell Setup](./docs/shell-setup.md)
- [Navigation Guide](./docs/navigation.md)
- [Interactive Menu](./docs/menu.md)
- [Configuration Reference](./docs/configuration.md)
- [Scripting](./docs/scripting.md)
- [Behaviour reference](./docs/specs/README.md)
- [Troubleshooting](./docs/troubleshooting.md)

## Developer verification

On macOS or Linux, put stable Rust (including Cargo, rustfmt and Clippy), Bash, Zsh, Fish and PowerShell (`pwsh`) on `PATH`. From the repository root, run this in PowerShell or a Unix shell:

```sh
bash scripts/verify.sh
```

This runs the same formatting, Clippy, Rust test, build and four Unix shell smoke checks as CI. It stops on the first failure, including a missing shell. CI also tests on Windows, checks the Nix flake and packages, and lints and parses the generated hooks and checked-in goldens.

## License

[MIT](./LICENSE)
