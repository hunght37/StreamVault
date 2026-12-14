const DASH_SEPARATORS: [&str; 3] = [" - ", "- ", " -"];
const COLON_SEPARATOR: &str = ": ";

/// Strips leading country/provider prefix tags (e.g. `"US | CNN"` -> `"CNN"`,
/// `"UK - BBC One"` -> `"BBC One"`, `"|DE| ARD"` -> `"ARD"`).
pub fn strip_country_prefix(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let Some((index, len)) = find_tag_separator(trimmed) else {
        return trimmed.to_string();
    };

    let prefix = trimmed[..index].trim();
    let stripped = trimmed[index + len..].trim();
    if stripped.is_empty() {
        return trimmed.to_string();
    }

    if prefix.is_empty() {
        strip_country_prefix(stripped)
    } else {
        stripped.to_string()
    }
}

/// Settings-aware wrapper for channel name prefix stripping.
pub fn apply_channel_name_strip(name: Option<&str>, enabled: bool) -> String {
    let raw = name.unwrap_or("");
    if enabled {
        strip_country_prefix(raw)
    } else {
        raw.to_string()
    }
}

fn find_tag_separator(name: &str) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = name.find('|').map(|idx| (idx, 1));

    for sep in DASH_SEPARATORS
        .iter()
        .copied()
        .chain(std::iter::once(COLON_SEPARATOR))
    {
        let Some(idx) = name.find(sep) else {
            continue;
        };
        if best.is_some_and(|(best_idx, _)| best_idx <= idx) {
            continue;
        }
        let candidate = name[..idx].trim();
        let valid = if sep == COLON_SEPARATOR {
            is_colon_tag(candidate)
        } else {
            is_tag_prefix(candidate)
        };
        if valid {
            best = Some((idx, sep.len()));
        }
    }

    best
}

fn is_tag_seg(seg: &str, min_len: usize, max_len: usize) -> bool {
    if seg.len() < min_len || seg.len() > max_len {
        return false;
    }
    let mut has_upper_alpha = false;
    for b in seg.bytes() {
        if b.is_ascii_uppercase() {
            has_upper_alpha = true;
        } else if !(b.is_ascii_digit() || b == b'+') {
            return false;
        }
    }
    has_upper_alpha
}

fn is_colon_tag(s: &str) -> bool {
    is_tag_seg(s, 2, 3)
}

fn is_tag_prefix(s: &str) -> bool {
    if is_tag_seg(s, 2, 3) {
        return true;
    }
    let mut parts = s.split('-');
    let Some(first) = parts.next() else {
        return false;
    };
    let rest: Vec<&str> = parts.collect();
    if !(1..=2).contains(&rest.len()) {
        return false;
    }
    is_tag_seg(first, 2, 5) && rest.iter().all(|part| is_tag_seg(part, 2, 6))
}
