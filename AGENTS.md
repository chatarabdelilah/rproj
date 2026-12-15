# rproj Working Agreement

Read this file at the start of every task. These are persistent maintainer rules,
not just context from an earlier chat.

## Development Workflow

The agent owns the full workflow for authorized changes.

1. Inspect worktrees, fetch origin and create an isolated task worktree.
2. Implement, test and review locally.
3. Commit, push, open a PR to main and address feedback.
4. Verify the reviewed head and squash merge.
5. Verify merged main CI, clean up and check repository health.

## Worktrees And Branches

- Before any file change, run `git worktree list` and check checkout status.
  Keep the primary checkout on main. Give every task that changes files its
  own Codex-managed external worktree, including documentation edits. Run
  task commands and edits there. Never move, rename, reuse or remove another
  task's worktree without explicit permission.
- Run `git fetch origin` before branching. Use freshly fetched `origin/main`
  to keep unpushed local commits out of PRs. For example, use
  `git worktree add --no-track -b docs/update-guide <path> origin/main`.
  Use `<prefix>/<lowercase-kebab-case-name>` with a descriptive prefix such
  as feature, bugfix, hotfix, chore, docs, refactor or test. Avoid dots.
- Never automatically copy `.env`. Prefer existing configuration and obtain
  explicit permission before copying secrets.
- Inspect both sides of conflicts, preserve intentional changes and resolve
  according to intended behavior. Never blindly take one side. Rerun affected checks.

## Implementation And Local Review

