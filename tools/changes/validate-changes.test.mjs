import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import {
    parseGitStatusPorcelainZ,
    validateChanges,
} from './validate-changes.mjs';

async function withTempChangesRepo(fn) {
    const dir = await mkdtemp(join(tmpdir(), 'streamvault-changes-test-'));
    try {
        await mkdir(join(dir, '.changes'), { recursive: true });
        await writeFile(join(dir, '.changes/README.md'), '# Change Records\n');
        await fn(dir);
    } finally {
        await rm(dir, { recursive: true, force: true });
    }
}

test('validateChanges passes for valid feature and internal markdown records', async () => {
    await withTempChangesRepo(async (dir) => {
        await writeFile(
            join(dir, '.changes/ui-add-button.md'),
            '---\ntype: feature\narea: ui\nhighlight: Add header button\n---\n\nAdds a quick action button to the workspace header.\n'
        );
        await writeFile(
            join(dir, '.changes/rules-change-log.md'),
            '---\ntype: internal\narea: rules\n---\n\nRequires a change log entry in .changes/ for every edit.\n'
        );

        const result = await validateChanges({
            rootDir: dir,
            changedFiles: ['src/App.tsx', '.changes/rules-change-log.md'],
        });
        assert.deepEqual(result.diagnostics, []);
        assert.equal(result.checkedFiles, 2);
    });
});

test('validateChanges rejects edits outside .changes when no .changes/*.md record is touched', async () => {
    await withTempChangesRepo(async (dir) => {
        await writeFile(
            join(dir, '.changes/ui-existing.md'),
            '---\ntype: fix\narea: ui\n---\n\nFixes an existing dialog focus issue.\n'
        );

        const result = await validateChanges({
            rootDir: dir,
            changedFiles: ['src/App.tsx', '.changes/README.md'],
        });
        assert.ok(
            result.diagnostics.some((d) =>
                d.includes('must add or update a Markdown entry in .changes/')
            )
        );
    });
});

test('validateChanges validates frontmatter constraints, internal highlight rule, and body length', async () => {
    await withTempChangesRepo(async (dir) => {
        const longBody = 'a'.repeat(405);
        await writeFile(
            join(dir, '.changes/BadName.md'),
            `---\ntype: internal\narea: BadArea\nhighlight: Disallowed highlight\n---\n\n${longBody}\n`
        );

        const result = await validateChanges({
            rootDir: dir,
            schemaOnly: true,
        });
        assert.ok(result.diagnostics.some((d) => d.includes('lowercase')));
        assert.ok(
            result.diagnostics.some((d) => d.includes('highlight is not allowed'))
        );
        assert.ok(result.diagnostics.some((d) => d.includes('at most 400 chars')));
    });
});

test('parseGitStatusPorcelainZ parses modified, untracked, and renamed paths cleanly', () => {
    const raw =
        ' M src/App.tsx\0R  .changes/new-name.md\0.changes/old-name.md\0?? tests/e2e/sample.spec.ts\0';
    assert.deepEqual(parseGitStatusPorcelainZ(raw), [
        'src/App.tsx',
        '.changes/new-name.md',
        'tests/e2e/sample.spec.ts',
    ]);
});
