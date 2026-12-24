//! HUD operations used by the game host and its recorded call tests.
//! Form keys are looked up on each operation. A callback can destroy the HUD,
//! change selection or replace an action before the outer call resumes.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use crate::ui_runtime::world_form::FormKey;
use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::FamilyId;
use ee_sim::ids::{
    CalamityId, ClassId, PlayerHandle, PlayerId, TechNodeId, TechnologyId, UnitClassHandle, UnitHandle, UnitHandleKey,
    UnitId,
};

use ee_base::time::TimePoll;
use ee_base::ustring::ByteText;
use ee_sim::message_ids::EEMessageID as M;
use ee_sim::units::player::ImprovementOrder;
use ee_sim::units::uc_is;

use crate::editor::es_direct;
use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
use crate::gamecpp::records as r;
use crate::hud::hud_direct::{BoxCallHead, EeScreensCursorRead as CursorRead, FormCallHead};
use crate::hud::main_form::HudUpdate;
use crate::hud::main_form_ffi;
use crate::hud::main_form_fields::EeScreensMainFormObjects as MfO;
use crate::hud::main_form_fields::{edit_action, main_group_key, with_group, with_objects, with_poll};
use crate::hud::main_group_ffi::Panel;

// ---- the objects the shims' arguments name

/// Registry key for this call, including when a different HUD is now active.
fn form(rec: &FormCallHead) -> Option<FormKey> {
    rec.o.form
}
/// Extract a slot before invoking any game callbacks. A nested call may tear
/// down the form or install a replacement action. Neither may be overwritten.
fn dispatch_action<R>(
    form: Option<FormKey>,
    slot: fn(&mut MfO) -> &mut Option<GameAction>,
    run: impl FnOnce(&mut GaF) -> R,
) -> Option<R> {
    let mut action = with_objects(form, |objects| slot(objects).take())??;
    let result = run(&mut action);
    with_objects(form, |objects| {
        slot(objects).get_or_insert(action);
    });
    Some(result)
}

/// `gUIManager->GetMainGameForm()`.
fn main_game_form() -> Option<FormKey> {
    crate::ui_runtime::ui_objects::main_game_form()
}
/// The unit an id of the call names, if it is still there.
fn unit_of(id: Option<UnitId>, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    sim_world.units().key_of_opt(id)
}
/// `unit->mUnitID` as a message value (an `unsigned long`).
fn id_of(unit: impl UnitHandleKey, sim_world: &ee_sim::World) -> V<'static> {
    V::integer(crate::gamecpp::records::with_unit(unit, |rec| rec.rts.unit_id, sim_world) as i64)
}
/// The cursor's selected unit `i` (`ee_units_group_unit(group, i)`, an `EEComplexUnit*`).
fn selected(ctx: &CursorRead, i: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    ctx.members(sim_world).get(i as usize).copied()
}
/// A `(long)` message value of a 64-bit argument.
fn long(v: i64) -> V<'static> {
    V::integer(v as i32 as i64)
}
/// A `GE2DPoint` message value.
fn point(x: f32, y: f32) -> V<'static> {
    V { floats: [x, y, 0.0], is_float: true, ..V::integer(0) }
}
/// `gCommunications->ProcessLocalUserInput(EENewMRecord(kind, {values}))`.
fn send(kind: M, values: &[V]) {
    es_direct::send_local(new_record(kind as u8, values));
}

// ---- the cursor's reads (EEUIFMainGame.cpp's; cursor_calls.rs)

/// `mTarget->mComplexUnit->IsProtected()`.
pub(crate) fn cur_t_protected(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    r::with_unit(r::complex_unit(ctx.target_unit(sim_world), sim_world), |rec| rec.complex.is_in_a_spell(), sim_world)
}
pub(crate) fn cur_t_has_complex(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    r::complex_unit(ctx.target_unit(sim_world), sim_world).is_some()
}
/// `mTarget->mStats->GetScale()`.
pub(crate) fn cur_t_scale(ctx: &CursorRead, sim_world: &ee_sim::World) -> f32 {
    crate::gamecpp::records::with_upgrade(
        r::with_unit(ctx.target_unit(sim_world), |rec| rec.unit.stats, sim_world),
        |rec| rec.fields.scale,
        sim_world,
    )
}
pub(crate) fn cur_t_tile_x(ctx: &CursorRead, sim_world: &ee_sim::World) -> i32 {
    crate::gamecpp::records::with_unit(ctx.target_unit(sim_world), |rec| rec.rts.tile_or_far()[0], sim_world) as i32
}
pub(crate) fn cur_t_tile_y(ctx: &CursorRead, sim_world: &ee_sim::World) -> i32 {
    crate::gamecpp::records::with_unit(ctx.target_unit(sim_world), |rec| rec.rts.tile_or_far()[1], sim_world) as i32
}
pub(crate) fn cur_sel_air_base(ctx: &CursorRead, index: u32, sim_world: &ee_sim::World) -> bool {
    uc_is::is_air_base(r::class_of(selected(ctx, index, sim_world), sim_world), sim_world)
}
pub(crate) fn cur_sel_crusader(ctx: &CursorRead, index: u32, sim_world: &ee_sim::World) -> bool {
    uc_is::is_crusader(r::class_of(selected(ctx, index, sim_world), sim_world), sim_world)
}
pub(crate) fn cur_sel_priest(ctx: &CursorRead, index: u32, sim_world: &ee_sim::World) -> bool {
    uc_is::is_priest(r::class_of(selected(ctx, index, sim_world), sim_world), sim_world)
}

// ---- the main game form's calls (main_form_calls.rs)

