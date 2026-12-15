import { execFile } from 'node:child_process';
import { access, readdir, readFile, realpath } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

export const CHANGES_DIR = '.changes';
export const VALID_CHANGE_TYPES = new Set([
    'breaking',
    'feature',
    'fix',
    'perf',
    'internal',
]);
const VALID_SLUG = /^[a-z0-9][a-z0-9.-]*\.md$/u;
const VALID_AREA = /^[a-z][a-z0-9-]*$/u;
const MAX_HIGHLIGHT_LENGTH = 60;
const MAX_BODY_LENGTH = 400;

function unquoteScalar(value) {
    if (value.length < 2) return value;
    const first = value[0];
    const last = value.at(-1);
    return (first === '"' || first === "'") && last === first
        ? value.slice(1, -1)
        : value;
}

export function validateChangeEntry(markdown, fileName) {
    const label = `${CHANGES_DIR}/${fileName}`;
    const diagnostics = [];

    if (!VALID_SLUG.test(fileName)) {
        diagnostics.push(
            `${label}: filename must match lowercase <area>-<slug>.md pattern`
        );
    }

    const lines = markdown.split(/\r?\n/u);
    if (lines[0] !== '---') {
        diagnostics.push(`${label}: missing YAML frontmatter header (---)`);
        return diagnostics;
    }

    const closeIndex = lines.indexOf('---', 1);
    if (closeIndex === -1) {
        diagnostics.push(`${label}: unclosed YAML frontmatter header (---)`);
        return diagnostics;
    }

    const fields = {};
    for (const line of lines.slice(1, closeIndex)) {
        if (line.trim() === '') continue;
        const colon = line.indexOf(':');
        if (colon <= 0) {
            diagnostics.push(`${label}: malformed frontmatter line "${line}"`);
            continue;
        }
        const key = line.slice(0, colon).trim();
        const value = unquoteScalar(line.slice(colon + 1).trim());
        fields[key] = value;
    }

    if (!VALID_CHANGE_TYPES.has(fields.type)) {
        diagnostics.push(
            `${label}: type must be one of breaking, feature, fix, perf, internal`
        );
    }

    if (typeof fields.area !== 'string' || !VALID_AREA.test(fields.area)) {
        diagnostics.push(`${label}: area must be a lowercase slug`);
    }

    if (fields.highlight !== undefined && fields.highlight !== '') {
        if (fields.type === 'internal') {
            diagnostics.push(
                `${label}: highlight is not allowed on type: internal entries`
            );
        } else if (fields.highlight.length > MAX_HIGHLIGHT_LENGTH) {
            diagnostics.push(
                `${label}: highlight must be at most ${MAX_HIGHLIGHT_LENGTH} chars (received ${fields.highlight.length})`
            );
        }
    }

    const body = lines.slice(closeIndex + 1).join('\n').trim();
    if (body === '') {
        diagnostics.push(`${label}: change description body is required`);
    } else if (body.length > MAX_BODY_LENGTH) {
        diagnostics.push(
            `${label}: body must be at most ${MAX_BODY_LENGTH} chars (received ${body.length})`
        );
    }

    return diagnostics;
}

export function parseGitStatusPorcelainZ(buffer) {
    const text = typeof buffer === 'string' ? buffer : buffer.toString('utf8');
    const tokens = text.split('\0');
    const paths = [];

    for (let i = 0; i < tokens.length; i++) {
        const entry = tokens[i];
        if (!entry) continue;
        const status = entry.slice(0, 2);
        const path = entry.slice(3).replaceAll('\\', '/');
        if (path) paths.push(path);
        if (status.includes('R') || status.includes('C')) {
            i++;
        }
    }

    return paths;
}

async function getGitChangedPaths(rootDir) {
    try {
        const { stdout: topLevel } = await execFileAsync(
            'git',
            ['rev-parse', '--show-toplevel'],
            { cwd: rootDir, encoding: 'utf8' }
        );
        const resolvedTop = await realpath(topLevel.trim());
        const resolvedRoot = await realpath(rootDir);
        if (resolvedTop !== resolvedRoot) return null;

        const { stdout: porcelain } = await execFileAsync(
            'git',
            ['status', '--porcelain', '--untracked-files=all', '-z'],
            { cwd: rootDir, encoding: 'buffer' }
        );
        return parseGitStatusPorcelainZ(porcelain);
    } catch {
        return null;
    }
}

export async function validateChanges({
    rootDir,
    schemaOnly = false,
    changedFiles,
} = {}) {
    const resolvedRoot = resolve(rootDir);
    const changesRoot = resolve(resolvedRoot, CHANGES_DIR);
    const diagnostics = [];

    try {
        await access(changesRoot);
    } catch {
        return {
            checkedFiles: 0,
            diagnostics: [`${CHANGES_DIR}/: required directory is missing`],
        };
    }

    const dirEntries = (await readdir(changesRoot, { withFileTypes: true }))
        .filter((entry) => entry.isFile() && entry.name !== 'README.md')
        .sort((a, b) => a.name.localeCompare(b.name));

    const markdownFiles = dirEntries.filter((entry) =>
        entry.name.toLowerCase().endsWith('.md')
    );

    if (markdownFiles.length === 0) {
        diagnostics.push(
            `${CHANGES_DIR}/: at least one Markdown change record is required`
        );
    }

    for (const file of markdownFiles) {
        const content = await readFile(resolve(changesRoot, file.name), 'utf8');
        diagnostics.push(...validateChangeEntry(content, file.name));
    }

    const activeChangedFiles =
        changedFiles ??
        (schemaOnly ? null : await getGitChangedPaths(resolvedRoot));

    if (activeChangedFiles && activeChangedFiles.length > 0) {
        const normalized = activeChangedFiles.map((p) =>
            p.replaceAll('\\', '/')
        );
        const outsideChanges = normalized.filter(
            (p) => !p.startsWith(`${CHANGES_DIR}/`)
        );
        const touchedChangeRecords = normalized.filter((p) =>
            /^\.changes\/(?!README\.md$)[^/]+\.md$/iu.test(p)
        );

        if (outsideChanges.length > 0 && touchedChangeRecords.length === 0) {
            const sample = outsideChanges.slice(0, 3).join(', ');
            const suffix = outsideChanges.length > 3 ? ', ...' : '';
            diagnostics.push(
                `${CHANGES_DIR}/: pending edits (${sample}${suffix}) must add or update a Markdown entry in ${CHANGES_DIR}/`
            );
        }
    }

    return { checkedFiles: markdownFiles.length, diagnostics };
}

async function runCli() {
    const schemaOnly = process.argv.includes('--schema-only');
    const { checkedFiles, diagnostics } = await validateChanges({
        rootDir: process.cwd(),
        schemaOnly,
    });

    if (diagnostics.length > 0) {
        for (const diagnostic of diagnostics) {
            console.error(diagnostic);
        }
        process.exitCode = 1;
        return;
    }

    console.log(`Validated ${checkedFiles} change record(s).`);
}

if (
    process.argv[1] !== undefined &&
    resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
    await runCli();
}
