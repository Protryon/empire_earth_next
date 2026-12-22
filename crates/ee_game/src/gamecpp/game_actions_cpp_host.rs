//! Game action storage, shared queue ownership and the gameplay command host.
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use crate::commands::game_actions::{ActionKind, EeScreensGaFields};
use core::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex};
use std::thread::ThreadId;

use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeRectangle};
use ee_base::time::{current_time, TimePoll};
use ee_net::net::{status_code, NetError};

use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::records::{self as rec};

#[derive(Debug, Default)]
pub(crate) struct ActionData {
    pub(crate) upgrade_owner: Option<UpgradeOwner>,
    // Standalone minimap commands do not have a queue identity.
    pub(crate) owner: usize,
    pub(crate) point: Ge2DPoint,
    pub edges: GeRectangle,
    poll: TimePoll,
    pub text: Vec<u8>,
    pub player_name: Vec<u8>,
    pub game_name: Vec<u8>,
    pub file_name: Vec<u8>,
    pub description: Vec<u8>,
    pub name: Vec<u8>,
    detected_name: Vec<u8>,
    players: Vec<u32>,
}

struct Entry {
    references: usize,
    payload: Option<Box<EeScreensGaFields>>,
    thread: Option<ThreadId>,
}

// Only the ownership transfer is serialized. Host calls, new posts and the final
// release can all re-enter this registry and must run without the registry lock.
static ACTIONS: Mutex<BTreeMap<usize, Entry>> = Mutex::new(BTreeMap::new());
static AVAILABLE: Condvar = Condvar::new();

/// A temporary exclusive borrow that survives a nested release of the last
/// external owner. The action returns to its slot even if dispatch unwinds.
pub(crate) struct ActionBorrow {
    // The recursion check belongs to the acquiring thread.
    thread_bound: core::marker::PhantomData<std::rc::Rc<()>>,
    id: usize,
    payload: Option<Box<EeScreensGaFields>>,
}

impl core::ops::Deref for ActionBorrow {
    type Target = EeScreensGaFields;
    fn deref(&self) -> &Self::Target {
        self.payload.as_deref().unwrap()
    }
}

impl core::ops::DerefMut for ActionBorrow {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.payload.as_deref_mut().unwrap()
    }
}

impl ActionBorrow {
    fn take(id: usize) -> Option<Self> {
        let thread = std::thread::current().id();
        let mut actions = ACTIONS.lock().unwrap();
        loop {
            let entry = actions.get_mut(&id)?;
            if let Some(payload) = entry.payload.take() {
                entry.thread = Some(thread);
                return Some(Self { id, payload: Some(payload), thread_bound: core::marker::PhantomData });
            }
            // Recursive callbacks must never alias the active mutable borrow.
            if entry.thread == Some(thread) {
                return None;
            }
            actions = AVAILABLE.wait(actions).unwrap();
        }
    }
}

impl Drop for ActionBorrow {
    fn drop(&mut self) {
        let payload = self.payload.take().unwrap();
        {
            let mut actions = ACTIONS.lock().unwrap();
            if let Some(entry) = actions.get_mut(&self.id) {
                entry.payload = Some(payload);
                entry.thread = None;
                AVAILABLE.notify_all();
                return;
            }
        }
        retire(payload);
    }
}

fn free(fields: &mut EeScreensGaFields, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    crate::commands::game_actions_ffi::free(fields, sim_world);
    #[cfg(test)]
    let _ = fields;
}

pub(crate) fn with_fields<R>(id: usize, run: impl FnOnce(&mut EeScreensGaFields) -> R) -> Option<R> {
    let mut payload = ActionBorrow::take(id)?;
    Some(run(&mut payload))
}

pub(crate) fn retain(id: usize) {
    if id == 0 {
        return;
    }
    let mut actions = ACTIONS.lock().unwrap();
    let entry = actions.get_mut(&id).expect("retaining an expired action");
    entry.references = entry.references.checked_add(1).expect("too many action references");
}

// A destructor can run inside a world edit. Retire the handle immediately,
// then finish payloads that require the simulation at the edit boundary.
// the retired fields keep the boxes their handles were made from
#[allow(clippy::vec_box)]
static RETIRED: Mutex<Vec<Box<EeScreensGaFields>>> = Mutex::new(Vec::new());

fn retire(fields: Box<EeScreensGaFields>) {
    #[cfg(not(test))]
    RETIRED.lock().unwrap().push(fields);
    #[cfg(test)]
    drop(fields);
}

pub(crate) fn finish_releases(world: &mut ee_sim::World) {
    loop {
        let pending = core::mem::take(&mut *RETIRED.lock().unwrap());
        if pending.is_empty() {
            return;
        }
        for mut fields in pending {
            free(&mut fields, world);
        }
    }
}

pub(crate) fn release_on_drop(id: usize) {
    if let Some(fields) = remove_reference(id) {
        retire(fields);
    }
}

pub(crate) fn release(id: usize, sim_world: &mut ee_sim::World) {
    if let Some(mut fields) = remove_reference(id) {
        free(&mut fields, sim_world);
    }
}

