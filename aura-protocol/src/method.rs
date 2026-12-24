//! Method names, and the table of what an extension may send.

use crate::permission::Permission;

pub const INITIALIZE: &str = "initialize";
pub const INITIALIZED: &str = "initialized";
pub const SHUTDOWN: &str = "shutdown";
pub const EXIT: &str = "exit";
pub const EXECUTE_COMMAND: &str = "workspace/executeCommand";
pub const LOG_MESSAGE: &str = "window/logMessage";
pub const SHOW_MESSAGE: &str = "window/showMessage";
pub const CANCEL_REQUEST: &str = "$/cancelRequest";
pub const CONFIGURATION: &str = "workspace/configuration";
pub const WORKSPACE_FOLDERS_CHANGED: &str = "workspace/didChangeWorkspaceFolders";
pub const CONFIGURATION_CHANGED: &str = "workspace/didChangeConfiguration";
pub const CONFIGURATION_UPDATE: &str = "aura/configuration/update";
pub const COMMANDS_EXECUTE: &str = "aura/commands/execute";
pub const COMMANDS_LIST: &str = "aura/commands/list";
pub const STATUS_SET: &str = "aura/statusBar/set";
pub const STATUS_REMOVE: &str = "aura/statusBar/remove";
pub const OUTPUT_CREATE: &str = "aura/output/create";
pub const OUTPUT_APPEND: &str = "aura/output/append";
pub const OUTPUT_REPLACE: &str = "aura/output/replace";
pub const OUTPUT_CLEAR: &str = "aura/output/clear";
pub const OUTPUT_SHOW: &str = "aura/output/show";
pub const OUTPUT_DISPOSE: &str = "aura/output/dispose";
pub const SHOW_MESSAGE_REQUEST: &str = "window/showMessageRequest";
pub const SHOW_QUICK_PICK: &str = "aura/window/showQuickPick";
pub const SHOW_INPUT_BOX: &str = "aura/window/showInputBox";
pub const READ_TEXT: &str = "aura/workspace/readText";
pub const FIND_FILES: &str = "aura/workspace/findFiles";
pub const APPLY_EDIT: &str = "workspace/applyEdit";
pub const PUBLISH_DIAGNOSTICS: &str = "textDocument/publishDiagnostics";
pub const PROGRESS_CREATE: &str = "window/workDoneProgress/create";
pub const PROGRESS: &str = "$/progress";
pub const SHOW_DOCUMENT: &str = "window/showDocument";
pub const EDITORS_CHANGED: &str = "aura/editors/changed";
pub const DECORATIONS_SET: &str = "aura/editor/setDecorations";
pub const DECORATION_TYPE_REMOVE: &str = "aura/editor/removeDecorationType";
pub const DID_OPEN: &str = "textDocument/didOpen";
pub const DID_CHANGE: &str = "textDocument/didChange";
pub const DID_SAVE: &str = "textDocument/didSave";
pub const DID_CLOSE: &str = "textDocument/didClose";
pub const VALIDATE_INPUT: &str = "aura/window/validateInput";
pub const TREE_CHILDREN: &str = "aura/treeView/children";
pub const TREE_ITEM: &str = "aura/treeView/item";
pub const TREE_REFRESH: &str = "aura/treeView/refresh";
pub const TREE_REVEAL: &str = "aura/treeView/reveal";
pub const SECRETS_GET: &str = "aura/secrets/get";
pub const SECRETS_STORE: &str = "aura/secrets/store";
pub const SECRETS_DELETE: &str = "aura/secrets/delete";
pub const SECRETS_KEYS: &str = "aura/secrets/keys";
pub const CONFIGURATION_SNAPSHOT: &str = "aura/configuration/snapshot";
pub const SNAPSHOT_CHANGED: &str = "aura/configuration/changed";
pub const COMMANDS_REGISTERED: &str = "aura/commands/registered";
pub const CONTEXT_SET: &str = "aura/context/set";
pub const CLIPBOARD_READ: &str = "aura/clipboard/read";
pub const CLIPBOARD_WRITE: &str = "aura/clipboard/write";
pub const TERMINAL_CREATE: &str = "aura/terminal/create";
pub const TERMINAL_SEND_TEXT: &str = "aura/terminal/sendText";
pub const TERMINAL_SHOW: &str = "aura/terminal/show";
pub const TERMINAL_HIDE: &str = "aura/terminal/hide";
pub const TERMINAL_DISPOSE: &str = "aura/terminal/dispose";
pub const TERMINAL_CLOSED: &str = "aura/terminal/closed";
pub const PROGRESS_CANCEL: &str = "window/workDoneProgress/cancel";
pub const LSP: &str = "aura/lsp";
pub const LSP_CHANGED: &str = "aura/lsp/changed";
pub const WEBVIEW_CREATE: &str = "aura/webview/create";
pub const WEBVIEW_HTML: &str = "aura/webview/html";
pub const WEBVIEW_OPTIONS: &str = "aura/webview/options";
pub const WEBVIEW_POST: &str = "aura/webview/post";
pub const WEBVIEW_TITLE: &str = "aura/webview/title";
pub const WEBVIEW_REVEAL: &str = "aura/webview/reveal";
pub const WEBVIEW_DISPOSE: &str = "aura/webview/dispose";
pub const WEBVIEW_MESSAGE: &str = "aura/webview/message";
pub const WEBVIEW_STATE: &str = "aura/webview/state";
pub const WEBVIEW_CLOSED: &str = "aura/webview/closed";

