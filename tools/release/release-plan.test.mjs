import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import {
    bumpManifestVersions,
    computeNextVersion,
    parseChangeMarkdown,
    renderReleaseNotes,
} from './release-plan.mjs';
import { buildUpdaterManifest } from './generate-latest-json.mjs';

test('computeNextVersion obeys breaking > feature > fix/internal SemVer precedence', () => {
    assert.equal(
        computeNextVersion('0.1.1', [{ type: 'internal' }, { type: 'fix' }]),
        '0.1.2'
    );
    assert.equal(
        computeNextVersion('0.1.1', [{ type: 'fix' }, { type: 'feature' }]),
        '0.2.0'
    );
    assert.equal(
        computeNextVersion('0.2.3', [{ type: 'feature' }, { type: 'breaking' }]),
        '1.0.0'
    );
});

test('renderReleaseNotes categorizes highlights and appends compare link', () => {
    const rec1 = parseChangeMarkdown(
        '---\ntype: feature\narea: build\nhighlight: Auto updater\n---\n\nAdds signed Windows updates.',
        'build-auto-updater.md'
    );
    const rec2 = parseChangeMarkdown(
        '---\ntype: internal\narea: rules\n---\n\nRequires .changes entries.',
        'rules-changes.md'
    );

    const md = renderReleaseNotes({
        version: '0.2.0',
        previousTag: 'v0.1.1',
        repoSlug: 'hunght37/StreamVault',
        records: [rec1, rec2],
    });
    assert.match(md, /^# StreamVault v0\.2\.0/m);
    assert.match(md, /## Features/);
    assert.match(md, /\*\*\[build\] Auto updater\*\*/);
    assert.match(md, /## Internal & Tooling/);
    assert.match(
        md,
        /https:\/\/github\.com\/hunght37\/StreamVault\/compare\/v0\.1\.1\.\.\.v0\.2\.0/
    );
});

test('bumpManifestVersions updates package.json, tauri.conf.json, Cargo.toml, and CHANGELOG.md', async () => {
    const dir = await mkdtemp(join(tmpdir(), 'streamvault-release-bump-'));
    try {
        await mkdir(join(dir, 'src-tauri'), { recursive: true });
        await writeFile(
            join(dir, 'package.json'),
            JSON.stringify({ name: 'streamvault', version: '0.1.1' }, null, 4)
        );
        await writeFile(
            join(dir, 'src-tauri/tauri.conf.json'),
            JSON.stringify({ productName: 'StreamVault', version: '0.1.1' }, null, 4)
        );
        await writeFile(
            join(dir, 'src-tauri/Cargo.toml'),
            '[workspace]\nmembers = ["."]\n\n[workspace.package]\nversion = "0.1.1"\nedition = "2021"\n'
        );

        await bumpManifestVersions({
            rootDir: dir,
            nextVersion: '0.2.0',
            dateIso: '2026-12-15',
            records: [
                {
                    type: 'feature',
                    area: 'build',
                    highlight: 'Auto Release PR',
                    body: 'Automates version bumps.',
                },
            ],
        });

        const pkg = JSON.parse(await readFile(join(dir, 'package.json'), 'utf8'));
        const conf = JSON.parse(
            await readFile(join(dir, 'src-tauri/tauri.conf.json'), 'utf8')
        );
        const cargo = await readFile(join(dir, 'src-tauri/Cargo.toml'), 'utf8');
        const changelog = await readFile(join(dir, 'CHANGELOG.md'), 'utf8');

        assert.equal(pkg.version, '0.2.0');
        assert.equal(conf.version, '0.2.0');
        assert.match(cargo, /version = "0\.2\.0"/);
        assert.match(changelog, /## \[v0\.2\.0\] - 2026-12-15/);
    } finally {
        await rm(dir, { recursive: true, force: true });
    }
});

test('buildUpdaterManifest supports both MSI and NSIS signed Tauri v2 artifacts', async () => {
    const dir = await mkdtemp(join(tmpdir(), 'streamvault-latest-json-'));
    try {
        await mkdir(join(dir, 'msi'), { recursive: true });
        await mkdir(join(dir, 'nsis'), { recursive: true });
        await writeFile(join(dir, 'msi/StreamVault_0.2.0_x64_en-US.msi'), 'msi-bin');
        await writeFile(
            join(dir, 'msi/StreamVault_0.2.0_x64_en-US.msi.sig'),
            'SIG_MSI\n'
        );
        await writeFile(join(dir, 'nsis/StreamVault_0.2.0_x64-setup.exe'), 'exe-bin');
        await writeFile(
            join(dir, 'nsis/StreamVault_0.2.0_x64-setup.exe.sig'),
            'SIG_NSIS\n'
        );

        const { manifest } = await buildUpdaterManifest({
            bundleDir: dir,
            version: '0.2.0',
            notes: 'Notes',
            baseDownloadUrl:
                'https://github.com/hunght37/StreamVault/releases/download/v0.2.0',
            pubDate: '2026-12-15T16:30:00Z',
        });

        assert.equal(manifest.version, '0.2.0');
        assert.equal(manifest.platforms['windows-x86_64-msi'].signature, 'SIG_MSI');
        assert.equal(
            manifest.platforms['windows-x86_64-nsis'].signature,
            'SIG_NSIS'
        );
        assert.equal(
            manifest.platforms['windows-x86_64'].url,
            'https://github.com/hunght37/StreamVault/releases/download/v0.2.0/StreamVault_0.2.0_x64_en-US.msi'
        );
    } finally {
        await rm(dir, { recursive: true, force: true });
    }
});
