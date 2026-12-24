//! A `Content-Length` header before each JSON message.

use std::io::{self, BufRead, Read, Write};

use serde_json::Value;

/// A larger message is not a message: reading it would only exhaust memory.
pub const MAX_MESSAGE: usize = 64 * 1024 * 1024;
const MAX_HEADER_LINE: u64 = 8 * 1024;

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

/// The next message, or `None` when the stream ends between two messages.
pub fn read(input: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = None;
    let mut started = false;
    loop {
        let mut line = String::new();
        if Read::take(&mut *input, MAX_HEADER_LINE).read_line(&mut line)? == 0 {
            return if started {
                Err(invalid("the stream ended in a header"))
            } else {
                Ok(None)
            };
        }
        started = true;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let length = length
        .filter(|&length| length <= MAX_MESSAGE)
        .ok_or_else(|| invalid("a message without a usable Content-Length"))?;
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    Ok(Some(serde_json::from_slice(&body)?))
}

/// Writes one message and flushes it.
pub fn write(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = message.to_string();
    write!(output, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    output.flush()
}
