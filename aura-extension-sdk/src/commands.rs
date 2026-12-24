//! `vscode.commands`.

use aura_protocol::method;
use aura_protocol::types::ExecuteCommandParams;
use serde_json::{Value, json};

use crate::{Context, Result};

pub(crate) type Handler = Box<dyn FnMut(&mut Context, Vec<Value>) -> Result<Value> + Send>;

pub struct Commands<'a> {
    pub(crate) cx: &'a mut Context,
}

impl Commands<'_> {
    /// Handles `command`, which the manifest contributes or
    /// [`crate::Extension::declared_commands`] names.
    pub fn register(
        &mut self,
        command: &str,
        handler: impl FnMut(&mut Context, Vec<Value>) -> Result<Value> + Send + 'static,
    ) {
        self.cx
            .commands
            .insert(command.to_owned(), Box::new(handler));
    }

    /// Runs a command of Aura's or an extension's; another's needs the
    /// `commands` permission. Aura 1.0 always answers `null`.
    pub fn execute(&mut self, command: &str, arguments: Vec<Value>) -> Result<Value> {
        let params = ExecuteCommandParams {
            command: command.to_owned(),
            arguments,
        };
        self.cx.client.request(method::COMMANDS_EXECUTE, params)
    }

    /// The command ids: its own, and every one with the `commands` permission.
    pub fn get_commands(&mut self) -> Result<Vec<String>> {
        self.cx.client.request(method::COMMANDS_LIST, json!({}))
    }
}
