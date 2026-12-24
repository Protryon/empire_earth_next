//! Game operations for the in-process fixture. [`Call::run`] dispatches each [`EeFixtureCall`]
//! to the compound operations or the direct Rust game host. The fixture reads the exposed
//! world fields through the views in ee_sim::world.

use std::sync::atomic::{AtomicBool, Ordering};

/// The operations (`EeFixtureCall::op`). The arguments and answers of each are documented on it: `h`/`h2` handles,
/// `i` and `f` numbers in and out. The builder owns input text and IDs, and the answer owns its sink.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeFixtureOp {
    /// the platform switch i0 (0 the seed, 1 no human defeat, 2 the port offset) set to i1
    SetSwitch = 1,
    /// the debug output and the fault handler (EETestFixtureConfigure's), or with i0 = 1 the game's test hooks
    Install,
    /// the harness clock: i0/i1 its factor, i2 PlatTimeMilliseconds
    Clock,
    /// the window -> 1 (i0, i1 its size in the game's pixels), 0 none
    Window = 6,
    /// the chat log's test line -> 1, 0 no user interface
    Chat = 10,
    /// the pointer set to (f0, f1) under the input lock -> 1 and (f0, f1) where it is now, 0 no mouse
    MouseSet,
    /// the pointer put back at (f0, f1) under the input lock when it is elsewhere -> 1 put back, 0 there, -1 no mouse
    MouseFix,
    /// the keyboard's Shift and Control -> 0 none, 1 Shift alone, 2 anything else
    Modifiers = 14,
    /// the game view's rectangle: f0 left, f1 top, f2 right, f3 bottom
    ViewRect = 17,
    /// a game message sent as local input (a UI action): i0 0 EEMSelectTheseUnits(ids), 1 EEMKillUnit(0),
    /// 2 EEMPathTo(f0, f1), 3 EEMStopActiveGroup
    Post,
    /// EEACenterCamera on tile (i0, i1)
    CenterCamera,
    /// the physics -> 1 and i0 its game time, i1 its ticks done, i2 game over, i3 average work ms, i4 ticks/sec, 0 none
    Physics = 22,
    /// the communications -> 1 and i0 the CTs processed, i1 the last received, i2 paused, i3 multiplayer, 0 none
    Comms,
    /// the camera -> 1 with a map: f0..f2 its focus, f3, f4 its move's end, f5 its zoom, i0 its mode, i1 the map's
    /// size, i2 and i3 whether the focus and the end are points of the terrain mesh; 0 no map
    Camera,
    /// the local player's active group's unit ids into the sink -> 1, 0 no player or group
    ActiveGroup,
    /// player h's GetUnit(i0) -> its handle (0 none)
    PlayerUnit,
    /// unit h's CanDelete()
    CanDelete,
    /// the picker's unit at (f0, f1) with resource preference i0 -> its id, -1 none
    Pick,
    /// EEPointUnitOrTile at (f0, f1) on a tile the local player sees -> 1 and its world point (f0, f1, f2), 0
    PointTile,
    /// unit h's DistanceSquared3D to (f0, f1, f2) -> f0
    Distance,
    /// the continents let unit h reach tile (i0, i1)
    CanGetTo = 32,
    /// unit h's class has the action kActionGetNextPatrolPoint
    PatrolAction = 34,
    /// unit h's nearest town's patrol route: its point nearest the unit -> the point's id and h2 the route, -1 none
    NearestRoute,
    /// goal h -> its kind; i0 the class (0 gather, 1 location, 2 attack, 3 ground, 4 patrol, 5 build, 6 explore,
    /// 7 other), i1 its target's id (-1: none), h2 its target's handle or its patrol group, (f0, f1) its point
    Goal,
    /// unit h's last queued goal -> its handle (0: none)
    LastQueued,
    /// unit h's citizen build queue's units (handles) into the sink
    BuildQueue,
    /// the lobby's command `s` (seq i0) posted to its loop -> 1, 0 the lobby is not open
    LobbyPost = 44,
    /// the lobby's last snapshot into the sink (a new one asked for) -> 1, 0 the lobby is not open
    LobbySnapshot,
    // ---- the compound operations' finer ones (compound.rs; one C++ statement each: EETestFixture.cpp names each
    // one's call)
    FxMousePresent = 58,
    FxMouseX = 61,
    FxMouseY,
    FxModifierState,
    FxShiftModifier,
    FxViewSide = 69,
    /// the messages Post sends (a new EEMRecord each)
    FxCenterCameraAt,
    FxCommsPresent = 76,
    FxCommsValue,
    FxMapSize,
    FxActiveGroup,
    FxGroupUnitCount,
    FxGroupUnit,
    FxPickUnit,
    FxPointUnitOrTile,
    FxTileSeenByLocal,
    FxNearestTown,
    FxTownPatrolGroup,
    FxUnitPatrolGroup,
    FxGoalKind,
    FxGoalGatherResource,
    FxGoalAttackTarget,
    FxGoalPatrolTarget,
    FxGoalPatrolGroup,
    FxGoalLocationAt,
    FxGoalGroundAt,
    FxBuildQueueSize,
    FxBuildQueueAt,
    // ---- the lobby's walk (lobby.rs)
    /// the lobby is open (EEIsLobbyOpen)
    FxLobbyOpen = 106,
}

