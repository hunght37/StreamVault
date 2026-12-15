import { execFile } from 'node:child_process';
import { appendFile, access, readFile, readdir, writeFile } from 'node:fs/promises';
import { basename, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

const SEMVER_RE = /^(\d+)\.(\d+)\.(\d+)$/u;
const TAG_RE = /^v(\d+\.\d+\.\d+)$/u;
const SECTION_ORDER = [
    { key: 'breaking', title: 'Breaking Changes' },
    { key: 'feature', title: 'Features' },
    { key: 'fix', title: 'Fixes' },
    { key: 'perf', title: 'Performance' },
    { key: 'internal', title: 'Internal & Tooling' },
];

export function parseSemver(version) {
    const match = SEMVER_RE.exec(String(version).trim());
    if (!match) {
        throw new Error(`Invalid SemVer version: "${version}"`);
    }
    return {
        major: Number(match[1]),
        minor: Number(match[2]),
        patch: Number(match[3]),
    };
}

export function computeNextVersion(currentVersion, records) {
    const { major, minor, patch } = parseSemver(currentVersion);
    const hasBreaking = records.some((r) => r.type === 'breaking');
    if (hasBreaking) return `${major + 1}.0.0`;

    const hasFeature = records.some((r) => r.type === 'feature');
    if (hasFeature) return `${major}.${minor + 1}.0`;

    return `${major}.${minor}.${patch + 1}`;
}

export function parseChangeMarkdown(markdown, fileName) {
    const lines = markdown.split(/\r?\n/u);
    if (lines[0] !== '---') {
        throw new Error(`.changes/${fileName}: missing frontmatter header`);
    }
    const close = lines.indexOf('---', 1);
    if (close === -1) {
        throw new Error(`.changes/${fileName}: unclosed frontmatter header`);
    }

    const fields = {};
    for (const line of lines.slice(1, close)) {
        if (!line.trim()) continue;
        const colon = line.indexOf(':');
        if (colon <= 0) continue;
        const key = line.slice(0, colon).trim();
        let value = line.slice(colon + 1).trim();
        if (
            value.length >= 2 &&
            ((value[0] === '"' && value.at(-1) === '"') ||
                (value[0] === "'" && value.at(-1) === "'"))
        ) {
            value = value.slice(1, -1);
        }
        fields[key] = value;
    }

    return {
        fileName,
        type: fields.type ?? 'internal',
        area: fields.area ?? 'build',
        highlight: fields.highlight ?? '',
        body: lines.slice(close + 1).join('\n').trim(),
    };
}

export function renderReleaseNotes({
    version,
    previousTag = null,
    repoSlug = 'hunght37/StreamVault',
    records = [],
}) {
    const lines = [
        `# StreamVault v${version} (Windows 10/11 x64)`,
        '',
        previousTag
            ? `Phiên bản mới được tổng hợp tự động từ \`.changes/\` (${previousTag} -> \`v${version}\`).`
            : `Phiên bản phát hành được tổng hợp tự động từ \`.changes/\`.`,
        '',
    ];

    for (const section of SECTION_ORDER) {
        const items = records.filter((r) => r.type === section.key);
        if (items.length === 0) continue;
        lines.push(`## ${section.title}`, '');
        for (const item of items) {
            const prefix = item.highlight
                ? `**[${item.area}] ${item.highlight}** — `
                : `**[${item.area}]** `;
            const singleLineBody = item.body.replace(/\s+/gu, ' ').trim();
            lines.push(`- ${prefix}${singleLineBody}`);
        }
        lines.push('');
    }

    lines.push(
        '> **Optional Media Tools (`N_m3u8DL-RE.exe` & `ffmpeg.exe`):** Resolved via Settings, sidecar folder, or Windows `PATH` for HLS/DASH downloads and Live DVR.',
        ''
    );

    if (previousTag) {
        lines.push(
            `**Full Changelog:** https://github.com/${repoSlug}/compare/${previousTag}...v${version}`,
            ''
        );
    }

    return lines.join('\n').trimEnd() + '\n';
}

export function renderChangelogEntry({
    version,
    dateIso,
    records = [],
}) {
    const lines = [`## [v${version}] - ${dateIso}`, ''];
    for (const section of SECTION_ORDER) {
        const items = records.filter((r) => r.type === section.key);
        if (items.length === 0) continue;
        lines.push(`### ${section.title}`);
        for (const item of items) {
            const summary = item.highlight
                ? `**${item.highlight}** (${item.area}): ${item.body.replace(/\s+/gu, ' ').trim()}`
                : `(${item.area}) ${item.body.replace(/\s+/gu, ' ').trim()}`;
            lines.push(`- ${summary}`);
        }
        lines.push('');
    }
    return lines.join('\n').trimEnd() + '\n';
}

async function gitOutput(rootDir, args) {
    const { stdout } = await execFileAsync('git', args, {
        cwd: rootDir,
        encoding: 'utf8',
    });
    return stdout.trim();
}

export async function findLatestVersionTag(rootDir) {
    try {
        const raw = await gitOutput(rootDir, [
            'tag',
            '--list',
            'v*',
            '--sort=-v:refname',
        ]);
        const tags = raw
            .split(/\r?\n/u)
            .map((t) => t.trim())
            .filter((t) => TAG_RE.test(t));
        return tags[0] ?? null;
    } catch {
        return null;
    }
}

export async function doesTagExist(rootDir, tag) {
    try {
        await gitOutput(rootDir, [
            'rev-parse',
            '-q',
            '--verify',
            `refs/tags/${tag}`,
        ]);
        return true;
    } catch {
        return false;
    }
}

export async function findUnreleasedChangeFiles(rootDir, latestTag) {
    const changesDir = resolve(rootDir, '.changes');
    if (latestTag) {
        const diff = await gitOutput(rootDir, [
            'diff',
            '--name-only',
            '--diff-filter=AMR',
            `${latestTag}..HEAD`,
            '--',
            '.changes',
        ]);
        const candidates = diff
            .split(/\r?\n/u)
            .map((p) => p.trim().replaceAll('\\', '/'))
            .filter(
                (p) =>
                    p.startsWith('.changes/') &&
                    p.toLowerCase().endsWith('.md') &&
                    basename(p).toLowerCase() !== 'readme.md'
            )
            .map((p) => basename(p));

        const existing = [];
        for (const name of [...new Set(candidates)].sort()) {
            try {
                await access(resolve(changesDir, name));
                existing.push(name);
            } catch {
                // Skip deleted entries
            }
        }
        return existing;
    }

    const entries = await readdir(changesDir, { withFileTypes: true });
    return entries
        .filter(
            (e) =>
                e.isFile() &&
                e.name.toLowerCase().endsWith('.md') &&
                e.name.toLowerCase() !== 'readme.md'
        )
        .map((e) => e.name)
        .sort();
}

export async function loadChangeRecords(rootDir, fileNames) {
    const changesDir = resolve(rootDir, '.changes');
    const records = [];
    for (const fileName of fileNames) {
        const text = await readFile(resolve(changesDir, fileName), 'utf8');
        records.push(parseChangeMarkdown(text, fileName));
    }
    return records;
}

export async function bumpManifestVersions({
    rootDir,
    nextVersion,
    records = [],
    dateIso = new Date().toISOString().slice(0, 10),
}) {
    const pkgPath = resolve(rootDir, 'package.json');
    const pkg = JSON.parse(await readFile(pkgPath, 'utf8'));
    pkg.version = nextVersion;
    await writeFile(pkgPath, `${JSON.stringify(pkg, null, 4)}\n`, 'utf8');

    const tauriConfPath = resolve(rootDir, 'src-tauri/tauri.conf.json');
    const tauriConf = JSON.parse(await readFile(tauriConfPath, 'utf8'));
    tauriConf.version = nextVersion;
    await writeFile(
        tauriConfPath,
        `${JSON.stringify(tauriConf, null, 4)}\n`,
        'utf8'
    );

    const cargoTomlPath = resolve(rootDir, 'src-tauri/Cargo.toml');
    const cargoToml = await readFile(cargoTomlPath, 'utf8');
    const updatedCargo = cargoToml.replace(
        /(\[workspace\.package\][^\[]*?version\s*=\s*")([^"]+)(")/su,
        `$1${nextVersion}$3`
    );
    if (updatedCargo === cargoToml && !cargoToml.includes(`version = "${nextVersion}"`)) {
        throw new Error('Could not locate [workspace.package] version in src-tauri/Cargo.toml');
    }
    await writeFile(cargoTomlPath, updatedCargo, 'utf8');

    const changelogPath = resolve(rootDir, 'CHANGELOG.md');
    let existingChangelog = '';
    try {
        existingChangelog = await readFile(changelogPath, 'utf8');
    } catch {
        existingChangelog = '# Changelog\n\nAll notable changes to StreamVault are documented in this file.\n';
    }

    const sectionHeader = `## [v${nextVersion}]`;
    if (!existingChangelog.includes(sectionHeader)) {
        const entry = renderChangelogEntry({
            version: nextVersion,
            dateIso,
            records,
        });
        const headerMarker = '# Changelog';
        let updatedChangelog;
        if (existingChangelog.startsWith(headerMarker)) {
            const firstNewline = existingChangelog.indexOf('\n');
            const introEnd = existingChangelog.indexOf('\n## ');
            const insertAt =
                introEnd >= 0
                    ? introEnd + 1
                    : existingChangelog.length;
            const before = existingChangelog.slice(0, insertAt).trimEnd();
            const after = existingChangelog.slice(insertAt).trimStart();
            updatedChangelog =
                firstNewline >= 0
                    ? `${before}\n\n${entry}${after ? `\n${after}` : ''}`
                    : `# Changelog\n\n${entry}`;
        } else {
            updatedChangelog = `# Changelog\n\n${entry}\n${existingChangelog}`;
        }
        await writeFile(changelogPath, `${updatedChangelog.trimEnd()}\n`, 'utf8');
    }
}

function getArgValue(flag) {
    const idx = process.argv.indexOf(flag);
    return idx >= 0 ? process.argv[idx + 1] : undefined;
}

async function runCli() {
    const rootDir = process.cwd();
    const pkg = JSON.parse(
        await readFile(resolve(rootDir, 'package.json'), 'utf8')
    );
    const currentVersion = pkg.version;
    const latestTag = await findLatestVersionTag(rootDir);
    const currentTagExists = await doesTagExist(rootDir, `v${currentVersion}`);
    const unreleasedFiles = await findUnreleasedChangeFiles(rootDir, latestTag);
    const records = await loadChangeRecords(rootDir, unreleasedFiles);
    const hasUnreleased = records.length > 0;
    const nextVersion = hasUnreleased
        ? computeNextVersion(currentVersion, records)
        : currentVersion;

    const githubOutput = getArgValue('--github-output');
    if (githubOutput) {
        const lines = [
            `current_version=${currentVersion}`,
            `latest_tag=${latestTag ?? ''}`,
            `tag_exists=${currentTagExists ? 'true' : 'false'}`,
            `has_unreleased=${hasUnreleased ? 'true' : 'false'}`,
            `next_version=${nextVersion}`,
        ];
        await appendFile(githubOutput, `${lines.join('\n')}\n`, 'utf8');
    }

    if (process.argv.includes('--prepare')) {
        if (!hasUnreleased) {
            throw new Error('No unreleased .changes/*.md records found to prepare a release.');
        }
        await bumpManifestVersions({
            rootDir,
            nextVersion,
            records,
        });
        const notes = renderReleaseNotes({
            version: nextVersion,
            previousTag: latestTag,
            records,
        });
        const notesOut = getArgValue('--notes-out');
        if (notesOut) {
            await writeFile(notesOut, notes, 'utf8');
        }
        console.log(`Prepared release v${nextVersion} from ${records.length} change record(s).`);
        return;
    }

    if (process.argv.includes('--notes-only')) {
        const targetVersion = getArgValue('--version') ?? currentVersion;
        const previousTag =
            latestTag === `v${targetVersion}` ? null : latestTag;
        const notes = renderReleaseNotes({
            version: targetVersion,
            previousTag,
            records,
        });
        const out = getArgValue('--out');
        if (out) {
            await writeFile(out, notes, 'utf8');
        } else {
            process.stdout.write(notes);
        }
        return;
    }

    console.log(
        JSON.stringify(
            {
                currentVersion,
                latestTag,
                tagExistsForCurrentVersion: currentTagExists,
                unreleasedFiles,
                hasUnreleased,
                nextVersion,
            },
            null,
            2
        )
    );
}

if (
    process.argv[1] !== undefined &&
    resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
    await runCli();
}
