//! Robust client for Discord's local RPC/IPC protocol.
//!
//! Layers (each testable on its own):
//! * [`codec`] – frame encoding/decoding
//! * [`connection`] – one live connection: request/response with timeouts + event stream
//! * [`gateway`] – bot Gateway connection, the only source of "who is streaming"
//! * [`session`] – supervisor: discovery, auth, subscriptions, reconnect, published [`model::Snapshot`]

pub mod auth;
pub mod codec;
pub mod connection;
pub mod gateway;
pub mod model;
pub mod session;
pub mod transport;

pub use connection::{Connection, Incoming, RpcError};
pub use model::*;
pub use session::{spawn, Deps, SessionConfig, SessionHandle};
