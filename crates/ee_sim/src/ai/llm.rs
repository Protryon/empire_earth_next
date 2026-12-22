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

/// World state at the AI input boundary. A new map clears the tick counter
/// and increments the generation, so a saved tick number alone is ambiguous.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ReplySlot {
    generation: u64,
    tick: u64,
    pending: Option<LlmRequestId>,
}

impl ReplySlot {
    pub(super) fn read(world: &crate::World) -> Self {
        Self { generation: world.llm.generation, tick: world.tick_count(), pending: world.llm.in_flight }
    }

    /// Live transport is sampled only by the game. Late responses from a
    /// detached game and duplicates are discarded before recording.
    pub fn accept(self, response: LlmResponse) -> Option<Delivery> {
        (self.pending == Some(response.id)).then_some(Delivery { tick: self.tick, response })
    }

    /// Commit only the sampled input, before the first micro script. The
    /// request body, endpoint, credentials and transport timing stay private.
    pub(super) fn consume(self, delivery: Delivery, recording: &crate::app::capture::Recording) -> Option<LlmResponse> {
        let Delivery { tick, response } = delivery;
        if self.tick != tick || self.pending != Some(response.id) {
            return None;
        }
        if recording.active() {
            let mut payload = crate::app::capture_record::Payload::default();
            payload.hash64(response.id.generation).hash64(tick).i32(response.id.player).hash64(response.id.seq);
            payload.0.extend_from_slice(&response.answer);
            recording.commit(REPLY_TAG, &payload.0);
        }
        Some(response)
    }
}

const REPLY_TAG: u32 = u32::from_le_bytes(*b"AIRE");

/// A cancellation has an empty answer and releases the same sequence slot.
pub struct Delivery {
    tick: u64,
    response: LlmResponse,
}

/// Ordered simulation inputs from an EE_SIM_CAPTURE stream. A standalone
/// driver drains outgoing requests without submitting them to the network.
#[derive(Default)]
pub struct ReplyReplay(std::collections::VecDeque<Delivery>);

impl ReplyReplay {
    pub fn from_capture(mut stream: &[u8]) -> Result<Self, &'static str> {
        fn read<const N: usize>(stream: &mut &[u8]) -> Result<[u8; N], &'static str> {
            let (value, tail) = stream.split_first_chunk::<N>().ok_or("truncated AI capture")?;
            *stream = tail;
            Ok(*value)
        }

        let mut replies = Self::default();
        while !stream.is_empty() {
            let tag = u32::from_le_bytes(read(&mut stream)?);
            let len = u32::from_le_bytes(read(&mut stream)?) as usize;
            let (mut payload, tail) = stream.split_at_checked(len).ok_or("truncated capture record")?;
            stream = tail;
            if tag != REPLY_TAG {
                continue;
            }
            let generation = u64::from_le_bytes(read(&mut payload)?);
            let tick = u64::from_le_bytes(read(&mut payload)?);
            let player = i32::from_le_bytes(read(&mut payload)?);
            let seq = u64::from_le_bytes(read(&mut payload)?);
            if let Some(prev) = replies.0.back() {
                let id = prev.response.id;
                if generation < id.generation || (generation == id.generation && (tick <= prev.tick || seq <= id.seq)) {
                    return Err("unordered AI replies");
                }
            }
            let id = LlmRequestId { generation, player, seq };
            replies.0.push_back(Delivery { tick, response: LlmResponse { id, answer: payload.to_vec() } });
        }
        Ok(replies)
    }

    /// An early tick sees no response. A missed tick or different pending
    /// request signals divergence and leaves the record available for diagnosis.
    pub fn take(&mut self, slot: ReplySlot) -> Result<Option<Delivery>, &'static str> {
        let Some(next) = self.0.front() else { return Ok(None) };
        match (slot.generation, slot.tick).cmp(&(next.response.id.generation, next.tick)) {
            std::cmp::Ordering::Less => Ok(None),
            std::cmp::Ordering::Greater => Err("missed recorded AI reply"),
            std::cmp::Ordering::Equal if slot.pending != Some(next.response.id) => Err("different AI request"),
            std::cmp::Ordering::Equal => Ok(self.0.pop_front()),
        }
    }

    pub fn finish(self) -> Result<(), &'static str> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("unconsumed AI replies")
        }
    }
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

/// Configuration supplied independently of saved replies. This is the same
/// input the Lua binding receives when a script first starts its client.
pub struct ClientConfig {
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

impl PlayerMutation for ClientConfig {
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

#[path = "reply_checkpoint.rs"]
mod reply_checkpoint;

/// Continuation of a standalone AI replay after the current turn. The driver
/// retains the unread reply tape separately and restores the game clock,
/// roster and per-player save blocks before the next turn. This is not a
/// game save format. No credentials, endpoint or network client are saved.
pub struct ReplyCheckpoint {
    slot: ReplySlot,
    request_seq: u64,
    answer_seq: [u64; 16],
    answers: [Vec<u8>; 16],
    available: bool,
    configured: bool,
    catalog: Box<[super::manifest::Entry]>,
}

#[cfg(not(test))]
impl ReplyCheckpoint {
    /// The reply section itself has no roster. Bind each assigned engine
    /// and the unique in-flight request to the surrounding match snapshot.
    pub(crate) fn validate_players<'a>(
        &self,
        seats: impl Iterator<Item = (crate::ids::PlayerId, &'a [u8])>,
    ) -> Result<(), &'static str> {
        let mut pending = self.slot.pending;
        for (id, engine) in seats {
            if super::manifest::find_id(&self.catalog, engine).is_none() {
                return Err("unknown AI engine in checkpoint");
            }
            if pending.is_some_and(|request| request.player == i32::from(id.raw())) {
                pending = None;
            }
        }
        if pending.is_some() {
            return Err("missing AI checkpoint request owner");
        }
        Ok(())
    }

