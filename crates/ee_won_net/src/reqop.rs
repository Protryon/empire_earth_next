//! What a `ServerRequestOp`'s `CheckResponse` did ([`Checked`]), for the derived ops on the Rust op base
//! (reqhost.rs: the certificate request, certhost.rs), and the hex form their descriptions use.
//!
//! A reply the original read past its end threw `ReadBufferException` out of `CheckResponse` (the base's exchange
//! catches it): that is [`Checked::Cut`]. An invalid header was `InvalidReplyHeader()` (the base's server error,
//! then the next server): [`Checked::InvalidHeader`].
//!
//! The DB proxy ops and the Internet request ops derived here (contest, ping, user id, version check, the account
//! requests) went with the WON Internet lobby.

/// What `CheckResponse` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    /// it returned this status
    Status(i32),
    /// it returned `InvalidReplyHeader()`
    InvalidHeader,
    /// a read past the reply's end threw
    Cut,
    /// it returned `RecvServerDatagram()`
    Datagram,
    /// `SetLastServerError(error); return WS_ServerReq_TryNextServer`
    ServerError(i32),
}

/// The bytes as lowercase hex, `-` for none.
pub(crate) fn hex(d: &[u8]) -> String {
    if d.is_empty() {
        return "-".into();
    }
    d.iter().map(|b| format!("{b:02x}")).collect()
}
