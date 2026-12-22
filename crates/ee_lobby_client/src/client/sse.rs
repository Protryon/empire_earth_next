//! A server-sent events parser (the WHATWG HTML "event stream interpretation"): bytes in, messages out.
//!
//! Lines end in CR LF, LF or CR (a CR LF split across two chunks counts once); a leading BOM is skipped; `:` starts
//! a comment; `data` lines join with LF; `id` sets the last event id, which carries over to later messages (and is
//! ignored when it contains NUL); `retry` sets the reconnection delay; a blank line dispatches the message, unless
//! it has no `data` (then only its `id` counts). Unknown fields are ignored.

use std::sync::Arc;
use std::time::Duration;

/// One dispatched message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The `event` field; `message` when the message has none.
    pub event: String,
    /// The `data` lines, joined with LF.
    pub data: String,
    /// The last event id at dispatch (set by this message or an earlier one); `None` before any.
    pub id: Option<Arc<str>>,
}

/// A line longer than this ends the stream (a broken or hostile server cannot make the client buffer without end).
pub const MAX_LINE: usize = 1 << 20;

/// A message whose `data` lines join to this much ends the stream too: only a blank line ends a message.
pub const MAX_DATA: usize = 16 * MAX_LINE;

/// A line was longer than [`MAX_LINE`], or a message reached [`MAX_DATA`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLong;

/// The incremental parser; feed it chunks as they arrive.
#[derive(Debug, Default)]
pub struct Parser {
    line: Vec<u8>,
    /// The previous chunk ended with CR: an LF first in the next chunk belongs to it.
    after_cr: bool,
    /// Whether the start of the stream (and a BOM there) has been passed.
    started: bool,
    event: String,
    data: String,
    has_data: bool,
    /// Shared: a long id carries over to every message after it, however short they are.
    last_id: Option<Arc<str>>,
    retry: Option<Duration>,
}

impl Parser {
    pub fn new() -> Self {
        Self::default()
    }

    /// The last event id seen (what `Last-Event-ID` sends on reconnect).
    pub fn last_id(&self) -> Option<&str> {
        self.last_id.as_deref()
    }

    /// The reconnection delay the server asked for with `retry`, if any.
    pub fn retry(&self) -> Option<Duration> {
        self.retry
    }

    /// Parses `chunk`, returning the messages it completes.
    pub fn feed(&mut self, mut chunk: &[u8]) -> Result<Vec<Message>, TooLong> {
        let mut messages = Vec::new();
        if self.after_cr {
            self.after_cr = false;
            if let Some(rest) = chunk.strip_prefix(b"\n") {
                chunk = rest;
            }
        }
        while let Some(end) = chunk.iter().position(|&b| b == b'\r' || b == b'\n') {
            self.push(&chunk[..end])?;
            let crlf = chunk[end] == b'\r' && chunk.get(end + 1) == Some(&b'\n');
            if chunk[end] == b'\r' && end + 1 == chunk.len() {
                self.after_cr = true;
            }
            chunk = &chunk[end + if crlf { 2 } else { 1 }..];
            let line = std::mem::take(&mut self.line);
            if let Some(message) = self.line_done(&line)? {
                messages.push(message);
            }
        }
        self.push(chunk)?;
        Ok(messages)
    }

    fn push(&mut self, bytes: &[u8]) -> Result<(), TooLong> {
        if self.line.len() + bytes.len() > MAX_LINE {
            return Err(TooLong);
        }
        self.line.extend_from_slice(bytes);
        Ok(())
    }

