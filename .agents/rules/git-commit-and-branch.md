---
trigger: always_on
description: Enforce Conventional Commits and Main/Develop/Topic branching rules across StreamVault.
---

# Git Commit & Branch Rules

Every commit and branch in StreamVault MUST follow [docs/development/git-workflow.md](../../docs/development/git-workflow.md):

1. **Conventional Commits:** `<type>(<scope>): <imperative subject>` (`feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`), lowercase scope, subject `<= 100` chars without a trailing period, plus structured bullets in the body for non-trivial changes.
2. **Atomic Scope:** Never mix unrelated bug fixes, features, or version bumps into one commit; split commits by module or single fix/feature and pair each change with a `.changes/*.md` entry.
3. **Branch Layout:**
   - `main`: stable released baseline (`vX.Y.Z` tags, Release PR merges only).
   - `develop`: daily integration branch receiving merged topic branches.
   - Topic branches: `<type>/<kebab-slug>` (`feat/*`, `fix/*`, `chore/*`, `docs/*`, `test/*`, `refactor/*`, `ci/*`, `hotfix/*`).
   - Release PR branches: `release/next` or `release/vX.Y.Z`.
4. **Verify:** Run `pnpm run commit:validate` and `pnpm run changes:validate` before pushing.
