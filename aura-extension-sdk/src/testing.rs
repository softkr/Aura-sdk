//! A host that stands in for Aura, so an extension is tested without it.
//!
//! It speaks the protocol, refuses what the manifest's permissions do not
//! allow, and answers requests as the test scripts them. It is not Aura: it
//! keeps none of Aura's limits and touches no file.

use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use aura_protocol::manifest::Manifest;
use aura_protocol::permission::Permission;
use aura_protocol::types::{InitializeParams, Validation, WorkspaceFolder};
use aura_protocol::version::PROTOCOL_VERSION;
use aura_protocol::{framing, method, rpc};
use serde_json::{Value, json};

use crate::{Extension, RpcError};

/// How long the host waits for the extension before the test fails.
const PATIENCE: Duration = Duration::from_secs(10);

/// What the host does with a message of the extension. A notification takes
/// only [`Answer::Notify`]; anything else is nothing for it.
pub enum Answer {
    Ok(Value),
    Err(RpcError),
    /// No answer until the extension cancels the request.
    Hold,
    /// The user types these values in the input box, then accepts the last.
    Type(Vec<String>),
    /// Sends this notification back. A request is then answered `null`.
    Notify(&'static str, Value),
}

type Responder = Box<dyn FnMut(&Value) -> Answer>;

pub struct FakeHost {
    permissions: Vec<Permission>,
    commands: Vec<String>,
    folders: Vec<WorkspaceFolder>,
    responders: HashMap<String, Responder>,
    link: Option<Link>,
    child: Option<Child>,
    next: i64,
    channels: u32,
    received: Vec<(String, Value)>,
    validations: Vec<Option<Validation>>,
    violations: Vec<String>,
    held: Vec<Value>,
    initialize_result: Value,
}

struct Link {
    out: Box<dyn Write>,
    incoming: Receiver<Value>,
}

impl Default for FakeHost {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeHost {
    pub fn new() -> Self {
        Self {
            permissions: Vec::new(),
            commands: Vec::new(),
            folders: Vec::new(),
            responders: HashMap::new(),
            link: None,
            child: None,
            next: 1,
            channels: 0,
            received: Vec::new(),
            validations: Vec::new(),
            violations: Vec::new(),
            held: Vec::new(),
            initialize_result: Value::Null,
        }
    }

    /// With the permissions and the commands of a `package.json`.
    pub fn from_manifest(manifest: &Manifest) -> Self {
        let mut host = Self::new();
        if let Some(aura) = &manifest.aura {
            host.permissions = aura.permissions.clone();
        }
        host.commands = manifest.commands().into_iter().map(str::to_owned).collect();
        host
    }

    pub fn permissions(&mut self, permissions: &[Permission]) -> &mut Self {
        self.permissions = permissions.to_vec();
        self
    }

    /// The commands of the extension's own.
    pub fn commands(&mut self, commands: &[&str]) -> &mut Self {
        self.commands = commands.iter().map(|c| (*c).to_owned()).collect();
        self
    }

    pub fn folder(&mut self, uri: &str, name: &str) -> &mut Self {
        self.folders.push(WorkspaceFolder {
            uri: uri.to_owned(),
            name: name.to_owned(),
        });
        self
    }

    /// Scripts what the host does with the extension's `method`.
    pub fn on(
        &mut self,
        method: &str,
        responder: impl FnMut(&Value) -> Answer + 'static,
    ) -> &mut Self {
        self.responders
            .insert(method.to_owned(), Box::new(responder));
        self
    }

    /// Runs the extension on a thread and does the handshake.
    pub fn start(&mut self, extension: impl Extension + Send + 'static) {
        let (input, to_extension) = std::io::pipe().expect("a pipe");
        let (from_extension, output) = std::io::pipe().expect("a pipe");
        std::thread::spawn(move || crate::run_on(extension, BufReader::new(input), output));
        self.connect(to_extension, from_extension);
    }

    /// Starts a built extension and does the handshake.
    pub fn spawn(&mut self, mut command: Command) {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the extension starts");
        let stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        self.child = Some(child);
        self.connect(stdin, stdout);
    }

