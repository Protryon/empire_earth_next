//! `EEUserInterface.cpp`'s one-statement shims answered in Rust (UI round 14): the calls of
//! [`Cpp`](crate::screens::game_cpp::Cpp) marked `= ui14a_direct::name` in game_cpp.rs. Each was a C++ shim whose
//! statement read a plain member of a unit, a class, a player or the main game form (all Rust records), made a game
//! message from such members, or forwarded to a Rust export: the statement is made here in place. The logic over
//! `Cpp` and its tests on the recording fake are unchanged.
//!
//! As the other direct modules do, a NULL object the C++ would have crashed on is the caller's contract.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use core::ffi::{c_long, c_ulong, c_void};

use ee_base::time::EeTimePoll;
use ee_sim::message_ids::EEMessageID as M;
use ee_sim::units::group_obj::EeUnitsGroup;
use ee_sim::units::uc_is::{
    ee_units_uc_is, EE_UNITS_UC_IS_AIR_BASE, EE_UNITS_UC_IS_CRUSADER, EE_UNITS_UC_IS_PRIEST, EE_UNITS_UC_IS_TRANSPORT,
};

use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
use crate::gamecpp::records as r;
use crate::screens::es_direct;
use crate::screens::hud_direct::{BoxCallHead, EeScreensCursorRead, FormCallHead};
use crate::screens::main_form_ffi;
use crate::screens::main_form_fields::{
    EeScreensMainFormObjects as MfO, EeScreensStatusBoxFields, EeScreensStatusButtonFields as SbbF,
};
use crate::screens::main_group::{EE_SCREENS_MGR_DO_OPEN, EE_SCREENS_MGR_DO_REFRESH, EE_SCREENS_MGR_DO_WANTS_REFRESH};
use crate::screens::main_group_ffi::ee_screens_main_group_member;
use crate::screens::uit_direct::{rec, with_rec, Rec};

// ---- the objects the shims' arguments name

/// The main game form's call record (`EEUIFMGFormCall`).
fn fc<'a>(rec: usize) -> &'a mut FormCallHead {
    // SAFETY: the host's live call record
    unsafe { &mut *(rec as *mut FormCallHead) }
}
/// The call's form (`R(inRec)->mForm`, the `EEUIFMainGame*`).
fn form(rec: usize) -> *mut c_void {
    fc(rec).o.mForm
}
/// The form's objects record (`EeScreensMainFormObjects`).
fn objects<'a>(form: *mut c_void) -> &'a mut MfO {
    // SAFETY: a live main game form's record at its registered offset
    unsafe { &mut *rec::<MfO>(form as usize, Rec::MainFormObjects) }
}
/// `gUIManager->GetMainGameForm()`.
fn main_game_form() -> *mut c_void {
    r::ui_manager().mMainGameForm
}
/// The cursor's read state (`EeScreensCursorRead`).
fn cur<'a>(ctx: usize) -> &'a EeScreensCursorRead {
    // SAFETY: the host's live read state
    unsafe { &*(ctx as *const EeScreensCursorRead) }
}
/// The status box's call record (`EEUIFMGStatusBoxCall`).
fn bc<'a>(call: usize) -> &'a mut BoxCallHead {
    // SAFETY: the host's live call record
    unsafe { &mut *(call as *mut BoxCallHead) }
}
/// `unit->mUnitClass` (`GetUnitClass()`, `GetClass()`).
fn class_of(unit: usize) -> usize {
    r::un(unit).mUnitClass as usize
}
/// `unit->mComplexUnit` (`GetComplexUnit()`).
fn complex_of(unit: usize) -> usize {
    r::un(unit).mComplexUnit as usize
}
/// `unit->mUnitID` as a message value (an `unsigned long`).
fn id_of(unit: usize) -> V {
    V::integer(r::rts(unit).mUnitID as i64)
}
/// The cursor's selected unit `i` (`ee_units_group_unit(mGroup, i)`, an `EEComplexUnit*`).
fn selected(ctx: usize, i: u32) -> usize {
    let group = rec::<EeUnitsGroup>(cur(ctx).group as usize, Rec::SelectedGroup);
    // SAFETY: the local player's live selected group
    unsafe { ee_sim::units::group_host::ee_units_group_unit(group, i as c_long) as usize }
}
/// `ee_units_uc_is(EEUnitClass::H(unit->GetUnitClass()), which)`.
fn unit_is(unit: usize, which: i32) -> bool {
    ee_units_uc_is(class_of(unit) as u64, which)
}
/// A `(long)` message value of a 64-bit argument.
fn long(v: i64) -> V {
    V::integer(v as c_long as i64)
}
/// A `GE2DPoint` message value.
fn point(x: f32, y: f32) -> V {
    V { floats: [x, y, 0.0], is_float: true, ..V::integer(0) }
}
/// `gCommunications->ProcessLocalUserInput(EENewMRecord(kind, {values}), kSlotNone)`.
fn send(kind: M, values: &[V]) {
    es_direct::send_local(new_record(kind as u8, values) as *mut c_void);
}

