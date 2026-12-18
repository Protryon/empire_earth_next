//! `EEUserInterface.cpp`'s one-statement shims answered in Rust (UI round 14): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= ui14a_direct::name` in game_cpp.rs. Each was a C++ shim whose
//! statement read a plain member of a unit, a class, a player or the main game form (all Rust records), made a game
//! message from such members, or forwarded to a Rust export: the statement is made here in place. The logic over
//! `Cpp` and its tests on the recording fake are unchanged.
//!
//! As the other direct modules do, a NULL object the C++ would have crashed on is the caller's contract.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use core::ffi::c_void;

use ee_base::time::{SystemClock, TimePoll, TimeUnit, TIME};
use ee_sim::message_ids::EEMessageID as M;
use ee_sim::units::uc_is;

use crate::editor::es_direct;
use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
use crate::gamecpp::records as r;
use crate::hud::hud_direct::{BoxCallHead, CppWide, EeScreensCursorRead as CursorRead, FormCallHead};
use crate::hud::main_form_ffi;
use crate::hud::main_form_fields::EeScreensMainFormObjects as MfO;
use crate::hud::main_form_fields::{main_group_key, with_group, with_objects, with_poll};
use crate::hud::main_group_ffi::Panel;

// ---- the objects the shims' arguments name

/// The call's form (`R(inRec)->mForm`, the `EEUIFMainGame*`).
fn form(rec: &FormCallHead) -> *mut c_void {
    rec.o.mForm
}
/// Extract a slot before invoking any game callbacks. A nested call may tear
/// down the form or install a replacement action. Neither may be overwritten.
fn dispatch_action<R>(
    form: *mut c_void,
    slot: fn(&mut MfO) -> &mut GameAction,
    run: impl FnOnce(&mut GaF) -> R,
) -> Option<R> {
    let mut action = with_objects(form as usize, |objects| core::mem::take(slot(objects)))?;
    if action.handle() == 0 {
        return None;
    }
    let result = run(&mut action.fields());
    with_objects(form as usize, |objects| {
        let target = slot(objects);
        if target.handle() == 0 {
            core::mem::swap(target, &mut action);
        }
    });
    Some(result)
}

/// Keep all form-record access scoped to the operation. Firing a shortcut can
/// issue a new selection and synchronously replace the command group.
#[derive(Clone, Copy)]
pub(crate) struct Shortcuts(pub(crate) *mut crate::ui_runtime::ui_make::RustMainGameForm);
impl Shortcuts {
    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut crate::input::hud_shortcuts::Groups) -> R) -> R {
        crate::hud::main_form_fields::with_shortcuts(self.0 as usize, |slot| {
            f(slot.get_or_insert_with(Default::default))
        })
        .expect("live shortcut HUD")
    }

    pub(crate) fn release(self) {
        if let Some(groups) = crate::hud::main_form_fields::with_shortcuts(self.0 as usize, Option::take).flatten() {
            crate::input::hud_shortcuts::live::destroy(*groups);
        }
    }
}

/// `gUIManager->GetMainGameForm()`.
fn main_game_form() -> *mut c_void {
    crate::ui_runtime::ui_objects::main_game_form()
}
/// `unit->mUnitClass` (`GetUnitClass()`, `GetClass()`).
fn class_of(unit: usize, sim_world: &ee_sim::World) -> usize {
    r::unit_class(unit, sim_world)
}
/// `unit->mComplexUnit` (`GetComplexUnit()`).
fn complex_of(unit: usize, sim_world: &ee_sim::World) -> usize {
    r::complex_of(unit, sim_world)
}
/// `unit->mUnitID` as a message value (an `unsigned long`).
fn id_of(unit: usize, sim_world: &ee_sim::World) -> V<'static> {
    V::integer(crate::gamecpp::records::with_unit(unit, |rec| rec.rts.mUnitID, sim_world) as i64)
}
/// The cursor's selected unit `i` (`ee_units_group_unit(mGroup, i)`, an `EEComplexUnit*`).
fn selected(ctx: &CursorRead, i: u32, sim_world: &ee_sim::World) -> usize {
    crate::gamecpp::message::group_unit(
        ctx.owner.unwrap_or_else(|| r::user_interface().owner),
        ctx.group as usize,
        i as i32,
        sim_world,
    )
}
/// A `(long)` message value of a 64-bit argument.
fn long(v: i64) -> V<'static> {
    V::integer(v as i32 as i64)
}
/// A `GE2DPoint` message value.
fn point(x: f32, y: f32) -> V<'static> {
    V { floats: [x, y, 0.0], is_float: true, ..V::integer(0) }
}
/// `gCommunications->ProcessLocalUserInput(EENewMRecord(kind, {values}), kSlotNone)`.
fn send(kind: M, values: &[V]) {
    es_direct::send_local(new_record(kind as u8, values));
}

// ---- the cursor's reads (EEUIFMainGame.cpp's; cursor_calls.rs)

/// `mTarget->mComplexUnit->IsProtected()`.
pub(crate) fn cur_t_protected(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    r::with_unit(
        complex_of(ctx.target as usize, sim_world),
        |rec| {
            let c = &rec.complex;
            c.mIsDisabled && (c.mDisabledReason == 0x1a || c.mDisabledReason == 0x1c)
        },
        sim_world,
    )
}
pub(crate) fn cur_t_has_complex(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    complex_of(ctx.target as usize, sim_world) != 0
}
/// `mTarget->mStats->GetScale()`.
pub(crate) fn cur_t_scale(ctx: &CursorRead, sim_world: &ee_sim::World) -> f32 {
    crate::gamecpp::records::with_upgrade(
        ee_sim::ids::StatsHandle::opt_raw(crate::gamecpp::records::with_unit(
            ctx.target as usize,
            |rec| rec.unit.mStats,
            sim_world,
        )),
        |rec| rec.fields.mScale,
        sim_world,
    )
}
pub(crate) fn cur_t_tile_x(ctx: &CursorRead, sim_world: &ee_sim::World) -> i32 {
    crate::gamecpp::records::with_unit(ctx.target as usize, |rec| rec.rts.mTileX, sim_world) as i32
}
pub(crate) fn cur_t_tile_y(ctx: &CursorRead, sim_world: &ee_sim::World) -> i32 {
    crate::gamecpp::records::with_unit(ctx.target as usize, |rec| rec.rts.mTileY, sim_world) as i32
}
pub(crate) fn cur_sel_air_base(ctx: &CursorRead, index: u32, sim_world: &ee_sim::World) -> bool {
    uc_is::is_air_base(class_of(selected(ctx, index, sim_world), sim_world) as u64)
}
pub(crate) fn cur_sel_crusader(ctx: &CursorRead, index: u32, sim_world: &ee_sim::World) -> bool {
    uc_is::is_crusader(class_of(selected(ctx, index, sim_world), sim_world) as u64)
}
pub(crate) fn cur_sel_priest(ctx: &CursorRead, index: u32, sim_world: &ee_sim::World) -> bool {
    uc_is::is_priest(class_of(selected(ctx, index, sim_world), sim_world) as u64)
}

// ---- the main game form's calls (main_form_calls.rs)

