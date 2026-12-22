//! The server's settings: from the environment in the binary, from [`ServerConfig::default`] in tests.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use url::Url;

use crate::limits::{Rate, RateLimitConfig};
use crate::maintenance::MaintenanceConfig;
use crate::metrics::MetricsExposure;
use crate::net::TrustedProxies;

/// Everything the server is told at start-up.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// `EE_LOBBY_LISTEN`: the address to listen on (TLS is a reverse proxy's, or a later rustls listener).
    pub listen: SocketAddr,
    /// `EE_LOBBY_DATABASE_URL`: the PostgreSQL connection string.
    pub database_url: String,
    /// `EE_LOBBY_NAME`: `ServerInfo.name`.
    pub name: String,
    /// `EE_LOBBY_MIN_CLIENT_VERSION`: `ServerInfo.minClientVersion`.
    pub min_client_version: String,
    /// How long an access token lives.
    pub access_token_ttl: Duration,
    /// How long a refresh token lives (each refresh rotates it).
    pub refresh_token_ttl: Duration,
    /// The largest JSON request body.
    pub max_body_bytes: usize,
    /// `EE_LOBBY_MOTD`: `ServerInfo.motd`.
    pub motd: Option<String>,
    /// `ServerInfo.news`, newest first.
    pub news: Vec<ee_lobby_api::NewsItem>,
    /// `EE_LOBBY_TERMS_FILE` (its text) and `EE_LOBBY_TERMS_VERSION`: the terms of use a new account must accept.
    /// Without them, no acceptance is checked.
    pub terms: Option<Terms>,
    /// Rooms, chat and presence ([`crate::social::SocialConfig`]).
    pub social: crate::social::SocialConfig,
    /// `EE_LOBBY_PUBLIC_URL`: the service's URL as clients reach it (launches derive the relay's URL from it).
    pub public_url: Url,
    /// `EE_LOBBY_FILES_DIR`: where uploaded scenarios and saved games are stored, named by their SHA-256.
    pub files_dir: PathBuf,
    /// `EE_LOBBY_MAX_FILE_BYTES`: the largest uploaded file. Behind Cloudflare it must stay under its body limit
    /// (100 MB on the free plan, [`crate::lifecycle::CLOUDFLARE_BODY_LIMIT`]).
    pub max_file_bytes: u64,
    /// `EE_LOBBY_SMTP_URL` and `EE_LOBBY_MAIL_FROM`: mail, optional ([`crate::mail`]). Without it addresses stay
    /// unverified and an admin resets passwords.
    pub mail: Option<crate::mail::MailSettings>,
    /// The shortest time between two mails to one address (verification, password reset).
    pub mail_interval: Duration,
    /// How long a mailed token (verification, password reset) lives.
    pub mail_token_ttl: Duration,
    /// `EE_LOBBY_TRUSTED_PROXY`: the reverse proxies whose client-address headers are believed (comma-separated
    /// networks, `cloudflare` for Cloudflare's ranges; none by default). See [`crate::net`].
    pub trusted_proxies: TrustedProxies,
    /// `EE_LOBBY_RATE_*`: the rate limits ([`crate::limits`]).
    pub rate_limits: RateLimitConfig,
    /// Retention and the maintenance task ([`crate::maintenance`]).
    pub maintenance: MaintenanceConfig,
    /// `EE_LOBBY_METRICS`: where `/metrics` is served (`off`, `main` or an admin address).
    pub metrics: MetricsExposure,
    /// `EE_LOBBY_LOG_FORMAT=json`: one JSON object per log line.
    pub log_json: bool,
}

/// The terms of use and their version (`ServerInfo.termsOfUse`, `termsVersion`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terms {
    pub text: String,
    pub version: u32,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from(([127, 0, 0, 1], 8080)),
            database_url: String::new(),
            name: "Empire Earth lobby".to_owned(),
            min_client_version: "0.1.0".to_owned(),
            access_token_ttl: Duration::from_secs(15 * 60),
            refresh_token_ttl: Duration::from_secs(30 * 24 * 60 * 60),
            max_body_bytes: 64 * 1024,
            motd: None,
            news: Vec::new(),
            terms: None,
            social: crate::social::SocialConfig::default(),
            public_url: Url::parse("http://127.0.0.1:8080/").expect("a valid default URL"),
            files_dir: PathBuf::from("lobby-files"),
            max_file_bytes: 16 * 1024 * 1024,
            mail: None,
            mail_interval: Duration::from_secs(60),
            mail_token_ttl: Duration::from_secs(24 * 60 * 60),
            trusted_proxies: TrustedProxies::none(),
            rate_limits: RateLimitConfig::default(),
            maintenance: MaintenanceConfig::default(),
            metrics: MetricsExposure::Off,
            log_json: false,
        }
    }
}