// ---- the cursor's reads (EEUIFMainGame.cpp's; cursor_calls.rs)

/// `mTarget->mComplexUnit->IsProtected()`.
pub(crate) fn cur_t_protected(ctx: usize) -> bool {
    let c = r::cx(complex_of(cur(ctx).target as usize));
    c.mIsDisabled && (c.mDisabledReason == 0x1a || c.mDisabledReason == 0x1c)
}
pub(crate) fn cur_t_has_complex(ctx: usize) -> bool {
    complex_of(cur(ctx).target as usize) != 0
}
/// `mTarget->mStats->GetScale()`.
pub(crate) fn cur_t_scale(ctx: usize) -> f32 {
    r::stats(r::un(cur(ctx).target as usize).mStats as usize).mScale
}
pub(crate) fn cur_t_tile_x(ctx: usize) -> i32 {
    r::rts(cur(ctx).target as usize).mTileX as i32
}
pub(crate) fn cur_t_tile_y(ctx: usize) -> i32 {
    r::rts(cur(ctx).target as usize).mTileY as i32
}
pub(crate) fn cur_sel_air_base(ctx: usize, index: u32) -> bool {
    unit_is(selected(ctx, index), EE_UNITS_UC_IS_AIR_BASE)
}
pub(crate) fn cur_sel_crusader(ctx: usize, index: u32) -> bool {
    unit_is(selected(ctx, index), EE_UNITS_UC_IS_CRUSADER)
}
pub(crate) fn cur_sel_priest(ctx: usize, index: u32) -> bool {
    unit_is(selected(ctx, index), EE_UNITS_UC_IS_PRIEST)
}

// ---- the main game form's calls (main_form_calls.rs)