/// `mForm->SetUIState(state)`.
pub(crate) fn mf_set_ui_state(rec: &FormCallHead, state: i32, sim_world: &mut ee_sim::World) {
    main_form_ffi::set_ui_state_of(form(rec), state as i32 as i64, sim_world)
}
/// `gWorld.GetCurrentPlayer() == mPicked->mPlayer`.
pub(crate) fn picked_owned_by_current(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    es_direct::current_player(sim_world) == r::unit_player(r::unit_handle_opt(rec.o.mPicked, sim_world), sim_world)
}
/// `mFirst->GetUnitClass()->mMinRange`.
pub(crate) fn first_min_range(rec: &FormCallHead, sim_world: &ee_sim::World) -> f32 {
    crate::gamecpp::records::with_class(
        class_of(r::unit_handle_opt(rec.o.mFirst, sim_world), sim_world),
        |rec| rec.fields.mMinRange,
        sim_world,
    )
}
pub(crate) fn mf_group_reset(rec: &FormCallHead) {
    update_group(form(rec), |group| group.mReset.set(true))
}
fn panel<'a>(rec: &FormCallHead<'a>) -> Panel {
    Panel { group: main_group_key(form(rec) as usize) }
}
pub(crate) fn mf_group_refresh(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    crate::hud::main_group::refresh(&mut panel(rec), sim_world);
}
pub(crate) fn mf_group_wants_refresh(rec: &FormCallHead, sim_world: &mut ee_sim::World) -> bool {
    crate::hud::main_group::wants_refresh(&mut panel(rec), sim_world)
}
pub(crate) fn mf_main_group_open(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    crate::hud::main_group::open(&mut panel(rec), sim_world);
}
pub(crate) fn mf_main_group_clear_l20(rec: &FormCallHead) {
    update_group(form(rec), |group| group.mL20 = 0)
}
/// An update may synchronously replace the main group. Mutate only the
/// selected field, with no retained reference to the old group.
fn update_group(form: *mut c_void, set: impl FnOnce(&mut crate::hud::main_form_fields::EeScreensMainGroupFields)) {
    with_group(main_group_key(form as usize), |group| set(&mut group.fields));
}
/// The form owns its timer. Replacing or clearing it releases the previous poll.
pub(crate) fn mf_poll_new(rec: &FormCallHead, milliseconds: u32) {
    let poll = TimePoll::new(&TIME, &SystemClock, milliseconds, TimeUnit::Milliseconds, false);
    with_poll(form(rec) as usize, |slot| *slot = Some(poll));
}
pub(crate) fn mf_poll_start(rec: &FormCallHead) {
    with_poll(form(rec) as usize, |slot| {
        if let Some(poll) = slot.as_mut() {
            poll.start(&SystemClock);
        }
    });
}
pub(crate) fn mf_poll(rec: &FormCallHead) -> i64 {
    with_poll(form(rec) as usize, |slot| slot.as_mut().map_or(0, |poll| i64::from(poll.poll(&TIME, &SystemClock))))
        .unwrap_or_default()
}
pub(crate) fn mfb_poll_delete(form: usize) {
    with_poll(form, |slot| *slot = None);
}
pub(crate) fn mf_pause_text(rec: &FormCallHead, value: i64, sim_world: &mut ee_sim::World) {
    main_form_ffi::member_of(form(rec), crate::hud::main_form::EE_SCREENS_MF_DO_PAUSE_TEXT, value, sim_world);
}
pub(crate) fn mf_chat_top(rec: &FormCallHead, value: i64, sim_world: &mut ee_sim::World) {
    main_form_ffi::member_of(form(rec), crate::hud::main_form::EE_SCREENS_MF_DO_CHAT_TOP, value, sim_world);
}
pub(crate) fn mf_hide_messages(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    main_form_ffi::member_of(form(rec), crate::hud::main_form::EE_SCREENS_MF_DO_HIDE_MESSAGES, 0, sim_world);
}
pub(crate) fn mf_update_cursor(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    crate::input::cursor_ffi::ee_screens_update_cursor_kind(rec.scope, sim_world)
}
pub(crate) fn mf_create_group(rec: &FormCallHead, index: i64) {
    crate::hud::hud_bodies_ffi::ee_screens_mfb_create_group(form(rec) as usize, index as u32 as u32)
}
/// `mPicked->GetUnitClass()->CanBeAttacked()` (`!mIsFlare`).
pub(crate) fn md_can_be_attacked(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    !crate::gamecpp::records::with_class(
        class_of(r::unit_handle_opt(rec.o.mPicked, sim_world), sim_world),
        |rec| rec.fields.mIsFlare,
        sim_world,
    )
}
/// `gUnitSetManager.Contains(mPicked->mComplexUnit->GetUnitClass()->GetUnitType(), mFirst->mStats->mWonderUnitSet)`.
pub(crate) fn md_in_wonder_set(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    rec.owner
        .and_then(|_owner| {
            (|world: &ee_sim::World| {
                let units = world.units();
                let picked = units.get(rec.o.mPicked?)?;
                let complex = units.get(picked.unit.mComplexUnit?)?;
                let unit_type = world.class(complex.unit.mUnitClass?)?.fields.mUnitType;
                let first = units.get(rec.o.mFirst?)?;
                let set = world.upgrade(first.unit.mStats?.raw_u64())?.fields.mWonderUnitSet;
                Some(ee_sim::app::unit_sets::contains_in(world, set as u32 as usize, unit_type as u32))
            })(sim_world)
        })
        .unwrap_or(false)
}
pub(crate) fn md_send_load_garrison(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let (picked, first) = (r::unit_handle_opt(rec.o.mPicked, sim_world), r::unit_handle_opt(rec.o.mFirst, sim_world));
    send(
        M::kMessageLoadGarrison,
        &[id_of(picked, sim_world), id_of(complex_of(first, sim_world), sim_world), V::integer(0)],
    );
}
pub(crate) fn md_send_unload(rec: &FormCallHead, x: i64, y: i64, sim_world: &ee_sim::World) {
    send(
        M::kMessageUnloadTransport,
        &[id_of(complex_of(r::unit_handle_opt(rec.o.mFirst, sim_world), sim_world), sim_world), long(x), long(y)],
    );
}
pub(crate) fn md_send_heal(rec: &FormCallHead, sim_world: &ee_sim::World) {
    send(M::kMessageHealUnit, &[id_of(complex_of(r::unit_handle_opt(rec.o.mPicked, sim_world), sim_world), sim_world)]);
}
pub(crate) fn md_send_convert(rec: &FormCallHead, shielded: bool, sim_world: &ee_sim::World) {
    let target = id_of(complex_of(r::unit_handle_opt(rec.o.mPicked, sim_world), sim_world), sim_world);
    send(M::kMessageAttackUnit, &[target, V::integer(shielded as i64), V::integer(1)]);
}
pub(crate) fn md_send_rally(rec: &FormCallHead, x: f32, y: f32, kind: i64, flag: i64, sim_world: &ee_sim::World) {
    let first = id_of(complex_of(r::unit_handle_opt(rec.o.mFirst, sim_world), sim_world), sim_world);
    send(M::kMessageSetRallyGoal, &[point(x, y), long(kind), first, V::integer(flag as u8 as i64)]);
}
pub(crate) fn md_in_game_view(_rec: &FormCallHead, x: f32, y: f32) -> bool {
    crate::ui_host::obj_direct::view_contains(x, y) && !crate::iced_ui::hud_model::unit_info_contains(x, y)
}

// ---- the unit hack's (EEUIFMGUnitHack.cpp)

pub(crate) fn uh_send_place(unit_type: i32, x: f32, y: f32, flag: i32) {
    send(M::kMessageHackANewUnit, &[V::integer(unit_type as i64), point(x, y), V::integer(flag as u8 as i64)]);
}
pub(crate) fn uh_send_load(unit_type: i32) {
    send(M::kMessageLoadUnitData, &[V::integer(unit_type as i64), V::integer(1)]);
}
// ---- the improvement button's (EEUIBUpgrade.cpp)

/// `unit->mUnitClass->GetUnitType()` (a `long`).
pub(crate) fn up_unit_type(unit: usize, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(class_of(unit, sim_world), |rec| rec.fields.mUnitType, sim_world) as i32 as i64
}
pub(crate) fn up_class_exists(unit_type: i64, sim_world: &ee_sim::World) -> bool {
    r::uc_at_in(sim_world, unit_type as i32 as usize) != 0
}
/// `gUnitClassTable[unit_type]->GetTechnology()`.
pub(crate) fn up_class_technology(unit_type: i64, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(
        r::uc_at_in(sim_world, unit_type as i32 as usize),
        |rec| rec.fields.mTechnology,
        sim_world,
    ) as i64
}

// ---- the status box's (EEUIFMGStatusBox.cpp)

/// `mUnit->GetUnitClass()->mCategory == kUnitCategoryGate`.
pub(crate) fn sb_is_gate(call: &BoxCallHead, sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::records::with_class(
        class_of(r::unit_handle_opt(call.o.mUnit, sim_world), sim_world),
        |rec| rec.fields.mCategory,
        sim_world,
    ) == ee_sim::unit_ids::EEUnitCategory::kUnitCategoryGate as u32
}
pub(crate) fn sb_class_armor(call: &BoxCallHead, index: i64, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(
        class_of(r::unit_handle_opt(call.o.mUnit, sim_world), sim_world),
        |rec| rec.fields.mArmor,
        sim_world,
    )[index as usize] as i64
}
pub(crate) fn sb_complex_unit_type(call: &BoxCallHead, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(
        class_of(r::unit_handle_opt(call.o.mComplex, sim_world), sim_world),
        |rec| rec.fields.mUnitType,
        sim_world,
    ) as i64
}
// ---- the command buttons' (EEUIFMGStatusButton.cpp)

