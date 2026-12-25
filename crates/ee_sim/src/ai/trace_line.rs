//! The computer players' decision trace line (was EECPTrace.cpp's EECPTraceOut and its `gCPTraceManager`, the AI
//! Thread cluster's round 8):
//!
//! `EE-AI <game ms> p<player> <manager> <event> <text> | f=<food> w=<wood> s=<stone> g=<gold> i=<iron>`
//!
//! to the debug output and, when a game log is open, the log. The manager is the one running now (a scope sets it
//! for one manager's call and puts the previous one back); the resources are the player's `resource_caps`. The
//! C++'s buffers are kept: the text is cut at 639 bytes, the line at 799.

use std::cell::Cell;
use std::fmt::Write;

use super::units_lua::{self, Refusal};

#[cfg(not(test))]
use crate::ai::CpHandle;
#[cfg(not(test))]
use crate::world::view::PlayerView;

/// The diagnostics of one world's computer players. The simulation counts while it
/// reads the world, so these are cells. A new game clears the statistics only.
#[derive(Debug, Default)]
pub(crate) struct Traces {
    manager: Cell<Option<&'static str>>,
    pub(super) stats: std::cell::RefCell<super::trace_stats::Stats>,
}

impl Traces {
    fn enter(&self, name: &'static str) -> &'static str {
        self.manager.replace(Some(name)).unwrap_or("-")
    }

    fn manager(&self) -> &'static str {
        self.manager.get().unwrap_or("-")
    }
}

/// Set the current manager for a nested call. Restore the returned value
/// when the call finishes.
#[cfg(not(test))]
pub(crate) fn scope(world: &crate::World, name: &'static str) -> &'static str {
    world.ai_traces.enter(name)
}

/// The line (the C++'s `vsnprintf` into 640 bytes, then `snprintf` into 800).
pub fn line(time: u32, player: u32, manager: &[u8], event: &[u8], text: &[u8], caps: [i32; 5]) -> Vec<u8> {
    let text = &text[..text.len().min(639)];
    let mut l = format!("EE-AI {time} p{player} ").into_bytes();
    for part in [manager, b" ", event, b" ", text] {
        l.extend_from_slice(part);
    }
    l.extend_from_slice(
        format!(" | f={} w={} s={} g={} i={}\n", caps[0], caps[1], caps[2], caps[3], caps[4]).as_bytes(),
    );
    l.truncate(799);
    l
}

/// The two arguments on a command receipt have verb-specific meanings.
pub(super) struct CommandTrace<'a> {
    pub verb: &'a str,
    pub args: [i32; 2],
    pub count: i32,
    pub refusal: Option<Refusal>,
}

impl<'a> CommandTrace<'a> {
    pub fn accepted(verb: &'a str, count: i32, args: [i32; 2]) -> Self {
        Self { verb, args, count, refusal: None }
    }

    /// Refused before execution. A failed build or a queue that shrank
    /// during execution keeps its observed count instead.
    pub fn refused(verb: &'a str, reason: Refusal, args: [i32; 2]) -> Self {
        Self { verb, args, count: 0, refusal: Some(reason) }
    }

    pub fn can_list_workers(&self, ids: &[i32]) -> bool {
        self.refusal.is_none()
            && self.count > 1
            && self.count as usize == ids.len()
            && matches!(self.verb, "move" | "attack" | "stop" | "gather" | "build" | "repair" | "wall" | "garrison")
    }

    /// The selection hash takes each signed ID as one word, in order.
    pub fn selection_hash(ids: &[i32]) -> u32 {
        ids.iter().fold(2_166_136_261, |hash, &id| (hash ^ id as u32).wrapping_mul(16_777_619))
    }

    pub fn receipt(&self, hash: u32, first: i32) -> String {
        let [a, b] = self.args;
        let result = if self.refusal.is_none() { "ok" } else { "refused" };
        let reason = units_lua::reason_name(self.refusal).to_string_lossy();
        format!(
            "{} n={} a={a} b={b} ids={hash:08x} first={first} result={result} reason={reason}",
            self.verb, self.count,
        )
    }
}

/// Keep the selection in receipt order. Even 48 signed decimal IDs
/// leave room for the command and selection hash in a 639-byte trace.
pub(super) fn member_lists(ids: &[i32]) -> impl Iterator<Item = String> + '_ {
    ids.chunks(48).map(|chunk| {
        let mut list = String::with_capacity(chunk.len() * 12);
        for id in chunk {
            if !list.is_empty() {
                list.push(',');
            }
            write!(list, "{id}").expect("writing to a string");
        }
        list
    })
}

/// Error diagnostics also need the player and timestamp when tracing is off.
/// Sample them alongside the trace resources, then release the token before I/O.
#[cfg(not(test))]
pub(crate) struct TraceSample {
    pub time: u32,
    pub id: u32,
    output: Option<TraceOutput>,
}

#[cfg(not(test))]
struct TraceOutput {
    caps: [i32; 5],
    current: &'static str,
    log: std::sync::Arc<crate::world::game_log::GameLog>,
}

#[cfg(not(test))]
impl TraceSample {
    pub(super) fn capture(world: &crate::World, player: CpHandle) -> Self {
        let player = PlayerView::from_world_handle(world, player.0);
        let time = crate::world::WorldView::from_world(world).map_or(0, |w| w.game_time() as u32);
        Self::from_player(world, time, player)
    }

