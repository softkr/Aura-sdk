//! `vscode.workspace`: folders, settings, files, edits and open documents.

use std::collections::BTreeMap;

use aura_protocol::method;
use aura_protocol::types::{
    ApplyEditParams, ApplyEditResult, ConfigurationItem, ConfigurationParams,
    ConfigurationUpdateParams, DidChangeParams, FindFilesParams, FindFilesResult, Position,
    ReadTextResult, TextDocumentItem, UriParams, WorkspaceEdit, WorkspaceFolder,
    WorkspaceFoldersChange,
};
use serde_json::{Map, Value};

use crate::{Context, Result};

/// The documents Aura sent, by URI. Aura sends them with `workspace.read` and
/// for `aura.documentSelector`'s matches only.
pub(crate) type Documents = BTreeMap<String, TextDocumentItem>;

type Listener<T> = Box<dyn FnMut(&mut Context, &T) -> Result<()> + Send>;

#[derive(Default)]
pub(crate) struct Listeners {
    opened: Vec<Listener<TextDocumentItem>>,
    changed: Vec<Listener<TextDocumentItem>>,
    saved: Vec<Listener<TextDocumentItem>>,
    closed: Vec<Listener<TextDocumentItem>>,
    configuration: Vec<Listener<Map<String, Value>>>,
    folders: Vec<Listener<WorkspaceFoldersChange>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigurationTarget {
    User,
    Workspace,
}

pub struct Workspace<'a> {
    pub(crate) cx: &'a mut Context,
}

impl Workspace<'_> {
    pub fn workspace_folders(&self) -> &[WorkspaceFolder] {
        &self.cx.initialize.workspace_folders
    }

    /// Whether the folder was trusted when the extension started.
    pub fn is_trusted(&self) -> bool {
        self.cx.initialize.trusted
    }

    /// The settings under `section` that the extension's manifest contributes:
    /// the value of `section` itself, or an object of what is under it.
    /// `null` for anything else.
    pub fn get_configuration(&self, section: &str) -> Result<Value> {
        let params = ConfigurationParams {
            items: vec![ConfigurationItem {
                section: Some(section.to_owned()),
                scope_uri: None,
            }],
        };
        let mut found: Vec<Value> = self.cx.client.request(method::CONFIGURATION, params)?;
        Ok(found.pop().unwrap_or_default())
    }

    /// Writes a setting the extension contributes, or with `settings.write`
    /// another that does not protect. `null` removes it.
    pub fn update_configuration(
        &self,
        key: &str,
        value: Value,
        target: ConfigurationTarget,
    ) -> Result<()> {
        let params = ConfigurationUpdateParams {
            key: key.to_owned(),
            value,
            target: match target {
                ConfigurationTarget::User => "user".to_owned(),
                ConfigurationTarget::Workspace => "workspace".to_owned(),
            },
            language: None,
        };
        self.cx.client.request(method::CONFIGURATION_UPDATE, params)
    }

    /// The text of a file or an open document; needs `workspace.read`.
    pub fn read_text(&self, uri: &str) -> Result<ReadTextResult> {
        let params = UriParams {
            uri: uri.to_owned(),
        };
        self.cx.client.request(method::READ_TEXT, params)
    }

    /// The URIs of the folder's files that match; needs `workspace.read`.
    pub fn find_files(
        &self,
        include: &str,
        exclude: Option<&str>,
        max_results: Option<usize>,
    ) -> Result<Vec<String>> {
        let params = FindFilesParams {
            include: include.to_owned(),
            exclude: exclude.map(str::to_owned),
            max_results,
        };
        let found: FindFilesResult = self.cx.client.request(method::FIND_FILES, params)?;
        Ok(found.uris)
    }

    /// Needs `workspace.write`.
    pub fn apply_edit(&self, edit: WorkspaceEdit, label: Option<&str>) -> Result<ApplyEditResult> {
        let params = ApplyEditParams {
            label: label.map(str::to_owned),
            edit,
        };
        self.cx.client.request(method::APPLY_EDIT, params)
    }

    pub fn text_documents(&self) -> Vec<&TextDocumentItem> {
        self.cx.documents.values().collect()
    }

    pub fn text_document(&self, uri: &str) -> Option<&TextDocumentItem> {
        self.cx.documents.get(uri)
    }

    pub fn on_did_open_text_document(
        &mut self,
        listener: impl FnMut(&mut Context, &TextDocumentItem) -> Result<()> + Send + 'static,
    ) {
        self.cx.listeners.opened.push(Box::new(listener));
    }

    /// The document given has the change in it.
    pub fn on_did_change_text_document(
        &mut self,
        listener: impl FnMut(&mut Context, &TextDocumentItem) -> Result<()> + Send + 'static,
    ) {
        self.cx.listeners.changed.push(Box::new(listener));
    }

    pub fn on_did_save_text_document(
        &mut self,
        listener: impl FnMut(&mut Context, &TextDocumentItem) -> Result<()> + Send + 'static,
    ) {
        self.cx.listeners.saved.push(Box::new(listener));
    }

    pub fn on_did_close_text_document(
        &mut self,
        listener: impl FnMut(&mut Context, &TextDocumentItem) -> Result<()> + Send + 'static,
    ) {
        self.cx.listeners.closed.push(Box::new(listener));
    }

    /// Told the extension's own keys that changed, with their new values.
    pub fn on_did_change_configuration(
        &mut self,
        listener: impl FnMut(&mut Context, &Map<String, Value>) -> Result<()> + Send + 'static,
    ) {
        self.cx.listeners.configuration.push(Box::new(listener));
    }

    pub fn on_did_change_workspace_folders(
        &mut self,
        listener: impl FnMut(&mut Context, &WorkspaceFoldersChange) -> Result<()> + Send + 'static,
    ) {
        self.cx.listeners.folders.push(Box::new(listener));
    }
}