pub(crate) fn sbt_unit_get_power(unit: usize, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_unit(unit, |rec| rec.complex.mPower, sim_world) as i64
}
pub(crate) fn sbt_unit_cloaked(unit: usize, sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::records::with_unit(unit, |rec| rec.complex.mCloaked, sim_world) > 0
}
pub(crate) fn sbt_unit_is_priest(unit: usize, sim_world: &ee_sim::World) -> bool {
    uc_is::is_priest(class_of(unit, sim_world) as u64)
}
pub(crate) fn sbt_first_category(rec: &FormCallHead, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(
        class_of(r::unit_handle_opt(rec.o.mFirst, sim_world), sim_world),
        |rec| rec.fields.mCategory,
        sim_world,
    ) as i64
}
pub(crate) fn sbt_first_type(rec: &FormCallHead, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(
        class_of(r::unit_handle_opt(rec.o.mFirst, sim_world), sim_world),
        |rec| rec.fields.mUnitType,
        sim_world,
    ) as i64
}
pub(crate) fn sbt_send_unload(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let first = r::unit_handle_opt(rec.o.mFirst, sim_world);
    let u = r::with_unit(first, |rec| rec.rts, sim_world);
    send(
        M::kMessageUnloadTransport,
        &[id_of(first, sim_world), V::integer(u.mTileX as i64), V::integer(u.mTileY as i64)],
    );
}
pub(crate) fn send_research(unit: u32, technology: i32, shift: bool) {
    let values = [V::integer(unit as i64), V::integer(technology as i64), V::integer(shift as i64)];
    send(M::kMessageResearchTechnology, &values);
}
pub(crate) fn send_remove_research(unit: u32, technology: i32, shift: bool) {
    let values = [V::integer(unit as i64), V::integer(technology as i64), V::integer(0), V::integer(shift as i64)];
    send(M::kMessageRemoveTechnology, &values);
}
/// `gUnitClassTable[index]`.
pub(crate) fn sbt_class(rec: &FormCallHead, index: i64, sim_world: &ee_sim::World) -> usize {
    rec.class_at(index, |c| c.as_handle() as usize, sim_world).unwrap_or(0)
}
/// `class->IsLandBuilding()` (the class kinds' dispatch).
pub(crate) fn sbt_class_is_land_building(class: usize) -> bool {
    crate::gamecpp::gameops_direct::uc_is_land_building(class, &[], &[]) != 0
}
/// `class->GetPopulationCost()` (`mWeight`).
pub(crate) fn sbt_class_population(class: usize, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(class, |rec| rec.fields.mWeight, sim_world) as i64
}
/// `gUnitSetManager.GetSet(0x2f)->Contains(unit)` (false without the set).
pub(crate) fn sbt_in_fanatic_set(rec: &FormCallHead, unit: i64, sim_world: &ee_sim::World) -> bool {
    rec.owner.is_some_and(|_owner| {
        let world = &*sim_world;
        ee_sim::app::unit_sets::contains_in(world, 0x2f, unit as u32)
    })
}
pub(crate) fn sbt_main_group_l1c(value: i64) {
    update_group(main_game_form(), |group| group.mL1C = value as i32)
}
pub(crate) fn sbt_main_group_reset() {
    update_group(main_game_form(), |group| group.mReset.set(true))
}

// ---- the main panel group's (EEUIFMGMainGroup.cpp)

pub(crate) fn mg_player_human(player: usize, sim_world: &ee_sim::World) -> bool {
    crate::ui_runtime::ui_objects::ui().is_some_and(|_ui| r::player_is_human(player, sim_world))
}

// ---- the icon bar's (EEUICUnitIconBar.cpp)

pub(crate) fn ib_class_transport(unit: usize, sim_world: &ee_sim::World) -> bool {
    uc_is::is_transport(class_of(unit, sim_world) as u64)
}
pub(crate) fn ib_class_air_base(unit: usize, sim_world: &ee_sim::World) -> bool {
    uc_is::is_air_base(class_of(unit, sim_world) as u64)
}
pub(crate) fn ib_class_paratrooper_bomber(unit: usize, sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::records::with_class(class_of(unit, sim_world), |rec| rec.fields.mIsParatrooperBomber, sim_world)
}
pub(crate) fn ib_class_family(unit: usize, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(class_of(unit, sim_world), |rec| rec.fields.mFamily, sim_world) as i64
}

// ---- the mini map's and the events' sends

pub(crate) fn mm_send_flare(x: i64, y: i64) {
    send(M::kMessageSendFlare, &[long(x), long(y)]);
}
/// `EENewMRecord(kMessageEndCinematic, {gWorld.mSavedGameSpeed})`.
pub(crate) fn ev_end_cinematic(sim_world: &ee_sim::World) {
    send(
        M::kMessageEndCinematic,
        &[V::float(crate::gamecpp::records::world_fields(&sim_world.shared).mSavedGameSpeed)],
    );
}
pub(crate) fn send_saved_group_select(group: u32, center_camera: bool) {
    send(M::kMessageSavedGroupSelect, &[V::integer(group as i64), V::integer(center_camera as i64)]);
}
pub(crate) fn send_saved_group_add_selection(group: u32) {
    send(M::kMessageSavedGroupAddSelection, &[V::integer(group as i64)]);
}
pub(crate) fn send_saved_group_create(group: u32) {
    send(M::kMessageSavedGroupCreate, &[V::integer(group as i64)]);
}
pub(crate) fn send_saved_group_clear(group: u32) {
    send(M::kMessageSavedGroupClear, &[V::integer(group as i64)]);
}
/// `((EEUIFMainGame*)main)->Rust(which, a)`.
pub(crate) fn uim_main_rust(main: usize, which: u32, a: i64, sim_world: &mut ee_sim::World) {
    main_form_ffi::member_of(main as *mut c_void, which, a, sim_world);
}

// ---- the actions the HUD makes (`new EEAScroll`, ...: each an `EEARust` of its kind and nothing more)

use crate::commands::game_actions::{ActionKind, EeScreensGaFields as GaF};
use crate::gamecpp::game_actions_cpp_host::GameAction;

