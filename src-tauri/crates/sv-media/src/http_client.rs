use std::collections::BTreeMap;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue, LOCATION};
use reqwest::{Method, Response};
use sv_core::{
    assert_redirect_url_allowed, assert_remote_url_allowed, redact_error, sanitize_http_headers,
    AppError, UrlSafetyPolicy,
};

const MAX_REDIRECTS: usize = 10;

pub fn build_media_http_client(connect_timeout: Duration) -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(connect_timeout)
        .build()
        .map_err(|e| AppError::network(redact_error(&e.to_string())))
}

pub async fn send_with_validated_redirects(
    client: &reqwest::Client,
    method: Method,
    raw_url: &str,
    headers: Option<&BTreeMap<String, String>>,
    extra_headers: HeaderMap,
    policy: UrlSafetyPolicy,
) -> Result<Response, AppError> {
    let mut current_url = assert_remote_url_allowed(raw_url, &policy)?;
    let initial_origin = current_url.origin();
    let sanitized = headers.map(sanitize_http_headers).unwrap_or_default();

    for hop in 0..=MAX_REDIRECTS {
        let mut req = client.request(method.clone(), current_url.as_str());
        let same_origin = current_url.origin() == initial_origin;
        if same_origin {
            for (k, v) in &sanitized {
                if let (Ok(name), Ok(val)) = (
                    HeaderName::from_bytes(k.as_bytes()),
                    HeaderValue::from_str(v),
                ) {
                    req = req.header(name, val);
                }
            }
        }
        for (k, v) in &extra_headers {
            req = req.header(k, v);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AppError::network(redact_error(&e.to_string())))?;

        if resp.status().is_redirection() {
            if hop == MAX_REDIRECTS {
                return Err(AppError::network("Too many HTTP redirects"));
            }
            let Some(loc) = resp.headers().get(LOCATION).and_then(|v| v.to_str().ok()) else {
                return Ok(resp);
            };
            current_url = assert_redirect_url_allowed(&current_url, loc, &policy)?;
            continue;
        }

        return Ok(resp);
    }

    Err(AppError::network("Too many HTTP redirects"))
}
