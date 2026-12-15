import { readdir, readFile, writeFile } from 'node:fs/promises';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

async function findArtifactPair(dir, version, extension) {
    try {
        const files = await readdir(dir);
        const candidates = files.filter(
            (name) => name.endsWith(extension) && !name.endsWith('.sig')
        );
        const installer =
            candidates.find((name) => name.includes(`_${version}_`)) ??
            candidates.find((name) => name.includes(version)) ??
            candidates[0];
        if (!installer) return null;
        const signature = files.find((name) => name === `${installer}.sig`);
        if (!signature) return null;
        const sigContent = (
            await readFile(join(dir, signature), 'utf8')
        ).trim();
        return {
            fileName: installer,
            filePath: join(dir, installer),
            sigName: signature,
            sigPath: join(dir, signature),
            signature: sigContent,
        };
    } catch {
        return null;
    }
}

export async function buildUpdaterManifest({
    bundleDir,
    version,
    notes,
    baseDownloadUrl,
    pubDate = new Date().toISOString(),
}) {
    const msiDir = resolve(bundleDir, 'msi');
    const nsisDir = resolve(bundleDir, 'nsis');

    const msiPair =
        (await findArtifactPair(msiDir, version, '.msi')) ??
        (await findArtifactPair(msiDir, version, '.msi.zip'));
    const nsisPair =
        (await findArtifactPair(nsisDir, version, '-setup.exe')) ??
        (await findArtifactPair(nsisDir, version, '.nsis.zip'));

    const platforms = {};
    if (msiPair) {
        platforms['windows-x86_64-msi'] = {
            signature: msiPair.signature,
            url: `${baseDownloadUrl}/${msiPair.fileName}`,
        };
    }
    if (nsisPair) {
        platforms['windows-x86_64-nsis'] = {
            signature: nsisPair.signature,
            url: `${baseDownloadUrl}/${nsisPair.fileName}`,
        };
    }

    const fallbackPair = msiPair ?? nsisPair;
    if (!fallbackPair) {
        throw new Error(
            `No signed Windows updater artifact (.msi/.sig or -setup.exe/.sig) found in ${bundleDir}`
        );
    }

    platforms['windows-x86_64'] = {
        signature: fallbackPair.signature,
        url: `${baseDownloadUrl}/${fallbackPair.fileName}`,
    };

    return {
        manifest: {
            version,
            notes,
            pub_date: pubDate,
            platforms,
        },
        artifacts: [msiPair, nsisPair].filter(Boolean),
    };
}

function getArg(flag) {
    const idx = process.argv.indexOf(flag);
    return idx >= 0 ? process.argv[idx + 1] : undefined;
}

async function runCli() {
    const rootDir = process.cwd();
    const pkg = JSON.parse(
        await readFile(resolve(rootDir, 'package.json'), 'utf8')
    );
    const version = getArg('--version') ?? pkg.version;
    const repoSlug = getArg('--repo') ?? 'hunght37/StreamVault';
    const bundleDir = resolve(
        rootDir,
        getArg('--bundle-dir') ?? 'src-tauri/target/release/bundle'
    );
    const notesPath = getArg('--notes-file');
    const notes = notesPath
        ? (await readFile(notesPath, 'utf8')).trim()
        : `StreamVault v${version}`;
    const outPath = resolve(
        rootDir,
        getArg('--out') ?? join(bundleDir, 'latest.json')
    );

    const baseDownloadUrl = `https://github.com/${repoSlug}/releases/download/v${version}`;
    const { manifest } = await buildUpdaterManifest({
        bundleDir,
        version,
        notes,
        baseDownloadUrl,
    });

    await writeFile(outPath, `${JSON.stringify(manifest, null, 2)}\n`, 'utf8');
    console.log(
        `Generated ${basename(outPath)} for v${version} with platforms: ${Object.keys(manifest.platforms).join(', ')}`
    );
}

if (
    process.argv[1] !== undefined &&
    resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
    await runCli();
}