pub(crate) fn mf_scroll_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::Scroll);
    drop(with_objects(form(rec) as usize, |o| core::mem::replace(&mut o.mScroll, action)));
}
pub(crate) fn mf_mouse_click_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::MouseClick);
    drop(with_objects(form(rec) as usize, |o| core::mem::replace(&mut o.mMouseClick, action)));
}
pub(crate) fn mf_lasso_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::Lasso);
    drop(with_objects(form(rec) as usize, |o| core::mem::replace(&mut o.mLasso, action)));
}
pub(crate) fn mf_build_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::Build);
    drop(with_objects(form(rec) as usize, |o| core::mem::replace(&mut o.mBuild, action)));
}
pub(crate) fn mf_calamity_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::Calamity);
    drop(with_objects(form(rec) as usize, |o| core::mem::replace(&mut o.mCalamity, action)));
}
/// `mBuild->mTechnology = value`.
pub(crate) fn mf_set_build_tech(rec: &FormCallHead, value: i64) {
    with_objects(form(rec) as usize, |o| {
        if o.mBuild.handle() != 0 {
            o.mBuild.fields().mTechnology = value as i32;
        }
    });
}
/// `mCalamity->SetCalamity(calamity, the call's class)`.
pub(crate) fn mf_calamity_set(rec: &FormCallHead, calamity: i32) {
    with_objects(form(rec) as usize, |o| {
        if o.mCalamity.handle() == 0 {
            return;
        }
        let mut a = o.mCalamity.fields();
        a.mTechnology = calamity;
        a.mCalamityClass = core::num::NonZeroUsize::new(rec.o.mCalamity as usize);
    });
}
/// `mCalamity->SetCasterID(mCaster->mUnitID)`.
pub(crate) fn mf_calamity_set_caster(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let id = crate::gamecpp::records::with_unit(
        r::unit_handle_opt(rec.o.mCaster, sim_world),
        |rec| rec.rts.mUnitID,
        sim_world,
    ) as i32;
    with_objects(form(rec) as usize, |o| {
        if o.mCalamity.handle() != 0 {
            o.mCalamity.fields().mCasterID = id;
        }
    });
}
/// `(mFirst = the selected group's first unit) != NULL`.
pub(crate) fn mf_first_from_group(rec: &mut FormCallHead, sim_world: &ee_sim::World) -> bool {
    let first = crate::ui_runtime::uit_world::selected_first_unit(sim_world);
    rec.o.mFirst = r::arena_unit_id(first as u64, sim_world);
    first != 0
}
pub(crate) fn mf_caster_first(rec: &mut FormCallHead, sim_world: &ee_sim::World) {
    let first = crate::ui_runtime::uit_world::selected_first_unit(sim_world);
    rec.o.mCaster = r::arena_unit_id(first as u64, sim_world)
}
/// `gCommunications->GetIsGamePaused()`.
pub(crate) fn mf_comms_paused() -> bool {
    es_direct::server_paused(crate::gamecpp::globals::get!(gCommunications) as usize)
}
/// `(long)the local player's total population`.
pub(crate) fn mf_population(sim_world: &ee_sim::World) -> i64 {
    player_economy(es_direct::current_player(sim_world), |e| i64::from(e.total_population(false, false)), sim_world)
}
fn player_economy<R>(
    player: usize,
    read: impl FnOnce(ee_sim::units::player_econ::game::EconomyView<'_>) -> R,
    sim_world: &ee_sim::World,
) -> R {
    {
        let world = &*sim_world;
        read(ee_sim::units::player_econ::game::EconomyView { world, player: player as u64 })
    }
}
/// `mComplex->GetPlayer()`'s count of queued improvements.
pub(crate) fn sb_count_queued(call: &BoxCallHead, improvement: i64, kind: i64, sim_world: &ee_sim::World) -> i64 {
    let player = r::unit_player(r::unit_handle_opt(call.o.mComplex, sim_world), sim_world);
    i64::from(player_economy(player, |e| e.queued(improvement as u32, kind as i32), sim_world))
}

// ---- the button objects (`EEButtonObject`: a view of gamecpp db_media.rs `EeGameButton`)

/// `EEButtonObject::Get(index)` (NULL past the table).
fn button_at(index: u32) -> usize {
    ee_data::db_tables::buttons().at(index as usize)
}
use crate::ui_runtime::uit_direct::button_fields;
pub(crate) fn mg_button_object(index: u32) -> usize {
    button_at(index as u32)
}
pub(crate) fn mg_object_has_hot_key(index: u32) -> bool {
    mg_object_hot_key(index) != 0
}
pub(crate) fn mg_object_hot_key(index: u32) -> usize {
    button_fields(button_at(index)).map_or(0, |button| crate::input::hotkeyobj::database_key(button.mHotKeyIndex).0)
}
pub(crate) fn command_icon(target: crate::hud::status_button::CommandTarget, sim_world: &ee_sim::World) -> Option<i32> {
    use crate::hud::status_button::CommandTarget;
    let object = match target {
        CommandTarget::Button(index) => button_at(index),
        CommandTarget::Research(research) => {
            let node = tt::get(current_tree(sim_world), research.technology, sim_world)?;
            tt::button(node, sim_world) as usize
        }
    };
    button_fields(object).map(|button| button.mID)
}

// ---- the events, the players, the mini map's flare, the texts

pub(crate) fn end_cinematic_event_new() -> usize {
    crate::ui_host::cpp_direct::screen_event_new(crate::ui_runtime::cpp_events::EE_SCREENS_EV_END_CINEMATIC)
}
/// Register the player’s herds or towns with the continent manager.
fn player_register(
    player: u32,
    kind: ee_sim::units::player_areas::AreaKind,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    use ee_sim::units::player_areas::Areas;
    let world = r::PublishedWorld::from_world(sim_world);
    ee_sim::units::player_native::OwnedPlayerAreas { player: world.at(player as i64) as u64, owner }
        .register_areas(kind, sim_world)
}
pub(crate) fn player_register_herds(player: u32, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    player_register(player, ee_sim::units::player_areas::AreaKind::Herd, sim_world, owner)
}
pub(crate) fn player_assign_herds(player: u32, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    use ee_sim::units::player_areas::Areas;
    let world = r::PublishedWorld::from_world(sim_world);
    ee_sim::units::player_native::OwnedPlayerAreas { owner, player: world.at(player as i64) as u64 }
        .assign_herds(sim_world)
}
pub(crate) fn player_register_towns(player: u32, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    player_register(player, ee_sim::units::player_areas::AreaKind::Town, sim_world, owner)
}
pub(crate) fn player_assign_towns(player: u32, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    use ee_sim::units::player_areas::Areas;
    let world = r::PublishedWorld::from_world(sim_world);
    ee_sim::units::player_native::OwnedPlayerAreas { owner, player: world.at(player as i64) as u64 }
        .assign_towns(sim_world)
}
/// `gResource->GetString(id, text)`: the text left alone without the string.
fn load_string(id: i64, text: &mut CppWide) {
    if let Some(s) = crate::hud::hud_direct::resource_string(id) {
        text.assign_bytes(s);
    }
}
pub(crate) fn sbt_text_string(rec: &mut FormCallHead, id: i64) {
    rec.text.with_wide(|text| load_string(id as u32 as i64, text))
}
/// `gResource->GetString(mUnit->GetUnitClass()->mNameStringID, mText)`.
pub(crate) fn sb_text_class_name(call: &mut BoxCallHead, sim_world: &ee_sim::World) {
    let id = crate::gamecpp::records::with_class(
        class_of(r::unit_handle_opt(call.o.mUnit, sim_world), sim_world),
        |rec| rec.fields.mNameStringID,
        sim_world,
    ) as i64;
    if let Some(s) = crate::hud::hud_direct::resource_string(id) {
        call.text.assign_bytes(s);
    }
}

// ---- the unit hack (`EEUIFMGUnitHack`: the form's [`UnitHack`], Rust-made since UI round 14)

use crate::hud::unit_hack::UnitHack;
use crate::hud::unit_hack_calls::{FormHost, UnitHackState, UnitLists};
use crate::ui_host::game_cpp::Ffi;

pub(crate) fn mf_new_unit_hack(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let units = {
        let world = &*sim_world;
        UnitHack::new(world.unit_classes())
    };
    let lists = UnitLists::default();
    with_objects(form(rec) as usize, |o| o.mUnitHack = Some(Box::new(UnitHackState { units, lists })));
}

pub(crate) fn mfb_unit_hack_delete(form: usize) {
    drop(with_objects(form, |o| o.mUnitHack.take()));
}

/// A reentrant call finds no active tool, as with the original form host.
fn with_hack(form: *mut c_void, f: impl FnOnce(&UnitHack, &mut FormHost<'_, Ffi>)) {
    if let Some(mut state) = with_objects(form as usize, |o| o.mUnitHack.take()).flatten() {
        f(&state.units, &mut FormHost { player: 0, c: &mut Ffi, lists: &mut state.lists });
        with_objects(form as usize, |o| {
            o.mUnitHack.get_or_insert(state);
        });
    }
}
pub(crate) fn hack_update(rec: &FormCallHead, x: f32, y: f32, sim_world: &ee_sim::World) {
    with_hack(form(rec), |hack, host| {
        host.player = crate::hud::hud_views::local_player_id(rec.scope);
        hack.update(host, [x, y], sim_world)
    })
}
/// (`EEUIFMGUnitHack::Fn157269`: an empty body)
pub(crate) fn hack_point(_rec: &FormCallHead, _x: f32, _y: f32) {}
pub(crate) fn hack_place(rec: &FormCallHead, x: f32, y: f32, sim_world: &ee_sim::World) {
    with_hack(form(rec), |hack, host| {
        host.player = crate::hud::hud_views::local_player_id(rec.scope);
        hack.place_unit(host, [x, y], sim_world)
    })
}
pub(crate) fn mf_fill_hack(rec: &FormCallHead) {
    with_hack(form(rec), |hack, host| hack.fill_combo_box(host))
}
pub(crate) fn ev_load_unit(form: usize) {
    with_hack(form as *mut c_void, |hack, host| hack.load_unit_data(host))
}

// ---- the session's and the local player's

/// `static_cast<EEServer*>(gCommunications)->mNumLoadResponses = 0`.
pub(crate) fn server_clear_load_responses() {
    let comms = crate::gamecpp::globals::get!(gCommunications) as usize;
    crate::gamecpp::session_objs::with_server_tail(comms, |t| t.mNumLoadResponses = 0);
}
/// `static_cast<EEClient*>(gCommunications)->mServerLostAfterLoading`.
pub(crate) fn ug_server_lost_after_loading() -> bool {
    let comms = crate::gamecpp::globals::get!(gCommunications) as usize;
    crate::gamecpp::session_objs::with_client_tail(comms, |t| t.mServerLostAfterLoading)
}
/// `gWorld.GetCurrentPlayer()->mGroups[group]`.
pub(crate) fn player_group(group: u32, sim_world: &ee_sim::World) -> usize {
    crate::hud::hud_views::hot_key_group(group, sim_world)
}

// ---- the placements' world calls (placement_ffi.rs; were EEUIBuildGate.cpp's and EEUIBuildWall.cpp's shims)

/// `gUIManager->GetMainGameForm()->mIsCursorLocked = false`.
pub(crate) fn pl_unlock_cursor() {
    crate::hud::main_form_fields::with_fields(main_game_form() as usize, |form| form.mIsCursorLocked = false);
}
/// `gUIManager->GetMainGameForm()->SetUIState(0)`.
pub(crate) fn pl_main_cancel(sim_world: &mut ee_sim::World) {
    main_form_ffi::set_ui_state_of(main_game_form(), 0, sim_world)
}
pub(crate) fn pl_gate_highlight(
    owner: &crate::sim_world::WorldCell,
    player: i32,
    wall_type: i32,
    sim_world: &mut ee_sim::World,
) {
    ee_sim::units::ucb_gate::highlight_gate_walls(
        &mut ee_sim::units::ucb_gate::game::OwnedGate(owner),
        r::player_at(&sim_world.shared, player as usize) as u64,
        i64::from(wall_type),
        sim_world,
    )
}
pub(crate) fn pl_gate_unhighlight(
    owner: &crate::sim_world::WorldCell,
    player: i32,
    wall_type: i32,
    sim_world: &mut ee_sim::World,
) {
    ee_sim::units::ucb_gate::clear_gate_highlights(
        &mut ee_sim::units::ucb_gate::game::OwnedGate(owner),
        r::player_at(&sim_world.shared, player as usize) as u64,
        i64::from(wall_type),
        sim_world,
    )
}

// ---- the UI object's members (`EEUserInterface`'s: each a Rust export; the `ui` argument is `gUserInterface`)

use crate::ui_host::ui_calls_ffi as uic;

pub(crate) fn uim_pause(_ui: usize) {
    uic::ee_screens_ui_pause_graphics()
}
pub(crate) fn uim_resume(_ui: usize) {
    crate::ui_runtime::ui_objects_ffi::ee_screens_ui_resume_graphics()
}
pub(crate) fn ui_resume_graphics(_ui: usize) {
    crate::ui_runtime::ui_objects_ffi::ee_screens_ui_resume_graphics()
}
/// `gUserInterface->Post(message, p1, p2)`.
fn ui_post(message: u32, p1: usize, p2: usize) -> i32 {
    crate::ui_runtime::ui_objects::ui_post(message, p1 as *mut c_void, p2 as *mut c_void)
}
/// `gUserInterface->OpenForm(form)`.
pub(crate) fn ev_open_form(form: usize) -> i32 {
    ui_post(0x40d, form, 0)
}
/// `gUserInterface->PostSelectEditorTab(tab, page)`.
pub(crate) fn sh_post_select_tab(tab: u8, page: i32) {
    ui_post(0x421, tab as usize, page as isize as usize);
}
/// `ResizeGameScreen(gGameWindowWidth, gGameWindowHeight, a, b)`.
fn resize_game(a: bool, b: bool, sim_world: &mut ee_sim::World) {
    let s = r::settings_snapshot();
    uic::ee_screens_ui_resize_game_screen(s.mGameWindowWidth as u32, s.mGameWindowHeight as u32, a, b, sim_world)
}
pub(crate) fn uim_resize_game(_ui: usize, sim_world: &mut ee_sim::World) {
    resize_game(true, true, sim_world)
}
pub(crate) fn ug_resize_game(_ui: usize, a: bool, b: bool, sim_world: &mut ee_sim::World) {
    resize_game(a, b, sim_world)
}
pub(crate) fn uim_resize_menu(_ui: usize, sim_world: &mut ee_sim::World) {
    es_direct::rc_resize_menu(sim_world)
}
/// `ResizeGameScreen(ee_gamecpp_menu_width(gGameWindowWidth, gGameWindowHeight), EEMenuHeight(), a, b)`.
pub(crate) fn ug_resize_menu(_ui: usize, a: bool, b: bool, sim_world: &mut ee_sim::World) {
    let s = r::settings_snapshot();
    let width = crate::gamecpp::posix_main::ee_gamecpp_menu_width(s.mGameWindowWidth, s.mGameWindowHeight);
    uic::ee_screens_ui_resize_game_screen(width as u32, menu_height(), a, b, sim_world)
}
/// `(uint32_t)EEMenuHeight()`.
pub(crate) fn menu_height() -> u32 {
    crate::gamecpp::posix_main::menu_height() as u32
}
pub(crate) fn uim_delete_error_data(data: usize) {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        drop(ui.take_answer(data));
    }
}

// ---- the main game form's members on a call record of the form alone (`EEUIFMGFormCall(form)`)

/// Each HUD action owns its temporary text and starts with no picked object.
pub(crate) fn with_form_call<R>(
    scope: crate::sim_world::WorldScope<'static>,
    form: *mut c_void,
    f: impl FnOnce(&mut FormCallHead) -> R,
) -> R {
    with_form_args(scope, form, |_| {}, f)
}

pub(crate) fn with_form_args<R>(
    mut scope: crate::sim_world::WorldScope<'static>,
    form: *mut c_void,
    init: impl FnOnce(&mut crate::hud::hud_direct::EeScreensFormCallObjects),
    f: impl FnOnce(&mut FormCallHead) -> R,
) -> R {
    let mut o = crate::hud::hud_direct::EeScreensFormCallObjects { mForm: form, ..Default::default() };
    init(&mut o);
    // A stale form must never pick up the replacement HUD's owner.
    let state = crate::ui_runtime::world_form::get(form);
    let hud = state.as_ref().and_then(|state| state.hud.as_ref());
    scope.owner = hud.map(|hud| hud.owner);
    f(&mut FormCallHead {
        o,
        owner: scope.owner,
        session: hud.map(|hud| hud.session.clone()),
        ..FormCallHead::new(&scope)
    })
}

pub(crate) fn md_set_entity_group(rec: &FormCallHead, group: i64, sim_world: &mut ee_sim::World) {
    let group = group as i32 as i64;
    with_form_call(crate::sim_world::WorldScope::outputs(sim_world), form(rec), |call| {
        main_form_ffi::ee_screens_main_form_entity_group(call, group, sim_world)
    })
}

// ---- HUD improvement costs and eligibility

fn upgrade_owner(unit: i64, sim_world: &ee_sim::World) -> (usize, u32) {
    let ty =
        crate::gamecpp::records::with_class(class_of(unit as usize, sim_world), |rec| rec.fields.mUnitType, sim_world);
    (r::unit_player(unit as usize, sim_world), ty)
}
pub(crate) fn can_buy_improvement(
    unit: i64,
    attribute: i64,
    reason: &mut ee_base::ustring::UWideString,
    sim_world: &ee_sim::World,
) -> i64 {
    let (player, ty) = upgrade_owner(unit, sim_world);
    i64::from(player_economy(player, |e| e.can_buy(ty, attribute as i32, Some(reason), sim_world), sim_world))
}
pub(crate) fn improvement_maxed(unit: i64, attribute: i64, sim_world: &ee_sim::World) -> i64 {
    let (player, ty) = upgrade_owner(unit, sim_world);
    i64::from(player_economy(player, |e| e.maxed(ty, attribute as i32, sim_world), sim_world))
}
pub(crate) fn improvement_level(unit: i64, attribute: i64, sim_world: &ee_sim::World) -> i64 {
    let (player, ty) = upgrade_owner(unit, sim_world);
    i64::from(player_economy(player, |e| e.level(ty, attribute as i32), sim_world))
}

// ---- the command buttons' production and calamity reads
fn can_produce(
    owner: &crate::sim_world::WorldCell,
    technology: i32,
    class: i32,
    count: i32,
    reason: Option<&mut CppWide>,
    sim_world: &mut ee_sim::World,
) -> bool {
    ee_sim::units::player_kind::can_produce(
        owner,
        es_direct::current_player(sim_world) as u64,
        (technology, class, count),
        true,
        3,
        reason,
        sim_world,
    )
}
pub(crate) fn can_produce_research(
    rec: &mut FormCallHead,
    research: crate::hud::status_button::Research,
    count: i64,
    sim_world: &mut ee_sim::World,
) -> bool {
    let owner = rec.owner.or(rec.scope.owner).expect("production query requires world");
    rec.text.with_wide(|text| {
        can_produce(owner, research.technology, research.unit_type as i32, count as i32, Some(text), sim_world)
    })
}
pub(crate) fn can_produce_quiet(
    rec: &FormCallHead,
    r: crate::hud::status_button::Research,
    sim_world: &mut ee_sim::World,
) -> bool {
    can_produce(
        rec.owner.or(rec.scope.owner).expect("production query requires world"),
        r.technology,
        r.unit_type as i32,
        1,
        None,
        sim_world,
    )
}
pub(crate) fn mf_can_produce(rec: &mut FormCallHead, technology: i64, sim_world: &mut ee_sim::World) -> i64 {
    let unit = r::unit_handle_opt(rec.o.mUnit, sim_world);
    let class = crate::gamecpp::records::with_class(
        class_of(complex_of(unit, sim_world), sim_world),
        |rec| rec.fields.mUnitType,
        sim_world,
    ) as i32;
    let owner = rec.owner.or(rec.scope.owner).expect("production query requires world");
    rec.text.with_wide(|text| can_produce(owner, technology as i32, class, 1, Some(text), sim_world)) as i64
}
/// `calamity->GetCost()` (an `EECalamityClass*`).
pub(crate) fn sbt_calamity_cost(calamity: usize) -> i64 {
    crate::ui_runtime::ui_objects::ui()
        .and_then(|ui| {
            crate::gamecpp::calamity_objects::calamity_class_fields(&ui.session.environment.calamities, calamity as u64)
        })
        .map_or(0, |class| class.mCost as i64)
}
pub(crate) fn mf_calamity_target_kind(rec: &FormCallHead) -> i64 {
    let calamity = rec.o.mCalamity;
    crate::ui_runtime::ui_objects::ui()
        .and_then(|ui| {
            crate::gamecpp::calamity_objects::calamity_class_fields(&ui.session.environment.calamities, calamity as u64)
        })
        .map_or(0, |class| ee_sim::tech::calamity_class::target_kind(class.mClassEnum as i32) as i32 as i64)
}
pub(crate) fn sbt_trade_price(resource: i64, buy: bool, sim_world: &ee_sim::World) -> i64 {
    let player = es_direct::current_player(sim_world);
    i64::from(ee_sim::netmsg::execute::ffi::player_trade_price_in(sim_world, player, resource as i32, buy))
}

// ---- the tech tree's (ee_game tech_tree objects.rs: a tree's and a node's members as the C++ inline ones made them)

use crate::tech_tree::objects as tt;

/// `gWorld.GetCurrentPlayer()->GetTechTree()`.
fn current_tree(sim_world: &ee_sim::World) -> usize {
    tt::player_tree(es_direct::current_player(sim_world), sim_world)
}
pub(crate) fn mg_node_available(node: usize, sim_world: &ee_sim::World) -> bool {
    tt::is_available(tt::live(node), sim_world)
}
fn current_node(_rec: &FormCallHead, technology: i32, sim_world: &ee_sim::World) -> Option<ee_sim::ids::TechNodeId> {
    (|world: &ee_sim::World| {
        let player = ee_sim::world::WorldView::from_world(world)?.current_player_in(world)?;
        world.tech().tree_get(player.player().objects.mTechnologies?, technology)
    })(sim_world)
}
pub(crate) fn research_node(rec: &FormCallHead, technology: i32, sim_world: &ee_sim::World) -> usize {
    tt::handle_of(current_node(rec, technology, sim_world))
}
pub(crate) fn mf_node_load(rec: &mut FormCallHead, technology: i64, sim_world: &ee_sim::World) {
    rec.o.mNode = current_node(rec, technology as i32, sim_world);
}
/// `node->Contains(unit)`.
pub(crate) fn sbt_node_contains(node: usize, unit: i64, sim_world: &ee_sim::World) -> bool {
    {
        let world = &*sim_world;
        world.tech().node_data(tt::live(node)).expect("a loaded tech node's data").contains_class(unit as i32)
    }
}
/// The current tree's node of a technology (the buttons and the shell ask for the tree's own).
fn tree_node(tree: usize, technology: i64, sim_world: &ee_sim::World) -> ee_sim::ids::TechNodeId {
    tt::get(tree, technology as i32, sim_world).expect("the tree's tech node")
}
/// `mBuildGate.mWallType = the node's first unit class`.
pub(crate) fn mf_gate_wall_type_from_node(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let node = rec.o.mNode.expect("the form's tech node");
    let wall_type = tt::unit_class(node, 0, sim_world);
    if let Some(gate) = crate::hud::main_form_fields::gate(form(rec) as usize) {
        gate.set(|g| g.wall_type = wall_type);
    }
}
pub(crate) fn sh_tree_depends(tree: usize, technology: i64, on: i64, sim_world: &ee_sim::World) -> i64 {
    let tree = tt::live_tree(tree);
    i64::from(tt::tree_depends(tree, (technology as i32, on as i32), sim_world))
}
pub(crate) fn sh_tree_set_obsoleted(
    owner: &crate::sim_world::WorldCell,
    tree: usize,
    technology: i64,
    obsoleted: bool,
    sim_world: &mut ee_sim::World,
) {
    crate::tech_tree::host::tree(owner, tree).set_editor_obsoleted(
        tree_node(tree, technology, sim_world),
        obsoleted,
        true,
        sim_world,
    );
}
/// `tree->Get(technology)->mEpoch <= tree->mCurrentEpoch`.
pub(crate) fn sh_tree_epoch_reached(tree: usize, technology: i64, sim_world: &ee_sim::World) -> bool {
    tt::nf(tree_node(tree, technology, sim_world), sim_world).mEpoch as i64 <= tt::current_epoch(tree, sim_world)
}
pub(crate) fn sh_tree_obsoleted(tree: usize, technology: i64, sim_world: &ee_sim::World) -> i64 {
    tt::nf(tree_node(tree, technology, sim_world), sim_world).mScenEditorObsoleted as i64
}
/// The portrait's name being built (`EEScratch<UWideString>(kScratchPTName)`).
fn pt_name() -> &'static mut CppWide {
    crate::gamecpp::records::ref_mut(crate::ui_host::str_direct::scratch(
        crate::ui_host::scratch::WideSlot::kScratchPTName,
    ))
}
pub(crate) fn pt_name_node(node: usize, sim_world: &ee_sim::World) {
    load_string(tt::nd(tt::live(node), sim_world).mNameID as i64, pt_name())
}
pub(crate) fn pt_name_unit_class(node: usize, sim_world: &ee_sim::World) {
    let class = r::uc_at_in(sim_world, tt::nd(tt::live(node), sim_world).mUnitClass as usize);
    load_string(crate::gamecpp::records::with_class(class, |rec| rec.fields.mNameStringID, sim_world) as i64, pt_name())
}
pub(crate) fn mf_text_epoch_title(rec: &mut FormCallHead, sim_world: &ee_sim::World) {
    let id = (|world: &ee_sim::World| {
        let player = ee_sim::world::WorldView::from_world(world)?.current_player_in(world)?;
        let epoch = world.tech().tree_fields(player.player().objects.mTechnologies?).mCurrentEpoch;
        Some(world.tech().epoch_title_id(epoch))
    })(sim_world)
    .expect("a live tech tree");
    rec.text.with_wide(|text| load_string(id as i32 as i64, text))
}
pub(crate) fn hud_node_cost(rec: &mut FormCallHead, r: crate::hud::status_button::Research, sim_world: &ee_sim::World) {
    let node = tt::live(research_node(rec, r.technology, sim_world));
    rec.text.with_wide(|text| {
        crate::tech_tree::host::ee_gamecpp_tech_cost_string(
            node,
            r.unit_type as i32,
            1.0,
            core::ptr::from_mut(text).cast(),
            sim_world,
        )
    })
}
pub(crate) fn improvement_cost(node: usize, unit: usize, factor: f32, out: &mut CppWide, sim_world: &ee_sim::World) {
    let class =
        crate::gamecpp::records::with_class(class_of(unit, sim_world), |rec| rec.fields.mUnitType, sim_world) as i32;
    crate::tech_tree::host::ee_gamecpp_tech_cost_string(
        tt::live(node),
        class,
        factor,
        core::ptr::from_mut(out).cast(),
        sim_world,
    )
}

