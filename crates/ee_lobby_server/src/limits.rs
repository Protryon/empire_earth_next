//! Rate limits: in-memory keyed token buckets, per client address ([`ClientAddr`]) and per account.
//!
//! One middleware ([`middleware`]) applies them to every request: a global ceiling per address, then the limit of the
//! request's [`LimitClass`] (sign-in and account creation per address; room creation, reports, game chat and
//! uploads per account). A refusal is `rate_limited` (429) with `Retry-After`. Room chat and whispers keep their own
//! bucket ([`crate::social::SocialConfig::chat_burst`]). Buckets that have refilled are pruned ([`Limits::prune`]).

use std::collections::HashMap;
use std::hash::Hash;
use std::net::IpAddr;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::{header, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use ee_lobby_api::{Id, ProblemCode};

use crate::error::ApiError;
use crate::net::ClientAddr;
use crate::state::AppState;

/// `count` requests per `window`: a bucket of `count` that refills evenly over the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    pub count: u32,
    pub window: Duration,
}

impl Rate {
    pub const fn new(count: u32, window_secs: u64) -> Self {
        Self { count, window: Duration::from_secs(window_secs) }
    }

    fn per_second(&self) -> f64 {
        f64::from(self.count) / self.window.as_secs_f64().max(f64::EPSILON)
    }
}

impl FromStr for Rate {
    type Err = String;

    /// `count/seconds`, e.g. `30/300`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (count, seconds) = text.split_once('/').ok_or_else(|| format!("{text:?}: expected count/seconds"))?;
        let count = count.trim().parse().map_err(|error| format!("{text:?}: {error}"))?;
        let seconds: u64 = seconds.trim().parse().map_err(|error| format!("{text:?}: {error}"))?;
        if seconds == 0 {
            return Err(format!("{text:?}: the window must be at least a second"));
        }
        Ok(Self::new(count, seconds))
    }
}

/// The limits (`EE_LOBBY_RATE_*`).
#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    /// `EE_LOBBY_RATE_LIMITS=off` turns every limit here off (not the chat bucket).
    pub enabled: bool,
    /// Every request, per address (`EE_LOBBY_RATE_GLOBAL`). Shared NATs put many players behind one address.
    pub global: Rate,
    /// Sign-in, refresh, account creation and password changes, per address (`EE_LOBBY_RATE_SIGN_IN`).
    pub sign_in: Rate,
    /// Room creation, per account (`EE_LOBBY_RATE_ROOMS`).
    pub rooms: Rate,
    /// Reports, per account (`EE_LOBBY_RATE_REPORTS`).
    pub reports: Rate,
    /// Game and team chat, per account (`EE_LOBBY_RATE_GAME_CHAT`).
    pub game_chat: Rate,
    /// File uploads, per account (`EE_LOBBY_RATE_UPLOADS`).
    pub uploads: Rate,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            global: Rate::new(1200, 60),
            sign_in: Rate::new(30, 300),
            rooms: Rate::new(10, 60),
            reports: Rate::new(10, 3600),
            game_chat: Rate::new(10, 10),
            uploads: Rate::new(30, 3600),
        }
    }
}

/// A token bucket.
#[derive(Debug, Clone, Copy)]
struct Bucket {
    tokens: f64,
    at: Instant,
}

/// Token buckets by key, all at one [`Rate`].
#[derive(Debug)]
pub struct KeyedLimiter<K> {
    rate: Rate,
    buckets: Mutex<HashMap<K, Bucket>>,
}

impl<K: Hash + Eq> KeyedLimiter<K> {
    pub fn new(rate: Rate) -> Self {
        Self { rate, buckets: Mutex::new(HashMap::new()) }
    }

    /// Spends one of `key`'s tokens at `now`, or says how long until one is back.
    pub fn check(&self, key: K, now: Instant) -> Result<(), Duration> {
        let burst = f64::from(self.rate.count);
        let per_second = self.rate.per_second();
        let mut buckets = self.buckets.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let bucket = buckets.entry(key).or_insert(Bucket { tokens: burst, at: now });
        bucket.tokens =
            (bucket.tokens + now.saturating_duration_since(bucket.at).as_secs_f64() * per_second).min(burst);
        bucket.at = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            Ok(())
        } else if per_second > 0.0 {
            Err(Duration::from_secs_f64((1.0 - bucket.tokens) / per_second))
        } else {
            Err(self.rate.window)
        }
    }

    /// Forgets the buckets that are full again at `now` (the same as absent).
    pub fn prune(&self, now: Instant) {
        let burst = f64::from(self.rate.count);
        let per_second = self.rate.per_second();
        let mut buckets = self.buckets.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        buckets.retain(|_, bucket| {
            bucket.tokens + now.saturating_duration_since(bucket.at).as_secs_f64() * per_second < burst
        });
    }

    /// The buckets kept.
    pub fn len(&self) -> usize {
        self.buckets.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// What a request is limited as, beyond the global ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitClass {
    /// Health, readiness and metrics: never limited.
    Exempt,
    /// Only the global ceiling.
    Plain,
    SignIn,
    Rooms,
    Reports,
    GameChat,
    Upload,
}

