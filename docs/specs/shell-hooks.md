# Shell hooks

What `dx init` installs and how the wrappers interact with the shell.

## Generate a script

`dx init <shell>` writes self-contained hook code to stdout for `bash`, `zsh`, `fish` or `pwsh`. Unknown shells fail with a diagnostic on stderr. Load the output in the target shell as shown in [Shell setup](../shell-setup.md). No separate hook file or download is required.

## Evaluate PowerShell output

Preserve multiline constructs by evaluating one string, for example `dx init pwsh --menu | Out-String | Invoke-Expression`. The same applies without `--menu`.

## PowerShell module

The script imports an in-memory `dx` module. Most helpers are module-scoped, but alias restoration and some key state use globals. `Remove-Module dx` runs cleanup for aliases, installed lookup handlers and menu bindings where possible. It cannot replay arbitrary custom key handlers.

## PowerShell commands

`cd` calls `Set-DxLocation`; `up` and `..` call `Step-Up`. `back` and `cd-` call `Undo-Location`; `forward` and `cd+` call `Redo-Location`. `cdr` calls `Set-RecentLocation`. When enabled, `cdf` and `z` call `Set-FrecentLocation`.

## Alias cleanup

For each managed alias, save the previous target and options. On unload restore that target or remove the alias if there was none. This includes `..` and only includes `cdf` and `z` when installed.

## Unknown commands

`--command-not-found` adds a lookup handler in Fish and supported PowerShell versions. Without it the script leaves unknown commands to the shell. Bash and Zsh run handlers in a subshell, so `dx init` for either shell warns on stderr and ignores this flag without replacing an existing handler. PowerShell checks for `CommandNotFoundAction` before installing one and can still load without it.

## Session ID

Initialise `DX_SESSION` from `$$` in Bash and Zsh, `$fish_pid` in Fish and `$PID` in PowerShell. A non-empty existing identity wins. Fish checks presence, so even an empty variable can prevent initialisation.

## Default completion

Without a menu flag the generated code already registers completion for `dx` and navigation wrappers. The CLI completion script and the wrappers’ path queries are separate mechanisms.

## Rust menu

`--menu` adds bindings that pass the shell, buffer, byte cursor, working directory and session to [dx menu](dx-menu.md). PowerShell can supply the prompt row. `DX_MENU=0` bypasses the menu without regenerating the script.

## Native PowerShell menu

`dx init pwsh --native-menu` uses `CompletionResult` objects from `dx complete` JSON, not the Rust menu or a new PSReadLine key. Other shells reject the flag. It conflicts with `--menu`. Insert the quoted path, show the label and use the full path as tooltip. Add a directory separator for `cd` and mapped `directory`, not for stack, ancestor, frecent or recent selectors.

`dx init pwsh --native-menu` captures `max_results` and `item_max_len` from `[menu]`. Regenerate and reload the hook after editing the file. Environment overrides are read at each completion. Removing them restores the captured limits, even if they were set during init.

`DX_MAX_MENU_RESULTS` overrides the captured result limit (default 1,000) only for positive integers. Probe one extra result where possible. If present, omit it and append ` | showing first N` to each retained tooltip. PSReadLine’s `CompletionQueryItems` is not this limit. Missing or invalid `DX_MENU_ITEM_MAX_LEN` keeps the captured label limit (default 80). Non-positive values disable shortening. Otherwise keep the end of long labels after an ellipsis without shortening insertion text or tooltips.

## Mapped commands

[Mappings](menu-command-mappings.md) register additional command names. Rust menu hooks supply the captured `--mode` explicitly. Native PowerShell uses filesystem argument completers instead.

## Invalid mappings

Invalid `DX_MENU_COMMAND_MAPPINGS` in the environment fails menu-enabled generation before emitting a partial script. A bad configuration file or invalid mapping from the file produces a warning instead so the shell can still start.

## When mappings are active

Neither mappings nor their validation apply to plain `dx init`. Use `--menu` or, in PowerShell, `--native-menu`.

## Reloading mappings

Changing the environment after generation leaves existing registrations unchanged. Regenerate and load the script. PowerShell also expands aliases visible at load time.

## Applying an edit

