//! What Aura cuts or refuses. A text past a limit is cut unless it says refused.

/// Status bar items an extension may hold at once.
pub const MAX_STATUS_ITEMS: usize = 16;
pub const STATUS_TEXT_CHARACTERS: usize = 256;
pub const STATUS_TOOLTIP_CHARACTERS: usize = 2_000;
/// Output channels open at once, and names used in one run.
pub const MAX_CHANNELS: usize = 8;
pub const MAX_CHANNEL_NAMES: usize = 32;
/// The most text one `append` or `replace` carries, and one log line.
pub const OUTPUT_BYTES: usize = 64 * 1024;
/// Buttons on a message, and a message.
pub const MAX_ACTIONS: usize = 8;
pub const MESSAGE_CHARACTERS: usize = 2_000;
/// Messages shown in a minute; the rest go to the log and are answered `null`.
pub const MAX_MESSAGES_PER_MINUTE: usize = 10;
/// Items of one quick pick: more are refused.
pub const MAX_PICK_ITEMS: usize = 10_000;
/// Arguments of a command and their size as JSON, and a setting's value: refused.
pub const MAX_ARGUMENTS: usize = 16;
pub const MAX_VALUE_BYTES: usize = 64 * 1024;
/// Requests of an extension that may wait for Aura at once: refused.
pub const MAX_WAITING_REQUESTS: usize = 64;
/// Commands the `initialize` answer may name.
pub const MAX_DYNAMIC_COMMANDS: usize = 1_000;
/// A document over this is not sent, and a file over it is not read.
pub const MAX_DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
/// Paths `findFiles` answers; one `findFiles` runs at a time.
pub const MAX_FIND_RESULTS: usize = 10_000;
/// `initialize` must be answered within this, and `shutdown` within that.
pub const INITIALIZE_SECONDS: u64 = 10;
pub const SHUTDOWN_SECONDS: u64 = 5;
/// `validateInput` answered later than this shows no message.
pub const VALIDATE_SECONDS: u64 = 1;
