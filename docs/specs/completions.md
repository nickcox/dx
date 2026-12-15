# Completion and selectors

Candidate sources, filtering, output and `dx navigate`.

## Command syntax

Use `dx complete <mode> [query]` with optional `--json` and `--limit N`. The modes are `paths`, `ancestors`, `frecents`, `recents`, `stack` and `filesystem`. Missing or unknown modes, missing stack direction and missing filesystem kind are usage errors, not empty results.

## Directory paths

`paths` collects rather than rejects ambiguous matches. Plain queries combine direct, step-up, search and [bookmark](bookmarks.md) results in that order, dropping duplicate paths. Explicit filesystem results take priority and can end the search. An empty query returns nothing; use `./` to list local directories.

## Native paths

A trailing separator on an explicit directory lists children. Roots stay rooted, including Windows drives and shares. Internal selection uses paths, not lossy labels: equal labels need not mean equal paths. Display output is not a lossless encoding of arbitrary filenames.

## Whitespace

Leading and trailing spaces matter in paths and history selectors. A space is not an empty selector. Exceptions include step-up alias detection and the zoxide provider, which trim input.

## Partial results

Interactive scans skip failed directory reads and individual entry errors instead of printing resolver diagnostics. Directory checks omit broken links. Unrestricted filesystem `path` scans do not require metadata, so a stale entry can still appear.

## Shortened names

The [resolver’s matching rules](path-resolution.md) also apply during abbreviation and fallback searches. For example, `cd-e` and `f..bar` can offer `cd-extras` and `foo-bar` respectively.

## Current directory

Plain queries search the current directory even if the configured list is empty. With `./`, `../` or `~/`, abbreviations are limited to the indicated directory and never match bookmarks. A normalised duplicate does not add a second result.

## Ancestors

`dx complete ancestors` lists parents nearest first through the root, excluding the current directory. At the root the list is empty. Supply a query to filter it.

## Frecents

`dx complete frecents [query]` uses zoxide order, not local history ranking. An unavailable provider or no matches gives an empty list.

## Recents

`dx complete recents` uses undo history, newest first, keeping only the nearest visit to each path. `--session` overrides `DX_SESSION`. Missing identity, unreadable state or empty history gives no candidates.

## Stack candidates

`dx complete stack --direction back` uses undo history; `forward` uses redo. Both filter nearest-first distinct paths like recents. [Stack listing](stack-inspection.md) retains repeats.

## Filesystem kinds

`dx complete filesystem <kind> [query]` powers [mapped commands](menu-command-mappings.md). `directory` checks for directories, `file` for regular files. `path` includes both and can also include special entries or dangling links. Symlinks and their targets can appear separately.

## Plain output

Successful completion exits 0 and prints just the paths, one per line. No candidates means no output. Invalid arguments or configuration can still fail.

## JSON output

`--json` prints an array followed by one newline. For example: `[{"path":"/src/app","label":"src/app","rank":1}]`. Labels use the last two ordinary components, one if only one exists, or the root itself. Ranks start at 1. Empty output is `[]`. Stack listing uses the same bytes for the same sequence, without mode or direction fields.

## Provider behaviour

`FrecencyProvider` exposes `is_available()` and `query(filter)`. `ZoxideProvider` probes `zoxide --version` and runs `zoxide query --list` with a non-empty trimmed filter as one argument. Failure gives no candidates. It trims output lines too, which can change paths containing significant outer spaces.

## Filter order

Ancestors, recents and stack use ASCII case-insensitive matching. Rank exact path, exact basename, path prefix, basename prefix, then full-path substring. Keep source order within each group and include all matches. Normalise `~/`, `./` and trailing separators without erasing a root.

## Choose one destination

`dx navigate up`, `back` and `forward` print one path. An absent or empty selector picks the first result. `2` picks the second distinct destination. Zero, overflow and out-of-range indices fail. Other text picks the first ranked match. No destination means a diagnostic and non-zero status.
