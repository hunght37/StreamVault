pub fn has_season_range_in_title(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'-' || raw[i..].starts_with('–') || raw[i..].starts_with('—') {
            let dash_len = if bytes[i] == b'-' { 1 } else { 3 };
            let left = lower[..i].trim_end();
            let right = lower[i + dash_len..].trim_start();
            let left_digits: String = left
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            let right_trimmed = right.strip_prefix('s').unwrap_or(right);
            let right_digits: String = right_trimmed
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();

            if (1..=2).contains(&left_digits.len()) && (1..=2).contains(&right_digits.len()) {
                if let (Ok(a), Ok(b)) = (left_digits.parse::<u32>(), right_digits.parse::<u32>()) {
                    if a > 0 && b > 0 && a != b {
                        let before_left = &left[..left.len() - left_digits.len()];
                        let after_right = &right_trimmed[right_digits.len()..];
                        if before_left.ends_with('s')
                            || contains_season_word(before_left)
                            || contains_season_word(after_right)
                        {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

fn contains_season_word(slice: &str) -> bool {
    let trimmed = slice.trim();
    ["season", "сезон", "staffel", "temporada", "saison"]
        .iter()
        .any(|w| trimmed.starts_with(w) || trimmed.ends_with(w) || trimmed.contains(w))
}

pub fn extract_season_from_title(raw: &str) -> Option<i32> {
    let lower = raw.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    for i in 0..tokens.len() {
        let tok = tokens[i];
        if let Some(rest) = tok.strip_prefix('s') {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if (1..=2).contains(&digits.len()) {
                if let Ok(n) = digits.parse::<i32>() {
                    if n >= 1 {
                        return Some(n);
                    }
                }
            }
        }
        if matches!(tok, "season" | "сезон" | "staffel" | "temporada" | "saison") {
            if let Some(next) = tokens.get(i + 1) {
                if (1..=2).contains(&next.len()) && next.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(n) = next.parse::<i32>() {
                        if n >= 1 {
                            return Some(n);
                        }
                    }
                }
            }
            if i > 0 {
                let num_part = tokens[i - 1]
                    .trim_end_matches("st")
                    .trim_end_matches("nd")
                    .trim_end_matches("rd")
                    .trim_end_matches("th");
                if (1..=2).contains(&num_part.len())
                    && num_part.chars().all(|c| c.is_ascii_digit())
                {
                    if let Ok(n) = num_part.parse::<i32>() {
                        if n >= 1 {
                            return Some(n);
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn resolve_enrichment_season_number(
    raw_title: &str,
    provider_season_number: i32,
    provider_season_count: usize,
) -> i32 {
    if provider_season_count == 1 {
        if let Some(from_title) = extract_season_from_title(raw_title) {
            if from_title != provider_season_number {
                return from_title;
            }
        }
    }
    provider_season_number
}

pub(crate) fn extract_first_number(s: &str) -> i32 {
    let digits: String = s
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().unwrap_or(0)
}
