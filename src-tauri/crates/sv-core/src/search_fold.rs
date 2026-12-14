use unicode_normalization::UnicodeNormalization;

/// Locale-invariant case fold matching `search-text-fold.util.ts`.
///
/// 1. Printable ASCII (`0x20..=0x7E`) uses an allocation-lean ASCII lowercase fast path.
/// 2. General Unicode lowercases via `char::to_lowercase()`, normalizes to NFC,
///    and strips leftover combining diacritical marks in `U+0300..=U+036F`.
///    This ensures Turkish `"İnşaat"` (`U+0130` -> `i` + `U+0307`) matches `"inşaat"`,
///    and `"Amélie"` / `"Ame\u{0301}lie"` both fold to NFC `"amélie"`.
pub fn fold_search_text(input: &str) -> String {
    if input.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        return input.to_ascii_lowercase();
    }

    let lowered: String = input.chars().flat_map(|ch| ch.to_lowercase()).collect();
    lowered
        .nfc()
        .filter(|&ch| !('\u{0300}'..='\u{036F}').contains(&ch))
        .collect()
}