    fn connect(&mut self, out: impl Write + 'static, input: impl std::io::Read + Send + 'static) {
        let (sender, incoming) = mpsc::channel();
        std::thread::spawn(move || {
            let mut input = BufReader::new(input);
            while let Ok(Some(message)) = framing::read(&mut input) {
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        self.link = Some(Link {
            out: Box::new(out),
            incoming,
        });
        let params = InitializeParams {
            protocol_version: PROTOCOL_VERSION.to_string(),
            client_info: aura_protocol::types::ClientInfo {
                name: "Aura".to_owned(),
                version: "0.0.0".to_owned(),
            },
            extension: aura_protocol::types::ExtensionInfo {
                id: "test.extension".to_owned(),
                version: "0.0.0".to_owned(),
                path: ".".to_owned(),
            },
            workspace_folder: self.folders.first().map(|folder| folder.uri.clone()),
            workspace_folders: self.folders.clone(),
            trusted: true,
            activation_event: "onStartupFinished".to_owned(),
            position_encodings: vec!["utf-8".to_owned(), "utf-16".to_owned()],
            log_level: "info".to_owned(),
            capabilities: aura_protocol::types::ClientCapabilities {
                methods: method::FROM_EXTENSION
                    .iter()
                    .map(|row| row.name.to_owned())
                    .collect(),
            },
            storage_path: None,
        };
        let params = serde_json::to_value(params).expect("serializable");
        self.initialize_result = self
            .request(method::INITIALIZE, params)
            .expect("initialize is answered");
        self.notify(method::INITIALIZED, json!({}));
        self.sync();
    }

    fn write(&mut self, message: &Value) {
        let link = self.link.as_mut().expect("the host was started");
        framing::write(&mut link.out, message).expect("the extension is there");
    }

    fn read(&mut self) -> Value {
        let link = self.link.as_mut().expect("the host was started");
        link.incoming
            .recv_timeout(PATIENCE)
            .expect("the extension sends within 10 seconds")
    }

    pub fn notify(&mut self, method: &str, params: Value) {
        self.write(&rpc::notification(method, params));
    }

    /// Sends a request and serves the extension until it answers.
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, RpcError> {
        let id = json!(format!("host-{}", self.next));
        self.next += 1;
        self.write(&rpc::request(&id, method, params));
        loop {
            let message = self.read();
            if message.get("method").is_some() {
                self.serve(&message);
            } else if message["id"] == id {
                return match message.get("error") {
                    Some(error) => Err(RpcError {
                        code: error["code"].as_i64().unwrap_or_default(),
                        message: error["message"].as_str().unwrap_or_default().to_owned(),
                    }),
                    None => Ok(message["result"].clone()),
                };
            }
        }
    }

    pub fn execute_command(
        &mut self,
        command: &str,
        arguments: Vec<Value>,
    ) -> Result<Value, RpcError> {
        self.request(
            method::EXECUTE_COMMAND,
            json!({"command": command, "arguments": arguments}),
        )
    }

    /// Returns when the extension has handled everything sent to it, and the
    /// host what it sent meanwhile on that thread.
    pub fn sync(&mut self) {
        // Any request the extension does not serve: it answers in turn.
        let _ = self.request("test/sync", Value::Null);
    }

    /// `shutdown` and `exit`.
    pub fn shutdown(&mut self) {
        let id = json!(method::SHUTDOWN_ID);
        self.write(&rpc::request(&id, method::SHUTDOWN, Value::Null));
        loop {
            let message = self.read();
            if message.get("method").is_some() {
                self.serve(&message);
            } else if message["id"] == id {
                break;
            }
        }
        self.notify(method::EXIT, Value::Null);
        if let Some(mut child) = self.child.take() {
            let status = child.wait().expect("the extension ends");
            assert!(status.success(), "the extension ended with {status}");
        }
    }

    /// The parameters of every `method` the extension sent, in order.
    pub fn received(&self, method: &str) -> Vec<Value> {
        self.received
            .iter()
            .filter(|(name, _)| name == method)
            .map(|(_, params)| params.clone())
            .collect()
    }

    /// What `validateInput` answered for each value typed.
    pub fn validations(&self) -> &[Option<Validation>] {
        &self.validations
    }

    /// What Aura would have refused.
    pub fn violations(&self) -> &[String] {
        &self.violations
    }

    pub fn initialize_result(&self) -> &Value {
        &self.initialize_result
    }

    /// Why Aura would refuse the message.
    fn refusal(&self, name: &str, params: &Value, request: bool) -> Option<(i64, String)> {
        let Some(row) = method::from_extension(name) else {
            return Some((
                rpc::METHOD_NOT_FOUND,
                format!("Aura does not serve {name}."),
            ));
        };
        if row.request != request {
            let as_what = if request { "request" } else { "notification" };
            return Some((
                rpc::METHOD_NOT_FOUND,
                format!("Aura does not serve {name} as a {as_what}."),
            ));
        }
        let own = params["command"]
            .as_str()
            .is_some_and(|c| self.commands.iter().any(|own| own == c));
        let needs = if name == method::COMMANDS_EXECUTE && !own {
            Some(Permission::Commands)
        } else {
            row.needs
        };
        needs
            .filter(|permission| !self.permissions.contains(permission))
            .map(|permission| {
                (
                    rpc::REFUSED,
                    format!("{name} needs the {} permission.", permission.name()),
                )
            })
    }

    fn serve(&mut self, message: &Value) {
        let name = message["method"].as_str().unwrap_or_default().to_owned();
        let params = message["params"].clone();
        let id = message.get("id").cloned();
        self.received.push((name.clone(), params.clone()));
        if let Some((code, why)) = self.refusal(&name, &params, id.is_some()) {
            self.violations.push(why.clone());
            if let Some(id) = id {
                self.write(&rpc::error(&id, code, &why));
            }
            return;
        }
        if name == method::CANCEL_REQUEST {
            if let Some(at) = self.held.iter().position(|held| *held == params["id"]) {
                let held = self.held.remove(at);
                self.write(&rpc::error(
                    &held,
                    rpc::REQUEST_CANCELLED,
                    "The request was cancelled.",
                ));
            }
            return;
        }
        let answer = self
            .responders
            .get_mut(&name)
            .map(|respond| respond(&params));
        let Some(id) = id else {
            if let Some(Answer::Notify(method, params)) = answer {
                self.notify(method, params);
            }
            return;
        };
        let answer = answer.unwrap_or_else(|| self.unscripted(&name));
        match answer {
            Answer::Ok(value) => self.write(&rpc::response(&id, value)),
            Answer::Err(error) => self.write(&rpc::error(&id, error.code, &error.message)),
            Answer::Hold => self.held.push(id),
            Answer::Notify(method, params) => {
                self.notify(method, params);
                self.write(&rpc::response(&id, Value::Null));
            }
            Answer::Type(values) => self.type_into(&id, &params, values.into()),
        }
    }

    /// Output channels and progress work without a script.
    fn unscripted(&mut self, name: &str) -> Answer {
        match name {
            method::OUTPUT_CREATE => {
                self.channels += 1;
                Answer::Ok(json!({"channel": self.channels}))
            }
            method::PROGRESS_CREATE => Answer::Ok(Value::Null),
            _ => Answer::Err(RpcError {
                code: rpc::INTERNAL_ERROR,
                message: format!("The test scripted no answer to {name}."),
            }),
        }
    }

    fn type_into(&mut self, input: &Value, params: &Value, mut values: VecDeque<String>) {
        let mut last = String::new();
        while let Some(value) = values.pop_front() {
            if params["validate"] == true {
                let ask = json!({"id": input, "value": value});
                let id = json!(format!("host-{}", self.next));
                self.next += 1;
                self.write(&rpc::request(&id, method::VALIDATE_INPUT, ask));
                let found = loop {
                    let message = self.read();
                    if message.get("method").is_some() {
                        self.serve(&message);
                    } else if message["id"] == id {
                        break message["result"].clone();
                    }
                };
                self.validations
                    .push(serde_json::from_value(found).expect("a validation or null"));
            }
            last = value;
        }
        self.write(&rpc::response(input, json!({"value": last})));
    }
}

impl Drop for FakeHost {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // A test that failed left it running.
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
