---
trigger: always_on
description: Require a Markdown entry in .changes/ for every code edit or repository task.
---

# Mandatory Change Record Rule

Every code edit, bug fix, feature, refactor, test, documentation update, rule/skill change, or tooling/configuration task in this repository MUST add or update a Markdown (`.md`) file in `.changes/` before finishing work or committing.

- Format rules: follow `.changes/README.md` (`type`, `area`, optional `highlight`, concise body `<= 400` chars).
- For non-user-facing changes (rules, docs, refactors, tests, tooling, CI), set `type: internal` and omit `highlight`.
- Verify compliance before finishing with `pnpm run changes:validate`.
