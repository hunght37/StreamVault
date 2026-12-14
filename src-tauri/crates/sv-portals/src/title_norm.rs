use unicode_normalization::UnicodeNormalization;

use crate::title_norm_tags::{
    extract_leading_tag, is_known_prefix_tag, strip_trailing_tags, strip_wrapped_tag_prefix,
    QUALITY_TAGS,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NormalizedTitleKeys {
    pub exact: String,
    pub base: String,
    pub trailing_year: Option<i32>,
}

pub fn normalize_title_keys(raw: Option<&str>) -> NormalizedTitleKeys {
    let Some(raw_str) = raw else {
        return NormalizedTitleKeys::default();
    };
    if raw_str.trim().is_empty() {
        return NormalizedTitleKeys::default();
    }
    let without_wrapped = strip_wrapped_tag_prefix(raw_str);
    let without_brackets = strip_bracket_groups(&without_wrapped);
    let cleaned = normalize_after_leading_tag(&without_brackets);

    let exact = strip_trailing_season(&cleaned);
    let (without_year, trailing_year) = strip_trailing_year(&cleaned);
    if trailing_year.is_none() || without_year.is_empty() {
        return NormalizedTitleKeys {
            base: exact.clone(),
            exact,
            trailing_year: None,
        };
    }

    NormalizedTitleKeys {
        exact,
        base: strip_trailing_season(&without_year),
        trailing_year,
    }
}

pub fn normalize_title(raw: Option<&str>) -> String {
    normalize_title_keys(raw).base
}

pub fn release_tag_year(raw_title: Option<&str>) -> Option<i32> {
    let raw = raw_title?;
    if let Some(y) = extract_bracketed_year(raw) {
        return Some(y);
    }
    normalize_title_keys(Some(raw)).trailing_year
}

fn strip_bracket_groups(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let close = match chars[i] {
            '[' => Some(']'),
            '(' => Some(')'),
            '{' => Some('}'),
            _ => None,
        };
        if let Some(target) = close {
            if let Some(rel) = chars[i + 1..].iter().position(|&c| c == target || c == chars[i]) {
                if chars[i + 1 + rel] == target {
                    out.push(' ');
                    i = i + 1 + rel + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn normalize_after_leading_tag(input: &str) -> String {
    let Some((token, remainder)) = extract_leading_tag(input) else {
        return normalize_rest(input);
    };
    let stripped = normalize_rest(remainder);
    let without_season = strip_trailing_season(&stripped);
    if without_season.chars().any(|c| c.is_alphabetic()) || is_known_prefix_tag(token) {
        stripped
    } else {
        normalize_rest(input)
    }
}

fn normalize_rest(input: &str) -> String {
    let without_tags = strip_trailing_tags(input);
    let mut folded = String::with_capacity(without_tags.len());
    for ch in without_tags.nfd() {
        if (0x0300..=0x036F).contains(&(ch as u32)) {
            continue;
        }
        for lower in ch.to_lowercase() {
            folded.push(if lower == 'ς' { 'σ' } else { lower });
        }
    }
    let spaced: String = folded
        .chars()
        .map(|ch| if ch.is_alphanumeric() { ch } else { ' ' })
        .collect();
    spaced
        .split_whitespace()
        .filter(|tok| !QUALITY_TAGS.contains(&tok.to_ascii_lowercase().as_str()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_trailing_season(input: &str) -> String {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    if tokens.is_empty() {
        return String::new();
    }
    let last = *tokens.last().unwrap_or(&"");
    let drop_count = if tokens.len() >= 2 && is_season_s_token(last) {
        1
    } else if tokens.len() >= 2 && is_season_word_with_digits(last) {
        1
    } else if tokens.len() >= 3
        && is_season_word(tokens[tokens.len() - 2])
        && is_one_or_two_digits(last)
    {
        2
    } else if tokens.len() >= 3
        && is_one_or_two_digits(tokens[tokens.len() - 2])
        && is_season_word(last)
    {
        2
    } else if tokens.len() >= 4
        && is_one_or_two_digits(tokens[tokens.len() - 3])
        && is_ordinal_suffix(tokens[tokens.len() - 2])
        && is_season_word(last)
    {
        3
    } else {
        0
    };
    if drop_count > 0 && drop_count < tokens.len() {
        tokens[..tokens.len() - drop_count].join(" ")
    } else {
        input.to_string()
    }
}

fn is_season_s_token(tok: &str) -> bool {
    tok.strip_prefix('s')
        .is_some_and(|r| (1..=2).contains(&r.len()) && r.chars().all(|c| c.is_ascii_digit()))
}

fn is_season_word(tok: &str) -> bool {
    matches!(tok, "season" | "сезон" | "staffel" | "temporada" | "saison")
}

fn is_season_word_with_digits(tok: &str) -> bool {
    ["season", "сезон", "staffel", "temporada", "saison"]
        .iter()
        .any(|word| {
            tok.strip_prefix(word).is_some_and(|r| {
                (1..=2).contains(&r.len()) && r.chars().all(|c| c.is_ascii_digit())
            })
        })
}

fn is_one_or_two_digits(tok: &str) -> bool {
    (1..=2).contains(&tok.len()) && tok.chars().all(|c| c.is_ascii_digit())
}

fn is_ordinal_suffix(tok: &str) -> bool {
    matches!(tok, "st" | "nd" | "rd" | "th" | "й" | "и" | "я" | "ой" | "ои")
}

fn strip_trailing_year(input: &str) -> (String, Option<i32>) {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    if tokens.len() < 2 {
        return (input.to_string(), None);
    }
    let last = tokens[tokens.len() - 1];
    if last.len() == 4 && (last.starts_with("19") || last.starts_with("20")) {
        if let Ok(year) = last.parse::<i32>() {
            return (tokens[..tokens.len() - 1].join(" "), Some(year));
        }
    }
    (input.to_string(), None)
}

fn extract_bracketed_year(raw: &str) -> Option<i32> {
    let bytes = raw.as_bytes();
    for i in 0..bytes.len() {
        let close = match bytes[i] {
            b'(' => b')',
            b'[' => b']',
            b'{' => b'}',
            _ => continue,
        };
        if let Some(rel) = bytes[i + 1..].iter().position(|&b| b == close) {
            let inner = raw[i + 1..i + 1 + rel].trim();
            if inner.len() == 4 && (inner.starts_with("19") || inner.starts_with("20")) {
                if let Ok(year) = inner.parse::<i32>() {
                    return Some(year);
                }
            }
        }
    }
    None
}
