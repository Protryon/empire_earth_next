//! The network engine, TCP transport and lobby service.

/// Asynchronous HTTP/HTTPS transport for the AI language model (`docs/progress/c2-tokio-plan.md` C2.6).
#[cfg(not(target_arch = "wasm32"))]
pub mod llm;
pub mod lobby;
/// Sessions, peers and the lockstep transport.
#[cfg(not(target_os = "unknown"))]
pub mod net;
#[cfg(not(target_arch = "wasm32"))]
pub mod runtime;
#[cfg(not(target_os = "unknown"))]
pub mod tcp;
