# StreamVault Agent Development Workflow

Common repository-wide rules live in [AGENTS.md](../../AGENTS.md). Use [the context map](../maintenance/agent-context-map.md) to locate the skill and contract for your task and [the git workflow](git-workflow.md) for commit and branch conventions.

## TDD and Verification Loop

1. Write failing unit or integration tests first and confirm they fail for the expected reason.
2. Implement the minimal clean change inside the assigned crate or frontend slice.
3. Run targeted checks (`cargo test -p <crate> --manifest-path src-tauri/Cargo.toml`, `pnpm test`, or Node test runners).
4. Create or update a Markdown entry in `.changes/` following [the change record format](../../.changes/README.md) (`type: internal` for non-user-facing changes).
5. Before completion, run all applicable validators:
   - `pnpm run agents:validate`
   - `pnpm run skills:validate`
   - `pnpm run changes:validate`
   - `pnpm run commit:validate`
   - `pnpm run mpv:verify`

## Guidance and Skill Maintenance

- `AGENTS.md` is capped at 200 lines / 16 KiB and must not contain `@` imports.
- `CLAUDE.md` is capped at 30 lines / 2 KiB and must contain one standalone `@AGENTS.md` import.
- Each skill under `.agents/skills/<name>/SKILL.md` must stay at or below 500 words, declare frontmatter `name` matching its directory, and start `description` with `"Use when"` on a single line.
- Every `.claude/skills/<name>` directory junction must resolve via canonical `realpath` to `.agents/skills/<name>`.
- On Windows, create directory junctions without admin privileges using `cmd /c mklink /J .claude\skills\<name> .agents\skills\<name>`.

## Plans, Changes, and Synthetic Fixtures

- Store finalized plans in `.plans/`, and record every code edit or repository task as a Markdown file in `.changes/` following [the change record format](../../.changes/README.md).
- Keep all test fixtures and documentation free of real provider URLs or credentials; use local mock servers or RFC reserved test hosts.
