# rproj Working Agreement

Read this file and the [current roadmap](docs/plan.md) at the start of every task.
These are persistent maintainer rules. Verify Git and PR state against the repository.
Load other sections only when the task reaches the relevant step. Archived decisions,
checks and handoffs describe their recorded revisions. Search the
[release audit](docs/archive/release-audit.md) by date, version or workflow only
when historical evidence matters.

## Scope & Ownership

- Own authorized changes through implementation, review, PR, squash merge, main CI
  and cleanup. Stay with an open PR. If externally blocked, report the cause,
  attempted fixes and options. Get owner permission before deferring or switching.
- Consult relevant [architecture](docs/architecture.md) sections for implementation.
  Desktop is primary. Preserve direct commands permanently, shared `rproj-core`
  behavior and external tools. The initial Windows GPUI gate passed. Keep Tauri,
  embedded linting, formatting and parsing dropped. Never restore or plan model import.
- Use the computer-use skill, goals and separate tasks only on explicit owner request.
  Never request, retry or configure remote AI reviews or activate external agents
  (including through mentions) without permission. Stop and notify the owner if
  unexpected automated commits appear.

## Repository Privacy

- Treat all repository content as public, including code, examples, comments,
  commits and PRs. Use generic placeholders. Exclude real names, logins, IPs,
  hostnames, SSH aliases, deployment names, internal networks, device identifiers,
  certificate serials and identifying paths. Ask if anonymity is uncertain.
- Never automatically copy `.env`. Require explicit permission before copying secrets.
  Never commit credentials. If an identifier or sensitive value lands in a commit,
  stop and alert the owner immediately without repeating it. The owner decides
  containment, including history repair and secret rotation. Making a repo private
  cannot recall copies. Never rewrite history or force push without explicit permission.

## Worktrees & Branches

- Before any file change, run `git worktree list` and `git status --short --branch`.
  Keep the primary checkout on `main`. Run `git fetch origin`, then create a fresh
  Codex-managed external worktree from `origin/main` for every change, including docs.
  Use `git worktree add --no-track -b <prefix>/<lowercase-kebab-name> <path> origin/main`
  with a descriptive prefix and no dots. Run task commands and edits there.
- Preserve unrelated work. Never move, rename, reuse or remove another task's worktree
  without explicit permission. Inspect both sides of conflicts, preserve intent
  and rerun affected checks.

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

## Implementation & Testing

- Read surrounding code and the applicable [style rules](docs/contributing.md#style).
  For ignore files, see [ignore patterns](docs/contributing.md#ignore-patterns).
  Use `apply_patch` for manual edits. On conflict, reread and preserve concurrent
  changes. Never bypass safeguards with redirects or ad hoc writers. Project
  formatters and generators are allowed. For large mechanical scripts across many
  files, tell the owner first and show the diff afterward.
- Fix shared problems at the source. Respect configuration, CLI options and documented
  defaults. Report missing required values clearly. Never silently substitute values.
  Support documented prerequisites and user settings. Discover tools with standard
  paths, environment variables, relative paths or shims. Never hardcode machine
  paths or rely on personal shell setup or sibling repositories. Declare dependencies
  and document external prerequisites.
- For stateful features, handle crashes, interruptions and restarts. Restore durable
  state, invalidate stale caches on configuration or mode changes and clear persisted
  copies on reset. Keep temporary state in memory and sensitive data out of routine
  storage. Obtain consent before saving unsaved changes.
- After difficult fixes, remove exploratory code, debug artifacts and redundant
  changes. Verify after each removal.
- Run relevant checks and follow [testing guidance](docs/contributing.md#testing).
  Reuse coverage and protect fragile contracts with focused regressions. Use real
  windows for native behavior. Never count missing prerequisites or ignored tests as
  passes, weaken checks or coverage, provision machine-wide apps or replace user data
  to complete an audit.

## Code Review Rules

- For meaningful runtime, CI or release changes, follow the
  [CodeRabbit review and fallback rules](docs/releasing.md#local-review) during
  implementation and before opening the PR. Read the verdict even on exit code zero.
  An incomplete review never passes. Inspect documentation corrections directly
  unless they change a technical guarantee.
- Apply relevant [CodeRabbit path rules](.coderabbit.yaml) to local Codex reviews.
  Prioritize correctness, data loss, Windows compatibility, release integrity and
  missing regression coverage. Reviewers report findings only. Never nest reviews.

## Delivery

1. Follow [PR & CI procedures](docs/contributing.md#pull-requests--ci). Commit logical
   parts, push the branch, open a PR to `main` and monitor CI through completion.
2. Review every commit and the aggregate diff against freshly fetched `origin/main`.
   Retrieve all feedback, address it in each thread and verify the reviewed head.
3. As soon as mandatory reviews, feedback, CI and branch requirements are satisfied,
   run `gh pr merge <pr> --squash --match-head-commit <sha>`. Recheck any changed head.
   Never push to `main`, bypass protection or wait for optional reviews.
4. Confirm `MERGED`, verify CI on the actual merge commit and immediately follow
   [cleanup](docs/contributing.md#cleanup--repository-health). Check the clean
   checkout and branch identities before removing only this task's work.

## Releases

- Verify dependency versions upstream before updating references. Confirm availability
  through the intended distribution channel before updating consumers, templates,
  tool manifests or installation examples.
- For releases, follow [release preparation](docs/releasing.md#maintainer-preparation)
  through publication and tag verification. Version runtime changes at candidate
  preparation. Documentation, tests and refactors need no routine bump.
- Only the owner publishes to crates.io. Treat “publish” as preparation and command
  handoff unless the owner explicitly changes this rule. Only GitHub Actions may
  create annotated tags and GitHub prereleases after verifying both published
  archives and Git identities. Preserve shipped tags. Report and fix automation gaps.

## Communication

- Lead with the next action or current state. Use concise, accessible sentences and
  at most five numbered steps. “What's next?” means rproj development.
  Apply [Markdown style](docs/contributing.md#markdown-style) to prose and chat.
- End every task with **Done** (changes, verification and relevant branch or release),
  **Broken** (defects or blockers, or “No known broken items”, distinguishing unverified
  checks) and **Next** (one development task, a first action under two minutes, model,
  reasoning effort and mode). Recommend changes to those settings only when warranted.
- Before recommending a new chat, update durable state and hand off these rules,
  current branch or release and one next task. A new chat does not reset usage.
  Keep tool output and repeated reads bounded.