/// `mForm->SetUIState(state)`.
pub(crate) fn mf_set_ui_state(rec: usize, state: i32) {
    main_form_ffi::set_ui_state_of(form(rec), state as c_long as i64)
}
/// `gWorld.GetCurrentPlayer() == mPicked->mPlayer`.
pub(crate) fn picked_owned_by_current(rec: usize) -> bool {
    es_direct::current_player() == r::rts(fc(rec).o.mPicked as usize).mPlayer as usize
}
/// `mFirst->GetUnitClass()->mMinRange`.
pub(crate) fn first_min_range(rec: usize) -> f32 {
    r::uc(class_of(fc(rec).o.mFirst as usize)).mMinRange
}
pub(crate) fn mf_group_reset(rec: usize) {
    group_fields(objects(form(rec)).mMainGroup.cast()).mReset = true
}
pub(crate) fn mf_group_refresh(rec: usize) {
    ee_screens_main_group_member(
        objects(form(rec)).mMainGroup.cast(),
        EE_SCREENS_MGR_DO_REFRESH,
        core::ptr::null_mut(),
        0,
    );
}
pub(crate) fn mf_group_wants_refresh(rec: usize) -> bool {
    let group = objects(form(rec)).mMainGroup.cast();
    ee_screens_main_group_member(group, EE_SCREENS_MGR_DO_WANTS_REFRESH, core::ptr::null_mut(), 0) != 0
}
pub(crate) fn mf_main_group_open(rec: usize) {
    ee_screens_main_group_member(
        objects(form(rec)).mMainGroup.cast(),
        EE_SCREENS_MGR_DO_OPEN,
        core::ptr::null_mut(),
        0,
    );
}
pub(crate) fn mf_main_group_clear_l20(rec: usize) {
    group_fields(objects(form(rec)).mMainGroup.cast()).mL20 = 0
}
/// The main group's record (the `EEUIFMGMainGroup`'s base).
fn group_fields<'a>(group: *mut c_void) -> &'a mut crate::screens::main_form_fields::EeScreensMainGroupFields {
    // SAFETY: the form's live main group, made before any of these calls
    unsafe { &mut *crate::screens::main_form_fields::group_record(group).expect("the main group's record") }
}
/// `mPoll = new TMPoll(milliseconds, 0, false)` (a `TMPoll` is its record: Rust's own).
pub(crate) fn mf_poll_new(rec: usize, milliseconds: u32) {
    let poll = Box::into_raw(Box::new(EeTimePoll::default()));
    // SAFETY: the new poll
    unsafe { ee_base::time::ee_time_poll_init(poll, milliseconds, 0, false) };
    objects(form(rec)).mPoll = poll.cast();
}
pub(crate) fn mf_poll_start(rec: usize) {
    // SAFETY: the form's poll
    unsafe { ee_base::time::ee_time_poll_start(objects(form(rec)).mPoll.cast()) }
}
/// `(int64_t)mPoll->Poll()`.
pub(crate) fn mf_poll(rec: usize) -> i64 {
    // SAFETY: the form's poll
    unsafe { ee_base::time::ee_time_poll_poll(objects(form(rec)).mPoll.cast()) as c_ulong as i64 }
}
/// `delete mPoll`.
pub(crate) fn mfb_poll_delete(form: usize) {
    let poll = objects(form as *mut c_void).mPoll as *mut EeTimePoll;
    if !poll.is_null() {
        // SAFETY: the poll mf_poll_new made, deleted once (the form's destructor)
        drop(unsafe { Box::from_raw(poll) });
    }
}
pub(crate) fn mf_pause_text(rec: usize, value: i64) {
    main_form_ffi::member_of(form(rec), crate::screens::main_form::EE_SCREENS_MF_DO_PAUSE_TEXT, value);
}
pub(crate) fn mf_chat_top(rec: usize, value: i64) {
    main_form_ffi::member_of(form(rec), crate::screens::main_form::EE_SCREENS_MF_DO_CHAT_TOP, value);
}
pub(crate) fn mf_hide_messages(rec: usize) {
    main_form_ffi::member_of(form(rec), crate::screens::main_form::EE_SCREENS_MF_DO_HIDE_MESSAGES, 0);
}
pub(crate) fn mf_update_cursor(rec: usize) {
    // SAFETY: the call's live form
    unsafe { crate::screens::cursor_ffi::ee_screens_update_cursor_kind(form(rec)) }
}
pub(crate) fn mf_create_group(rec: usize, index: i64) {
    crate::screens::hud_bodies_ffi::ee_screens_mfb_create_group(form(rec) as usize, index as c_ulong as u32)
}
/// `mPicked->GetUnitClass()->CanBeAttacked()` (`!mIsFlare`).
pub(crate) fn md_can_be_attacked(rec: usize) -> bool {
    !r::uc(class_of(fc(rec).o.mPicked as usize)).mIsFlare
}
/// `gUnitSetManager.Contains(mPicked->mComplexUnit->GetUnitClass()->GetUnitType(), mFirst->mStats->mWonderUnitSet)`.
pub(crate) fn md_in_wonder_set(rec: usize) -> bool {
    let o = &fc(rec).o;
    let unit_type = r::uc(class_of(complex_of(o.mPicked as usize))).mUnitType;
    let set = r::stats(r::un(o.mFirst as usize).mStats as usize).mWonderUnitSet;
    ee_sim::app::unit_sets::ee_unit_sets_contains(set as c_ulong as usize, unit_type as u32)
}
pub(crate) fn md_send_load_garrison(rec: usize) {
    let o = &fc(rec).o;
    send(M::kMessageLoadGarrison, &[id_of(o.mPicked as usize), id_of(complex_of(o.mFirst as usize)), V::integer(0)]);
}
pub(crate) fn md_send_unload(rec: usize, x: i64, y: i64) {
    send(M::kMessageUnloadTransport, &[id_of(complex_of(fc(rec).o.mFirst as usize)), long(x), long(y)]);
}
pub(crate) fn md_send_heal(rec: usize) {
    send(M::kMessageHealUnit, &[id_of(complex_of(fc(rec).o.mPicked as usize))]);
}
pub(crate) fn md_send_convert(rec: usize, shielded: bool) {
    let target = id_of(complex_of(fc(rec).o.mPicked as usize));
    send(M::kMessageAttackUnit, &[target, V::integer(shielded as i64), V::integer(1)]);
}
pub(crate) fn md_send_rally(rec: usize, x: f32, y: f32, kind: i64, flag: i64) {
    let first = id_of(complex_of(fc(rec).o.mFirst as usize));
    send(M::kMessageSetRallyGoal, &[point(x, y), long(kind), first, V::integer(flag as u8 as i64)]);
}
pub(crate) fn md_in_game_view(rec: usize, x: f32, y: f32) -> bool {
    crate::screens::hud_bodies_ffi::ee_screens_mfb_in_game_view(form(rec) as usize, x, y)
}

