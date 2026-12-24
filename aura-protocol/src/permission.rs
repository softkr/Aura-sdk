//! The permissions of `aura.permissions`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Permission {
    #[serde(rename = "workspace.read")]
    WorkspaceRead,
    #[serde(rename = "workspace.write")]
    WorkspaceWrite,
    #[serde(rename = "outside")]
    Outside,
    #[serde(rename = "commands")]
    Commands,
    #[serde(rename = "secrets")]
    Secrets,
    #[serde(rename = "terminal")]
    Terminal,
    #[serde(rename = "network")]
    Network,
    #[serde(rename = "process")]
    Process,
    #[serde(rename = "settings.read")]
    SettingsRead,
    #[serde(rename = "settings.write")]
    SettingsWrite,
    #[serde(rename = "clipboard")]
    Clipboard,
    #[serde(rename = "webview")]
    Webview,
}

impl Permission {
    pub const ALL: [Permission; 12] = [
        Self::WorkspaceRead,
        Self::WorkspaceWrite,
        Self::Outside,
        Self::Commands,
        Self::Secrets,
        Self::Terminal,
        Self::Network,
        Self::Process,
        Self::SettingsRead,
        Self::SettingsWrite,
        Self::Clipboard,
        Self::Webview,
    ];

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == text)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::WorkspaceRead => "workspace.read",
            Self::WorkspaceWrite => "workspace.write",
            Self::Outside => "outside",
            Self::Commands => "commands",
            Self::Secrets => "secrets",
            Self::Terminal => "terminal",
            Self::Network => "network",
            Self::Process => "process",
            Self::SettingsRead => "settings.read",
            Self::SettingsWrite => "settings.write",
            Self::Clipboard => "clipboard",
            Self::Webview => "webview",
        }
    }
}
