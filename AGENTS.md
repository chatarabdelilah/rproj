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

## Worktrees & Branches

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

## Implementation & Local Review

- For meaningful runtime, CI, or release changes, run CodeRabbit locally with
  `cr review --agent --uncommitted` while iterating and
  `cr review --agent --base main` before opening the PR. If CodeRabbit reports
  a rate limit or exhausted quota, use `codex review --uncommitted` or
  `codex review --base main` for the same scope immediately. Record the
  fallback and findings in the PR. An incomplete review never counts as a pass.
  Read the verdict even on exit code 0. If the Windows reviewer cannot start
  Git, follow the [direct diff procedure](docs/releasing.md#local-review).
  Inspect small documentation-only corrections directly.
- Fix shared problems at the source. Use existing configuration and tool discovery.
  Avoid machine-specific workarounds. Support documented prerequisites and legitimate
  user settings without relying on personal shell configuration or sibling repositories.
  Declare dependencies and document required external tools.
- Report missing required values clearly. Never silently substitute missing required
  configuration or hardcode credentials or environment-specific values. Respect project
  configuration, CLI options and intentional, documented defaults.

### Clean Up After Fixing Difficult Bugs (`‼️`)

When a difficult bug requires multiple exploratory attempts, always go back through all
changes after the fix is working and remove anything redundant. Keep only the minimal set
of changes needed for the fix, and verify after each removal that things still work.
Exploratory scaffolding, abandoned approaches, and debug artifacts must **not** be left in
the codebase.

### No Hardcoded Paths (`‼️`)

Absolutely **never** hardcode user-specific or machine-specific paths. Here are some
examples of what to avoid...

- Home directories (`/home/username`, `/Users/username`)
- Tool storage paths (`~/.rokit/tool-storage/username/toolname/version/binary`)
- Any absolute path that only exists on one specific machine

Instead, always use one of the following...

- Use environment variables (e.g., `process.env.HOME`).
- Use relative paths.
- Use tool shims that resolve paths dynamically (e.g., just `lune` instead of the full
  path).
- Use standard system paths that exist on all machines.

Code must work on any machine, including CI environments. If you find yourself typing a
username or a path from your local machine, stop immediately.

## Editing Files

Use `apply_patch` for manual edits. If the file changed, reread it, preserve concurrent
edits and retry. Never bypass safeguards with shell redirects, `sed -i`, `awk`, Perl,
ad hoc Python or Node scripts, `Set-Content`, `Out-File` or `Add-Content`.

**Exceptions**

Running a project's own formatter or code generator (e.g., `prettier --write`,
`terraform fmt`, `styluau`) through the shell is fine, since those are the normal way the
project rewrites files. For a large mechanical change across many files, such as renaming
something everywhere, a script is acceptable if you tell the user first and show them the
resulting diff afterward.

## Commits

- Always break commits down into logical parts.
- Do not co-author yourself in commits.
- Use sentence case for commit messages (start with a capital letter).
- Do **not** use conventional commit prefixes like `test:`, `chore:`, `feat:`, `fix:`,
  etc.
- Avoid putting colons `:` in commit messages.

## Pull Requests & CI

Follow the same naming conventions of commit messages for PR titles.

Write about two short sentences in one paragraph explaining what changed and why.
Use inline Markdown and backticks for technical content. Skip headings, checklists,
boilerplate and routine test narration. Include useful verification and allow room
for required release evidence, review disclosures and compatibility or migration notes.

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
- Fetch origin and inspect `git diff origin/main...HEAD` and `git log origin/main..HEAD`
  for PRs targeting `main`. Review every commit.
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

## Cleanup & Repository Health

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

## Style & Documentation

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
  descriptions. Avoid contrastive framing such as "X, not Y" or "It is X. It is not Y".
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

### `.gitignore`

- Group patterns into sections, each starting with a `#` comment that names the section
  (e.g., `# Editor & environment`, `# Generated files`).
- Start a pattern with a slash when it only applies to the repo root (e.g., `/TODO.md`,
  `/build/`). Patterns without a leading slash match at any depth, so only leave it off
  for things that can genuinely appear anywhere (e.g., `.DS_Store`, `node_modules/`).
- End a pattern with a slash whenever it refers to a directory (e.g., `.vscode/`,
  `/.wt/`). Without the slash, the pattern also matches files with that name.
- Separate sections with a single blank line, and sort patterns alphabetically within each
  section where possible.

## State Management & Persistence

Consider crashes, restarts, interrupted operations and session boundaries for each
stateful feature. Persist state needed after restart and restore it on startup.
Invalidate stale caches after configuration or mode changes. When clearing state,
remove related persisted data too. Keep temporary state in memory. Exclude sensitive
data from routine persistence and obtain consent before saving unsaved changes.