/// `mForm->SetUIState(state)`.
pub(crate) fn mf_set_ui_state(
    rec: &FormCallHead,
    mode: crate::input::mouse_modes::MouseMode,
    sim_world: &mut ee_sim::World,
) {
    main_form_ffi::set_ui_state_of(form(rec), mode, sim_world)
}
/// `gWorld.GetCurrentPlayer() == mPicked->mPlayer`.
pub(crate) fn picked_owned_by_current(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    r::current_player_in(sim_world) == r::owner_of(unit_of(rec.o.picked, sim_world), sim_world)
}
/// `mFirst->GetUnitClass()->mMinRange`.
pub(crate) fn first_min_range(rec: &FormCallHead, sim_world: &ee_sim::World) -> f32 {
    crate::gamecpp::records::with_class(
        r::class_of(unit_of(rec.o.first, sim_world), sim_world),
        |rec| rec.fields.min_range,
        sim_world,
    )
}
pub(crate) fn mf_group_reset(rec: &FormCallHead) {
    update_group(form(rec), |group| group.reset.set(true))
}
fn panel(rec: &FormCallHead) -> Option<Panel> {
    Panel::of_group(main_group_key(form(rec))?)
}
pub(crate) fn mf_group_refresh(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    if let Some(mut panel) = panel(rec) {
        crate::hud::main_group::refresh(&mut panel, sim_world);
    }
}
pub(crate) fn mf_group_wants_refresh(rec: &FormCallHead, sim_world: &mut ee_sim::World) -> bool {
    panel(rec).is_some_and(|mut panel| crate::hud::main_group::wants_refresh(&mut panel, sim_world))
}
pub(crate) fn mf_main_group_open(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    if let Some(mut panel) = panel(rec) {
        crate::hud::main_group::open(&mut panel, sim_world);
    }
}
pub(crate) fn mf_main_group_clear_l20(rec: &FormCallHead) {
    update_group(form(rec), |group| group.l20 = 0)
}
/// An update may synchronously replace the main group. Mutate only the
/// selected field, with no retained reference to the old group.
fn update_group(form: Option<FormKey>, set: impl FnOnce(&mut crate::hud::main_form_fields::EeScreensMainGroupFields)) {
    if let Some(panel) = main_group_key(form) {
        with_group(panel, |group| set(&mut group.fields));
    }
}
/// The form owns its timer. Replacing or clearing it releases the previous poll.
pub(crate) fn mf_poll_new(rec: &FormCallHead, milliseconds: u32) {
    with_poll(form(rec), |slot| *slot = Some(TimePoll::new(milliseconds)));
}
pub(crate) fn mf_poll_start(rec: &FormCallHead) {
    with_poll(form(rec), |slot| {
        if let Some(poll) = slot.as_mut() {
            poll.start();
        }
    });
}
pub(crate) fn mf_poll(rec: &FormCallHead) -> i64 {
    with_poll(form(rec), |slot| slot.as_mut().map_or(0, |poll| i64::from(poll.poll()))).unwrap_or_default()
}
pub(crate) fn mfb_poll_delete(form: Option<FormKey>) {
    with_poll(form, |slot| *slot = None);
}
pub(crate) fn mf_pause_text(rec: &FormCallHead, value: i64, sim_world: &mut ee_sim::World) {
    main_form_ffi::apply_update(form(rec), HudUpdate::PauseText { victory: value != 0 }, sim_world);
}
pub(crate) fn mf_chat_top(rec: &FormCallHead, value: i64, sim_world: &mut ee_sim::World) {
    main_form_ffi::apply_update(form(rec), HudUpdate::ChatTop(value), sim_world);
}
pub(crate) fn mf_hide_messages(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    main_form_ffi::apply_update(form(rec), HudUpdate::HideMessages, sim_world);
}
pub(crate) fn mf_update_cursor(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    crate::input::cursor_ffi::update_cursor_kind(rec.owner.or(rec.scope.owner), sim_world)
}
pub(crate) fn mf_create_group(rec: &FormCallHead, index: i64) {
    crate::hud::hud_bodies_ffi::main_form_create_group(form(rec), index as u32)
}
/// `mPicked->GetUnitClass()->CanBeAttacked()` (`!is_flare`).
pub(crate) fn md_can_be_attacked(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    !crate::gamecpp::records::with_class(
        r::class_of(unit_of(rec.o.picked, sim_world), sim_world),
        |rec| rec.fields.is_flare,
        sim_world,
    )
}
/// `gUnitSetManager.Contains(mPicked->mComplexUnit->GetUnitClass()->GetUnitType(), mFirst->mStats->mWonderUnitSet)`.
pub(crate) fn md_in_wonder_set(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    rec.owner
        .and_then(|_owner| {
            (|world: &ee_sim::World| {
                let units = world.units();
                let picked = units.get(rec.o.picked?)?;
                let complex = units.get(picked.unit.complex_unit?)?;
                let unit_type = world.class(complex.unit.unit_class?)?.fields.unit_type;
                let first = units.get(rec.o.first?)?;
                let set = world.upgrade(first.unit.stats?)?.fields.wonder_unit_set;
                Some(ee_sim::app::unit_sets::contains_in(world, set as u32 as usize, unit_type))
            })(sim_world)
        })
        .unwrap_or(false)
}
pub(crate) fn md_send_load_garrison(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let (picked, first) = (unit_of(rec.o.picked, sim_world), unit_of(rec.o.first, sim_world));
    send(
        M::kMessageLoadGarrison,
        &[id_of(picked, sim_world), id_of(r::complex_unit(first, sim_world), sim_world), V::integer(0)],
    );
}
pub(crate) fn md_send_unload(rec: &FormCallHead, x: i64, y: i64, sim_world: &ee_sim::World) {
    send(
        M::kMessageUnloadTransport,
        &[id_of(r::complex_unit(unit_of(rec.o.first, sim_world), sim_world), sim_world), long(x), long(y)],
    );
}
pub(crate) fn md_send_heal(rec: &FormCallHead, sim_world: &ee_sim::World) {
    send(M::kMessageHealUnit, &[id_of(r::complex_unit(unit_of(rec.o.picked, sim_world), sim_world), sim_world)]);
}
pub(crate) fn md_send_convert(rec: &FormCallHead, shielded: bool, sim_world: &ee_sim::World) {
    let target = id_of(r::complex_unit(unit_of(rec.o.picked, sim_world), sim_world), sim_world);
    send(M::kMessageAttackUnit, &[target, V::integer(shielded as i64), V::integer(1)]);
}
pub(crate) fn md_send_rally(rec: &FormCallHead, x: f32, y: f32, kind: i64, flag: i64, sim_world: &ee_sim::World) {
    let first = id_of(r::complex_unit(unit_of(rec.o.first, sim_world), sim_world), sim_world);
    send(M::kMessageSetRallyGoal, &[point(x, y), long(kind), first, V::integer(flag as u8 as i64)]);
}
pub(crate) fn md_in_game_view(_rec: &FormCallHead, x: f32, y: f32) -> bool {
    crate::ui_host::obj_direct::view_contains(x, y) && !crate::iced_ui::hud_model::unit_info_contains(x, y)
}

// ---- the unit hack's (EEUIFMGUnitHack.cpp)

pub(crate) fn uh_send_place(unit_type: ClassId, x: f32, y: f32, player: PlayerId) {
    send(M::kMessageHackANewUnit, &[V::integer(unit_type.raw().into()), point(x, y), V::integer(player.raw().into())]);
}
pub(crate) fn uh_send_load(unit_type: ClassId) {
    send(M::kMessageLoadUnitData, &[V::integer(unit_type.raw().into()), V::integer(1)]);
}
// ---- the improvement button's (EEUIBUpgrade.cpp)

/// The unit's type.
pub(crate) fn up_unit_type(unit: UnitHandle, sim_world: &ee_sim::World) -> Option<ClassId> {
    Some(class_read(unit, |class| class.unit_type, sim_world))
}
/// The class of a unit type in the table.
fn class_at(unit_type: ClassId, sim_world: &ee_sim::World) -> Option<UnitClassHandle> {
    r::with_class_at_in(sim_world, unit_type.index(), |class| class.handle())
}
pub(crate) fn up_class_exists(unit_type: ClassId, sim_world: &ee_sim::World) -> bool {
    class_at(unit_type, sim_world).is_some()
}
/// `gUnitClassTable[unit_type]->GetTechnology()`, or the current player's technology of the unit that this one
/// replaces.
pub(crate) fn up_class_technology(unit_type: ClassId, sim_world: &ee_sim::World) -> Option<TechnologyId> {
    let player = sim_world.player_by_handle(crate::gamecpp::map::local(sim_world));
    crate::gamecpp::records::with_class(
        class_at(unit_type, sim_world),
        |rec| sim_world.technology_of(player, rec),
        sim_world,
    )
}

