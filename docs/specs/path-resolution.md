# Path resolution

How `dx resolve` chooses one directory or reports a failure.

## Direct paths

Absolute paths, relative paths, `.` and `..` resolve from the appropriate root or current directory. `~` and `~/…` use a non-empty `HOME`, then the platform home directory. Normalisation is lexical and stops at the filesystem root.

## Separators and roots

On Unix only `/` separates components. On Windows either slash works: `C:/work` and `C:\work` are equivalent. A leading separator without a drive uses the current drive or UNC share root. Drive-relative input such as `C:work` fails rather than relying on implicit drive state.

## Access errors

A missing directory can trigger fallback. Other direct lookup errors, including permission errors, are diagnostic failures. Search skips unavailable roots that fail the directory check. It can still fail on traversal errors rather than silently turning an ambiguous result into a single match. [Completion](completions.md) is more tolerant.

## Going up

`up` climbs one level. For three or more dots, subtract one from the dot count to get the number of levels: `...` climbs two, `....` three. These aliases stop at the root. The alias check trims surrounding whitespace after direct lookup.

## Abbreviations

Each segment matches one directory in order. For example, `f/b/b` can match `foo/bar/baz`. Plain fragments match from the start: `pro` matches `project`, but `roj` does not.

## Word boundaries

`.`, `_` and `-` let you shorten parts without changing delimiters: `cd-e` matches `cd-extras`, but `foo_bar` does not match `foo-bar`. A leading delimiter can match inside a name. With case sensitivity off, `.sdk` matches `Microsoft.PowerShell.SDK`. Matching is case-sensitive by default.

## Gaps inside a name

`..` matches zero or more characters within one segment, including delimiters. With case sensitivity off, `p..shell` matches `PowerShell` and `s..32` matches `System32`. Pairs of dots take priority over single dots. A gap alone is not a wildcard for every directory.

## Search roots

[Configured roots](../configuration.md) support exact and shortened names. Multiple roots can contribute matches. Their order does not break a tie.

## After a direct miss

An absolute miss stays on its own root, drive or share. `/proj` can find `/projects`, not a local `projects` or a bookmark.

An explicit prefix limits abbreviation matching to the directory it names: `./` starts here, `../` one level up, `../../` two levels up and `~/` at home. For example, `../proj` can find `../projects`, not `./proj-local`. These queries never search other roots or bookmarks.

## Implicit current directory

Resolution and path completion make relative configured roots absolute using the query's working directory before comparing or searching them. Canonicalisation only identifies duplicates. Results use the first root's spelling, including symlinks. Menu edits can shorten absolute candidates relative to `--cwd`.

For plain queries, search includes the current directory even without configured roots. It compares canonical paths where possible, otherwise normalised paths, before adding a root. It compares native paths, so distinct non-UTF-8 names remain separate even when they display identically.

## Which match wins

Try a direct directory, then a step-up alias, multi-segment abbreviation, fallback search and finally an exact [bookmark](bookmarks.md) where permitted. Stop at the first non-empty stage, even if it is ambiguous. On Unix a literal directory named `...` wins over the alias. Windows skips direct lookup for recognised step-up aliases.

## Ambiguity

Remove duplicate paths and rank by component count, then native path order. Multiple remaining matches fail. Default output is a diagnostic on stderr. `--list` prints candidates one per line on stdout; `--json` reports `status: error`, `reason: ambiguous` and candidates there. Neither makes ambiguity a success.

## Output and exit status

Only a single resolved directory exits 0. Plain and list success print its absolute path. JSON success reports `status: ok`. Exhausting the search gives a diagnostic unless JSON reports `reason: not_found`. A missing explicit path with no remaining search segments is a separate error on stderr. Machine-readable failures on stdout have no stderr diagnostic. Other failures, including unsupported drive-relative input and I/O errors, leave stdout empty and report on stderr even with `--json`.

## Interactive use

The latency test targets less than 50 ms per typical query, not a time limit on filesystem operations. [Shell handlers](shell-hooks.md) guard against recursive resolution.