impl LimitClass {
    /// The class of `method path`. Matches paths by shape, so it needs no router state.
    pub fn of(method: &Method, path: &str) -> Self {
        let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
        match (method.as_str(), segments.as_slice()) {
            (_, ["healthz" | "readyz" | "metrics"]) => Self::Exempt,
            ("POST", ["v1", "session" | "accounts"]) | ("PATCH", ["v1", "accounts", "me"]) => Self::SignIn,
            // Password resets and email verification: anything under /v1/accounts/ but `me`, or a path whose first
            // part names a password or a verification.
            ("POST", ["v1", "accounts", rest @ ..]) if rest.first() != Some(&"me") => Self::SignIn,
            ("POST", ["v1", first, ..]) if first.contains("password") || first.contains("verif") => Self::SignIn,
            ("POST", ["v1", "rooms"]) => Self::Rooms,
            ("POST", ["v1", "reports"]) => Self::Reports,
            ("POST", ["v1", "games", _, "messages"]) => Self::GameChat,
            ("PUT", ["v1", "files", _]) => Self::Upload,
            _ => Self::Plain,
        }
    }
}

/// Every limiter (one per server, in [`AppState`]). Cheap to clone.
#[derive(Clone)]
pub struct Limits {
    inner: Arc<LimitsInner>,
}

struct LimitsInner {
    enabled: bool,
    global: KeyedLimiter<IpAddr>,
    sign_in: KeyedLimiter<IpAddr>,
    rooms: KeyedLimiter<Id>,
    reports: KeyedLimiter<Id>,
    game_chat: KeyedLimiter<Id>,
    uploads: KeyedLimiter<Id>,
}

impl Limits {
    pub fn new(config: &RateLimitConfig) -> Self {
        Self {
            inner: Arc::new(LimitsInner {
                enabled: config.enabled,
                global: KeyedLimiter::new(config.global),
                sign_in: KeyedLimiter::new(config.sign_in),
                rooms: KeyedLimiter::new(config.rooms),
                reports: KeyedLimiter::new(config.reports),
                game_chat: KeyedLimiter::new(config.game_chat),
                uploads: KeyedLimiter::new(config.uploads),
            }),
        }
    }

    /// Forgets every bucket that has refilled.
    pub fn prune(&self) {
        let now = Instant::now();
        let inner = &self.inner;
        inner.global.prune(now);
        inner.sign_in.prune(now);
        for limiter in [&inner.rooms, &inner.reports, &inner.game_chat, &inner.uploads] {
            limiter.prune(now);
        }
    }

    /// The buckets kept, over every limiter (tests, metrics).
    pub fn bucket_count(&self) -> usize {
        let inner = &self.inner;
        inner.global.len()
            + inner.sign_in.len()
            + [&inner.rooms, &inner.reports, &inner.game_chat, &inner.uploads].iter().map(|l| l.len()).sum::<usize>()
    }

    fn account_limiter(&self, class: LimitClass) -> Option<&KeyedLimiter<Id>> {
        match class {
            LimitClass::Rooms => Some(&self.inner.rooms),
            LimitClass::Reports => Some(&self.inner.reports),
            LimitClass::GameChat => Some(&self.inner.game_chat),
            LimitClass::Upload => Some(&self.inner.uploads),
            _ => None,
        }
    }
}

/// `rate_limited` with `Retry-After` (whole seconds, at least one).
pub fn rate_limited(retry_after: Duration) -> Response {
    let seconds = retry_after.as_secs() + u64::from(retry_after.subsec_nanos() > 0);
    ([(header::RETRY_AFTER, seconds.max(1).to_string())], ApiError::from(ProblemCode::RateLimited)).into_response()
}

