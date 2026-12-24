//! `package.json`, the part an Aura extension writes.
//!
//! [`Manifest::parse`] refuses what makes Aura call a package broken in its
//! identity and `aura` part. Aura also checks every contribution and drops
//! the wrong ones with a note; those are kept here as JSON.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::permission::Permission;
use crate::version::{Version, VersionRange};

/// Aura reads no larger `package.json`.
pub const MAX_FILE_BYTES: usize = 1 << 20;
pub const MAX_MAIN_ARGUMENTS: usize = 64;
pub const MAX_DOCUMENT_FILTERS: usize = 32;

/// The platforms `aura.main` may be keyed by.
pub const PLATFORMS: [&str; 5] = [
    "darwin-arm64",
    "darwin-x64",
    "linux-x64",
    "linux-arm64",
    "win32-x64",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub name: String,
    pub publisher: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engines: Option<Engines>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activation_events: Vec<String>,
    /// `commands`, `menus`, `configuration` and the rest, as VS Code writes them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contributes: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aura: Option<Aura>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Engines {
    /// `*`, `1.2.3`, `^1.2.3` or `>=1.2.3`, against the protocol version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aura: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Aura {
    /// The program and its arguments. A program with a `/` is a file of the
    /// package; a bare name is found on `PATH`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<Main>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<Permission>,
    /// The documents the extension is sent; needs `workspace.read`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub document_selector: Vec<DocumentFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_servers: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Main {
    Any(Vec<String>),
    ByPlatform(BTreeMap<String, Vec<String>>),
}

impl Main {
    pub fn for_platform(&self, platform: &str) -> Option<&[String]> {
        match self {
            Self::Any(list) => Some(list),
            Self::ByPlatform(map) => map.get(platform).map(Vec::as_slice),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DocumentFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
}

fn id_part_ok(part: &str) -> bool {
    part.len() <= 64
        && part.starts_with(|c: char| c.is_ascii_alphanumeric())
        && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl Manifest {
    /// Reads and checks the text of a `package.json`.
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_FILE_BYTES {
            return Err("package.json is larger than 1 MiB.".to_owned());
        }
        let manifest: Self =
            serde_json::from_str(text).map_err(|e| format!("package.json: {e}"))?;
        manifest.check()?;
        Ok(manifest)
    }

    /// `publisher.name`, in lower case.
    pub fn id(&self) -> String {
        format!("{}.{}", self.publisher, self.name).to_ascii_lowercase()
    }

    /// The commands `contributes.commands` names.
    pub fn commands(&self) -> Vec<&str> {
        self.contributes
            .get("commands")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|command| command["command"].as_str())
            .collect()
    }

    fn check(&self) -> Result<(), String> {
        if !id_part_ok(&self.publisher) || !id_part_ok(&self.name) {
            return Err("The publisher and name must be letters, digits and hyphens.".to_owned());
        }
        if Version::parse(&self.version).is_none() {
            return Err("The version is not like 1.2.3.".to_owned());
        }
        let range = self.engines.as_ref().and_then(|e| e.aura.as_deref());
        if let Some(range) = range
            && VersionRange::parse(range).is_none()
        {
            return Err("engines.aura is not *, 1.2.3, ^1.2.3 or >=1.2.3.".to_owned());
        }
        let Some(aura) = &self.aura else {
            return Ok(());
        };
        if (aura.main.is_some() || aura.language_servers.is_some()) && range.is_none() {
            return Err("A package that runs a program needs engines.aura.".to_owned());
        }
        let programs: Vec<&Vec<String>> = match &aura.main {
            None => Vec::new(),
            Some(Main::Any(list)) => vec![list],
            Some(Main::ByPlatform(map)) => map.values().collect(),
        };
        if programs
            .iter()
            .any(|list| list.is_empty() || list.len() > MAX_MAIN_ARGUMENTS)
        {
            return Err(format!(
                "aura.main needs 1 to {MAX_MAIN_ARGUMENTS} strings."
            ));
        }
        if aura.document_selector.len() > MAX_DOCUMENT_FILTERS {
            return Err(format!(
                "aura.documentSelector has more than {MAX_DOCUMENT_FILTERS} filters."
            ));
        }
        Ok(())
    }
}
