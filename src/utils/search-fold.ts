/**
 * Locale-invariant case fold matching `sv_core::search_fold::fold_search_text`:
 * 1. Printable ASCII fast path (`0x20..=0x7E`): `.toLowerCase()`
 * 2. General Unicode: lowercases, normalizes to NFC, and strips combining
 *    diacritical marks in `U+0300..=U+036F`.
 * Ensures Turkish `"İnşaat"` (`U+0130` -> `i` + `U+0307`) matches `"inşaat"`,
 * while preserving precomposed letters (`ç`, `ş`, `ü`, `é`, `ё`, `й`).
 */
const PRINTABLE_ASCII_RE = /^[\x20-\x7e]*$/;
const COMBINING_DIACRITICAL_RE = /[\u0300-\u036f]/g;

export function foldSearchText(input: string): string {
    if (!input) {
        return '';
    }
    if (PRINTABLE_ASCII_RE.test(input)) {
        return input.toLowerCase();
    }
    return input
        .toLowerCase()
        .normalize('NFC')
        .replace(COMBINING_DIACRITICAL_RE, '');
}