/// The id of Aura's `shutdown` request: a text, unlike its other ids.
pub const SHUTDOWN_ID: &str = "shutdown";

/// One message an extension may send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    pub name: &'static str,
    /// The permission of the manifest the message needs.
    pub needs: Option<Permission>,
    /// A request is answered; a notification is not. A request sent as a
    /// notification is dropped, and the other way round is refused.
    pub request: bool,
}

const fn method(name: &'static str, needs: Option<Permission>, request: bool) -> Method {
    Method {
        name,
        needs,
        request,
    }
}

/// Every method an extension may send. [`COMMANDS_EXECUTE`] also needs
/// [`Permission::Commands`] for a command that is not the extension's own.
pub const FROM_EXTENSION: &[Method] = &[
    method(CANCEL_REQUEST, None, false),
    method(LOG_MESSAGE, None, false),
    method(SHOW_MESSAGE, None, false),
    method(CONFIGURATION, None, true),
    method(CONFIGURATION_UPDATE, None, true),
    method(COMMANDS_EXECUTE, None, true),
    method(COMMANDS_LIST, None, true),
    method(STATUS_SET, None, false),
    method(STATUS_REMOVE, None, false),
    method(OUTPUT_CREATE, None, true),
    method(OUTPUT_APPEND, None, false),
    method(OUTPUT_REPLACE, None, false),
    method(OUTPUT_CLEAR, None, false),
    method(OUTPUT_SHOW, None, false),
    method(OUTPUT_DISPOSE, None, false),
    method(SHOW_MESSAGE_REQUEST, None, true),
    method(SHOW_QUICK_PICK, None, true),
    method(SHOW_INPUT_BOX, None, true),
    method(READ_TEXT, Some(Permission::WorkspaceRead), true),
    method(FIND_FILES, Some(Permission::WorkspaceRead), true),
    method(APPLY_EDIT, Some(Permission::WorkspaceWrite), true),
    method(PUBLISH_DIAGNOSTICS, None, false),
    method(PROGRESS_CREATE, None, true),
    method(PROGRESS, None, false),
    method(SHOW_DOCUMENT, Some(Permission::WorkspaceRead), true),
    method(DECORATIONS_SET, Some(Permission::WorkspaceRead), false),
    method(
        DECORATION_TYPE_REMOVE,
        Some(Permission::WorkspaceRead),
        false,
    ),
    method(TREE_REFRESH, None, false),
    method(TREE_REVEAL, None, true),
    method(SECRETS_GET, Some(Permission::Secrets), true),
    method(SECRETS_STORE, Some(Permission::Secrets), true),
    method(SECRETS_DELETE, Some(Permission::Secrets), true),
    method(SECRETS_KEYS, Some(Permission::Secrets), true),
    method(CONFIGURATION_SNAPSHOT, Some(Permission::SettingsRead), true),
    method(COMMANDS_REGISTERED, Some(Permission::Commands), false),
    method(LSP, Some(Permission::WorkspaceRead), false),
    method(LSP_CHANGED, Some(Permission::WorkspaceRead), false),
    method(CONTEXT_SET, Some(Permission::Commands), false),
    method(CLIPBOARD_READ, Some(Permission::Clipboard), true),
    method(CLIPBOARD_WRITE, Some(Permission::Clipboard), true),
    method(TERMINAL_CREATE, Some(Permission::Terminal), true),
    method(TERMINAL_SEND_TEXT, Some(Permission::Terminal), false),
    method(TERMINAL_SHOW, Some(Permission::Terminal), false),
    method(TERMINAL_HIDE, Some(Permission::Terminal), false),
    method(TERMINAL_DISPOSE, Some(Permission::Terminal), false),
    method(WEBVIEW_CREATE, Some(Permission::Webview), false),
    method(WEBVIEW_HTML, Some(Permission::Webview), false),
    method(WEBVIEW_OPTIONS, Some(Permission::Webview), false),
    method(WEBVIEW_POST, Some(Permission::Webview), false),
    method(WEBVIEW_TITLE, Some(Permission::Webview), false),
    method(WEBVIEW_REVEAL, Some(Permission::Webview), false),
    method(WEBVIEW_DISPOSE, Some(Permission::Webview), false),
];

/// Every method Aura may send to an extension. [`LSP`] goes both ways.
pub const TO_EXTENSION: &[&str] = &[
    INITIALIZE,
    INITIALIZED,
    SHUTDOWN,
    EXIT,
    EXECUTE_COMMAND,
    WORKSPACE_FOLDERS_CHANGED,
    CONFIGURATION_CHANGED,
    EDITORS_CHANGED,
    DID_OPEN,
    DID_CHANGE,
    DID_SAVE,
    DID_CLOSE,
    VALIDATE_INPUT,
    TREE_CHILDREN,
    TREE_ITEM,
    SNAPSHOT_CHANGED,
    TERMINAL_CLOSED,
    PROGRESS_CANCEL,
    WEBVIEW_MESSAGE,
    WEBVIEW_STATE,
    WEBVIEW_CLOSED,
    LSP,
];

/// The row of a method an extension may send.
pub fn from_extension(name: &str) -> Option<&'static Method> {
    FROM_EXTENSION.iter().find(|row| row.name == name)
}
