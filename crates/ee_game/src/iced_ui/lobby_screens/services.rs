//! Internet and LAN start together, on the UI thread. Callbacks on one
//! page can read the other page and advance the launch of a game.

use std::cell::{OnceCell, RefCell};

#[cfg(not(test))]
pub(super) struct Lobby {
    // Network workers can still be running as the UI thread exits.
    pub(super) pages: std::mem::ManuallyDrop<Pages<super::protocol_live::Service, super::lan_protocol_live::Live>>,
    pub(super) launch: super::launch_state::LaunchState,
}

#[cfg(not(test))]
thread_local! {
    pub(super) static LOBBY: Lobby = const { Lobby {
        pages: std::mem::ManuallyDrop::new(Pages::new()),
        launch: super::launch_state::LaunchState::new(),
    } };
}

struct Connected<I, L> {
    internet: RefCell<I>,
    lan: RefCell<L>,
}

pub(super) struct Pages<I, L> {
    connected: OnceCell<Connected<I, L>>,
    // Only an early read needs the serverless Internet page.
    offline: OnceCell<Box<RefCell<I>>>,
}

impl<I, L> Pages<I, L> {
    const fn new() -> Self {
        Self { connected: OnceCell::new(), offline: OnceCell::new() }
    }

    /// Publish the pair only after both constructors have returned. A second
    /// startup cannot detach a service that already owns a game.
    pub(super) fn start(&self, make: impl FnOnce() -> (I, L)) {
        self.connected.get_or_init(|| {
            let (internet, lan) = make();
            Connected { internet: RefCell::new(internet), lan: RefCell::new(lan) }
        });
    }

    pub(super) fn internet<T>(&self, offline: impl FnOnce() -> I, f: impl FnOnce(&mut I) -> T) -> T {
        let page = match self.connected.get() {
            Some(pages) => &pages.internet,
            None => self.offline.get_or_init(|| Box::new(RefCell::new(offline()))).as_ref(),
        };
        f(&mut page.borrow_mut())
    }

    pub(super) fn lan<T>(&self, f: impl FnOnce(&mut L) -> T) -> Option<T> {
        self.connected.get().map(|pages| f(&mut pages.lan.borrow_mut()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_callback_during_startup_still_sees_the_offline_lobby() {
        let pages = Pages::<i32, i32>::new();
        pages.internet(|| 7, |offline| *offline += 1);
        pages.start(|| {
            assert_eq!(pages.internet(|| panic!(), |page| *page), 8);
            assert_eq!(pages.lan(|page| *page), None);
            (3, 5)
        });
        pages.start(|| panic!("services already started"));
        assert_eq!(pages.internet(|| panic!(), |page| *page), 3);
        assert_eq!(pages.lan(|page| *page), Some(5));
    }

    #[test]
    fn each_lobby_and_each_page_has_its_own_borrow() {
        let a = Pages::new();
        let b = Pages::new();
        a.start(|| (1, 2));
        b.start(|| (3, 4));
        a.internet(
            || panic!(),
            |internet| {
                *internet += a.lan(|lan| *lan).unwrap();
                *internet += b.internet(|| panic!(), |other| *other);
            },
        );
        assert_eq!(a.internet(|| panic!(), |page| *page), 6);
        assert_eq!(b.internet(|| panic!(), |page| *page), 3);
    }
}