/// One call's arguments and answers (see [`EeFixtureOp`]).
#[derive(Clone, Copy, Debug)]
pub struct EeFixtureCall {
    pub op: EeFixtureOp,
    pub h: u64,
    pub h2: u64,
    pub i: [i64; 6],
    pub f: [f32; 6],
}

/// The texts and ids a call answers with.
#[derive(Debug, Default)]
pub struct EeFixtureSink {
    pub texts: Vec<Vec<u8>>,
    pub ids: Vec<i64>,
}

static CONFIGURED: AtomicBool = AtomicBool::new(false);

/// Marks the fixture host configured (EETestFixtureConfigure calls this, first).
pub fn mark_configured() {
    CONFIGURED.store(true, Ordering::Release);
}

/// A call's answer: its result, the call (its `i`, `f` and `h2` out) and the sink.
pub struct Answer {
    pub result: i64,
    pub call: EeFixtureCall,
    pub sink: EeFixtureSink,
}

impl Answer {
    pub fn i(&self, k: usize) -> i64 {
        self.call.i[k]
    }
    pub fn f(&self, k: usize) -> f32 {
        self.call.f[k]
    }
}

/// A call being built.
pub struct Call {
    call: EeFixtureCall,
    text: String,
    ids: Vec<i32>,
}

