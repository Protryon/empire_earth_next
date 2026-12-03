//! The AI's language model transport (`EECPNextLLM.cpp` before the port; Age of AI's `voice/llm.c`): the optional
//! model on the LAN speaks for the AI. This is the transport only: the Lua side builds the prompts and reads the
//! answers. One request at a time in the process, on a worker thread, so a slow or missing server never stalls the
//! lockstep step.
//!
//! HTTP and HTTPS (`http(s)://host[:port]/path`, the default `http://localhost:1234/v1/chat/completions`); HTTPS uses
//! the platform's TLS (native-tls: SChannel, Security.framework, OpenSSL). The answer extraction is the old client's:
//! the first choice's message content, or the server's error text; other fields are ignored.
//!
//! A request answers its own player's slot, so AIs never read each other's lines. The sequence a request returns is
//! the one before it was taken (it starts at 1), so `poll(before)` reads that request's answer or a later one and
//! nothing older; the answer's own sequence is greater, so the next poll skips it.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// One answer slot a player (the player id's low four bits, as the old client's).
fn slot(player: i32) -> usize {
    (if player >= 0 { player as usize } else { 0 }) & 15
}

struct State {
    url: String,
    key: String,
    model: String,
    enabled: bool,
    timeout_s: i32,
    /// configured by the Lua side; the old client kept it and did not put it in the request
    think: bool,
    /// maximum tokens in the answer (settings.llm_max_tokens)
    max_tokens: i32,
    /// temperature as a percent (settings.llm_temperature)
    temperature: i32,
    /// extra JSON fields appended to the request (settings.llm_extra)
    extra: String,
    /// the last finished answer of each player
    answers: [Vec<u8>; 16],
    /// the request it answers
    answer_seq: [u64; 16],
    /// starts at 1: a request's poll sequence is never 0 (0 is "could not start")
    request_seq: u64,
}

impl State {
    fn new() -> State {
        State {
            url: String::new(),
            key: String::new(),
            model: String::new(),
            enabled: false,
            timeout_s: 20,
            think: false,
            max_tokens: 300,
            temperature: 80,
            extra: String::new(),
            answers: std::array::from_fn(|_| Vec::new()),
            answer_seq: [0; 16],
            request_seq: 1,
        }
    }
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State::new()))
}

/// One request at a time in the process (the worker's flag; the state's lock is never held over the socket).
static BUSY: AtomicBool = AtomicBool::new(false);

/// `EECPNextLLMConfigure`: the transport's settings (the Lua side calls it from its settings).
// (the C++ call's argument list, one setting per argument)
#[allow(clippy::too_many_arguments)]
pub fn configure(
    url: &str,
    key: &str,
    model: &str,
    enabled: bool,
    timeout_s: i32,
    think: bool,
    max_tokens: i32,
    temperature: i32,
    extra: &str,
) {
    let Ok(mut s) = state().lock() else { return };
    s.url.clear();
    s.url.push_str(url);
    s.key.clear();
    s.key.push_str(key);
    s.model.clear();
    s.model.push_str(model);
    s.enabled = enabled;
    s.timeout_s = if timeout_s > 0 && timeout_s < 300 { timeout_s } else { 20 };
    s.think = think;
    s.max_tokens = if max_tokens > 0 && max_tokens <= 4096 { max_tokens } else { 300 };
    s.temperature = if (0..=200).contains(&temperature) { temperature } else { 80 };
    s.extra.clear();
    s.extra.push_str(extra);
}

