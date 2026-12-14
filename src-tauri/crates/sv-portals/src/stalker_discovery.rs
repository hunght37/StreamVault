use serde_json::Value;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StalkerAuthFailureBody {
    AuthorizationFailed,
    AccessDenied,
    UnauthorizedRequest,
}

impl StalkerAuthFailureBody {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AuthorizationFailed => "Authorization failed.",
            Self::AccessDenied => "Access denied.",
            Self::UnauthorizedRequest => "Unauthorized request.",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StalkerProbeClassification {
    Data,
    AuthRequired,
    PortalPageRedirect(String),
    NotAPortal,
}

/// Classifies HTTP 200 bare plain-text auth failure bodies (`<= 64` chars):
/// `Authorization failed.` (with optional trailing digits), `Access denied.`, `Unauthorized request.`.
pub fn classify_stalker_auth_failure_body(body: &str) -> Option<StalkerAuthFailureBody> {
    let trimmed = body.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return None;
    }
    let collapsed: String = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();

    if let Some(rest) = collapsed.strip_prefix("authorization failed") {
        let stripped = rest.trim_start_matches(['.', '!']).trim();
        if stripped.is_empty() || stripped.chars().all(|c| c.is_ascii_digit()) {
            return Some(StalkerAuthFailureBody::AuthorizationFailed);
        }
    }
    if let Some(rest) = collapsed.strip_prefix("access denied") {
        if rest.chars().all(|c| c == '.' || c == '!') {
            return Some(StalkerAuthFailureBody::AccessDenied);
        }
    }
    if let Some(rest) = collapsed.strip_prefix("unauthorized request") {
        if rest.chars().all(|c| c == '.' || c == '!') {
            return Some(StalkerAuthFailureBody::UnauthorizedRequest);
        }
    }
    None
}

pub fn is_stalker_json_auth_failure_phrase(phrase: &str) -> bool {
    let trimmed = phrase.trim();
    if trimmed.is_empty() || trimmed.len() > 200 {
        return false;
    }
    let collapsed: String = trimmed
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();

    collapsed.contains("authorization failed")
        || collapsed.contains("access denied")
        || collapsed.contains("unauthorized request")
        || collapsed.contains("auth failed")
        || collapsed.contains("invalid token")
        || collapsed.contains("authorization")
        || has_word_unauthorized(&collapsed)
}

fn has_word_unauthorized(lower: &str) -> bool {
    lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w == "unauthorized")
}

/// Detects auth failures across plain-text bodies and `{js: "..." | {error|msg}}` envelopes.
pub fn is_stalker_auth_failure_body_or_json(raw_body: &str) -> bool {
    if classify_stalker_auth_failure_body(raw_body).is_some() {
        return true;
    }
    if let Ok(val) = serde_json::from_str::<Value>(raw_body) {
        return is_stalker_auth_failure_value(&val);
    }
    false
}

pub fn is_stalker_auth_failure_value(val: &Value) -> bool {
    if let Some(s) = val.as_str() {
        return classify_stalker_auth_failure_body(s).is_some();
    }
    let Some(js) = val.get("js") else {
        return false;
    };
    if let Some(s) = js.as_str() {
        return classify_stalker_auth_failure_body(s).is_some()
            || is_stalker_json_auth_failure_phrase(s);
    }
    if let Some(obj) = js.as_object() {
        for key in ["error", "msg"] {
            if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
                if is_stalker_json_auth_failure_phrase(s) {
                    return true;
                }
            }
        }
    }
    false
}

