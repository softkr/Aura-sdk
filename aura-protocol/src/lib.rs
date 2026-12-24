//! The protocol between the Aura editor and its extensions: JSON-RPC 2.0 over
//! the extension process's standard input and output, framed as LSP frames it.
//!
//! An extension is usually written with `aura-extension-sdk`; this crate is the
//! definition both sides share.

#![forbid(unsafe_code)]

pub mod framing;
pub mod limits;
pub mod manifest;
pub mod method;
pub mod permission;
pub mod rpc;
pub mod types;
pub mod version;

/// The environment variable that holds the extension's `publisher.name`.
pub const ENV_EXTENSION_ID: &str = "AURA_EXTENSION_ID";
/// The environment variable that holds Aura's protocol version.
pub const ENV_PROTOCOL_VERSION: &str = "AURA_PROTOCOL_VERSION";