- For meaningful runtime, CI, or release changes, run CodeRabbit locally with
  `cr review --agent --uncommitted` while iterating and
  `cr review --agent --base main` before opening the PR. If CodeRabbit reports
  a rate limit or exhausted quota, use `codex review --uncommitted` or
  `codex review --base main` for the same scope immediately. Record the
  fallback and findings in the PR. An incomplete review never counts as a pass.
  Read the verdict even on exit code 0. If the Windows reviewer cannot start
  Git, follow the [direct diff procedure](docs/releasing.md#local-review).
  Inspect small documentation-only corrections directly.
- Fix shared problems at the source using existing configuration and tool
  discovery. Report missing required values clearly and preserve intentional,
  documented defaults. Remove temporary probes and abandoned edits after
  debugging, then rerun the check that proved the fix.
## Pull Requests And CI

- Name workflows with descriptive kebab-case filenames and readable display
  names. For new or renamed jobs, match the kebab-case job ID and display
  name, appending matrix values to the display name for matrix jobs. Coordinate
  renames with required check updates.
- Monitor PR and post-merge CI continuously using native watchers such as
  `gh run watch` or polling every 30–60 seconds. Read failure logs, investigate,
  fix and recheck until all applicable jobs pass. For missing checks inspect
  triggers, skipped jobs and actual job names against branch protection.
  Never bypass or weaken protection.
- Remote AI reviews are optional unless explicitly required. Never request,
  retry or configure them without permission. Never activate external coding
  agents (including through mentions) without permission. Stop and notify the
  owner if unexpected automated commits appear.
- Before merging, retrieve all review bodies, inline comments and threads,
  following pagination to completion. Answer each actionable comment in its
  thread. Push valid fixes and cite the fixing SHA, answer questions and
  explain disagreements technically. Resolve addressed threads. Handle late
  feedback on the merged PR and use a follow-up PR for fixes.

- Review the aggregate diff against the PR base. Make the title and description
  cover the whole change, and update them when scope or verification changes.
- Capture the reviewed head SHA whose checks passed. If it moves, review the
  changes and verify checks again. As soon as mandatory reviews, feedback,
  checks and branch requirements are satisfied, squash merge into main with
  `gh pr merge <pr> --squash --match-head-commit <sha>`. Never push directly
  to main. Do not wait for optional reviews or additional approval.
- Stay with the PR through completion. If genuinely blocked externally,
  report the cause, attempted fixes and options. Obtain explicit owner
  permission before deferring an open PR or moving to another task.

## Cleanup And Repository Health

Confirm `MERGED` with `gh pr view <pr> --json state,headRefOid`. Verify CI on
the actual merged main commit. Immediately afterwards, confirm the task
checkout is clean and every remaining local and remote task branch matches
the merged PR's recorded `headRefOid`. Investigate mismatches before deletion.
Remove only this task's worktree and branches. Never force worktree removal.
Force-delete a local squash-merged branch only after those checks.

1. Verify the primary checkout is on main.
2. Fetch and fast-forward main to origin/main when safe.
3. Check for unexpected staged, modified or untracked files.
4. Check for unpushed commits and leftover task branches.
5. Verify remaining worktrees belong to active tasks.

Preserve unrelated changes and other sessions. Report unexpected state.

## Releases

Read [the release guide](docs/releasing.md) before release work. Test, docs
and refactor PRs need no routine version bump. Version unreleased runtime
changes when preparing their release candidate.

1. Align Cargo.toml versions and Cargo.lock, update the changelog and current
   release documentation. Title the PR `Prepare release X.Y.Z` including any
   prerelease suffix. Keep the description concise with verification evidence.
2. Before merging, verify semantic version progression including alpha versions,
   manifest and lockfile consistency, matching changelog and docs, successful
   package validation and publication dry run, passing CI and completed local review.
3. Merge and verify main. Give the owner `cargo publish --locked`. Only the
   owner runs it. Treat "publish" as preparation and command handoff unless
   the owner explicitly changes this rule.
4. Confirm crates.io publication and verify the published archive's Git identity.
5. Require GitHub Actions to verify publication and archive identity before
   creating an annotated tag at that commit and a matching GitHub alpha
   prerelease. Use the exact Cargo version without a leading v for future tags.
   Preserve existing v-prefixed tags. Never move shipped tags. If automation
   is missing or fails, report the gap and fix the workflow before proceeding.
   Do not create tags or releases manually.

Verify all versioned dependencies through the relevant registry or upstream
source before updating references. Before updating downstream consumers,
templates, tool manifests or installation examples, verify publication and
availability through the intended distribution channel.

## Style And Documentation

- Read surrounding code first. Follow established naming, error handling,
  module structure, tests and abstractions unless a technical reason warrants
  a change. Use Rust snake_case files, kebab-case crate directories and
  documentation filenames, preserving standard names and local conventions.
  Avoid unrelated renames.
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

## Code Review Rules

Apply the relevant path instructions in `.coderabbit.yaml` to local Codex
reviews too. Prioritize correctness, data loss, Windows compatibility, release
integrity and missing regression coverage. Reviewers report findings only.
Do not invoke another review from inside a review.

## Scope And Continuity

- Use the computer-use skill only when the repository owner explicitly asks for it.
- Read `docs/plan.md` and `docs/archive/release-audit.md` for current priorities and
  evidence. Consult architecture/UX sections relevant to the change, not every
  document in full. Verify Git/PR state rather than trusting an old chat summary.
- Follow the approved desktop transition in `docs/archive/desktop-transition.md`.
  Desktop is the primary interactive interface. Preserve direct commands
  permanently and put reusable behavior in rproj-core in this repository. Keep
  external Rojo, Selene, StyLua, luau-lsp, Rokit, Wally, Git, Lute, and test-runner
  boundaries. GPUI must pass its feasibility gate before broad GUI work.
- Tauri, embedded lint/format/parser migrations, and model-to-template import remain
  dropped. The owner permanently retired the model-import experiment on September
  9, 2026; its branch was deleted. Do not restore or plan it as future work.
- Keep comments for non-obvious invariants. Put broader rationale in docs;
  do not add comments just to satisfy a docstring-percentage advisory.
- Use placeholders for private machine details in fixtures, logs, screenshots,
  docs, and PRs. If a sensitive value lands in a commit, stop and alert the
  owner without repeating the value so they can decide how to contain it.
- Test decisions directly when practical and isolate external I/O with fixtures
  or mocks at the boundary. Add focused regression coverage for fragile
  contracts and use real-window acceptance for native behavior such as focus,
  clipboard delivery, and browser handoff.
- Missing prerequisites and ignored tests are not passes. Do not provision
  machine-wide applications or replace user data merely to complete an audit.
- When `.codegraph/` exists, use CodeGraph before searching unfamiliar code.
  Fall back to focused source reads if its results are missing or stale.
- For routine CodeGraph lookups, name the crate/file and specific symbols and
  start with `maxFiles: 2` to `4` (`--max-files` in the CLI). Avoid broad names
  such as `run` alone; expand only when the returned call path requires it.

## Communication

- Lead with the next action or current state. Keep explanations concise,
  practical, and accessible; use at most five numbered steps when needed.
- "What's next?" means rproj development, not instructions to develop a Roblox
  game. Own authorized work end to end instead of asking the owner to repeat it.
- Recommend model/reasoning/mode changes only when the next task warrants them.
  Do not enable goals or create separate tasks without an explicit request.
- End every task with a concise handoff labeled **Done**, **Broken**, and
  **Next**, even when continuing in the same chat. Done names completed changes
  and verification, plus the current branch/release when relevant. Broken names
  unresolved defects or blockers; say "No known broken items" when none are
  confirmed and distinguish unverified checks from defects. Next names one
  concrete development task and its first action doable in under two minutes.
  Include the recommended model, reasoning effort and mode for that next task.
- Before recommending a new chat, update the durable state and provide a short
  handoff naming these rules, current branch/release, and one next task. A new
  chat is not a usage reset; keep tool output and repeated reads bounded.