/// `EECPNextLLMRequest`: start one request for `player` (0: disabled, no URL, no prompt, or busy). The result is the
/// sequence to poll with; the answer's own sequence is greater.
pub fn request(player: i32, system: Option<&[u8]>, prompt: &[u8]) -> u64 {
    let (url, key, model, enabled, timeout_s, max_tokens, temperature, extra, think) = {
        let Ok(s) = state().lock() else { return 0 };
        (
            s.url.clone(),
            s.key.clone(),
            s.model.clone(),
            s.enabled,
            s.timeout_s,
            s.max_tokens,
            s.temperature,
            s.extra.clone(),
            s.think,
        )
    };
    if !enabled || url.is_empty() || BUSY.swap(true, Ordering::SeqCst) {
        return 0;
    }
    let body = build_body(system, prompt, &model, max_tokens, temperature, &extra, think);
    let before = {
        let Ok(mut s) = state().lock() else {
            BUSY.store(false, Ordering::SeqCst);
            return 0;
        };
        let before = s.request_seq;
        s.request_seq = s.request_seq.wrapping_add(1);
        before
    };
    let seq = before.wrapping_add(1);
    let worker = std::thread::Builder::new().name("ee-ai-llm".to_string()).spawn(move || {
        let answer = post(&url, &key, &body, timeout_s);
        if let Ok(mut s) = state().lock() {
            s.answers[slot(player)].clear();
            s.answers[slot(player)].extend_from_slice(answer.as_bytes());
            s.answer_seq[slot(player)] = seq;
        }
        BUSY.store(false, Ordering::SeqCst);
    });
    if worker.is_err() {
        BUSY.store(false, Ordering::SeqCst);
        return 0;
    }
    before
}

/// `EECPNextLLMPoll`: the player's answer to a request after `since` (0: the latest): the answer and its sequence, or
/// `None`.
pub fn poll(player: i32, since: u64) -> Option<(Vec<u8>, u64)> {
    let s = state().lock().ok()?;
    let p = slot(player);
    let seq = s.answer_seq[p];
    if s.answers[p].is_empty() || seq <= since {
        return None;
    }
    Some((s.answers[p].clone(), seq))
}

/// `EECPNextLLMSeq`: the player's last answered request (0: none yet).
pub fn seq(player: i32) -> u64 {
    state().lock().map_or(0, |s| s.answer_seq[slot(player)])
}

/// The OpenAI chat request's body, as the old client built it.
fn build_body(
    system: Option<&[u8]>,
    prompt: &[u8],
    model: &str,
    max_tokens: i32,
    temperature: i32,
    extra: &str,
    think: bool,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(prompt.len() + 128);
    body.extend_from_slice(b"{\"messages\":[");
    if let Some(system) = system.filter(|s| !s.is_empty()) {
        body.extend_from_slice(b"{\"role\":\"system\",\"content\":\"");
        json_escape(&mut body, system);
        body.extend_from_slice(b"\"},");
    }
    body.extend_from_slice(b"{\"role\":\"user\",\"content\":\"");
    json_escape(&mut body, prompt);
    body.extend_from_slice(b"\"}],\"max_tokens\":");
    body.extend_from_slice(max_tokens.to_string().as_bytes());
    body.extend_from_slice(b",\"temperature\":");
    body.extend_from_slice(format!("{:.2}", temperature as f64 / 100.0).as_bytes());
    if !model.is_empty() {
        body.extend_from_slice(b",\"model\":\"");
        json_escape(&mut body, model.as_bytes());
        body.push(b'"');
    }
    if !think {
        body.extend_from_slice(b",\"reasoning_effort\":\"none\"");
    }
    let extra = extra.trim();
    if !extra.is_empty() {
        if !extra.starts_with(',') {
            body.push(b',');
        }
        body.extend_from_slice(extra.as_bytes());
    }
    body.push(b'}');
    body
}

/// A JSON string's body (no surrounding quotes), escaped.
fn json_escape(out: &mut Vec<u8>, text: &[u8]) {
    for &c in text {
        match c {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            c if c < 0x20 => out.extend_from_slice(format!("\\u{c:04x}").as_bytes()),
            c => out.push(c),
        }
    }
}

/// `http(s)://host[:port][/path]` -> (host, port, path, secure).
fn parse_url(url: &str) -> Option<(String, u16, String, bool)> {
    let (rest, secure) = url
        .strip_prefix("https://")
        .map(|rest| (rest, true))
        .or_else(|| url.strip_prefix("http://").map(|rest| (rest, false)))?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let default_port = if secure { 443 } else { 80 };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && !h.contains(']') && p.parse::<u16>().is_ok() => (h, p.parse().ok()?),
        _ => (authority, default_port),
    };
    if host.is_empty() {
        return None;
    }
    Some((host.to_string(), port, path.to_string(), secure))
}

