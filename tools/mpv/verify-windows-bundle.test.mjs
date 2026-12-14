import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import {
    validateWindowsMpvPin,
    verifyStagedRuntime,
} from './verify-windows-bundle.mjs';

const VALID_PIN = {
    schemaVersion: 1,
    repository: 'zhongfly/mpv-winbuild',
    releaseTag: '2026-12-09-afd386480c',
    publishedAt: '2026-12-09T12:45:04Z',
    retentionDays: 30,
    asset: {
        name: 'mpv-dev-lgpl-x86_64-20261209-git-afd386480c.7z',
        url: 'https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-09-afd386480c/mpv-dev-lgpl-x86_64-20261209-git-afd386480c.7z',
        sha256: '736d547353292404a72528514cc263218c4b55b3183ac924493095ff23065d53',
    },
    upstream: {
        mpvCommit: 'afd386480c27e8556e9fdef503a9ca82ab754d4f',
        buildRunUrl: 'https://github.com/zhongfly/mpv-winbuild/actions/runs/48297290311',
    },
};

test('validateWindowsMpvPin accepts valid zhongfly/mpv-winbuild pin', () => {
    const validated = validateWindowsMpvPin(VALID_PIN);
    assert.equal(validated.releaseTag, '2026-12-09-afd386480c');
});

test('validateWindowsMpvPin rejects bad sha256 or mismatched repository/tag', () => {
    assert.throws(() =>
        validateWindowsMpvPin({
            ...VALID_PIN,
            repository: 'other/repo',
        })
    );
    assert.throws(() =>
        validateWindowsMpvPin({
            ...VALID_PIN,
            asset: {
                ...VALID_PIN.asset,
                sha256: 'NOT_HEX',
            },
        })
    );
    assert.throws(() =>
        validateWindowsMpvPin({
            ...VALID_PIN,
            releaseTag: '2026-12-10-afd386480c',
        })
    );
});

test('verifyStagedRuntime passes when libmpv-2.dll and cacert.pem are staged', async () => {
    const dir = await mkdtemp(join(tmpdir(), 'sv-mpv-bundle-pass-'));
    try {
        await writeFile(join(dir, 'libmpv-2.dll'), Buffer.from('MZ-stub'));
        await writeFile(join(dir, 'cacert.pem'), '-----BEGIN CERTIFICATE-----\n');
        const result = await verifyStagedRuntime(dir);
        assert.equal(result.ok, true);
        assert.deepEqual(result.errors, []);
    } finally {
        await rm(dir, { recursive: true, force: true });
    }
});

test('verifyStagedRuntime rejects mpv-2.dll or missing cacert.pem/libmpv-2.dll', async () => {
    const dir = await mkdtemp(join(tmpdir(), 'sv-mpv-bundle-fail-'));
    try {
        await writeFile(join(dir, 'mpv-2.dll'), Buffer.from('MZ-wrong'));
        const result = await verifyStagedRuntime(dir);
        assert.equal(result.ok, false);
        assert.ok(result.errors.some((e) => e.includes('mpv-2.dll')));
        assert.ok(result.errors.some((e) => e.includes('libmpv-2.dll')));
        assert.ok(result.errors.some((e) => e.includes('cacert.pem')));
    } finally {
        await rm(dir, { recursive: true, force: true });
    }
});
