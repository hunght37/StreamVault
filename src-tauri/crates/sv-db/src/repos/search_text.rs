use std::collections::HashSet;

use sv_core::fold_search_text;
use unicode_normalization::UnicodeNormalization;

pub const MIN_COMPOUND_WORD_LENGTH: usize = 3;

pub fn escape_like_pattern(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    for ch in term.chars() {
        match ch {
            '%' | '_' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

pub fn escape_glob_pattern(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    for ch in term.chars() {
        match ch {
            '*' | '?' | '[' => {
                out.push('[');
                out.push(ch);
                out.push(']');
            }
            _ => out.push(ch),
        }
    }
    out
}

fn turkish_upper_i(s: &str) -> String {
    s.chars()
        .flat_map(|ch| {
            if ch == 'i' {
                vec!['İ']
            } else {
                ch.to_uppercase().collect::<Vec<_>>()
            }
        })
        .collect()
}

fn get_case_variants(value: &str) -> Vec<String> {
    let lower = value.to_lowercase();
    let folded = fold_search_text(value);
    let upper = value.to_uppercase();
    let mut title = String::new();
    let mut chars = value.chars();
    if let Some(first) = chars.next() {
        for uc in first.to_uppercase() {
            title.push(uc);
        }
        title.push_str(&chars.as_str().to_lowercase());
    }

    let mut set = HashSet::new();
    let mut out = Vec::new();
    let mut push = |s: String| {
        if !s.is_empty() && set.insert(s.clone()) {
            out.push(s);
        }
    };

    push(value.to_string());
    push(lower);
    push(folded.clone());
    push(upper);
    push(title);

    if folded.contains('i') {
        push(turkish_upper_i(&folded));
        let mut fc = folded.chars();
        if let Some(first) = fc.next() {
            let mut tr_title = if first == 'i' {
                "İ".to_string()
            } else {
                first.to_uppercase().collect()
            };
            tr_title.push_str(fc.as_str());
            push(tr_title);
        }
    }

    out
}

/// NFKD + strip combining marks U+0300..=U+036F + lowercase + non-alnum -> space.
pub fn normalize_search_match_text(value: &str) -> String {
    let stripped: String = value
        .nfkd()
        .filter(|&ch| !('\u{0300}'..='\u{036F}').contains(&ch))
        .flat_map(|ch| ch.to_lowercase())
        .collect();
    collapse_non_alnum(&stripped)
}

/// Lowercase -> NFC -> strip U+0300..=U+036F (via `fold_search_text`) + non-alnum -> space.
pub fn normalize_sql_search_text(value: &str) -> String {
    let folded = fold_search_text(value);
    collapse_non_alnum(&folded)
}

fn collapse_non_alnum(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

pub fn get_sql_search_token_groups(value: &str) -> Vec<Vec<String>> {
    let raw_norm = normalize_sql_search_text(value);
    let raw_tokens: Vec<&str> = raw_norm.split_whitespace().collect();
    let match_norm = normalize_search_match_text(value);
    let match_tokens: Vec<&str> = match_norm.split_whitespace().collect();
    let count = raw_tokens.len().max(match_tokens.len());

    let mut groups = Vec::with_capacity(count);
    for i in 0..count {
        let mut group = Vec::new();
        if let Some(&rt) = raw_tokens.get(i) {
            if !rt.is_empty() {
                group.push(rt.to_string());
            }
        }
        if let Some(&mt) = match_tokens.get(i) {
            if !mt.is_empty() && !group.iter().any(|g| g == mt) {
                group.push(mt.to_string());
            }
        }
        if !group.is_empty() {
            groups.push(group);
        }
    }
    groups
}

pub fn is_short_search_token_group(tokens: &[String]) -> bool {
    tokens.iter().any(|t| t.chars().count() <= 2)
}

pub fn should_use_content_title_prefix_index(search_term: &str) -> bool {
    get_sql_search_token_groups(search_term)
        .first()
        .is_some_and(|first| is_short_search_token_group(first))
}

fn quote_fts_token(token: &str) -> String {
    format!("\"{}\"", token.replace('"', "\"\""))
}

pub fn build_content_title_fts_match_query(search_term: &str) -> String {
    get_sql_search_token_groups(search_term)
        .into_iter()
        .filter_map(|tokens| {
            let quoted: Vec<String> = tokens
                .into_iter()
                .filter(|t| t.chars().count() >= MIN_COMPOUND_WORD_LENGTH)
                .map(|t| quote_fts_token(&t))
                .collect();
            match quoted.len() {
                0 => None,
                1 => quoted.into_iter().next(),
                _ => Some(format!("({})", quoted.join(" OR "))),
            }
        })
        .collect::<Vec<_>>()
        .join(" AND ")
}

pub fn should_use_content_title_fts(search_term: &str) -> bool {
    !should_use_content_title_prefix_index(search_term)
        && !build_content_title_fts_match_query(search_term).is_empty()
}

fn trim_edge_punctuation(word: &str) -> &str {
    word.trim_matches(|ch: char| !ch.is_alphanumeric())
}

fn has_inner_punctuation(word: &str) -> bool {
    word.chars().any(|ch| !ch.is_alphanumeric())
}

pub fn get_compound_search_words(value: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut words = Vec::new();
    for raw in value.split_whitespace() {
        let word = trim_edge_punctuation(raw);
        if word.chars().count() >= MIN_COMPOUND_WORD_LENGTH
            && has_inner_punctuation(word)
            && seen.insert(word.to_string())
        {
            words.push(word.to_string());
        }
    }
    words
}

#[derive(Debug, Clone)]
pub struct SearchWordPlan {
    pub compound: Option<String>,
    pub token_groups: Vec<Vec<String>>,
}

pub fn get_search_word_plans(value: &str) -> Vec<SearchWordPlan> {
    let mut plans = Vec::new();
    for raw in value.split_whitespace() {
        let word = trim_edge_punctuation(raw);
        if word.is_empty() {
            continue;
        }
        let token_groups = get_sql_search_token_groups(word);
        if token_groups.is_empty() {
            continue;
        }
        let is_compound = word.chars().count() >= MIN_COMPOUND_WORD_LENGTH
            && has_inner_punctuation(word);
        plans.push(SearchWordPlan {
            compound: if is_compound {
                Some(word.to_string())
            } else {
                None
            },
            token_groups,
        });
    }
    plans
}

pub fn get_compound_residual_token_groups(value: &str) -> Vec<Vec<String>> {
    get_search_word_plans(value)
        .into_iter()
        .filter(|p| p.compound.is_none())
        .flat_map(|p| p.token_groups)
        .collect()
}

fn get_compound_word_variants(word: &str) -> Vec<String> {
    let stripped: String = word
        .nfkd()
        .filter(|&ch| !('\u{0300}'..='\u{036F}').contains(&ch))
        .collect();
    let mut out = Vec::new();
    for candidate in [word.to_string(), stripped] {
        if candidate.chars().count() >= MIN_COMPOUND_WORD_LENGTH
            && !out.contains(&candidate)
        {
            out.push(candidate);
        }
    }
    out
}

pub fn build_compound_fts_match_query(search_term: &str) -> String {
    get_compound_search_words(search_term)
        .into_iter()
        .filter_map(|word| {
            let mut variants = Vec::new();
            for v in get_compound_word_variants(&word) {
                let folded = fold_search_text(&v);
                if !variants.contains(&folded) {
                    variants.push(folded);
                }
            }
            let quoted: Vec<String> = variants.into_iter().map(|v| quote_fts_token(&v)).collect();
            match quoted.len() {
                0 => None,
                1 => quoted.into_iter().next(),
                _ => Some(format!("({})", quoted.join(" OR "))),
            }
        })
        .collect::<Vec<_>>()
        .join(" AND ")
}

pub fn build_like_patterns(term: &str, prefix_only: bool) -> Vec<String> {
    let mut variants = HashSet::new();
    let mut sources = vec![term.to_string()];
    for group in get_sql_search_token_groups(term) {
        sources.extend(group);
    }
    for src in sources {
        let trimmed = src.trim();
        if trimmed.is_empty() {
            continue;
        }
        for v in get_case_variants(trimmed) {
            variants.insert(v);
        }
    }
    variants
        .into_iter()
        .map(|v| {
            let esc = escape_like_pattern(&v);
            if prefix_only {
                format!("{esc}%")
            } else {
                format!("%{esc}%")
            }
        })
        .collect()
}

pub fn build_compound_like_patterns(word: &str) -> Vec<String> {
    let mut variants = HashSet::new();
    for v in get_compound_word_variants(word) {
        for cv in get_case_variants(&v) {
            variants.insert(cv);
        }
    }
    variants
        .into_iter()
        .map(|v| format!("%{}%", escape_like_pattern(&v)))
        .collect()
}

pub fn build_glob_prefix_patterns(token: &str) -> Vec<String> {
    let mut variants = HashSet::new();
    let mut sources = vec![token.to_string()];
    for group in get_sql_search_token_groups(token) {
        sources.extend(group);
    }
    for src in sources {
        for cv in get_case_variants(&src) {
            variants.insert(cv);
        }
    }
    variants
        .into_iter()
        .map(|v| format!("{}*", escape_glob_pattern(&v)))
        .collect()
}

/// Scores how well `value` matches `search_term` (lower = better, `None` = no match).
pub fn score_search_text_match(value: &str, search_term: &str) -> Option<u32> {
    let candidate_text = normalize_search_match_text(value);
    let search_text = normalize_search_match_text(search_term);
    if candidate_text.is_empty() || search_text.is_empty() {
        return None;
    }

    let search_tokens: Vec<&str> = search_text.split(' ').collect();
    let candidate_tokens: Vec<&str> = candidate_text.split(' ').collect();
    let first_search_token = search_tokens[0];

    if first_search_token.chars().count() <= 2 && !candidate_text.starts_with(first_search_token) {
        if search_tokens.len() > 1
            && format!(" {candidate_text} ").contains(&format!(" {search_text} "))
        {
            return Some(40);
        }
        return None;
    }

    if candidate_text == search_text {
        return Some(0);
    }
    if candidate_text.starts_with(&search_text)
        && (search_tokens.len() > 1 || first_search_token.chars().count() <= 2)
    {
        return Some(10);
    }
    if candidate_tokens.iter().any(|t| t.starts_with(&search_text)) {
        return Some(20);
    }
    if search_tokens
        .iter()
        .all(|st| candidate_tokens.iter().any(|ct| ct.starts_with(st)))
    {
        return Some(30);
    }
    if candidate_text.contains(&search_text) {
        return Some(40);
    }
    if search_tokens.iter().all(|st| candidate_text.contains(st)) {
        return Some(50);
    }

    None
}