// ---- the media and the sounds (`EEMedia::Get`, `EESoundObject::Get`: the db tables' rows)

fn row(table: &ee_data::db_tables::EeDbPtrTable, index: u32) -> *mut c_void {
    table.at(index as usize)
}
pub(crate) fn mf_media_get(rec: &mut FormCallHead, media: i64) {
    let media = row(ee_data::db_tables::media(), media as i32 as u32);
    rec.o.mMedia = media
}
/// `mOldMedia = EEMedia::Get(mForm->mMediaID)`.
pub(crate) fn mf_media_old_load(rec: &mut FormCallHead, sim_world: &mut ee_sim::World) {
    use crate::hud::main_form::{EE_SCREENS_MF_FIELD_MEDIA_ID, EE_SCREENS_MF_OP_FIELD};
    let id = main_form_ffi::op(
        rec,
        EE_SCREENS_MF_OP_FIELD,
        EE_SCREENS_MF_FIELD_MEDIA_ID,
        0,
        &mut Default::default(),
        sim_world,
    );
    let media = row(ee_data::db_tables::media(), id as u32);
    rec.o.mOldMedia = media
}
pub(crate) fn mf_media_load(rec: &FormCallHead) {
    let media = rec.o.mMedia;
    if ee_data::db_tables::media().contains(media as u64) {
        crate::preload_media::media_load(media as usize, true);
    }
}
pub(crate) fn mf_old_media_unload(rec: &FormCallHead) {
    let media = rec.o.mOldMedia;
    if ee_data::db_tables::media().contains(media as u64) {
        crate::preload_media::media_load(media as usize, false);
    }
}
pub(crate) fn sound_unload_media(sound: usize) {
    crate::preload_media::sound_unload_media(sound);
}