fn remove_reference(id: usize) -> Option<Box<EeScreensGaFields>> {
    if id == 0 {
        return None;
    }
    let removed = {
        let mut actions = ACTIONS.lock().unwrap();
        let entry = actions.get_mut(&id).expect("releasing an expired action");
        entry.references -= 1;
        if entry.references != 0 {
            return None;
        }
        actions.remove(&id).unwrap()
    };
    // If dispatch still holds the payload, its guard performs the final cleanup.
    AVAILABLE.notify_all();
    removed.payload
}

/// Allocate a game action with one reference owned by the caller.
pub(crate) fn ga_new(kind: ActionKind) -> usize {
    ga_new_with(kind, |_| {})
}

pub(crate) fn ga_new_with(kind: ActionKind, configure: impl FnOnce(&mut EeScreensGaFields)) -> usize {
    GameAction::new_with(kind, configure).into_handle()
}

/// One independently owned reference. A default value denotes an empty HUD slot.
#[derive(Default, Debug)]
pub(crate) struct GameAction(usize);

impl GameAction {
    pub(crate) fn new(kind: ActionKind) -> Self {
        Self::new_with(kind, |_| {})
    }

    pub(crate) fn new_with(kind: ActionKind, configure: impl FnOnce(&mut EeScreensGaFields)) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        // Never recycle an ID. A stale delayed command cannot reach a new object.
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
            .expect("action handles exhausted");
        let mut payload = Box::new(EeScreensGaFields::zeroed(kind));
        payload.data.owner = id;
        payload.data.poll = TimePoll::new(
            &ee_base::time::TIME,
            &ee_base::time::SystemClock,
            10,
            ee_base::time::TimeUnit::Milliseconds,
            false,
        );
        #[cfg(not(test))]
        crate::commands::game_actions_ffi::init(&mut payload, kind);
        let entry = Entry { references: 1, payload: Some(payload), thread: None };
        ACTIONS.lock().unwrap().insert(id, entry);
        let initial = Self(id);
        configure(&mut initial.fields());
        initial
    }

    /// Transfer this reference to an older caller that explicitly releases its ID.
    pub(crate) fn into_handle(mut self) -> usize {
        core::mem::take(&mut self.0)
    }

    pub(crate) fn handle(&self) -> usize {
        self.0
    }

    /// Another reference to the same action (an empty slot stays empty): the slot can be released or replaced
    /// meanwhile, the action lives until both are gone.
    pub(crate) fn share(&self) -> Self {
        retain(self.0);
        Self(self.0)
    }

    pub(crate) fn fields(&self) -> ActionBorrow {
        ActionBorrow::take(self.0).expect("HUD action must be available")
    }
}

impl Drop for GameAction {
    fn drop(&mut self) {
        release_on_drop(self.0);
    }
}

/// Allocates an `EEAResetAllPlayerInfo` (`EEARust(ActionKind::ResetPlayers)` with `players`).
pub(crate) fn reset_players_new(players: &[u32]) -> usize {
    ga_new_with(crate::commands::game_actions::ActionKind::ResetPlayers, |action| {
        action.data.players.extend_from_slice(players);
    }) as usize
}

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    pub(crate) use crate::civilization::civ_whole_ffi::apply_player_civilization;
    pub(crate) use crate::commands::runtime::post;
    pub(crate) use crate::menu::single_player_ffi::ee_screens_valid_name;

    pub(crate) use ee_sim::combat::cg_query::is_seen_by_for;
    pub(crate) use ee_sim::units::player_events::ee_units_events_next;
    pub(crate) use ee_sim::units::uu_fill::game::ee_units_lf_can_heal;
}

#[derive(Default)]
struct GaScratch {
    msg: Vec<u8>,
    fmt: Vec<u8>,
    addr: Vec<u8>,
}

thread_local! {
    static GA_FARMERS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static GA_SCRATCH: RefCell<GaScratch> = RefCell::new(GaScratch::default());
}

fn ga_format_s(fmt: &[u8], arg: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(fmt.len() + arg.len() + 1);
    let mut replaced = false;
    let mut idx = 0;
    while idx < fmt.len() {
        if !replaced && idx + 1 < fmt.len() && fmt[idx] == b'%' && fmt[idx + 1] == b's' {
            out.extend_from_slice(arg);
            replaced = true;
            idx += 2;
        } else {
            out.push(fmt[idx]);
            idx += 1;
        }
    }
    out.push(0);
    out
}

const fn ga_k(op: u32, field: i64) -> u32 {
    (op << 8) | (field as u32)
}

