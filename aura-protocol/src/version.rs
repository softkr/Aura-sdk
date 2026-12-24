//! The protocol version, and the ranges `engines.aura` may hold.

/// The protocol version this crate describes.
pub const PROTOCOL_VERSION: Version = Version {
    major: 1,
    minor: 0,
    patch: 0,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// `1.2.3`, with `-pre` and `+build` suffixes read and dropped.
    pub fn parse(text: &str) -> Option<Self> {
        let core = text.split(['-', '+']).next()?;
        let mut parts = core.split('.');
        let mut number = || -> Option<u32> {
            let part = parts.next()?;
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        };
        let version = Self {
            major: number()?,
            minor: number()?,
            patch: number()?,
        };
        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionRange {
    Any,
    Exact(Version),
    Caret(Version),
    AtLeast(Version),
}

impl VersionRange {
    /// `*`, `1.2.3`, `^1.2.3` or `>=1.2.3`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text == "*" {
            return Some(Self::Any);
        }
        if let Some(rest) = text.strip_prefix(">=") {
            return Version::parse(rest.trim()).map(Self::AtLeast);
        }
        if let Some(rest) = text.strip_prefix('^') {
            return Version::parse(rest.trim()).map(Self::Caret);
        }
        Version::parse(text).map(Self::Exact)
    }

    pub fn admits(&self, version: Version) -> bool {
        match *self {
            Self::Any => true,
            Self::Exact(v) => v == version,
            Self::AtLeast(v) => version >= v,
            Self::Caret(v) if version < v => false,
            Self::Caret(v) if v.major > 0 => version.major == v.major,
            Self::Caret(v) if v.minor > 0 => version.major == 0 && version.minor == v.minor,
            Self::Caret(v) => version == v,
        }
    }
}
