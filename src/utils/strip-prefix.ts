const DASH_SEPARATORS = [' - ', '- ', ' -'] as const;
const COLON_SEPARATOR = ': ';

/**
 * Strips leading country/provider prefix tags (e.g. `"US | CNN"` -> `"CNN"`,
 * `"UK - BBC One"` -> `"BBC One"`, `"|DE| ARD"` -> `"ARD"`).
 * Matches `sv_parsers::m3u_utils::strip_country_prefix`.
 */
export function stripCountryPrefix(name: string): string {
    const trimmed = name.trim();
    if (!trimmed) {
        return '';
    }

    const match = findTagSeparator(trimmed);
    if (!match) {
        return trimmed;
    }

    const [index, len] = match;
    const prefix = trimmed.slice(0, index).trim();
    const stripped = trimmed.slice(index + len).trim();
    if (!stripped) {
        return trimmed;
    }

    if (!prefix) {
        return stripCountryPrefix(stripped);
    }
    return stripped;
}

export function applyChannelNameStrip(
    name: string | null | undefined,
    enabled: boolean
): string {
    const raw = name ?? '';
    return enabled ? stripCountryPrefix(raw) : raw;
}

function findTagSeparator(name: string): [number, number] | null {
    const pipeIdx = name.indexOf('|');
    let best: [number, number] | null = pipeIdx >= 0 ? [pipeIdx, 1] : null;

    for (const sep of [...DASH_SEPARATORS, COLON_SEPARATOR]) {
        const idx = name.indexOf(sep);
        if (idx < 0) {
            continue;
        }
        if (best && best[0] <= idx) {
            continue;
        }
        const candidate = name.slice(0, idx).trim();
        const valid =
            sep === COLON_SEPARATOR
                ? isColonTag(candidate)
                : isTagPrefix(candidate);
        if (valid) {
            best = [idx, sep.length];
        }
    }

    return best;
}

function isTagSeg(seg: string, minLen: number, maxLen: number): boolean {
    if (seg.length < minLen || seg.length > maxLen) {
        return false;
    }
    let hasUpperAlpha = false;
    for (let i = 0; i < seg.length; i++) {
        const code = seg.charCodeAt(i);
        if (code >= 65 && code <= 90) {
            hasUpperAlpha = true;
        } else if (!((code >= 48 && code <= 57) || code === 43)) {
            return false;
        }
    }
    return hasUpperAlpha;
}

function isColonTag(s: string): boolean {
    return isTagSeg(s, 2, 3);
}

function isTagPrefix(s: string): boolean {
    if (isTagSeg(s, 2, 3)) {
        return true;
    }
    const parts = s.split('-');
    if (parts.length < 2 || parts.length > 3) {
        return false;
    }
    const [first, ...rest] = parts;
    return (
        isTagSeg(first, 2, 5) && rest.every((part) => isTagSeg(part, 2, 6))
    );
}
