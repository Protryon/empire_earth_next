//! The game's Rust bodies ee_sim calls (ee_sim cannot depend on ee_game): ee_game registers them at start
//! (`ee_rust_init`), as it does the loading progress (rmap object.rs). Unregistered (the unit tests): the defaults
//! below.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// Shared read hook into the game's single owned [`crate::World`].
pub type WorldReadHook = fn(&'static std::panic::Location<'static>, &mut dyn FnMut(&crate::World));
/// Exclusive write hook into the game's single owned [`crate::World`].
pub type WorldWriteHook = fn(&'static std::panic::Location<'static>, &mut dyn FnMut(&mut crate::World));

/// The bodies ee_game registers.
pub struct GameHooks {
    /// `gWorld.GetUnit(id)`: the unit of an id in the one world, 0 if none (ee_game rts/world.rs `g_world_unit`)
    pub world_unit: fn(u32) -> usize,
    /// `EEAfterLoad(f)`: `f` run at the loaded game's first tick, in order with the C++ fixups (ee_game physics.rs)
    pub after_load: fn(Box<dyn FnOnce() + Send>),
    /// `RTSUnit::FreeNode()` on a unit (ee_game rts/units.rs `free_node`; units unit_calls.rs: `EEUnit::FreeNode`)
    pub rts_free_node: fn(u64),
    /// `RTSUnit::Reset()` on a unit (ee_game rts/units.rs `reset`; units round 20: the hosts' `Reset()` calls)
    pub rts_reset: fn(u64),
    /// `RTSUnit::Initialize(linked)` on a unit (ee_game rts/units.rs `initialize`)
    pub rts_initialize: fn(u64, i64),
    /// `EESendGroupCommand(group, target, player id, command, queue)` (ee_game gamecpp message.rs
    /// `ee_gamecpp_msg_group_command`; units round 20: were EEGroup.cpp's)
    pub msg_group_command: fn(u64, u64, u32, i32, i32),
    /// `RTSPlayer::KillUnit(unit, false)` of the player on the unit (ee_game rts/units.rs `ee_rts_player_kill_unit`;
    /// scenario/RTS round 5: the scenario statements' kills)
    pub player_kill_unit: fn(u64, u64),
    /// The scenario manager's world statements on ee_game's exports (ee_game gamecpp scenario_world.rs; scenario/RTS
    /// round 5): the operation's answer, None for the C++ host's
    pub scenario_world: fn(*mut std::ffi::c_void, u32, &[i64]) -> Option<i64>,
    /// Shared read access to the game's single owned [`crate::World`] (for transitional callers without `&World`).
    pub world_read: WorldReadHook,
    /// Exclusive mutable access to the game's single owned [`crate::World`] (for transitional callers without `&mut World`).
    pub world_write: WorldWriteHook,
}

static HOOKS: OnceLock<GameHooks> = OnceLock::new();

thread_local! {
    /// Fallback [`crate::World`] used only when `ee_game` has not registered hooks (i.e. `ee_sim` unit tests).
    static FALLBACK_WORLD: RefCell<crate::World> = RefCell::new(crate::World::new());
}

/// Runs `f` with shared read access to the simulation's single owned [`crate::World`].
#[track_caller]
pub fn with_world<R>(f: impl FnOnce(&crate::World) -> R) -> R {
    let caller = std::panic::Location::caller();
    if let Some(h) = HOOKS.get() {
        let mut f = Some(f);
        let mut out = None;
        (h.world_read)(caller, &mut |w| {
            if let Some(cb) = f.take() {
                out = Some(cb(w));
            }
        });
        out.expect("world_read hook must invoke callback once")
    } else {
        FALLBACK_WORLD.with(|cell| f(&cell.borrow()))
    }
}

/// Runs `f` with exclusive mutable access to the simulation's single owned [`crate::World`].
#[track_caller]
pub fn with_world_mut<R>(f: impl FnOnce(&mut crate::World) -> R) -> R {
    let caller = std::panic::Location::caller();
    if let Some(h) = HOOKS.get() {
        let mut f = Some(f);
        let mut out = None;
        (h.world_write)(caller, &mut |w| {
            if let Some(cb) = f.take() {
                out = Some(cb(w));
            }
        });
        out.expect("world_write hook must invoke callback once")
    } else {
        FALLBACK_WORLD.with(|cell| f(&mut cell.borrow_mut()))
    }
}

