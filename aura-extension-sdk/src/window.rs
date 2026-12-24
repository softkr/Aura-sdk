//! `vscode.window`: messages, pickers, the status bar, output and progress.

use std::sync::atomic::{AtomicU64, Ordering};

use aura_protocol::method;
use aura_protocol::types::{
    CreateOutputParams, CreateOutputResult, InputBoxParams, InputBoxResult, MessageAction,
    MessageParams, MessageRequestParams, OutputParams, ProgressParams, ProgressToken,
    ProgressValue, QuickPickParams, QuickPickResult, Range, ShowDocumentParams,
    StatusBarItemParams, SuccessResult, Validation, message_type,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Client, Result};

#[derive(Clone, Copy)]
pub struct Window<'a> {
    pub(crate) client: &'a Client,
}

#[derive(Deserialize)]
struct Pressed {
    title: String,
}

impl Window<'_> {
    /// Writes a line to Aura's log of the extension. `kind` is of
    /// `protocol::types::message_type`.
    pub fn log_message(&self, kind: u8, message: &str) -> Result<()> {
        let params = MessageParams {
            kind,
            message: message.to_owned(),
        };
        self.client.notify(method::LOG_MESSAGE, params)
    }

    fn message(&self, kind: u8, message: &str, actions: &[&str]) -> Result<Option<String>> {
        if actions.is_empty() {
            let params = MessageParams {
                kind,
                message: message.to_owned(),
            };
            self.client.notify(method::SHOW_MESSAGE, params)?;
            return Ok(None);
        }
        let params = MessageRequestParams {
            kind,
            message: message.to_owned(),
            actions: actions
                .iter()
                .map(|title| MessageAction {
                    title: (*title).to_owned(),
                    is_close_affordance: false,
                })
                .collect(),
            modal: false,
            detail: None,
        };
        let pressed: Option<Pressed> = self.client.request(method::SHOW_MESSAGE_REQUEST, params)?;
        Ok(pressed.map(|pressed| pressed.title))
    }

    /// With `actions`, waits and answers the one pressed, or `None` when the
    /// message was closed. With none, returns at once.
    pub fn show_information_message(
        &self,
        message: &str,
        actions: &[&str],
    ) -> Result<Option<String>> {
        self.message(message_type::INFO, message, actions)
    }

    /// See [`Window::show_information_message`].
    pub fn show_warning_message(&self, message: &str, actions: &[&str]) -> Result<Option<String>> {
        self.message(message_type::WARNING, message, actions)
    }

    /// See [`Window::show_information_message`].
    pub fn show_error_message(&self, message: &str, actions: &[&str]) -> Result<Option<String>> {
        self.message(message_type::ERROR, message, actions)
    }

    /// The positions in `pick.items` that were chosen; `None` when closed.
    pub fn show_quick_pick(&self, pick: QuickPickParams) -> Result<Option<Vec<usize>>> {
        let found: Option<QuickPickResult> = self.client.request(method::SHOW_QUICK_PICK, pick)?;
        Ok(found.map(|found| found.indices))
    }

    /// The text entered; `None` when closed.
    pub fn show_input_box(&self, mut input: InputBoxParams) -> Result<Option<String>> {
        input.validate = false;
        let found: Option<InputBoxResult> = self.client.request(method::SHOW_INPUT_BOX, input)?;
        Ok(found.map(|found| found.value))
    }

    /// [`Window::show_input_box`], with `validate` run on this thread as the
    /// user types. Aura shows nothing for an answer later than a second.
    pub fn show_validated_input_box(
        &self,
        mut input: InputBoxParams,
        mut validate: impl FnMut(&str) -> Option<Validation>,
    ) -> Result<Option<String>> {
        input.validate = true;
        let answer = self
            .client
            .start(method::SHOW_INPUT_BOX, input)?
            .wait_validating(|value| json!(validate(value)))?;
        let found: Option<InputBoxResult> = serde_json::from_value(answer)?;
        Ok(found.map(|found| found.value))
    }

    /// Nothing shows until [`StatusBarItem::show`]; dropping it removes it.
    pub fn create_status_bar_item(
        &self,
        id: &str,
        alignment: StatusBarAlignment,
        priority: f64,
    ) -> StatusBarItem {
        StatusBarItem {
            client: self.client.clone(),
            id: id.to_owned(),
            alignment,
            priority,
            shown: false,
            text: String::new(),
            tooltip: None,
            command: None,
            name: None,
            background_color: None,
        }
    }

    /// Dropping the channel disposes it.
    pub fn create_output_channel(&self, name: &str) -> Result<OutputChannel> {
        let params = CreateOutputParams {
            name: name.to_owned(),
            log: false,
        };
        let made: CreateOutputResult = self.client.request(method::OUTPUT_CREATE, params)?;
        Ok(OutputChannel {
            client: self.client.clone(),
            channel: made.channel,
        })
    }

    /// Shows a progress in the status bar while `work` runs.
    pub fn with_progress<T>(
        &self,
        title: &str,
        cancellable: bool,
        work: impl FnOnce(&Progress) -> Result<T>,
    ) -> Result<T> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let token = json!(format!("progress-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        let made = ProgressToken {
            token: token.clone(),
        };
        self.client
            .request::<Value>(method::PROGRESS_CREATE, made)?;
        let progress = Progress {
            client: self.client.clone(),
            token,
        };
        progress.send(ProgressValue {
            kind: "begin".to_owned(),
            title: Some(title.to_owned()),
            cancellable,
            ..ProgressValue::default()
        })?;
        // Ends also when `work` panics.
        work(&progress)
    }

    /// Opens a file of the folder; needs `workspace.read`. The keyboard moves
    /// only with `take_focus`.
    pub fn show_text_document(
        &self,
        uri: &str,
        selection: Option<Range>,
        take_focus: bool,
    ) -> Result<bool> {
        self.show(ShowDocumentParams {
            uri: uri.to_owned(),
            selection,
            take_focus,
            external: false,
        })
    }

    /// Asks the user, then opens an `http` or `https` address outside Aura;
    /// needs `workspace.read`.
    pub fn open_external(&self, uri: &str) -> Result<bool> {
        self.show(ShowDocumentParams {
            uri: uri.to_owned(),
            external: true,
            ..ShowDocumentParams::default()
        })
    }

    fn show(&self, params: ShowDocumentParams) -> Result<bool> {
        let done: SuccessResult = self.client.request(method::SHOW_DOCUMENT, params)?;
        Ok(done.success)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusBarAlignment {
    Left,
    Right,
}

/// Set the fields, then [`StatusBarItem::show`] to send them.
pub struct StatusBarItem {
    client: Client,
    id: String,
    alignment: StatusBarAlignment,
    priority: f64,
    shown: bool,
    pub text: String,
    pub tooltip: Option<String>,
    pub command: Option<aura_protocol::types::Command>,
    pub name: Option<String>,
    pub background_color: Option<String>,
}

impl StatusBarItem {
    pub fn show(&mut self) -> Result<()> {
        let params = StatusBarItemParams {
            id: self.id.clone(),
            text: self.text.clone(),
            tooltip: self.tooltip.clone(),
            command: self.command.clone(),
            alignment: match self.alignment {
                StatusBarAlignment::Left => "left".to_owned(),
                StatusBarAlignment::Right => "right".to_owned(),
            },
            priority: self.priority,
            name: self.name.clone(),
            background_color: self.background_color.clone(),
        };
        self.client.notify(method::STATUS_SET, params)?;
        self.shown = true;
        Ok(())
    }

    pub fn hide(&mut self) -> Result<()> {
        if std::mem::take(&mut self.shown) {
            self.client
                .notify(method::STATUS_REMOVE, json!({"id": self.id}))?;
        }
        Ok(())
    }
}

impl Drop for StatusBarItem {
    fn drop(&mut self) {
        // With the connection gone the item is gone too.
        let _ = self.hide();
    }
}

pub struct OutputChannel {
    client: Client,
    channel: u32,
}

impl OutputChannel {
    fn send(&self, method: &str, params: OutputParams) -> Result<()> {
        self.client.notify(
            method,
            OutputParams {
                channel: self.channel,
                ..params
            },
        )
    }

    pub fn append(&self, text: &str) -> Result<()> {
        let params = OutputParams {
            text: Some(text.to_owned()),
            ..OutputParams::default()
        };
        self.send(method::OUTPUT_APPEND, params)
    }

    pub fn append_line(&self, text: &str) -> Result<()> {
        self.append(&format!("{text}\n"))
    }

    pub fn replace(&self, text: &str) -> Result<()> {
        let params = OutputParams {
            text: Some(text.to_owned()),
            ..OutputParams::default()
        };
        self.send(method::OUTPUT_REPLACE, params)
    }

    pub fn clear(&self) -> Result<()> {
        self.send(method::OUTPUT_CLEAR, OutputParams::default())
    }

    pub fn show(&self, preserve_focus: bool) -> Result<()> {
        let params = OutputParams {
            preserve_focus: Some(preserve_focus),
            ..OutputParams::default()
        };
        self.send(method::OUTPUT_SHOW, params)
    }
}

impl Drop for OutputChannel {
    fn drop(&mut self) {
        // With the connection gone the channel is gone too.
        let _ = self.send(method::OUTPUT_DISPOSE, OutputParams::default());
    }
}

/// The progress of one [`Window::with_progress`]; it ends when dropped.
pub struct Progress {
    client: Client,
    token: Value,
}

impl Progress {
    fn send(&self, value: ProgressValue) -> Result<()> {
        let params = ProgressParams {
            token: self.token.clone(),
            value,
        };
        self.client.notify(method::PROGRESS, params)
    }

    pub fn report(&self, message: Option<&str>, percentage: Option<u32>) -> Result<()> {
        self.send(ProgressValue {
            kind: "report".to_owned(),
            message: message.map(str::to_owned),
            percentage,
            ..ProgressValue::default()
        })
    }

    /// Whether the user pressed Cancel.
    pub fn is_cancelled(&self) -> bool {
        self.client.progress_cancelled(&self.token)
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        // With the connection gone the progress is gone too.
        let _ = self.send(ProgressValue {
            kind: "end".to_owned(),
            ..ProgressValue::default()
        });
        self.client.forget_progress(&self.token);
    }
}