/// The byte stream of a plain or TLS request.
trait ReadWrite: Read + Write {}
impl<T: Read + Write> ReadWrite for T {}

/// One `POST`, its answer's text (an error line when it could not run).
fn post(url: &str, key: &str, body: &[u8], timeout_s: i32) -> String {
    let mut body = body.to_vec();
    loop {
        let (status, response) = match post_once(url, key, &body, timeout_s) {
            Ok(r) => r,
            Err(e) => return e,
        };
        // a server that does not know reasoning_effort: retry once without it
        if (status == 400 || status == 422) && find(&response, b"reasoning").is_some() {
            let needle = b",\"reasoning_effort\":\"none\"";
            if let Some(at) = find(&body, needle) {
                body.drain(at..at + needle.len());
                continue;
            }
        }
        let answer = extract_answer(&response);
        return if (200..300).contains(&status) { answer } else { format!("llm error: {answer} (http {status})") };
    }
}

/// One request: its status and response body, or an error line.
fn post_once(url: &str, key: &str, body: &[u8], timeout_s: i32) -> Result<(u16, Vec<u8>), String> {
    let Some((host, port, path, secure)) = parse_url(url) else {
        return Err("llm error: unsupported url (http or https only)".to_string());
    };
    let timeout = Duration::from_secs(timeout_s.clamp(1, 300) as u64);
    let Ok(tcp) = TcpStream::connect((host.as_str(), port)) else {
        return Err("llm error: connect failed".to_string());
    };
    let _ = tcp.set_read_timeout(Some(timeout));
    let _ = tcp.set_write_timeout(Some(timeout));
    let mut stream: Box<dyn ReadWrite> = if secure {
        let connector = match native_tls::TlsConnector::new() {
            Ok(c) => c,
            Err(_) => return Err("llm error: tls init failed".to_string()),
        };
        match connector.connect(&host, tcp) {
            Ok(s) => Box::new(s),
            Err(_) => return Err("llm error: tls connect failed".to_string()),
        }
    } else {
        Box::new(tcp)
    };
    let mut head = format!("POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\n");
    if !key.is_empty() {
        head.push_str(&format!("Authorization: Bearer {key}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()));
    let mut request = head.into_bytes();
    request.extend_from_slice(body);
    if stream.write_all(&request).is_err() {
        return Err("llm error: write failed".to_string());
    }
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if raw.len() > 262_144 {
                    break;
                }
            }
        }
    }
    Ok(split_response(&raw))
}

/// The response's status and body (chunked decoded).
fn split_response(raw: &[u8]) -> (u16, Vec<u8>) {
    let Some(end) = find(raw, b"\r\n\r\n") else { return (0, raw.to_vec()) };
    let head = &raw[..end];
    let status = head
        .split(|&c| c == b' ')
        .nth(1)
        .and_then(|s| std::str::from_utf8(s).ok())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body = &raw[end + 4..];
    if header_has(head, b"transfer-encoding", b"chunked") {
        (status, decode_chunked(body))
    } else {
        (status, body.to_vec())
    }
}

fn decode_chunked(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(line_end) = find(data, b"\r\n") {
        let size_text = data[..line_end].split(|&c| c == b';').next().unwrap_or(&[]);
        let Ok(size_text) = std::str::from_utf8(size_text) else { break };
        let Ok(size) = usize::from_str_radix(size_text.trim(), 16) else { break };
        data = &data[line_end + 2..];
        if size == 0 || data.len() < size {
            out.extend_from_slice(data);
            break;
        }
        out.extend_from_slice(&data[..size]);
        let rest = &data[size..];
        data = rest.strip_prefix(b"\r\n").unwrap_or(rest);
    }
    out
}