    fn line_done(&mut self, line: &[u8]) -> Result<Option<Message>, TooLong> {
        let mut line = String::from_utf8_lossy(line);
        if !self.started {
            self.started = true;
            if let Some(rest) = line.strip_prefix('\u{feff}') {
                line = rest.to_owned().into();
            }
        }
        if line.is_empty() {
            return Ok(self.dispatch());
        }
        if line.starts_with(':') {
            return Ok(None);
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (&*line, ""),
        };
        match field {
            "event" => self.event = value.to_owned(),
            "data" => {
                if self.data.len() + value.len() >= MAX_DATA {
                    return Err(TooLong);
                }
                self.data.push_str(value);
                self.data.push('\n');
                self.has_data = true;
            }
            "id" if !value.contains('\0') => self.last_id = Some(value.into()),
            "retry" if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                self.retry = value.parse().ok().map(Duration::from_millis);
            }
            _ => {}
        }
        Ok(None)
    }

    fn dispatch(&mut self) -> Option<Message> {
        let event = std::mem::take(&mut self.event);
        let mut data = std::mem::take(&mut self.data);
        if !std::mem::take(&mut self.has_data) {
            return None;
        }
        data.pop(); // the last LF
        let event = if event.is_empty() { "message".to_owned() } else { event };
        Some(Message { event, data, id: self.last_id.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(chunks: &[&[u8]]) -> (Vec<Message>, Parser) {
        let mut parser = Parser::new();
        let mut messages = Vec::new();
        for chunk in chunks {
            messages.extend(parser.feed(chunk).unwrap());
        }
        (messages, parser)
    }

    fn message(event: &str, data: &str, id: Option<&str>) -> Message {
        Message { event: event.to_owned(), data: data.to_owned(), id: id.map(Arc::from) }
    }

    #[test]
    fn fields_and_multi_line_data() {
        let (messages, _) = parse(&[b"id: 7\nevent: chat\ndata: {\"a\":\ndata:1}\n\n"]);
        assert_eq!(messages, [message("chat", "{\"a\":\n1}", Some("7"))]);
    }

    #[test]
    fn crlf_cr_and_lf_line_ends() {
        let (messages, _) = parse(&[b"data: a\r\n\r\ndata: b\r\rdata: c\n\n"]);
        assert_eq!(
            messages,
            [message("message", "a", None), message("message", "b", None), message("message", "c", None)]
        );
    }

    #[test]
    fn a_crlf_split_across_chunks_is_one_line_end() {
        let (messages, _) = parse(&[b"data: a\r", b"\n", b"\r", b"\ndata: b\n", b"\n"]);
        assert_eq!(messages, [message("message", "a", None), message("message", "b", None)]);
    }

    #[test]
    fn byte_by_byte_equals_whole() {
        let text = b"\xef\xbb\xbfid: 1\r\nevent: x\r\ndata: h\xc3\xa9\r\n\r\n: ping\n\nid: 2\ndata: y\n\n";
        let whole = parse(&[text]).0;
        let bytes: Vec<&[u8]> = text.chunks(1).collect();
        assert_eq!(parse(&bytes).0, whole);
        assert_eq!(whole, [message("x", "h\u{e9}", Some("1")), message("message", "y", Some("2"))]);
    }

    #[test]
    fn comments_and_unknown_fields_are_ignored() {
        let (messages, _) = parse(&[b": keep-alive\n\n:\nfoo: bar\ndata\n\n"]);
        // `data` without a colon is a data line with an empty value
        assert_eq!(messages, [message("message", "", None)]);
    }

    #[test]
    fn the_id_carries_over_and_a_message_without_data_only_sets_it() {
        let (messages, parser) = parse(&[b"id: 5\n\ndata: a\n\nid: 6\nevent: x\n\nid\ndata: b\n\n"]);
        assert_eq!(messages, [message("message", "a", Some("5")), message("message", "b", Some(""))]);
        assert_eq!(parser.last_id(), Some(""));
        // an id with NUL is ignored
        let (_, parser) = parse(&[b"id: 9\nid: 1\x002\n\n"]);
        assert_eq!(parser.last_id(), Some("9"));
    }

    #[test]
    fn only_one_space_after_the_colon_is_stripped() {
        let (messages, _) = parse(&[b"data:  two\nevent:x\n\n"]);
        assert_eq!(messages, [message("x", " two", None)]);
    }

    #[test]
    fn retry_takes_digits_only() {
        let (_, parser) = parse(&[b"retry: 2500\n\nretry: 1s\n\n"]);
        assert_eq!(parser.retry(), Some(Duration::from_millis(2500)));
    }

    #[test]
    fn an_unfinished_message_is_not_dispatched() {
        let (messages, _) = parse(&[b"data: a\n"]);
        assert!(messages.is_empty());
    }

    #[test]
    fn overlong_lines_are_refused() {
        let mut parser = Parser::new();
        let chunk = vec![b'a'; MAX_LINE / 2 + 1];
        parser.feed(&chunk).unwrap();
        assert_eq!(parser.feed(&chunk), Err(TooLong));
    }

    #[test]
    fn a_message_without_an_end_is_refused() {
        let mut parser = Parser::new();
        let line = [b"data: ".as_slice(), &vec![b'a'; MAX_LINE - 7], b"\n"].concat();
        assert_eq!((0..15).map(|_| parser.feed(&line).unwrap().len()).sum::<usize>(), 0);
        assert_eq!((0..3).find_map(|_| parser.feed(&line).err()), Some(TooLong));
    }

    #[test]
    fn a_long_id_is_held_once() {
        let id = "7".repeat(MAX_LINE / 2);
        let (messages, _) = parse(&[format!("id: {id}\n").as_bytes(), &b"data\n\n".repeat(3)]);
        let [a, b, c] = &messages[..] else { panic!("{} messages", messages.len()) };
        let same = |m: &Message, n: &Message| Arc::ptr_eq(m.id.as_ref().unwrap(), n.id.as_ref().unwrap());
        assert!(same(a, b) && same(b, c));
    }

    /// Any bytes, cut anywhere: no panic, and the same messages as from the whole.
    #[test]
    fn mutated_streams_read_the_same_however_cut() {
        const PIECES: [&[u8]; 14] = [
            b"data",
            b"id",
            b"event",
            b"retry",
            b":",
            b": ",
            b"\n",
            b"\r",
            b"\r\n",
            b"\n\n",
            b"\0",
            b"\xef\xbb\xbf",
            b"\xc3",
            b"99999999999999999999",
        ];
        let mut state = 1u32;
        let mut number = |below: usize| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as usize % below
        };
        for _ in 0..2000 {
            let text = (0..number(30)).map(|_| PIECES[number(PIECES.len())]).collect::<Vec<_>>().concat();
            let whole = parse(&[&text]).0;
            assert_eq!(parse(&text.chunks(1 + number(5)).collect::<Vec<_>>()).0, whole, "{}", text.escape_ascii());
        }
    }
}