// ---- the unit hack's (EEUIFMGUnitHack.cpp)

pub(crate) fn uh_send_place(unit_type: i32, x: f32, y: f32, flag: i32) {
    send(M::kMessageHackANewUnit, &[V::integer(unit_type as i64), point(x, y), V::integer(flag as u8 as i64)]);
}
pub(crate) fn uh_send_load(unit_type: i32) {
    send(M::kMessageLoadUnitData, &[V::integer(unit_type as i64), V::integer(1)]);
}
/// `EEUnitClassCount()`.
pub(crate) fn uh_class_count() -> i32 {
    unit_class_count() as i32
}
/// `gWorld.GetCurrentPlayer()->mPlayerID`.
pub(crate) fn uh_local_player() -> i32 {
    // SAFETY: the world's live current player
    unsafe { (*ee_sim::world::player_fields::rts_of(es_direct::current_player() as u64)).mPlayerID as i32 }
}
pub(crate) fn unit_class_count() -> u32 {
    // SAFETY: a read of the class table
    let t = unsafe { ee_sim::world::view::WorldRead::begin() };
    ee_sim::world::view::ClassView::count(&t) as u32
}
/// `gUnitClassTable[kind] != NULL`.
pub(crate) fn unit_class_exists(kind: u32) -> bool {
    r::uc_at(kind as usize) != 0
}

// ---- the improvement button's (EEUIBUpgrade.cpp)

/// `unit->mUnitClass->GetUnitType()` (a `long`).
pub(crate) fn up_unit_type(unit: usize) -> i64 {
    r::uc(class_of(unit)).mUnitType as c_long as i64
}
pub(crate) fn up_class_exists(unit_type: i64) -> bool {
    r::uc_at(unit_type as c_long as usize) != 0
}
/// `gUnitClassTable[unit_type]->GetTechnology()`.
pub(crate) fn up_class_technology(unit_type: i64) -> i64 {
    r::uc(r::uc_at(unit_type as c_long as usize)).mTechnology as i64
}

// ---- the status box's (EEUIFMGStatusBox.cpp)

/// `mUnit->GetUnitClass()->mCategory == kUnitCategoryGate`.
pub(crate) fn sb_is_gate(call: usize) -> bool {
    r::uc(class_of(bc(call).o.mUnit as usize)).mCategory
        == ee_sim::unit_ids::EEUnitCategory::kUnitCategoryGate as c_ulong
}
pub(crate) fn sb_class_armor(call: usize, index: i64) -> i64 {
    r::uc(class_of(bc(call).o.mUnit as usize)).mArmor[index as usize] as i64
}
pub(crate) fn sb_complex_unit_type(call: usize) -> i64 {
    r::uc(class_of(bc(call).o.mComplex as usize)).mUnitType as i64
}
/// The box's portrait (`mBox->mC8C`, an `EEUICPortrait*`).
fn box_portrait(call: usize) -> *mut c_void {
    // SAFETY: the call's live box (its record)
    unsafe { (*(bc(call).o.mBox as *const EeScreensStatusBoxFields)).mC8C }
}
pub(crate) fn sb_portrait_set_unit(call: usize) {
    crate::screens::portrait_ffi::ee_screens_portrait_set_unit(box_portrait(call), bc(call).o.mUnit)
}
pub(crate) fn sb_portrait_clear(call: usize) {
    crate::screens::portrait_ffi::ee_screens_portrait_set_unit(box_portrait(call), core::ptr::null_mut())
}
pub(crate) fn sb_portrait_update(call: usize) {
    crate::screens::portrait_ffi::ee_screens_portrait_update(box_portrait(call))
}

// ---- the command buttons' (EEUIFMGStatusButton.cpp)

