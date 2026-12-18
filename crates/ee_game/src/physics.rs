//! The physics thread's own bodies (`EEPhysics`, world lane round 1): the tick, the input queue's drain, the
//! out-of-synch checksum and its dump, the unit swaps, the civilization and resource timers, the weather, the
//! messages, the autosave and the timing. Game core round 27: the object is Rust's ([`EePhysicsObject`], ee/EEPhysics.h
//! its view; EEPhysics.cpp is gone), and each call a body makes on another object is one operation ([`EePhysCpp`])
//! answered in Rust by `answers`.
//!
//! The saved block (`EeUnitsPhysicsSaved`, the record `EEPhysics` derives from) is read and written in place; a
//! read or write is never held across a call back into the C++. Every C++ call that writes a capture record (the
//! unit store check, the world view check, the executed message, the UI fixture's hook) is made in the C++'s place and
//! order, and so is every random draw (RUST_PLAN 2.1).

// the C++'s own casts (`long` and `unsigned long` are 32-bit here, 64-bit on LP64)
#![allow(
    clippy::unnecessary_cast,
    clippy::excessive_precision,
    clippy::collapsible_if,
    clippy::neg_cmp_op_on_partial_ord
)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::rts::physics::{Plain, Slot};

use ee_sim::netmsg::bodies::DaylightCommand;
use ee_sim::units::game_over::{VictoryCheck, VictoryEvent};
use ee_sim::units::physics_tick::{CivNotice, CivTimer, PhysicsTick};
use ee_sim::units::tick_driver::{CivilizationInputs, PathStep, TickDriver, TickLog, WeatherManager, WeatherStep};

#[cfg(test)]
use ee_base::math::transform::RotationOrder;
#[cfg(test)]
use ee_base::math::types::{GeTransformation, GeVector};
use ee_base::time::{current_time, TimeOfDay};
use ee_sim::units::group_obj::PlayerGroups;
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;

use crate::gamecpp as gc;
use crate::sim_world::WorldScope;
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_sim::world::view::WorldView;

/// `EEPhysics`' own members after its two records (game core round 27: the class is a Rust allocation,
/// [`EePhysicsObject`]; EEPhysics.cpp is gone). The session owns its random stream.
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Default)]
pub struct EePhysicsMembers {
    /// the save and load requests' lock (an ee_base `ReentrantMutex`)
    mSaveGameLock: Slot<ee_base::ts::ReentrantMutex>,
    /// the user-input messages executed (Init clears it; part of the out-of-synch checksum)
    pub mInputMessagesProcessed: Plain<i32>,
    /// GetOutOfSynchChecksum's last result (written, never read)
    pub mLastOutOfSynchChecksum: Plain<u32>,
    /// the queued save and load requests (Rust's: [`Lists`]; were two `std::vector`s)
    mLists: std::sync::Mutex<Lists>,
    /// Wall-time reporting belongs to the worker issuing local input.
    report: std::sync::Mutex<Option<Report>>,
    restart: TimerRestart,
}

/// A start message can arrive while the network thread holds its send
/// locks and waits for the timer. Only the last timestamp matters until
/// a tick or transfer uses it. Offset by one to retain both 0 and MAX.
#[derive(Default)]
struct TimerRestart(AtomicU64);

impl TimerRestart {
    fn submit(&self, now: u32) {
        self.0.store(u64::from(now) + 1, Ordering::Release);
    }

    #[cfg(test)]
    fn pending(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    fn discard(&self) {
        self.0.store(0, Ordering::Release);
    }

    fn take(&self) -> Option<i32> {
        self.0.swap(0, Ordering::AcqRel).checked_sub(1).map(|now| now as i32)
    }
}

/// The RTS fields remain the prefix. The worker observes the timing published by its own World.
#[repr(C)]
pub struct EePhysicsObject {
    pub rts: crate::rts::physics::EeRtsPhysicsFields,
    pub shared: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    pub members: EePhysicsMembers,
    pub(crate) owner: &'static crate::sim_world::WorldCell,
}

#[cfg(test)]
impl Default for EePhysicsObject {
    fn default() -> Self {
        Self {
            owner: crate::sim_world::cell(),
            shared: Default::default(),
            rts: Default::default(),
            members: Default::default(),
        }
    }
}

/// The physics' queues: the save and load requests (`NEMessage*`, referenced; under `mSaveGameLock`).
#[cfg_attr(test, allow(dead_code))] // (the tests run no physics)
#[derive(Default)]
struct Lists {
    load_save: Vec<P>,
}

/// The physics' session (a clone: held across calls that can reenter the physics).
#[cfg_attr(test, allow(dead_code))] // (the tests run no physics)
fn session(p: P) -> std::sync::Arc<ee_sim::world::game_hooks::SharedWorld> {
    crate::gamecpp::records::with_physics(p, |o| o.shared.clone())
}

/// The physics' game owner.
#[cfg_attr(test, allow(dead_code))] // (the tests run no physics)
fn owner(p: P) -> &'static crate::sim_world::WorldCell {
    crate::gamecpp::records::with_physics(p, |o| o.owner)
}

/// The save-game lock (a clone of its `Arc`, so that a guard borrows no physics member).
#[cfg_attr(test, allow(dead_code))] // (the tests run no physics)
fn save_lock(p: P) -> std::sync::Arc<ee_base::ts::ReentrantMutex> {
    crate::gamecpp::records::with_physics(p, |o| o.members.mSaveGameLock.get()).expect("live save lock")
}

/// The queued load and save requests, for one operation.
#[cfg_attr(test, allow(dead_code))] // (the tests run no physics)
fn with_lists<R>(p: P, f: impl FnOnce(&mut Lists) -> R) -> R {
    crate::gamecpp::records::with_physics(p, |o| f(&mut o.members.mLists.lock().unwrap_or_else(|e| e.into_inner())))
}

impl EePhysicsObject {
    /// A save and a tick both serialize the input take with the snapshot.
    /// A load already owns the destination and calls timing_snapshot_in.
    fn timing_snapshot(&self, sim_world: &mut ee_sim::World) -> Result<EeUnitsPhysicsSaved, i32> {
        {
            let world = &mut *sim_world;
            self.timing_snapshot_in(world)
        }
    }

    fn timing_snapshot_in(&self, world: &mut ee_sim::World) -> Result<EeUnitsPhysicsSaved, i32> {
        if !std::sync::Arc::ptr_eq(&self.shared, &world.shared) {
            return Err(ee_base::fs::Error::Failed.code());
        }
        Ok(world.physics_snapshot(self.members.restart.take()))
    }

    fn install_loaded_clock(&self, world: &mut ee_sim::World, loaded: EeUnitsPhysicsSaved) -> Result<(), i32> {
        if !std::sync::Arc::ptr_eq(&self.shared, &world.shared) {
            return Err(ee_base::fs::Error::Failed.code());
        }
        // Commit even on a short read. A start during RTS I/O is
        // superseded by this commit. A later start remains pending.
        self.members.restart.discard();
        world.install_legacy_physics(loaded);
        Ok(())
    }

    fn reset_clock(&self, world: &mut ee_sim::World, start: i32, previous: i32) -> bool {
        if !std::sync::Arc::ptr_eq(&self.shared, &world.shared) {
            return false;
        }
        self.members.restart.discard();
        world.reset_physics(start, previous);
        true
    }

    /// The worker has finished and the global has been cleared. Release the save
    /// lock before the engine's thread and events, then drop the owned queues.
    pub(crate) fn destroy(self: Box<Self>, sim_world: &mut ee_sim::World) {
        if std::sync::Arc::ptr_eq(&self.shared, &self.owner.shared()) {
            let _guard = gc::WorldReadGuard::acquire();
            ee_sim::World::retire_clock(sim_world);
        } else {
            // A detached physics object must not clear another world's pending load.
            self.shared.clock.retire_detached();
        }
        self.members.mSaveGameLock.set(None);
        #[cfg(not(test))]
        crate::rts::physics::physics_destruct(core::ptr::from_ref(&*self).expose_provenance());
        // Keep the original allocation alive through the native teardown call.
        drop(self);
    }
}

/// Construct the thread and events first, then initialize save state and start the loop.
pub(crate) fn new_physics(
    owner: &'static crate::sim_world::WorldCell,
    shared: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    graphics: usize,
    timer: Option<std::sync::Arc<ee_base::time::Timer>>,
    sim_world: &mut ee_sim::World,
) -> *mut EePhysicsObject {
    let p = Box::into_raw(Box::new(EePhysicsObject {
        owner,
        shared,
        rts: Default::default(),
        members: Default::default(),
    }));
    #[cfg(not(test))]
    crate::rts::physics::physics_construct(
        p as usize,
        crate::rts::physics::PhysicsConfig {
            graphics,
            timer,
            default_ticks_per_second: 1,
            priority: ee_base::ts::ThreadPriority::TimeCritical,
        },
        sim_world,
    );
    #[cfg(test)]
    let _ = (graphics, timer);
    ee_physics_construct(p.cast(), sim_world);
    p
}

/// The physics' calls on other objects (p: the `EEPhysics`, or the object a call names), answered in Rust by
/// [`answers`] (each arm names the C++ statement it was).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EePhysCpp {
    // ---- the physics (p: the EEPhysics)
    /// `TSScheduler::CreateCriticalSection(mSaveGameLock) == keseOK`
    CreateSaveLock = 1,
    /// `mStartThreadMainLoop->Set()`
    StartMainLoop,
    InputMessages,
    SetInputMessages,
    SetLastChecksum,
    /// `mThread != NULL ? mThread->Post(a0, NULL, NULL, true) : 0`
    ThreadPost,
    LoadSaveCount,
    LoadSaveAt,
    LoadSaveSetNull,
    LoadSaveClear,
    LoadSavePush,
    // ---- the communications
    /// `gCommunications != NULL && gCommunications->IsServer()`
    ProcessLocalInput,
    LogResponse,
    PauseGame,
    // ---- the other systems
    /// `new UWideString`
    /// `gResource->GetString(a0, *(UWideString*)p)`
    /// `gUserInterface->AddChatLogEntry(*(UWideString*)p, 0)`
    IsMainGameForm,
    OptionsButtonBlink,
}

use EePhysCpp as O;

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    pub use super::answers::ee_physcpp;
    // the engine's part (rts physics.rs: the original's RTSPhysics bodies)
    pub use crate::rts::physics::{physics_handle_message, physics_load, physics_save, physics_set_speed};
    // the game's Rust the C++ cases called (not built in the tests)
    pub(super) use crate::screens::area_effect_ffi::record_area_tick;
    pub use crate::screens::civ_whole_ffi::ee_screens_cb_set_blinking;
    pub(super) fn check_store(
        owner: &crate::sim_world::WorldCell,
        at: u64,
        tick: Option<u32>,
        sim_world: &mut ee_sim::World,
    ) {
        let publish = {
            let w = &mut *sim_world;
            ee_sim::units::us_check::game::check_store(w, at, tick)
        };
        crate::sim_world::check_capture(&owner.shared.recording, publish());
    }
}

