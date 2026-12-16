//! The AI's language model prompt/request/response queue (`EECPNextLLM.cpp` before the port; Age of AI's `voice/llm.c`;
//! `docs/progress/c2-tokio-plan.md` C2.6): the optional model on the LAN speaks for the AI.
//!
//! Session inputs determine whether a Lua request can start. The request is an owned output.
//! The driver supplies the result as input to a later AI tick. A network worker cannot mutate
//! the simulation or change what a second poll sees within the same turn.
//!
//! A request answers its own player's slot, so AIs never read each other's lines. The sequence a request returns is
//! the one before it was taken (it starts at 1), so `poll(before)` reads that request's answer or a later one and
//! nothing older; the answer's own sequence is greater, so the next poll skips it.

use crate::units::player::PlayerMutation;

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

pub(crate) struct Client {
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

impl Default for Client {
    fn default() -> Self {
        Self {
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

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Do not expose credentials or prompts in World diagnostics.
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Client {
    pub(crate) fn clear(&mut self) {
        *self = Self { generation: self.generation.wrapping_add(1), ..Self::default() };
    }

    /// A stale or duplicate completion must not release a different player's request.
    pub(super) fn complete(&mut self, response: LlmResponse) {
        if self.in_flight != Some(response.id) {
            return;
        }
        self.in_flight = None;
        let p = slot(response.id.player);
        if response.id.seq >= self.answer_seq[p] {
            self.answers[p] = response.answer;
            self.answer_seq[p] = response.id.seq;
        }
    }

    /// Poll returns the latest sequence even on a miss, including cancellations.
    pub(super) fn poll(&self, player: i32, since: u64) -> (Option<Vec<u8>>, u64) {
        let p = slot(player);
        let seq = self.answer_seq[p];
        let reply = (!self.answers[p].is_empty() && seq > since).then(|| self.answers[p].clone());
        (reply, seq)
    }
}

pub(super) struct Configure {
    pub url: String,
    pub key: String,
    pub model: String,
    pub enabled: bool,
    pub timeout_s: i32,
    pub think: bool,
    pub max_tokens: i32,
    pub temperature: i32,
    pub extra: String,
}

impl PlayerMutation for Configure {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let s = &mut world.llm;
        s.url = self.url;
        s.key = self.key;
        s.model = self.model;
        s.enabled = self.enabled;
        s.timeout_s = if self.timeout_s > 0 && self.timeout_s < 300 { self.timeout_s } else { 20 };
        s.think = self.think;
        s.max_tokens = if self.max_tokens > 0 && self.max_tokens <= 4096 { self.max_tokens } else { 300 };
        s.temperature = if (0..=200).contains(&self.temperature) { self.temperature } else { 80 };
        s.extra = self.extra;
    }
}

/// The controller and its output queue always belong to the same World.
pub(super) struct Submit<'a> {
    pub player: i32,
    pub system: Option<&'a [u8]>,
    pub prompt: &'a [u8],
}

impl PlayerMutation for Submit<'_> {
    type Output = u64;
    fn apply_in(self, world: &mut crate::World) -> u64 {
        let Self { player, system, prompt } = self;
        let state = &mut world.llm;
        if !state.enabled
            || state.url.is_empty()
            || state.in_flight.is_some()
            || !world.ai_session.inputs().llm_available
        {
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
        world.request_llm(req);
        before
    }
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

    use crate::world::outputs::Output;

    fn online() -> crate::World {
        let world = crate::World::new();
        world.ai_session().configure(crate::ai::Inputs { llm_available: true, ..Default::default() });
        world
    }

    fn take_request(world: &mut crate::World) -> LlmRequest {
        let mut outputs = world.take_outputs().unwrap();
        assert_eq!(outputs.len(), 1);
        let Output::Llm(request) = outputs.pop().unwrap() else { panic!("unexpected output") };
        request
    }

    fn enable(world: &mut crate::World) {
        Configure {
            url: "http://localhost:1234/v1/chat/completions".into(),
            key: "k".into(),
            model: "m".into(),
            enabled: true,
            timeout_s: 15,
            think: false,
            max_tokens: 100,
            temperature: 80,
            extra: String::new(),
        }
        .apply_in(world);
    }

    fn request(world: &mut crate::World, player: i32, system: Option<&[u8]>, prompt: &[u8]) -> u64 {
        Submit { player, system, prompt }.apply_in(world)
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
    fn unavailable_or_disabled_requests_do_not_emit_or_leave_the_client_busy() {
        let mut offline = crate::World::new();
        enable(&mut offline);
        assert_eq!(request(&mut offline, 1, None, b"offline"), 0);
        assert!(offline.take_outputs().is_none());
        assert!(offline.llm.in_flight.is_none());

        let mut host = online();
        assert_eq!(request(&mut host, 1, None, b"disabled"), 0);
        assert!(host.take_outputs().is_none());
        enable(&mut host);
        assert_eq!(request(&mut host, 1, None, b"accepted"), 1);
        assert_eq!(take_request(&mut host).id.seq, 2);
    }

    #[test]
    fn cancelled_request_releases_the_slot_only_at_the_next_input() {
        let mut host = online();
        enable(&mut host);
        assert_eq!(request(&mut host, 1, None, b"first"), 1);
        let id = take_request(&mut host).id;
        assert_eq!(request(&mut host, 2, None, b"busy"), 0);
        host.llm.complete(LlmResponse { id, answer: Vec::new() });
        assert_eq!(host.llm.poll(1, 1), (None, 2));
        assert_eq!(host.llm.poll(1, 0).1, 2);
        assert_eq!(request(&mut host, 2, None, b"next"), 2);
        assert_eq!(take_request(&mut host).id.player, 2);
    }

    #[test]
    fn requests_and_explicit_replies_keep_player_and_sequence_order() {
        let mut host = online();
        enable(&mut host);
        let before = request(&mut host, 2, Some(b"sys"), b"prompt");
        assert_eq!(before, 1);
        assert_eq!(request(&mut host, 3, None, b"busy"), 0);
        let req = take_request(&mut host);
        assert_eq!(req.id.player, 2);
        assert_eq!(req.id.seq, 2);
        assert_eq!(req.url, "http://localhost:1234/v1/chat/completions");
        assert_eq!(req.api_key, "k");
        assert_eq!(req.timeout_s, 15);
        assert!(!format!("{req:?}").contains("prompt"));
        let reply = LlmResponse { id: req.id, answer: b"March east!".to_vec() };
        assert_eq!(host.llm.poll(2, before), (None, 0));
        host.llm.complete(reply);
        assert_eq!(host.llm.poll(2, before), (Some(b"March east!".to_vec()), 2));
        assert_eq!(host.llm.poll(2, 2), (None, 2));
        assert_eq!(host.llm.poll(2, 0).1, 2);
        assert_eq!(host.llm.poll(3, 0), (None, 0));
        assert_eq!(request(&mut host, 2, None, b"next"), 2);
        let second = take_request(&mut host).id;
        host.llm.complete(LlmResponse { id: second, answer: b"newer".to_vec() });
        host.llm.complete(LlmResponse { id: req.id, answer: b"older".to_vec() });
        assert_eq!(host.llm.poll(2, 0), (Some(b"newer".to_vec()), 3));
    }

    #[test]
    fn worlds_with_equal_request_ids_keep_independent_queues_and_answers() {
        let mut a = online();
        let mut b = online();
        enable(&mut a);
        enable(&mut b);
        assert_eq!(request(&mut a, 1, None, b"first"), 1);
        assert_eq!(request(&mut b, 1, None, b"second"), 1);
        let first = take_request(&mut a);
        let second = take_request(&mut b);
        assert_eq!(first.id, second.id);
        assert_ne!(first.body, second.body);
        a.llm.complete(LlmResponse { id: first.id, answer: b"A".to_vec() });
        assert_eq!(b.llm.poll(1, 0), (None, 0));
        assert_eq!(request(&mut b, 1, None, b"busy"), 0);
        b.llm.complete(LlmResponse { id: second.id, answer: b"B".to_vec() });
        assert_eq!(a.llm.poll(1, 0), (Some(b"A".to_vec()), 2));
        assert_eq!(b.llm.poll(1, 0), (Some(b"B".to_vec()), 2));
    }

    #[test]
    fn a_late_response_cannot_unblock_or_answer_a_new_game() {
        let mut host = online();
        enable(&mut host);
        assert_eq!(request(&mut host, 1, None, b"first"), 1);
        let old = take_request(&mut host).id;
        host.clear();
        enable(&mut host);
        assert_eq!(request(&mut host, 1, None, b"second"), 1);
        let fresh = take_request(&mut host).id;
        host.llm.complete(LlmResponse { id: old, answer: b"old".to_vec() });
        assert_eq!(host.llm.poll(1, 0), (None, 0));
        assert_eq!(request(&mut host, 1, None, b"third"), 0);
        host.llm.complete(LlmResponse { id: fresh, answer: b"fresh".to_vec() });
        assert_eq!(host.llm.poll(1, 0), (Some(b"fresh".to_vec()), 2));
    }
}
