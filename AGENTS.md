# rproj Working Agreement

Start each task by reading these persistent rules and the [roadmap](docs/plan.md).
Verify Git and PR state. Follow linked rules at each step. Search the historical
[audit](docs/archive/release-audit.md) only for relevant evidence.

## Scope & Ownership

- Own authorized changes through implementation, review, PR, squash merge, main CI
  and cleanup. Stay with an open PR. If externally blocked, report the cause,
  attempted fixes and options. Get explicit owner permission to defer or switch.
- Consult relevant [architecture](docs/architecture.md) and UX sections, including
  the [Desktop design](docs/archive/desktop-transition.md#design) where applicable.
  Desktop is primary. GPUI passed the required gate for broad GUI work. Preserve
  direct commands permanently, shared `rproj-core` behavior and external tools.
  Tauri and embedded linting, formatting and parsing remain dropped. Never restore
  or plan model import.
- Use the computer-use skill, goals and separate tasks only on explicit owner request.
  Remote AI reviews are optional unless explicitly required. Never request, retry
  or configure them or activate external agents (even by mention) without permission.
  Stop and notify the owner if unexpected automated commits appear.

## Repository Privacy

- Treat all repo content as public, including examples, comments, commits and PRs.
  Never identify the owner, home, employer or infrastructure. Use placeholders for
  names, logins, IPs, hosts, SSH aliases, deployments, networks, local paths, device or
  container IDs and certificate serials. Check before committing. Ask if unsure.
- Never copy `.env` automatically. Get explicit permission to copy secrets.
  Never commit credentials. Treat committed identifiers or sensitive values as
  leaks. Stop and alert the owner immediately without repeating the value. The owner
  directs containment, history repair and secret rotation. Copies persist. Never
  rewrite history or force push without explicit permission.

## Worktrees & Branches

- From the primary root on `main`, the [setup helper](docs/contributing.md#task-setup)
  runs the checks below, fetches origin, creates the worktree and sets up CodeGraph.
  Run `python -B scripts/start.py <task-name>` or follow the manual steps below.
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
  Edit manually with `apply_patch`. If a file changed, reread it, preserve concurrent
  edits and retry. Never bypass safeguards with redirects or ad hoc writers. Project
  formatters and generators are allowed. Script only large mechanical edits across
  many files. Tell the owner first and show the diff afterward.
- Fix shared problems at the source. Use existing configuration, tool discovery,
  CLI options and documented defaults. Report missing required values clearly.
  Never silently substitute them. Never hardcode credentials, environment-specific
  values or paths specific to a user or machine. Stop if typing a local username or
  path. Use standard system or relative paths, environment variables or shims.
  Support documented prerequisites, user settings and CI without personal shell
  setup or sibling repos. Declare dependencies and document external tools.
- Handle crashes, interruptions, restarts and session boundaries. Persist required
  state and restore it on startup. Invalidate stale caches on configuration or mode
  changes. When clearing state, remove related persisted data too. Keep temporary
  state in memory and sensitive data out of routine storage. Obtain consent before
  saving unsaved changes.
- After difficult fixes, remove exploratory code, debug artifacts and redundant
  changes. Verify after each removal.
- Run relevant [checks](docs/contributing.md#testing). Protect fragile contracts
  with focused regressions. Verify native behavior in real windows. Never weaken CI
  or coverage thresholds. Ignored tests and missing prerequisites never count as
  passes. Never provision machine-wide apps or replace user data to finish an audit.

## Code Review Rules

- For meaningful runtime, CI or release changes, follow
  [CodeRabbit and fallback rules](docs/releasing.md#local-review) during development
  and before opening the PR. Read the verdict even on exit code zero. Incomplete
  reviews never pass. Inspect small documentation-only corrections directly unless
  they change a technical guarantee.
- Apply relevant [CodeRabbit path rules](.coderabbit.yaml) to local Codex reviews.
  Prioritize correctness, data loss, Windows compatibility, release integrity and
  missing regression coverage. Reviewers report findings only. Never nest reviews.

## Delivery

1. Follow [PR & CI rules](docs/contributing.md#pull-requests--ci). Commit logical
   parts, push the branch, open a PR to `main` and monitor CI to completion.
2. Review every commit and the aggregate diff against freshly fetched `origin/main`.
   Retrieve all feedback, address it in each thread and verify the reviewed head.
3. As soon as mandatory reviews, feedback, CI and branch requirements are satisfied,
   run `gh pr merge <pr> --squash --match-head-commit <sha>`. Recheck any changed head.
   Never push to `main`, bypass protection or wait for optional reviews or extra approval.
4. Confirm `MERGED`, verify CI on the merge commit and immediately run
   [cleanup and health checks](docs/contributing.md#cleanup--repository-health).

## Releases

- Verify every versioned dependency with its registry or upstream before updating
  references. Confirm publication and availability through the intended channel
  before updating consumers, templates, tool manifests or installation examples.
- Before release work, read the [guide](docs/releasing.md#maintainer-preparation)
  and follow it through release verification. Version runtime changes at candidate
  preparation. Docs, tests and refactors need no routine bump.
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
