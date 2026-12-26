//! Game-side AI catalog and notifications. Simulation decisions
//! and unit orders remain in ee_sim.

use ee_sim::ai::seat::ComputerEngine;
use ee_sim::ai::CpHandle;
use std::sync::{mpsc, Mutex};

#[cfg(not(test))]
use ee_sim::ai::llm::{Delivery, ReplySlot};
use ee_sim::ai::llm::{LlmRequestId, LlmResponse};

use ee_sim::ai::next_game::next_state_set_ai;

use crate::cp_engine::{classic_entry, entry_by_choice};

/// The driver has already applied command-line overrides. Snapshot the
/// environment once so a player never consults it during a decision or save.
#[cfg(not(test))]
pub(crate) fn inputs() -> ee_sim::ai::Inputs {
    let read = |name: &str| std::env::var(name).ok();
    let flag = |name: &str| read(name).is_some_and(|v| v.starts_with('1'));
    let mut inputs = ee_sim::ai::Inputs {
        #[cfg(not(target_arch = "wasm32"))]
        llm_available: ee_net::llm::available(),
        #[cfg(target_arch = "wasm32")]
        llm_available: false,
        scripts: read("EE_AI_NEXT_SCRIPT")
            .filter(|v| !v.is_empty())
            .map_or_else(Vec::new, |v| v.split([',', '/']).map(str::to_owned).collect()),
        test_spawn: flag("EE_AI_TEST_SPAWN"),
        save_check: flag("EE_AI_SAVE_CHECK"),
        reload: flag("EE_AI_RELOAD"),
        trace: read("EE_AI_TRACE").is_some_and(|v| !v.is_empty() && v != "0"),
        path_trace: std::env::var_os("EE_PATH_TRACE").is_some(),
        binding_trace: read("EE_AI_BINDING_TRACE"),
        personalities: read("EE_AI_PERSONALITY"),
        demand: read("EE_AI_DEMAND"),
        cheats: read("EE_AI_CHEATS"),
        experiments: read("EE_AI_EXP"),
    };
    if let Some(driver) = crate::sim_driver::driver::driver() {
        driver.configure_ai(&mut inputs);
    }
    inputs
}

/// `EECPEngineSet`: a computer player's AI from a resolved lobby choice (none, or random: the seat stands
/// idle, ee_ai_next_prepare logs it).
pub fn engine_set(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    cp: CpHandle,
    choice: ComputerEngine,
    sim_world: &mut ee_sim::World,
) {
    let ai = entry_by_choice(choice).map_or(b"none".as_slice(), |e| e.id.as_slice());
    next_state_set_ai(owner, cp, ai, sim_world);
}

/// A computer player's AI for a scenario, a campaign or the editor's test: the seat starts its new AI with no state
/// from the map it was saved in (a scenario file can carry the editor's previous test's state).
pub fn engine_set_fresh(
    owner: &crate::sim_world::WorldCell,
    cp: CpHandle,
    choice: ComputerEngine,
    sim_world: &mut ee_sim::World,
) {
    // the old AI's next state (its script and memory) and per-unit state are not the new AI's
    crate::gamecpp::player_alloc::reset_scripts(owner, cp, sim_world);
    engine_set(owner, cp, choice, sim_world);
}

/// The manifest's "classic" AI's id (None: the manifest has none).
pub fn classic_ai_id() -> Option<Vec<u8>> {
    classic_entry().map(|e| e.id.clone())
}

/// `EECPEngineLog("%s", text)`: the engine's log line (at most 899 bytes, as the C++'s 900-byte buffer).
pub fn engine_log(output: &ee_sim::world::game_log::GameLog, line: &str) {
    crate::cp_engine::log(output, line.as_bytes());
}

/// Only the game owns the network receiver. A map reset may replace a pending request.
/// Its old sender cannot reach the next request or keep the simulation alive.
#[derive(Default)]
pub(crate) struct LlmInbox {
    pending: Mutex<Option<(LlmRequestId, mpsc::Receiver<String>)>>,
}

impl LlmInbox {
    #[cfg(not(test))]
    pub(crate) fn dispatch(
        &self,
        network: Option<&ee_net::net::protocol::Protocol>,
        request: ee_sim::ai::llm::LlmRequest,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        let post = ee_net::llm::LlmPostRequest {
            url: request.url,
            api_key: request.api_key,
            body: request.body,
            timeout: std::time::Duration::from_secs(request.timeout_s),
        };
        let (send, receive) = mpsc::channel();
        // Keep the receiver even on immediate failure. Dropping the sender
        // delivers the same next-turn cancellation as an aborted network task.
        *self.pending.lock().unwrap() = Some((request.id, receive));
        #[cfg(target_arch = "wasm32")]
        let _ = (send, network);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(network) = network else { return };
            ee_net::llm::dispatch(network.runtime(), post, move |answer| {
                let _ = send.send(answer);
            });
        }
    }

    #[cfg(not(test))]
    pub(crate) fn take_response(&self, slot: ReplySlot) -> Option<Delivery> {
        slot.accept(self.try_recv()?)
    }

    fn try_recv(&self) -> Option<LlmResponse> {
        let mut pending = self.pending.lock().unwrap();
        let (id, receive) = pending.as_ref()?;
        let answer = match receive.try_recv() {
            Ok(answer) => answer.into_bytes(),
            Err(mpsc::TryRecvError::Empty) => return None,
            // A cancelled network task must also release the in-flight slot.
            Err(mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        let response = LlmResponse { id: *id, answer };
        *pending = None;
        Some(response)
    }
}

#[test]
fn a_late_llm_reply_cannot_reach_another_map_or_session() {
    let first = LlmInbox::default();
    let second = LlmInbox::default();
    let old = LlmRequestId { generation: 1, seq: 2, player: 3 };
    let fresh = LlmRequestId { generation: 2, ..old };
    let (stale, receiver) = mpsc::channel();
    *first.pending.lock().unwrap() = Some((old, receiver));
    let (send, receiver) = mpsc::channel();
    *first.pending.lock().unwrap() = Some((fresh, receiver));
    assert!(stale.send("stale".to_owned()).is_err());
    assert!(first.try_recv().is_none());
    send.send("fresh".to_owned()).unwrap();
    assert!(second.try_recv().is_none());
    let reply = first.try_recv().unwrap();
    assert_eq!(reply.id, fresh);
    assert_eq!(reply.answer, b"fresh");
    assert!(first.try_recv().is_none());
}

#[test]
fn cancellation_completes_the_request_once_without_an_answer() {
    let inbox = LlmInbox::default();
    let id = LlmRequestId { generation: 1, seq: 2, player: 3 };
    let (send, receiver) = mpsc::channel();
    *inbox.pending.lock().unwrap() = Some((id, receiver));
    drop(send);
    let response = inbox.try_recv().unwrap();
    assert_eq!(response.id, id);
    assert!(response.answer.is_empty());
    assert!(inbox.try_recv().is_none());
}