/// A header line's name and value (case-insensitive).
fn header_has(head: &[u8], name: &[u8], value: &[u8]) -> bool {
    for line in head.split(|&c| c == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let Some(colon) = line.iter().position(|&c| c == b':') else { continue };
        if line[..colon].trim_ascii().eq_ignore_ascii_case(name)
            && line[colon + 1..].trim_ascii().eq_ignore_ascii_case(value)
        {
            return true;
        }
    }
    false
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn find_from(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from > hay.len() {
        return None;
    }
    find(&hay[from..], needle).map(|i| i + from)
}

/// The first `"content"` string under `"choices"` (the chat API), else the server's `"error"`/`"message"` text, else
/// the body's first 400 bytes.
fn extract_answer(body: &[u8]) -> String {
    let content = find(body, b"\"choices\"")
        .and_then(|choices| {
            let message = find_from(body, b"\"message\"", choices).unwrap_or(choices);
            find_from(body, b"\"content\"", message)
        })
        .and_then(|content| find_from(body, b":", content))
        .and_then(|colon| find_from(body, b"\"", colon + 1));
    if let Some(q) = content {
        return string_at(body, q + 1);
    }
    let error = find(body, b"\"error\"").or_else(|| find(body, b"\"message\"")).and_then(|error| {
        let colon = find_from(body, b":", error)?;
        let q = find_from(body, b"\"", colon + 1)?;
        let z = find_from(body, b"\"", q + 1)?;
        Some((q, z))
    });
    if let Some((q, z)) = error {
        return String::from_utf8_lossy(&body[q + 1..z]).into_owned();
    }
    String::from_utf8_lossy(&body[..body.len().min(400)]).into_owned()
}

/// A JSON string's bytes from `at` (just past the opening quote) up to the closing quote, its escapes decoded as the
/// old client's (a `\u` above 0x7f became `?`).
fn string_at(body: &[u8], mut at: usize) -> String {
    let mut out = Vec::new();
    while at < body.len() {
        let c = body[at];
        if c == b'"' {
            break;
        }
        if c == b'\\' && at + 1 < body.len() {
            at += 1;
            match body[at] {
                b'n' => out.push(b'\n'),
                b't' => out.push(b'\t'),
                b'r' => out.push(b'\r'),
                b'u' if at + 4 < body.len() => {
                    let mut v = 0u32;
                    for _ in 0..4 {
                        at += 1;
                        v <<= 4;
                        v |= match body[at] {
                            c @ b'0'..=b'9' => u32::from(c - b'0'),
                            c @ b'a'..=b'f' => u32::from(c - b'a' + 10),
                            c @ b'A'..=b'F' => u32::from(c - b'A' + 10),
                            _ => 0,
                        };
                    }
                    out.push(if v < 0x80 { v as u8 } else { b'?' });
                }
                c => out.push(c),
            }
        } else {
            out.push(c);
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_body_uses_settings() {
        let body = build_body(None, b"hello", "m", 123, 75, "", false);
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("\"max_tokens\":123"));
        assert!(text.contains("\"temperature\":0.75"));
        assert!(text.contains("\"model\":\"m\""));
    }

    #[test]
    fn build_body_sends_no_think_only_when_asked() {
        let off = build_body(None, b"hello", "", 10, 80, "", false);
        assert!(String::from_utf8_lossy(&off).contains("\"reasoning_effort\":\"none\""));
        let on = build_body(None, b"hello", "", 10, 80, "", true);
        assert!(!String::from_utf8_lossy(&on).contains("reasoning_effort"));
    }

    #[test]
    fn build_body_appends_extra() {
        let body = build_body(None, b"hello", "", 10, 80, "\"stream\":true", false);
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains(",\"stream\":true}"));
    }

    #[test]
    fn parse_url_schemes() {
        assert_eq!(
            parse_url("http://localhost:1234/v1/chat/completions"),
            Some(("localhost".to_string(), 1234, "/v1/chat/completions".to_string(), false))
        );
        assert_eq!(parse_url("http://example.com"), Some(("example.com".to_string(), 80, "/".to_string(), false)));
        assert_eq!(
            parse_url("https://example.com/v1"),
            Some(("example.com".to_string(), 443, "/v1".to_string(), true))
        );
    }
}
