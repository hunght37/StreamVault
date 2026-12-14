import type { ChannelDrm } from '../types';

const KODIPROP_PREFIX = '#kodiprop:';
const LICENSE_TYPE_PROP = 'inputstream.adaptive.license_type';
const LICENSE_KEY_PROP = 'inputstream.adaptive.license_key';
const DRM_LEGACY_PROP = 'inputstream.adaptive.drm_legacy';

export function isClearKeyLicenseType(licenseType: string): boolean {
    const normalized = licenseType.trim().toLowerCase();
    return normalized === 'clearkey' || normalized === 'org.w3.clearkey';
}

export function extractDrmFromRaw(raw?: string | null): ChannelDrm | null {
    if (!raw) {
        return null;
    }
    const props = collectKodipropValues(raw);
    if (props.size === 0) {
        return null;
    }

    let licenseType = (props.get(LICENSE_TYPE_PROP) ?? '').trim();
    let licenseKey = (props.get(LICENSE_KEY_PROP) ?? '').trim();

    const drmLegacy = (props.get(DRM_LEGACY_PROP) ?? '').trim();
    if (drmLegacy && (!licenseType || !licenseKey)) {
        const pipeIdx = drmLegacy.indexOf('|');
        const legacyType =
            pipeIdx >= 0 ? drmLegacy.slice(0, pipeIdx).trim() : drmLegacy;
        const legacyKey =
            pipeIdx >= 0 ? drmLegacy.slice(pipeIdx + 1).trim() : '';
        if (!licenseType) {
            licenseType = legacyType;
        }
        if (!licenseKey) {
            licenseKey = legacyKey;
        }
    }

    if (!licenseType && !licenseKey) {
        return null;
    }

    const normalizedType = licenseType.toLowerCase();
    const clearKeys =
        isClearKeyLicenseType(normalizedType) || normalizedType === ''
            ? parseClearKeys(licenseKey)
            : null;

    if (clearKeys) {
        return {
            licenseType: normalizedType || 'clearkey',
            supported: true,
            clearKeys,
        };
    }

    return {
        licenseType: normalizedType,
        supported: false,
    };
}

function collectKodipropValues(raw: string): Map<string, string> {
    const props = new Map<string, string>();
    for (const line of raw.split(/\r?\n/u)) {
        const trimmed = line.trim();
        if (!trimmed.toLowerCase().startsWith(KODIPROP_PREFIX)) {
            continue;
        }
        const rest = trimmed.slice(KODIPROP_PREFIX.length);
        const eqIdx = rest.indexOf('=');
        if (eqIdx < 0) {
            continue;
        }
        const name = rest.slice(0, eqIdx).trim().toLowerCase();
        const value = rest.slice(eqIdx + 1).trim();
        if (
            name === LICENSE_TYPE_PROP ||
            name === LICENSE_KEY_PROP ||
            name === DRM_LEGACY_PROP
        ) {
            props.set(name, value);
        }
    }
    return props;
}

function parseClearKeys(value: string): Record<string, string> | null {
    const trimmed = value.trim();
    if (!trimmed) {
        return null;
    }
    if (trimmed.startsWith('{')) {
        return parseClearKeysFromJson(trimmed);
    }
    return parseClearKeysFromPairs(trimmed);
}

function parseClearKeysFromPairs(value: string): Record<string, string> | null {
    const keys: Record<string, string> = {};
    for (const pair of value.split(',')) {
        const colonIdx = pair.indexOf(':');
        if (colonIdx < 0) {
            return null;
        }
        const kid = pair.slice(0, colonIdx);
        const key = pair.slice(colonIdx + 1);
        if (key.includes(':')) {
            return null;
        }
        const kidHex = normalizeKeyComponent(kid);
        const keyHex = normalizeKeyComponent(key);
        if (!kidHex || !keyHex) {
            return null;
        }
        keys[kidHex] = keyHex;
    }
    return Object.keys(keys).length > 0 ? keys : null;
}

function parseClearKeysFromJson(value: string): Record<string, string> | null {
    let parsed: unknown;
    try {
        parsed = JSON.parse(value);
    } catch {
        return null;
    }
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        return null;
    }
    const obj = parsed as Record<string, unknown>;
    if (Array.isArray(obj.keys)) {
        const keys: Record<string, string> = {};
        for (const entry of obj.keys) {
            if (!entry || typeof entry !== 'object' || Array.isArray(entry)) {
                return null;
            }
            const rec = entry as Record<string, unknown>;
            if (typeof rec.kid !== 'string' || typeof rec.k !== 'string') {
                return null;
            }
            const kidHex = normalizeKeyComponent(rec.kid);
            const keyHex = normalizeKeyComponent(rec.k);
            if (!kidHex || !keyHex) {
                return null;
            }
            keys[kidHex] = keyHex;
        }
        return Object.keys(keys).length > 0 ? keys : null;
    }

    const keys: Record<string, string> = {};
    for (const [kid, val] of Object.entries(obj)) {
        if (typeof val !== 'string') {
            return null;
        }
        const kidHex = normalizeKeyComponent(kid);
        const keyHex = normalizeKeyComponent(val);
        if (!kidHex || !keyHex) {
            return null;
        }
        keys[kidHex] = keyHex;
    }
    return Object.keys(keys).length > 0 ? keys : null;
}

function normalizeKeyComponent(value: string): string | null {
    const trimmed = value.trim();
    if (!trimmed) {
        return null;
    }
    const compact = trimmed.replace(/-/g, '').toLowerCase();
    if (compact.length === 32 && /^[0-9a-f]{32}$/.test(compact)) {
        return compact;
    }
    return base64ToHex(trimmed);
}

function base64ToHex(value: string): string | null {
    if (!/^[A-Za-z0-9+/_-]+={0,2}$/.test(value)) {
        return null;
    }
    const standard = value.replace(/-/g, '+').replace(/_/g, '/');
    const padded =
        standard.length % 4 === 0
            ? standard
            : standard.padEnd(standard.length + (4 - (standard.length % 4)), '=');
    try {
        const binary = atob(padded);
        if (binary.length !== 16) {
            return null;
        }
        let hex = '';
        for (let i = 0; i < binary.length; i++) {
            hex += binary.charCodeAt(i).toString(16).padStart(2, '0');
        }
        return hex;
    } catch {
        return null;
    }
}
