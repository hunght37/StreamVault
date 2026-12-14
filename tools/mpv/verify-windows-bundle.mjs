import { access, readFile, stat } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const MODULE_DIR = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(MODULE_DIR, '../..');
export const DEFAULT_PIN_PATH = resolve(MODULE_DIR, 'windows-runtime-pin.json');
export const DEFAULT_TARGET_DIR = resolve(REPO_ROOT, 'src-tauri/target/debug');

const EXPECTED_REPOSITORY = 'zhongfly/mpv-winbuild';
const EXPECTED_RELEASE_TAG = '2026-12-09-afd386480c';
const RELEASE_TAG_PATTERN = /^(\d{4})-(\d{2})-(\d{2})-([a-f0-9]{10})$/;
const ASSET_NAME_PATTERN =
    /^mpv-dev-lgpl-x86_64-(\d{8})-git-([a-f0-9]{10})\.7z$/;
const SHA256_PATTERN = /^[a-f0-9]{64}$/;
const COMMIT_PATTERN = /^[a-f0-9]{40}$/;

function assert(condition, message) {
    if (!condition) {
        throw new Error(`Invalid Windows MPV pin: ${message}`);
    }
}

export function validateWindowsMpvPin(pin) {
    assert(pin !== null && typeof pin === 'object' && !Array.isArray(pin), 'pin must be an object');
    assert(pin.schemaVersion === 1, 'schemaVersion must be 1');
    assert(pin.repository === EXPECTED_REPOSITORY, `repository must be ${EXPECTED_REPOSITORY}`);
    assert(pin.releaseTag === EXPECTED_RELEASE_TAG, `releaseTag must be ${EXPECTED_RELEASE_TAG}`);

    const tagMatch = pin.releaseTag.match(RELEASE_TAG_PATTERN);
    assert(tagMatch !== null, 'releaseTag format is invalid');
    assert(Number.isFinite(Date.parse(pin.publishedAt)), 'publishedAt must be an ISO timestamp');
    assert(pin.retentionDays === 30, 'retentionDays must be 30');

    assert(pin.asset !== null && typeof pin.asset === 'object', 'asset must be an object');
    const assetMatch = pin.asset.name?.match(ASSET_NAME_PATTERN);
    assert(assetMatch !== null, 'asset.name must match pinned x86_64 LGPL archive');
    assert(assetMatch[1] === tagMatch.slice(1, 4).join(''), 'asset date must match releaseTag');
    assert(assetMatch[2] === tagMatch[4], 'asset commit suffix must match releaseTag');

    const expectedUrl = `https://github.com/${EXPECTED_REPOSITORY}/releases/download/${pin.releaseTag}/${pin.asset.name}`;
    assert(pin.asset.url === expectedUrl, 'asset.url must match releaseTag and asset.name');
    assert(SHA256_PATTERN.test(pin.asset.sha256), 'asset.sha256 must be 64 lowercase hex characters');

    assert(pin.upstream !== null && typeof pin.upstream === 'object', 'upstream must be an object');
    assert(COMMIT_PATTERN.test(pin.upstream.mpvCommit), 'upstream.mpvCommit must be a 40-char commit hash');
    assert(pin.upstream.mpvCommit.startsWith(tagMatch[4]), 'upstream.mpvCommit must match releaseTag suffix');

    return pin;
}

async function isNonEmptyFile(filePath) {
    try {
        await access(filePath);
        const info = await stat(filePath);
        return info.isFile() && info.size > 0;
    } catch {
        return false;
    }
}

async function exists(filePath) {
    try {
        await access(filePath);
        return true;
    } catch {
        return false;
    }
}

export async function verifyStagedRuntime(targetDir) {
    const resolvedDir = resolve(targetDir);
    const errors = [];

    const wrongDll = resolve(resolvedDir, 'mpv-2.dll');
    if (await exists(wrongDll)) {
        errors.push(`Forbidden DLL basename detected in ${resolvedDir}: mpv-2.dll (must be libmpv-2.dll)`);
    }

    const expectedDll = resolve(resolvedDir, 'libmpv-2.dll');
    if (!(await isNonEmptyFile(expectedDll))) {
        errors.push(`Missing or empty libmpv-2.dll in ${resolvedDir}`);
    }

    const cacertPath = resolve(resolvedDir, 'cacert.pem');
    if (!(await isNonEmptyFile(cacertPath))) {
        errors.push(`Missing or empty cacert.pem in ${resolvedDir}`);
    }

    return {
        ok: errors.length === 0,
        targetDir: resolvedDir,
        errors,
    };
}

function parseTargetDirArg(argv) {
    const flagIndex = argv.indexOf('--target-dir');
    if (flagIndex >= 0 && argv[flagIndex + 1]) {
        return resolve(process.cwd(), argv[flagIndex + 1]);
    }
    const equalsFlag = argv.find((arg) => arg.startsWith('--target-dir='));
    if (equalsFlag) {
        return resolve(process.cwd(), equalsFlag.slice('--target-dir='.length));
    }
    return DEFAULT_TARGET_DIR;
}

async function runCli() {
    const pin = validateWindowsMpvPin(
        JSON.parse(await readFile(DEFAULT_PIN_PATH, 'utf8'))
    );
    const targetDir = parseTargetDirArg(process.argv.slice(2));
    const runtimeResult = await verifyStagedRuntime(targetDir);
    if (!runtimeResult.ok) {
        for (const error of runtimeResult.errors) {
            console.error(error);
        }
        process.exitCode = 1;
        return;
    }
    console.log(
        `Verified Windows MPV pin (${pin.releaseTag}) and staged runtime in ${runtimeResult.targetDir}.`
    );
}

const isCli =
    process.argv[1] !== undefined &&
    resolve(process.argv[1]) === fileURLToPath(import.meta.url);

if (isCli) {
    await runCli();
}
