//! Write extensions for the Aura editor in Rust.
//!
//! An extension is a program Aura starts. Implement [`Extension`] and hand it
//! to [`run`]:
//!
//! ```no_run
//! use aura_ext::{Context, Extension, Result, run};
//!
//! struct Hello;
//!
//! impl Extension for Hello {
//!     fn activate(&mut self, cx: &mut Context) -> Result<()> {
//!         cx.commands().register("hello.say", |cx, _args| {
//!             let folders = cx.workspace().workspace_folders().len();
//!             cx.window()
//!                 .show_information_message(&format!("Hello, {folders} folder(s)"), &[])?;
//!             Ok(serde_json::Value::Null)
//!         });
//!         Ok(())
//!     }
//! }
//!
//! fn main() -> Result<()> {
//!     run(Hello)
//! }
//! ```
//!
//! Standard output is the protocol's: never print to it. Use
//! [`Window::log_message`] or an output channel; do not rely on standard error.
//!
//! Handlers run one at a time on one thread. A request blocks until Aura
//! answers; long work goes to [`Context::spawn`].

#![forbid(unsafe_code)]

mod client;
mod commands;
mod context;
pub mod testing;
mod window;
mod workspace;

pub use aura_protocol as protocol;
pub use client::{Canceller, Client, Pending};
pub use commands::Commands;
pub use context::{Context, Extension, run, run_on};
pub use window::{OutputChannel, Progress, StatusBarAlignment, StatusBarItem, Window};
pub use workspace::{ConfigurationTarget, Workspace};

/// An error answer of JSON-RPC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcError {
    /// One of `protocol::rpc`'s codes.
    pub code: i64,
    pub message: String,
}

#[derive(Debug)]
pub enum Error {
    /// Aura refused or failed a request.
    Rpc(RpcError),
    /// The connection is over, or Aura is shutting the extension down.
    Closed,
    Io(std::io::Error),
    /// A message did not have the shape the protocol gives it.
    Json(serde_json::Error),
    Message(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rpc(error) => f.write_str(&error.message),
            Self::Closed => f.write_str("The connection to Aura is closed."),
            Self::Io(error) => error.fmt(f),
            Self::Json(error) => error.fmt(f),
            Self::Message(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}

impl From<&str> for Error {
    fn from(message: &str) -> Self {
        Self::Message(message.to_owned())
    }
}
