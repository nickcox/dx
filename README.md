# dx

`dx` is a directory navigation CLI with shell integrations for Bash, Zsh, Fish,
and PowerShell. It adds abbreviated path resolution, directory history,
bookmarks, frecent jumps, and an optional interactive completion menu while
jumping directly to a selected directory.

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

From this repository:

```bash
nix build .#dx
nix run .#dx -- --help
```

The crate is published as `cdex` because `dx` was taken on crates.io; the binary
it installs is `dx`. `.#cdex` and `.#dx` build the same thing.

### Direct download

Tagged GitHub Releases publish binaries for Linux x86_64, Linux ARM64, macOS
Intel, macOS Apple Silicon, and Windows x86_64. Download the binary for your
platform, make it executable when required, and place it on your `PATH`.

## Set Up Your Shell

Add the appropriate command to your shell profile:

```bash
# Bash (~/.bashrc)
eval "$(dx init bash)"

# Zsh (~/.zshrc)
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

PowerShell users on Windows who want an interactive menu should enable the
native PSReadLine menu:

```powershell
Invoke-Expression ((& dx init pwsh --native-menu | Out-String))
```

Restart the shell or reload its profile, then try:

```text
cd pr/dx
up
back
forward
```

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