/// The physics' calls, answered in Rust (game core round 27: were EEPhysics.cpp's `ee_physcpp` cases, one C++
/// statement each; each arm names the statement it replaces).
#[cfg(not(test))]
mod answers {
    use super::{with_lists, EePhysCpp, P};
    use crate::gamecpp as gc;
    use crate::gamecpp::records::with_physics;
    use ee_base::ts;

    pub fn ee_physcpp(op: EePhysCpp, p: usize, a: &[i64; 6]) -> i64 {
        use EePhysCpp as O;
        match op {
            // TSScheduler::CreateCriticalSection(mSaveGameLock) == keseOK
            O::CreateSaveLock => {
                with_physics(p, |o| {
                    o.members.mSaveGameLock.set(Some(std::sync::Arc::new(ts::ReentrantMutex::default())))
                });
                1
            }
            // mStartThreadMainLoop->Set()
            O::StartMainLoop => {
                with_physics(p, |o| o.rts.mStartThreadMainLoop.get()).expect("physics start event").set();
                0
            }
            O::InputMessages => with_physics(p, |o| o.members.mInputMessagesProcessed.get()) as i64,
            O::SetInputMessages => {
                with_physics(p, |o| o.members.mInputMessagesProcessed.set(a[0] as i32));
                0
            }
            O::SetLastChecksum => {
                with_physics(p, |o| o.members.mLastOutOfSynchChecksum.set(a[0] as u32));
                0
            }
            // The first payload identifies a HUD dialog. Other posts default to zero.
            O::ThreadPost => {
                if let Some(thread) = with_physics(p, |o| o.rts.mThread.get()) {
                    thread.post(a[0] as u32, a[1] as usize, 0, true);
                }
                0
            }
            O::LoadSaveCount => with_lists(p, |l| l.load_save.len()) as i64,
            O::LoadSaveAt => with_lists(p, |l| l.load_save[a[0] as usize]) as i64,
            O::LoadSaveSetNull => {
                with_lists(p, |l| l.load_save[a[0] as usize] = 0);
                0
            }
            O::LoadSaveClear => {
                with_lists(p, |l| l.load_save.clear());
                0
            }
            O::LoadSavePush => {
                with_lists(p, |l| l.load_save.push(a[0] as P));
                0
            }
            // gCommunications->ProcessLocalUserInput(message, slot)
            O::ProcessLocalInput => i64::from(gc::net::input_status(gc::net::global().local_input(p, a[0] as u8))),
            // SERVER->LogResponse(message)
            O::LogResponse => {
                if let Some(s) = gc::net::global().server {
                    // (a freed server owes no response)
                    s.log_response(p).ok();
                }
                0
            }
            // SERVER->PauseGame()
            O::PauseGame => {
                if let Some(s) = gc::net::global().server {
                    // (a freed server has no game to pause)
                    s.pause_game(true).ok();
                }
                0
            }
            // gUIManager->GetCurrentForm() != NULL && its kind is the main game form's
            O::IsMainGameForm => i64::from(crate::screens::civ_direct::current_form_is_main_game()),
            // ((UIBlinkingButton*)gUIManager->GetMainGameForm()->GetControl(kMainGameIngameOptions))->SetIsBlinking(true)
            O::OptionsButtonBlink => {
                crate::screens::ui_direct::options_button_blink();
                0
            }
        }
    }
}

/// The tests run no C++: a call is a bug of the test.
#[cfg(test)]
mod sys {
    use super::EePhysCpp;
    pub fn ee_physcpp(op: EePhysCpp, _: usize, _: &[i64; 6]) -> i64 {
        panic!("no C++ in the tests ({op:?})")
    }
    pub fn physics_handle_message(_: usize, _: u32) {
        panic!("no engine in the tests")
    }
    pub fn physics_load(_: usize, _: usize, _: &mut ee_sim::World) -> i32 {
        panic!("no engine in the tests")
    }
    pub fn physics_save(_: usize, _: usize) -> i32 {
        panic!("no engine in the tests")
    }
    pub(super) fn check_store(_: &crate::sim_world::WorldCell, _: u64, _: Option<u32>, _sim_world: &mut ee_sim::World) {
        panic!("no world in the tests")
    }
    pub fn record_area_tick(
        _: &crate::sim_world::WorldCell,
        _: &ee_sim::world::game_hooks::SharedWorld,
        _: f32,
        _sim_world: &mut ee_sim::World,
    ) {
        panic!("no world in the tests")
    }
    pub fn ee_screens_cb_set_blinking(_: bool, _sim_world: &mut ee_sim::World) -> i32 {
        panic!("no UI in the tests")
    }
}

#[cfg(test)]
fn random(p: P) -> f32 {
    // Generate in place so the trace sees the same physics stream as RTS draws.
    crate::rts::physics::random(p)
}

/// `mRandom.GetSeed()`
fn random_seed(p: P) -> u32 {
    crate::gamecpp::records::with_physics(p, |o| o.shared.random.seed())
}

pub(crate) fn show_dialog(
    owner: &crate::sim_world::WorldCell,
    view: WorldView<'_>,
    id: ee_sim::scenario::round::DialogId,
    sim_world: &mut ee_sim::World,
) {
    #[cfg(test)]
    let _ = (view, owner, id);
    #[cfg(not(test))]
    {
        crate::gamecpp::scenario_host::show_dialog(owner, view, scenario_id(view), id, sim_world);
    }
    #[cfg(test)]
    panic!("no world in the tests");
}
/// The timer may call back before returning its actual frequency. Sample
/// the receiving worker's multiplier afterwards, without entering World.
#[cfg(not(test))]
fn program_rate(p: usize, interval: f32) -> (u32, f32) {
    let frequency = sys::physics_set_speed(p, interval);
    let header = owner(p).publication();
    let records = ee_sim::world::WorldRead::records_only(&header);
    (frequency, records.view().expect("published RTS header").game_speed())
}

#[cfg(test)]
fn program_rate(_: usize, _: f32) -> (u32, f32) {
    panic!("no engine in the tests")
}

/// Init, the batch driver and RecordFrames hold the receiving world's
/// frame guard. Admit a rate even for an idle batch or unchanged interval.
pub(crate) fn set_frame_rate(
    p: usize,
    _owner: &crate::sim_world::WorldCell,
    receiver: &ee_sim::world::game_hooks::SharedWorld,
    interval: f32,
    sim_world: &mut ee_sim::World,
) {
    let (frequency, speed) = program_rate(p, interval);
    ({
        let world = &mut *sim_world;
        world.admit_timer_rate(receiver, frequency, speed)
    });
}

/// Dispatch the base timer and quit messages.
fn rts_handle_message(p: P, message: u32) {
    sys::physics_handle_message(p, message as u32)
}

type P = usize;

fn hf(op: O, p: P, a: &[i64], _f: &[f32]) -> i64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    sys::ee_physcpp(op, p, &ai)
}

fn h(op: O, p: P, a: &[i64]) -> i64 {
    hf(op, p, a, &[])
}

fn h0(op: O) -> i64 {
    hf(op, 0, &[], &[])
}

/// `new EEMRecord(kind, {values})` (a Rust record: gamecpp mrecord.rs), its members integers.
fn int_record(kind: ee_sim::message_ids::EEMessageID, values: &[i64]) -> P {
    let values: Vec<_> = values.iter().map(|&v| crate::gamecpp::mrecord::EeGamecppMrValue::integer(v)).collect();
    crate::gamecpp::mrecord::new_record(kind as u8, &values)
}

fn hp(op: O, p: P, a: &[i64]) -> P {
    h(op, p, a) as P
}

use crate::gamecpp::records::world_handle;

// ---- the world's, its players' and units' plain members, read through the world view (ee_sim world view.rs over
// the world layout: no C++ call; were the host's one-statement cases)

/// The physics thread holds the world for each entry. Only the published
/// layout is stable across callbacks. Resolve player slots anew on each use.
#[derive(Clone, Copy)]
struct PhysicsFrame<'t> {
    owner: &'static crate::sim_world::WorldCell,
    #[cfg(not(test))]
    token: &'t ee_sim::world::WorldRead<'t>,
    world: WorldView<'t>,
}
impl<'t> PhysicsFrame<'t> {
    fn for_scope(scope: &'t WorldScope) -> Self {
        Self {
            owner: scope.owner.expect("physics world owner"),
            #[cfg(not(test))]
            token: scope.token(),
            world: scope.view().expect("the world's layout"),
        }
    }

    fn current_slot(self) -> u8 {
        self.world.current_player().expect("local player").slot()
    }
    fn current_result(self) -> u32 {
        self.world.current_player().expect("local player").player().saved.mGameResult
    }
}

/// The client's `mHasLeftGame` (gCommunications an `EEClient`).
fn client_has_left() -> bool {
    gc::session_objs::with_client_tail(gc::globals::get!(gCommunications) as P, |t| t.mHasLeftGame)
}

/// The host's auto-save request to every client and itself (`SendToAllAndWait(new EEMRecord(kMessageLoadOrSaveGame,
/// {0, 1, CTs processed, TMGetTime(), 1, 0, name}), 15000, 12)`; the record's string a UWideString of `name`, a C
/// string).
fn send_auto_save(name: &[u8]) {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    let net = gc::net::global();
    let cts = net.get(EeNetCommsField::CtsProcessed) as i64;
    let values = [
        V::integer(0),
        V::integer(1),
        V::integer(cts),
        V::integer(current_time() as i64),
        V::integer(1),
        V::integer(0),
        V::string(name),
    ];
    let record = new_record(ee_sim::message_ids::EEMessageID::kMessageLoadOrSaveGame as u8, &values);
    if let Some(s) = net.server {
        s.send_to_all_and_wait(record, 15000, 12).ok();
    }
}

/// `gGamePreferences.mSettings`' plain members.
fn settings() -> crate::app::settings::EeAppSettingsFields {
    gc::global_objects::settings_snapshot()
}

/// `static_cast<NEMRecord*>(m)->Get<T>(index)` of a `size`-byte member, zero-extended (netrecord.rs, the size
/// verified)
fn ne_get(m: P, index: u32, size: usize) -> u64 {
    crate::lle::netrecord::integer(m, index, size)
}

/// A C string the C++ reads for the call.
fn cstr(text: &str) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    bytes
}