// ---- the status box's (EEUIFMGStatusBox.cpp)

/// `mUnit->GetUnitClass()->mCategory == kUnitCategoryGate`.
pub(crate) fn sb_is_gate(call: &BoxCallHead, sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::records::with_class(
        r::class_of(unit_of(call.o.unit, sim_world), sim_world),
        |rec| rec.fields.category,
        sim_world,
    ) == ee_sim::unit_ids::EEUnitCategory::kUnitCategoryGate
}
pub(crate) fn sb_class_armor(call: &BoxCallHead, index: i64, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::with_class(
        r::class_of(unit_of(call.o.unit, sim_world), sim_world),
        |rec| rec.fields.armor,
        sim_world,
    )[index as usize] as i64
}
pub(crate) fn sb_complex_unit_type(call: &BoxCallHead, sim_world: &ee_sim::World) -> Option<ClassId> {
    r::try_with_unit_class_in(unit_of(call.o.complex, sim_world)?, |class| class.id(), sim_world)
}
// ---- the command buttons' (EEUIFMGStatusButton.cpp)

pub(crate) fn sbt_unit_cloaked(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    r::try_with_unit_in(unit, |rec| rec.complex.cloaked > 0, sim_world).unwrap_or(false)
}
pub(crate) fn sbt_unit_is_priest(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    uc_is::is_priest(r::class_of(unit, sim_world), sim_world)
}
pub(crate) fn sbt_first_category(rec: &FormCallHead, sim_world: &ee_sim::World) -> ee_sim::unit_ids::EEUnitCategory {
    crate::gamecpp::records::with_class(
        r::class_of(unit_of(rec.o.first, sim_world), sim_world),
        |rec| rec.fields.category,
        sim_world,
    )
}
pub(crate) fn sbt_first_type(rec: &FormCallHead, sim_world: &ee_sim::World) -> ClassId {
    crate::gamecpp::records::with_class(
        r::class_of(unit_of(rec.o.first, sim_world), sim_world),
        |rec| rec.fields.unit_type,
        sim_world,
    )
}
pub(crate) fn sbt_send_unload(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let first = unit_of(rec.o.first, sim_world);
    let [x, y] = r::with_unit(first, |rec| rec.rts.tile_or_far(), sim_world);
    send(M::kMessageUnloadTransport, &[id_of(first, sim_world), V::integer(x.into()), V::integer(y.into())]);
}
pub(crate) fn send_research(unit: u32, technology: TechnologyId, shift: bool) {
    let values = [V::integer(unit as i64), V::integer(technology.raw().into()), V::integer(shift as i64)];
    send(M::kMessageResearchTechnology, &values);
}
pub(crate) fn send_remove_research(unit: u32, technology: TechnologyId, shift: bool) {
    let values =
        [V::integer(unit as i64), V::integer(technology.raw().into()), V::integer(0), V::integer(shift as i64)];
    send(M::kMessageRemoveTechnology, &values);
}
/// `gUnitClassTable[index]`.
pub(crate) fn sbt_class(rec: &FormCallHead, class: ClassId, sim_world: &ee_sim::World) -> Option<UnitClassHandle> {
    rec.class_at(class, |c| c.as_handle(), sim_world)
}
/// `class->IsLandBuilding()` (the class kinds' dispatch).
pub(crate) fn sbt_class_is_land_building(class: UnitClassHandle, sim_world: &ee_sim::World) -> bool {
    ee_sim::units::cls_dispatch::class_is_land_building(Some(class), sim_world)
}
/// `class->GetPopulationCost()` (`weight`).
pub(crate) fn sbt_class_population(class: UnitClassHandle, sim_world: &ee_sim::World) -> i64 {
    r::with_class(class, |rec| rec.fields.weight, sim_world) as i64
}
/// `gUnitSetManager.GetSet(0x2f)->Contains(unit)` (false without the set).
pub(crate) fn sbt_in_fanatic_set(rec: &FormCallHead, unit: ClassId, sim_world: &ee_sim::World) -> bool {
    rec.owner.is_some_and(|_owner| {
        let world = &*sim_world;
        ee_sim::app::unit_sets::contains_in(world, 0x2f, unit)
    })
}
pub(crate) fn sbt_main_group_l1c(value: i64) {
    update_group(main_game_form(), |group| group.l1c = value as i32)
}
pub(crate) fn sbt_main_group_reset() {
    update_group(main_game_form(), |group| group.reset.set(true))
}

// ---- the main panel group's (EEUIFMGMainGroup.cpp)

pub(crate) fn mg_player_human(player: PlayerHandle, sim_world: &ee_sim::World) -> bool {
    crate::ui_runtime::ui_objects::ui().is_some_and(|_ui| r::player_is_human(player, sim_world))
}

// ---- the icon bar's (EEUICUnitIconBar.cpp)

pub(crate) fn ib_class_transport(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    uc_is::is_transport(r::class_of(unit, sim_world), sim_world)
}
pub(crate) fn ib_class_air_base(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    uc_is::is_air_base(r::class_of(unit, sim_world), sim_world)
}
pub(crate) fn ib_class_paratrooper_bomber(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    class_read(unit, |class| class.is_paratrooper_bomber, sim_world)
}
pub(crate) fn ib_class_family(unit: UnitHandle, sim_world: &ee_sim::World) -> FamilyId {
    class_read(unit, |class| class.family, sim_world)
}

// ---- the mini map's and the events' sends