/// The editor's file cases (`EE_SCREENS_GAH_E_SPEC_QUICK`, `_SPEC_FILE_NAME`, `_WRITE`, `_SAVE_INTO`) on `file`;
/// `other` is `_SAVE_INTO`'s destination.
pub(crate) fn ga_file(
    owner: Option<&crate::sim_world::WorldCell>,
    key: u32,
    r: &mut EeScreensGaFields,
    file: ee_base::fs::FileHandle,
    other: ee_base::fs::FileHandle,
    sim_world: &mut ee_sim::World,
) -> i64 {
    use crate::commands::game_actions_host::*;
    match key {
        EE_SCREENS_GAH_E_SPEC_QUICK | EE_SCREENS_GAH_E_SPEC_FILE_NAME => {
            // The editor allocated this spec for the current save/load request.
            if file.is_null() {
                return 0;
            }
            let name = if key == EE_SCREENS_GAH_E_SPEC_QUICK {
                crate::gamecpp::persist_text::quick_save_name(r.data.name.as_slice())
            } else {
                r.data.file_name.clone()
            };
            file.with(|file| {
                if let ee_base::fs::spec::FsFileMut::Spec(spec) = file.as_file_mut() {
                    spec.file.assign_bytes(&name);
                }
            });
            0
        }
        EE_SCREENS_GAH_E_WRITE => {
            crate::gamecpp::persist_save::write_save(
                owner.expect("editor save session"),
                &r.data.file_name,
                current_time() as u32,
                file,
                sim_world,
            );
            0
        }
        EE_SCREENS_GAH_E_SAVE_INTO => {
            #[cfg(not(test))]
            file.with(|source| {
                if let Some(memory) = source.as_memory_mut() {
                    let mut dest = other;
                    let _ = memory.state_mut().save_prefixed(&mut dest);
                }
            });
            #[cfg(test)]
            let _ = other;
            0
        }
        _ => 0,
    }
}

