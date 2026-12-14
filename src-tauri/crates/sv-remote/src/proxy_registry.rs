use std::collections::{BTreeMap, HashMap, VecDeque};

use axum::http::{HeaderMap, HeaderName, HeaderValue};
use rand::rngs::OsRng;
use rand::RngCore;

const MAX_REGISTERED_STREAMS: usize = 512;

#[derive(Debug, Clone)]
struct RegisteredStream {
    target_url: String,
    headers: BTreeMap<String, String>,
}

#[derive(Default)]
pub(crate) struct StreamRegistry {
    by_sid: HashMap<String, RegisteredStream>,
    sid_order: VecDeque<String>,
    by_url: HashMap<String, BTreeMap<String, String>>,
    url_order: VecDeque<String>,
}

impl StreamRegistry {
    pub(crate) fn register(
        &mut self,
        target_url: &str,
        headers: BTreeMap<String, String>,
    ) -> String {
        let sid = generate_hex_token(12);
        while self.by_sid.len() >= MAX_REGISTERED_STREAMS {
            if let Some(oldest) = self.sid_order.pop_front() {
                self.by_sid.remove(&oldest);
            } else {
                break;
            }
        }
        self.sid_order.push_back(sid.clone());
        self.by_sid.insert(
            sid.clone(),
            RegisteredStream {
                target_url: target_url.to_string(),
                headers: headers.clone(),
            },
        );

        if !self.by_url.contains_key(target_url) {
            while self.by_url.len() >= MAX_REGISTERED_STREAMS {
                if let Some(oldest) = self.url_order.pop_front() {
                    self.by_url.remove(&oldest);
                } else {
                    break;
                }
            }
            self.url_order.push_back(target_url.to_string());
        }
        self.by_url.insert(target_url.to_string(), headers);
        sid
    }

    pub(crate) fn resolve(
        &self,
        sid: Option<&str>,
        target_url: &str,
    ) -> BTreeMap<String, String> {
        if let Some(stream_id) = sid {
            if let Some(entry) = self.by_sid.get(stream_id) {
                if entry.target_url == target_url {
                    return entry.headers.clone();
                }
            }
            return BTreeMap::new();
        }
        self.by_url.get(target_url).cloned().unwrap_or_default()
    }
}

pub(crate) fn copy_safe_response_headers(
    src: &reqwest::header::HeaderMap,
    dst: &mut HeaderMap,
) {
    const ALLOWED_RESPONSE_HEADERS: [&str; 7] = [
        "content-type",
        "content-length",
        "content-range",
        "accept-ranges",
        "etag",
        "last-modified",
        "cache-control",
    ];
    for name in ALLOWED_RESPONSE_HEADERS {
        if let Some(val) = src.get(name) {
            if let (Ok(hname), Ok(hval)) = (
                HeaderName::from_bytes(name.as_bytes()),
                HeaderValue::from_bytes(val.as_bytes()),
            ) {
                dst.insert(hname, hval);
            }
        }
    }
}

pub(crate) fn apply_cors_headers(headers: &mut HeaderMap) {
    headers.insert("access-control-allow-origin", HeaderValue::from_static("*"));
    headers.insert(
        "access-control-allow-methods",
        HeaderValue::from_static("GET, HEAD, OPTIONS"),
    );
    headers.insert(
        "access-control-allow-headers",
        HeaderValue::from_static("Range, Content-Type"),
    );
    headers.insert(
        "access-control-expose-headers",
        HeaderValue::from_static("Content-Length, Content-Range, Accept-Ranges"),
    );
}

pub(crate) fn generate_hex_token(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    OsRng.fill_bytes(&mut buf);
    let mut hex = String::with_capacity(num_bytes * 2);
    for b in buf {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

pub(crate) fn constant_time_eq(a: &str, b: &str) -> bool {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    if a_bytes.len() != b_bytes.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a_bytes.iter().zip(b_bytes.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