pub(crate) fn mm_send_flare(x: i64, y: i64) {
    send(M::kMessageSendFlare, &[long(x), long(y)]);
}
/// `EENewMRecord(kMessageEndCinematic, {gWorld.saved_game_speed})`.
pub(crate) fn ev_end_cinematic(sim_world: &ee_sim::World) {
    send(M::kMessageEndCinematic, &[V::float(sim_world.world_record.saved_game_speed)]);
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
// ---- the actions the HUD makes (`new EEAScroll`, ...: each an `EEARust` of its kind and nothing more)

use crate::commands::game_actions::{ActionKind, EeScreensGaFields as GaF};
use crate::gamecpp::game_actions_cpp_host::GameAction;

pub(crate) fn mf_scroll_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::Scroll);
    crate::hud::main_form_fields::with_scroll(form(rec), |slot| *slot = Some(action));
}
pub(crate) fn mf_mouse_click_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::MouseClick);
    with_objects(form(rec), |o| o.mouse_click = Some(action));
}
pub(crate) fn mf_lasso_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::Lasso);
    with_objects(form(rec), |o| o.lasso = Some(action));
}
pub(crate) fn mf_build_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::Build);
    with_objects(form(rec), |o| o.build = Some(action));
}
pub(crate) fn mf_calamity_new(rec: &FormCallHead) {
    let action = GameAction::new(ActionKind::Calamity);
    with_objects(form(rec), |o| o.calamity = Some(action));
}
/// The build order's technology.
pub(crate) fn mf_set_build_tech(rec: &FormCallHead, technology: TechnologyId) {
    edit_action(form(rec), |o| &mut o.build, |build| build.technology = Some(technology));
}
/// The calamity order's technology, and the call's class.
pub(crate) fn mf_calamity_set(rec: &FormCallHead, technology: TechnologyId) {
    let class = rec.o.calamity;
    edit_action(
        form(rec),
        |o| &mut o.calamity,
        |a| {
            a.technology = Some(technology);
            a.calamity_class = class;
        },
    );
}
/// `mCalamity->SetCasterID(mCaster->mUnitID)`.
pub(crate) fn mf_calamity_set_caster(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let id =
        crate::gamecpp::records::with_unit(unit_of(rec.o.caster, sim_world), |rec| rec.rts.unit_id, sim_world) as i32;
    edit_action(form(rec), |o| &mut o.calamity, |calamity| calamity.caster_id = id);
}
/// `(first = the selected group's first unit) != NULL`.
pub(crate) fn mf_first_from_group(rec: &mut FormCallHead, sim_world: &ee_sim::World) -> bool {
    let first = crate::ui_runtime::uit_world::selected_first_unit(sim_world);
    rec.o.first = r::arena_unit_id(first, sim_world);
    first.is_some()
}
pub(crate) fn mf_caster_first(rec: &mut FormCallHead, sim_world: &ee_sim::World) {
    rec.o.caster = r::arena_unit_id(crate::ui_runtime::uit_world::selected_first_unit(sim_world), sim_world)
}
/// `gCommunications->GetIsGamePaused()`.
pub(crate) fn mf_comms_paused() -> bool {
    comms().is_paused()
}
/// `(long)the local player's total population`.
pub(crate) fn mf_population(sim_world: &ee_sim::World) -> i64 {
    player_economy(r::current_player_in(sim_world), |e| i64::from(e.total_population(false, false)), sim_world)
}
fn player_economy<R>(
    player: Option<PlayerHandle>,
    read: impl FnOnce(ee_sim::units::player_econ::game::EconomyView<'_>) -> R,
    sim_world: &ee_sim::World,
) -> R {
    read(ee_sim::units::player_econ::game::EconomyView { world: sim_world, player })
}
/// `mComplex->GetPlayer()`'s count of queued improvements.
pub(crate) fn sb_count_queued(
    call: &BoxCallHead,
    unit_type: ClassId,
    improvement: EEImprovementKind,
    sim_world: &ee_sim::World,
) -> i64 {
    let player = r::owner_of(unit_of(call.o.complex, sim_world), sim_world);
    i64::from(player_economy(player, |e| e.queued(ImprovementOrder { unit_type, kind: improvement }), sim_world))
}

// ---- the button objects (`EEButtonObject`: a view of gamecpp db_media.rs `EeGameButton`)

/// `EEButtonObject::Get(index)`.
fn button_at(index: u32) -> Option<ee_sim::ids::ButtonHandle> {
    ee_sim::ids::ButtonHandle::from_index(&crate::gamecpp::database::data(), i32::try_from(index).ok()?)
}
use crate::ui_runtime::uit_direct::button_fields;
pub(crate) fn mg_button_exists(index: u32) -> bool {
    button_at(index).is_some()
}
/// The button's place on the panel (0 without the button).
pub(crate) fn mg_button_position(index: u32) -> i64 {
    button_fields(button_at(index)).map_or(0, |button| button.position as i64)
}
pub(crate) fn mg_object_has_hot_key(index: u32) -> bool {
    mg_object_hot_key(index).is_some()
}
pub(crate) fn mg_object_hot_key(index: u32) -> Option<crate::input::hotkeyobj::HotKey> {
    button_fields(button_at(index)).and_then(|button| crate::input::hotkeyobj::database_key(button.hot_key_index))
}
pub(crate) fn command_icon(target: crate::hud::status_button::CommandTarget, sim_world: &ee_sim::World) -> Option<i32> {
    use crate::hud::status_button::CommandTarget;
    let object = match target {
        CommandTarget::Command(command) => button_at(command.button()),
        CommandTarget::Research(research) => {
            let node = tt::get(current_tree(sim_world), research.technology, sim_world)?;
            tt::button(node, sim_world)
        }
    };
    button_fields(object).map(|button| button.id)
}

// ---- the events, the players, the mini map's flare, the texts

/// Register the player’s herds or towns with the continent manager.
fn player_register(
    player: PlayerId,
    kind: ee_sim::units::player_areas::AreaKind,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    use ee_sim::units::player_areas::Areas;
    let world = r::PublishedWorld::from_world(sim_world);
    if let Some(player) = world.at(player.raw().into()) {
        ee_sim::units::player_native::OwnedPlayerAreas { player, owner }.register_areas(kind, sim_world)
    }
}
pub(crate) fn player_register_herds(
    player: PlayerId,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    player_register(player, ee_sim::units::player_areas::AreaKind::Herd, sim_world, owner)
}
pub(crate) fn player_assign_herds(
    player: PlayerId,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    use ee_sim::units::player_areas::Areas;
    let world = r::PublishedWorld::from_world(sim_world);
    if let Some(player) = world.at(player.raw().into()) {
        ee_sim::units::player_native::OwnedPlayerAreas { owner, player }.assign_herds(sim_world)
    }
}
pub(crate) fn player_register_towns(
    player: PlayerId,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    player_register(player, ee_sim::units::player_areas::AreaKind::Town, sim_world, owner)
}
pub(crate) fn player_assign_towns(
    player: PlayerId,
    sim_world: &mut ee_sim::World,
    owner: &crate::sim_world::WorldCell,
) {
    use ee_sim::units::player_areas::Areas;
    let world = r::PublishedWorld::from_world(sim_world);
    if let Some(player) = world.at(player.raw().into()) {
        ee_sim::units::player_native::OwnedPlayerAreas { owner, player }.assign_towns(sim_world)
    }
}
/// `gResource->GetString(id, text)`: the text left alone without the string.
fn load_string(id: i64, text: &mut ByteText) {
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
        r::class_of(unit_of(call.o.unit, sim_world), sim_world),
        |rec| rec.fields.name_string_id,
        sim_world,
    ) as i64;
    if let Some(s) = crate::hud::hud_direct::resource_string(id) {
        call.text.assign_bytes(s);
    }
}

// ---- the unit hack (`EEUIFMGUnitHack`: the form's [`UnitHack`], Rust-made since UI round 14)

use crate::hud::main_form_fields::with_unit_hack_slot;
use crate::hud::unit_hack::UnitHack;
use crate::hud::unit_hack_calls::{with_hack, UnitHackState, UnitLists};
use crate::ui_host::game_cpp::Ffi;

pub(crate) fn mf_new_unit_hack(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let units = UnitHack::new(sim_world.unit_classes());
    let state = Box::new(UnitHackState { units, lists: UnitLists::default() });
    drop(with_unit_hack_slot(form(rec), |slot| slot.replace(state)));
}

pub(crate) fn mfb_unit_hack_delete(form: Option<FormKey>) {
    drop(with_unit_hack_slot(form, Option::take));
}

