import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const PLACEHOLDER_RE = /\{\{\s*([a-zA-Z0-9_.-]+)\s*\}\}/gu;

export function flattenLeaves(node, prefix = '', out = new Map()) {
    if (node === null || node === undefined) {
        out.set(prefix, '');
        return out;
    }
    if (typeof node === 'string' || typeof node === 'number' || typeof node === 'boolean') {
        out.set(prefix, String(node));
        return out;
    }
    if (Array.isArray(node)) {
        throw new Error(`Unexpected array at i18n key "${prefix}"`);
    }
    if (typeof node === 'object') {
        for (const [key, value] of Object.entries(node)) {
            const nextKey = prefix ? `${prefix}.${key}` : key;
            flattenLeaves(value, nextKey, out);
        }
        return out;
    }
    throw new Error(`Unsupported value type at i18n key "${prefix}"`);
}

export function extractPlaceholders(text) {
    const set = new Set();
    for (const match of text.matchAll(PLACEHOLDER_RE)) {
        set.add(match[1]);
    }
    return [...set].sort();
}

export function compareCatalogs(enObj, viObj) {
    const enLeaves = flattenLeaves(enObj);
    const viLeaves = flattenLeaves(viObj);
    const diagnostics = [];

    for (const [key, enVal] of enLeaves) {
        if (!viLeaves.has(key)) {
            diagnostics.push(`Missing Vietnamese key: ${key}`);
            continue;
        }
        const viVal = viLeaves.get(key);
        if (viVal.trim() === '') {
            diagnostics.push(`Empty Vietnamese value for key: ${key}`);
        }
        const enPh = extractPlaceholders(enVal);
        const viPh = extractPlaceholders(viVal);
        if (enPh.length !== viPh.length || enPh.some((p, i) => p !== viPh[i])) {
            diagnostics.push(
                `Placeholder mismatch for "${key}": en=[${enPh.join(', ')}] vs vi=[${viPh.join(', ')}]`
            );
        }
    }

    for (const [key, viVal] of viLeaves) {
        if (!enLeaves.has(key)) {
            diagnostics.push(`Extra Vietnamese key not in en.json: ${key}`);
        } else if (enLeaves.get(key).trim() === '') {
            diagnostics.push(`Empty English value for key: ${key}`);
        }
        if (viVal.trim() === '' && !enLeaves.has(key)) {
            diagnostics.push(`Empty extra Vietnamese key: ${key}`);
        }
    }

    return {
        enCount: enLeaves.size,
        viCount: viLeaves.size,
        diagnostics,
    };
}

export async function checkI18nParity({
    enPath = 'src/i18n/en.json',
    viPath = 'src/i18n/vi.json',
    rootDir = process.cwd(),
} = {}) {
    const enRaw = await readFile(resolve(rootDir, enPath), 'utf8');
    const viRaw = await readFile(resolve(rootDir, viPath), 'utf8');
    const enObj = JSON.parse(enRaw);
    const viObj = JSON.parse(viRaw);
    return compareCatalogs(enObj, viObj);
}

const isCli =
    process.argv[1] !== undefined &&
    resolve(process.argv[1]) === fileURLToPath(import.meta.url);

if (isCli) {
    const { enCount, viCount, diagnostics } = await checkI18nParity();
    if (diagnostics.length > 0) {
        for (const msg of diagnostics) {
            console.error(msg);
        }
        process.exitCode = 1;
    } else {
        console.log(`i18n parity OK: ${enCount} en keys == ${viCount} vi keys.`);
    }
}
