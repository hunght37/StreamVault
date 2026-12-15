## Summary
<!-- Describe what changed and reference the GitHub Issue (e.g. Closes #12) -->

## Linked `.changes/` Entry
<!-- Confirm the Markdown record added/updated under `.changes/` -->
- `.changes/...md`

## Checklist (`AGENTS.md` & `docs/development/git-workflow.md`)
- [ ] Branch created from `develop` using `<type>/<kebab-slug>` naming (or `release/*` / `hotfix/*`)
- [ ] Commits follow Conventional Commits (`pnpm run commit:validate`)
- [ ] Change entry added under `.changes/` (`pnpm run changes:validate`)
- [ ] Modals/overlays over `NativeHwnd` acquire `mpv_set_hidden` via `DialogShell` / `usePlayerStore`
- [ ] Both `en.json` and `vi.json` updated cleanly (`pnpm run i18n:validate`)
- [ ] `pnpm run agents:validate`, `pnpm run skills:validate`, `pnpm run typecheck`, `pnpm test`, and `cargo test --workspace` pass
- [ ] No real credentials, tokens, or provider URLs included