pub(crate) fn hack_update(rec: &FormCallHead, x: f32, y: f32, sim_world: &ee_sim::World) {
    with_hack(form(rec), &mut Ffi, |hack, host| {
        host.player = crate::hud::hud_views::local_player_id(sim_world);
        hack.update(host, [x, y], sim_world)
    })
}
/// (`EEUIFMGUnitHack::Fn157269`: an empty body)
pub(crate) fn hack_point(_rec: &FormCallHead, _x: f32, _y: f32) {}
pub(crate) fn hack_place(rec: &FormCallHead, x: f32, y: f32, sim_world: &ee_sim::World) {
    with_hack(form(rec), &mut Ffi, |hack, host| {
        host.player = crate::hud::hud_views::local_player_id(sim_world);
        hack.place_unit(host, [x, y], sim_world)
    })
}
pub(crate) fn mf_fill_hack(rec: &FormCallHead) {
    with_hack(form(rec), &mut Ffi, |hack, host| hack.fill_combo_box(host))
}

// ---- the session's and the local player's

/// `static_cast<EEServer*>(gCommunications)->mNumLoadResponses = 0`.
pub(crate) fn server_clear_load_responses() {
    crate::gamecpp::session_objs::with_current_server(|t| t.num_load_responses = 0);
}
/// `static_cast<EEClient*>(gCommunications)->mServerLostAfterLoading`.
pub(crate) fn ug_server_lost_after_loading() -> bool {
    crate::gamecpp::session_objs::with_current_client(|t| t.server_lost_after_loading)
}

// ---- the placements' world calls (placement_ffi.rs; were EEUIBuildGate.cpp's and EEUIBuildWall.cpp's shims)

/// `gUIManager->GetMainGameForm()->mIsCursorLocked = false`.
pub(crate) fn pl_unlock_cursor() {
    crate::hud::main_form_fields::with_fields(main_game_form(), |form| form.is_cursor_locked = false);
}
/// `gUIManager->GetMainGameForm()->SetUIState(0)`.
pub(crate) fn pl_main_cancel(sim_world: &mut ee_sim::World) {
    main_form_ffi::set_ui_state_of(main_game_form(), Default::default(), sim_world)
}
fn placement_player(player: Option<PlayerId>, sim_world: &ee_sim::World) -> Option<PlayerHandle> {
    r::player_in(sim_world, player?.index())
}
pub(crate) fn pl_gate_highlight(
    owner: &crate::sim_world::WorldCell,
    player: Option<PlayerId>,
    wall_type: ClassId,
    sim_world: &mut ee_sim::World,
) {
    ee_sim::units::ucb_gate::highlight_gate_walls(
        &mut ee_sim::units::ucb_gate::game::OwnedGate(owner),
        placement_player(player, sim_world),
        wall_type,
        sim_world,
    )
}
pub(crate) fn pl_gate_unhighlight(
    owner: &crate::sim_world::WorldCell,
    player: Option<PlayerId>,
    wall_type: ClassId,
    sim_world: &mut ee_sim::World,
) {
    ee_sim::units::ucb_gate::clear_gate_highlights(
        &mut ee_sim::units::ucb_gate::game::OwnedGate(owner),
        placement_player(player, sim_world),
        wall_type,
        sim_world,
    )
}

// ---- the UI object's members (`EEUserInterface`'s: each a Rust export)

use crate::ui_host::ui_calls_ffi as uic;

pub(crate) fn uim_pause(owner: &crate::sim_world::WorldCell) {
    owner.graphics_thread.pause()
}
pub(crate) fn uim_resume(owner: &crate::sim_world::WorldCell) {
    owner.graphics_thread.resume()
}
pub(crate) fn ui_resume_graphics(owner: &crate::sim_world::WorldCell) {
    owner.graphics_thread.resume()
}
/// `gUserInterface->OpenForm(form)`.
pub(crate) fn ev_open_form(form: Option<FormKey>) -> i32 {
    crate::ui_runtime::ui_objects::UiSignal::OpenForm(form).post();
    0
}
/// `gUserInterface->PostSelectEditorTab(tab, page)`.
pub(crate) fn sh_post_select_tab(tab: u8, page: i32) {
    crate::ui_runtime::ui_objects::UiSignal::SelectTab { tab, page }.post();
}
/// `ResizeGameScreen(gGameWindowWidth, gGameWindowHeight, a, b)`.
fn resize_game(a: bool, b: bool, sim_world: &mut ee_sim::World) {
    let s = r::settings_snapshot();
    uic::ui_resize_game_screen(s.game_window_width as u32, s.game_window_height as u32, a, b, sim_world)
}
pub(crate) fn uim_resize_game(sim_world: &mut ee_sim::World) {
    resize_game(true, true, sim_world)
}
pub(crate) fn ug_resize_game(a: bool, b: bool, sim_world: &mut ee_sim::World) {
    resize_game(a, b, sim_world)
}
pub(crate) fn uim_resize_menu(sim_world: &mut ee_sim::World) {
    es_direct::rc_resize_menu(sim_world)
}
/// `ResizeGameScreen(menu_width_for(gGameWindowWidth, gGameWindowHeight), EEMenuHeight(), a, b)`.
pub(crate) fn ug_resize_menu(a: bool, b: bool, sim_world: &mut ee_sim::World) {
    let s = r::settings_snapshot();
    let width = crate::gamecpp::posix_main::menu_width_for(s.game_window_width, s.game_window_height);
    uic::ui_resize_game_screen(width as u32, menu_height(), a, b, sim_world)
}
/// `(uint32_t)EEMenuHeight()`.
pub(crate) fn menu_height() -> u32 {
    crate::gamecpp::posix_main::menu_height() as u32
}
// ---- the main game form's members on a call record of the form alone (`EEUIFMGFormCall(form)`)

/// Each HUD action owns its temporary text and starts with no picked object.
pub(crate) fn with_form_call<R>(
    scope: crate::sim_world::WorldScope<'static>,
    form: Option<FormKey>,
    f: impl FnOnce(&mut FormCallHead) -> R,
) -> R {
    with_form_args(scope, form, |_| {}, f)
}

pub(crate) fn with_form_args<R>(
    mut scope: crate::sim_world::WorldScope<'static>,
    form: Option<FormKey>,
    init: impl FnOnce(&mut crate::hud::hud_direct::EeScreensFormCallObjects),
    f: impl FnOnce(&mut FormCallHead) -> R,
) -> R {
    let mut o = crate::hud::hud_direct::EeScreensFormCallObjects { form, ..Default::default() };
    init(&mut o);
    // A stale form must never pick up the replacement HUD's owner.
    let state = crate::ui_runtime::world_form::find(form);
    let hud = state.as_ref().and_then(|state| state.hud.as_ref());
    scope.owner = hud.map(|hud| hud.owner);
    f(&mut FormCallHead {
        o,
        owner: scope.owner,
        session: hud.map(|hud| hud.session.clone()),
        ..FormCallHead::new(&scope)
    })
}

pub(crate) fn md_set_entity_group(
    rec: &FormCallHead,
    group: crate::hud::main_form::ControlGroup,
    sim_world: &mut ee_sim::World,
) {
    with_form_call(crate::sim_world::WorldScope::outputs(sim_world), form(rec), |call| {
        main_form_ffi::main_form_entity_group(call, group, sim_world)
    })
}

// ---- HUD improvement costs and eligibility