    /// Call after finishing an admitted replay turn and draining its outputs.
    /// A pending request already belongs to the tape and is never reissued.
    pub fn save(world: &crate::World) -> Result<Self, &'static str> {
        if world.has_outputs() {
            return Err("drain replay outputs before saving AI replies");
        }
        let client = &world.llm;
        Ok(Self {
            slot: ReplySlot::read(world),
            request_seq: client.request_seq,
            answer_seq: client.answer_seq,
            answers: client.answers.clone(),
            available: world.ai_session().inputs().llm_available,
            configured: client.enabled && !client.url.is_empty(),
            catalog: world.ai_schedule.replay_catalog.clone().ok_or("no admitted AI replay turn")?,
        })
    }

    /// Resume only in a fresh world. A configuration supplied by the caller
    /// must preserve whether the script can submit requests.
    pub fn restore(&self, world: &mut crate::World, config: ClientConfig) -> Result<(), &'static str> {
        if world.tick_count() != 0
            || world.ai_schedule.replay_catalog.is_some()
            || world.llm.generation != 0
            || world.llm.request_seq != 1
            || world.llm.in_flight.is_some()
        {
            return Err("AI replay requires a fresh world");
        }
        if self.available != world.ai_session().inputs().llm_available
            || self.configured != (config.enabled && !config.url.is_empty())
        {
            return Err("AI replay client availability changed");
        }
        config.apply_in(world);
        world.restore_replay_tick(self.slot.tick);
        world.ai_schedule.replay_catalog = Some(self.catalog.clone());
        let client = &mut world.llm;
        client.generation = self.slot.generation;
        client.in_flight = self.slot.pending;
        client.request_seq = self.request_seq;
        client.answer_seq = self.answer_seq;
        client.answers.clone_from(&self.answers);
        Ok(())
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
        ClientConfig {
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
    fn recorded_ai_replies_and_cancellations_replay_at_the_same_tick_without_transport() {
        let mut live = online();
        enable(&mut live);
        let capture =
            crate::app::capture::tests::recorded_on("AI replies", live.shared.recording.clone(), |recording| {
                recording.commit(u32::from_le_bytes(*b"TEST"), b"unrelated");
                for (tick, answer) in [(2, b"march".as_slice()), (4, b"".as_slice())] {
                    assert_ne!(request(&mut live, 2, None, b"private prompt"), 0);
                    let id = take_request(&mut live).id;
                    while live.tick_count() < tick {
                        live.note_tick();
                    }
                    let slot = ReplySlot::read(&live);
                    let response = LlmResponse { id, answer: answer.to_vec() };
                    let delivery = slot.accept(response).unwrap();
                    live.llm.complete(slot.consume(delivery, recording).unwrap());
                    assert!(ReplySlot::read(&live).accept(LlmResponse { id, answer: vec![] }).is_none());
                }
            });
        assert_eq!(capture.len(), 8 + b"unrelated".len() + 2 * (8 + 28) + b"march".len());
        let mut tape = ReplyReplay::from_capture(&capture).unwrap();
        let mut replay = online();
        enable(&mut replay);
        for tick in 1..=4 {
            replay.note_tick();
            if tick == 1 || tick == 3 {
                assert_ne!(request(&mut replay, 2, None, b"private prompt"), 0);
                drop(take_request(&mut replay));
            }
            let slot = ReplySlot::read(&replay);
            if tick == 2 {
                assert_eq!(tape.take(ReplySlot { pending: None, ..slot }).err(), Some("different AI request"));
                assert_eq!(tape.take(ReplySlot { tick: 3, ..slot }).err(), Some("missed recorded AI reply"));
            }
            if let Some(delivery) = tape.take(slot).unwrap() {
                replay.llm.complete(slot.consume(delivery, &replay.shared.recording).unwrap());
            }
            assert!(tape.take(slot).unwrap().is_none());
            let expected = match tick {
                1 => (None, 0),
                2 | 3 => (Some(b"march".to_vec()), 2),
                _ => (None, 3),
            };
            assert_eq!(replay.llm.poll(2, 0), expected);
        }
        tape.finish().unwrap();
        assert_eq!(live.llm.poll(2, 0), replay.llm.poll(2, 0));
        assert!(ReplyReplay::from_capture(&capture[..capture.len() - 1]).is_err());
        assert!(ReplyReplay::from_capture(&[capture.as_slice(), &capture].concat()).is_err());
        assert!(ReplyReplay::from_capture(&capture).unwrap().finish().is_err());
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