/// `ee_screenscpp_ga` (was `EEARust.cpp`).
/// cbindgen:ignore
#[allow(unused_variables)]
pub(crate) fn ga(
    owner: Option<&'static crate::sim_world::WorldCell>,
    op: u32,
    r: &mut crate::commands::game_actions::EeScreensGaFields,
    p: usize,
    i: &mut [i64; 8],
    f: &mut [f32; 8],
    sim_world: &mut ee_sim::World,
) -> i64 {
    use crate::commands::game_actions::*;
    use crate::commands::game_actions_host::*;
    let cur_pl = || {
        rec::player_at(
            &sim_world.shared,
            crate::gamecpp::records::world_fields(&sim_world.shared).mCurrentPlayer as usize,
        )
    };
    match op {
        EE_SCREENS_GA_OP_SEND | EE_SCREENS_GAH_N_INPUT => {
            crate::gamecpp::net::global().local_input(p, 0xff).ok();
            0
        }
        EE_SCREENS_GA_OP_MESSAGE_RELEASE => {
            crate::lle::nemsg::release(p);
            0
        }
        EE_SCREENS_GA_OP_SAVED_GROUP_RESET => {
            let player = cur_pl() as u64;
            let time = rec::PhysicsStatus::sample(&sim_world.shared.clock).game_ms as u32;
            let context = super::world_stats::record_context(sim_world);
            ({
                let world = &mut *sim_world;
                context.saved_group_reset(world, player, time)
            });
            0
        }
        EE_SCREENS_GA_OP_PICK => {
            let Some(owner) = owner else { return 0 };
            let pt = [f[0], f[1]];
            crate::gamecpp::picker::pick_default_at(owner, pt, i[0] as i32, true, sim_world) as i64
        }
        EE_SCREENS_GA_OP_CAN_GATHER => {
            #[cfg(not(test))]
            {
                let Some(owner) = owner else { return 0 };
                let other = i[0] as usize;
                let can_gather = rec::read_unit_in(
                    rec::UnitKey::Handle(other),
                    |world, unit| {
                        let tile = (i64::from(unit.rts.mTileX), i64::from(unit.rts.mTileY));
                        Some(
                            ee_sim::units::eu_body::gather_class_in(
                                world,
                                (p as u64, other as u64),
                                tile,
                                (false, false),
                            )
                            .is_some(),
                        )
                    },
                    sim_world,
                )
                .expect("live unit");
                i64::from(can_gather)
            }
            #[cfg(test)]
            0
        }
        EE_SCREENS_GA_OP_CAN_HEAL => {
            #[cfg(not(test))]
            {
                i64::from(
                    owner.is_some_and(|owner| sys::ee_units_lf_can_heal(owner, p as u64, i[0] as u64, sim_world) != 0),
                )
            }
            #[cfg(test)]
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_PROTECTED) => {
            let Some(owner) = owner else { return 0 };
            let handle = if i[1] != 0 { p } else { rec::complex_of_in(p, sim_world) };
            i64::from(
                rec::try_with_unit_in(
                    handle,
                    |u| u.complex.mIsDisabled && matches!(u.complex.mDisabledReason, 0x1a | 0x1c),
                    sim_world,
                )
                .unwrap_or(false),
            )
        }
        x if x == ga_k(EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_SEEN) => {
            #[cfg(not(test))]
            {
                i64::from(
                    owner.is_some_and(|owner| sys::is_seen_by_for(owner, p as u64, cur_pl() as u64, true, sim_world)),
                )
            }
            #[cfg(test)]
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_IMPROVEMENT_LEVEL) => {
            let Some(owner) = owner else { return 0 };
            rec::read_unit_in(
                rec::UnitKey::Handle(p),
                |world, unit| {
                    let stats = ee_sim::ids::StatsHandle::opt_u64(unit.unit.mStats);
                    world.upgrade(stats)?.levels().get(i[2] as usize).copied()
                },
                sim_world,
            )
            .map_or(0, i64::from)
        }
        EE_SCREENS_GAH_P_EVENT => {
            #[cfg(not(test))]
            {
                let player = cur_pl() as u64;
                let next = ({
                    let world = &mut *sim_world;
                    ee_sim::units::player::with_player_mut_in(world, player, |player| {
                        player.events.events.as_deref_mut().and_then(sys::ee_units_events_next)
                    })
                })
                .flatten();
                let (x, y) = next.unwrap_or_default();
                i[1] = i64::from(x);
                i[2] = i64::from(y);
                i64::from(next.is_some())
            }
            #[cfg(test)]
            0
        }
        EE_SCREENS_GAH_PT_CALL => {
            let pt = ee_base::math::types::Ge2DPoint { x: f[0], y: f[1] };
            let pick = crate::gamecpp::utilities::point_tile_xy(pt, i[0] != 0, sim_world);
            i[1] = pick.tile.map_or(0, |tile| tile.as_handle() as i64);
            i[2] = i64::from(pick.position[0]);
            i[3] = i64::from(pick.position[1]);
            i64::from(pick.hit)
        }
        x if x == ga_k(EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_COUNT) => {
            crate::gamecpp::map::tile_doppelgangers(p, sim_world).len() as i64
        }
        x if x == ga_k(EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_PLAYER) => {
            let dop = crate::gamecpp::map::tile_doppelgangers(p, sim_world)[i[1] as usize];
            // Fog orders match the viewer who remembers the unit. The fish itself belongs to Gaia.
            sim_world.doppelganger(dop).map_or(0, |image| image.base.mPlayer.raw() as i64)
        }
        x if x == ga_k(EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_UNIT) => {
            let dop = crate::gamecpp::map::tile_doppelgangers(p, sim_world)[i[1] as usize];
            sim_world.doppelganger(dop).map_or(0, |image| image.base.mUnit.raw() as i64)
        }
        EE_SCREENS_GAH_FD_CLEAR => {
            GA_FARMERS.with(|v| v.borrow_mut().clear());
            0
        }
        EE_SCREENS_GAH_FD_FILL => {
            #[cfg(not(test))]
            {
                let owner = owner.expect("farm drop sites require the action session");
                let v = {
                    let world = &*sim_world;
                    ee_sim::units::uu_ffi::farm_drop_sites_in(world, p as u64)
                };
                GA_FARMERS.with(|s| s.borrow_mut().extend(v));
            }
            0
        }
        EE_SCREENS_GAH_FD_SIZE => GA_FARMERS.with(|v| v.borrow().len() as i64),
        EE_SCREENS_GAH_FD_FIRST_ID => GA_FARMERS.with(|v| {
            crate::gamecpp::records::with_unit(v.borrow()[0] as usize, |rec| rec.rts.mUnitID, sim_world) as i64
        }),
        EE_SCREENS_GAH_M_CLOSEST => {
            let pt = Ge3DPoint { x: f[0], y: f[1], z: f[2] };
            let (x, y) = crate::gamecpp::map::terrain_in(sim_world).closest_tile_to_point(pt);
            i[1] = i64::from(x);
            i[2] = i64::from(y);
            0
        }
        EE_SCREENS_GAH_FX_CREATE => {
            #[cfg(not(test))]
            {
                let pt = Ge3DPoint { x: f[0], y: f[1], z: f[2] };
                let mut handle = i[1] as u32;
                if let Some(made) = crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
                    ee_render::gfx::manager_obj::target_marker(scope.token(), p as u64, pt, i[0] as u32, sim_world)
                }) {
                    handle = made;
                }
                i[1] = i64::from(handle);
            }
            0
        }
        EE_SCREENS_GAH_FX_LOCAL => {
            #[cfg(not(test))]
            {
                ee_render::gfx::manager_obj::set_local(
                    &ee_sim::world::WorldRead::borrowed(sim_world),
                    i[2] as u32,
                    i[1] as i32,
                );
            }
            0
        }
        // ---- Sim Round 6: cases ported from Empire Earth.cpp ee_screenscpp_ga_cpp
        EE_SCREENS_GA_OP_POST => {
            #[cfg(not(test))]
            {
                assert_ne!(r.data.owner, 0, "cannot post a standalone action");
                sys::post(r.data.owner);
            }
            0
        }
        EE_SCREENS_GA_OP_ACTION => r.data.owner as i64,
        x if x == ga_k(EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_EDGES) => {
            let GeRectangle { bottom, left, right, top } = r.data.edges;
            f[..4].copy_from_slice(&[bottom, left, right, top]);
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_POLL_RUNNING) => i64::from(r.data.poll.running),
        x if x == ga_k(EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_POLL) => {
            r.data.poll.poll(&ee_base::time::TIME, &ee_base::time::SystemClock) as i64
        }
        x if x == ga_k(EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_POLL_START) => {
            r.data.poll.start(&ee_base::time::SystemClock);
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_POLL_STOP) => {
            r.data.poll.running = false;
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_VALID_NAME) => {
            #[cfg(not(test))]
            {
                let ws = if i[1] != 0 { &r.data.game_name } else { &r.data.player_name };
                i64::from(sys::ee_screens_valid_name(ws))
            }
            #[cfg(test)]
            0
        }
        EE_SCREENS_GAH_N_PLAYER_NAME => {
            gobj::set_network_name(gobj::NetworkName::Player, &r.data.player_name);
            0
        }
        EE_SCREENS_GAH_N_HOST_NAME => {
            gobj::set_network_name(gobj::NetworkName::Host, &r.data.game_name);
            0
        }
        EE_SCREENS_GAH_N_OPT_COPY => {
            let dst = rec::lobby_options_ptr(&sim_world.shared);
            let src = gobj::prefs() + gobj::SET_OPTIONS;
            crate::gamecpp::options::assign(owner.unwrap_or_else(|| rec::user_interface().owner), dst, src, sim_world);
            0
        }
        EE_SCREENS_GAH_N_SIERRA_ID => {
            gobj::set_network_name(gobj::NetworkName::Sierra, &r.data.player_name);
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_DETECTED_MATCH) => i64::from(
            r.data.description == b"EEService" && r.data.detected_name.as_slice() == r.data.game_name.as_slice(),
        ),
        EE_SCREENS_GAH_N_CLEAR_TEXT => {
            r.data.text.clear();
            0
        }
        EE_SCREENS_GAH_N_CLEAR_GAME_NAME => {
            r.data.game_name.clear();
            0
        }
        EE_SCREENS_GAH_N_CLEAR_NAME => {
            r.data.name.clear();
            0
        }
        EE_SCREENS_GAH_N_KEEP_TEXT | EE_SCREENS_GAH_N_KEEP_HUMAN | EE_SCREENS_GAH_N_KEEP_GAME_NAME => {
            use crate::civilization::profile::Text;
            let player = rec::player_at(&sim_world.shared, i[1] as usize) as u64;
            let Some(owner) = owner else { return 0 };
            match op {
                EE_SCREENS_GAH_N_KEEP_HUMAN => r.data.name = Text::Human.read(player, sim_world),
                EE_SCREENS_GAH_N_KEEP_TEXT => r.data.text = Text::Name.read(player, sim_world),
                _ => r.data.game_name = Text::Name.read(player, sim_world),
            }
            0
        }
        EE_SCREENS_GAH_E_APPLY_IMPROVEMENT => {
            #[cfg(not(test))]
            {
                let u = p;
                let (pl, ut) = rec::owner_and_type(u, sim_world).expect("live unit class");
                let ut = ut as i32;
                let owner = owner.expect("editor improvement owner");
                if let Some(refs) = ee_sim::units::player::refs_of(owner, pl as u64) {
                    refs.apply_improvement(ut, r.mImprovement as i32, i[1] != 0, sim_world);
                }
            }
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_RESET_COUNT) => r.data.players.len() as i64,
        EE_SCREENS_GAH_E_APPLY_CIV => {
            #[cfg(not(test))]
            {
                let pl_idx = r.data.players[i[1] as usize] as usize;
                let pl = rec::player_at(&sim_world.shared, pl_idx);
                sys::apply_player_civilization(owner.expect("editor civilization requires world owner"), pl, sim_world);
            }
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_SAVE) => crate::gamecpp::persist_save::save_game(
            owner.expect("editor save requires world owner"),
            &r.data.file_name,
            current_time() as u32,
            r.mFlag,
            &r.data.description,
            sim_world,
        ) as i64,
        // Quick save sets the action's name before writing the memory
        // file. Both the save header and the destination spec use it.
        EE_SCREENS_GAH_E_TEXT_NAME => {
            r.data.file_name = crate::gamecpp::persist_text::quick_save_name(&r.data.name);
            0
        }
        EE_SCREENS_GAH_N_STRING => {
            let mut s = crate::hud::hud_direct::resource_string(i[1]).unwrap_or(b"").to_vec();
            s.push(0);
            GA_SCRATCH.with(|sc| sc.borrow_mut().msg = s);
            0
        }
        EE_SCREENS_GAH_N_SHOW => {
            #[cfg(not(test))]
            {
                use crate::menu::dialog::{
                    request::{Answer, Request},
                    EE_SCREENS_DIALOG_MESSAGE,
                };
                let cb = (i[2] != 0).then(|| Answer::RestartClient(owner.expect("restart session")));
                let mut text = GA_SCRATCH.with(|sc| sc.borrow().msg.clone());
                if text.last() == Some(&0) {
                    text.pop();
                }
                crate::menu::dialog_inputs_ffi::show(EE_SCREENS_DIALOG_MESSAGE, Request::new(text, [cb, None]), true);
            }
            0
        }
        EE_SCREENS_GAH_N_PAUSE | EE_SCREENS_GAH_E_PAUSE => {
            if let Some(s) = super::net::global().server {
                crate::gamecpp::net::pause_game(s, true);
            }
            0
        }
        EE_SCREENS_GAH_N_UNPAUSE | EE_SCREENS_GAH_E_UNPAUSE => {
            if let Some(s) = super::net::global().server {
                crate::gamecpp::net::pause_game(s, false);
            }
            0
        }
        EE_SCREENS_GAH_N_CLIENT_START => {
            if let Some(c) = super::net::global().client {
                c.start_threads().ok();
            }
            0
        }
        EE_SCREENS_GAH_N_SERVER_START => {
            if let Some(s) = super::net::global().server {
                s.start_threads().ok();
            }
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_PUBLISHED) => {
            let c = super::net::global();
            i64::from(
                c.server
                    .and_then(|s| s.get(ee_net::net::ffi_server::EeNetSvGet::GameWasPublished))
                    .is_some_and(|p| p != 0),
            )
        }
        EE_SCREENS_GAH_N_FORMAT => {
            let s = crate::hud::hud_direct::resource_string(i[1]).unwrap_or(b"").to_vec();
            GA_SCRATCH.with(|sc| sc.borrow_mut().fmt = s);
            0
        }
        EE_SCREENS_GAH_N_PRINT_TEXT => {
            let arg = r.data.text.as_slice();
            GA_SCRATCH.with(|sc| {
                let mut sc = sc.borrow_mut();
                sc.msg = ga_format_s(&sc.fmt, arg);
            });
            0
        }
        EE_SCREENS_GAH_N_PRINT_GAME => {
            let arg = r.data.game_name.as_slice();
            GA_SCRATCH.with(|sc| {
                let mut sc = sc.borrow_mut();
                sc.msg = ga_format_s(&sc.fmt, arg);
            });
            0
        }
        EE_SCREENS_GAH_N_CHAT_LOG => {
            #[cfg(not(test))]
            {
                GA_SCRATCH.with(|sc| crate::gamecpp::wstr::add_chat_text(&sc.borrow().msg));
            }
            0
        }
        EE_SCREENS_GAH_N_ADDRESS_GAME => {
            let mut s = r.data.game_name.as_slice().to_vec();
            s.push(0);
            GA_SCRATCH.with(|sc| sc.borrow_mut().addr = s);
            0
        }
        EE_SCREENS_GAH_N_ADDRESS_NAME => {
            let mut s = r.data.name.as_slice().to_vec();
            s.push(0);
            GA_SCRATCH.with(|sc| sc.borrow_mut().addr = s);
            0
        }
        EE_SCREENS_GAH_N_SEARCH_OFF => {
            let c = super::net::global();
            // (stopping the search: its status is not reported)
            if let Some(s) = c.server {
                s.search_for_game(false).ok();
            } else if let Some(c) = c.client {
                c.search_for_game(false).ok();
            }
            0
        }
        EE_SCREENS_GAH_N_CONNECT => {
            let c = super::net::global();
            GA_SCRATCH.with(|sc| {
                let b = sc.borrow();
                let addr = if b.addr.is_empty() {
                    &b""[..]
                } else {
                    let end = b.addr.iter().position(|&x| x == 0).unwrap_or(b.addr.len());
                    &b.addr[..end]
                };
                // No live client: the connection fails (kErrorNotFound), so no request is sent.
                let client = c.client.ok_or(NetError::Gone);
                status_code(client.and_then(|c| c.connect_text(addr, b"EEService", b""))) as i64
            })
        }
        EE_SCREENS_GAH_N_NEW_REQUEST => {
            #[cfg(not(test))]
            {
                super::server_direct::connection_request(i[1] != 0, r.data.player_name.as_slice()) as i64
            }
            #[cfg(test)]
            0
        }
        EE_SCREENS_GAH_N_SEND_START => {
            if let Some(c) = super::net::global().client {
                c.send_start_connect_message(p).ok();
            }
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_DETECTED_COUNT) => {
            // No live client has detected nothing.
            super::net::global().client.and_then(|c| c.detected_game_count()).unwrap_or(0) as i64
        }
        x if x == ga_k(EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_DETECTED) => {
            // No live client: not found, which ends the walk over the detected games.
            let client = super::net::global().client.ok_or(NetError::Gone);
            match client.and_then(|c| c.detected_game(i[1] as u32)) {
                Ok((name, host, address)) => {
                    r.data.file_name = name;
                    r.data.description = host;
                    r.data.detected_name = address;
                    0
                }
                Err(e) => e.code() as i64,
            }
        }
        x if x == ga_k(EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_CONNECT_DETECTED) => {
            // No live client: the connection fails (kErrorNotFound), so no request is sent.
            let client = super::net::global().client.ok_or(NetError::Gone);
            status_code(client.and_then(|c| {
                c.connect_text(r.data.file_name.as_slice(), &r.data.description, r.data.detected_name.as_slice())
            })) as i64
        }
        EE_SCREENS_GAH_N_SEND_TO_SERVER => {
            if let Some(s) = super::net::global().server {
                s.set_send_to_slot_for_player(
                    crate::gamecpp::records::world_fields(&sim_world.shared).mCurrentPlayer as u8,
                    ee_net::msgid::NESlot::kSlotServer as u8,
                )
                .ok();
            }
            0
        }
        EE_SCREENS_GAH_N_WAIT_START => {
            if let Some(s) = super::net::global().server {
                s.start_waiting_for_reconnects(i[1] as u32).ok();
            }
            0
        }
        EE_SCREENS_GAH_N_MY_SLOT_NONE => {
            if let Some(c) = super::net::global().client {
                c.set_my_send_to_slot(ee_net::msgid::NESlot::kSlotNone as u8).ok();
            }
            0
        }
        EE_SCREENS_GAH_N_NEW_RECONNECT => {
            let c = super::net::global();
            let cts = c.get(ee_net::net::ffi_comms::EeNetCommsField::CtsProcessed) as i64;
            let vals = [cts, crate::gamecpp::records::world_fields(&sim_world.shared).mCurrentPlayer as i64];
            crate::lle::netrecord::new_filled(
                ee_net::msgid::NEMessageID::kNetMessageClientReconnectionRequest as u8,
                &vals,
                &[],
            ) as usize as i64
        }
        EE_SCREENS_GAH_E_SHOW_UNIT => {
            #[cfg(not(test))]
            {
                let group = crate::editor::editor_form_ffi::active_handle(
                    crate::editor::editor_form::EE_SCREENS_SEFM_GROUP
                        + crate::editor::editor_ids::EE_SCREENS_SE_EDITOR_TAB_UNITS as u32,
                );
                use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
                send_unit_event(group, UnitEvent::ShowUnit(p), sim_world);
            }
            0
        }
        key if key == EE_SCREENS_GAH_E_POST406
            || key == ga_k(EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_RESET_POST403)
            || key == ga_k(EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_RESET_POST407) =>
        {
            #[cfg(not(test))]
            {
                use crate::tech_tree::objects::{player_tree, with_tree};
                let players = &r.data.players;
                let pl_idx = players[i[1] as usize] as usize;
                let (message, epoch) = if key == ga_k(EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_RESET_POST403) {
                    (0x403, 0)
                } else {
                    let tree = player_tree(rec::player_at(&sim_world.shared, pl_idx), sim_world);
                    let epoch = with_tree(tree, |t| t.mStartEpoch as isize as usize, sim_world);
                    (if key == EE_SCREENS_GAH_E_POST406 { 0x406 } else { 0x407 }, epoch)
                };
                crate::editor::editor_selt_direct::post_editor(message, pl_idx, epoch, sim_world);
            }
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_RESUME_GROUP) => {
            #[cfg(not(test))]
            {
                crate::editor::editor_form_ffi::run_form_command(
                    crate::editor::editor_form::FormCommand::ResumeGroup,
                    sim_world,
                );
            }
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_OBJECT_SELECTION) => {
            #[cfg(not(test))]
            {
                let grp = crate::editor::editor_form_ffi::active_handle(
                    crate::editor::editor_form::EE_SCREENS_SEFM_GROUP
                        + crate::editor::editor_ids::EE_SCREENS_SE_EDITOR_TAB_TRIGGERS as u32,
                );
                if let Some(tab) = crate::editor::editor_groups_ffi::trigger_tab(grp) {
                    tab.sub_op(
                        crate::editor::editor_ids::EE_SCREENS_SE_TRIGGER_SCREEN_OBJECT as u32,
                        crate::editor::editor_object::EE_SCREENS_SEOB_UPDATE_SELECTION,
                        0,
                        0,
                        sim_world,
                    );
                }
            }
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_LOAD_TEXT) => {
            #[cfg(not(test))]
            {
                crate::editor::editor_form_ffi::set_load_text(r.data.text.as_slice());
            }
            0
        }
        EE_SCREENS_GAH_N_NEW_SERVER => {
            let name = r.data.game_name.as_slice();
            let adapter = gobj::with_settings(|p| p.mNetworkAdapter as u32);
            crate::gamecpp::session_objs::server_new(
                name,
                adapter,
                0,
                0,
                false,
                i[1] != 0,
                owner.expect("session operation requires an owner"),
            );
            0
        }
        EE_SCREENS_GAH_N_NEW_MIGRATED => {
            let adapter = gobj::with_settings(|p| p.mNetworkAdapter as u32);
            crate::gamecpp::session_objs::server_new(
                b"Migrated Server",
                adapter,
                i[1] as u32,
                i[2] as u32,
                false,
                false,
                owner.expect("session operation requires an owner"),
            );
            0
        }
        _ => 0,
    }
}

