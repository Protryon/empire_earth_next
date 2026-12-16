//! The AI's language model prompt/request/response queue (`EECPNextLLM.cpp` before the port; Age of AI's `voice/llm.c`;
//! `docs/progress/c2-tokio-plan.md` C2.6): the optional model on the LAN speaks for the AI.
//!
//! A Lua request emits an owned output. The game confirms dispatch before the Lua call returns,
//! then supplies the network result as input to a later AI tick. A network worker cannot mutate
//! the simulation or change what a second poll sees within the same turn.
//!
//! A request answers its own player's slot, so AIs never read each other's lines. The sequence a request returns is
//! the one before it was taken (it starts at 1), so `poll(before)` reads that request's answer or a later one and
//! nothing older; the answer's own sequence is greater, so the next poll skips it.

use std::sync::{Arc, Mutex, OnceLock};

/// Only one request can be in flight per world. Map changes restart the sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LlmRequestId {
    pub generation: u64,
    pub player: i32,
    pub seq: u64,
}

/// An owned output. Keep credentials and prompts out of world diagnostics.
#[derive(PartialEq, Eq)]
pub struct LlmRequest {
    pub id: LlmRequestId,
    pub url: String,
    pub api_key: String,
    pub body: Vec<u8>,
    pub timeout_s: u64,
}

impl std::fmt::Debug for LlmRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlmRequest").field("id", &self.id).finish_non_exhaustive()
    }
}

/// An input sampled by the game before the AI tick.
pub struct LlmResponse {
    pub id: LlmRequestId,
    pub answer: Vec<u8>,
}

/// One answer slot a player (the player id's low four bits, as the old client's).
fn slot(player: i32) -> usize {
    (if player >= 0 { player as usize } else { 0 }) & 15
}

struct State {
    generation: u64,
    in_flight: Option<LlmRequestId>,
    url: String,
    key: String,
    model: String,
    enabled: bool,
    timeout_s: i32,
    /// configured by the Lua side; controls whether `"reasoning_effort":"none"` is omitted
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
            generation: 0,
            in_flight: None,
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

pub(super) struct Client {
    state: Mutex<State>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Do not expose credentials or prompts in World diagnostics.
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Default for Client {
    fn default() -> Self {
        Self { state: Mutex::new(State::new()) }
    }
}

impl Client {
    pub(super) fn clear(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let generation = state.generation.wrapping_add(1);
        *state = State { generation, ..State::new() };
    }