macro_rules! get {
    ($p:expr, $f:ident) => {
        crate::gamecpp::records::with_physics($p, |o| o.shared.clock.saved().$f)
    };
}

fn time() -> u32 {
    current_time()
}

fn time_of_day() -> TimeOfDay {
    TimeOfDay::from_local(&ee_base::plat_core::time::local_time())
}

const SLOT_SERVER: i64 = 0xfe;
const SLOT_NONE: i64 = 0xff;

/// IDS_JUST_IN_TIME_MANUFANUFACTURING_IS_NOW (ee/EEStringIDs.h).
const IDS_JUST_IN_TIME_MANUFANUFACTURING_IS_NOW: i64 = 31891;

/// A string of the resource file as a chat log line.
fn chat(id: i64) {
    let text = gc::str_new();
    gc::wstr::resource(text, id as i32 as i64);
    gc::wstr::add_chat(text);
    gc::str_free(text);
}

/// The campaign texts as bytes: the campaign progress's user (`gCampaignUser`, "default"), the game's campaign (1) or
/// scenario (2) name.
fn campaign_text(which: i64, sim_world: &ee_sim::World) -> Vec<u8> {
    let options = crate::gamecpp::records::world_options_ptr(crate::gamecpp::records::world_handle(&sim_world.shared));
    match which {
        0 => b"default".to_vec(),
        1 => crate::gamecpp::wstr::bytes(options + crate::gamecpp::global_objects::OPT_CAMPAIGN_NAME),
        _ => crate::gamecpp::wstr::bytes(options + crate::gamecpp::global_objects::OPT_SCENARIO_NAME),
    }
}

/// `gWorld.mGameOptions.mCampaignName.GetLength()`
fn campaign_name_length(world: usize) -> i64 {
    let options = crate::gamecpp::records::world_options_ptr(world);
    crate::gamecpp::wstr::len(options + crate::gamecpp::global_objects::OPT_CAMPAIGN_NAME)
}

/// EndGame's won campaign scenario: the user's progress loaded, the scenario saved as completed.
fn campaign_win(sim_world: &mut ee_sim::World) {
    let (user, campaign, scenario) =
        (campaign_text(0, sim_world), campaign_text(1, sim_world), campaign_text(2, sim_world));
    let checksum = crate::gamecpp::records::world_options(world_handle(&sim_world.shared)).mCampaignChecksum;
    let mut progress = crate::campaign::EeCampaignProgress::default();
    if progress.load(&user, &campaign, checksum, true, sim_world) == 0 {
        progress.save_completed_scenario(&user, &campaign, &scenario, checksum, sim_world);
    }
}

/// The constructor's body: the save-game lock, the clocks and queues reset (`Init`), the thread's main loop started.
pub fn ee_physics_construct(p: *mut c_void, sim_world: &mut ee_sim::World) {
    crate::gamecpp::gameops_direct::verify(0, &[h(O::CreateSaveLock, this(p), &[]), 281], &[]);
    ee_physics_init(p, sim_world);
    h(O::StartMainLoop, this(p), &[]);
}

/// The physics base and primitive stream share one file for the whole save or load.
struct SaveFile<'w> {
    world: &'w mut ee_sim::World,
    physics: P,
    file: ee_sim::units::player_save::SaveCtx,
}

impl ee_sim::units::save_prim::SaveIo for SaveFile<'_> {
    fn transfer(&mut self, field: ee_sim::units::save_prim::Primitive<'_>) -> i32 {
        self.file.transfer(field)
    }
}
impl ee_sim::units::physics_save::PhysicsSave for SaveFile<'_> {
    fn load_rts(&mut self) -> i32 {
        sys::physics_load(self.physics, self.file.0.raw(), self.world)
    }
    fn save_rts(&mut self) -> i32 {
        sys::physics_save(self.physics, self.file.0.raw())
    }
}

/// Fixture instrumentation runs synchronously before and after executing each input.
static MESSAGE_HOOK: std::sync::OnceLock<fn(&crate::sim_world::WorldCell, usize, i32, &mut ee_sim::World)> =
    std::sync::OnceLock::new();

pub(crate) fn install_message_hook(hook: fn(&crate::sim_world::WorldCell, usize, i32, &mut ee_sim::World)) {
    let _ = MESSAGE_HOOK.set(hook);
}

/// The HUD reads only the clock. The physics thread publishes the exact
/// single-precision value when it advances, resets or restores the saved block.
static HUD_CLOCK: gc::globals::AtomicF32 = gc::globals::AtomicF32::new(0.0);

#[cfg(not(test))]
pub(crate) fn hud_game_clock() -> f32 {
    HUD_CLOCK.load()
}

fn begin_load(physics: &EePhysicsObject, destination: &mut ee_sim::World) -> Result<EeUnitsPhysicsSaved, i32> {
    let saved = physics.timing_snapshot_in(destination)?;
    destination.set_loaded_seed(None);
    Ok(saved)
}

/// Read the trailing network counters before committing the pending seed.
/// The clock and RTS fields retain their legacy partial-read behavior.
fn network_counters(file: &mut impl ee_sim::units::save_prim::SaveIo) -> Result<[u32; 8], i32> {
    let mut counters = [0; 8];
    for counter in &mut counters {
        let status = file.read_ulong(counter);
        if status != 0 {
            return Err(status);
        }
    }
    Ok(counters)
}

pub(crate) fn load_multiplayer(
    p: usize,
    file: ee_base::fs::FileHandle,
    version: (u32, u32),
    destination: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) -> Result<[u32; 8], i32> {
    if p == 0 {
        return Err(ee_base::fs::Error::Failed.code());
    }
    let owner = owner(p);
    if !std::sync::Arc::ptr_eq(&owner.shared(), destination) {
        return Err(ee_base::fs::Error::Failed.code());
    }
    // Copy the physics fields before reading the RTS block into this world.
    let mut saved = ({
        let world = &mut *sim_world;
        crate::gamecpp::records::with_physics(p, |o| begin_load(o, world))
    })?;
    let mut c = SaveFile { world: sim_world, physics: p, file: ee_sim::units::player_save::SaveCtx::of(file) };
    // the record loaded into a copy: no `&mut` into the physics object is held across the RTS part's host call
    // (it loads RTSPhysics' record, never these members)
    let result = ee_sim::units::physics_save::load(&mut c, &mut saved, version.0, version.1);
    ({ crate::gamecpp::records::with_physics(p, |o| o.install_loaded_clock(c.world, saved)) })?;
    HUD_CLOCK.store(saved.mGameClock);
    if result != 0 {
        return Err(result);
    }
    let seed = random_seed(p);
    let counters = network_counters(&mut c)?;
    ({
        let world = &mut *sim_world;
        world.set_loaded_seed(Some(seed))
    });
    Ok(counters)
}

/// `EEPhysics::Save`: the physics record preceding the network counters.
pub fn physics_save(p: usize, file: ee_base::fs::FileHandle, sim_world: &mut ee_sim::World) -> i32 {
    let mut c = SaveFile { world: sim_world, physics: p, file: ee_sim::units::player_save::SaveCtx::of(file) };
    let saved = match crate::gamecpp::records::with_physics(p, |o| o.timing_snapshot(c.world)) {
        Ok(saved) => saved,
        Err(status) => return status,
    };
    ee_sim::units::physics_save::save(&mut c, &saved)
}

/// `Init`: the clocks, tick counters and game flags reset; the queued server messages and load/save requests dropped.
fn init(p: P, sim_world: &mut ee_sim::World) {
    // Keep Init's existing frame guard until the rate is committed. As
    // in the tick driver, take queue locks inside the frame, never inside
    // the simulation edit. Both locks are released before the timer runs.
    let _guard = gc::WorldReadGuard::acquire();
    let start = time() as i32;
    let previous = time() as i32;
    let owner = owner(p);
    if !({
        let world = &mut *sim_world;
        crate::gamecpp::records::with_physics(p, |o| o.reset_clock(world, start, previous))
    }) {
        return;
    }
    HUD_CLOCK.store(0.0);
    clear_server_messages(p);
    let lock = save_lock(p);
    let save = lock.lock();
    let mut i = 0;
    while i < h(O::LoadSaveCount, p, &[]) {
        crate::lle::nemsg::release(hp(O::LoadSaveAt, p, &[i]));
        i += 1;
    }
    h(O::LoadSaveClear, p, &[]);
    drop(save);
    h(O::SetInputMessages, p, &[0]);
    let receiver = session(p);
    set_frame_rate(p, owner, &receiver, crate::gamecpp::records::with_physics(p, |o| o.rts.mSpeed.get()), sim_world);
}

/// `ClearServerMessages`: every queued server message dropped (under the queue's lock).
fn clear_server_messages(p: P) {
    let queue = crate::gamecpp::records::with_physics(p, |o| o.rts.mServerMessageQueueLock.get());
    let _queue = queue.as_deref().expect("live server queue lock").lock();
    while crate::rts::physics::server_queue_len(p) > 0 {
        let message = crate::rts::physics::server_queue_front(p);
        crate::rts::physics::server_queue_pop_front(p);
        crate::lle::nemsg::release(message);
    }
}

/// `AutoSave`: with autosaves on, names the file "AutoSave <date - time>", records it in the preferences and sends
/// every player the save request.
fn auto_save(_p: P) {
    if settings().mNumberOfAutoSaves > 0 {
        let t = time_of_day();
        let mut ext = [0u8; 64];
        {
            // `gSavedGameExtension` into the buffer (as the C++'s snprintf: at most 63 bytes)
            let e = gc::wstr::narrow::bytes(
                std::ptr::addr_of!(crate::gamecpp::global_objects::gSavedGameExtension) as usize
            );
            let n = e.len().min(ext.len() - 1);
            ext[..n].copy_from_slice(&e[..n]);
        }
        let ext_len = ext.iter().position(|&c| c == 0).unwrap_or(ext.len());
        let name = format!(
            "{} {:4}.{:02}.{:02} - {:02}h.{:02}m.{:02}s{}",
            "AutoSave",
            t.year as i32,
            (t.month as i32).wrapping_add(1),
            t.day as i32,
            t.hour as i32,
            t.minute as i32,
            t.second as i32,
            String::from_utf8_lossy(&ext[..ext_len])
        );
        gc::wstr::assign(gc::global_objects::settings_addr() + gc::global_objects::SET_LAST_AUTO_SAVE, name.as_bytes());
        let name = cstr(&name);
        crate::gamecpp::preferences::save_g_prefs();
        send_auto_save(&name);
    }
}

