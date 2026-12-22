//! What the server's and client's handles ([`ServerHandle`](crate::net::ffi_server::ServerHandle),
//! [`ClientHandle`](crate::net::ffi_client::ClientHandle)) share: the slot the object lives in until it is freed, and
//! why a call failed. Value reads on a freed object answer `None`, operations [`NetError::Gone`].

use ee_base::lle_enums::ErrorCode;
use ee_net_tcp::plugin::ProtocolError;
use std::fmt;
use std::sync::Arc;

use parking_lot::Mutex;

/// The status of a dropped input (`kErrorWouldBlock`'s number).
const INPUT_DROPPED: i32 = 7;
/// `kErrorAlreadyExists`.
const ALREADY_EXISTS: i32 = 2;

/// Why a call on a server or client failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetError {
    /// The object was freed. Nothing was done.
    Gone,
    /// `Disconnect` with no connection open (`kErrorAlreadyExists`).
    NotConnected,
    /// `XferFileToClient`: the message manager took no transfer for that slot (`kErrorNotFound`).
    XferRefused,
    /// A client's input not sent and given back: too many in this second, or one that may not go now.
    Dropped,
    /// The protocol plug-in's own: a failed connect, send, search or close, a detected game past the last.
    Protocol(ProtocolError),
}

impl From<ProtocolError> for NetError {
    fn from(error: ProtocolError) -> Self {
        NetError::Protocol(error)
    }
}

impl NetError {
    /// The engine's code for a caller that passes the status on (`kErrorNotFound` for a missing object).
    pub const fn code(self) -> i32 {
        match self {
            NetError::Gone | NetError::XferRefused => ErrorCode::NotFound as i32,
            NetError::NotConnected => ALREADY_EXISTS,
            NetError::Dropped => INPUT_DROPPED,
            NetError::Protocol(error) => error.code(),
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
            NetError::Dropped => f.write_str("the input was not sent"),
            NetError::Protocol(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for NetError {}

/// The slot a session's server or client lives in, shared by every copy of its handle: freed, it is empty for all of
/// them, and an object made later never takes its place.
pub(crate) struct Slot<T>(Arc<Mutex<Option<Arc<T>>>>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Slot<T> {
    pub(crate) fn new(object: Arc<T>) -> Self {
        Self(Arc::new(Mutex::new(Some(object))))
    }

    /// A slot whose object is gone.
    #[cfg(test)]
    pub(crate) fn closed() -> Self {
        Self(Arc::new(Mutex::new(None)))
    }

    /// The live object.
    pub(crate) fn get(&self) -> Option<Arc<T>> {
        self.0.lock().clone()
    }

    /// The object taken out: from now on nothing is found here.
    pub(crate) fn take(&self) -> Option<Arc<T>> {
        self.0.lock().take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_give_back_the_engine_codes() {
        assert_eq!(status_code(Ok(())), 0);
        assert_eq!(status_code(Err(NetError::Gone)), 3);
        assert_eq!(status_code(Err(NetError::XferRefused)), 3);
        assert_eq!(status_code(Err(NetError::NotConnected)), 2);
        assert_eq!(status_code(Err(NetError::Dropped)), 7);
        assert_eq!(status_code(Err(NetError::Protocol(ProtocolError::Unavailable))), 9);
    }

    #[test]
    fn a_freed_object_is_gone_for_every_copy_of_its_handle() {
        let object = Arc::new(5);
        let slot = Slot::new(object.clone());
        let copy = slot.clone();
        assert_eq!(copy.get().as_deref(), Some(&5));
        assert_eq!(slot.take().as_deref(), Some(&5));
        assert!(copy.get().is_none());
        assert!(copy.take().is_none());
        assert_eq!(Arc::strong_count(&object), 1);
        assert!(Slot::<i32>::closed().get().is_none());
    }
}
