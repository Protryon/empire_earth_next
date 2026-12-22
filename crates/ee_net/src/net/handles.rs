//! The tables behind the communications, server and client handles ([`CommsId`](crate::net::ffi_comms::CommsId),
//! [`ServerId`](crate::net::ffi_server::ServerId), [`ClientId`](crate::net::ffi_client::ClientId)): a handle is its
//! entry's 1-based position and is never given out again, so a stale handle finds nothing rather than a later
//! object. Value reads on a missing object answer `None`, operations [`NetError::Gone`]; an engine status other
//! than `kErrorOK` is an error of its own.

use crate::net::qhost::ERROR_ALREADY_EXISTS;
use ee_base::lle_enums::ErrorCode;
use ee_net_tcp::plugin::ProtocolError;
use std::fmt;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard};

/// Why a call on a communications, server or client handle failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetError {
    /// The handle names no live object: never made, or freed. Nothing was done.
    Gone,
    /// `Disconnect` with no connection open (`kErrorAlreadyExists`).
    NotConnected,
    /// `XferFileToClient`: the message manager took no transfer for that slot (`kErrorNotFound`).
    XferRefused,
    /// The engine's or the protocol plug-in's own status, never `kErrorOK`: a failed connect, send, search or
    /// close, a detected game past the last, a client's input throttled or not sendable.
    Engine(i32),
}

impl From<ProtocolError> for NetError {
    fn from(error: ProtocolError) -> Self {
        NetError::Engine(error.code())
    }
}

impl NetError {
    /// The engine's code for a caller that passes the status on (`kErrorNotFound` for a missing object).
    pub const fn code(self) -> i32 {
        match self {
            NetError::Gone | NetError::XferRefused => ErrorCode::NotFound as i32,
            NetError::NotConnected => ERROR_ALREADY_EXISTS,
            NetError::Engine(code) => code,
        }
    }

    /// An engine status as a result: `kErrorOK` is success, any other code [`NetError::Engine`].
    pub(crate) const fn check(code: i32) -> Result<(), NetError> {
        if code == ErrorCode::Ok as i32 {
            Ok(())
        } else {
            Err(NetError::Engine(code))
        }
    }
}

/// A result as the engine's code (`kErrorOK` for success), for a caller that passes the status on.
pub fn status_code(r: Result<(), NetError>) -> i32 {
    r.map_or_else(NetError::code, |()| ErrorCode::Ok as i32)
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Gone => f.write_str("no such network object"),
            NetError::NotConnected => f.write_str("no connection open"),
            NetError::XferRefused => f.write_str("the file transfer was not queued"),
            NetError::Engine(code) => write!(f, "network engine status {code}"),
        }
    }
}

impl std::error::Error for NetError {}

/// Live objects by handle; a freed entry stays `None`.
pub(crate) struct Table<T>(Mutex<Vec<Option<Arc<T>>>>);

impl<T> Table<T> {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Option<Arc<T>>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A new entry at the end: its handle.
    pub(crate) fn insert(&self, object: Arc<T>) -> NonZeroUsize {
        let mut entries = self.lock();
        entries.push(Some(object));
        NonZeroUsize::new(entries.len()).expect("a pushed entry has a 1-based position")
    }

    /// The live object of a handle.
    pub(crate) fn get(&self, handle: NonZeroUsize) -> Option<Arc<T>> {
        self.lock().get(handle.get() - 1).and_then(Clone::clone)
    }

    /// The object taken out; its handle finds nothing from now on.
    pub(crate) fn take(&self, handle: NonZeroUsize) -> Option<Arc<T>> {
        self.lock().get_mut(handle.get() - 1).and_then(Option::take)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_give_back_the_engine_codes() {
        assert_eq!(NetError::check(0), Ok(()));
        assert_eq!(NetError::check(7), Err(NetError::Engine(7)));
        assert_eq!(status_code(Ok(())), 0);
        assert_eq!(status_code(Err(NetError::Gone)), 3);
        assert_eq!(status_code(Err(NetError::XferRefused)), 3);
        assert_eq!(status_code(Err(NetError::NotConnected)), 2);
        assert_eq!(status_code(NetError::check(9)), 9);
    }

    #[test]
    fn handles_are_never_reused() {
        let table = Table::new();
        let first = table.insert(Arc::new(1));
        let second = table.insert(Arc::new(2));
        assert_eq!((first.get(), second.get()), (1, 2));
        assert_eq!(table.take(first).as_deref(), Some(&1));
        assert!(table.get(first).is_none());
        assert!(table.take(first).is_none());
        let third = table.insert(Arc::new(3));
        assert_eq!(third.get(), 3);
        assert!(table.get(first).is_none());
        assert_eq!(table.get(second).as_deref(), Some(&2));
        assert!(table.get(NonZeroUsize::new(9).unwrap()).is_none());
    }
}