    /// A stale or duplicate completion must not release a different player's request.
    pub(super) fn complete(&self, response: LlmResponse) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.in_flight != Some(response.id) {
            return;
        }
        state.in_flight = None;
        let p = slot(response.id.player);
        if response.id.seq >= state.answer_seq[p] {
            state.answers[p] = response.answer;
            state.answer_seq[p] = response.id.seq;
        }
    }
}

/// `EECPNextLLMConfigure`: the transport's settings (the Lua side calls it from its settings).
// (the C++ call's argument list, one setting per argument)
#[allow(clippy::too_many_arguments)]
pub fn configure(
    session: &super::Session,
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
    let Ok(mut s) = session.llm.state.lock() else { return };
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

/// `EECPNextLLMRequest`: return the sequence to poll with, or zero if disabled, busy or rejected.
pub(super) fn request(
    owner: &dyn crate::world::game_hooks::GameWorld,
    session: &super::Session,
    player: i32,
    system: Option<&[u8]>,
    prompt: &[u8],
) -> u64 {
    let (before, request) = {
        let Ok(mut state) = session.llm.state.lock() else { return 0 };
        if !state.enabled || state.url.is_empty() || state.in_flight.is_some() {
            return 0;
        }
        let body =
            build_body(system, prompt, &state.model, state.max_tokens, state.temperature, &state.extra, state.think);
        let before = state.request_seq;
        state.request_seq = before.wrapping_add(1);
        let id = LlmRequestId { generation: state.generation, player, seq: state.request_seq };
        state.in_flight = Some(id);
        let req = LlmRequest {
            id,
            url: state.url.clone(),
            api_key: state.key.clone(),
            body,
            timeout_s: state.timeout_s as u64,
        };
        (before, req)
    };
    let id = request.id;
    // No client lock spans the output. A standalone owner can leave the receipt unanswered.
    let accepted = Arc::new(OnceLock::new());
    owner.update(|world| world.request_llm(request, accepted.clone()));
    if accepted.get() == Some(&true) {
        return before;
    }
    let mut state = session.llm.state.lock().unwrap_or_else(|e| e.into_inner());
    if state.in_flight == Some(id) {
        state.in_flight = None;
    }
    0
}

/// `EECPNextLLMPoll`: the player's answer to a request after `since` (0: the latest): the answer and its sequence, or
/// `None`.
pub fn poll(session: &super::Session, player: i32, since: u64) -> Option<(Vec<u8>, u64)> {
    let s = session.llm.state.lock().ok()?;
    let p = slot(player);
    let seq = s.answer_seq[p];
    if s.answers[p].is_empty() || seq <= since {
        return None;
    }
    Some((s.answers[p].clone(), seq))
}

/// `EECPNextLLMSeq`: the player's last answered request (0: none yet).
pub fn seq(session: &super::Session, player: i32) -> u64 {
    session.llm.state.lock().map_or(0, |s| s.answer_seq[slot(player)])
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

#[cfg(test)]
mod tests {
    use super::*;

    use crate::world::game_hooks::GameWorld;
    use crate::world::outputs::Output;

    #[derive(Default)]
    struct Host {
        world: Mutex<crate::World>,
        requests: Mutex<Vec<LlmRequest>>,
        accept: bool,
    }

    impl GameWorld for Host {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            f(&self.world.try_lock().unwrap());
        }

        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            let mut world = self.world.try_lock().unwrap();
            f(&mut world);
            let outputs = world.take_outputs().unwrap();
            drop(world);
            for output in outputs {
                let Output::Llm { request, accepted } = output else { panic!("unexpected output") };
                self.requests.lock().unwrap().push(request);
                accepted.set(self.accept).unwrap();
            }
        }
    }

    fn enable(session: &crate::ai::Session) {
        configure(session, "http://localhost:1234/v1/chat/completions", "k", "m", true, 15, false, 100, 80, "");
    }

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
    fn unavailable_or_rejected_requests_do_not_leave_the_client_busy() {
        let session = crate::ai::Session::default();
        let mut host = Host::default();
        assert_eq!(request(&host, &session, 1, None, b"disabled"), 0);
        assert!(host.requests.lock().unwrap().is_empty());
        enable(&session);
        assert_eq!(request(&crate::world::game_hooks::TestOwner::default(), &session, 1, None, b"offline"), 0);
        assert_eq!(request(&host, &session, 1, None, b"rejected"), 0);
        host.accept = true;
        assert_ne!(request(&host, &session, 1, None, b"accepted"), 0);
    }

    #[test]
    fn requests_and_explicit_replies_keep_player_and_sequence_order() {
        let session = crate::ai::Session::default();
        let host = Host { accept: true, ..Host::default() };
        enable(&session);
        let before = request(&host, &session, 2, Some(b"sys"), b"prompt");
        assert_eq!(before, 1);
        assert_eq!(request(&host, &session, 3, None, b"busy"), 0);
        let req = host.requests.lock().unwrap().pop().unwrap();
        assert_eq!(req.id.player, 2);
        assert_eq!(req.id.seq, 2);
        assert_eq!(req.url, "http://localhost:1234/v1/chat/completions");
        assert_eq!(req.api_key, "k");
        assert_eq!(req.timeout_s, 15);
        assert!(!format!("{req:?}").contains("prompt"));
        let reply = LlmResponse { id: req.id, answer: b"March east!".to_vec() };
        assert_eq!(poll(&session, 2, before), None);
        session.llm.complete(reply);
        assert_eq!(poll(&session, 2, before), Some((b"March east!".to_vec(), 2)));
        assert_eq!(poll(&session, 2, 2), None);
        assert_eq!(seq(&session, 2), 2);
        assert_eq!(poll(&session, 3, 0), None);
        assert_eq!(request(&host, &session, 2, None, b"next"), 2);
        let second = host.requests.lock().unwrap().pop().unwrap().id;
        session.llm.complete(LlmResponse { id: second, answer: b"newer".to_vec() });
        session.llm.complete(LlmResponse { id: req.id, answer: b"older".to_vec() });
        assert_eq!(poll(&session, 2, 0), Some((b"newer".to_vec(), 3)));
    }

    #[test]
    fn a_late_response_cannot_unblock_or_answer_a_new_game() {
        let session = crate::ai::Session::default();
        let host = Host { accept: true, ..Host::default() };
        enable(&session);
        assert_eq!(request(&host, &session, 1, None, b"first"), 1);
        let old = host.requests.lock().unwrap().pop().unwrap().id;
        session.clear();
        enable(&session);
        assert_eq!(request(&host, &session, 1, None, b"second"), 1);
        let fresh = host.requests.lock().unwrap().pop().unwrap().id;
        session.llm.complete(LlmResponse { id: old, answer: b"old".to_vec() });
        assert_eq!(poll(&session, 1, 0), None);
        assert_eq!(request(&host, &session, 1, None, b"third"), 0);
        session.llm.complete(LlmResponse { id: fresh, answer: b"fresh".to_vec() });
        assert_eq!(poll(&session, 1, 0), Some((b"fresh".to_vec(), 2)));
    }
}
