use std::collections::BTreeMap;

use serde_json::Value;
use sv_core::{AppError, StalkerAccountInfo};

use crate::http::PortalCancelToken;
use crate::stalker::{normalize_watchdog_seconds, val_as_i64, StalkerClient};
use crate::stalker_discovery::{
    build_stalker_endpoint_candidates, build_stalker_portal_page_candidates,
    classify_stalker_probe_response, StalkerProbeClassification,
};
use crate::stalker_identity::{normalize_mac, STALKER_STB_PROFILE_PARAMS};
use crate::stalker_types::{StalkerAuthResult, StalkerConfig, StalkerDiscoveryResult};
use crate::stalker_wire::generate_prehash;

impl StalkerClient {
    pub async fn discover(
        &self,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<StalkerDiscoveryResult, AppError> {
        let cfg = self.snapshot_config().await;
        if normalize_mac(&cfg.mac_address).is_none() {
            return Err(AppError::validation("Enter a valid MAC address."));
        }

        let mut probed_urls = Vec::new();
        let mut queue = build_stalker_endpoint_candidates(&cfg.portal_url);

        while !queue.is_empty() {
            let candidate = queue.remove(0);
            if probed_urls.contains(&candidate) {
                continue;
            }
            probed_urls.push(candidate.clone());

            let mut params = BTreeMap::new();
            params.insert("type".to_string(), "itv".to_string());
            params.insert("action".to_string(), "get_genres".to_string());

            let resp = match self
                .raw_request_at(&cfg, &candidate, &params, None, true, cancel)
                .await
            {
                Ok(r) => r,
                Err(AppError::Cancelled { operation_id }) => {
                    return Err(AppError::Cancelled { operation_id });
                }
                Err(_) => continue,
            };

            match classify_stalker_probe_response(&resp.body, &resp.final_url) {
                StalkerProbeClassification::Data => {
                    let mut guard = self.config.lock().await;
                    guard.portal_url = candidate.clone();
                    guard.is_full_portal = Some(false);
                    return Ok(StalkerDiscoveryResult {
                        portal_url: candidate,
                        is_full_portal: false,
                    });
                }
                StalkerProbeClassification::AuthRequired => {
                    let mut guard = self.config.lock().await;
                    guard.portal_url = candidate.clone();
                    guard.is_full_portal = Some(true);
                    drop(guard);
                    self.authenticate(cancel).await?;
                    return Ok(StalkerDiscoveryResult {
                        portal_url: candidate,
                        is_full_portal: true,
                    });
                }
                StalkerProbeClassification::PortalPageRedirect(page_url) => {
                    for next in build_stalker_portal_page_candidates(&page_url)
                        .into_iter()
                        .rev()
                    {
                        if !probed_urls.contains(&next) {
                            queue.insert(0, next);
                        }
                    }
                }
                StalkerProbeClassification::NotAPortal => {}
            }
        }

        Err(AppError::portal("No Stalker endpoint answered. Check the portal address."))
    }

    pub async fn authenticate(
        &self,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<StalkerAuthResult, AppError> {
        let cfg = self.snapshot_config().await;
        let current_fp = cfg.fingerprint();
        let can_reuse = cfg.session_identity.as_deref() == Some(current_fp.as_str())
            && cfg.token.as_deref().is_some_and(|t| !t.trim().is_empty());
        let candidate_token = if can_reuse { cfg.token.clone().unwrap_or_default() } else { String::new() };

        let prehash = generate_prehash(&cfg.mac_address);
        let mut hs_params = BTreeMap::new();
        hs_params.insert("type".to_string(), "stb".to_string());
        hs_params.insert("action".to_string(), "handshake".to_string());
        hs_params.insert("token".to_string(), candidate_token.clone());
        hs_params.insert("prehash".to_string(), prehash.clone());

        let hs_val = self.raw_json(&cfg, &cfg.portal_url, &hs_params, None, cancel).await?;
        let hs_js = hs_val
            .get("js")
            .and_then(|v| v.as_object())
            .ok_or_else(|| AppError::auth("Stalker handshake returned invalid response"))?;

        let token = hs_js
            .get("token")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::auth("Stalker handshake did not return a token"))?
            .to_string();

        let not_valid = hs_js.get("not_valid").and_then(val_as_i64).unwrap_or(0) == 1;
        let random = hs_js
            .get("random")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(random_hex_40);

        if can_reuse && !not_valid && token == candidate_token {
            let watchdog = normalize_watchdog_seconds(cfg.watchdog_timeout);
            let timeslot = cfg.timeslot.unwrap_or(0).min(watchdog.saturating_sub(1));
            return Ok(StalkerAuthResult {
                token,
                session_identity: current_fp,
                reused_stored_token: true,
                watchdog_timeout_seconds: watchdog,
                timeslot_seconds: timeslot,
                account_info: None,
            });
        }

        let mut profile = self
            .call_get_profile(&cfg, &token, &random, &prehash, not_valid, false, cancel)
            .await?;

        if profile.get("js").and_then(|j| j.get("status")).and_then(val_as_i64) == Some(2) {
            profile = self
                .perform_second_step_auth(&cfg, &token, &random, &prehash, not_valid, cancel)
                .await?;
        }

        let profile_js = profile
            .get("js")
            .and_then(|v| v.as_object())
            .ok_or_else(|| AppError::auth("Stalker get_profile returned invalid payload"))?;

        let final_status = profile_js.get("status").and_then(val_as_i64);
        let msg = profile_js
            .get("msg")
            .and_then(|v| v.as_str())
            .or_else(|| profile_js.get("block_msg").and_then(|v| v.as_str()));

        if final_status == Some(1) || final_status == Some(2) {
            return Err(AppError::auth(msg.unwrap_or("Stalker account blocked or unauthorized")));
        }

        let watchdog = normalize_watchdog_seconds(
            profile_js.get("watchdog_timeout").and_then(val_as_i64).map(|n| n.max(0) as u32),
        );
        let timeslot = profile_js
            .get("timeslot")
            .and_then(val_as_i64)
            .map(|n| (n.max(0) as u32).min(watchdog.saturating_sub(1)))
            .unwrap_or(0);
        let account_info = profile_js
            .get("account_info")
            .and_then(|v| serde_json::from_value::<StalkerAccountInfo>(v.clone()).ok());

        {
            let mut guard = self.config.lock().await;
            guard.token = Some(token.clone());
            guard.session_identity = Some(current_fp.clone());
            guard.watchdog_timeout = Some(watchdog);
            guard.timeslot = Some(timeslot);
        }

        Ok(StalkerAuthResult {
            token,
            session_identity: current_fp,
            reused_stored_token: false,
            watchdog_timeout_seconds: watchdog,
            timeslot_seconds: timeslot,
            account_info,
        })
    }

    async fn perform_second_step_auth(
        &self,
        cfg: &StalkerConfig,
        token: &str,
        random: &str,
        prehash: &str,
        not_valid: bool,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Value, AppError> {
        let username = cfg
            .username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::auth("Stalker portal requires login credentials"))?;
        let password = cfg.password.as_deref().unwrap_or("");

        let mut auth_params = BTreeMap::new();
        auth_params.insert("type".to_string(), "stb".to_string());
        auth_params.insert("action".to_string(), "do_auth".to_string());
        auth_params.insert("login".to_string(), username.to_string());
        auth_params.insert("password".to_string(), password.to_string());
        let norm_id = cfg.identity.normalized();
        if let Some(d1) = &norm_id.device_id1 { auth_params.insert("device_id".to_string(), d1.clone()); }
        if let Some(d2) = &norm_id.device_id2 { auth_params.insert("device_id2".to_string(), d2.clone()); }

        let auth_res = self.raw_json(cfg, &cfg.portal_url, &auth_params, Some(token), cancel).await?;
        if auth_res.get("js").and_then(|v| v.as_bool()) != Some(true) {
            return Err(AppError::auth("Stalker do_auth rejected credentials"));
        }

        self.call_get_profile(cfg, token, random, prehash, not_valid, true, cancel).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn call_get_profile(
        &self,
        cfg: &StalkerConfig,
        token: &str,
        random: &str,
        prehash: &str,
        not_valid_token: bool,
        auth_second_step: bool,
        cancel: Option<&PortalCancelToken>,
    ) -> Result<Value, AppError> {
        let norm_id = cfg.identity.normalized();
        let mut metrics = serde_json::Map::new();
        metrics.insert("mac".to_string(), Value::String(cfg.mac_address.clone()));
        metrics.insert("model".to_string(), Value::String("MAG250".to_string()));
        metrics.insert("type".to_string(), Value::String("STB".to_string()));
        metrics.insert("random".to_string(), Value::String(random.to_string()));
        if let Some(sn) = &norm_id.serial_number {
            metrics.insert("sn".to_string(), Value::String(sn.clone()));
        }

        let mut params = BTreeMap::new();
        params.insert("type".to_string(), "stb".to_string());
        params.insert("action".to_string(), "get_profile".to_string());
        for (k, v) in STALKER_STB_PROFILE_PARAMS {
            params.insert(k.to_string(), v.to_string());
        }
        params.insert("not_valid_token".to_string(), if not_valid_token { "1" } else { "0" }.to_string());
        params.insert("auth_second_step".to_string(), if auth_second_step { "1" } else { "0" }.to_string());
        params.insert("metrics".to_string(), Value::Object(metrics).to_string());
        params.insert("prehash".to_string(), prehash.to_string());

        if let Some(d1) = &norm_id.device_id1 { params.insert("device_id".to_string(), d1.clone()); }
        if let Some(d2) = &norm_id.device_id2 { params.insert("device_id2".to_string(), d2.clone()); }
        if let Some(s1) = &norm_id.signature1 { params.insert("signature".to_string(), s1.clone()); }
        if let Some(s2) = &norm_id.signature2 { params.insert("signature2".to_string(), s2.clone()); }

        self.raw_json(cfg, &cfg.portal_url, &params, Some(token), cancel).await
    }
}

fn random_hex_40() -> String {
    let bytes: [u8; 20] = rand::random();
    hex::encode(bytes)
}
