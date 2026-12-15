# StreamVault Git Commit & Branch Workflow

All repository rules live in [AGENTS.md](../../AGENTS.md). Every commit and branch follows this guide and is verified by `tools/git/validate-commit-msg.mjs` (`pnpm run commit:validate`).

## 1. Commit Message Standard (Conventional Commits)

```text
<type>(<scope>): <imperative lowercase summary>

- Concise bullet explaining the motivation and behavioral change.
- Verification run and `.changes/` entry added.
```

### Allowed Types

| Type | Purpose |
| --- | --- |
| `feat` | New user-facing capability or IPC/UI feature |
| `fix` | Bug fix (runtime, UI, security, CI, or regression) |
| `docs` | Documentation, architecture specs, skills, or README updates |
| `refactor` | Code restructuring with no behavioral change |
| `perf` | Latency, memory, SQLite query, or bundle optimization |
| `test` | Unit, integration, or Playwright E2E tests |
| `build` | Dependencies, Tauri/Cargo packaging, MSI/NSIS, or tooling |
| `ci` | GitHub Actions workflows or automated release scripts |
| `chore` | Governance rules, `.changes/` release prep, or maintenance |
| `style` | Formatting/whitespace changes with no semantic impact |
| `revert` | Reverts a previous commit |

### Recommended Scopes

- Rust crates: `sv-core`, `sv-db`, `sv-parsers`, `sv-portals`, `sv-mpv`, `sv-media`, `sv-remote`
- App & UI slices: `player`, `live`, `vod`, `series`, `epg`, `dvr`, `downloads`, `sources`, `collections`, `settings`, `shell`, `ui`, `ipc`, `i18n`, `e2e`
- Governance & release: `rules`, `skills`, `changes`, `release`, `updater`, `ci`, `deps`, `repo`, `workspace`

### Rules

1. Header format: `<type>(<scope>): <subject>` (or `<type>: <subject>`), max `100` chars (aim `<= 72`), imperative mood, no trailing `.`.
2. Separate header and body with a blank line; explain *what* changed and *why*, not line-by-line diffs.
3. **Atomic commits:** Keep each bug fix, feature, or release bump in its own focused commit so `git revert` and `git bisect` stay clean.
4. **Never leak secrets:** No real credentials, tokens, private keys, or provider URLs in commit messages.
5. **Pair with `.changes/`:** Every non-release-prep code or doc commit must include a `.changes/*.md` entry (`pnpm run changes:validate`).

## 2. Branch Model (`main` + `develop` + Topic Branches)

| Branch Pattern | Role | Merge Target |
| --- | --- | --- |
| `main` | Stable, tagged production releases (`vX.Y.Z`) | Tagged by CI / Release PR |
| `develop` | Daily integration branch; must always pass CI | `main` (via `release/next` or PR) |
| `feat/<slug>` | New feature work | `develop` |
| `fix/<slug>` | Bug fixes for upcoming release | `develop` |
| `hotfix/<slug>` | Urgent production patch from `main` | `main` and `develop` |
| `chore/<slug>` | Governance, tooling, rules, dependency maintenance | `develop` |
| `docs/<slug>` | Documentation and guides | `develop` |
| `test/<slug>` | Dedicated test suites and fixtures | `develop` |
| `ci/<slug>` | GitHub Actions and build automation | `develop` |
| `release/next` | Auto-generated rolling Release PR bundling `.changes/` | `main` |

### Standard Development Lifecycle

1. Branch from `develop`: `git checkout develop && git checkout -b feat/<short-slug>` (or `fix/<short-slug>`).
2. Implement with focused commits (`pnpm run commit:validate` + `pnpm run changes:validate`).
3. Merge into `develop` (via PR or `--no-ff` integration) after CI passes.
4. When ready to release, integrate `develop` into `main` so the Release PR workflow (`release/next`) bumps versions cleanly, or merge the Release PR on GitHub to cut `vX.Y.Z` and publish Windows installers.
