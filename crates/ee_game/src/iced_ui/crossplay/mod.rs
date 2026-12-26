//! Crossplay in the main desktop game. The lobby still owns sign-in, staging
//! and the window. The game runs on an isolated local process and the graphics
//! thread presents it using the existing renderer's device and Iced overlay.
mod files;
#[cfg(not(test))]
mod link;
#[cfg(not(test))]
mod process;
#[cfg(not(test))]
mod view;
use super::lobby_screens::duel::Profile;
use ee_net::runtime::NetHandle;
#[cfg(not(test))]
pub(super) use link::Session;
use std::{
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
#[cfg(not(test))]
pub(super) use view::View;

/// Do not block game startup or sign-in on checking the optional game catalog.
/// Poll only while the Internet screens are open, and retry transient failures.
pub(super) struct Discovery {
    handle: NetHandle,
    server: reqwest::Url,
    pending: Option<mpsc::Receiver<Result<Arc<Profile>, String>>>,
    retry: Option<Instant>,
}

impl Discovery {
    pub(super) fn new(handle: &NetHandle, server: &reqwest::Url) -> Option<Self> {
        files::supports(server).then(|| Self {
            handle: handle.clone(),
            server: server.clone(),
            pending: None,
            retry: None,
        })
    }
    pub(super) fn poll(&mut self) -> Option<Arc<Profile>> {
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => Err("Catalog check stopped".into()),
            };
            self.pending = None;
            match result {
                Ok(profile) => return Some(profile),
                Err(error) => {
                    eprintln!("lobby: crossplay not available: {error}");
                    self.retry = Some(Instant::now() + Duration::from_secs(60));
                }
            }
        }
        if self.retry.is_none_or(|retry| Instant::now() >= retry) {
            let (tx, rx) = mpsc::channel();
            let server = self.server.clone();
            self.pending = Some(rx);
            self.handle.spawn(async move {
                let _ = tx.send(files::profile(server).await);
            });
        }
        None
    }
}