/// The class of a unit that is there, read.
fn class_read<R>(
    unit: UnitHandle,
    read: impl FnOnce(&ee_sim::world::unit_class_fields::EeUnitsUnitClassFields) -> R,
    sim_world: &ee_sim::World,
) -> R {
    r::try_with_unit_class_in(unit, |class| read(&class.fields), sim_world).expect("live unit class")
}
/// The unit's owner and the order for one more level of its type's improvement.
fn improvement_order(
    unit: UnitHandle,
    kind: EEImprovementKind,
    sim_world: &ee_sim::World,
) -> (Option<PlayerHandle>, ImprovementOrder) {
    let unit_type = up_unit_type(unit, sim_world).expect("a unit's type is a row of the table");
    let order = ImprovementOrder { unit_type, kind };
    (r::owner_of(unit, sim_world), order)
}
pub(crate) fn can_buy_improvement(
    unit: UnitHandle,
    attribute: EEImprovementKind,
    reason: &mut ByteText,
    sim_world: &ee_sim::World,
) -> bool {
    let (player, order) = improvement_order(unit, attribute, sim_world);
    player_economy(player, |e| e.can_buy(order, Some(reason), sim_world), sim_world)
}
pub(crate) fn improvement_maxed(unit: UnitHandle, attribute: EEImprovementKind, sim_world: &ee_sim::World) -> bool {
    let (player, order) = improvement_order(unit, attribute, sim_world);
    player_economy(player, |e| e.maxed(order, sim_world), sim_world)
}
pub(crate) fn improvement_level(unit: UnitHandle, attribute: EEImprovementKind, sim_world: &ee_sim::World) -> i32 {
    let (player, order) = improvement_order(unit, attribute, sim_world);
    player_economy(player, |e| e.level(order), sim_world) as i32
}