    pub(crate) fn from_player(world: &crate::World, time: u32, player: Option<PlayerView<'_>>) -> Self {
        let id = player.map_or(0, |p| p.id());
        let output = player.and_then(|p| {
            let session = p.player().ai_session();
            if !super::personality::trace_on(session) {
                return None;
            }
            let all = p.player().saved.resource_caps;
            let caps = [all[2], all[3], all[4], all[5], all[6]];
            Some(TraceOutput { caps, current: world.ai_traces.manager(), log: session.log.clone() })
        });
        Self { time, id, output }
    }

    pub(crate) fn write(self, manager: Option<&str>, event: &[u8], text: &[u8]) -> bool {
        let Some(TraceOutput { caps, current, log }) = self.output else { return false };
        let mut l = line(self.time, self.id, manager.unwrap_or(current).as_bytes(), event, text, caps);
        // the C++'s "%s" of the line stops at a NUL (the callers' texts have none)
        if let Some(end) = l.iter().position(|&c| c == 0) {
            l.truncate(end);
        }
        let c = std::ffi::CString::new(l).unwrap_or_default();
        super::next_game::debug_out(&c);
        log.line(c.to_bytes());
        true
    }
}

/// `EECPTraceOut(player, event, "%s", text)`: the line of the computer player `player` (its `EEPlayer*`).
#[cfg(not(test))]
pub(crate) fn trace_out(
    world: &crate::World,
    player: CpHandle,
    manager: Option<&str>,
    event: &[u8],
    text: &[u8],
) -> bool {
    TraceSample::capture(world, player).write(manager, event, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_the_cpp_format() {
        let l = line(4000, 2, b"next", b"start", b"a=1", [10, 20, 0, -5, 7]);
        assert_eq!(l, b"EE-AI 4000 p2 next start a=1 | f=10 w=20 s=0 g=-5 i=7\n".to_vec());
    }

    #[test]
    fn the_text_and_the_line_keep_the_cpp_buffers() {
        let text = vec![b'x'; 700];
        let l = line(1, 1, b"-", b"e", &text, [0; 5]);
        assert_eq!(l, line(1, 1, b"-", b"e", &text[..639], [0; 5]));
        assert_eq!(l.len(), 15 + 639 + 23);
        let long = line(1, 1, &[b'm'; 300], b"e", &text, [0; 5]);
        assert_eq!(long.len(), 799);
    }

    #[test]
    fn command_receipts_distinguish_an_early_refusal_from_a_failed_order() {
        let ids = [1, -2, 5];
        let hash = CommandTrace::selection_hash(&ids);
        assert_eq!(hash, 0xa530_c209);
        assert_eq!(CommandTrace::selection_hash(&[]), 0x811c_9dc5);
        let order = CommandTrace::accepted("move", 3, [4, -2]);
        assert_eq!(order.receipt(hash, 1), "move n=3 a=4 b=-2 ids=a530c209 first=1 result=ok reason=none");
        assert!(order.can_list_workers(&ids));
        assert!(!order.can_list_workers(&ids[1..]));
        assert!(!CommandTrace::accepted("rally", 3, [4, 5]).can_list_workers(&ids));
        assert!(!CommandTrace::accepted("move", 1, [4, 5]).can_list_workers(&ids[..1]));
        let refused = CommandTrace::refused("build", Refusal::CannotPlace, [7, 50]);
        assert_eq!(
            refused.receipt(hash, 1),
            "build n=0 a=7 b=50 ids=a530c209 first=1 result=refused reason=cannot_place"
        );
        let failed = CommandTrace { count: 3, args: [7, 0], ..refused };
        assert_eq!(
            failed.receipt(hash, 1),
            "build n=3 a=7 b=0 ids=a530c209 first=1 result=refused reason=cannot_place"
        );
        assert!(!failed.can_list_workers(&ids));
        let queue = CommandTrace { verb: "train", count: -1, args: [64, 2], refusal: Some(Refusal::CannotAfford) };
        assert_eq!(
            queue.receipt(hash, 1),
            "train n=-1 a=64 b=2 ids=a530c209 first=1 result=refused reason=cannot_afford"
        );
    }

    #[test]
    fn worker_selections_fit_in_the_trace_and_keep_their_order() {
        let ids = (0..101).map(|i| i32::MIN + i).collect::<Vec<_>>();
        let parts = member_lists(&ids).collect::<Vec<_>>();
        assert_eq!(parts.len(), 3);
        for part in &parts {
            let text = format!("garrison ids=ffffffff units={part}");
            let output = line(100, 1, b"next", b"next.members", text.as_bytes(), [0; 5]);
            assert!(String::from_utf8(output).unwrap().contains(&text));
        }
        assert_eq!(parts.join(",").split(',').map(|s| s.parse::<i32>().unwrap()).collect::<Vec<_>>(), ids);
        assert_eq!(member_lists(&[]).count(), 0);
    }

    #[test]
    fn worlds_do_not_share_nested_manager_scopes() {
        let a = Traces::default();
        let b = Traces::default();
        assert_eq!(a.enter("next"), "-");
        let outer = a.enter("army");
        assert_eq!(a.manager(), "army");
        assert_eq!(b.manager(), "-");
        assert_eq!(a.enter(outer), "army");
        assert_eq!(a.manager(), "next");
    }

    #[test]
    fn a_scope_puts_the_manager_back() {
        let traces = Traces::default();
        let saved = traces.enter("econ");
        assert_eq!(traces.manager(), "econ");
        traces.enter(saved);
        assert_eq!(traces.manager(), "-");
    }
}