/// A missing or malformed setting.
#[derive(Debug)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl ServerConfig {
    /// The settings from `EE_LOBBY_*` environment variables over the defaults; the database URL is required.
    pub fn from_env() -> Result<Self, ConfigError> {
        let database_url = std::env::var("EE_LOBBY_DATABASE_URL")
            .map_err(|_| ConfigError("EE_LOBBY_DATABASE_URL is not set".to_owned()))?;
        let mut config = Self { database_url, ..Self::default() };
        if let Ok(listen) = std::env::var("EE_LOBBY_LISTEN") {
            config.listen =
                listen.parse().map_err(|error| ConfigError(format!("EE_LOBBY_LISTEN {listen:?}: {error}")))?;
        }
        if let Ok(name) = std::env::var("EE_LOBBY_NAME") {
            config.name = name;
        }
        if let Ok(version) = std::env::var("EE_LOBBY_MIN_CLIENT_VERSION") {
            config.min_client_version = version;
        }
        if let Ok(motd) = std::env::var("EE_LOBBY_MOTD") {
            config.motd = Some(motd).filter(|motd| !motd.is_empty());
        }
        if let Ok(path) = std::env::var("EE_LOBBY_TERMS_FILE") {
            let text = std::fs::read_to_string(&path)
                .map_err(|error| ConfigError(format!("EE_LOBBY_TERMS_FILE {path:?}: {error}")))?;
            let version = std::env::var("EE_LOBBY_TERMS_VERSION")
                .map_err(|_| ConfigError("EE_LOBBY_TERMS_FILE needs EE_LOBBY_TERMS_VERSION".to_owned()))?;
            let version =
                version.parse().map_err(|error| ConfigError(format!("EE_LOBBY_TERMS_VERSION {version:?}: {error}")))?;
            config.terms = Some(Terms { text, version });
        }
        if let Ok(url) = std::env::var("EE_LOBBY_PUBLIC_URL") {
            config.public_url =
                Url::parse(&url).map_err(|error| ConfigError(format!("EE_LOBBY_PUBLIC_URL {url:?}: {error}")))?;
        }
        if let Ok(dir) = std::env::var("EE_LOBBY_FILES_DIR") {
            config.files_dir = PathBuf::from(dir);
        }
        if let Ok(bytes) = std::env::var("EE_LOBBY_MAX_FILE_BYTES") {
            config.max_file_bytes =
                bytes.parse().map_err(|error| ConfigError(format!("EE_LOBBY_MAX_FILE_BYTES {bytes:?}: {error}")))?;
        }
        match (std::env::var("EE_LOBBY_SMTP_URL"), std::env::var("EE_LOBBY_MAIL_FROM")) {
            (Ok(smtp_url), Ok(from)) => config.mail = Some(crate::mail::MailSettings { smtp_url, from }),
            (Err(_), Err(_)) => {}
            _ => return Err(ConfigError("EE_LOBBY_SMTP_URL and EE_LOBBY_MAIL_FROM go together".to_owned())),
        }
        config.read_ops_env()?;
        Ok(config)
    }

    /// The hardening and operations settings ([`crate::net`], [`crate::limits`], [`crate::maintenance`],
    /// [`crate::metrics`], logging) from the environment.
    fn read_ops_env(&mut self) -> Result<(), ConfigError> {
        if let Some(proxies) = parsed_env::<TrustedProxies>("EE_LOBBY_TRUSTED_PROXY")? {
            self.trusted_proxies = proxies;
        }
        if let Ok(value) = std::env::var("EE_LOBBY_RATE_LIMITS") {
            self.rate_limits.enabled = match value.trim() {
                "on" | "" => true,
                "off" => false,
                other => return Err(ConfigError(format!("EE_LOBBY_RATE_LIMITS {other:?}: expected on or off"))),
            };
        }
        let rates = &mut self.rate_limits;
        for (name, rate) in [
            ("EE_LOBBY_RATE_GLOBAL", &mut rates.global),
            ("EE_LOBBY_RATE_SIGN_IN", &mut rates.sign_in),
            ("EE_LOBBY_RATE_ROOMS", &mut rates.rooms),
            ("EE_LOBBY_RATE_REPORTS", &mut rates.reports),
            ("EE_LOBBY_RATE_GAME_CHAT", &mut rates.game_chat),
            ("EE_LOBBY_RATE_UPLOADS", &mut rates.uploads),
        ] {
            if let Some(value) = parsed_env::<Rate>(name)? {
                *rate = value;
            }
        }
        let maintenance = &mut self.maintenance;
        if let Some(seconds) = parsed_env::<u64>("EE_LOBBY_SWEEP_INTERVAL_SECS")? {
            maintenance.sweep_interval = Duration::from_secs(seconds.max(1));
        }
        if let Some(days) = parsed_env::<u64>("EE_LOBBY_REPORT_RETENTION_DAYS")? {
            maintenance.report_retention = MaintenanceConfig::days(days);
        }
        if let Some(days) = parsed_env::<u64>("EE_LOBBY_FILE_RETENTION_DAYS")? {
            maintenance.file_retention = MaintenanceConfig::days(days);
        }
        if let Some(metrics) = parsed_env::<MetricsExposure>("EE_LOBBY_METRICS")? {
            self.metrics = metrics;
        }
        if let Ok(format) = std::env::var("EE_LOBBY_LOG_FORMAT") {
            self.log_json = match format.trim() {
                "json" => true,
                "text" | "" => false,
                other => return Err(ConfigError(format!("EE_LOBBY_LOG_FORMAT {other:?}: expected text or json"))),
            };
        }
        Ok(())
    }
}

/// The variable `name` parsed, if set.
fn parsed_env<T: std::str::FromStr>(name: &str) -> Result<Option<T>, ConfigError>
where
    T::Err: std::fmt::Display,
{
    match std::env::var(name) {
        Ok(value) => value.parse().map(Some).map_err(|error| ConfigError(format!("{name} {value:?}: {error}"))),
        Err(_) => Ok(None),
    }
}