// ---- the session (`gCommunications`' members: each a call on its Rust object)

use ee_net::net::ffi_comms::EeNetCommsField;

fn comms() -> crate::gamecpp::net::Net {
    crate::gamecpp::net::net(crate::gamecpp::globals::get!(gCommunications) as *const c_void)
}
/// `server->UnpauseGame()`.
pub(crate) fn server_unpause(server: usize) {
    if let Some(s) = crate::gamecpp::net::net(server as *const c_void).server {
        crate::gamecpp::net::pause_game(s, false);
    }
}
pub(crate) fn server_set_humans(humans: u32) {
    comms().set(EeNetCommsField::NumHumanPlayers, humans as u8 as u32)
}
pub(crate) fn server_set_multiplayer(multiplayer: bool) {
    comms().set(EeNetCommsField::IsMultiplayerSession, multiplayer as u32)
}
pub(crate) fn client_disconnect() {
    if let Some(c) = comms().client {
        c.disconnect().ok();
    }
}
pub(crate) fn client_start_threads() {
    if let Some(c) = comms().client {
        c.start_threads().ok();
    }
}
/// `gCommunications->ProcessLocalUserInput(message, kSlotNone)`.
pub(crate) fn ib_send(message: usize) {
    es_direct::send_local(message);
}

// ---- the main panel group's and the portrait's unit reads

