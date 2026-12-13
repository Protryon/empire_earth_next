//! Plain screen state. Each static fixes the type at the declaration site.
//! Handle lifetimes still belong to the UI flow that created the object.
use std::sync::atomic::{AtomicU32, AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;

pub(crate) struct Handle(AtomicUsize);
impl Handle {
    const fn new() -> Self {
        Self(AtomicUsize::new(0))
    }
    pub(crate) fn get(&self) -> usize {
        self.0.load(Ordering::Acquire)
    }
    pub(crate) fn set(&self, value: usize) {
        self.0.store(value, Ordering::Release);
    }
    pub(crate) fn take(&self) -> usize {
        self.0.swap(0, Ordering::AcqRel)
    }
}
macro_rules! handles {
    ($($name:ident),* $(,)?) => {$(pub(crate) static $name: Handle = Handle::new();)*};
}
handles!(
    MB_FILE,
    SAVE_OBJECT,
    LOBBY_BOOT,
    LOBBY_FILE,
    LOBBY_HEADER,
    LOBBY_COPY,
    CAMPAIGN_EDITOR_SPEC,
    CAMPAIGN_EDITOR_FILE,
    TEXT_PATH,
    TEXT_PROGRESS,
    SHIM_PROTOCOL,
    PGS_PROTOCOL,
    ADAPTERS_PROTOCOL,
    LL_CHECK,
    DEBUG_SOUND,
    DSU_UNIT,
    PGS_CAMPAIGN
);
pub(crate) static CAMPAIGN_EDITOR_PATHS: [Handle; 2] = [Handle::new(), Handle::new()];
pub(crate) static CEM_BYTE: AtomicU8 = AtomicU8::new(0);
pub(crate) static LOBBY_START_TIME: AtomicU32 = AtomicU32::new(0);
pub(crate) static SERVER: Mutex<([u8; 32], [u8; 20])> = Mutex::new(([0; 32], [0; 20]));

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transferring_a_handle_clears_only_its_own_slot() {
        let a = Handle::new();
        let b = Handle::new();
        assert_eq!(a.get(), 0);
        a.set(10);
        b.set(11);
        assert_eq!(a.take(), 10);
        assert_eq!(a.take(), 0);
        assert_eq!(b.get(), 11);
    }
}
