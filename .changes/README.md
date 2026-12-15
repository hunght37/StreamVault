# Change Records & Release Notes (`.changes/`)

**Mandatory Rule:** Every code edit, bug fix, feature, refactor, test, tooling update, rule/skill change, documentation edit, or other repository task MUST add (or update) one short Markdown file here named `<area>-<short-slug>.md`, e.g. `.changes/playback-up-next-rail.md`.

```markdown
---
type: feature
area: playback
highlight: Up Next rail
---

Series now show an Up Next rail beside the player on wide windows.
```

For internal or non-user-facing work (rules, skills, docs, refactors, tests, CI, tooling), set `type: internal` and omit `highlight`:

```markdown
---
type: internal
area: rules
---

Requires every code edit or repository task to record a Markdown entry under `.changes/`.
```

## Fields

- `type` (required): `breaking`, `feature`, `fix`, `perf`, or `internal`
- `area` (required): lowercase slug (`playback`, `sources`, `epg`, `downloads`, `dvr`, `ui`, `build`, `rules`, `docs`, `tests`, `core`, `db`)
- `highlight` (optional): short headline (<= 60 chars); not allowed on `type: internal`

## Body

1 to 3 concise sentences in present tense describing the change (<= 400 chars). Do not include real credentials, URLs, or provider names. Validate entries and working-tree coverage with `pnpm run changes:validate`.