/// Registers the game's bodies (once).
pub fn register(hooks: GameHooks) {
    let _ = HOOKS.set(hooks);
}

/// `gWorld.GetUnit(id)` (0: none, or no world registered).
pub fn world_unit(id: u32) -> u64 {
    HOOKS.get().map_or(0, |h| (h.world_unit)(id)) as u64
}

/// `EEAfterLoad(f)` (unregistered: dropped, as no game runs).
pub fn after_load(f: Box<dyn FnOnce() + Send>) {
    if let Some(h) = HOOKS.get() {
        (h.after_load)(f);
    }
}

/// `RTSUnit::FreeNode()` on `unit` (unregistered: nothing).
pub fn rts_free_node(unit: u64) {
    if let Some(h) = HOOKS.get() {
        (h.rts_free_node)(unit);
    }
}

/// `RTSUnit::Reset()` on `unit` (unregistered: nothing).
pub fn rts_reset(unit: u64) {
    if let Some(h) = HOOKS.get() {
        (h.rts_reset)(unit);
    }
}

/// `RTSUnit::Initialize(linked)` on `unit` (unregistered: nothing).
pub fn rts_initialize(unit: u64, linked: i64) {
    if let Some(h) = HOOKS.get() {
        (h.rts_initialize)(unit, linked);
    }
}

/// `EESendGroupCommand(group, target, player id, command, queue)` (unregistered: nothing).
pub fn msg_group_command(group: u64, target: u64, player_id: u32, command: i32, queue: i32) {
    if let Some(h) = HOOKS.get() {
        (h.msg_group_command)(group, target, player_id, command, queue);
    }
}

/// `player->KillUnit(unit, false)` (unregistered: nothing).
pub fn player_kill_unit(player: u64, unit: u64) {
    if let Some(h) = HOOKS.get() {
        (h.player_kill_unit)(player, unit);
    }
}

/// The scenario world statement `op` (arguments `a`, context `ctx`: a host context, an effect run for the run's
/// statements) on ee_game's exports (unregistered: None, the C++ host's).
pub fn scenario_world(ctx: *mut std::ffi::c_void, op: u32, a: &[i64]) -> Option<i64> {
    HOOKS.get().and_then(|h| (h.scenario_world)(ctx, op, a))
}

/// `EEUnitCast<T>(gWorld.GetUnit(id))` (or its `dynamic_cast`): the unit of `id` when its object is of the kind `bit`
/// (`EE_OBJECT_KIND_UNIT`, `EE_OBJECT_KIND_COMPLEX_UNIT`), else 0.
pub fn world_unit_of_kind(id: u32, bit: u32) -> u64 {
    let unit = world_unit(id);
    // SAFETY: a live world unit's RTSUnit record
    if unit != 0
        && crate::units::kinds::object_kinds_of(unsafe { (*crate::units::rec::rts(unit)).mObjectKind.mValue }) & bit
            != 0
    {
        unit
    } else {
        0
    }
}

/// `EEUnitCast<EEComplexUnit>(gWorld.GetUnit(id))`
pub fn world_complex(id: u32) -> u64 {
    world_unit_of_kind(id, crate::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT)
}

/// `dynamic_cast<EEUnit*>(gWorld.GetUnit(id))`
pub fn world_eeunit(id: u32) -> u64 {
    world_unit_of_kind(id, crate::units::kinds::EE_OBJECT_KIND_UNIT)
}

/// `GetIsLoadingScenario()`: set while a scenario file is loaded (ee_game persist_save.rs `loader_load`).
static LOADING_SCENARIO: AtomicBool = AtomicBool::new(false);

/// Sets `GetIsLoadingScenario()`'s flag (ee_game's loader).
pub fn set_loading_scenario(on: bool) {
    LOADING_SCENARIO.store(on, Ordering::Release);
}

/// `GetIsLoadingScenario()`.
pub fn loading_scenario() -> bool {
    LOADING_SCENARIO.load(Ordering::Acquire)
}
