use crate::error::ApiError;
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::HashMap,
    net::{IpAddr, Ipv6Addr},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

type ScopeBudgets = HashMap<[u8; 32], (Instant, u32)>;
type RequestBudgets = HashMap<&'static str, ScopeBudgets>;
static BUCKETS: LazyLock<Mutex<RequestBudgets>> = LazyLock::new(|| Mutex::new(HashMap::new()));
const MAX_BUCKETS: usize = 8192;

/// Bucket by IPv4 address or native IPv6 /64, leaving the audit address intact.
pub(crate) fn source_key(source: &str) -> Cow<'_, str> {
    match source.parse::<IpAddr>() {
        Ok(IpAddr::V4(_)) => Cow::Borrowed(source),
        Ok(IpAddr::V6(ip)) => match ip.to_ipv4_mapped() {
            Some(ip) => Cow::Owned(ip.to_string()),
            None => Cow::Owned(Ipv6Addr::from(u128::from(ip) & (!0u128 << 64)).to_string()),
        },
        Err(_) => Cow::Borrowed("unknown"),
    }
}

/// Fixed-size identities and bounded storage, shared by inexpensive request
/// checks. Separate scopes keep read, comment and external-service budgets apart.
pub(crate) fn check(
    scope: &'static str,
    actor: &str,
    maximum: u32,
    window: Duration,
) -> Result<(), ApiError> {
    let now = Instant::now();
    let key: [u8; 32] = Sha256::digest(actor.as_bytes()).into();
    let mut scopes = BUCKETS.lock().expect("request limiter");
    let buckets = scopes.entry(scope).or_default();
    buckets.retain(|_, (until, _)| *until > now);
    if buckets.len() >= MAX_BUCKETS && !buckets.contains_key(&key) {
        return Err(ApiError::too_many_requests_after(
            "request service is busy; retry shortly",
            Duration::from_secs(1),
        ));
    }
    let bucket = buckets.entry(key).or_insert((now + window, 0));
    if bucket.1 >= maximum {
        return Err(ApiError::too_many_requests_after(
            "too many requests; retry later",
            bucket.0.saturating_duration_since(now),
        ));
    }
    bucket.1 += 1;
    Ok(())
}