/// Deliver game and network notices only between simulation borrows.
fn present_outcome(frame: PhysicsFrame<'_>, mut check: VictoryCheck, sim_world: &mut ee_sim::World) {
    loop {
        match {
            let world = &mut *sim_world;
            check.advance(world)
        } {
            VictoryEvent::Departed { slot, player } => {
                gc::world::publish_departure(frame.owner, slot, player, sim_world)
            }
            VictoryEvent::Announcement { message, .. } => {
                let (won, name) = message.announcement();
                frame.owner.announce_result(won, name);
            }
            VictoryEvent::BeginEnd => {
                gc::globals::set!(gB529065, true);
            }
            VictoryEvent::LocalResult => show_local_result(frame, sim_world),
            VictoryEvent::PauseServer => {
                if gc::net::global().is_server() {
                    h0(O::PauseGame);
                }
            }
            VictoryEvent::Complete(_) => return,
        }
    }
}

fn show_local_result(frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) {
    if campaign_name_length(world_handle(&sim_world.shared)) > 0
        && crate::gamecpp::records::world_options(world_handle(&sim_world.shared)).mCampaignChecksum > 0
        && frame.current_result() == 1
    {
        campaign_win(sim_world);
    }
    if frame.current_result() != 0 {
        sys::ee_screens_cb_set_blinking(false, sim_world);
        if h0(O::IsMainGameForm) != 0 {
            h0(O::OptionsButtonBlink);
        }
    }
}

/// One line of the out-of-synch dump.
fn put(file: ee_base::fs::FileHandle, line: &str, sim_world: &mut ee_sim::World) {
    gc::write_dump_text(file, line, sim_world);
}

/// `GetOutOfSynchChecksum`'s dump to "OOS <date>.log".
fn dump_out_of_synch(p: P, flags: u32, frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) {
    let t = time_of_day();
    let name = format!(
        "OOS {:4}.{:02}.{:02} - {:02}h.{:02}m.{:02}s.log",
        t.year as i32,
        (t.month as i32).wrapping_add(1),
        t.day as i32,
        t.hour as i32,
        t.minute as i32,
        t.second as i32
    );
    // TempSpec starts with an empty directory, preserving the working-directory path.
    // Its destructor also closes the shared dump stream on early return.
    let mut dump = ee_base::fs::spec::TempSpec::new();
    dump.0.file.assign_str(&name);
    let opened = dump.0.fopen(c"w") == Ok(());
    crate::gamecpp::gameops_direct::verify(0, &[i64::from(opened), 544], &[]);
    if !opened {
        return;
    }
    // the dump's lines go to its FOpen stream (`fwrite_bytes` of the spec)
    ee_base::fs::FileHandle::lend_spec(&mut dump.0, |file| write_out_of_synch(p, flags, frame, file, sim_world));
}

/// The out-of-synch dump's lines, to `file`'s stream.
fn write_out_of_synch(
    p: P,
    flags: u32,
    frame: PhysicsFrame<'_>,
    file: ee_base::fs::FileHandle,
    sim_world: &mut ee_sim::World,
) {
    for i in 0..frame.world.num_players() as usize {
        let pl = frame.world.player(i).expect("installed player");
        let (player, id) = (pl.handle() as P, pl.id());
        put(file, "\n", sim_world);
        put(
            file,
            &format!("OUT OF SYNCH DUMP:  **************  Player Number: {}  *************\n", id as i32),
            sim_world,
        );
        let (dump, traffic) = {
            let world = &*sim_world;
            let groups =
                PlayerGroups::in_world(world, player as u64).expect("live player in synchronization dump").dump();
            (groups, ee_sim::units::atc::dump_player(world, player as u64))
        };
        if let Some(ids) = dump.selected {
            put(file, "\n", sim_world);
            let count = ids.len();
            put(
                file,
                &format!("OUT OF SYNCH DUMP:  **************  Selected Group Count: {}  *************\n", count as i32),
                sim_world,
            );
            for (j, id) in ids.into_iter().enumerate() {
                put(
                    file,
                    &format!("OUT OF SYNCH DUMP: Unit #{} has an id of {}({:08x})\n", j as i32, id as i32, id),
                    sim_world,
                );
            }
        }
        put(file, "\n", sim_world);
        let running = dump.running.len() as u32;
        put(
            file,
            &format!("OUT OF SYNCH DUMP:  **************  Active Group Count: {}  *************\n", running as i32),
            sim_world,
        );
        for (j, ids) in dump.running.into_iter().enumerate() {
            put(file, "\n", sim_world);
            let count = ids.len();
            put(
                file,
                &format!("OUT OF SYNCH DUMP:  Active Group #{} has a unit count of {}\n", j as i32, count as i32),
                sim_world,
            );
            for (m, id) in ids.into_iter().enumerate() {
                put(
                    file,
                    &format!("OUT OF SYNCH DUMP: Unit #{} has an id of {}({:08x})\n", m as i32, id as i32, id),
                    sim_world,
                );
            }
        }
        for line in traffic {
            put(file, &line, sim_world);
        }
    }
    let pm_dump = ee_sim::astar::pm::dump_out_of_synch(sim_world).into_text();
    if !pm_dump.is_empty() {
        put(file, &pm_dump, sim_world);
    }
    if flags & 4 != 0 {
        crate::gamecpp::map::map_dump(
            owner(p),
            crate::gamecpp::records::world_rts(&sim_world.shared).mMap as P,
            file,
            sim_world,
        );
    }
    if flags & 0x10 != 0 {
        let (casts, contagions) = {
            let world = &*sim_world;
            (crate::gamecpp::calamity_objects::calamity_dump_all(world), world.contagions.archive(world.units()))
        };
        put(file, &casts, sim_world);
        contagions.dump(&mut crate::gamecpp::calamity_io::GameContagion, file, sim_world);
    }
    use crate::gamecpp::records::{read_unit_in, UnitKey};
    use ee_sim::units::cu_dump::UnitDump;
    let owner = owner(p);
    let mut next = read_unit_in(UnitKey::FirstPlaced, UnitDump::first, sim_world);
    while let Some(report) = next {
        let id = report.id();
        let text = report.render_in(
            owner,
            |goal, world| crate::gamecpp::unit_ai_host::goal_dump(goal, world, owner),
            sim_world,
        );
        put(file, &text, sim_world);
        next = read_unit_in(UnitKey::Id(id), UnitDump::following, sim_world);
    }
    let (timing, continents) = {
        let world = &*sim_world;
        (world.saved_physics(), ee_sim::astar::world_view::continent_checksum(world))
    };
    put(file, &format!("OUT OF SYNCH DUMP: ******* Dumped on PT {} *******\n", timing.mNumTicksDone as i32), sim_world);
    put(file, &format!("OUT OF SYNCH DUMP: ******* Current PT {} *******\n", timing.mCurrentTick as i32), sim_world);
    put(
        file,
        &format!("OUT OF SYNCH DUMP: ******* Continent Manager Checksum: {} *******\n", continents as i32),
        sim_world,
    );
    put(file, &format!("OUT OF SYNCH DUMP: ******* Overall Checksum: {} *******\n", 0), sim_world);
    put(
        file,
        &format!(
            "OUT OF SYNCH DUMP: ******* this->mRandomNumberGenerator.GetSeed(): {} *******\n",
            random_seed(p) as i32
        ),
        sim_world,
    );
    put(
        file,
        &format!(
            "OUT OF SYNCH DUMP: ******* Number of user-input messages processed: {} *******\n",
            h(O::InputMessages, p, &[]) as i32
        ),
        sim_world,
    );
    put(
        file,
        &format!(
            "OUT OF SYNCH DUMP: ******* Number of Messages in Server Queue: {} *******\n",
            crate::rts::physics::server_queue_len(p)
        ),
        sim_world,
    );
    put(
        file,
        &format!(
            "OUT OF SYNCH DUMP: ******* Number of CT Physics Ticks To Process: {} *******\n",
            timing.mTicksToProcess as i32
        ),
        sim_world,
    );
}

/// `GetOutOfSynchChecksum`: the world's out-of-synch checksum (`flags` picks the parts: map, calamities, air traffic,
/// continents, selections); `dump` also writes everything to "OOS <date>.log". The units' flags 1 and 2 are the unit
/// store's sums (R5b.4); the sums wrap and commute as the C++'s `unsigned long`.
fn out_of_synch_checksum(p: P, dump: bool, flags: u32, frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) -> u32 {
    if dump {
        dump_out_of_synch(p, flags, frame, sim_world);
    }
    use ee_sim::units::sync_checksum::{self, ChecksumParts};
    let caller = std::panic::Location::caller();
    let processed = crate::gamecpp::records::with_physics(p, |o| o.members.mInputMessagesProcessed.get()) as u32;
    let sum = if flags & sync_checksum::MAP_FLAG != 0 {
        frame.owner.update(caller, |world| sync_checksum::compute(world, flags, processed))
    } else {
        frame.owner.inspect(caller, |world| ChecksumParts::read(world, flags, processed).finish_in(world, 0))
    };
    h(O::SetLastChecksum, p, &[sum as i64]);
    sum
}

/// `GetTimeString`: the game speed and the elapsed game time ("<speed> hh:mm:ss"; three digits of hours past 99).
#[cfg(not(test))]
pub(crate) fn physics_time_string(p: P) -> String {
    format_game_clock(
        get!(p, mGameClock),
        WorldScope::session(owner(p)).view().expect("the world's layout").game_speed(),
    )
}

fn format_game_clock(time: f32, speed: f32) -> String {
    let hours: u32 = if time >= 3600000.0 { ee_base::math::um::floor_unsigned(time * 2.7777778e-07) as u32 } else { 0 };
    let mut minutes: u32 = 0;
    if time >= 60000.0 {
        minutes = ((time as u32).wrapping_sub(hours.wrapping_mul(3600000))) / 60000;
    }
    let seconds =
        ((time as u32).wrapping_sub(hours.wrapping_mul(3600000)).wrapping_sub(minutes.wrapping_mul(60000))) / 1000;
    if hours < 100 {
        format!("{:03.2} {:02}:{:02}:{:02}", speed, hours as i32, minutes as i32, seconds as i32)
    } else {
        format!("{:03.2} {:03}:{:02}:{:02}", speed, hours as i32, minutes as i32, seconds as i32)
    }
}

const TOGGLE_DAY_NIGHT: u32 = 0x502;
const SNAP_TO_DAYLIGHT: u32 = 0x503;

/// Keep the original queue boundary. In particular, toggles are evaluated
/// in dispatch order against the physics clock at delivery time.
pub(crate) fn post_daylight(command: DaylightCommand) {
    gc::msg_direct::physics_post(match command {
        DaylightCommand::Toggle => TOGGLE_DAY_NIGHT,
        DaylightCommand::Snap => SNAP_TO_DAYLIGHT,
    });
}

