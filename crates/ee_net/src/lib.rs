//! The network engine, TCP transport and lobby service.

/// Asynchronous HTTP/HTTPS transport for the AI language model (`docs/progress/c2-tokio-plan.md` C2.6).
#[cfg(not(target_arch = "wasm32"))]
pub mod llm;
/// The Internet lobby service for the UI (docs/progress/lobby-protocol-plan.md P2).
pub mod lobby;
/// Sessions, peers and the lockstep transport.
#[cfg(not(target_os = "unknown"))]
pub mod net;
/// The single async networking runtime (`tokio`, docs/progress/c2-tokio-plan.md C2.1).
#[cfg(not(target_arch = "wasm32"))]
pub mod runtime;
#[cfg(not(target_os = "unknown"))]
pub mod tcp;