#[cfg(test)]
mod hud_action_tests {
    use super::GameAction;
    use crate::commands::game_actions::ActionKind;

    #[test]
    fn fog_target_identifies_each_viewer_of_the_same_resource() {
        use crate::commands::game_actions::{
            EeScreensGaFields, EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_PLAYER, EE_SCREENS_GA_T_DOPPEL_UNIT,
        };
        use ee_sim::units::player_objects::{HumanPlayerHandle, UnitPtrHandle};

        let mut world = ee_sim::World::new();
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        world.name_map(&mut map);
        map.reserve_tiles(1);
        let (index, key) = map.take_next_tile(0.0).unwrap();
        let tile = map.tile_by_array_index_mut(index as usize).unwrap();
        for viewer in [11, 22] {
            let mut image = ee_sim::units::obj_fields::DoppelgangerObj::default();
            image.base.mPlayer = HumanPlayerHandle::from_raw(viewer);
            image.base.mUnit = UnitPtrHandle::from_raw(33);
            tile.add_doppelganger(world.register_doppelganger(image));
        }
        world.install_map(map);

        let mut fields = EeScreensGaFields::zeroed(ActionKind::MouseClick);
        let mut read = |field, slot| {
            let mut args = [0; 8];
            args[1] = slot;
            super::ga(
                None,
                super::ga_k(EE_SCREENS_GA_OP_TILE, field),
                &mut fields,
                key as usize,
                &mut args,
                &mut [0.; 8],
                &mut world,
            )
        };
        for (slot, viewer) in [(0, 11), (1, 22)] {
            assert_eq!(read(EE_SCREENS_GA_T_DOPPEL_PLAYER, slot), viewer);
            assert_eq!(read(EE_SCREENS_GA_T_DOPPEL_UNIT, slot), 33);
        }
    }