/// Runs the listeners `of` picks, keeping those added meanwhile.
fn tell<T>(cx: &mut Context, of: fn(&mut Listeners) -> &mut Vec<Listener<T>>, event: &T) {
    let mut listeners = std::mem::take(of(&mut cx.listeners));
    for listener in &mut listeners {
        if let Err(error) = cx.guard(|cx| listener(cx, event)) {
            cx.report("An event handler failed", &error);
        }
    }
    let added = std::mem::replace(of(&mut cx.listeners), listeners);
    of(&mut cx.listeners).extend(added);
}

pub(crate) fn opened(cx: &mut Context, document: TextDocumentItem) {
    cx.documents.insert(document.uri.clone(), document.clone());
    tell(cx, |l| &mut l.opened, &document);
}

pub(crate) fn changed(cx: &mut Context, params: DidChangeParams) {
    let Some(document) = cx.documents.get_mut(&params.text_document.uri) else {
        return;
    };
    for change in params.content_changes {
        let start = offset(&document.text, change.range.start);
        let end = offset(&document.text, change.range.end).max(start);
        document.text.replace_range(start..end, &change.text);
    }
    document.version = params.text_document.version;
    let document = document.clone();
    tell(cx, |l| &mut l.changed, &document);
}

pub(crate) fn saved(cx: &mut Context, uri: &str) {
    if let Some(document) = cx.documents.get(uri).cloned() {
        tell(cx, |l| &mut l.saved, &document);
    }
}

pub(crate) fn closed(cx: &mut Context, uri: &str) {
    if let Some(document) = cx.documents.remove(uri) {
        tell(cx, |l| &mut l.closed, &document);
    }
}

pub(crate) fn configured(cx: &mut Context, settings: &Map<String, Value>) {
    tell(cx, |l| &mut l.configuration, settings);
}

pub(crate) fn folders_changed(cx: &mut Context, change: &WorkspaceFoldersChange) {
    let folders = &mut cx.initialize.workspace_folders;
    folders.retain(|folder| !change.removed.contains(folder));
    folders.extend(change.added.iter().cloned());
    tell(cx, |l| &mut l.folders, change);
}

/// The byte of `text` at `position`, whose column counts UTF-16 units; the
/// line's or the text's end when it is past it.
fn offset(text: &str, position: Position) -> usize {
    let mut start = 0;
    for _ in 0..position.line {
        match text[start..].find('\n') {
            Some(at) => start += at + 1,
            None => return text.len(),
        }
    }
    let mut units = 0;
    for (at, character) in text[start..].char_indices() {
        if units >= position.character || character == '\n' {
            return start + at;
        }
        units += character.len_utf16() as u32;
    }
    text.len()
}
