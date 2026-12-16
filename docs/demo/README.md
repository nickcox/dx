# Menu Demo Recording

This directory contains the reproducible source for the animated menu demo.

## Files

- `setup.zsh` creates a directory fixture and loads menu-enabled Zsh
  hooks.
- `menu-demo.tape` records a large scrollable two-column path menu, filtering,
  abbreviated `cd` commands, and menu-driven `cd-` / `cd+` traversal with VHS.
- The generated GIF is written to `docs/assets/menu-demo.gif`.

The fixture uses `${DX_DEMO_ROOT:-${TMPDIR:-/tmp}/dx-menu-demo}` and stores
session data under a separate `dx-menu-demo-state` directory. Both locations
are **recursively deleted** and rebuilt for each recording. The state path is
`${TMPDIR:-/tmp}/dx-menu-demo-state` even when `DX_DEMO_ROOT` is set. The
suffix checks do not establish ownership. Never reuse a shared or predictable
location. The script does not isolate config or bookmarks by itself.

## Generate

With [VHS](https://github.com/charmbracelet/vhs) and Zsh on `PATH`, run the
whole block from the repository root in Bash. It gives the recording a fresh
private parent, an empty home for Zsh startup files and separate dx settings.
It overwrites `docs/assets/menu-demo.gif`. Do not source `setup.zsh` in your
normal shell.

```bash
(
  set -eu
  cargo build --release
  umask 077
  base=$(mktemp -d /tmp/dx-recording.XXXXXXXX)
  printf 'Recording data: %s\n' "$base"
  mkdir "$base/home"
  : > "$base/config.toml"
  env -i PATH="$PATH" HOME="$base/home" ZDOTDIR="$base/home" \
    TMPDIR="$base" DX_DEMO_ROOT="$base/dx-menu-demo" \
    DX_CONFIG="$base/config.toml" DX_BOOKMARKS_FILE="$base/bookmarks.toml" \
    DX_DEMO_BIN="$PWD/target/release/dx" vhs docs/demo/menu-demo.tape
)
```

The private directory remains after recording. Review the GIF for personal
paths before sharing. If using an installed `dx`, replace the binary path
inside the block with its absolute path. Keep the isolation settings.

Optionally optimise the generated file with gifsicle:

```bash
gifsicle --batch -O3 docs/assets/menu-demo.gif
```

After generation, embed it with:

```markdown
![dx interactive menu filtering and selecting a directory](docs/assets/menu-demo.gif)
```
