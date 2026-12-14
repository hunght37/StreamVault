use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use url::Url;

use crate::error::AppError;

pub const PRIVATE_NETWORK_URLS_ENV: &str = "STREAMVAULT_ALLOW_PRIVATE_NETWORK_URLS";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UrlSafetyPolicy {
    pub allow_private_networks: bool,
}

impl UrlSafetyPolicy {
    pub const fn strict() -> Self {
        Self {
            allow_private_networks: false,
        }
    }

    pub const fn allow_private() -> Self {
        Self {
            allow_private_networks: true,
        }
    }
}

pub fn is_private_network_env_allowed() -> bool {
    std::env::var(PRIVATE_NETWORK_URLS_ENV)
        .ok()
        .map(|v| {
            let trimmed = v.trim();
            trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false)
}

pub fn is_local_hostname(hostname: &str) -> bool {
    let host = normalize_hostname(hostname);
    host == "localhost" || host.ends_with(".localhost")
}

fn normalize_hostname(hostname: &str) -> String {
    let mut host = hostname.trim().to_ascii_lowercase();
    if host.starts_with('[') && host.ends_with(']') && host.len() >= 2 {
        host = host[1..host.len() - 1].to_string();
    }
    while host.ends_with('.') {
        host.pop();
    }
    host
}

pub fn is_private_or_reserved_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _d] = ip.octets();
    a == 0
        || a == 10
        || a == 127
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 0 && (c == 0 || c == 2))
        || (a == 192 && b == 168)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
        || a >= 224
}

pub fn is_private_or_reserved_ipv6(ip: Ipv6Addr) -> bool {
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
        return true;
    }

    let segs = ip.segments();
    // Unique local address fc00::/7
    if (segs[0] & 0xfe00) == 0xfc00 {
        return true;
    }
    // Link-local unicast fe80::/10
    if (segs[0] & 0xffc0) == 0xfe80 {
        return true;
    }
    // Deprecated site-local fec0::/10
    if (segs[0] & 0xffc0) == 0xfec0 {
        return true;
    }
    // NAT64 well-known prefix 64:ff9b::/96 and local-use 64:ff9b:1::/48
    if segs[0] == 0x0064 && segs[1] == 0xff9b {
        if segs[2..6] == [0, 0, 0, 0] || segs[2] == 0x0001 {
            return true;
        }
    }
    // 6to4 2002::/16
    if segs[0] == 0x2002 {
        return true;
    }
    // Teredo 2001::/32
    if segs[0] == 0x2001 && segs[1] == 0x0000 {
        return true;
    }
    // Benchmarking 2001:2::/48
    if segs[0] == 0x2001 && segs[1] == 0x0002 && segs[2] == 0x0000 {
        return true;
    }
    // Documentation 2001:db8::/32
    if segs[0] == 0x2001 && segs[1] == 0x0db8 {
        return true;
    }
    // IPv4-mapped ::ffff:0:0/96
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_private_or_reserved_ipv4(v4);
    }
    // IPv4-compatible ::0.0.0.0/96
    if segs[0..6] == [0, 0, 0, 0, 0, 0] {
        let v4 = Ipv4Addr::new(
            (segs[6] >> 8) as u8,
            (segs[6] & 0xff) as u8,
            (segs[7] >> 8) as u8,
            (segs[7] & 0xff) as u8,
        );
        return is_private_or_reserved_ipv4(v4);
    }
    false
}

pub fn is_private_or_reserved_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_or_reserved_ipv4(v4),
        IpAddr::V6(v6) => is_private_or_reserved_ipv6(v6),
    }
}

pub fn assert_ip_allowed(ip: IpAddr, policy: &UrlSafetyPolicy) -> Result<(), AppError> {
    if policy.allow_private_networks || is_private_network_env_allowed() {
        return Ok(());
    }
    if is_private_or_reserved_ip(ip) {
        return Err(AppError::unsafe_url(
            "URL points to a private, loopback, or reserved network address",
        ));
    }
    Ok(())
}

pub fn assert_remote_url_allowed(raw_url: &str, policy: &UrlSafetyPolicy) -> Result<Url, AppError> {
    assert_remote_url_allowed_with_resolver(raw_url, policy, |host, port| {
        let addrs = (host, port)
            .to_socket_addrs()
            .map_err(|_| AppError::unsafe_url("URL host could not be resolved"))?;
        Ok(addrs.map(|sa| sa.ip()).collect())
    })
}

pub fn assert_remote_url_allowed_with_resolver<F>(
    raw_url: &str,
    policy: &UrlSafetyPolicy,
    resolver: F,
) -> Result<Url, AppError>
where
    F: FnOnce(&str, u16) -> Result<Vec<IpAddr>, AppError>,
{
    let parsed = Url::parse(raw_url.trim())
        .map_err(|_| AppError::unsafe_url("Invalid remote URL"))?;

    match parsed.scheme() {
        "http" | "https" => {}
        _ => {
            return Err(AppError::unsafe_url(
                "Only http and https URLs are allowed",
            ));
        }
    }

    let raw_host = parsed
        .host_str()
        .ok_or_else(|| AppError::unsafe_url("Remote URL is missing a host"))?;
    let host = normalize_hostname(raw_host);
    if host.is_empty() {
        return Err(AppError::unsafe_url("Remote URL is missing a host"));
    }

    if policy.allow_private_networks || is_private_network_env_allowed() {
        return Ok(parsed);
    }

    if is_local_hostname(&host) {
        return Err(AppError::unsafe_url(
            "URL points to a private or local network address",
        ));
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        assert_ip_allowed(ip, policy)?;
        return Ok(parsed);
    }

    let port = parsed.port_or_known_default().unwrap_or(80);
    let ips = resolver(&host, port)?;
    if ips.is_empty() {
        return Err(AppError::unsafe_url("URL host resolved to no IP addresses"));
    }
    for ip in ips {
        assert_ip_allowed(ip, policy)?;
    }

    Ok(parsed)
}

/// Validates a redirect target URL. Cross-origin redirects drop per-URL private
/// network exemptions and must pass strict public-network validation.
pub fn assert_redirect_url_allowed(
    initial_url: &Url,
    redirect_url: &str,
    initial_policy: &UrlSafetyPolicy,
) -> Result<Url, AppError> {
    let resolved = initial_url
        .join(redirect_url.trim())
        .map_err(|_| AppError::unsafe_url("Invalid redirect URL"))?;
    let same_origin = resolved.origin() == initial_url.origin();
    let effective_policy = if same_origin {
        *initial_policy
    } else {
        UrlSafetyPolicy::strict()
    };
    assert_remote_url_allowed(resolved.as_str(), &effective_policy)
}