// ---- the command buttons' production and calamity reads
fn can_produce(
    owner: &crate::sim_world::WorldCell,
    technology: TechnologyId,
    class: ClassId,
    count: i32,
    reason: Option<&mut ByteText>,
    sim_world: &mut ee_sim::World,
) -> bool {
    let Some(player) = r::current_player_in(sim_world) else { return false };
    ee_sim::units::player_kind::can_produce(
        owner,
        player,
        (Some(technology), class.raw().into(), count),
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
        can_produce(owner, research.technology, research.unit_type, count as i32, Some(text), sim_world)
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
        r.unit_type,
        1,
        None,
        sim_world,
    )
}
pub(crate) fn mf_can_produce(rec: &mut FormCallHead, technology: TechnologyId, sim_world: &mut ee_sim::World) -> i64 {
    let unit = unit_of(rec.o.unit, sim_world);
    let class = crate::gamecpp::records::with_class(
        r::class_of(r::complex_unit(unit, sim_world), sim_world),
        |rec| rec.fields.unit_type,
        sim_world,
    );
    let owner = rec.owner.or(rec.scope.owner).expect("production query requires world");
    rec.text.with_wide(|text| can_produce(owner, technology, class, 1, Some(text), sim_world)) as i64
}
/// The cost of a calamity class (0 without the class).
pub(crate) fn sbt_calamity_cost(calamity: CalamityId, sim_world: &ee_sim::World) -> i64 {
    let class = crate::gamecpp::calamity_objects::calamity_class_of(&sim_world.calamity_classes, calamity);
    let class = class.and_then(|class| sim_world.calamity_class_records.get(class));
    class.map_or(0, |class| class.fields.cost as i64)
}
pub(crate) fn mf_calamity_target_kind(
    rec: &FormCallHead,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::tech::calamity_class::TargetKind> {
    let class = rec.o.calamity?;
    sim_world.calamity_class_records.get(class)?.fields.class_enum.map(ee_sim::tech::calamity_class::target_kind)
}
pub(crate) fn sbt_trade_price(resource: crate::hud::resource::Resource, buy: bool, sim_world: &ee_sim::World) -> i64 {
    let player = r::current_player_in(sim_world);
    let resource = ee_sim::game_ids::ResourceType::STOCKED[resource.index()];
    i64::from(ee_sim::netmsg::execute::ffi::player_trade_price_in(sim_world, player, resource, buy))
}

// ---- the tech tree's (ee_game tech_tree objects.rs: a tree's and a node's members as the C++ inline ones made them)

use crate::tech_tree::objects as tt;

/// `gWorld.GetCurrentPlayer()->GetTechTree()`.
fn current_tree(sim_world: &ee_sim::World) -> Option<ee_sim::ids::TechTreeId> {
    tt::player_tree(r::current_player_in(sim_world), sim_world)
}
pub(crate) fn mg_node_available(node: TechNodeId, sim_world: &ee_sim::World) -> bool {
    tt::is_available(node, sim_world)
}
pub(crate) fn current_node(
    _rec: &FormCallHead,
    technology: TechnologyId,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::TechNodeId> {
    (|world: &ee_sim::World| {
        let player = ee_sim::world::WorldView::from_world(world)?.current_player_in(world)?;
        world.tech().tree_get(player.player().objects.technologies?, technology)
    })(sim_world)
}
pub(crate) fn mf_node_load(rec: &mut FormCallHead, technology: TechnologyId, sim_world: &ee_sim::World) {
    rec.o.node = current_node(rec, technology, sim_world);
}
/// `node->Contains(unit)`.
pub(crate) fn sbt_node_contains(node: TechNodeId, unit: ClassId, sim_world: &ee_sim::World) -> bool {
    sim_world.tech().node_data(node).expect("a loaded tech node's data").contains_class(unit.raw().into())
}
/// The current tree's node of a technology (the buttons and the shell ask for the tree's own).
fn tree_node(
    tree: ee_sim::ids::TechTreeId,
    technology: TechnologyId,
    sim_world: &ee_sim::World,
) -> ee_sim::ids::TechNodeId {
    tt::get(tree, technology, sim_world).expect("the tree's tech node")
}
/// `mBuildGate.mWallType = the node's first unit class`.
pub(crate) fn mf_gate_wall_type_from_node(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let node = rec.o.node.expect("the form's tech node");
    let wall_type = tt::unit_class(node, 0, sim_world);
    if let Some(gate) = crate::hud::main_form_fields::gate(form(rec)) {
        gate.set(|g| g.wall_type = ClassId::from_record(wall_type));
    }
}
pub(crate) fn sh_tree_depends(
    tree: ee_sim::ids::TechTreeId,
    technology: TechnologyId,
    on: TechnologyId,
    sim_world: &ee_sim::World,
) -> bool {
    tt::tree_depends(tree, (technology, on), sim_world)
}
pub(crate) fn sh_tree_set_obsoleted(
    owner: &crate::sim_world::WorldCell,
    tree: ee_sim::ids::TechTreeId,
    technology: TechnologyId,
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
pub(crate) fn sh_tree_epoch_reached(
    tree: ee_sim::ids::TechTreeId,
    technology: TechnologyId,
    sim_world: &ee_sim::World,
) -> bool {
    tt::nf(tree_node(tree, technology, sim_world), sim_world).epoch as i64 <= tt::current_epoch(tree, sim_world)
}
pub(crate) fn sh_tree_obsoleted(
    tree: ee_sim::ids::TechTreeId,
    technology: TechnologyId,
    sim_world: &ee_sim::World,
) -> bool {
    tt::nf(tree_node(tree, technology, sim_world), sim_world).scen_editor_obsoleted
}
pub(crate) fn mf_text_epoch_title(rec: &mut FormCallHead, sim_world: &ee_sim::World) {
    let id = (|world: &ee_sim::World| {
        let player = ee_sim::world::WorldView::from_world(world)?.current_player_in(world)?;
        let epoch = world.tech().tree_fields(player.player().objects.technologies?).current_epoch;
        Some(world.tech().epoch_title_id(epoch))
    })(sim_world)
    .expect("a live tech tree");
    rec.text.with_wide(|text| load_string(id as i32 as i64, text))
}
pub(crate) fn hud_node_cost(rec: &mut FormCallHead, r: crate::hud::status_button::Research, sim_world: &ee_sim::World) {
    let node = current_node(rec, r.technology, sim_world).expect("live technology node");
    rec.text
        .with_wide(|text| crate::tech_tree::host::write_tech_cost(node, r.unit_type.raw().into(), 1.0, text, sim_world))
}
pub(crate) fn improvement_cost(
    node: ee_sim::ids::TechNodeId,
    unit: UnitHandle,
    factor: f32,
    out: &mut ByteText,
    sim_world: &ee_sim::World,
) {
    let class = class_read(unit, |class| class.unit_type, sim_world).raw().into();
    crate::tech_tree::host::write_tech_cost(node, class, factor, out, sim_world)
}

// ---- the media and the sounds (`EEMedia::Get`, `EESoundObject::Get`: the db tables' rows)

pub(crate) fn sound_unload_media(sound: ee_sim::ids::SoundObjectHandle) {
    crate::preload_media::sound_unload_media(sound);
}

// ---- the session (`gCommunications`' members: each a call on its Rust object)

fn comms() -> crate::gamecpp::net::Net {
    crate::gamecpp::net::global()
}
/// `server->UnpauseGame()`.
pub(crate) fn server_unpause() {
    if let Some(s) = comms().server {
        crate::gamecpp::net::pause_game(s, false);
    }
}
pub(crate) fn server_set_humans(humans: u32) {
    comms().set_human_players(humans as u8)
}
pub(crate) fn server_set_multiplayer(multiplayer: bool) {
    comms().set_multiplayer(multiplayer)
}
pub(crate) fn client_start_threads() {
    if let Some(c) = comms().client {
        c.start_threads().ok();
    }
}
/// `gCommunications->ProcessLocalUserInput(message)`.
pub(crate) fn ib_send(message: crate::lle::nemsg::NetMessage) {
    es_direct::send_local(message);
}

// ---- the main panel group's and the portrait's unit reads

/// `unit->GetComplexUnit()->mCitizenBuildQueue.len()`.
pub(crate) fn mg_queue_size(unit: UnitHandle, sim_world: &ee_sim::World) -> i64 {
    r::with_unit(r::complex_unit(unit, sim_world), |rec| rec.complex.citizen_build_queue.len(), sim_world) as i64
}
/// `unit->GetComplexUnit()->GetCitizenBuildTarget(index)->GetClass()->GetTechnology()`.
pub(crate) fn mg_queue_key(unit: UnitHandle, index: u32, sim_world: &ee_sim::World) -> Option<TechnologyId> {
    let target = unit_of(
        crate::gamecpp::records::with_unit(
            r::complex_unit(unit, sim_world),
            |rec| rec.complex.citizen_build_queue[index as usize],
            sim_world,
        ),
        sim_world,
    );
    let class = r::class_of(target, sim_world);
    crate::gamecpp::records::with_class(class, |rec| rec.fields.technology, sim_world)
}
pub(crate) fn mg_remove_cloak(unit: UnitHandle, sim_world: &mut ee_sim::World) {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ee_sim::units::uu_cloak::remove_cloak_effect(ui.owner, Some(unit), sim_world)
    }
}
pub(crate) fn mg_add_cloak(unit: UnitHandle, sim_world: &mut ee_sim::World) {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ee_sim::units::uu_cloak::add_cloak_effect(ui.owner, Some(unit), sim_world)
    }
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
    mm_tile_exists(i64::from(long_of(x)), i64::from(long_of(y)), sim_world)
}
pub(crate) fn mm_tile_exists(x: i64, y: i64, sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::map::map_tile(crate::gamecpp::map::map_in(sim_world), x, y, sim_world).is_some()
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
    dispatch_action(main_game_form(), |o| &mut o.build, |a| gaf::build_gate(owner, a, x, y, direction, sim_world));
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
        |o| &mut o.build,
        |a| gaf::build_wall(owner, a, start_x, start_y, end_x, end_y, sim_world),
    );
}
impl FormCallHead<'_> {
    /// The action uses this form invocation's token, even when placement
    /// or scrolling reenters the form while its action slot is detached.
    fn run_action<R>(
        &self,
        slot: fn(&mut MfO) -> &mut Option<GameAction>,
        run: impl FnOnce(&mut Ga<'_, CommandContext<'_>>) -> R,
    ) -> Option<R> {
        dispatch_action(form(self), slot, |fields| {
            let mut world = CommandContext::new(self.scope);
            run(&mut Ga::new(fields, &mut world))
        })
    }
}
pub(crate) fn build_at(rec: &FormCallHead, x: f32, y: f32, sim_world: &mut ee_sim::World) {
    rec.run_action(|o| &mut o.build, |a| a.build(x, y, sim_world));
}
pub(crate) fn md_calamity_check(rec: &FormCallHead, x: f32, y: f32, sim_world: &mut ee_sim::World) -> i64 {
    rec.run_action(|o| &mut o.calamity, |a| a.check([x, y], sim_world)).unwrap_or_default() as i64
}
/// `mCalamity->Cast(mForm->GetMouseLocation())`.
pub(crate) fn mf_calamity_cast(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    let at = crate::ui_runtime::uit_direct::sh_form_mouse(form(rec));
    rec.run_action(|o| &mut o.calamity, |a| a.cast(at.into(), sim_world));
}
/// `mScroll->Update(gMouse->mPosition)`, once a frame.
pub(crate) fn mf_scroll(rec: &FormCallHead, _sim_world: &mut ee_sim::World) {
    let Some(owner) = rec.owner else { return };
    let p = owner.mouse.position();
    // out of its slot, as in [`dispatch_action`]
    let Some(mut scroll) = crate::hud::main_form_fields::with_scroll(form(rec), Option::take).flatten() else { return };
    let mut world = CommandContext::new(rec.scope);
    Ga::new(&mut scroll, &mut world).scroll_update([p.x, p.y]);
    crate::hud::main_form_fields::with_scroll(form(rec), |slot| {
        slot.get_or_insert(scroll);
    });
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
            select_at_mouse(owner, &mut GameAction::new(ActionKind::TriggerClick), 1, sim_world)
        }
        Gesture::Box(Button::Left, rect) => {
            select_in_rect(owner, &mut GameAction::new(ActionKind::TriggerLasso), rect, 1, sim_world)
        }
        Gesture::Box(Button::Right, rect) => {
            deselect_in_rect(owner, &mut GameAction::new(ActionKind::TriggerLasso), rect, sim_world)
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
    click_execute(owner, &mut GameAction::new(crate::commands::game_actions::ActionKind::TriggerClick), x, y, sim_world)
}
pub(crate) fn trigger_add_visible_type(
    owner: &'static crate::sim_world::WorldCell,
    unit: UnitHandle,
    sim_world: &mut ee_sim::World,
) {
    crate::ui_host::ui15a_direct::select_visible_type(
        owner,
        &mut GameAction::new(crate::commands::game_actions::ActionKind::TriggerLasso),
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
    form: Option<FormKey>,
    begin: Option<&std::sync::Arc<ee_render::camera::GameCamera>>,
    sim_world: &mut ee_sim::World,
) {
    use crate::hud::hud_views;
    use crate::iced_ui::{hud::CTL_COMMAND_UNITS, hud_model};
    use crate::input::input_direct;
    use crate::input::{command_units::gesture::Gesture, cu_direct as cu};
    use crate::ui_host::obj_direct;
    use ee_base::input::bindings::MouseButton;
    let at = owner.mouse.position();
    let mut drag = hud_model::command_drag();
    let changes = MouseButton::Right.entity().map(|button| button.button_changes()).unwrap_or_default();
    if changes.is_empty() {
        if !input_direct::mouse_right_down() {
            drag.cancel();
        } else if drag.can_face {
            if !drag.has_arrow() {
                return;
            }
            let target = drag.projected_target(at);
            drag.update(at, target, obj_direct::window_size(false) as f32);
        }
        hud_model::publish_drag(drag);
        return;
    }
    // The keyboard may already reflect the next press. Use the Shift bit from each click.
    let modifiers = ee_base::input::system::keyboard_modifiers() & !1;
    let execute = |point, angle, dragged, shift: bool, sim_world: &mut ee_sim::World| {
        dispatch_action(
            form,
            |o| &mut o.mouse_click,
            |a| cu::execute_fields(owner, a, point, modifiers | u32::from(shift), angle, dragged, sim_world),
        );
    };
    // A single poll can close the previous gesture, start the next and even finish it.
    // Keep each release paired with its press instead of coalescing them into two flags.
    for change in changes {
        if change.down {
            let Some(point) = cu::point_at(&owner.camera, at, sim_world) else {
                execute(None, None, false, change.shift, sim_world);
                continue;
            };
            if let Some(camera) = begin.filter(|_| drag.slot.is_none()) {
                drag = Gesture::new(
                    CTL_COMMAND_UNITS,
                    owner.camera.viewport().view_rectangle,
                    #[cfg(not(test))]
                    camera,
                    #[cfg(not(test))]
                    owner.graphics(),
                );
            }
            drag.begin(at, point, hud_views::selection_takes_facing(sim_world));
            continue;
        }
        if !drag.active {
            continue;
        }
        let point = cu::point_at(&owner.camera, drag.down, sim_world).map(|p| Ge2DPoint { x: p.x, y: p.y });
        let dragged = drag.facing.is_some();
        let angle = drag.facing.or_else(|| drag.can_face.then(|| drag.group_facing(cu::selection_center(sim_world))));
        drag.cancel();
        hud_model::publish_drag(drag.clone());
        execute(point, angle, dragged, change.shift, sim_world);
    }
    if drag.active {
        hud_model::publish_drag(drag);
    }
}

fn release_bounds(owner: &crate::sim_world::WorldCell) {
    use crate::ui_host::obj_direct::window_size;
    owner.mouse.set_bounds([0.0, 0.0, window_size(false) as f32, window_size(true) as f32]);
}

pub(crate) fn cancel_selection(owner: &crate::sim_world::WorldCell) {
    if crate::iced_ui::hud_model::with_selection(|s| s.cancel()) {
        release_bounds(owner);
    }
}

/// Advance the captured map gesture before routing any input to the HUD panels.
/// Run the simulation actions only after releasing the HUD lock.
pub(crate) fn update_selection(
    owner: &'static crate::sim_world::WorldCell,
    form: Option<FormKey>,
    begin: bool,
    sim_world: &mut ee_sim::World,
) {
    use crate::editor::editor_object::selection::{Button, Gesture, Pointer};
    use crate::input::input_direct;
    use crate::ui_host::tk_direct;
    let at = owner.mouse.position();
    let view = owner.camera.viewport().view_rectangle;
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
    let mode = input_direct::map_modifiers(ee_base::input::bindings::MouseButton::Left);
    match gesture {
        Gesture::Begin => {
            owner.mouse.set_bounds([view.left, view.top, view.right, view.bottom]);
            return;
        }
        Gesture::SameType => {
            if let Some(unit) = tk_direct::su_pick(owner, sim_world) {
                if crate::hud::hud_views::own_live(unit, sim_world) {
                    dispatch_action(
                        form,
                        |o| &mut o.lasso,
                        |a| crate::ui_host::ui15a_direct::select_visible_type(owner, a, unit, mode as i64, sim_world),
                    );
                }
                crate::gamecpp::unit_dereference(owner, unit, sim_world);
            }
        }
        Gesture::Box(_, rect) => {
            dispatch_action(form, |o| &mut o.lasso, |a| select_in_rect(owner, a, rect, mode as i32, sim_world));
        }
        Gesture::Click(_, _) => {
            dispatch_action(form, |o| &mut o.mouse_click, |a| select_at_mouse(owner, a, mode, sim_world));
        }
        Gesture::Cancel => {}
    }
    release_bounds(owner);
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
        gate.unit_class,
        placement_player(gate.player, sim_world),
        sim_world,
    )
}
pub(crate) fn mf_gate_create_ghost(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    gate_ghost(rec, &rec.o.gate.as_ref().expect("active gate placement").snapshot(), sim_world)
}
pub(crate) fn mf_form_gate_create_ghost(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    if let Some(gate) = crate::hud::main_form_fields::gate(form(rec)).map(|p| p.snapshot()) {
        gate_ghost(rec, &gate, sim_world);
    }
}
pub(crate) fn mg_time_left(unit: UnitHandle, queue: i64, sim_world: &ee_sim::World) -> i64 {
    r::read_unit_in(
        r::UnitKey::of(unit),
        |world, owner| {
            let complex = world.units().get(owner.unit.complex_unit?)?;
            Some(i64::from(ee_sim::units::goals::queue_time_left(world, complex, queue as usize)))
        },
        sim_world,
    )
    .unwrap_or_default()
}
pub(crate) fn ib_goals_empty(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    ee_sim::units::goals::queue_len(unit, 1, sim_world).unwrap_or(0) == 0
}
pub(crate) fn ib_goal_front_none(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    ee_sim::units::goals::queued_goal_in(unit, 1, sim_world).is_none()
}
/// `mTarget->mTile->GetHeight()`.
pub(crate) fn cur_t_tile_height(ctx: &CursorRead, sim_world: &ee_sim::World) -> f32 {
    use crate::gamecpp::records::{read_unit_in, UnitKey};
    ctx.owner
        .and_then(|_owner| {
            read_unit_in(
                UnitKey::of(ctx.target_unit(sim_world)),
                |world, unit| Some(world.map()?.tile_at_pos(unit.rts.tile?)?.height()),
                sim_world,
            )
        })
        .unwrap_or(0.0)
}

/// `gCommunications != NULL ? gCommunications->GetNumHumanPlayers() : 0`.
pub(crate) fn ui_humans() -> i64 {
    if crate::gamecpp::net::present() {
        comms().human_players().into()
    } else {
        0
    }
}
