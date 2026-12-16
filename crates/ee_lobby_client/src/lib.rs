//! The lobby service's client (docs/progress/lobby-protocol-plan.md P2 and P5): [`client`] (the REST operations,
//! tokens, the event stream) and [`relay`] (a launched game's traffic over the relay's WebSocket).

pub mod client;
pub mod relay;