Zsh, Fish and PowerShell apply the span returned by `dx menu`. For [mapped commands](menu-command-mappings.md), it starts at the current argument. Bash validates the span but puts only the replacement value in `COMPREPLY`. Readline determines which word to replace, not the JSON offsets.

## PowerShell key

`DX_PWSH_MENU_KEY` sets the PSReadLine key at generation time. The default and the result for a blank override are `Tab`. Regenerate and reload to change it. The handler removes the prior dx binding when switching keys.

## Key validation

After trimming, embedded line breaks and single or double quotes in an environment key fail generation. An invalid configuration-file key warns and falls back to `Tab`. Acceptance does not guarantee PSReadLine recognises the chord.

## Key scope

Only `dx init pwsh --menu` reads this setting. Other shells, native PowerShell completion and plain PowerShell initialisation ignore it.

## Actions and fallback

Treat stdout as a single action. Bash, Zsh and Fish extract fields without a JSON utility. PowerShell uses `ConvertFrom-Json`. `cancel` keeps the buffer and suppresses fallback. A failed invocation, `noop`, missing output or an unusable replacement follows the shell’s fallback route. Bash checks the range and passes the value in `COMPREPLY`. A clean edit needs no prompt refresh. Dirty edits request a repaint.

PowerShell checks dirty geometry against the console and pre-menu cursor, including wrapped or multiline input. Missing, negative, non-integer, out-of-bounds or inconsistent geometry invalidates a dirty edit. Redraw at the explicit post-scroll row **before** editing because PSReadLine renders the edit immediately. Dirty cancellation also uses this row when valid, otherwise a normal redraw without completion.

## Previous PSReadLine function

Capture the key’s previous function before binding it. For disabled, unmatched or failed menu handling, replay supported functions such as `MenuComplete` or `TabCompleteNext`. If replay is unavailable use `TabCompleteNext`. Reloading the dx handler preserves the original fallback.

## Custom key handlers

Replacing a `CustomAction` warns on stderr at load time, identifying the key and explaining the `TabCompleteNext` fallback. Built-in bindings do not cause this warning. It is not repeated on each keypress.

## PowerShell parsing

`--shell pwsh` selects PSReadLine parsing. POSIX-style flagged `cd` input such as `cd -P dir` gives `noop` rather than an attempted path edit.

## Completing dx itself

The CLI generates shell-specific completion from its command definitions, including `resolve`, `complete`, `init`, `bookmarks`, `stack`, `navigate` and `menu`. This includes nested commands such as `stack back` and `complete filesystem`. Do not assume `dx resolve` arguments go through `dx complete paths`.

## Wrapper completion

`cd` queries `paths`, `up` queries `ancestors`, `cdr` queries `recents`, and `cdf` and `z` query `frecents`. `back` and `cd-` query `stack --direction back`; `forward` and `cd+` use `forward`. Bash and Zsh use `_dx_complete_` helpers. When `cdf` and `z` are omitted, dx leaves their existing completers alone, including in native PowerShell mode.

## Navigation wrappers

`up` records the origin and destination after a successful change. `back` and `forward` traverse existing [history](session-stacks.md) without pushing a new origin. `cdr`, `cdf` and `z` jump to the first completion for an optional query. `dx init` normally installs `cdf` and `z` only when it finds zoxide. `DX_FRECENCY` overrides detection.

## Recording jumps

Save the origin locally. Only after the shell enters the destination, push the origin and then the destination. This lets the first jump in a fresh session be undone. A failed lookup or directory change leaves redo history intact.