fn apply_daylight(p: P, command: DaylightCommand) {
    // Commit before waiting for the writer. A concurrent scenario may
    // restart the cycle before we project the snapped hour.
    if let Some(hour) = crate::gamecpp::records::with_physics(p, |o| o.shared.clock.deliver_daylight(command)) {
        gc::world_write_lock(true);
        crate::gamecpp::world::ee_gamecpp_world_set_time_of_day(hour, &owner(p).shared());
        gc::world_write_lock(false);
    }
}

/// `HandleMessage`: start (the tick clock restarts), the time of day's toggle and reset, the scenario dialog, re-init,
/// autosave and a load/save request (queued with no lock). Other messages go to the base.
fn handle_message(p: P, message: u32, parameter1: usize) {
    match message {
        0x404 => {
            let now = time();
            crate::gamecpp::records::with_physics(p, |o| o.members.restart.submit(now));
            rts_handle_message(p, 0x404);
        }
        TOGGLE_DAY_NIGHT => apply_daylight(p, DaylightCommand::Toggle),
        SNAP_TO_DAYLIGHT => apply_daylight(p, DaylightCommand::Snap),
        0x508 => owner(p).command(|sim_world| {
            WorldScope::outputs(sim_world).apply(|scope| {
                if let Some(view) = scope.view().filter(|view| {
                    !view.fields().get().mScenarioManager.is_null() && !gc::globals::get!(gScenarioSimDialogs)
                }) {
                    let owner = owner(p);
                    if let Some(id) = owner.dialog_for(parameter1) {
                        show_dialog(owner, view, id, sim_world);
                    }
                }
            })
        }),
        0x509 => owner(p).command(|sim_world| init(p, sim_world)),
        0x50a => auto_save(p),
        0x50b => {
            h(O::LoadSavePush, p, &[parameter1 as i64]);
        }
        _ => {
            rts_handle_message(p, message);
        }
    }
}

/// `Idle`: with the free camera on, drains the input queue and flushes the world under the world's lock.
fn idle(p: P) {
    if !crate::gamecpp::records::with_physics(p, |o| o.shared.camera.free()) {
        return;
    }
    owner(p).command(|sim_world| {
        let mut scope = WorldScope::outputs(sim_world);
        scope.owner = Some(owner(p));
        let frame = PhysicsFrame::for_scope(&scope);
        drain_input(p, frame, sim_world);
        ee_sim::app::active::flush_world(frame.owner, sim_world);
    });
}

/// The live game's physics ticks done (`mNumTicksDone`; None without a physics object).
pub fn ticks_done() -> Option<u64> {
    let physics = crate::gamecpp::globals::get!(gPhysics) as P;
    (physics != 0).then(|| get!(physics, mNumTicksDone) as u64)
}

fn current_scenario(view: WorldView<'_>) -> Option<ee_sim::ids::ScenarioManagerId> {
    ee_sim::ids::ScenarioManagerId::from_raw(view.fields().get().mScenarioManager as usize as u64)
}

fn scenario_id(view: WorldView<'_>) -> ee_sim::ids::ScenarioManagerId {
    current_scenario(view).expect("live scenario manager")
}

/// The world's live effect manager (its Rust object is the first member).
fn effect_manager(sim_world: &ee_sim::World) -> Option<&'static ee_render::gfx::manager_obj::EeGfxEffectManager> {
    crate::gamecpp::fx_world::current(sim_world)
}

/// `Tick`: one physics tick (the game clock, the civilization and resource timers, the weather, the paths, the area
/// effects, the units, the effects, the calamities, the AI, the scenario and the game over), then the timing averages
/// and, on a server, the autosave clock.
fn tick(p: P, frame: PhysicsFrame<'_>) {
    let session = frame.owner.shared();
    session.clock.set_presentation_ms(ee_base::time::current_time());
    let step = frame.owner.update(std::panic::Location::caller(), |sim_world| {
        if session.recording.active() {
            // TEST ONLY: the unit store equals the objects; the world views' check
            let ticks = get!(p, mNumTicksDone) as u32;
            sys::check_store(frame.owner, 0, Some(ticks), sim_world);
        }
        let mut restore = ee_sim::world::game_hooks::LoadQueue::restore_pass(frame.owner);
        while let Some(ee_sim::world::game_hooks::RestoreRecord::Dump(path)) = restore(sim_world) {
            crate::sim_driver::dump::dump_state(&path, sim_world);
        }
        report_statistics(p, frame, sim_world);
        let Ok(mut saved) = crate::gamecpp::records::with_physics(p, |o| o.timing_snapshot(sim_world)) else {
            return None;
        };
        if saved.mTicksToProcess == 0 {
            drain_input(p, frame, sim_world);
            serve_load_save_requests(p, frame, sim_world);
            // Input or a load can replace both the debt and game-over state.
            saved = crate::gamecpp::records::with_physics(p, |o| o.shared.clock.saved());
        }
        if saved.mTicksToProcess != 0
            || gc::net::global().get(EeNetCommsField::IsGamePaused) != 0
            || saved.mGameOver
            || crate::gamecpp::camera_io::unit(frame.owner, &session.camera, 0, sim_world) == 0
        {
            crate::gamecpp::camera_host::update(
                frame.owner,
                &session,
                crate::gamecpp::records::with_physics(p, |o| o.rts.mSpeed.get()),
                sim_world,
            );
        }
        // Camera work can reenter. Check the session again before admitting a tick.
        if get!(p, mTicksToProcess) == 0 {
            return None;
        }
        Some(())
    });
    if step.is_none() {
        return;
    }
    let Some(step) = TickDriver::begin(frame.owner, time()) else {
        HUD_CLOCK.store(session.clock.saved().mGameClock);
        return;
    };
    HUD_CLOCK.store(step.clock_ms());
    advance_tick(p, frame, step);
}

// The layout is fixed for the duration of this tick. Each player lookup
// still reads the current slot after any preceding callback.
fn advance_tick(p: P, frame: PhysicsFrame<'_>, tick: TickDriver<'_>) {
    let view = frame.world;
    let inputs = if tick.needs_civilization_inputs() {
        CivilizationInputs {
            server: gc::net::present() && gc::net::global().is_server(),
            scenario_editor: crate::screens::ui_objects::in_scenario_editor(),
            scenario_game: crate::gamecpp::records::world_options(view.handle() as usize).mIsScenarioGame,
            ..Default::default()
        }
        .with_local(view.current_player().map(|p| p.player()))
    } else {
        CivilizationInputs::default()
    };
    let (resources, timer) =
        frame.owner.update(std::panic::Location::caller(), |sim_world| tick.civilization(inputs, sim_world));
    frame.owner.update(std::panic::Location::caller(), |sim_world| deliver_civ_timer(timer, sim_world));
    let weather =
        frame.owner.update(std::panic::Location::caller(), |sim_world| resources.after_civilization(sim_world));
    if weather.resources_due
        && weather.manufacturing_notice(
            crate::gamecpp::records::world_options(view.handle() as usize).mResources,
            view.current_player().map(|p| p.player()),
        )
    {
        chat(IDS_JUST_IN_TIME_MANUFANUFACTURING_IS_NOW);
    }
    let area = update_weather(weather, frame.owner).after_weather_connected(frame.owner.tick_store(), frame.owner);
    if area.area_due {
        frame.owner.update(std::panic::Location::caller(), |sim_world| {
            sys::record_area_tick(frame.owner, &session(p), PhysicsTick::AREA_PERIOD_MS, sim_world)
        });
    }
    let players = frame.owner.update(std::panic::Location::caller(), |sim_world| area.after_area(sim_world));
    if players.shift_due {
        check_shift_mode(p, view);
    }
    let shared = session(p);
    let (units, result) = frame.owner.defer_outputs(|| {
        frame.owner.update(std::panic::Location::caller(), |sim_world| players.update_units(Some(view), sim_world))
    });
    crate::sim_world::check_capture(&shared.recording, result);
    if let Some(m) = gc::fx_world::manager_in(view.fields().get().mEffectManager as P) {
        frame.owner.update(std::panic::Location::caller(), |sim_world| {
            let scope = WorldScope::outputs(sim_world);
            m.update(
                scope.token(),
                crate::gamecpp::fx_world::with_display(units.effect_tick(), scope.token()),
                sim_world,
            )
        });
    }
    let log = frame
        .owner
        .update(std::panic::Location::caller(), |sim_world| units.after_effects().after_calamities(sim_world));
    finish_tick(p, frame, log);
}

