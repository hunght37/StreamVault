import { execFile } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

export const ALLOWED_TYPES = new Set([
    'feat',
    'fix',
    'docs',
    'style',
    'refactor',
    'perf',
    'test',
    'build',
    'ci',
    'chore',
    'revert',
]);

const HEADER_RE =
    /^([a-z]+)(?:\(([a-z0-9][a-z0-9,._/-]*)\))?!?: ([^\r\n]+)$/u;
const MERGE_RE =
    /^Merge (?:branch|pull request|remote-tracking branch|tag) /u;
const REVERT_RE = /^Revert "[^"]+"/u;
const BRANCH_RE =
    /^(?:main|develop|HEAD|release\/(?:next|v\d+\.\d+\.\d+(?:-[a-z0-9.-]+)?)|(?:feat|fix|refactor|perf|test|docs|build|ci|chore|hotfix)\/[a-z0-9][a-z0-9._-]*)$/u;

export function validateBranchName(branch) {
    const trimmed = String(branch ?? '').trim();
    if (!trimmed) {
        return ['Branch name cannot be empty'];
    }
    if (!BRANCH_RE.test(trimmed)) {
        return [
            `Branch "${trimmed}" must match main, develop, release/next, release/vX.Y.Z, or <type>/<kebab-slug> (feat|fix|refactor|perf|test|docs|build|ci|chore|hotfix)`,
        ];
    }
    return [];
}

export function validateCommitMessage(rawMessage) {
    const lines = String(rawMessage ?? '')
        .split(/\r?\n/u)
        .filter((line) => !line.startsWith('#'));

    while (lines.length > 0 && lines[0].trim() === '') {
        lines.shift();
    }
    while (lines.length > 0 && lines.at(-1).trim() === '') {
        lines.pop();
    }

    if (lines.length === 0) {
        return ['Commit message cannot be empty'];
    }

    const header = lines[0].trim();
    if (MERGE_RE.test(header) || REVERT_RE.test(header)) {
        return [];
    }

    const diagnostics = [];
    if (header.length > 100) {
        diagnostics.push(
            `Commit header must be at most 100 characters (received ${header.length}): "${header}"`
        );
    }

    const match = HEADER_RE.exec(header);
    if (!match) {
        diagnostics.push(
            `Commit header must follow Conventional Commits "<type>(<scope>): <subject>": "${header}"`
        );
        return diagnostics;
    }

    const [, type, , subject] = match;
    if (!ALLOWED_TYPES.has(type)) {
        diagnostics.push(
            `Unsupported commit type "${type}". Allowed: ${[...ALLOWED_TYPES].join(', ')}`
        );
    }
    if (subject.endsWith('.')) {
        diagnostics.push(
            `Commit subject must not end with a period: "${header}"`
        );
    }
    if (/^[A-Z]/.test(subject) && !/^[A-Z]{2,}\b/.test(subject)) {
        diagnostics.push(
            `Commit subject should start with lowercase imperative verb (e.g. "add", "fix"): "${header}"`
        );
    }

    if (lines.length > 1 && lines[1].trim() !== '') {
        diagnostics.push(
            `Separate commit header from body with a blank line: "${header}"`
        );
    }

    return diagnostics;
}

async function gitLines(rootDir, args) {
    const { stdout } = await execFileAsync('git', args, {
        cwd: rootDir,
        encoding: 'utf8',
    });
    return stdout;
}

export async function validateGitCommitRange({
    rootDir,
    range,
    last = 5,
    branch,
}) {
    const diagnostics = [];

    if (branch !== undefined) {
        diagnostics.push(...validateBranchName(branch));
    }

    const revArg = range ?? `HEAD~${last}..HEAD`;
    let hashesRaw;
    try {
        hashesRaw = await gitLines(rootDir, ['rev-list', '--no-merges', revArg]);
    } catch {
        hashesRaw = await gitLines(rootDir, ['rev-list', '--no-merges', 'HEAD']);
    }

    const hashes = hashesRaw
        .split(/\r?\n/u)
        .map((h) => h.trim())
        .filter(Boolean);

    for (const hash of hashes) {
        const message = await gitLines(rootDir, [
            'show',
            '-s',
            '--format=%B',
            hash,
        ]);
        const issues = validateCommitMessage(message);
        for (const issue of issues) {
            diagnostics.push(`${hash.slice(0, 7)}: ${issue}`);
        }
    }

    return { checkedCommits: hashes.length, diagnostics };
}

function argValue(flag) {
    const idx = process.argv.indexOf(flag);
    return idx >= 0 ? process.argv[idx + 1] : undefined;
}

async function runCli() {
    const rootDir = process.cwd();
    const file = argValue('--file');
    const msg = argValue('--msg');
    const branchFlag = argValue('--branch');
    const checkBranch = process.argv.includes('--check-branch');

    if (file || msg) {
        const content = file
            ? await readFile(resolve(rootDir, file), 'utf8')
            : msg;
        const diagnostics = [
            ...validateCommitMessage(content),
            ...(branchFlag ? validateBranchName(branchFlag) : []),
        ];
        if (diagnostics.length > 0) {
            for (const d of diagnostics) console.error(d);
            process.exitCode = 1;
            return;
        }
        console.log('Commit message convention OK.');
        return;
    }

    const currentBranch = checkBranch
        ? (
              await gitLines(rootDir, ['rev-parse', '--abbrev-ref', 'HEAD'])
          ).trim()
        : branchFlag;

    const range = argValue('--range');
    const lastArg = argValue('--last');
    const last = lastArg ? Number(lastArg) : 10;

    const { checkedCommits, diagnostics } = await validateGitCommitRange({
        rootDir,
        range,
        last,
        branch: currentBranch,
    });

    if (diagnostics.length > 0) {
        for (const d of diagnostics) console.error(d);
        process.exitCode = 1;
        return;
    }

    console.log(`Validated ${checkedCommits} commit(s) cleanly.`);
}

if (
    process.argv[1] !== undefined &&
    resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
    await runCli();
}