All four shells request [one checked path](../../tech-docs/navigation-contracts.md#internal-single-path-interface) for navigation, not a line from a completion list. Preserve Unicode and trailing spaces. If the selected path contains CR, LF or NUL, or is not valid UTF-8, stop without trying another match or updating history. Interactive completion still uses lists.

## Selectors and traversal

`up 2` uses `dx navigate up 2`. For a history selector, resolve it with `dx navigate back` or `forward`, then preview the corresponding `dx stack` step with `--target`. Without a selector, preview the next step. Only apply the step after changing directory. An unresolved selector leaves the shell in place. History lookups must not trigger Fish `PWD` watchers or Zsh `chpwd` hooks. If saving the step fails after the change, all four wrappers try to return to the starting directory and report the apply failure.

## Bare cd

Native `cd` or `Set-Location` handles home navigation. After a successful change to a different directory, Bash, Zsh and Fish record the origin and then the destination. If native lookup enters a path that dx did not check, validate it before recording either path. An unsafe origin or destination skips recording without changing the native result. Stack push errors do not override the native result.

## Previous location

`cd -` uses native previous-location behaviour, not `dx stack back`. Successful navigation records the destination. PowerShell also leaves `+` to native history.

## Path arguments

Bash leaves `cdspell` unchanged for the original native `cd` arguments. It temporarily disables spelling correction when entering a dx destination or returning to the origin after a failed history step. A missing directory must not be replaced with a similarly named one.

In Bash, Zsh and Fish, an exact native `cd` match takes precedence over a dx abbreviation. This includes `CDPATH` and, when enabled, Bash’s `cdable_vars` and Zsh’s `CDABLE_VARS`. For a shortened path starting with `../`, resolve the abbreviation from the logical parent by default. For example, if `logical/link` points to `target/sub`, `cd ../proj` searches under `logical`, while `cd -P ../proj` searches under `target` in Bash and Zsh.

Bash, Zsh and Fish use `dx --hook-path resolve -- QUERY` for abbreviations. If dx rejects an unsafe path (status 3), return 3 without changing directory or history. On an ordinary miss or when dx is absent, pass the original arguments to native `cd`. Only after a successful change to a different `$PWD`, record the origin and then the destination.

## Flags

Bash and Zsh allow `-L` and `-P` before an abbreviation. All three shells allow `--` before an abbreviation, but a path starting with `-` is always passed to native `cd` without expansion, even after `--`. Pass other options and extra operands unchanged to the shell, including Zsh’s `cd old new` substitution. Fish uses its original `cd` function for argument checks and `cd -`. PowerShell uses its own parameter binding rather than emulating POSIX flags.

## Path-like unknown commands

The lookup tests for `/`, leading `.` or `~`, `-`, `_` or `..`. Examples include `...`, `cd-e` and `s..32`. A plain word or a lone interior dot in `foo.bar` does not qualify. **Possible gap:** resolution supports single-dot shortening more broadly than this test.

## Successful lookup

After a match the handler tries to change directory and records the destination if that succeeds. The Fish handler then returns 0. Fish reports command status 127 after the handler runs, whatever the handler returns. Use explicit `cd` when checking status. PowerShell stops lookup and supplies an empty script block.

## Failed lookup

The Fish handler reports command not found on stderr and returns 127 for skipped or failed resolution. PowerShell returns control to normal lookup. Failure of native navigation after a match is distinct from failure to resolve.

## Recursion guard

Skip resolution when `DX_RESOLVE_GUARD` is active. Set it to `1` around the resolver call, not as a permanent session setting. Fish tests presence; PowerShell checks for a non-empty value.

## PowerShell location binding

`Set-DxLocation` delegates to `Microsoft.PowerShell.Management\Set-Location`. Preserve `Path`, `LiteralPath` (`PSPath`, `LP`), `StackName`, `PassThru`, pipeline and property binding, common parameters, output and errors. Only resolve eligible directly supplied filesystem paths from the FileSystem provider. History tokens, provider-qualified paths, wildcards, pipeline input, literal paths and named stacks bypass resolution. A miss retains the original argument.

## PowerShell history recording

After a successful change to a different filesystem location, push the origin if it was also a filesystem path, then the destination. Do not store provider destinations, failed changes or unchanged locations. Push failures do not alter native output or success. Pass paths resolved by dx to `Set-Location -LiteralPath`. Keep native parameter binding and wildcard handling for original PowerShell input.

## PowerShell history steps

`Undo-Location` and `Redo-Location` use `dx stack back` and `dx stack forward`, not fresh pushes. Move to the literal previewed path before applying `--target`. If the move fails, report the location error and leave the session unchanged. If the apply fails, return to the literal origin path.

## Fish auto-cd

Fish can handle literal directories before calling `fish_command_not_found`. The handler itself has no separate literal-directory test. Shortened paths still need to pass the path-like check. A plain bookmark name alone does not trigger this handler.

## Differences between shells

All four scripts provide navigation, session tracking and completion. The optional unknown-command mechanism depends on shell support. For installation and removal see [Shell setup](../shell-setup.md).
