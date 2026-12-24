//! The extension's life: the handshake, one handler at a time, the end.

use std::any::Any;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};

use aura_protocol::types::{
    DidChangeConfigurationParams, DidChangeParams, DidChangeWorkspaceFoldersParams, DidOpenParams,
    DocumentParams, ExecuteCommandParams, InitializeParams, InitializeResult,
};
use aura_protocol::{method, rpc};
use serde_json::Value;

use crate::commands::Handler;
use crate::workspace::{self, Documents, Listeners};
use crate::{Client, Commands, Error, Result, Window, Workspace};

pub trait Extension {
    /// Commands the manifest does not contribute, named to Aura at the start.
    fn declared_commands(&self) -> Vec<String> {
        Vec::new()
    }

    /// Called once, when Aura has started the extension: register commands
    /// and event handlers here.
    fn activate(&mut self, cx: &mut Context) -> Result<()>;

    /// Called before the process ends. Aura waits 5 seconds.
    fn deactivate(&mut self, _cx: &mut Context) -> Result<()> {
        Ok(())
    }
}

pub struct Context {
    pub(crate) client: Client,
    pub(crate) initialize: InitializeParams,
    pub(crate) commands: HashMap<String, Handler>,
    pub(crate) documents: Documents,
    pub(crate) listeners: Listeners,
    subscriptions: Vec<Box<dyn Any>>,
}

impl Context {
    pub fn commands(&mut self) -> Commands<'_> {
        Commands { cx: self }
    }

    pub fn window(&self) -> Window<'_> {
        self.client.window()
    }

    pub fn workspace(&mut self) -> Workspace<'_> {
        Workspace { cx: self }
    }

    /// What Aura said in `initialize`, kept up to date where Aura tells.
    pub fn initialize_params(&self) -> &InitializeParams {
        &self.initialize
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Keeps `value`, such as a status bar item, alive until the extension ends.
    pub fn subscribe(&mut self, value: impl Any) {
        self.subscriptions.push(Box::new(value));
    }

    /// Runs `work` on a thread of its own. A panic in it is logged.
    pub fn spawn(&self, work: impl FnOnce(Client) + Send + 'static) {
        let client = self.client.clone();
        std::thread::spawn(move || {
            let inner = client.clone();
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| work(inner))) {
                log_error(&client, &panicked(&*panic));
            }
        });
    }

    /// Runs a handler of the extension's; a panic is an error of it.
    pub(crate) fn guard<T>(&mut self, handler: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        catch_unwind(AssertUnwindSafe(|| handler(self)))
            .unwrap_or_else(|panic| Err(Error::Message(panicked(&*panic))))
    }

    pub(crate) fn report(&self, what: &str, error: &Error) {
        log_error(&self.client, &format!("{what}: {error}"));
    }
}

fn panicked(panic: &(dyn Any + Send)) -> String {
    let text = panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message");
    format!("The extension panicked: {text}")
}

fn log_error(client: &Client, text: &str) {
    // With the connection gone there is nobody left to tell.
    let _ = client
        .window()
        .log_message(aura_protocol::types::message_type::ERROR, text);
}

/// Runs `extension` over standard input and output until Aura ends it.
pub fn run(extension: impl Extension) -> Result<()> {
    run_on(
        extension,
        BufReader::new(std::io::stdin()),
        std::io::stdout(),
    )
}

/// [`run`] over any pair of streams.
pub fn run_on(
    mut extension: impl Extension,
    input: impl BufRead + Send + 'static,
    output: impl Write + Send + 'static,
) -> Result<()> {
    let (client, incoming) = Client::connect(input, output);
    let mut context = None;
    let mut activated = false;
    for message in incoming {
        let name = message["method"].as_str().unwrap_or_default();
        let id = message.get("id");
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        if name == method::EXIT {
            break;
        }
        if name == method::INITIALIZE {
            let Some(id) = id else { continue };
            match serde_json::from_value::<InitializeParams>(params) {
                Ok(initialize) => {
                    context = Some(Context {
                        client: client.clone(),
                        initialize,
                        commands: HashMap::new(),
                        documents: Documents::default(),
                        listeners: Listeners::default(),
                        subscriptions: Vec::new(),
                    });
                    let result = InitializeResult::new("utf-16", extension.declared_commands());
                    client.send(&rpc::response(id, serde_json::to_value(result)?))?;
                }
                Err(error) => {
                    client.send(&rpc::error(id, rpc::INVALID_PARAMS, &error.to_string()))?
                }
            }
            continue;
        }
        let Some(cx) = context.as_mut() else {
            if let Some(id) = id {
                client.send(&rpc::error(id, rpc::NOT_INITIALIZED, "Not initialized."))?;
            }
            continue;
        };
        match (name, id) {
            (method::INITIALIZED, None) if !activated => {
                activated = true;
                if let Err(error) = cx.guard(|cx| extension.activate(cx)) {
                    cx.report("activate failed", &error);
                }
            }
            (method::SHUTDOWN, Some(id)) => {
                if std::mem::take(&mut activated)
                    && let Err(error) = cx.guard(|cx| extension.deactivate(cx))
                {
                    cx.report("deactivate failed", &error);
                }
                cx.subscriptions.clear();
                client.send(&rpc::response(id, Value::Null))?;
            }
            (method::EXECUTE_COMMAND, Some(id)) => {
                let answer = match execute(cx, params) {
                    Ok(value) => rpc::response(id, value),
                    Err(error) => rpc::error(id, rpc::INTERNAL_ERROR, &error.to_string()),
                };
                client.send(&answer)?;
            }
            (_, Some(id)) => client.send(&rpc::error(
                id,
                rpc::METHOD_NOT_FOUND,
                &format!("The extension does not serve {name}."),
            ))?,
            (_, None) => {
                if let Err(error) = notified(cx, name, params) {
                    cx.report(name, &error);
                }
            }
        }
    }
    Ok(())
}

fn execute(cx: &mut Context, params: Value) -> Result<Value> {
    let params: ExecuteCommandParams = serde_json::from_value(params)?;
    let Some(mut handler) = cx.commands.remove(&params.command) else {
        return Err(Error::Message(format!(
            "The command '{}' has no handler.",
            params.command
        )));
    };
    let result = cx.guard(|cx| handler(cx, params.arguments));
    // Unless the handler put another in its place.
    cx.commands.entry(params.command).or_insert(handler);
    if let Err(error) = &result {
        cx.report("A command failed", error);
    }
    result
}

/// A notification of Aura's: an unknown one is ignored.
fn notified(cx: &mut Context, name: &str, params: Value) -> Result<()> {
    match name {
        method::DID_OPEN => {
            let params: DidOpenParams = serde_json::from_value(params)?;
            workspace::opened(cx, params.text_document);
        }
        method::DID_CHANGE => {
            workspace::changed(cx, serde_json::from_value::<DidChangeParams>(params)?);
        }
        method::DID_SAVE => {
            let params: DocumentParams = serde_json::from_value(params)?;
            workspace::saved(cx, &params.text_document.uri);
        }
        method::DID_CLOSE => {
            let params: DocumentParams = serde_json::from_value(params)?;
            workspace::closed(cx, &params.text_document.uri);
        }
        method::CONFIGURATION_CHANGED => {
            let params: DidChangeConfigurationParams = serde_json::from_value(params)?;
            workspace::configured(cx, &params.settings);
        }
        method::WORKSPACE_FOLDERS_CHANGED => {
            let params: DidChangeWorkspaceFoldersParams = serde_json::from_value(params)?;
            workspace::folders_changed(cx, &params.event);
        }
        _ => {}
    }
    Ok(())
}