    #[test]
    fn quick_save_sets_the_destination_for_named_and_toolbar_actions() {
        let sim_world = &mut ee_sim::World::new();
        use crate::commands::game_actions::{ActionKind, EeScreensGaFields};
        use crate::commands::game_actions_host::EE_SCREENS_GAH_E_TEXT_NAME;
        let mut fields = EeScreensGaFields::zeroed(ActionKind::EditorQuick);
        for (name, expected) in [("gate", "EEQuickSavegate"), (".scn", "EEQuickSave.scn")] {
            fields.data.name = name.as_bytes().to_vec();
            super::ga(None, EE_SCREENS_GAH_E_TEXT_NAME, &mut fields, 0, &mut [0; 8], &mut [0.; 8], sim_world);
            assert_eq!(fields.data.file_name, expected.as_bytes());
        }
    }

    #[test]
    fn dispatch_reads_the_queued_payload_and_never_invents_a_parent_for_standalone_fields() {
        let sim_world = &mut ee_sim::World::new();
        use crate::commands::game_actions::*;
        let slot = GameAction::new(ActionKind::Scroll);
        let address = slot.handle();
        let mut f = [0.; 8];
        let mut query = |op, r: &mut EeScreensGaFields| super::ga(None, op, r, 0, &mut [0; 8], &mut f, sim_world);
        assert_eq!(query(EE_SCREENS_GA_OP_ACTION, &mut slot.fields()) as usize, address);
        let mut standalone = EeScreensGaFields::zeroed(ActionKind::MiniMap);
        assert_eq!(query(EE_SCREENS_GA_OP_ACTION, &mut standalone), 0);
        slot.fields().data.edges = super::GeRectangle { left: 4., top: 7., right: 9., bottom: 11. };
        query(super::ga_k(EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_EDGES), &mut slot.fields());
        assert_eq!(f[..4], [11., 4., 9., 7.]);
    }