/// The middleware: records the [`ClientAddr`] in the request's extensions, refuses an upload whose declared length
/// is over the limit before anything reads it, and applies the limits.
pub async fn middleware(State(state): State<AppState>, mut request: Request, next: Next) -> Response {
    let address = ClientAddr::of(request.extensions(), request.headers(), &state.config.trusted_proxies);
    request.extensions_mut().insert(address);
    let class = LimitClass::of(request.method(), request.uri().path());
    if class == LimitClass::Upload {
        let declared =
            request.headers().get(header::CONTENT_LENGTH).and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
        if declared.is_some_and(|length| length > state.config.max_file_bytes) {
            return ApiError::from(ProblemCode::TooLarge).into_response();
        }
    }
    let limits = &state.limits.inner;
    if !limits.enabled || class == LimitClass::Exempt {
        return next.run(request).await;
    }
    let now = Instant::now();
    if let Err(retry) = limits.global.check(address.0, now) {
        return rate_limited(retry);
    }
    if class == LimitClass::SignIn {
        if let Err(retry) = limits.sign_in.check(address.0, now) {
            tracing::info!(%address, "sign-in rate limited");
            return rate_limited(retry);
        }
    }
    if let Some(limiter) = state.limits.account_limiter(class) {
        // An unknown token is the handler's to refuse; the global ceiling covers it.
        let authorization = request.headers().get(header::AUTHORIZATION).and_then(|value| value.to_str().ok());
        let secret = authorization
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token.trim().to_owned());
        if let Some(secret) = secret.filter(|secret| !secret.is_empty()) {
            match crate::auth::verify_access_token(&state, &secret).await {
                Ok(Some(caller)) => {
                    if let Err(retry) = limiter.check(caller.account, now) {
                        return rate_limited(retry);
                    }
                }
                Ok(None) => {}
                Err(error) => return error.into_response(),
            }
        }
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_parse() {
        assert_eq!("30/300".parse::<Rate>(), Ok(Rate::new(30, 300)));
        assert!("30".parse::<Rate>().is_err() && "30/0".parse::<Rate>().is_err() && "x/1".parse::<Rate>().is_err());
    }

    #[test]
    fn buckets_refill_and_are_pruned() {
        let limiter = KeyedLimiter::new(Rate::new(2, 10));
        let start = Instant::now();
        assert!(limiter.check("a", start).is_ok() && limiter.check("a", start).is_ok());
        let retry = limiter.check("a", start).unwrap_err();
        assert_eq!(retry, Duration::from_secs(5), "one token comes back every 5 s");
        assert!(limiter.check("b", start).is_ok(), "keys are separate");
        assert!(limiter.check("a", start + Duration::from_secs(5)).is_ok());
        limiter.prune(start + Duration::from_secs(6));
        assert_eq!(limiter.len(), 1, "b has refilled, a has not");
        limiter.prune(start + Duration::from_secs(20));
        assert!(limiter.is_empty());
    }

    #[test]
    fn requests_are_classed_by_shape() {
        let class = |method: Method, path| LimitClass::of(&method, path);
        assert_eq!(class(Method::GET, "/healthz"), LimitClass::Exempt);
        assert_eq!(class(Method::POST, "/v1/session"), LimitClass::SignIn);
        assert_eq!(class(Method::DELETE, "/v1/session"), LimitClass::Plain);
        assert_eq!(class(Method::POST, "/v1/accounts"), LimitClass::SignIn);
        assert_eq!(class(Method::POST, "/v1/accounts/password-reset"), LimitClass::SignIn);
        assert_eq!(class(Method::POST, "/v1/password-resets"), LimitClass::SignIn);
        assert_eq!(class(Method::GET, "/v1/accounts/me"), LimitClass::Plain);
        assert_eq!(class(Method::PATCH, "/v1/accounts/me"), LimitClass::SignIn);
        assert_eq!(class(Method::POST, "/v1/rooms"), LimitClass::Rooms);
        assert_eq!(class(Method::POST, "/v1/rooms/r1/members"), LimitClass::Plain);
        assert_eq!(class(Method::POST, "/v1/reports"), LimitClass::Reports);
        assert_eq!(class(Method::POST, "/v1/games/g1/messages"), LimitClass::GameChat);
        assert_eq!(class(Method::PUT, "/v1/files/abc"), LimitClass::Upload);
        assert_eq!(class(Method::GET, "/v1/files/abc"), LimitClass::Plain);
    }
}
