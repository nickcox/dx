# Troubleshooting

These checks describe this checkout. Both it and the
[v0.13.0 release](https://github.com/nickcox/dx/tree/v0.13.0/docs) print
`dx 0.13.0`. Check where you got the executable and use its own `dx init`
output, not a hook copied from another build.

## `dx` Runs but Navigation Commands Are Missing

If `dx --help` works, the executable is available. The hook may still be
missing, have failed during startup or have been replaced by another tool.

| Shell | Find the executable | Inspect `cd` |
|---|---|---|
| Bash | `type -a dx` | `type cd` |
| Zsh | `whence -a dx` | `functions cd` (also check `whence -v cd` for aliases) |
| Fish | `type -a dx` | `functions cd` |
| PowerShell | `Get-Command dx -All` | `Get-Alias cd` |

Check the startup file for the shell you actually opened. Follow
[Shell Setup](./shell-setup.md) and open a fresh shell. In Zsh, `command not
found: compdef` means completion was not ready. Initialise it with
[compinit before dx](./shell-setup.md#zsh), even if navigation already works.

## Abbreviated Paths Stopped Working, and History Is Empty

From a directory containing a unique `projects/dx` match, compare
`dx resolve -- pr/dx` with `cd pr/dx`. If resolution fails, check the
starting directory, search roots and any configuration error first.

If the CLI finds the right path but `cd` does not, inspect the definition
above. A function named `cd` is not necessarily the dx wrapper. On this
checkout the Bash, Zsh and Fish definitions use `dx --hook-path resolve`.
PowerShell's `cd` should point to `Set-DxLocation`.

Native directory matches can take precedence. Fish can also call a saved
`cd` function, including zoxide's `--cmd cd` wrapper. Avoid competing
[wrappers](./shell-setup.md#loading-alongside-other-cd-wrappers). If moves
work but history does not, check [session storage](#back-or-forward-history-is-empty).

## PowerShell Hook Loading Fails

Use modern `pwsh`. Evaluate the generated module as one script block:

```powershell
Invoke-Expression ((& dx init pwsh | Out-String))
```

Do not pipe the output line by line into `Invoke-Expression`. Test in a
fresh shell rather than loading several hook variants in the same session.

To inspect a failing navigation command, `up 9999 2>&1` captures its error
alongside normal output. `up 9999 2>$null` hides the diagnostic but can still
leave an entry in `$Error`.

## Menu Does Not Open

Check that the command is [supported or mapped](./menu.md#supported-navigation-commands)
and try a prefix with two matches. One match may insert directly. For
`--native-menu` go to [PowerShell native completion](#powershell-native-menu-does-not-open).

For the **Rust TUI** only:

1. Check that you loaded `--menu` on Unix and `DX_MENU` is not `0`.
2. In PowerShell, run `Get-Module PSReadLine`. If it returns nothing, put
   `Import-Module PSReadLine` before the hook and open a new shell. Check
   `DX_PWSH_MENU_KEY` if Tab does not work.
3. Use an interactive terminal that responds to cursor-position queries.
   If the menu cannot start, you may see ordinary completion instead.
4. If needed, [trace a synthetic example](./menu.md#diagnostics). Traces
   can include the entire command line, including sensitive arguments.

## Menu Settings Do Not Change

After changing command mappings or the PowerShell TUI key, regenerate saved
hooks or start a new shell if the profile runs `dx init`. Native PowerShell
also captures the file settings `menu.max_results` and `menu.item_max_len`
at initialisation. See [Appearance](./menu.md#appearance).

## PowerShell Native Menu Does Not Open

`--native-menu` supplies structured candidates on Windows and Unix but keeps
existing PSReadLine bindings. It does not use `DX_MENU`, `DX_MENU_DEBUG`,
the TUI key or Rust layout settings. Check for a menu binding:

```powershell
Get-PSReadLineKeyHandler -Bound | Where-Object Function -eq MenuComplete
```

If you want to replace the current Tab binding in this shell:

```powershell
Set-PSReadLineKeyHandler -Key Tab -Function MenuComplete
```

## PowerShell Warns About `CustomAction`

The configured TUI key was already bound to a custom PSReadLine scriptblock.
PSReadLine does not expose that scriptblock for replay, so `dx` cannot preserve
it as native fallback. Choose a different `DX_PWSH_MENU_KEY` or accept
`TabCompleteNext` as fallback.

## Frecent Commands Return Nothing

If `z` and `cdf` are **missing**, check `zoxide --version` and
[DX_FRECENCY](./configuration.md#dx_frecency). By default `dx init` omits
these commands when zoxide is not on `PATH`. After installing it, regenerate
the hook and start a fresh shell. `cdr` uses session history instead.

If candidates are **empty**, compare `zoxide query --list` and
`dx complete frecents`. An unavailable provider or failed query can also
produce no candidates. Check that you have enabled
[zoxide tracking](./shell-setup.md#why-this-is-safe-for-zoxide).

## Back or Forward History Is Empty

Use `back` or `cd-` for dx history. `cd -` uses native history. A new move
after `back` can clear the forward history.

Check `DX_SESSION` with `echo "$DX_SESSION"` in Bash, Zsh or Fish, or
`$env:DX_SESSION` in PowerShell. A child shell can inherit its parent's
session. A fresh session starts without that history.

Run `dx stack --list` and read stderr. Immediately check `echo $?` in Bash
or Zsh, `echo $status` in Fish or `$LASTEXITCODE` in PowerShell. A non-zero
exit is not an empty stack. A directory change can succeed even if the hook
silently failed to record it.

- Check [session directory ownership and permissions](./configuration.md#xdg_runtime_dir).
  This checkout uses new fallback locations. It does not migrate or remove
  old v0.13.0 fallback history. Upgrade all writers together.
- If the error identifies [corrupt session JSON](./specs/session-stacks.md#session-data),
  stop shells writing to that session and move only the affected JSON file
  aside for recovery. Leave lock files in place. `dx stack --clear` also
  needs to read the file, so it cannot fix invalid JSON.

## Abbreviated Path Is Ambiguous

For example, from a directory containing `projects` and `profiles`, try:

```text
dx resolve --list -- pr
dx complete paths -- pr
```

For an ambiguous query, `resolve --list` prints candidates to stdout and
[exits non-zero](./scripting.md#exit-codes). Completion can offer additional
matches. Use a longer abbreviation, a direct path or narrower search roots.

## Protected Directories Break External Programs

Some protected directories allow a shell builtin to change location while
refusing to start child processes with that working directory. This can affect
`dx`, prompts such as Starship and unrelated programs.

`dx` runs stack traversal from a safe working directory where possible. If
external programs still fail, leave the protected directory with a shell
builtin or check the operating system's access policy.

## Config File Errors

An explicit `DX_CONFIG` must name a readable, valid file. Removing the
override resumes default file lookup, which can find another broken file.
In a disposable shell, point `DX_CONFIG` at a new, empty TOML file to test
without file settings. Other environment overrides still apply.

On this checkout `resolve`, `complete` and `menu` can fail on a bad file
while `init` warns and continues. A successful `dx stack --list` does not
validate the configuration. See [Configuration Reference](./configuration.md).

## Collecting Useful Diagnostics

Include:

- `dx --version` and the release source or checkout commit
- operating system, terminal emulator, shell and shell version
- hook flags, including `--menu`, `--native-menu` or `--command-not-found`
- a minimal example using dummy names, expected result, actual result and exit status
- only relevant, redacted settings and error messages

Never paste a raw environment dump or menu trace. Remove private paths,
session IDs, command arguments, queries and replacement text from any trace
excerpt before sharing it.

## Related Guides

- [Shell Setup](./shell-setup.md)
- [Navigation Guide](./navigation.md)
- [Interactive Menu](./menu.md)
- [Configuration Reference](./configuration.md)
- [Scripting](./scripting.md)