/// The published World record stays in place throughout the physics write
/// scope. Read its current fields again after AI and scenario callbacks.
fn finish_tick(p: P, frame: PhysicsFrame<'_>, tick_log: TickLog<'_>) {
    let view = frame.world;
    // The log can open on this tick. Sample its state after advancing it.
    let game_log = crate::gamecpp::records::with_physics(p, |o| o.shared.log.clone());
    frame.owner.update(std::panic::Location::caller(), |sim_world| {
        crate::game_log::ee_game_log_tick(frame.owner, &game_log, &tick_log, &view, sim_world)
    });
    let (completion, ai_tick) = frame.owner.inspect(std::panic::Location::caller(), |sim_world| {
        tick_log.after_log(
            game_log.is_open(),
            &crate::gamecpp::records::with_physics(p, |o| o.members.mInputMessagesProcessed.get()),
            sim_world,
        )
    });
    #[cfg(test)]
    let _ = ai_tick;
    #[cfg(not(test))]
    if let Some(tick) = ai_tick {
        if let Some(line) = tick.trace_line() {
            ee_base::error::debug_out(line);
        }
        frame.owner.defer_outputs(|| {
            let catalog = crate::cp_engine::ais();
            use ee_sim::units::tick_driver::ai::Request;
            let reply = frame.owner.llm.take_response(tick.input_tick());
            let Some(mut decisions) = frame.owner.update(std::panic::Location::caller(), |sim_world| {
                tick.start_game(frame.owner, frame.token, catalog, reply, sim_world)
            }) else {
                return;
            };
            let mut profile = None;
            while let Some(request) = decisions.run(frame.owner.tick_store()) {
                match request {
                    Request::StartProfile => profile = Some(std::time::Instant::now()),
                    Request::Civilization { player, path } => {
                        frame.owner.update(std::panic::Location::caller(), |sim_world| {
                            crate::screens::civ_whole_ffi::apply_civilization_file(
                                owner(p),
                                path,
                                player as usize,
                                sim_world,
                            )
                        });
                    }
                    Request::EndProfile => {
                        let start = profile.take().expect("started AI timer");
                        frame.owner.update(std::panic::Location::caller(), |sim_world| {
                            decisions.report_profile(start.elapsed().as_micros() as i64, sim_world)
                        });
                    }
                }
            }
        });
        let shared = session(p);
        frame.owner.update(std::panic::Location::caller(), |sim_world| {
            crate::gamecpp::minimap::flush_redraw(&shared.minimap, &shared.camera, sim_world)
        });
    }
    #[cfg(not(test))]
    let check = {
        let manager = scenario_id(view);
        let difficulty = crate::gamecpp::global_objects::with_settings(|p| p.mComputerPlayerDifficultyLevel);
        let shared = session(p);
        frame.owner.update(std::panic::Location::caller(), |sim_world| {
            crate::gamecpp::scenario_host::update_manager(manager, difficulty, view, frame.owner, &shared, sim_world)
        })
    };
    #[cfg(test)]
    let check = frame.owner.inspect(std::panic::Location::caller(), |world| {
        // Unit tests omit the scripted round.
        let manager = scenario_id(view);
        ee_sim::units::game_over::BeforeScenario::read(world, manager, view.in_cinematic()).after(manager, view.into())
    });
    frame.owner.update(std::panic::Location::caller(), |sim_world| present_outcome(frame, check, sim_world));
    let end_ms = time();
    let game_started = completion.finish_connected(end_ms, frame.owner.tick_store(), frame.owner);
    if game_started {
        if (campaign_name_length(frame.world.handle() as usize) > 0
            && crate::gamecpp::records::world_options(frame.world.handle() as usize).mCampaignChecksum > 0)
            || crate::gamecpp::records::world_options(frame.world.handle() as usize).mIsScenarioGame
        {
            if view.current_player().is_some_and(|pl| pl.player().civilization.mAvailablePoints > 0) {
                frame.owner.update(std::panic::Location::caller(), |sim_world| {
                    sys::ee_screens_cb_set_blinking(true, sim_world)
                });
            }
        }
    }
    if !crate::gamecpp::net::global().is_server() {
        return;
    }
    let Some(threshold_ms) = std::num::NonZeroU32::new(settings().mAutoSaveInMilliseconds) else { return };
    let input = ee_sim::units::physics_tick::Autosave {
        interval_ms: crate::gamecpp::records::with_physics(p, |o| o.rts.mTimerInterval.get()),
        threshold_ms,
        cinematic: view.in_cinematic(),
        manager: current_scenario(view),
    };
    if !frame.owner.update(std::panic::Location::caller(), |world| world.take_autosave(input)) {
        return;
    }
    h(O::ThreadPost, p, &[0x50a]);
    gc::net::global().current_ct();
    gc::net::global().current_ct();
}

/// `EEPhysicsLog`: the game log's human orders and selections (TEST ONLY; ee_sim units order_log.rs).
fn physics_log(
    log: &ee_sim::world::game_log::GameLog,
    frame: PhysicsFrame<'_>,
    message: P,
    time: i32,
    select: u8,
    sim_world: &ee_sim::World,
) {
    if !log.is_open() {
        return;
    }
    let slot = crate::lle::nemsg::originating_slot(message);
    let Some(player) =
        (1..frame.world.num_players() as usize).find_map(|i| frame.world.player(i).filter(|p| p.slot() == slot))
    else {
        return;
    };
    let kind = crate::lle::nemsg::message_type(message);
    let record = crate::lle::nemsg::is_game(message).then(|| gc::mrecord::fixed_fields(message));
    let bytes = record.as_ref().map_or(&[][..], |bytes| bytes.as_slice());
    let entry = {
        let world = &*sim_world;
        ee_sim::units::order_log::ee_units_order_log(world, player, kind, bytes, time as u32, select)
    };
    if let Some(line) = entry.and_then(|entry| entry.finish(log)) {
        log.line(line.split('\0').next().unwrap_or_default().as_bytes());
    }
}

/// `DrainInput`: runs the queued physics tick messages (one while the timer runs): the world checksummed or dumped
/// when asked, the owed ticks and the speed taken, the tick's player inputs executed; a stray message at the head is
/// dropped.
fn drain_input(p: P, frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) {
    use ee_sim::netmsg::batch::{Framing, Removal, Step, TickAdvance, TickHeader};
    let shared = frame.owner.shared();
    let (same, queue_lock) = crate::gamecpp::records::with_physics(p, |o| {
        let same = std::ptr::eq(o.owner, frame.owner) && std::sync::Arc::ptr_eq(&o.shared, &shared);
        (same, o.rts.mServerMessageQueueLock.get())
    });
    if !same {
        return;
    }
    let queue_lock = queue_lock.expect("live server queue lock");
    let _queue = queue_lock.lock();
    while crate::rts::physics::server_queue_len(p) > 0 {
        if get!(p, mTicksToProcess) != 0 && crate::gamecpp::records::with_physics(p, |o| o.rts.timer_running()) {
            break;
        }
        let message = crate::rts::physics::server_queue_front(p);
        if crate::lle::nemsg::message_type(message) != TickHeader::MESSAGE_TYPE {
            crate::rts::physics::server_queue_pop_front(p);
            crate::lle::nemsg::release(message);
            continue;
        }
        crate::rts::physics::server_queue_pop_front(p);
        if ne_get(message, 2, 1) != 0
            && (crate::gamecpp::net::global().is_server() || (gc::net::global().is_client() && !client_has_left()))
        {
            let dump = ne_get(message, 3, 1) != 0;
            let checksum = out_of_synch_checksum(p, dump, 1, frame, sim_world);
            if !dump {
                let tick =
                    i64::from(crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::CtsProcessed));
                // new NEMRecord(kNetMessageWorldDatabaseChecksumResponse, {tick, checksum})
                let values = [tick as u32, checksum as u32];
                let response = crate::lle::nemsg::make_fixed(
                    ee_net::msgid::NEMessageID::kNetMessageWorldDatabaseChecksumResponse as u8,
                    &values,
                );
                crate::lle::nemsg::set_originating_slot(response, frame.current_slot());
                if gc::net::global().is_client() {
                    h(O::ProcessLocalInput, response, &[SLOT_NONE]);
                } else {
                    // SERVER->LogChecksumResponse(response): its tick, its checksum, its slot
                    if let Some(s) = gc::net::global().server {
                        s.log_checksum_response(tick as u32, checksum as u32, frame.current_slot()).ok();
                    }
                    crate::lle::nemsg::release(response);
                }
            }
        }
        gc::net::global().increment_cts();
        let ticks = ne_get(message, 1, 1) as u8;
        let advance = {
            let world = &mut *sim_world;
            world.admit_live_batch(ticks)
        };
        let net = gc::net::global();
        net.set(EeNetCommsField::AveragePhysicsUpdateTime, advance.average_update_ms);
        net.set(EeNetCommsField::AverageTimeBetweenPhysicsTicks, advance.average_gap_ms);
        let divisor = ne_get(message, 4, 1) as u8;
        set_frame_rate(p, frame.owner, &shared, TickAdvance::speed(divisor), sim_world);
        let inputs = ne_get(message, 0, 4) as u32;
        let batch = advance.batch(divisor, inputs);
        let mut capture = crate::sim_driver::input_tape::current().map(|tape| {
            tape.begin(
                get!(p, mNumTicksDone),
                TickHeader { inputs, ticks, speed_divisor: divisor },
                crate::gamecpp::records::with_physics(p, |o| o.rts.mTicksPerSecond.get()),
                frame.world,
            )
        });
        crate::lle::nemsg::release(message);
        for position in batch {
            let input = crate::rts::physics::server_queue_front(p);
            crate::rts::physics::server_queue_pop_front(p);
            let destination = crate::lle::nemsg::for_specific_slot(input);
            crate::gamecpp::records::with_physics(p, |o| {
                let mut processed = o.members.mInputMessagesProcessed.get();
                position.record(destination, &mut processed);
                o.members.mInputMessagesProcessed.set(processed);
            });
            // TEST ONLY: the simulation capture's NMEX record; the unit store before the message; the UI fixture
            crate::gamecpp::msg_capture::ee_gamecpp_msgcap_executed(&shared.recording, input);
            if shared.recording.active() {
                sys::check_store(frame.owner, u64::from(crate::lle::nemsg::message_type(input)), None, sim_world);
            }
            if let Some(hook) = MESSAGE_HOOK.get() {
                hook(frame.owner, input, 0, sim_world);
            }
            let kind = crate::lle::nemsg::message_type(input);
            if let Some(capture) = &mut capture {
                capture.push(input, destination, kind, sim_world);
            }
            let game_time = get!(p, mGameTime);
            for step in position.steps(kind) {
                match step {
                    Step::RemovePlayer => {
                        let removal = Removal::from(std::array::from_fn(|i| ne_get(input, i as u32, 1) as u8));
                        crate::gamecpp::session_objs::remove_player(
                            removal.player,
                            removal.booted,
                            removal.out_of_sync,
                            removal.exiting,
                            sim_world,
                        );
                    }
                    Step::Log(framing) => {
                        physics_log(
                            &shared.log,
                            frame,
                            input,
                            game_time,
                            u8::from(framing == Framing::Selection),
                            sim_world,
                        );
                    }
                    Step::Execute(Framing::Command) if !crate::lle::nemsg::is_game(input) => {
                        crate::lle::nemsg::execute(frame.owner, input, &shared, sim_world);
                    }
                    Step::Execute(framing) => {
                        crate::gamecpp::mrecord::execute(frame.owner, input, framing, &shared, sim_world);
                    }
                }
            }
            if let Some(hook) = MESSAGE_HOOK.get() {
                hook(frame.owner, input, 1, sim_world);
            }
            crate::lle::nemsg::release(input);
        }
        if let Some(capture) = capture {
            capture.finish();
        }
    }
}

/// The two statistics this physics session last sent and its report clock.
struct Report {
    last: u32,
    period: u32,
    previous: [u32; 2],
}

impl Report {
    fn new(start: u32, seed: u32) -> Self {
        let mut rng =
            ee_base::random::LcgRandom { seed, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 };
        Self { last: start, period: rng.generate_int(2500, 4999) as u32, previous: [0; 2] }
    }

    fn due(&mut self, now: u32) -> bool {
        if now.wrapping_sub(self.last) <= self.period {
            return false;
        }
        self.last = now;
        true
    }

    fn changed(&mut self, values: [u32; 2]) -> bool {
        std::mem::replace(&mut self.previous, values) != values
    }
}