/// The call's button's record (`SBRB(inRec)`: `mButton`, an `EEUIFMGStatusButton*`).
fn call_button<'a>(rec: usize) -> &'a mut SbbF {
    with_rec!(fc(rec).o.mButton as usize, StatusButton, SbbF, |r| r)
}
pub(crate) fn sbt_unit_get_power(unit: usize) -> i64 {
    r::cx(unit).mPower as i64
}
pub(crate) fn sbt_unit_cloaked(unit: usize) -> bool {
    r::cx(unit).mCloaked > 0
}
pub(crate) fn sbt_unit_is_priest(unit: usize) -> bool {
    unit_is(unit, EE_UNITS_UC_IS_PRIEST)
}
pub(crate) fn sbt_first_category(rec: usize) -> i64 {
    r::uc(class_of(fc(rec).o.mFirst as usize)).mCategory as i64
}
pub(crate) fn sbt_first_type(rec: usize) -> i64 {
    r::uc(class_of(fc(rec).o.mFirst as usize)).mUnitType as i64
}
pub(crate) fn sbt_send_unload(rec: usize) {
    let first = fc(rec).o.mFirst as usize;
    let u = r::rts(first);
    send(M::kMessageUnloadTransport, &[id_of(first), V::integer(u.mTileX as i64), V::integer(u.mTileY as i64)]);
}
pub(crate) fn sbt_send_research(rec: usize, shift: bool) {
    let b = call_button(rec);
    let values = [V::integer(b.mUnitID as i64), V::integer(b.mTechnology as i64), V::integer(shift as i64)];
    send(M::kMessageResearchTechnology, &values);
}
pub(crate) fn sbt_send_remove(rec: usize, shift: bool) {
    let b = call_button(rec);
    let values =
        [V::integer(b.mUnitID as i64), V::integer(b.mTechnology as i64), V::integer(0), V::integer(shift as i64)];
    send(M::kMessageRemoveTechnology, &values);
}
/// `gUnitClassTable[index]`.
pub(crate) fn sbt_class(index: i64) -> usize {
    r::uc_at(index as usize)
}
pub(crate) fn sbt_class_is_land_building(class: usize) -> bool {
    r::uc(class).mIsLandBuildingClass
}
/// `class->GetPopulationCost()` (`mWeight`).
pub(crate) fn sbt_class_population(class: usize) -> i64 {
    r::uc(class).mWeight as i64
}
/// `gUnitSetManager.GetSet(0x2f)->Contains(unit)` (false without the set).
pub(crate) fn sbt_in_fanatic_set(unit: i64) -> bool {
    ee_sim::app::unit_sets::ee_unit_sets_contains(0x2f, unit as c_ulong as u32)
}
pub(crate) fn sbt_main_group_l1c(value: i64) {
    group_fields(objects(main_game_form()).mMainGroup.cast()).mL1C = value as c_long
}
pub(crate) fn sbt_main_group_reset() {
    group_fields(objects(main_game_form()).mMainGroup.cast()).mReset = true
}

// ---- the main panel group's (EEUIFMGMainGroup.cpp)

pub(crate) fn mg_unit_in_fanatic_set(unit: usize) -> bool {
    ee_sim::app::unit_sets::ee_unit_sets_contains(0x2f, r::uc(class_of(unit)).mUnitType as u32)
}
pub(crate) fn mg_player_human(player: usize) -> bool {
    r::player_is_human(player)
}

// ---- the icon bar's (EEUICUnitIconBar.cpp)

pub(crate) fn ib_class_transport(unit: usize) -> bool {
    unit_is(unit, EE_UNITS_UC_IS_TRANSPORT)
}
pub(crate) fn ib_class_air_base(unit: usize) -> bool {
    unit_is(unit, EE_UNITS_UC_IS_AIR_BASE)
}
pub(crate) fn ib_class_paratrooper_bomber(unit: usize) -> bool {
    r::uc(class_of(unit)).mIsParatrooperBomber
}
pub(crate) fn ib_class_family(unit: usize) -> i64 {
    r::uc(class_of(unit)).mFamily as i64
}

// ---- the mini map's and the events' sends

pub(crate) fn mm_send_flare(x: i64, y: i64) {
    send(M::kMessageSendFlare, &[long(x), long(y)]);
}
pub(crate) fn mm_form_ui_state_clear(map: usize) {
    let form = crate::screens::uit_direct::sh_control_form(map);
    main_form_ffi::set_ui_state_of(form as *mut c_void, 0)
}
/// `EENewMRecord(kMessageEndCinematic, {gWorld.mSavedGameSpeed})`.
pub(crate) fn ev_end_cinematic() {
    send(M::kMessageEndCinematic, &[V::float(r::g_fields().mSavedGameSpeed)]);
}
pub(crate) fn send_saved_group_select(group: u32, add: bool) {
    send(M::kMessageSavedGroupSelect, &[V::integer(group as i64), V::integer(add as i64)]);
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
pub(crate) fn uim_main_rust(main: usize, which: u32, a: i64) {
    main_form_ffi::member_of(main as *mut c_void, which, a);
}
