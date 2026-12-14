pub(crate) const PIPE_LOOKALIKES: [char; 12] = [
    '|', '¦', '│', '┃', '❘', '∣', '⏐', '⎪', '︱', '︳', '丨', '｜',
];

pub(crate) const QUALITY_TAGS: &[&str] = &[
    "4k", "uhd", "fhd", "hd", "sd", "hdr", "hevc", "h264", "h265", "x264", "x265", "480p",
    "720p", "1080p", "2160p", "multi", "multisub", "vostfr", "vf", "dubbed",
];

pub(crate) const TRAILING_TAG_VOCAB: &[&str] = &[
    "AF", "AL", "ALB", "AR", "BY", "DE", "DUB", "EN", "ENG", "ES", "ESP", "EXYU", "FR", "FRA",
    "GE", "GR", "HU", "IN", "IR", "IS", "IT", "ITA", "KA", "KU", "LAT", "ML", "MSUB", "MULTI",
    "NL", "PL", "PT", "RO", "RU", "SC", "SE", "SUB", "SUBS", "SW", "TA", "TL", "TR", "TUR",
];

pub(crate) const PREFIX_ONLY_TAG_VOCAB: &[&str] = &[
    "AMZ", "BG", "BL", "BN", "BR", "CA", "CH", "CN", "D+", "DK", "EU", "EX", "ID", "IL", "ISR",
    "JP", "KD", "KN", "KO", "LA", "LT", "MA", "MY", "NF", "NRC", "OSN", "P+", "PH", "PK", "QC",
    "QFR", "SO", "SOM", "STH", "TG", "TH", "TM", "TOD", "TOP", "VO", "VP",
];

pub(crate) fn is_pipe(c: char) -> bool {
    PIPE_LOOKALIKES.contains(&c)
}

pub(crate) fn strip_wrapped_tag_prefix(input: &str) -> String {
    let trimmed = input.trim_start();
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return input.to_string();
    };
    if !is_pipe(first) {
        return input.to_string();
    }
    let rest = chars.as_str();
    if let Some((end_idx, pipe_ch)) = rest.char_indices().find(|&(_, c)| is_pipe(c)) {
        let inner = &rest[..end_idx];
        let valid_len = (2..=5).contains(&inner.len());
        let valid_chars = inner
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '+');
        let has_letter = inner.chars().any(|c| c.is_ascii_uppercase());
        if valid_len && valid_chars && has_letter {
            return rest[end_idx + pipe_ch.len_utf8()..]
                .trim_start()
                .to_string();
        }
    }
    input.to_string()
}

pub(crate) fn extract_leading_tag(input: &str) -> Option<(&str, &str)> {
    let mut sep_pos = None;
    for (idx, c) in input.char_indices() {
        if idx > 24 {
            break;
        }
        if is_pipe(c) {
            sep_pos = Some((idx, c.len_utf8(), 'p'));
            break;
        }
        if c == ':' && input[idx + 1..].starts_with(char::is_whitespace) {
            sep_pos = Some((idx, 1, 'c'));
            break;
        }
        if c == '-'
            && idx > 0
            && input[..idx].ends_with(char::is_whitespace)
            && input[idx + 1..].starts_with(char::is_whitespace)
        {
            sep_pos = Some((idx, 1, 'd'));
            break;
        }
    }
    let (sep_idx, sep_len, kind) = sep_pos?;
    let token = input[..sep_idx].trim();
    if token.is_empty() {
        return None;
    }
    let segments: Vec<&str> = token.split('-').collect();
    if segments.len() > 3 || (kind == 'c' && segments.len() > 1) {
        return None;
    }
    let max_first = if kind == 'p' { 5 } else { 3 };
    for (i, seg) in segments.iter().enumerate() {
        let max = if i == 0 && segments.len() == 1 {
            max_first
        } else if i == 0 {
            5
        } else {
            6
        };
        if !(2..=max).contains(&seg.len())
            || !seg
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '+')
            || !seg.chars().any(|c| c.is_ascii_uppercase())
        {
            return None;
        }
    }
    Some((token, input[sep_idx + sep_len..].trim_start()))
}

pub(crate) fn is_known_prefix_tag(token: &str) -> bool {
    let upper = token.to_ascii_uppercase();
    let is_known = |v: &str| {
        TRAILING_TAG_VOCAB.contains(&v)
            || PREFIX_ONLY_TAG_VOCAB.contains(&v)
            || QUALITY_TAGS.contains(&v.to_ascii_lowercase().as_str())
    };
    if is_known(&upper) {
        return true;
    }
    upper.split_once('-').is_some_and(|(head, _)| is_known(head))
}

pub(crate) fn strip_trailing_tags(input: &str) -> String {
    let mut cur = input.to_string();
    for _ in 0..3 {
        let next = strip_trailing_tag_once(&cur);
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

fn strip_trailing_tag_once(input: &str) -> String {
    let trimmed = input.trim_end();
    let has_lower = trimmed.chars().any(|c| c.is_lowercase());

    for sep in ["--", "––"] {
        if let Some(pos) = trimmed.rfind(sep) {
            let tail = &trimmed[pos + sep.len()..];
            if (2..=5).contains(&tail.len()) && tail.chars().all(|c| c.is_ascii_alphabetic()) {
                return trimmed[..pos].trim_end().to_string();
            }
        }
    }

    if let Some(pos) = trimmed.rfind('_') {
        if trimmed.find('_') == Some(pos) {
            let tail = &trimmed[pos + 1..];
            if (2..=5).contains(&tail.len())
                && tail.chars().all(|c| c.is_ascii_alphabetic())
                && is_joined_tag(tail)
            {
                return trimmed[..pos].trim_end().to_string();
            }
        }
    }

    if has_lower {
        if let Some(pos) = trimmed.rfind('-') {
            let tail = &trimmed[pos + 1..];
            if (2..=5).contains(&tail.len())
                && tail.chars().all(|c| c.is_ascii_alphabetic())
                && is_joined_tag(tail)
            {
                return trimmed[..pos].trim_end().to_string();
            }
        }
        if let Some(pos) = trimmed.rfind(char::is_whitespace) {
            let tail = &trimmed[pos + 1..];
            if (2..=5).contains(&tail.len())
                && tail.chars().all(|c| c.is_ascii_uppercase())
                && TRAILING_TAG_VOCAB.contains(&tail)
            {
                return trimmed[..pos].trim_end().to_string();
            }
        }
    }

    trimmed.to_string()
}

fn is_joined_tag(token: &str) -> bool {
    let upper = token.to_ascii_uppercase();
    let case_uniform =
        token == token.to_ascii_lowercase() || token == token.to_ascii_uppercase();
    TRAILING_TAG_VOCAB.contains(&upper.as_str()) && upper != "IN" && case_uniform
}
