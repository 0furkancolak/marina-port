//! Pieces shared by the parsers of `lsof -F` output.
//!
//! Every line is a one-letter field name followed by its value. `p` starts a process and `f` starts
//! one of its open files; the lines that follow describe whichever was started last.

use nix::unistd::Pid;

use crate::error::Error;

#[cfg(test)]
mod tests;

/// Splits a line into its field name and value. An empty line gives `None`.
pub fn split_line(line: &str) -> Option<(char, &str)> {
    let mut chars = line.chars();
    chars.next().map(|field| (field, chars.as_str()))
}

/// Zero and negative numbers address process groups in `kill(2)`, so they must never get through.
pub fn parse_pid(text: &str) -> Result<Pid, Error> {
    match text.parse() {
        Ok(pid) if pid > 0 => Ok(Pid::from_raw(pid)),
        _ => Err(unexpected("invalid PID", text)),
    }
}

/// Undoes the `\xNN` and `\\` escapes that `lsof` uses in command names.
pub fn unescape(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('\\') {
        let (before, escape) = rest.split_at(start);
        bytes.extend_from_slice(before.as_bytes());
        let (byte, escape_length) = decode_escape(escape);
        bytes.push(byte);
        rest = &escape[escape_length..];
    }
    bytes.extend_from_slice(rest.as_bytes());
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Returns the byte behind the escape at the start of `text` and the length of that escape.
/// A backslash that starts no known escape stands for itself.
fn decode_escape(text: &str) -> (u8, usize) {
    const HEX_ESCAPE_LENGTH: usize = r"\xNN".len();
    if text.starts_with(r"\\") {
        return (b'\\', r"\\".len());
    }
    let digits = text.strip_prefix(r"\x").and_then(|digits| digits.get(..2));
    match digits.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
        Some(byte) => (byte, HEX_ESCAPE_LENGTH),
        None => (b'\\', 1),
    }
}

/// Process names are chosen by others, so they must not be able to send terminal control codes.
pub fn printable(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { char::REPLACEMENT_CHARACTER } else { c }).collect()
}

pub fn unexpected(problem: &str, text: &str) -> Error {
    const MAX_QUOTED_CHARS: usize = 80;
    let quoted: String = text.chars().take(MAX_QUOTED_CHARS).collect();
    Error::UnexpectedLsofOutput(format!("{problem} {quoted:?}"))
}
