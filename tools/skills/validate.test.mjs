import test from 'node:test';
import assert from 'node:assert/strict';
import {
    mkdtemp,
    mkdir,
    rm,
    symlink,
    writeFile,
} from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

import { validateAgentGuidance } from './validate-agent-guidance.mjs';
import {
    REQUIRED_SKILLS,
    validateRepositorySkills,
} from './validate-repository-skills.mjs';

async function withTempRepo(fn) {
    const dir = await mkdtemp(join(tmpdir(), 'streamvault-skills-test-'));
    try {
        await mkdir(join(dir, 'docs/maintenance'), { recursive: true });
        await mkdir(join(dir, '.agents/skills'), { recursive: true });
        await mkdir(join(dir, '.claude/skills'), { recursive: true });
        await writeFile(join(dir, 'package.json'), '{"name":"streamvault-test"}\n');
        await writeFile(
            join(dir, 'AGENTS.md'),
            '# Guidance\n\nSee [context map](docs/maintenance/agent-context-map.md#areas).\n'
        );
        await writeFile(join(dir, 'CLAUDE.md'), '@AGENTS.md\n');
        await writeFile(
            join(dir, 'docs/maintenance/agent-context-map.md'),
            '# Context Map\n\n## Areas\n\nAll set.\n'
        );
        await fn(dir);
    } finally {
        await rm(dir, { recursive: true, force: true });
    }
}

async function createValidSkills(rootDir) {
    for (const skill of REQUIRED_SKILLS) {
        const agentSkillDir = join(rootDir, '.agents/skills', skill);
        await mkdir(agentSkillDir, { recursive: true });
        await writeFile(
            join(agentSkillDir, 'SKILL.md'),
            `---\nname: ${skill}\ndescription: Use when working on ${skill} tasks in StreamVault.\n---\n\n# ${skill}\n\nCheck \`AGENTS.md\` and \`docs/maintenance/agent-context-map.md\`.\n`
        );
        const claudeLink = join(rootDir, '.claude/skills', skill);
        const target = resolve(rootDir, '.agents/skills', skill);
        await symlink(target, claudeLink, process.platform === 'win32' ? 'junction' : 'dir');
    }
}

test('validateAgentGuidance passes on valid AGENTS.md, CLAUDE.md, and context map', async () => {
    await withTempRepo(async (dir) => {
        const result = await validateAgentGuidance({ rootDir: dir });
        assert.deepEqual(result.diagnostics, []);
        assert.equal(result.checkedFiles, 3);
    });
});

test('validateAgentGuidance rejects oversized AGENTS.md, @ imports, Windows drive paths, and broken anchors', async () => {
    await withTempRepo(async (dir) => {
        const over200Lines = Array.from({ length: 205 }, (_, i) => `line ${i}`).join('\n');
        await writeFile(
            join(dir, 'AGENTS.md'),
            `${over200Lines}\n@CLAUDE.md\n[bad](C:\\temp\\foo.md)\n[missing](docs/maintenance/agent-context-map.md#nope)\n`
        );
        const result = await validateAgentGuidance({ rootDir: dir });
        assert.ok(result.diagnostics.some((d) => d.includes('at most 200 lines')));
        assert.ok(result.diagnostics.some((d) => d.includes('imports are not allowed')));
        assert.ok(result.diagnostics.some((d) => d.includes('Windows drive path')));
        assert.ok(result.diagnostics.some((d) => d.includes('missing anchor "nope"')));
    });
});

test('validateAgentGuidance enforces CLAUDE.md size and single @AGENTS.md import', async () => {
    await withTempRepo(async (dir) => {
        await writeFile(join(dir, 'CLAUDE.md'), '# Too many lines\nNo import here.\n');
        const result = await validateAgentGuidance({ rootDir: dir });
        assert.ok(result.diagnostics.some((d) => d.includes('CLAUDE.md: exactly one standalone @AGENTS.md import')));
    });
});

test('validateRepositorySkills passes when all required skills and junctions are valid', async () => {
    await withTempRepo(async (dir) => {
        await createValidSkills(dir);
        const result = await validateRepositorySkills({ rootDir: dir });
        assert.deepEqual(result.diagnostics, []);
        assert.equal(result.checkedSkills, REQUIRED_SKILLS.length);
    });
});

test('validateRepositorySkills rejects bad frontmatter, >500 words, missing repo paths, and broken claude links', async () => {
    await withTempRepo(async (dir) => {
        await createValidSkills(dir);
        const firstSkill = REQUIRED_SKILLS[0];
        const manyWords = Array.from({ length: 505 }, (_, i) => `word${i}`).join(' ');
        await writeFile(
            join(dir, '.agents/skills', firstSkill, 'SKILL.md'),
            `---\nname: wrong-name\ndescription: Wrong prefix\n---\n\nMissing \`src/does/not/exist.ts\`.\n\n${manyWords}\n`
        );
        const secondSkill = REQUIRED_SKILLS[1];
        await rm(join(dir, '.claude/skills', secondSkill), { recursive: true, force: true });
        await mkdir(join(dir, '.claude/skills', secondSkill), { recursive: true });

        const result = await validateRepositorySkills({ rootDir: dir });
        assert.ok(result.diagnostics.some((d) => d.includes('must match directory')));
        assert.ok(result.diagnostics.some((d) => d.includes('must start with "Use when"')));
        assert.ok(result.diagnostics.some((d) => d.includes('at most 500 words')));
        assert.ok(result.diagnostics.some((d) => d.includes('referenced path does not exist: src/does/not/exist.ts')));
        assert.ok(result.diagnostics.some((d) => d.includes(`.claude/skills/${secondSkill}`)));
    });
});