/// Sample the wall clock twice on first use before checking the deadline.
/// Keep the player borrow and the worker's history out of input callbacks.
fn report_statistics(p: P, frame: PhysicsFrame<'_>, sim_world: &ee_sim::World) {
    // The report's lock is held for one step at a time, never across the world read or the input call.
    let with_report = |f: &mut dyn FnMut(&mut Report) -> bool| {
        crate::gamecpp::records::with_physics(p, |o| {
            let mut report = o.members.report.lock().unwrap_or_else(|e| e.into_inner());
            f(report.get_or_insert_with(|| Report::new(time(), time())))
        })
    };
    if !with_report(&mut |report| report.due(time())) {
        return;
    }
    let player = frame.world.current_player().map_or(0, |pl| pl.handle() as P);
    let values = gc::world_stats::player_last(frame.owner, player, [0x14, 0x15], sim_world);
    if !with_report(&mut |report| report.changed(values)) {
        return;
    }
    let [first, second] = values;
    let message = int_record(
        ee_sim::message_ids::EEMessageID::kMessageReportStatistics,
        &[first as u32 as i64, second as u32 as i64],
    );
    h(O::ProcessLocalInput, message, &[SLOT_NONE]);
}

/// `QueueMessage`: a load/save request queued under the save-game lock, referenced.
fn queue_message(p: P, message: P) {
    let lock = save_lock(p);
    let save = lock.lock();
    h(O::LoadSavePush, p, &[message as i64]);
    crate::lle::nemsg::reference(message as usize);
    drop(save);
}

/// Run while the simulation still holds both units, before it replaces
/// references in scenario objects.
pub(crate) fn swap_camera(
    owner: &crate::sim_world::WorldCell,
    pair: ee_sim::world::outputs::UnitSwap,
    sim_world: &mut ee_sim::World,
) {
    let [old, new] = ({
        let world = &*sim_world;
        pair.handles(world)
    })
    .expect("held swap units");
    crate::gamecpp::camera_io::swap_unit(owner, &owner.shared().camera, old as P, new as P, sim_world);
}

/// Scenario references have changed, but the swap queue has yet to release its holders.
pub(crate) fn swap_effects(
    _owner: &crate::sim_world::WorldCell,
    pair: ee_sim::world::outputs::UnitSwap,
    sim_world: &mut ee_sim::World,
) {
    let [old, new] = ({
        let world = &*sim_world;
        pair.handles(world)
    })
    .expect("held swap units");
    if let Some(m) = effect_manager(sim_world) {
        m.replace_unit(old, new, sim_world);
    }
}

/// Deliver the local presentation and input before the resource timer.
fn deliver_civ_timer(timer: CivTimer, sim_world: &mut ee_sim::World) {
    if timer.blink {
        sys::ee_screens_cb_set_blinking(true, sim_world);
    }
    if let Some(notice) = timer.notice {
        let warning = i64::from(notice == CivNotice::Warning);
        let message = int_record(ee_sim::message_ids::EEMessageID::kMessageCivTimerExpired, &[warning]);
        if message != 0 {
            h(O::ProcessLocalInput, message, &[SLOT_NONE]);
        }
    }
}

/// `ServeLoadSaveRequests`: between ticks every queued load/save request runs (under the save-game lock) and one
/// response carries the last result (logged on a server); with ticks owed it waits.
fn serve_load_save_requests(p: P, frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) {
    let lock = save_lock(p);
    let save = lock.lock();
    if h(O::LoadSaveCount, p, &[]) > 0 {
        if get!(p, mTicksToProcess) == 0 {
            let mut result = 0;
            let mut i = 0;
            while i < h(O::LoadSaveCount, p, &[]) {
                result = crate::gamecpp::message::ee_gamecpp_msg_load_or_save(
                    frame.owner,
                    hp(O::LoadSaveAt, p, &[i]),
                    sim_world,
                ) as i64;
                crate::lle::nemsg::release(hp(O::LoadSaveAt, p, &[i]));
                h(O::LoadSaveSetNull, p, &[i]);
                i += 1;
            }
            h(O::LoadSaveClear, p, &[]);
            let response = crate::gamecpp::mrecord::new_record(
                ee_sim::message_ids::EEMessageID::kMessageLoadOrSaveGameResponse as u8,
                &[crate::gamecpp::mrecord::EeGamecppMrValue::integer(result as i32 as i64)],
            );
            crate::lle::nemsg::set_originating_slot(response, frame.current_slot());
            if crate::gamecpp::net::global().is_server() {
                h(O::LogResponse, response, &[]);
                crate::lle::nemsg::release(response);
            } else {
                h(O::ProcessLocalInput, response, &[SLOT_SERVER]);
            }
        } else {
            gc::net::global().current_ct();
        }
    }
    drop(save);
}

/// `CheckShiftMode`: every 4 s of game time the current player leaves shift mode when the Shift key is up.
fn check_shift_mode(p: P, view: WorldView<'_>) {
    let r = p;
    if !view.current_player().expect("local player").player().fields.mShiftMode {
        return;
    }
    if ee_base::input::bindings::shift_key_up() {
        let message =
            int_record(ee_sim::message_ids::EEMessageID::kMessageExitShiftMode, &[get!(r, mGameTime) as i32 as i64]);
        h(O::ProcessLocalInput, message, &[SLOT_NONE]);
    }
}

/// Publish the weather before the environment manager advances its storms.
fn update_weather<'a>(step: WeatherStep<'a>, owner: &crate::sim_world::WorldCell) -> PathStep<'a> {
    let manager = crate::gamecpp::records::world_fields(&owner.shared()).mEnvironmentManager as P;
    let input = if manager == 0 {
        None
    } else {
        let schedule =
            crate::gamecpp::records::with_environment(manager, |e| ee_sim::app::storm::StormSchedule::from(e));
        Some(WeatherManager::Installed { manager, schedule })
    };
    let time_of_day = crate::gamecpp::records::world_fields(&owner.shared()).mTimeOfDay;
    let yaw = crate::gamecpp::records::world_fields(&owner.shared()).mWindYaw;
    let (storms, weather) = step.weather_connected(time_of_day, yaw, input, owner.tick_store(), owner);
    if let Some(next) = weather.daylight {
        crate::gamecpp::world::ee_gamecpp_world_set_time_of_day(next, &owner.shared());
    }
    crate::gamecpp::records::with_world_fields_mut(&owner.shared(), |r| {
        r.mWindYaw = weather.yaw;
        r.mWindDirection = weather.wind;
    });
    let (paths, update) = owner.update(std::panic::Location::caller(), |sim_world| storms.advance_storms(sim_world));
    if let Some(update) = update {
        owner.update(std::panic::Location::caller(), |sim_world| {
            crate::gamecpp::weather::publish_storms(update, sim_world)
        });
    }
    paths
}

// ---- the C++ class's forwards (EEPhysics.cpp)

fn this(p: *mut c_void) -> P {
    p as P
}

pub fn ee_physics_init(p: *mut c_void, sim_world: &mut ee_sim::World) {
    init(this(p), sim_world)
}

pub fn ee_physics_clear_server_messages(p: *mut c_void) {
    clear_server_messages(this(p))
}

/// `RunOwedTicks`: every owed tick, draining the input queue for more whenever none are left.
pub fn ee_physics_run_owed_ticks(p: *mut c_void) {
    let p = this(p);
    {
        let scope = WorldScope::session(owner(p));
        let frame = PhysicsFrame::for_scope(&scope);
        loop {
            if get!(p, mTicksToProcess) == 0 {
                frame.owner.update(std::panic::Location::caller(), |sim_world| drain_input(p, frame, sim_world));
                if get!(p, mTicksToProcess) == 0 {
                    break;
                }
            }
            tick(p, frame);
        }
    }
}

pub fn ee_physics_end_game(p: *mut c_void, victory: bool, sim_world: &mut ee_sim::World) {
    let mut scope = WorldScope::outputs(sim_world);
    scope.owner = Some(owner(this(p)));
    scope.apply(|scope| {
        let frame = PhysicsFrame::for_scope(scope);
        present_outcome(frame, VictoryCheck::forced(frame.world.into(), victory), sim_world);
    })
}

pub fn ee_physics_out_of_synch_checksum(p: *mut c_void, dump: bool, flags: u32, sim_world: &mut ee_sim::World) -> u32 {
    let mut scope = WorldScope::outputs(sim_world);
    scope.owner = Some(owner(this(p)));
    out_of_synch_checksum(this(p), dump, flags, PhysicsFrame::for_scope(&scope), sim_world)
}

#[test]
fn game_clock_keeps_hours_past_two_digits() {
    assert_eq!(format_game_clock(0.0, 1.0), "1.00 00:00:00");
    assert_eq!(format_game_clock(3_661_000.0, 0.75), "0.75 01:01:01");
    assert_eq!(format_game_clock(360_000_000.0, 1.5), "1.50 100:00:00");
}

#[test]
fn physics_draws_keep_the_live_rng_identity_and_seed_order() {
    let sim_world = &mut ee_sim::World::new();
    use std::sync::{Arc, Mutex};
    let draws = Arc::new(Mutex::new(Vec::new()));
    let recorded = draws.clone();
    let physics = Box::<EePhysicsObject>::default();
    let handle = std::ptr::from_ref(&*physics).expose_provenance();
    let stream = Arc::as_ptr(&physics.shared.random) as usize;
    physics.shared.random.set_trace(Some(Arc::new(move |r, seed| {
        recorded.lock().unwrap().push((std::ptr::from_ref(r) as usize, seed));
    })));
    let first = random(handle);
    let second = crate::rts::physics::random(handle);
    let third = physics.shared.random.generate();
    physics.shared.random.set_trace(None);
    let mut expected = ee_base::random::LcgRandom::default();
    assert_eq!(first.to_bits(), expected.generate().to_bits());
    let first_seed = expected.seed;
    assert_eq!(second.to_bits(), expected.generate().to_bits());
    let second_seed = expected.seed;
    assert_eq!(third.to_bits(), expected.generate().to_bits());
    assert_eq!(physics.shared.random.seed(), expected.seed);
    assert_eq!(*draws.lock().unwrap(), [(stream, first_seed), (stream, second_seed), (stream, expected.seed)]);
    physics.destroy(sim_world);
}

#[test]
fn physics_is_borrowed_shared_nested_and_from_two_threads() {
    let sim_world = &mut ee_sim::World::new();
    use crate::gamecpp::records::with_physics;
    use core::sync::atomic::Ordering;
    // Shareable: every member the UI and the worker change is an atomic or behind a lock.
    fn shareable<T: Sync>() {}
    shareable::<EePhysicsObject>();
    let physics = Box::<EePhysicsObject>::default();
    let handle = std::ptr::from_ref(&*physics).expose_provenance();
    // A nested borrow is the same shared object and sees the outer one's writes: neither is a `&mut`.
    with_physics(handle, |outer| {
        outer.rts.mTicksRun.set(3);
        with_physics(handle, |inner| {
            assert!(std::ptr::eq(outer, inner));
            inner.rts.mTicksRun.set(inner.rts.mTicksRun.get() + 1);
        });
        assert_eq!(outer.rts.mTicksRun.get(), 4);
    });
    // The UI and the worker at once.
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                for _ in 0..500 {
                    with_physics(handle, |o| o.rts.mTicksOwed.fetch_add(1, Ordering::Relaxed));
                    with_lists(handle, |l| l.load_save.push(1));
                }
            });
        }
    });
    assert_eq!(physics.rts.mTicksOwed.load(Ordering::Relaxed), 1000);
    assert_eq!(physics.members.mLists.lock().unwrap().load_save.len(), 1000);
    physics.destroy(sim_world);
}

