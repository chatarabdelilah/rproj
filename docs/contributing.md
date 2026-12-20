# Contributing to rproj

Follow the [working agreement](../AGENTS.md). Read the relevant section when
editing, testing or delivering a change.

## Task Setup

After reading the working agreement and roadmap, run the optional
[setup helper](../scripts/start.py) from the primary root on `main`...

```powershell
python -B scripts/start.py improve-setup
```

Use Python 3.11 or newer, Git, authenticated GitHub CLI and CodeGraph on
`PATH`. The helper lists worktrees, local status and open PRs, fetches origin
and creates `codex/improve-setup` at the fetched `origin/main` commit under
`$CODEX_HOME/worktrees/` (default `~/.codex/worktrees/`). It leaves local files
such as `.env` behind. Review the output and switch to the printed directory.

If indexing fails, keep the worktree. Check `git worktree list` and the task
branch before retrying `python -B scripts/start.py --index-only` from its root.
This checks the reported project path before initialization or sync and verifies
the result. Follow the [manual fallback](../AGENTS.md#codegraph-in-worktrees)
if CodeGraph remains unavailable. Keep setup output local.

Run `python -B -m unittest discover -s scripts` for offline script tests.
Choose [other checks](#testing) by scope and follow the existing
[review](#review--merge) and [cleanup](#cleanup--repository-health) steps.

## Style

- Follow established naming, error handling, module structure, tests and abstractions
  unless a technical reason warrants a change. Use Rust snake_case files and
  kebab-case crate directories and documentation filenames. Preserve standard
  names and local conventions. Avoid unrelated renames.
- Prefer repository-configured formatters and pinned versions, including
  rustfmt and StyLua where applicable. Do not add incidental formatting
  dependencies. Format only intentionally changed files, preserving fixtures
  and generated content. Default to spaces, LF per `.gitattributes` and exactly
  one final newline in human-authored text. Respect required syntax, tooling,
  documented platform exceptions and intentional fixture bytes.
- Alphabetize order-independent items where helpful. Preserve meaningful order
  and API compatibility. Group related constants with logical separation in
  the narrowest appropriate scope. Put shared Rust constants after imports,
  function-specific ones inside functions and type-specific ones in the
  relevant `impl`.
- Aim for 90 columns in prose comments, wrapping at word boundaries except
  where readability suffers (URLs, identifiers or examples). Prefix list
  items in block comments with `> `.
- Give directory paths a trailing slash in documentation unless exact syntax
  requires otherwise.
- Title the README `# rproj`. Use the same complete sentence ending in a
  period for the README opening, GitHub description and published crate
  description. Prefer version-agnostic examples except for compatibility,
  reproducibility, migrations or version-specific behavior. Omit a dedicated
  License section. Keep LICENSE authoritative.
- Use minimal version headings and concise bullets for changelog entries.
  Never include a `0.0.0` entry.
- Comment on non-obvious invariants. Put broader rationale in docs. Never add comments
  just to satisfy a docstring-percentage advisory.

### Operators & Printed Messages

- Prefer compound assignment such as `+=` where supported and semantically equivalent.
- Write human-readable information, warnings and errors in complete sentences.
  Avoid stylistic colons and double-quote names, paths, identifiers and user values.
  Preserve concise labels, controls, progress indicators, tables, help headings,
  technical syntax, structured output, external diagnostics and CLI conventions
  except for the usage heading below.
- Use `[Usage]` instead of `Usage:` for usage messages.
- Handle singular vs. plural properly when displaying counts (e.g., "1 second" vs. "2
  seconds", "1 test suite" vs. "2 test suites").

## Markdown Style

Use proper capitalization and complete sentences in Markdown and chat. Preserve
concise, accessible replies, UI labels, technical examples and changelog entries.

### Direct Descriptions

- Describe what something is or does directly in ordinary explanations and feature
  descriptions. Avoid contrastive framing.
- Keep necessary safety restrictions clear and explicit.

### Headings

- Use Title Case and generally replace "and" with `&`. Preserve `# rproj`, official names,
  technical identifiers and version headings.
- For a short block, put a bold Title Case label on its own line followed by a blank
  line. Compact chat handoffs may use inline labels.
- Avoid repeating the first word of a heading or label at the start of the first
  paragraph or list item when rewording sounds natural.

### Punctuation

- Never use em-dashes (`—`), en-dashes (`–`), or hyphens (`-`, `--`) as grammatical
  punctuation. Use commas, periods, parentheses, or an ellipsis instead, or restructure
  the sentence. Hyphens are fine inside compound words (e.g., `well-known`) and in
  technical use (e.g., CLI flags, file names, minus signs).
- Use an ellipsis (`...`) instead of a colon (`:`) to introduce a list, code block, or
  quote (e.g., "Here are some complete examples...").
- Use a double arrow (`»`) in place of an inline colon (`: `), such as when attaching a
  subtitle to a heading (e.g., `### Heartbeat vs Cron » When to Use Each`).

### Lists

- Use a single arrow (`→`) to pair a term with its description (e.g.,
  ``- `feature` → New features.``).
- Use a single arrow after a bold label for labeled steps (e.g.,
  `1. **Check branch** → Verify you are on main.`).
- Write list items as full sentences that start with a capital letter and end with a
  period. Lists of literal values or examples (branch names, file names, etc.) are the
  exception and get no trailing period.

### Emphasis

- Wrap file names, paths, commands, branch names, and literal values in backticks.

### Wrapping

- Wrap Markdown prose at 90 columns at word boundaries. Use Prettier only when
  configured by the repository. Preserve long URLs, tables, code blocks and technical
  examples when wrapping would hurt readability.
- Chat replies are exempt from column-based wrapping. Do not insert hard line breaks
  within prose paragraphs; let the terminal or chat interface wrap them naturally.
  Preserve intentional breaks for paragraphs, lists, and code blocks.

## Ignore Patterns

In `.gitignore` files...

- Group patterns into sections, each starting with a `#` comment that names the section
  (e.g., `# Editor & environment`, `# Generated files`).
- Start a pattern with a slash when it only applies to the repo root (e.g., `/TODO.md`,
  `/build/`). Patterns without a leading slash match at any depth, so only leave it off
  for things that can genuinely appear anywhere (e.g., `.DS_Store`, `node_modules/`).
- End a pattern with a slash whenever it refers to a directory (e.g., `.vscode/`,
  `/.wt/`). Without the slash, the pattern also matches files with that name.
- Separate sections with a single blank line, and sort patterns alphabetically within each
  section where possible.

## Testing

Reuse coverage first. Add or update the smallest useful set of automated tests for
meaningful behavior, demonstrated regressions or important uncovered contracts.
Choose cases in proportion to risk. Documentation, formatting, mechanical, type-only
and already-covered changes need no automatic test additions. Never add redundant
matrices, fixtures, abstractions or production refactoring to meet a test quota.

1. Assert observable outputs and contracts at the appropriate layer. Avoid internal
   call counts, incidental bookkeeping and exact snapshots of implementation details.
   Do not test logic defined only in tests to inflate coverage.
2. Mock I/O boundaries such as storage and network access. Exercise the real decision
   logic. Separate it from I/O where that improves design and testability.
3. Include edge and failure cases for plausible risks.

Run focused checks for the changed behavior and its callers. Use integration or
manual checks where appropriate. Explain why extra automated tests are unnecessary
when that decision is not obvious. Verify native focus, clipboard delivery and
browser handoff in real windows.

Before a runtime PR is ready, run formatting, the ordinary test suite and Clippy.
Run live checks for affected paths. After a documentation-only correction, record
unchanged runtime and dependency identity instead of repeating successful local
gates. Capture summaries and failures. Release candidates also require the
[release checklist](releasing.md#maintainer-preparation).

### Intermediate Compiler Feedback

For quick Windows Desktop feedback between edits, use an installed supported
toolchain. Fetch once with network access and repeat after dependency changes
or a cache miss...

```powershell
cargo +1.100.1 fetch --locked
cargo +1.100.1 check --frozen -p rproj
```

Repeat only the second command while editing. It checks the default Desktop
graph, including core, offline with the existing lockfile. A check can miss
linker and code generation failures. Keep linked builds, tests, Clippy and
applicable real-window checks.

## Pull Requests & CI

### Commits & PR Text

Never co-author yourself. Start commit messages and PR titles with a capital letter.
Use sentence case, omit conventional commit prefixes and avoid colons.

Write about two short sentences in one paragraph explaining what changed and why.
Use inline Markdown and backticks for technical content. Skip headings, checklists,
boilerplate and routine test narration. Include useful verification and allow room
for required release evidence, review disclosures and compatibility or migration notes.

### Workflow Names

Name workflows with descriptive kebab-case filenames and readable display
names. For new or renamed jobs, match the kebab-case job ID and display
name, appending matrix values to the display name for matrix jobs. Coordinate
renames with required check updates.

The `Protect main` ruleset requires an up-to-date PR, resolved conversations
and passing results for `validate` and `pr-checks` from GitHub Actions. It blocks
force pushes and branch deletion, with no bypass actors. The approval count is
zero so the maintainer can merge their own PRs. When adding a required build,
include it in the [PR gate](architecture.md#4-verification) and check both routes.

GitHub requires full commit SHAs for actions. Verify each revision upstream and
keep the corresponding tag or branch in a comment beside the pin. CI uses
read-only access. Only the release finalization job requests write access.

### Review & Merge

- Fetch origin and inspect `git diff origin/main...HEAD` and
  `git log origin/main..HEAD`. Review every commit and the full diff against the PR
  base. Update the title and description to cover the final scope and verification.
- Monitor PR and post-merge CI continuously with `gh run watch` or poll every
  30 to 60 seconds. Read failure logs, investigate, fix and recheck until all
  applicable jobs pass. For missing checks, compare triggers, skipped jobs and
  actual names with branch protection. Never weaken or bypass protection.
- Before merging, retrieve every review body, inline comment and thread across all
  pages. Answer each actionable comment in its thread. Push valid fixes and cite
  the fixing SHA. Answer questions and explain disagreements technically. Resolve
  addressed threads. Handle late feedback on the merged PR and use a follow-up PR
  for fixes.
- Capture the reviewed head SHA whose checks passed. If it moves, review the changes
  and verify checks again before [merging](../AGENTS.md#delivery).

## Cleanup & Repository Health

Confirm `MERGED` with `gh pr view <pr> --json state,headRefOid`. Verify CI on
the actual merged `main` commit. Immediately afterwards, confirm the task
checkout is clean and each surviving local or remote branch for this task matches
the merged PR's recorded `headRefOid`. Investigate mismatches before deletion.
Remove only this task's worktree and branches. Never force worktree removal.
Force-delete a local squash-merged branch only after those checks.

On Windows, Git can drop a worktree registration while open CodeGraph files
prevent directory removal. Stop querying the task index and leave the checkout.
From the primary root, match the exact task path, branch and commit in
`git worktree list --porcelain`. Check `git -C $task status --short --branch`
with `$task` set to that path. Before removal, probe for open SQLite handles...

```powershell
& {
    $ErrorActionPreference = 'Stop'
    Get-ChildItem -LiteralPath (Join-Path $task '.codegraph') -Force -File `
        -Filter 'codegraph.db*' | ForEach-Object {
        [IO.File]::Open($_.FullName, 'Open', 'Read', 'None').Dispose()
    }
}
```

Stop on any error. For a sharing violation, let the project go idle. CodeGraph
1.6.7 defaults to [10 minutes for explicit project paths](https://github.com/colbymchenry/codegraph/blob/v1.6.7/src/mcp/tools.ts).
The host can change or disable this timeout.
Recheck identity, cleanliness and locks once. Report persistent locks without
stopping shared processes. The probe cannot prevent a new lock. After normal
`git worktree remove`, verify both the registration and directory are gone.
If either remains, stop and inspect before branch cleanup. Never delete an
uncertain directory.

1. Verify the primary checkout is on `main`.
2. Fetch and fast-forward `main` to `origin/main` when safe.
3. Check for unexpected staged, modified or untracked files.
4. Check for unpushed commits and leftover task branches.
5. Verify remaining worktrees belong to active tasks.

Preserve unrelated changes and other sessions. Report unexpected state.