/// `unit->GetComplexUnit()->mCitizenBuildQueue.len()`.
pub(crate) fn mg_queue_size(unit: usize, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_unit(
        complex_of(unit, sim_world),
        |rec| rec.complex.mCitizenBuildQueue.len(),
        sim_world,
    ) as i64
}
/// `unit->GetComplexUnit()->GetCitizenBuildTarget(index)->GetClass()->GetTechnology()`.
pub(crate) fn mg_queue_key(unit: usize, index: u32, sim_world: &ee_sim::World) -> i64 {
    let target = r::unit_handle_opt(
        crate::gamecpp::records::with_unit(
            complex_of(unit, sim_world),
            |rec| rec.complex.mCitizenBuildQueue[index as usize],
            sim_world,
        ),
        sim_world,
    );
    crate::gamecpp::records::with_class(class_of(target, sim_world), |rec| rec.fields.mTechnology, sim_world) as i64
}
pub(crate) fn mg_remove_cloak(unit: usize, sim_world: &mut ee_sim::World) {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ee_sim::units::uu_cloak::remove_cloak_effect(ui.owner, unit as u64, sim_world)
    }
}
pub(crate) fn mg_add_cloak(unit: usize, sim_world: &mut ee_sim::World) {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ee_sim::units::uu_cloak::add_cloak_effect(ui.owner, unit as u64, sim_world)
    }
}
pub(crate) fn pt_researched(unit: usize, sim_world: &ee_sim::World) -> i64 {
    crate::hud::hud_views::portrait_queue(unit, sim_world).0.unwrap_or(0x10) as i32 as i64
}
pub(crate) fn pt_progress(unit: usize, sim_world: &ee_sim::World) -> f32 {
    crate::hud::hud_views::portrait_queue(unit, sim_world).1
}

// ---- the map's tiles

/// `(long)f` as the x86 conversion makes it (the indefinite integer past a `long`).
fn long_of(f: f32) -> i32 {
    if (-2147483648.0..2147483648.0).contains(&f) {
        f as i32
    } else {
        i32::MIN
    }
}
pub(crate) fn uh_tile(x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
    mm_tile_exists(i64::from(long_of(x)), i64::from(long_of(y)), crate::gamecpp::map::map_in(sim_world))
}
pub(crate) fn mm_tile_exists(x: i64, y: i64, map: usize) -> bool {
    crate::gamecpp::map::map_tile(map, x, y) != 0
}

// ---- the actions' members (`EEARust`'s: each a Rust export on the action's record)

use crate::commands::game_actions::Ga;
use crate::commands::game_actions_ffi as gaf;
use crate::commands::game_actions_ffi::CommandContext;
use ee_base::math::types::{Ge2DPoint, GeRectangle};

pub(crate) fn pl_main_build_gate(
    owner: &'static crate::sim_world::WorldCell,
    x: f32,
    y: f32,
    direction: i32,
    sim_world: &mut ee_sim::World,
) {
    dispatch_action(main_game_form(), |o| &mut o.mBuild, |a| gaf::build_gate(owner, a, x, y, direction, sim_world));
}
pub(crate) fn pl_main_build_wall(
    owner: &'static crate::sim_world::WorldCell,
    start_x: f32,
    start_y: f32,
    end_x: f32,
    end_y: f32,
    sim_world: &mut ee_sim::World,
) {
    dispatch_action(
        main_game_form(),
        |o| &mut o.mBuild,
        |a| gaf::build_wall(owner, a, start_x, start_y, end_x, end_y, sim_world),
    );
}
impl FormCallHead<'_> {
    /// The action uses this form invocation's token, even when placement
    /// or scrolling reenters the form while its action slot is detached.
    fn run_action<R>(
        &self,
        slot: fn(&mut MfO) -> &mut GameAction,
        run: impl FnOnce(&mut Ga<'_, CommandContext<'_>>) -> R,
    ) -> Option<R> {
        dispatch_action(form(self), slot, |fields| {
            let mut world = CommandContext::new(self.scope);
            run(&mut Ga::new(fields, &mut world))
        })
    }
}
pub(crate) fn build_at(rec: &FormCallHead, x: f32, y: f32, sim_world: &mut ee_sim::World) {
    rec.run_action(|o| &mut o.mBuild, |a| a.build(x, y, sim_world));
}
pub(crate) fn md_calamity_check(rec: &FormCallHead, x: f32, y: f32, sim_world: &mut ee_sim::World) -> i64 {
    rec.run_action(|o| &mut o.mCalamity, |a| a.check((x, y), sim_world)).unwrap_or_default() as i64
}
/// `mCalamity->Cast(mForm->GetMouseLocation())`.
pub(crate) fn mf_calamity_cast(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    let at = crate::ui_runtime::uit_direct::sh_form_mouse(form(rec));
    rec.run_action(|o| &mut o.mCalamity, |a| a.cast(at, sim_world));
}
/// `mScroll->Update(gMouse->mPosition)`.
pub(crate) fn mf_scroll(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    let p = crate::rts::mouse::position();
    rec.run_action(|o| &mut o.mScroll, |a| a.scroll_update((p.x, p.y), sim_world));
}
/// Each trigger selection transfers a separate action to the queue. Reentrant
/// gestures cannot overwrite the coordinates of a previously posted action.
pub(crate) fn trigger_selection(
    owner: &'static crate::sim_world::WorldCell,
    gesture: crate::editor::editor_object::selection::Gesture,
    sim_world: &mut ee_sim::World,
) {
    use crate::editor::editor_object::selection::{Button, Gesture};

    match gesture {
        Gesture::Click(Button::Left, _) => {
            select_at_mouse(owner, &mut GameAction::new(ActionKind::TriggerClick).fields(), 1, sim_world)
        }
        Gesture::Box(Button::Left, rect) => {
            select_in_rect(owner, &mut GameAction::new(ActionKind::TriggerLasso).fields(), rect, 1, sim_world)
        }
        Gesture::Box(Button::Right, rect) => {
            deselect_in_rect(owner, &mut GameAction::new(ActionKind::TriggerLasso).fields(), rect, sim_world)
        }
        _ => {}
    }
}
pub(crate) fn trigger_remove(
    owner: &'static crate::sim_world::WorldCell,
    x: f32,
    y: f32,
    sim_world: &mut ee_sim::World,
) {
    click_execute(
        owner,
        &mut GameAction::new(crate::commands::game_actions::ActionKind::TriggerClick).fields(),
        x,
        y,
        sim_world,
    )
}
pub(crate) fn trigger_add_visible_type(
    owner: &'static crate::sim_world::WorldCell,
    unit: usize,
    sim_world: &mut ee_sim::World,
) {
    crate::ui_host::ui15a_direct::select_visible_type(
        owner,
        &mut GameAction::new(crate::commands::game_actions::ActionKind::TriggerLasso).fields(),
        unit,
        1,
        sim_world,
    )
}
fn click_execute(
    owner: &'static crate::sim_world::WorldCell,
    click: &mut GaF,
    x: f32,
    y: f32,
    sim_world: &mut ee_sim::World,
) {
    gaf::click_execute(owner, click, x, y, true, 1, false, 0.0, false, sim_world)
}
pub(crate) fn cancel_command() {
    let mut drag = crate::iced_ui::hud_model::command_drag();
    if drag.active {
        drag.cancel();
        crate::iced_ui::hud_model::publish_drag(drag);
    }
}

