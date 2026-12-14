export const INFOMIR_MAC_OUI = '00:1A:79';

export interface MacValidationResult {
    valid: boolean;
    normalized: string | null;
    isInfomirOui: boolean;
}

/**
 * Canonicalizes a Stalker MAC address to uppercase colon-separated `XX:XX:XX:XX:XX:XX`.
 * Returns `null` if the input does not contain exactly 12 hex digits.
 */
export function normalizeMacAddress(value: string): string | null {
    const digits = value.replace(/[\s:.-]/g, '').toUpperCase();
    if (!/^[0-9A-F]{12}$/.test(digits)) {
        return null;
    }
    return [
        digits.slice(0, 2),
        digits.slice(2, 4),
        digits.slice(4, 6),
        digits.slice(6, 8),
        digits.slice(8, 10),
        digits.slice(10, 12),
    ].join(':');
}

/**
 * Returns `true` when the normalized MAC sits in Infomir's `00:1A:79` OUI prefix.
 */
export function hasInfomirMacOui(value: string): boolean {
    const normalized = normalizeMacAddress(value);
    return normalized !== null && normalized.startsWith(`${INFOMIR_MAC_OUI}:`);
}

export function validateStalkerMac(value: string): MacValidationResult {
    const normalized = normalizeMacAddress(value);
    return {
        valid: normalized !== null,
        normalized,
        isInfomirOui: normalized !== null && normalized.startsWith(`${INFOMIR_MAC_OUI}:`),
    };
}
