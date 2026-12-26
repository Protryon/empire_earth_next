//! One logical texture. A failed upgrade leaves the original usable.
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Deserialize)]
pub struct Asset {
    pub sha256: String,
    pub bytes: usize,
}

impl Asset {
    pub fn verify(&self, data: &[u8]) -> bool {
        self.bytes == data.len() && format!("{:x}", Sha256::digest(data)) == self.sha256
    }
}

#[derive(Debug, Deserialize)]
pub struct Entry {
    pub width: u32,
    pub height: u32,
    pub original: Asset,
    pub upscale: Option<Asset>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Original,
    Upscale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub tier: Tier,
    serial: u64,
}

pub struct Stream<T> {
    original: Option<T>,
    upscale: Option<T>,
    opt_in: bool,
    available: bool,
    pending: Option<Request>,
    serial: u64,
    failed: bool,
}

impl<T> Stream<T> {
    pub fn new(opt_in: bool, available: bool) -> Self {
        Self { original: None, upscale: None, opt_in, available, pending: None, serial: 0, failed: false }
    }

    pub fn enabled(&self) -> bool {
        self.opt_in
    }

    pub fn current(&self) -> Option<&T> {
        self.upscale.as_ref().or(self.original.as_ref())
    }

    pub fn status(&self) -> &'static str {
        match (self.original.is_some(), self.upscale.is_some(), self.opt_in, self.available, self.failed) {
            (false, _, _, _, true) => "failed",
            (false, _, _, _, _) => "loading",
            (_, true, _, _, _) => "4x",
            (_, _, false, _, _) => "original",
            (_, _, _, false, _) => "original-only",
            (_, _, _, _, true) => "fallback",
            _ => "upgrading",
        }
    }

    /// True if the caller should also abort the in-flight download. A
    /// delayed completion cannot resurrect an opt-out, even after re-enabling.
    pub fn select(&mut self, opt_in: bool) -> bool {
        self.opt_in = opt_in;
        self.failed = false;
        if !opt_in {
            self.upscale = None;
            if self.pending.is_some_and(|r| r.tier == Tier::Upscale) {
                self.pending = None;
                return true;
            }
        }
        false
    }

    pub fn request(&mut self) -> Option<Request> {
        if self.pending.is_some() || self.failed {
            return None;
        }
        let tier = if self.original.is_none() {
            Tier::Original
        } else if self.opt_in && self.available && self.upscale.is_none() {
            Tier::Upscale
        } else {
            return None;
        };
        self.serial += 1;
        self.pending = Some(Request { tier, serial: self.serial });
        self.pending
    }

    pub fn complete(&mut self, request: Request, image: Option<T>) -> bool {
        if self.pending != Some(request) {
            return false;
        }
        self.pending = None;
        self.failed = image.is_none();
        match request.tier {
            Tier::Original => self.original = image,
            Tier::Upscale => self.upscale = image,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(opt_in: bool, available: bool) -> Stream<u32> {
        let mut stream = Stream::new(opt_in, available);
        let first = stream.request().unwrap();
        assert_eq!(first.tier, Tier::Original);
        assert_eq!(stream.request(), None);
        assert!(stream.complete(first, Some(1)));
        stream
    }

    #[test]
    fn clean_profile_and_missing_variants_never_fetch_an_upgrade() {
        for (opt_in, available) in [(false, false), (false, true), (true, false)] {
            let mut stream = loaded(opt_in, available);
            assert_eq!(stream.request(), None);
            assert_eq!(stream.current(), Some(&1));
        }
    }

    #[test]
    fn choosing_original_keeps_its_download_in_flight() {
        let mut stream = Stream::new(true, true);
        let request = stream.request().unwrap();
        assert!(!stream.select(false));
        assert_eq!(stream.request(), None);
        assert!(stream.complete(request, Some(1)));
        assert_eq!(stream.status(), "original");
        assert_eq!(stream.request(), None);
    }

    #[test]
    fn a_failed_original_needs_a_retry_before_any_upgrade() {
        let mut stream = Stream::new(true, true);
        let request = stream.request().unwrap();
        assert!(stream.complete(request, None));
        assert_eq!(stream.status(), "failed");
        assert_eq!(stream.request(), None);
        stream.select(true);
        let retry = stream.request().unwrap();
        assert_eq!(retry.tier, Tier::Original);
        assert!(stream.complete(retry, Some(1)));
        assert_eq!(stream.request().unwrap().tier, Tier::Upscale);
    }

    #[test]
    fn old_completion_after_two_toggles_is_ignored() {
        let mut stream = loaded(true, true);
        let old = stream.request().unwrap();
        assert!(stream.select(false));
        stream.select(true);
        let fresh = stream.request().unwrap();
        assert!(!stream.complete(old, Some(40)));
        assert_eq!(stream.current(), Some(&1));
        assert!(stream.complete(fresh, Some(4)));
        assert_eq!(stream.current(), Some(&4));
        stream.select(false);
        assert_eq!(stream.current(), Some(&1));
    }

    #[test]
    fn failure_keeps_the_original_without_a_retry_loop() {
        let mut stream = loaded(true, true);
        let request = stream.request().unwrap();
        assert!(stream.complete(request, None));
        assert_eq!(stream.status(), "fallback");
        assert_eq!(stream.current(), Some(&1));
        assert_eq!(stream.request(), None);
        stream.select(false);
        stream.select(true);
        assert!(stream.request().is_some());
    }
}