/// A missed pick still sends the no-target action. A drag retains the original world
/// height for the arrow and rechecks the target beneath the press on release.
pub(crate) fn update_command(
    owner: &'static crate::sim_world::WorldCell,
    form: *mut c_void,
    begin: Option<&std::sync::Arc<ee_sim::world::camera_targets::CameraTargets>>,
    sim_world: &mut ee_sim::World,
) {
    use crate::hud::hud_views;
    use crate::iced_ui::{hud::CTL_COMMAND_UNITS, hud_model};
    use crate::input::input_direct;
    use crate::input::{command_units::gesture::Gesture, cu_direct as cu};
    use crate::ui_host::obj_direct;
    let at = crate::gamecpp::msg_direct::mouse_position();
    let mut drag = hud_model::command_drag();
    let execute = |point, angle, dragged, sim_world: &mut ee_sim::World| {
        dispatch_action(
            form,
            |o| &mut o.mMouseClick,
            |a| {
                cu::execute_fields(
                    owner,
                    a,
                    point,
                    ee_base::input::system::keyboard_modifiers(),
                    angle,
                    dragged,
                    sim_world,
                )
            },
        );
    };
    if let Some(camera) = begin {
        let Some(point) = cu::point_at(at, sim_world) else {
            execute(None, None, false, sim_world);
            return;
        };
        if drag.slot.is_none() {
            drag = Gesture::new(
                CTL_COMMAND_UNITS,
                obj_direct::view_rect(),
                camera,
                #[cfg(not(test))]
                owner.graphics(),
            );
        }
        drag.begin(at, point, hud_views::selection_takes_facing(sim_world));
    } else if input_direct::mouse_right_just_unpressed() {
        let point = cu::point_at(drag.down, sim_world).map(|p| Ge2DPoint { x: p.x, y: p.y });
        let dragged = drag.facing.is_some();
        let angle = drag.facing.or_else(|| {
            drag.can_face.then(|| {
                cu::cu_bounds_reset();
                cu::cu_group_bounds(sim_world);
                cu::cu_bounds_center();
                drag.group_facing(Ge2DPoint { x: cu::cu_center_x(), y: cu::cu_center_y() })
            })
        });
        drag.cancel();
        hud_model::publish_drag(drag);
        execute(point, angle, dragged, sim_world);
        return;
    } else if !input_direct::mouse_right_down() {
        drag.cancel();
    } else if drag.can_face {
        let Some(target) = drag.projected_target(at) else {
            return;
        };
        drag.update(at, target, obj_direct::window_size(false) as f32);
    }
    hud_model::publish_drag(drag);
}

fn release_bounds() {
    use crate::ui_host::{obj_direct, tk_direct};
    tk_direct::mouse_set_bounds(0.0, 0.0, obj_direct::window_size(false) as f32, obj_direct::window_size(true) as f32);
}

pub(crate) fn cancel_selection() {
    if crate::iced_ui::hud_model::with_selection(|s| s.cancel()) {
        release_bounds();
    }
}

/// Advance the captured map gesture before routing any input to the HUD panels.
/// Run the simulation actions only after releasing the HUD lock.
pub(crate) fn update_selection(
    owner: &'static crate::sim_world::WorldCell,
    form: *mut c_void,
    begin: bool,
    sim_world: &mut ee_sim::World,
) {
    use crate::editor::editor_object::selection::{Button, Gesture, Pointer};
    use crate::input::input_direct;
    use crate::ui_host::{obj_direct, tk_direct};
    let at = crate::gamecpp::msg_direct::mouse_position();
    let view = obj_direct::view_rect();
    let input = Pointer {
        view,
        press: begin.then_some(Button::Left),
        released: [input_direct::mouse_left_just_unpressed(), false],
        held: [input_direct::mouse_left_down(), false],
        double: begin && input_direct::mouse_left_just_double_pressed(),
    };
    let Some(gesture) = crate::iced_ui::hud_model::with_selection(|s| s.update(at, input)) else {
        return;
    };
    let mode = ee_base::input::system::keyboard_modifiers();
    match gesture {
        Gesture::Begin => {
            tk_direct::mouse_set_bounds(view.left, view.top, view.right, view.bottom);
            return;
        }
        Gesture::SameType => {
            let unit = tk_direct::su_pick(owner, sim_world);
            if unit != 0 {
                if crate::hud::hud_views::own_live(unit, sim_world) {
                    dispatch_action(
                        form,
                        |o| &mut o.mLasso,
                        |a| crate::ui_host::ui15a_direct::select_visible_type(owner, a, unit, mode as i64, sim_world),
                    );
                }
                crate::gamecpp::unit_dereference(owner, unit, sim_world);
            }
        }
        Gesture::Box(_, rect) => {
            dispatch_action(form, |o| &mut o.mLasso, |a| select_in_rect(owner, a, rect, mode as i32, sim_world));
        }
        Gesture::Click(_, _) => {
            dispatch_action(form, |o| &mut o.mMouseClick, |a| select_at_mouse(owner, a, mode, sim_world));
        }
        Gesture::Cancel => {}
    }
    release_bounds();
}

pub(crate) fn select_world(
    owner: &'static crate::sim_world::WorldCell,
    action: &mut GaF,
    rect: Option<GeRectangle>,
    mode: u32,
    sim_world: &mut ee_sim::World,
) {
    if let Some(rect) = rect {
        select_in_rect(owner, action, rect, mode as i32, sim_world)
    } else {
        select_at_mouse(owner, action, mode, sim_world)
    }
}
fn select_at_mouse(
    owner: &'static crate::sim_world::WorldCell,
    click: &mut GaF,
    mode: u32,
    sim_world: &mut ee_sim::World,
) {
    gaf::select_at_mouse(owner, click, mode, sim_world)
}
fn deselect_in_rect(
    owner: &'static crate::sim_world::WorldCell,
    lasso: &mut GaF,
    rect: GeRectangle,
    sim_world: &mut ee_sim::World,
) {
    gaf::select_in_rectangle(owner, lasso, &rect, sim_world)
}
fn select_in_rect(
    owner: &'static crate::sim_world::WorldCell,
    lasso: &mut GaF,
    rect: GeRectangle,
    mode: i32,
    sim_world: &mut ee_sim::World,
) {
    gaf::select_units(owner, lasso, &rect, mode, None, 0, sim_world)
}
// ---- the gate's ghost, the goal queues, the target's tile

fn gate_ghost(
    rec: &FormCallHead,
    gate: &crate::input::mouse_modes::EeScreensBuildGateFields,
    sim_world: &mut ee_sim::World,
) {
    let (Some(owner), Some(session)) = (rec.owner, rec.session.as_deref()) else { return };
    ee_sim::units::ghost_make::create_gate(
        &mut crate::gamecpp::ghost_preview::footprint(owner, &session.ghost_units),
        0.0,
        gate.unit_class as u64,
        r::player_at(&sim_world.shared, gate.player as usize) as u64,
        sim_world,
    )
}
pub(crate) fn mf_gate_create_ghost(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    gate_ghost(rec, &rec.o.mGate.as_ref().expect("active gate placement").snapshot(), sim_world)
}
pub(crate) fn mf_form_gate_create_ghost(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    if let Some(gate) = crate::hud::main_form_fields::gate(form(rec) as usize).map(|p| p.snapshot()) {
        gate_ghost(rec, &gate, sim_world);
    }
}
pub(crate) fn mg_time_left(unit: usize, queue: i64, sim_world: &ee_sim::World) -> i64 {
    r::read_unit_in(
        r::UnitKey::Handle(unit),
        |world, owner| {
            let complex = world.units().get(owner.unit.mComplexUnit?)?;
            Some(i64::from(ee_sim::units::goals::queue_time_left(world, complex, queue as usize)))
        },
        sim_world,
    )
    .unwrap_or_default()
}
pub(crate) fn ib_goals_empty(unit: usize, sim_world: &ee_sim::World) -> bool {
    ee_sim::units::goals::queue_len(unit as u64, 1, sim_world).unwrap_or(0) == 0
}
pub(crate) fn ib_goal_front_none(unit: usize, sim_world: &ee_sim::World) -> bool {
    ee_sim::units::goals::queued_goal_in(unit as u64, 1, sim_world) == 0
}
/// `mTarget->mTile->GetHeight()`.
pub(crate) fn cur_t_tile_height(ctx: &CursorRead, sim_world: &ee_sim::World) -> f32 {
    use crate::gamecpp::records::{read_unit_in, UnitKey};
    ctx.owner
        .and_then(|_owner| {
            read_unit_in(
                UnitKey::Handle(ctx.target as usize),
                |world, unit| Some(world.map()?.tile_at_pos(unit.rts.mTile?)?.height()),
                sim_world,
            )
        })
        .unwrap_or(0.0)
}

/// `gCommunications != NULL ? gCommunications->GetNumHumanPlayers() : 0`.
pub(crate) fn ui_humans() -> i64 {
    if crate::gamecpp::globals::have!(gCommunications) {
        comms().get(EeNetCommsField::NumHumanPlayers) as u8 as i64
    } else {
        0
    }
}

/// Keep the stroke's payload alongside the initial action reference.
pub(crate) struct PaintActionOwner {
    pub(crate) owner: GameAction,
    pub(crate) paint: crate::editor::editor_actions::PaintRef,
}
pub(crate) fn editor_paint(kind: crate::editor::editor_actions::SePaintKind) -> PaintActionOwner {
    let paint = crate::editor::editor_actions::PaintRef::new(kind);
    let owner = GameAction::new_with(crate::commands::game_actions::ActionKind::EditorPaint, |owner| {
        owner.mPaint = Some(paint.clone())
    });
    PaintActionOwner { owner, paint }
}