## Testing

Keep testing proportional to the change. Add or update automated tests when they cover
meaningful behavior, a demonstrated bug regression, or an important contract not already
adequately covered. Reuse existing coverage first and choose the smallest useful set of
cases based on actual risk. A PR does not need new tests merely to exist.

Documentation, formatting, mechanical, type-only, and already-covered changes do not
automatically need new tests. Do not add redundant case matrices, tests of logic defined
only in tests, or exact snapshots of incidental implementation details merely to increase
coverage. Do not introduce fixtures, abstractions, or production refactoring only to
satisfy a test quota.

When tests are warranted...

1. **Assert observable behavior** → Test meaningful outputs and contracts at the
   appropriate layer, not internal call counts or incidental bookkeeping.
2. **Mock I/O boundaries** → Stub the filesystem, network, storage, or other external
   dependencies rather than the logic under test.
3. **Cover relevant risks** → Include edge cases and negative cases when they protect
   against plausible failures, without exhaustively multiplying low-value combinations.
4. **Keep the design focused** → Separate decision logic from I/O when it improves the
   implementation and makes meaningful tests practical, not merely to create test targets.

Run relevant existing checks and use focused integration or manual verification when
appropriate. Briefly explain why extra automated tests were unnecessary when that decision
is not obvious. Existing required CI checks and coverage thresholds still apply; do not
weaken them merely to make a change pass.

Keep focused regression coverage for fragile contracts. Use real-window acceptance
for native behavior such as focus, clipboard delivery and browser handoff.

## Code Review Rules

Apply the relevant path instructions in `.coderabbit.yaml` to local Codex
reviews too. Prioritize correctness, data loss, Windows compatibility, release
integrity and missing regression coverage. Reviewers report findings only.
Do not invoke another review from inside a review.

## Scope & Continuity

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
- Missing prerequisites and ignored tests are not passes. Do not provision
  machine-wide applications or replace user data merely to complete an audit.

## CodeGraph in Worktrees

- When `.codegraph/` exists, use CodeGraph before searching unfamiliar code.
  The tracked `.codegraph/.gitignore` creates this directory in fresh checkouts.
  Each worktree needs its own index. Never copy or share the primary database.
- Before the first lookup in each checkout, run `codegraph status --strict --json .`
  from its root. Plain `status` can exit successfully with no index. Verify
  `projectPath` matches the active checkout before changing the index.
- In a new task worktree with `initialized: false`, run `codegraph init --yes .`.
  For an existing index with pending file changes, run `codegraph sync .`.
  Repeat the strict check after either command.
- Pass the absolute checkout root as `projectPath` to `codegraph_explore` or run
  `codegraph explore` from that root. Name the crate/file and specific symbols.
  Start with `maxFiles: 2` to `4` (`--max-files` in the CLI).
- If the CLI is unavailable, the strict check still fails, the path differs or
  results are missing or stale, use focused source reads in the active checkout.

## Repository Privacy

### Keep Repos Anonymous (`‼️`)

Treat every repo as if it were already public, even if it's currently private. Repos can
be forked, made public later, or accidentally exposed, and their history keeps whatever
was ever committed. **Never** put anything that identifies the user or their
infrastructure into code, comments, examples, commit messages, PR descriptions,
documentation, or any other repo content. That includes...

- Real names and usernames (OS accounts, GitHub logins).
- Public IP addresses, especially home or office IPs.
- Personal hostnames, machine names, and SSH config aliases.
- Machine-specific paths (e.g., `/Users/<real-name>/...` or `C:\Users\<real-name>\...`).
- Real names of production deployments, such as WSL distros, Docker networks, or internal
  app codenames.
- Identifiers tied to a live host, such as MAC addresses, internal IP ranges, Docker
  bridge IDs, or certificate serials.

Use generic placeholders instead (e.g., `<user>`, `<host>`, `myhost`, `MyApp`, `1.2.3.4`,
`my-net`, `~/...`, `C:\Users\<user>\...`). When in doubt, ask yourself whether anything
would identify the user, their home, their employer, or a specific machine if the repo
went public tomorrow. If so, fix it before committing.

If a personal identifier does land in a commit, treat it as a leak. Tell the user right
away. Fixing it means rewriting history (e.g., with `git filter-repo --replace-text`),
force pushing, and rotating anything whose secrecy depended on it. Making the repo private
afterward doesn't undo the leak, since clones, forks, and caches keep the original.

If a sensitive value lands in a commit, stop and alert the owner without repeating
the value. The owner decides containment. Never rewrite history or force push
without explicit permission.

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
