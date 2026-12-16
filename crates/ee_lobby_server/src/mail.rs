//! Outgoing mail, optional: the [`Mailer`] trait, SMTP over lettre ([`SmtpMailer`], configured by
//! `EE_LOBBY_SMTP_URL` and `EE_LOBBY_MAIL_FROM`), an in-memory mailer for tests ([`MemoryMailer`]) and the
//! per-address limit on how often mail goes out ([`MailLimiter`]).
//!
//! A server without a mailer stores addresses unverified and refuses the mail endpoints (`mail_unavailable`). Mail
//! bodies carry secrets (tokens): they are never logged.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::future::BoxFuture;
use lettre::message::header::ContentType;
use lettre::message::Mailbox;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use tokio::sync::Notify;

/// One plain-text message.
#[derive(Clone, PartialEq, Eq)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

impl std::fmt::Debug for Mail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mail").field("subject", &self.subject).finish_non_exhaustive()
    }
}

/// Why a message could not be sent (no address, no token in it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailError(pub String);

impl std::fmt::Display for MailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MailError {}

/// Sends mail.
pub trait Mailer: Send + Sync + 'static {
    fn send(&self, mail: Mail) -> BoxFuture<'_, Result<(), MailError>>;
}

/// The SMTP settings: a lettre URL (`smtps://user:password@host`, `smtp://host:587?tls=required`) and the sender.
#[derive(Clone, PartialEq, Eq)]
pub struct MailSettings {
    pub smtp_url: String,
    /// The `From` mailbox (`Lobby <lobby@example.org>`).
    pub from: String,
}

impl std::fmt::Debug for MailSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The URL may carry the SMTP password.
        f.debug_struct("MailSettings").field("smtp_url", &"***").field("from", &self.from).finish()
    }
}

/// Mail over SMTP (lettre, tokio, rustls with ring).
pub struct SmtpMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl SmtpMailer {
    /// A mailer for `settings` (connects on the first message).
    pub fn new(settings: &MailSettings) -> Result<Self, MailError> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(&settings.smtp_url)
            .map_err(|error| MailError(format!("EE_LOBBY_SMTP_URL: {error}")))?
            .build();
        let from = settings.from.parse().map_err(|error| MailError(format!("EE_LOBBY_MAIL_FROM: {error}")))?;
        Ok(Self { transport, from })
    }
}

impl Mailer for SmtpMailer {
    fn send(&self, mail: Mail) -> BoxFuture<'_, Result<(), MailError>> {
        Box::pin(async move {
            let to: Mailbox = mail.to.parse().map_err(|error| MailError(format!("recipient: {error}")))?;
            let message = Message::builder()
                .from(self.from.clone())
                .to(to)
                .subject(mail.subject)
                .header(ContentType::TEXT_PLAIN)
                .body(mail.body)
                .map_err(|error| MailError(format!("message: {error}")))?;
            self.transport.send(message).await.map_err(|error| MailError(format!("smtp: {error}")))?;
            Ok(())
        })
    }
}

/// Keeps every message in memory (tests).
#[derive(Default)]
pub struct MemoryMailer {
    sent: Mutex<Vec<Mail>>,
    notify: Notify,
}

impl MemoryMailer {
    /// The messages sent so far.
    pub fn sent(&self) -> Vec<Mail> {
        self.sent.lock().expect("mailer lock").clone()
    }

    /// The messages once there are at least `count` (or whatever there is after five seconds).
    pub async fn wait_for(&self, count: usize) -> Vec<Mail> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            let notified = self.notify.notified();
            let sent = self.sent();
            if sent.len() >= count || tokio::time::timeout_at(deadline, notified).await.is_err() {
                return self.sent();
            }
        }
    }
}

impl Mailer for MemoryMailer {
    fn send(&self, mail: Mail) -> BoxFuture<'_, Result<(), MailError>> {
        self.sent.lock().expect("mailer lock").push(mail);
        self.notify.notify_waiters();
        Box::pin(async { Ok(()) })
    }
}

/// At most one message per address per interval, in memory (addresses compared without regard to case).
#[derive(Clone)]
pub struct MailLimiter {
    interval: Duration,
    last: Arc<Mutex<HashMap<String, Instant>>>,
}

impl MailLimiter {
    pub fn new(interval: Duration) -> Self {
        Self { interval, last: Arc::default() }
    }

    /// Whether a message to `address` may go out now (and if so, counts it).
    pub fn allow(&self, address: &str) -> bool {
        let now = Instant::now();
        let mut last = self.last.lock().expect("limiter lock");
        last.retain(|_, sent| now.duration_since(*sent) < self.interval);
        let key = address.to_lowercase();
        if last.contains_key(&key) {
            return false;
        }
        last.insert(key, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limiter_allows_one_message_per_address_and_interval() {
        let limiter = MailLimiter::new(Duration::from_millis(50));
        assert!(limiter.allow("Max@example.org"));
        assert!(!limiter.allow("max@EXAMPLE.org"));
        assert!(limiter.allow("other@example.org"));
        std::thread::sleep(Duration::from_millis(60));
        assert!(limiter.allow("max@example.org"));
    }

    #[tokio::test] // the SMTP pool needs a runtime
    async fn smtp_settings_are_checked_and_never_printed() {
        let settings = MailSettings {
            smtp_url: "smtps://user:hunter2@mail.example.org".into(),
            from: "Lobby <l@example.org>".into(),
        };
        assert!(!format!("{settings:?}").contains("hunter2"));
        assert!(SmtpMailer::new(&settings).is_ok());
        let bad_from = MailSettings { from: "not a mailbox".into(), ..settings.clone() };
        assert!(SmtpMailer::new(&bad_from).is_err());
        let bad_url = MailSettings { smtp_url: "http://nowhere".into(), ..settings };
        assert!(SmtpMailer::new(&bad_url).is_err());
    }

    #[tokio::test]
    async fn the_memory_mailer_keeps_messages() {
        let mailer = Arc::new(MemoryMailer::default());
        let sender = Arc::clone(&mailer);
        tokio::spawn(async move {
            let mail = Mail { to: "a@example.org".into(), subject: "Hi".into(), body: "secret".into() };
            sender.send(mail).await.unwrap();
        });
        let sent = mailer.wait_for(1).await;
        assert_eq!(sent.len(), 1);
        assert!(!format!("{:?}", sent[0]).contains("secret"));
    }
}