    #[test]
    fn nested_release_keeps_active_fields_live_and_never_recycles_the_handle() {
        let sim_world = &mut ee_sim::World::new();
        let id = super::ga_new(ActionKind::Build);
        super::with_fields(id, |fields| {
            assert!(super::with_fields(id, |_| ()).is_none());
            super::release(id, sim_world);
            assert!(super::with_fields(id, |_| ()).is_none());
            fields.mTechnology = 99;
            assert_eq!(fields.mTechnology, 99);
        })
        .unwrap();
        let replacement = GameAction::new(ActionKind::Build);
        assert_ne!(replacement.handle(), id);
        assert!(super::with_fields(id, |_| ()).is_none());
    }

    #[test]
    fn pending_command_observes_the_completed_payload_even_after_its_producer_releases_it() {
        let sim_world = &mut ee_sim::World::new();
        let owner = GameAction::new(ActionKind::Build);
        let mut fields = owner.fields();
        let id = owner.handle();
        super::retain(id);
        let (posted, ready) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let sim_world = &mut ee_sim::World::new();
            posted.send(()).unwrap();
            let value = super::with_fields(id, |r| r.mTechnology);
            super::release(id, sim_world);
            value
        });
        ready.recv().unwrap();
        drop(owner);
        fields.mTechnology = 37;
        drop(fields);
        assert_eq!(worker.join().unwrap(), Some(37));
        assert!(super::with_fields(id, |_| ()).is_none());
    }

    #[test]
    fn unwinding_restores_the_payload_without_poisoning_the_registry() {
        let slot = GameAction::new(ActionKind::Build);
        let result = std::panic::catch_unwind(|| {
            super::with_fields(slot.handle(), |r| {
                r.mTechnology = 73;
                panic!("interrupted command");
            });
        });
        assert!(result.is_err());
        assert_eq!(slot.fields().mTechnology, 73);
    }

    #[test]
    fn replacing_and_releasing_a_slot_preserves_a_queued_action() {
        let mut slot = GameAction::new(ActionKind::Build);
        slot.fields().mTechnology = 47;
        super::retain(slot.handle());
        let queued = GameAction(slot.0);
        slot = GameAction::new(ActionKind::Scroll);
        assert_ne!(slot.handle(), queued.handle());
        assert_eq!(slot.fields().mKind, ActionKind::Scroll);
        assert_eq!(queued.fields().mKind, ActionKind::Build);
        drop(core::mem::take(&mut slot));
        assert_eq!(slot.handle(), 0);
        assert_eq!(queued.fields().mTechnology, 47);
    }
}

/// Retain the session that took the unit reference until the action frees it.
pub(crate) struct UpgradeOwner(pub &'static crate::sim_world::WorldCell);

impl std::fmt::Debug for UpgradeOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UpgradeOwner")
    }
}

#[cfg(test)]
#[path = "pick_reference_tests.rs"]
mod pick_reference_tests;
