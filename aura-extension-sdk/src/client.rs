//! The connection to Aura: it can be cloned and used from any thread.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use aura_protocol::{framing, method, rpc};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::{Error, Result, RpcError, Window};

/// What reaches a thread that waits for the answer to its request.
enum Reply {
    Answer(std::result::Result<Value, RpcError>),
    /// `validateInput` for the input box it waits on.
    Validate {
        id: Value,
        value: String,
    },
}

struct Shared {
    out: Mutex<Box<dyn Write + Send>>,
    waiting: Mutex<HashMap<i64, Sender<Reply>>>,
    next: AtomicI64,
    cancelled_progress: Mutex<HashSet<String>>,
    closed: AtomicBool,
}

/// A thread that panicked while it held a lock left nothing half done here.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone)]
pub struct Client(Arc<Shared>);

impl Client {
    /// A client that writes to `output`, and the thread that reads `input`:
    /// answers go to who waits for them, the rest to the receiver.
    pub(crate) fn connect(
        input: impl BufRead + Send + 'static,
        output: impl Write + Send + 'static,
    ) -> (Self, Receiver<Value>) {
        let client = Self(Arc::new(Shared {
            out: Mutex::new(Box::new(output)),
            waiting: Mutex::default(),
            next: AtomicI64::new(1),
            cancelled_progress: Mutex::default(),
            closed: AtomicBool::new(false),
        }));
        let (incoming, received) = mpsc::channel();
        let reader = client.clone();
        std::thread::spawn(move || reader.read(input, &incoming));
        (client, received)
    }

    fn read(&self, mut input: impl BufRead, incoming: &Sender<Value>) {
        while let Ok(Some(message)) = framing::read(&mut input) {
            let Some(name) = message["method"].as_str() else {
                self.answered(&message);
                continue;
            };
            match name {
                method::VALIDATE_INPUT => {
                    let id = message["id"].clone();
                    let value = message["params"]["value"].as_str().unwrap_or_default();
                    let waiting = message["params"]["id"]
                        .as_i64()
                        .and_then(|of| lock(&self.0.waiting).get(&of).cloned());
                    let reply = Reply::Validate {
                        id: id.clone(),
                        value: value.to_owned(),
                    };
                    if waiting.is_none_or(|sender| sender.send(reply).is_err()) {
                        let _ = self.send(&rpc::response(&id, Value::Null));
                    }
                    continue;
                }
                method::PROGRESS_CANCEL => {
                    lock(&self.0.cancelled_progress).insert(message["params"]["token"].to_string());
                    continue;
                }
                // Frees a handler that waits, so that it can end.
                method::SHUTDOWN => lock(&self.0.waiting).clear(),
                _ => {}
            }
            if incoming.send(message).is_err() {
                break;
            }
        }
        self.0.closed.store(true, Ordering::SeqCst);
        lock(&self.0.waiting).clear();
    }

    fn answered(&self, message: &Value) {
        let Some(id) = message["id"].as_i64() else {
            return;
        };
        let Some(sender) = lock(&self.0.waiting).remove(&id) else {
            return;
        };
        let answer = match message.get("error") {
            Some(error) => Err(RpcError {
                code: error["code"].as_i64().unwrap_or(rpc::INTERNAL_ERROR),
                message: error["message"].as_str().unwrap_or_default().to_owned(),
            }),
            None => Ok(message["result"].clone()),
        };
        let _ = sender.send(Reply::Answer(answer));
    }

    pub(crate) fn send(&self, message: &Value) -> Result<()> {
        framing::write(&mut *lock(&self.0.out), message)?;
        Ok(())
    }

    /// Sends a notification. `protocol::method` has the names.
    pub fn notify(&self, method: &str, params: impl Serialize) -> Result<()> {
        self.send(&rpc::notification(method, serde_json::to_value(params)?))
    }

    /// Sends a request and returns what waits for its answer.
    pub fn start(&self, method: &str, params: impl Serialize) -> Result<Pending> {
        let params = serde_json::to_value(params)?;
        let id = self.0.next.fetch_add(1, Ordering::SeqCst);
        let (sender, reply) = mpsc::channel();
        lock(&self.0.waiting).insert(id, sender);
        if self.0.closed.load(Ordering::SeqCst) {
            lock(&self.0.waiting).remove(&id);
            return Err(Error::Closed);
        }
        self.send(&rpc::request(&json!(id), method, params))?;
        Ok(Pending {
            client: self.clone(),
            id,
            reply,
        })
    }

    /// Sends a request and waits for its answer.
    pub fn request<R: DeserializeOwned>(&self, method: &str, params: impl Serialize) -> Result<R> {
        Ok(serde_json::from_value(self.start(method, params)?.wait()?)?)
    }

    pub fn window(&self) -> Window<'_> {
        Window { client: self }
    }

    pub(crate) fn progress_cancelled(&self, token: &Value) -> bool {
        lock(&self.0.cancelled_progress).contains(&token.to_string())
    }

    pub(crate) fn forget_progress(&self, token: &Value) {
        lock(&self.0.cancelled_progress).remove(&token.to_string());
    }
}

/// A request that waits for its answer.
pub struct Pending {
    client: Client,
    id: i64,
    reply: Receiver<Reply>,
}

impl Pending {
    /// Blocks until Aura answers.
    pub fn wait(self) -> Result<Value> {
        self.wait_validating(|_| Value::Null)
    }

    /// [`Pending::wait`], answering `validateInput` meanwhile.
    pub(crate) fn wait_validating(self, mut validate: impl FnMut(&str) -> Value) -> Result<Value> {
        loop {
            match self.reply.recv() {
                Ok(Reply::Answer(answer)) => return answer.map_err(Error::Rpc),
                Ok(Reply::Validate { id, value }) => {
                    let found = validate(&value);
                    self.client.send(&rpc::response(&id, found))?;
                }
                Err(_) => return Err(Error::Closed),
            }
        }
    }

    pub(crate) fn id(&self) -> i64 {
        self.id
    }

    /// Cancels this request from another place while one thread waits.
    pub fn canceller(&self) -> Canceller {
        Canceller {
            client: self.client.clone(),
            id: self.id(),
        }
    }
}

pub struct Canceller {
    client: Client,
    id: i64,
}

impl Canceller {
    /// `$/cancelRequest`: the request is answered with
    /// `protocol::rpc::REQUEST_CANCELLED`, unless its answer came first.
    pub fn cancel(&self) -> Result<()> {
        self.client
            .notify(method::CANCEL_REQUEST, json!({"id": self.id}))
    }
}
