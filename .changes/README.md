# Release Notes (`.changes/`)

Every user-visible change adds one short Markdown file here named `<area>-<short-slug>.md`, e.g. `.changes/playback-up-next-rail.md`.

```markdown
---
type: feature
area: playback
highlight: Up Next rail
---

Series now show an Up Next rail beside the player on wide windows.
```

## Fields

- `type` (required): `breaking`, `feature`, `fix`, `perf`, or `internal`
- `area` (required): lowercase area slug (`playback`, `sources`, `epg`, `downloads`, `dvr`, `ui`, `build`)
- `highlight` (optional): short headline (<= 60 chars); not allowed on `type: internal`

## Body

1 to 3 sentences in present tense written for end users (<= 400 chars). Do not include real credentials, URLs, or provider names.