impl Call {
    pub fn new(op: EeFixtureOp) -> Call {
        Call { call: EeFixtureCall { op, h: 0, h2: 0, i: [0; 6], f: [0.0; 6] }, text: String::new(), ids: Vec::new() }
    }
    pub fn h(mut self, h: u64) -> Call {
        self.call.h = h;
        self
    }
    pub fn h2(mut self, h: u64) -> Call {
        self.call.h2 = h;
        self
    }
    pub fn i(mut self, values: &[i64]) -> Call {
        self.call.i[..values.len()].copy_from_slice(values);
        self
    }
    pub fn f(mut self, values: &[f32]) -> Call {
        self.call.f[..values.len()].copy_from_slice(values);
        self
    }
    pub fn s(mut self, text: &str) -> Call {
        self.text = text.replace('\0', "");
        self
    }
    pub fn ids(mut self, ids: &[i64]) -> Call {
        // SelectTheseUnits uses the low 32 bits of each unit ID on the wire.
        self.ids = ids.iter().map(|&id| id as i32).collect();
        self
    }
    /// The call made (0 and nothing answered when no host is registered: a unit test).
    pub fn run(mut self, fixture_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> Answer {
        let mut sink = EeFixtureSink::default();
        let result = if CONFIGURED.load(Ordering::Acquire) {
            super::compound::run(fixture_owner, &mut self.call, &self.text, &self.ids, &mut sink, sim_world)
                .or_else(|| crate::test_fixture::fixture_direct(fixture_owner, &mut self.call, sim_world))
                .unwrap_or(0)
        } else {
            0
        };
        Answer { result, call: self.call, sink }
    }
    /// The call made, its result only.
    pub fn go(self, fixture_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> i64 {
        self.run(fixture_owner, sim_world).result
    }
}

/// A text line to stderr through the C library's stream (the C++ fixture's `fputs(.., stderr)` and `fflush`).
pub fn stderr(text: &str) {
    #[cfg(not(test))]
    crate::sim_driver::stdio::write(2, text.as_bytes(), true);
    #[cfg(test)]
    eprint!("{text}");
}

/// The process's `exit(code)` (its handlers and the streams' flush run, as the C++ fixture's call).
pub fn exit(code: i32) -> ! {
    crate::game_log::finish();
    std::process::exit(code)
}

/// Fixtures are inactive before configuration and between worlds.
pub(super) fn world_ready() -> bool {
    CONFIGURED.load(Ordering::Acquire) && crate::sim_world::is_lock_ready()
}

pub const EE_FIXTURE_STATE_PHYSICS: i64 = 1;
pub const EE_FIXTURE_STATE_MAP: i64 = 2;
pub const EE_FIXTURE_STATE_LOCK: i64 = 4;
pub const EE_FIXTURE_STATE_MOUSE: i64 = 8;
pub const EE_FIXTURE_STATE_KEYBOARD: i64 = 16;
pub const EE_FIXTURE_STATE_UI: i64 = 32;
pub const EE_FIXTURE_STATE_LOBBY: i64 = 64;
pub const EE_FIXTURE_STATE_UI_MANAGER: i64 = 128;

/// The state bits: 1 session physics, 2 the map, 4 the world's lock, 8 gMouse, 16 gISKeyboard, 32 gUserInterface, 64 the
/// lobby open, 128 registered UI manager (0 in a unit test).
pub fn state(fixture_owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> i64 {
    #[cfg(not(test))]
    {
        let bit = |on: bool, b: i64| if on { b } else { 0 };
        let (map, lock_ready) = crate::sim_driver::sim_host::world_map_and_lock(sim_world);
        let keyboard = crate::input::input_direct::ui_has_keyboard();
        bit(fixture_owner.try_physics().is_some(), EE_FIXTURE_STATE_PHYSICS)
            | bit(map.is_some(), EE_FIXTURE_STATE_MAP)
            | bit(lock_ready, EE_FIXTURE_STATE_LOCK)
            | bit(fixture_owner.mouse.present(), EE_FIXTURE_STATE_MOUSE)
            | bit(keyboard, EE_FIXTURE_STATE_KEYBOARD)
            | bit(crate::ui_runtime::ui_objects::ui().is_some(), EE_FIXTURE_STATE_UI)
            | bit(Call::new(EeFixtureOp::FxLobbyOpen).go(fixture_owner, sim_world) != 0, EE_FIXTURE_STATE_LOBBY)
            | bit(crate::ui_runtime::ui_objects::manager().is_some(), EE_FIXTURE_STATE_UI_MANAGER)
    }
    #[cfg(test)]
    {
        let _ = (fixture_owner, sim_world);
        0
    }
}

/// The fixture's input event kinds: a key's press and release, a mouse button's, the wheel.
pub const EE_FIXTURE_KEY_DOWN: i64 = 0;
pub const EE_FIXTURE_KEY_UP: i64 = 1;
pub const EE_FIXTURE_MOUSE_DOWN: i64 = 2;
pub const EE_FIXTURE_MOUSE_UP: i64 = 3;
pub const EE_FIXTURE_MOUSE_WHEEL: i64 = 4;

/// A platform event: a key's (its scan code) or a mouse button's (1 left, 3 right).
pub fn input(kind: i64, code: i64) {
    input_event(kind, code, 0.0);
}

/// A mouse button (1 left, 3 right) pressed or released where the pointer is, routed as the window pump does: the top
/// screen first (a button of the HUD), else the game. An event given straight to the game would clear the selection
/// under a command button.
pub fn mouse_button(button: i64, down: bool) {
    use iced_core::mouse::{Button, Event};
    let of = if button == 3 { Button::Right } else { Button::Left };
    let event = if down { Event::ButtonPressed(of) } else { Event::ButtonReleased(of) };
    if !crate::iced_ui::offer_mouse(iced_core::Event::Mouse(event)) {
        input(if down { EE_FIXTURE_MOUSE_DOWN } else { EE_FIXTURE_MOUSE_UP }, button);
    }
}

/// `ISHandleEvent` of a platform event of `kind` (`EE_FIXTURE_KEY_DOWN` ..): a key's scan code, a button, or the
/// wheel's notches (was the C++ host's Input).
pub fn input_event(kind: i64, code: i64, wheel: f32) {
    use ee_base::input::DeviceEvent;
    let event = match kind {
        EE_FIXTURE_KEY_DOWN | EE_FIXTURE_KEY_UP => {
            DeviceEvent::Key { scan_code: code as u32, down: kind == EE_FIXTURE_KEY_DOWN }
        }
        EE_FIXTURE_MOUSE_DOWN | EE_FIXTURE_MOUSE_UP => DeviceEvent::MouseButton {
            button: code as u32,
            down: kind == EE_FIXTURE_MOUSE_DOWN,
            shift: ee_base::input::system::keyboard_modifiers() & 1 != 0,
        },
        EE_FIXTURE_MOUSE_WHEEL => DeviceEvent::MouseWheel(wheel),
        _ => panic!("fixture input event {kind}"),
    };
    ee_base::input::system::handle_event(event);
}

/// The pointer to (x, y) under the input lock -> where it is now (None: no mouse).
pub fn mouse_set(
    fixture_owner: &crate::sim_world::WorldCell,
    x: f32,
    y: f32,
    sim_world: &mut ee_sim::World,
) -> Option<(f32, f32)> {
    let a = Call::new(EeFixtureOp::MouseSet).f(&[x, y]).run(fixture_owner, sim_world);
    (a.result != 0).then(|| (a.f(0), a.f(1)))
}

pub fn ui_update() {
    crate::ui_runtime::ui_objects::request_input_update();
}

pub fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_owns_clean_command_text_and_wire_ids() {
        let command = String::from("hello\0 player");
        let call = Call::new(EeFixtureOp::LobbyPost).s(&command);
        drop(command);
        assert_eq!(call.text, "hello player");
        let call = Call::new(EeFixtureOp::Post).ids(&[-1, i64::from(u32::MAX), 0x1_0000_0002]);
        assert_eq!(call.ids, [-1, -1, 2]);
    }
}