#[test]
fn physics_owns_independent_queues_and_has_the_original_random_seed() {
    let sim_world = &mut ee_sim::World::new();
    let a = Box::<EePhysicsObject>::default();
    let b = Box::<EePhysicsObject>::default();
    a.members.mLists.lock().unwrap().load_save.push(17);
    assert!(b.members.mLists.lock().unwrap().load_save.is_empty());
    let mut expected =
        ee_base::random::LcgRandom { seed: 1, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 };
    assert_eq!(a.shared.random.seed(), expected.seed);
    assert_eq!(a.shared.random.generate().to_bits(), expected.generate().to_bits());
    assert_eq!(a.shared.random.seed(), expected.seed);
    assert_eq!(b.shared.random.seed(), 1);
    assert_eq!(core::mem::offset_of!(EePhysicsObject, rts), 0);
    a.destroy(sim_world);
    b.destroy(sim_world);
}

/// `GetMinutesAndSeconds`: a game time in ms (0: the current one) as whole minutes and the seconds past them.
pub(crate) fn minutes_and_seconds(p: *mut c_void, time: u32) -> (u32, u32) {
    let time = if time == 0 { get!(this(p), mGameTime) as u32 } else { time };
    (time / 60_000, time / 1000 % 60)
}

#[test]
fn explicit_hud_times_split_at_minute_boundaries() {
    for (time, expected) in [(999, (0, 0)), (59_999, (0, 59)), (60_000, (1, 0)), (u32::MAX, (71582, 47))] {
        assert_eq!(minutes_and_seconds(core::ptr::null_mut(), time), expected);
    }
}

pub fn ee_physics_handle_message(p: *mut c_void, message: u32, parameter1: *mut c_void, _parameter2: *mut c_void) {
    handle_message(this(p), message, parameter1 as usize)
}

pub fn ee_physics_idle(p: *mut c_void) {
    idle(this(p))
}

#[cfg(not(test))]
pub(crate) fn ee_physics_tick(p: usize, scope: &WorldScope) {
    tick(p, PhysicsFrame::for_scope(scope))
}

pub fn ee_physics_queue_message(p: *mut c_void, message: P) {
    queue_message(this(p), message)
}

/// UI completion of the displayed message, including explicit dismissal.
#[cfg(not(test))]
pub(crate) fn post_dialog_completion(key: usize) -> u32 {
    let p = crate::gamecpp::globals::get!(gPhysics);
    h(O::ThreadPost, this(p), &[0x508, key as i64]) as u32
}

/// `PostAutoSave` (0x50a), `PostInit` (0x509): the message posted to the physics
/// thread -> the post's result (0 with no thread).
pub fn ee_physics_post(p: *mut c_void, message: u32) -> i32 {
    h(O::ThreadPost, this(p), &[message as i64]) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statistics_deadlines_and_last_reports_are_session_local() {
        let a = EePhysicsObject::default();
        let b = EePhysicsObject::default();
        let start = u32::MAX - 5;
        let mut a_report = a.members.report.lock().unwrap();
        let mut b_report = b.members.report.lock().unwrap();
        let first = a_report.insert(Report::new(start, 99));
        assert!((2500..=4999).contains(&first.period));
        let deadline = start.wrapping_add(first.period);
        assert!(!first.due(deadline));
        assert!(first.due(deadline + 1));
        assert!(!first.changed([0, 0]));
        assert!(first.changed([7, 8]));
        assert!(b_report.is_none());
        let second = b_report.insert(Report::new(start, 99));
        assert!(second.due(deadline + 1));
        assert!(second.changed([7, 8]));
        assert!(!first.due(deadline + 2));
        assert!(!first.changed([7, 8]));
        assert!(first.changed([7, 9]));
        assert!(!second.changed([7, 8]));
    }

    #[test]
    fn start_input_does_not_wait_for_clock_access_and_is_consumed_once() {
        let store = ee_sim::world::game_hooks::WorldStore::new(ee_sim::World::new());
        let physics = EePhysicsObject { shared: store.shared(), ..Default::default() };
        let other = EePhysicsObject::default();
        let input = &physics.members.restart;
        let clock = &physics.shared.clock;
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let ack = store.update(|world| {
                assert_eq!(world.physics_snapshot(Some(17)).mTickStartTime, 17);
                scope.spawn(move || {
                    input.submit(0);
                    input.submit(u32::MAX);
                    tx.send(()).unwrap();
                });
                rx.recv_timeout(std::time::Duration::from_secs(5))
            });
            ack.expect("start must not wait for the receiving World");
        });
        assert_eq!(clock.saved().mTickStartTime, 17);
        assert_eq!(other.shared.clock.saved().mTickStartTime, 0);
        let sample = || store.update(|world| physics.timing_snapshot_in(world)).unwrap();
        let snapshot = sample();
        assert_eq!((snapshot.mTickStartTime, snapshot.mPreviousTickStartTime), (-1, -1));
        assert!(!input.pending());
        store.update(|world| world.admit_live_batch(1));
        assert!(store.update(|world| PhysicsTick::begin(world, 13)).is_some());
        store.update(|world| world.finish_physics_tick(15));
        let after = sample();
        assert_eq!((after.mTickStartTime, after.mPreviousTickStartTime, after.mTickGapSum), (13, -1, 14));
        input.submit(0);
        assert_eq!(sample().mTickStartTime, 0);
    }

    #[test]
    fn a_paused_save_and_partial_load_preserve_restart_order() {
        let mut world = ee_sim::World::new();
        let physics = EePhysicsObject { shared: world.shared.clone(), ..Default::default() };
        let input = &physics.members.restart;
        input.submit(41);
        let save = physics.timing_snapshot_in(&mut world).unwrap();
        assert_eq!((save.mTickStartTime, save.mPreviousTickStartTime, save.mTicksToProcess), (41, 41, 0));
        input.submit(73);
        assert!(begin_load(&physics, &mut ee_sim::World::new()).is_err());
        assert!(input.pending());
        let mut loaded = begin_load(&physics, &mut world).unwrap();
        // The transfer fails after writing just the first timestamp.
        loaded.mTickStartTime = 100;
        input.submit(84);
        assert!(physics.install_loaded_clock(&mut ee_sim::World::new(), loaded).is_err());
        assert!(input.pending());
        physics.install_loaded_clock(&mut world, loaded).unwrap();
        let after = physics.timing_snapshot_in(&mut world).unwrap();
        assert_eq!((after.mTickStartTime, after.mPreviousTickStartTime), (100, 73));
        input.submit(93);
        assert_eq!(physics.timing_snapshot_in(&mut world).unwrap().mTickStartTime, 93);
        input.submit(94);
        let mut other = ee_sim::World::new();
        other.set_loaded_seed(Some(17));
        assert!(!physics.reset_clock(&mut other, 111, 112));
        assert!(input.pending());
        assert_eq!(other.shared.clock.saved(), Default::default());
        other.restore_loaded_seed();
        assert_eq!(other.shared.random.seed(), 17);
        assert!(physics.reset_clock(&mut world, 111, 112));
        let reset = physics.timing_snapshot_in(&mut world).unwrap();
        assert_eq!((reset.mTickStartTime, reset.mPreviousTickStartTime), (111, 112));
    }

    #[test]
    fn a_wrong_session_or_truncated_counter_block_cannot_arm_a_seed() {
        use ee_sim::units::save_prim::{Primitive, SaveIo};
        struct Counters(u32);
        impl SaveIo for Counters {
            fn transfer(&mut self, field: Primitive<'_>) -> i32 {
                let Primitive::ReadU32(out) = field else { panic!("expected a counter") };
                if self.0 == 0 {
                    return 17;
                }
                *out = self.0;
                self.0 -= 1;
                0
            }
        }
        let mut destination = ee_sim::World::new();
        let physics = EePhysicsObject { shared: destination.shared.clone(), ..Default::default() };
        destination.set_loaded_seed(Some(77));
        assert!(begin_load(&physics, &mut ee_sim::World::new()).is_err());
        destination.restore_loaded_seed();
        assert_eq!(destination.shared.random.seed(), 77);
        destination.set_loaded_seed(Some(88));
        begin_load(&physics, &mut destination).unwrap();
        for len in 0..8 {
            assert_eq!(network_counters(&mut Counters(len)), Err(17));
        }
        destination.restore_loaded_seed();
        assert_eq!(destination.shared.random.seed(), 77);
        assert_eq!(network_counters(&mut Counters(8)), Ok([8, 7, 6, 5, 4, 3, 2, 1]));
    }

    #[test]
    fn a_loaded_seed_is_pending_until_spent() {
        let mut physics = ee_sim::World::new();
        let mut other = ee_sim::World::new();
        physics.set_loaded_seed(Some(77));
        physics.shared.random.generate();
        other.restore_loaded_seed();
        assert_eq!(other.shared.random.seed(), 1);
        physics.restore_loaded_seed();
        assert_eq!(physics.shared.random.seed(), 77);
        physics.shared.random.generate();
        let advanced = physics.shared.random.seed();
        physics.restore_loaded_seed();
        assert_eq!(physics.shared.random.seed(), advanced);
        assert_ne!(advanced, 77);
    }

    #[test]
    fn the_time_string_formats_as_sprintf() {
        assert_eq!(format!("{:03.2}", 1.0f32), "1.00");
        assert_eq!(format!("{:03.2} {:02}:{:02}:{:02}", 1.5f32, 1, 2, 3), "1.50 01:02:03");
        assert_eq!(format!("{:4}", 7), "   7");
        assert_eq!(format!("{:08x}", 0x1234u32), "00001234");
    }

    #[test]
    fn the_wind_points_north_rotated_by_the_yaw() {
        let mut t = GeTransformation::IDENTITY;
        t.set_orientation(RotationOrder::Ypr, 0.0, 0.0, 0.0);
        let wind = t.apply_vector(GeVector::new(0.0, 0.001, 0.0));
        assert_eq!((wind.x, wind.y, wind.z), (0.0, 0.001, 0.0));
    }
}