/// Detects HTML landing-page redirects ending in `/c`, `/c/`, or `/c/index.html`.
pub fn detect_stalker_portal_page_redirect(body: &str, final_url: &str) -> Option<String> {
    if !starts_with_html(body) {
        return None;
    }
    let parsed = Url::parse(final_url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let path = parsed.path();
    let is_c_page = path.eq_ignore_ascii_case("/c")
        || path.eq_ignore_ascii_case("/c/")
        || ends_with_ci(path, "/c")
        || ends_with_ci(path, "/c/")
        || ends_with_ci(path, "/c/index.html")
        || ends_with_ci(path, "/c/index.htm");
    if !is_c_page {
        return None;
    }
    let origin = parsed.origin().ascii_serialization();
    Some(format!("{origin}{path}"))
}

fn starts_with_html(body: &str) -> bool {
    let mut rest = body.trim_start();
    while let Some(after) = rest.strip_prefix("<!--") {
        let Some(end) = after.find("-->") else {
            return false;
        };
        rest = after[end + 3..].trim_start();
    }
    let lower = rest.get(..20).unwrap_or(rest).to_ascii_lowercase();
    lower.starts_with("<!doctype html")
        || lower.starts_with("<html")
        || lower.starts_with("<head")
        || lower.starts_with("<body")
        || lower.starts_with("<title")
        || lower.starts_with("<meta")
        || lower.starts_with("<script")
}

pub fn normalize_stalker_portal_input_url(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parsed = Url::parse(trimmed).ok()?;
    parsed.set_query(None);
    parsed.set_fragment(None);
    let clean_path = parsed.path().trim_end_matches('/').to_string();
    parsed.set_path(&clean_path);
    Some(parsed.to_string())
}

pub fn build_stalker_endpoint_candidates(raw_url: &str) -> Vec<String> {
    let Some(normalized) = normalize_stalker_portal_input_url(raw_url) else {
        return Vec::new();
    };
    let Ok(parsed) = Url::parse(&normalized) else {
        return Vec::new();
    };
    let path = parsed.path().trim_end_matches('/');
    let make_candidate = |cand_path: &str| {
        let mut u = parsed.clone();
        u.set_path(cand_path);
        u.to_string()
    };

    let mut candidates = Vec::new();
    let is_php = ends_with_ci(path, ".php");
    if is_php {
        candidates.push(make_candidate(path));
    }

    let base = if is_php {
        let mut b = path.to_string();
        if ends_with_ci(&b, "/portal.php") {
            b.truncate(b.len() - "/portal.php".len());
        } else if ends_with_ci(&b, "/server/load.php") {
            b.truncate(b.len() - "/server/load.php".len());
        } else if let Some(slash) = b.rfind('/') {
            b.truncate(slash);
        } else {
            b.clear();
        }
        b
    } else if ends_with_ci(path, "/c") {
        path[..path.len() - 2].to_string()
    } else {
        path.to_string()
    };

    for next in [
        make_candidate(&format!("{base}/portal.php")),
        make_candidate(&format!("{base}/server/load.php")),
    ] {
        if !candidates.contains(&next) {
            candidates.push(next);
        }
    }

    let lower_base = base.to_ascii_lowercase();
    if !lower_base.ends_with("/stalker_portal") && !lower_base.contains("/stalker_portal/") {
        let next = make_candidate(&format!("{base}/stalker_portal/server/load.php"));
        if !candidates.contains(&next) {
            candidates.push(next);
        }
    }

    candidates
}

pub fn build_stalker_portal_page_candidates(page_url: &str) -> Vec<String> {
    let Some(normalized) = normalize_stalker_portal_input_url(page_url) else {
        return Vec::new();
    };
    let Ok(mut parsed) = Url::parse(&normalized) else {
        return Vec::new();
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return Vec::new();
    }
    let mut page_dir = parsed.path().to_string();
    if ends_with_ci(&page_dir, "/index.html") {
        page_dir.truncate(page_dir.len() - "/index.html".len());
    } else if ends_with_ci(&page_dir, "/index.htm") {
        page_dir.truncate(page_dir.len() - "/index.htm".len());
    }
    if !ends_with_ci(&page_dir, "/c") {
        return Vec::new();
    }

    parsed.set_path(&page_dir);
    let mut sibling = parsed.clone();
    sibling.set_path(&format!("{}/server/load.php", &page_dir[..page_dir.len() - 2]));

    let mut out = vec![sibling.to_string()];
    for cand in build_stalker_endpoint_candidates(parsed.as_str()) {
        if !out.contains(&cand) {
            out.push(cand);
        }
    }
    out
}

pub fn classify_stalker_probe_response(body: &str, final_url: &str) -> StalkerProbeClassification {
    if let Some(page_url) = detect_stalker_portal_page_redirect(body, final_url) {
        return StalkerProbeClassification::PortalPageRedirect(page_url);
    }
    if body.trim().is_empty() || is_stalker_auth_failure_body_or_json(body) {
        return StalkerProbeClassification::AuthRequired;
    }
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if let Some(js) = val.get("js") {
            if js.is_array() {
                return StalkerProbeClassification::Data;
            }
            if let Some(obj) = js.as_object() {
                if obj.get("data").is_some_and(Value::is_array) && obj.get("error").is_none() {
                    return StalkerProbeClassification::Data;
                }
            }
        }
    }
    StalkerProbeClassification::NotAPortal
}

pub fn is_full_stalker_portal_url(url: &str) -> bool {
    url.contains("/stalker_portal") || url.contains("/server/load.php")
}

fn ends_with_ci(s: &str, suffix: &str) -> bool {
    s.len() >= suffix.len() && s[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}
