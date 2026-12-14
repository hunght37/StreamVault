//! Loopback Shaka ClearKey header/CORS proxy and LAN remote control HTTP server.

pub mod error;
mod proxy_registry;
pub mod remote_server;
pub mod remote_types;
pub mod shaka_proxy;

pub use error::RemoteError;
pub use remote_server::{RemoteControlServer, MAX_REMOTE_BODY_BYTES};
pub use remote_types::{
    RemoteCommand, RemoteControlStatus, RemoteControlStatusUpdate, RemotePortal,
};
pub use shaka_proxy::LoopbackProxy;

pub fn crate_name() -> &'static str {
    "sv-remote"
}
