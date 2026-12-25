//! Execute trigger effects in statement order. Units are identified by
//! their IDs and players by index. The active run owns temporary objects,
//! including groups, goals, calamity targets and placement results.

#![allow(clippy::unnecessary_cast, clippy::collapsible_match)]

use crate::game_ids::TerrainType;
use crate::ids::CalamityId;
use crate::ids::PlayerId;
use crate::ids::{ClassId, UnitHandle};
use crate::scenario::aivar::ai_variable;
use crate::scenario::class_attribute::modify_unit_attribute;
use crate::scenario::condition::{choose_player_recorded, shuffle};
use crate::scenario::effect_types::{Favorite, TriggerChange};
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;
use crate::scenario::kinds::{
    AiToggle, ComputerAction, EffectAction, EffectKind, GameAction, ObjectAction, PlayerAction, Stance, TriggerState,
    UnitAttribute,
};
use crate::scenario::object_effects::ObjectUse;
use crate::scenario::player::SetAttribute;
use crate::scenario::technology_effects::ComputerEffect;
use crate::tech::calamity_class::TargetKind;
use crate::tech::calamity_record::CastTarget;
use crate::unit_ids::{EEUnitActionID, EEUnitCategory};
use ee_data::known;

#[path = "offline_effect.rs"]
mod offline;
pub use offline::{apply_offline, apply_offline_with_inputs, EffectError};
#[cfg(not(test))]
pub(super) use offline::{EffectCall, TimedEffect};

fn trigger_changes(state: TriggerState) -> &'static [TriggerChange] {
    use TriggerChange::*;
    match state {
        TriggerState::On => &[ResetTimer, SetOn(true)],
        TriggerState::Off => &[SetOn(false)],
        TriggerState::Fired => &[SetFired(true)],
        TriggerState::NotFired => &[SetFired(false)],
    }
}

fn requested_attribute(e: &EeScenarioEffectFields) -> SetAttribute {
    SetAttribute {
        attribute: e.player_attribute,
        mode: e.player_attribute_mode as i32,
        amount: e.player_attribute_amount as i32,
    }
}

fn daylight_hour(e: &EeScenarioEffectFields) -> f32 {
    (e.daylight_hour.wrapping_add(18) % 24) as f32 * HOUR_FRACTION
}

/// One read of an effect target. Release the World borrow before an
/// action, then fetch the unit again if that action may have changed it.
#[derive(Default, Clone, Copy)]
pub struct EffectUnit {
    pub id: u32,
    pub(super) complex_handle: Option<UnitHandle>,
    pub(super) turns: bool,
    pub hit_points: i32,
    pub damaged: bool,
    /// The tile, `None` off the map.
    pub tile: Option<(i32, i32)>,
    pub on_tile: bool,
    pub player: Option<PlayerId>,
    pub player_index: Option<PlayerId>,
    pub unit_type: ClassId,
    /// `None`: no class
    pub category: Option<EEUnitCategory>,
    pub command: EEUnitActionID,
    pub disabled: bool,
    pub commandable: bool,
    pub deletable: bool,
    pub wall: bool,
    pub has_goal: bool,
    pub tree: bool,
    pub container: Option<u32>,
    pub container_type: ClassId,
    pub air: bool,
    pub land_building: bool,
    pub transport: bool,
    pub drop_site: bool,
    pub garrison: i32,
    pub cargo: usize,
    pub set_roles: Option<ee_data::unit_roles::Roles>,
}

impl EffectUnit {
    /// What stands for a unit that is not there: all zeros, its tile too.
    pub(super) fn missing() -> Self {
        Self { tile: Some((0, 0)), ..Self::default() }
    }
    /// The tile for what measures from it, far from everything off the map.
    pub(super) fn tile_or_far(&self) -> (i32, i32) {
        self.tile.unwrap_or([crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP; 2].into())
    }
    /// Whether it flies as an airplane does.
    pub(super) fn flies(&self) -> bool {
        self.category.is_some()
            && ee_data::unit_roles::Role::Airplane.is_of(self.set_roles, self.unit_type, self.category)
    }
    pub fn complex(&self) -> bool {
        self.complex_handle.is_some()
    }
    pub fn alive_complex(&self) -> bool {
        self.complex() && self.hit_points > 0
    }
    pub fn turns(&self) -> bool {
        self.complex() && self.turns
    }
    pub fn doing(&self, action: EEUnitActionID) -> bool {
        self.command == action
    }
    pub fn idle(&self) -> bool {
        self.doing(EEUnitActionID::kActionIdle)
    }
    pub fn is(&self, category: EEUnitCategory) -> bool {
        self.category == Some(category)
    }
}

/// Placement policy for a loaded graphic effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicKind {
    Weather,
    Pair,
    Marching,
    AreaIcon,
    Single,
}
/// Each object member is resolved after the preceding graphic has been delivered.
#[derive(Clone, Copy)]
pub enum GraphicPlacement {
    Tile(i32, i32),
    Object { object: u32, kind: GraphicKind },
}

pub(super) enum GraphicTarget {
    IconQueued,
    Point(ee_base::math::types::Ge3DPoint),
    Unit(UnitHandle),
    Between([UnitHandle; 2]),
}

impl GraphicPlacement {
    pub(super) fn next(
        self,
        records: &super::world_views::ScenarioRecords<'_>,
        index: &mut usize,
    ) -> Option<GraphicTarget> {
        use super::world_views::placement_point;
        match self {
            Self::Tile(x, y) => {
                let point = records.geography().tile(x, y).map_or_else(
                    || placement_point(x, y, 0., TerrainType::LAND),
                    |tile| placement_point(x, y, tile.height(), tile.terrain_type()),
                );
                Some(GraphicTarget::Point(point))
            }
            Self::Object { object, kind } => {
                let members = &records.current_lists().object(object as usize).expect("live object").units.items;
                while let Some(&id) = members.get(*index) {
                    *index += 1;
                    let Some((unit, complex)) = records.saved(id).graphic_source() else { continue };
                    if kind == GraphicKind::Marching || (kind == GraphicKind::Pair && complex) {
                        // Pair only adjacent live entries. The second member is also the
                        // first candidate after the callback, even if the list changed.
                        if let Some(&next) = members.get(*index) {
                            if let Some((next, _)) = records.saved(next).graphic_source() {
                                return Some(GraphicTarget::Between([unit, next]));
                            }
                        }
                    }
                    return Some(GraphicTarget::Unit(unit));
                }
                None
            }
        }
    }
}

impl GraphicKind {
    pub(super) fn from_id(effect_id: i32) -> Self {
        match effect_id {
            0x2a | 0x3d => Self::Weather,            // rain and snow
            0x21 | 0x26 | 0x16 | 0x14 => Self::Pair, // tracers, shells, winter breath and smoke
            0x2d => Self::Marching,
            kind if crate::world::graphic_effects::GraphicKind(kind).is_area_icon() => Self::AreaIcon,
            _ => Self::Single,
        }
    }
}

/// `(unsigned long)-1`.
const NONE: u32 = u32::MAX;

pub(crate) fn unit<H: EffectHost>(h: &mut H, id: i64, sim_world: &crate::World) -> EffectUnit {
    h.effect_unit(id as u32, sim_world).unwrap_or_else(EffectUnit::missing)
}

pub(crate) fn exists<H: EffectHost>(h: &mut H, id: i64, sim_world: &crate::World) -> bool {
    h.effect_unit(id as u32, sim_world).is_some()
}
pub(crate) fn alive_complex<H: EffectHost>(h: &mut H, id: i64, sim_world: &crate::World) -> bool {
    unit(h, id, sim_world).alive_complex()
}
pub(crate) fn tile<H: EffectHost>(h: &mut H, id: i64, sim_world: &crate::World) -> (i64, i64) {
    let (x, y) = unit(h, id, sim_world).tile_or_far();
    (x.into(), y.into())
}

/// The object's unit count (`units.size()`).
pub(crate) fn count<H: EffectHost>(h: &mut H, object: u32, sim_world: &mut crate::World) -> u32 {
    h.read(ScenarioRead::ObjectUnitCount(object as i32), sim_world) as u32
}

/// The object's unit `i` (`units[i]`).
pub(crate) fn unit_at<H: EffectHost>(h: &mut H, object: u32, i: u32, sim_world: &mut crate::World) -> i64 {
    h.read(ScenarioRead::ObjectUnitAt(object as i32, i as i32), sim_world)
}

/// A missing object never satisfies the check.
pub(crate) fn evaluate<H: EffectHost>(h: &mut H, object: u32, sim_world: &mut crate::World) -> bool {
    h.evaluate_object(object, sim_world).unwrap_or(false)
}

/// The chosen players of a choice that takes them (`ChoosePlayer(kind, &players, true)`).
pub(crate) fn players<H: EffectHost>(h: &mut H, kind: u32, sim_world: &mut crate::World) -> Vec<PlayerId> {
    choose_player_recorded(h, kind as i32, true, true, sim_world).1
}

#[derive(Debug, PartialEq)]
pub(super) enum Action {
    Trigger { index: u32, changes: &'static [TriggerChange] },
    Gameplay(EeScenarioEffectFields),
    Media(super::media_effects::MediaAction),
}

impl Action {
    pub(super) fn read(fields: &EeScenarioEffectFields, filename: &[u8], message: &[u8]) -> Self {
        if fields.is(EffectKind::Trigger) {
            let changes = TriggerState::from_code(fields.trigger_state).map_or(&[][..], trigger_changes);
            return Self::Trigger { index: fields.trigger, changes };
        }
        match super::media_effects::MediaAction::read(fields, filename, message) {
            Some(action) => Self::Media(action),
            None => Self::Gameplay(*fields),
        }
    }
}

/// Execute one detached action. Media reads its remaining live inputs only
/// after the corresponding callback has completed.
pub(super) fn execute<H: EffectHost>(h: &mut H, action: &Action, cinematic: bool, sim_world: &mut crate::World) {
    let e = match action {
        Action::Trigger { index, changes } => {
            if !changes.is_empty() {
                h.change_trigger(*index, changes, sim_world);
            }
            return;
        }
        Action::Media(action) => return media_effect(h, action, cinematic, sim_world),
        Action::Gameplay(fields) => fields,
    };
    if e.is(EffectKind::Player) {
        // An action without a meaning still draws the random player of its choice.
        return player_effect(h, e, PlayerAction::from_code(e.player_action), sim_world);
    }
    match e.action() {
        Some(EffectAction::Object(action)) => match action {
            ObjectAction::Create => {
                h.create_effect_units(sim_world);
            }
            ObjectAction::Freeze => freeze_units(h, e, true, sim_world),
            ObjectAction::Unfreeze => freeze_units(h, e, false, sim_world),
            ObjectAction::Kill => kill_units(h, e, true, sim_world),
            ObjectAction::Remove => kill_units(h, e, false, sim_world),
            ObjectAction::TaskObject => crate::scenario::task::task_units_to_object(h, e, sim_world),
            ObjectAction::TaskArea => crate::scenario::task::task_units_to_area(h, e, sim_world),
            ObjectAction::Stance => set_units_stance(h, e, sim_world),
            ObjectAction::Owner => set_units_owner(h, e, sim_world),
            ObjectAction::UnitAttribute | ObjectAction::ClassAttribute => change_attribute(h, e, sim_world),
            ObjectAction::ClassName => set_class_name(h, e, sim_world),
            ObjectAction::Face => face_object(h, e, sim_world),
        },
        Some(EffectAction::Game(action)) => game_effect(h, e, action, sim_world),
        Some(EffectAction::Computer(action)) => match action {
            ComputerAction::MilitaryTarget => crate::scenario::effect_ai::modify_ai_military_target(h, e),
            ComputerAction::MilitaryGroup => crate::scenario::effect_ai::create_ai_military_group(h, e),
            ComputerAction::BuildObject => crate::scenario::effect_ai::build_object(h, e),
            ComputerAction::MaintainObject => {}
            ComputerAction::Toggle => set_ai_toggle(h, e, sim_world),
            ComputerAction::Variable => set_ai_variable(h, e, sim_world),
            ComputerAction::FavoriteUnits => set_favorite_units(h, e, sim_world),
        },
        // The trigger and media effects are other kinds of `Action`; the rest does nothing.
        Some(EffectAction::Player(_) | EffectAction::Trigger(_) | EffectAction::Media(_)) | None => {}
    }
}

fn player_effect<H: EffectHost>(
    h: &mut H,
    e: &EeScenarioEffectFields,
    action: Option<PlayerAction>,
    sim_world: &mut crate::World,
) {
    use super::player_effects::RosterChange;
    let list = players(h, e.player, sim_world);
    let Some(action) = action else { return };
    match action {
        PlayerAction::AwardCivPoints => {
            return h.change_roster(&list, RosterChange::CivPoints(e.civ_points), sim_world);
        }
        PlayerAction::VisibilityOn | PlayerAction::VisibilityOff => {
            let on = action == PlayerAction::VisibilityOn;
            return h.change_roster(&list, RosterChange::Visibility(on), sim_world);
        }
        _ => {}
    }
    for &p in &list {
        let mut exists = |h: &mut H| h.read(ScenarioRead::PlayerExists(p), sim_world) != 0;
        match action {
            // Done above for all of the players at once.
            PlayerAction::AwardCivPoints | PlayerAction::VisibilityOn | PlayerAction::VisibilityOff => {}
            PlayerAction::ScriptCamera => {
                if h.current_player(sim_world) == Some(p) {
                    script_camera(h, e, sim_world);
                }
            }
            PlayerAction::Victory | PlayerAction::Defeat => {
                if p != PlayerId::GAIA && exists(h) {
                    if !h.player_observer(p, sim_world) {
                        h.player_result(p, action == PlayerAction::Victory, sim_world);
                    }
                    if h.read(ScenarioRead::PlayerComputer(p), sim_world) != 0 {
                        h.set_computer_active(p, false, sim_world);
                    }
                }
            }
            PlayerAction::Diplomacy => {
                if exists(h) {
                    let others = players(h, e.diplomacy_player, sim_world);
                    for &o in &others {
                        if o == p {
                            continue;
                        }
                        let id = h.read(ScenarioRead::PlayerId(p), sim_world);
                        let Some(id) = PlayerId::from_index(id as usize) else { continue };
                        h.set_stance([id, o], e.diplomacy as u32, sim_world);
                        if e.diplomacy != 1 {
                            h.notice_target(p, o);
                        }
                    }
                }
            }
            PlayerAction::FadeIn => {
                if Some(p) == h.current_player(sim_world) {
                    h.fade_screen(true, sim_world);
                }
            }
            PlayerAction::FadeOut => {
                if h.in_cinematic(sim_world) && Some(p) == h.current_player(sim_world) {
                    h.fade_screen(false, sim_world);
                }
            }
            PlayerAction::SetAttribute => h.set_player_attribute(p, requested_attribute(e), sim_world),
            PlayerAction::ModifyTechTree => {
                if exists(h) {
                    use super::technology_effects::TechnologyChange;
                    let change = if e.is_add_technology { TechnologyChange::Grant } else { TechnologyChange::Remove };
                    h.change_technology(p, change, sim_world);
                }
            }
            PlayerAction::MiniMapFlare => {
                if exists(h) {
                    if let Some(target) = flare_target(h, e, sim_world) {
                        h.flare(p, target, sim_world);
                    }
                }
            }
        }
    }
}

/// Area and object evaluation can re-enter. Resolve the surviving target
/// together with the first event update after those calls return.
fn flare_target<H: EffectHost>(
    h: &mut H,
    e: &EeScenarioEffectFields,
    sim_world: &mut crate::World,
) -> Option<super::media_effects::FlareTarget> {
    use super::media_effects::FlareTarget;
    if e.uses_location_area {
        let (x, y) = h.area_center(e.location_area, sim_world)?.tile;
        return (h.read(ScenarioRead::MapTileExists(x, y), sim_world) != 0).then_some(FlareTarget::Tile(x, y));
    }
    evaluate(h, e.location_object, sim_world);
    Some(FlareTarget::Object(e.location_object))
}

fn media_effect<H: EffectHost>(
    h: &mut H,
    action: &super::media_effects::MediaAction,
    cinematic: bool,
    sim_world: &mut crate::World,
) {
    use super::media_effects::{MediaAction, MessageTarget};
    match action {
        MediaAction::PlaySound(filename) => {
            h.play_sound(filename, sim_world);
        }
        MediaAction::ChangeText { section, clear } => {
            h.change_text(*section, *clear, sim_world);
        }
        MediaAction::Dialogue { recipients, message } => {
            h.expand_message(message, sim_world);
            let list = players(h, *recipients, sim_world);
            if sim_world.scenario().shares_messages() {
                if !list.is_empty() {
                    let recipients = Some(super::shared_messages::recipients(&list));
                    h.deliver_message(MessageTarget::Dialogue { cinematic, recipients }, sim_world);
                }
                return;
            }
            for &p in &list {
                if Some(p) == h.current_player(sim_world) {
                    h.deliver_message(MessageTarget::Dialogue { cinematic, recipients: None }, sim_world);
                } else {
                    h.display_empty(sim_world);
                }
            }
        }
        MediaAction::Chat { recipients, log, message } => {
            h.expand_message(message, sim_world);
            let list = players(h, *recipients, sim_world);
            for &p in &list {
                if Some(p) != h.current_player(sim_world) {
                    continue;
                }
                if *log {
                    h.deliver_message(MessageTarget::Log, sim_world);
                } else {
                    h.chat_box(sim_world);
                }
            }
        }
    }
}

/// `1.0f / 24.0f` (the original's .rdata float).
const HOUR_FRACTION: f32 = 1.0 / 24.0;

fn cinematic_speed(e: &EeScenarioEffectFields) -> f32 {
    // Round the multiplication before the addition, as the game does.
    let speed = e.daylight_hour as f32 * 0.1f32;
    speed + 0.1f32
}

fn game_effect<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, action: GameAction, sim_world: &mut crate::World) {
    match action {
        GameAction::DaylightHour => {
            h.set_time_of_day(daylight_hour(e), sim_world);
        }
        GameAction::DayNightCycle => {
            h.set_time_of_day_running(e.cycle_time > 0, sim_world);
        }
        GameAction::Calamity => calamity(h, e, sim_world),
        GameAction::GraphicEffect => graphic_effect(h, e, sim_world),
        GameAction::StartCinematic => {
            h.start_cinematic(sim_world);
            h.set_game_speed(cinematic_speed(e), sim_world);
        }
        GameAction::EndCinematic => h.end_after_dialogue(sim_world),
        GameAction::AmbientWeather => {
            h.set_ambient_weather(e.is_on, sim_world);
        }
    }
}

/// The Calamity game action: a global calamity, one at a random tile of the place area or at the place object's
/// units (location kinds), or on the place object's units or every unit in the place area (unit kinds).
fn calamity<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    use super::calamity_effects::{ImmediateCast, MemberTarget};
    let mut kind = e.placed_effect;
    if kind == 0 {
        kind = h.read(ScenarioRead::Random(1, 0x21), sim_world) as u32;
    }
    let Some(kind) = CalamityId::from_record(kind as i32) else { return };
    let Some(ty) = h.select_calamity(kind, sim_world) else { return };
    let object = e.place_object;
    let mut object_exists = |h: &mut H| h.read(ScenarioRead::ObjectExists(object as i32), sim_world) != 0;
    match ty {
        TargetKind::Global => {
            h.cast_immediate(kind, ImmediateCast::At { tile: [0, 0], destination: CastTarget::Global }, sim_world);
        }
        TargetKind::Location => {
            if e.uses_place_area {
                if let Some(AreaTarget::Tiles(mut tiles)) = h.target_area(e.place_area, None, sim_world) {
                    shuffle(h, &mut tiles, sim_world);
                    if let Some(&(x, y)) = tiles.first() {
                        h.cast_immediate(
                            kind,
                            ImmediateCast::At { tile: [x, y], destination: CastTarget::Location(x, y) },
                            sim_world,
                        );
                    }
                }
            } else if object_exists(h) && evaluate(h, object, sim_world) {
                h.cast_immediate(kind, ImmediateCast::Object { object, mode: MemberTarget::Location }, sim_world);
            }
        }
        TargetKind::Unit => {
            if object_exists(h) && !e.uses_place_area && evaluate(h, object, sim_world) {
                h.cast_immediate(kind, ImmediateCast::Object { object, mode: MemberTarget::Unit }, sim_world);
            }
            if e.uses_place_area {
                if let Some(AreaTarget::Tiles(tiles)) = h.target_area(e.place_area, None, sim_world) {
                    h.cast_immediate(kind, ImmediateCast::Area(tiles), sim_world);
                }
            }
        }
    }
}

/// The Graphic Effect game action: at a random tile of the place area (weather over all of it), or on (or between)
/// the place object's units.
fn graphic_effect<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    let Some((graphic, kind)) = h.graphic_kind(e.placed_effect) else { return };
    if e.uses_place_area {
        if let Some(AreaTarget::Tiles(mut tiles)) = h.target_area(e.place_area, None, sim_world) {
            if kind == GraphicKind::Weather {
                let tiles: Vec<_> = tiles.into_iter().map(|(x, y)| [x, y]).collect();
                h.weather(graphic, &tiles, sim_world);
            } else {
                shuffle(h, &mut tiles, sim_world);
                if let Some(&(x, y)) = tiles.first() {
                    if h.read(ScenarioRead::MapTileExists(x, y), sim_world) != 0 {
                        h.place_graphic(graphic, GraphicPlacement::Tile(x, y), sim_world);
                    }
                }
            }
        }
    } else {
        let object = e.place_object;
        if h.read(ScenarioRead::ObjectExists(object as i32), sim_world) != 0 && evaluate(h, object, sim_world) {
            h.place_graphic(graphic, GraphicPlacement::Object { object, kind }, sim_world);
        }
    }
}

/// Freeze (stopped, aircraft circle, gates close; disabled, not commandable or deletable) or Unfreeze the object's
/// living units.
fn freeze_units<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, freeze: bool, sim_world: &mut crate::World) {
    if h.prepare_object(e.object, ObjectUse::Members, sim_world).is_none() {
        return;
    }
    use super::unit_effects::MemberEffect;
    h.change_members(e.object, if freeze { MemberEffect::Freeze } else { MemberEffect::Unfreeze }, sim_world);
}

/// Kill (or Remove) the object's living units.
fn kill_units<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, kill: bool, sim_world: &mut crate::World) {
    if h.prepare_object(e.object, ObjectUse::Members, sim_world).is_none() {
        return;
    }
    h.change_members(e.object, super::unit_effects::MemberEffect::Kill(kill), sim_world);
}

/// Set Units Owner: the object's living units (farms last, the newest first) converted, each to a player picked from
/// the new-owner setting (nature never).
fn set_units_owner<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    if h.prepare_object(e.object, ObjectUse::Units, sim_world).is_none() {
        return; // (the original read through a missing object)
    }
    let n = count(h, e.object, sim_world);
    let mut units = Vec::new();
    for i in 0..n {
        let id = unit_at(h, e.object, i, sim_world);
        let target = unit(h, id, sim_world);
        if target.hit_points > 0 {
            let farm = target.unit_type == known::unit::B_FARM;
            units.push((farm, target.id, id));
        }
    }
    // EESMUnitPriorityLess: non-farms first, then the higher id first (a total order: ids are unique)
    units.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    for &(_, _, id) in &units {
        if unit(h, id, sim_world).hit_points <= 0 {
            continue;
        }
        let player = choose_player_recorded(h, e.new_owner as i32, true, false, sim_world).0;
        if let Some(player) = player.filter(|&player| player != PlayerId::GAIA) {
            h.convert_unit(id as u32, player, sim_world);
        }
    }
}

/// `0.017453292f`: a degree in radians.
const DEGREE: f32 = 0.017_453_292;

/// Face Object: the object's idle living units turned to `attribute_amount` degrees.
fn face_object<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    if h.prepare_object(e.object, ObjectUse::Units, sim_world).is_none() {
        return; // (the original read through a missing object)
    }
    h.face_members(e.object, e.attribute_amount as f32 * DEGREE, e.uses_percent, sim_world);
}

/// Whether the object selects its units beyond its class and owner (any check or a parent): then it is evaluated.
pub(super) fn selects(f: &crate::scenario::fields::EeScenarioObjectFields) -> bool {
    f.is_select_on_map
        || f.in_area_check != 0
        || f.has_attribute_check != 0
        || f.near_check != 0
        || f.selected_by_check != 0
        || f.has_state_check != 0
        || f.visible_by_check != 0
        || f.parent != 0
}

/// Class-Name: the object's living units take the new name, or with no units each owner's upgrade of a picked type.
fn set_class_name<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    let Some(f) = h.prepare_object(e.object, ObjectUse::Class, sim_world) else { return };
    use super::unit_effects::{RenameResult, RenameTarget};
    if h.rename(RenameTarget::Members(e.object), sim_world) == RenameResult::EmptySelection {
        let list = players(h, f.owner, sim_world);
        for &p in &list {
            if let Some(class) = h.pick_object_class(e.object, sim_world) {
                h.rename(RenameTarget::Class { slot: p, class }, sim_world);
            }
        }
    }
    h.refresh_panel(sim_world);
}

/// Stance: explore, stop, lock or unlock (gates), patrol the town, or a behaviour.
fn set_units_stance<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    if h.prepare_object(e.object, ObjectUse::Units, sim_world).is_none() {
        return;
    }
    use super::unit_effects::Stance as MemberStance;
    let stance = e.stance();
    match stance {
        Some(Stance::Locked | Stance::Unlocked) => {
            let lock = MemberStance::Lock(stance == Some(Stance::Locked));
            return h.set_member_stance(e.object, lock, sim_world);
        }
        Some(Stance::Behavior(index)) => {
            return h.set_member_stance(e.object, MemberStance::Behavior(index), sim_world);
        }
        Some(Stance::Explore | Stance::Idle | Stance::TownPatrol) | None => {}
    }
    for i in 0..count(h, e.object, sim_world) {
        let id = unit_at(h, e.object, i, sim_world);
        if !alive_complex(h, id, sim_world) {
            continue;
        }
        match stance {
            Some(Stance::Explore) => {
                h.explore(id as u32, sim_world);
            }
            Some(Stance::Idle) => {
                h.clear_queue(id as u32, 0, sim_world);
                let flying = unit(h, id, sim_world).flies();
                let action = if flying { EEUnitActionID::kActionCircle } else { EEUnitActionID::kActionIdle };
                h.unit_action(id as u32, action, sim_world);
            }
            Some(Stance::TownPatrol) => {
                h.patrol_town(id as u32, sim_world);
            }
            _ => {}
        }
    }
}

/// Unit-Attribute / Class-Attribute: the object's units' attribute, or a class attribute of each (type, player) the
/// object covers; without an object, the effect's own unit or the player's class upgrade.
fn change_attribute<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    use super::unit_effects::AttributeTargets;
    let change = super::effect_types::AttributeChange {
        attribute: e.attribute,
        percent: e.uses_percent,
        amount: e.attribute_amount as i32,
        mode: e.attribute_mode as i32,
    };
    let of_classes = UnitAttribute::is_of_classes(e.attribute);
    let object = if e.attribute_unit == NONE && e.attribute_unit_type == 0 {
        let purpose = if of_classes { ObjectUse::Class } else { ObjectUse::Units };
        h.prepare_object(e.object, purpose, sim_world)
    } else {
        None
    };
    match object {
        Some(f) => {
            if !of_classes {
                h.change_unit_attribute(
                    AttributeTargets::Members { object: e.object, selected: f.is_select_on_map },
                    change,
                    sim_world,
                );
                return;
            }
            let mut targets: Vec<(ClassId, Option<PlayerId>)> = Vec::new();
            if !selects(&f) {
                let list = players(h, f.owner, sim_world);
                for &p in &list {
                    let Some(class) = h.pick_object_class(e.object, sim_world) else { continue };
                    if !targets.contains(&(class, Some(p))) {
                        targets.push((class, Some(p)));
                    }
                }
            } else {
                let n = count(h, e.object, sim_world);
                for i in 0..n {
                    let id = unit_at(h, e.object, i, sim_world);
                    let u = unit(h, id, sim_world);
                    if u.hit_points <= 0 {
                        continue;
                    }
                    let target = (u.unit_type, u.player);
                    if !targets.contains(&target) {
                        targets.push(target);
                    }
                }
            }
            for &(class, p) in &targets {
                modify_unit_attribute(h, p, Some(class), change, sim_world);
            }
        }
        _ => {
            if of_classes {
                // the effect's own player (none below 0) and its upgrade of the unit type (none for type 0)
                let p = usize::try_from(e.attribute_player).ok().and_then(PlayerId::from_index);
                let class = ClassId::from_record(e.attribute_unit_type as i32)
                    .filter(|&c| p.is_some() && c != ClassId::default());
                modify_unit_attribute(h, p, class, change, sim_world);
            } else {
                let id = (e.attribute_unit != NONE).then_some(e.attribute_unit);
                h.change_unit_attribute(AttributeTargets::Single(id), change, sim_world);
            }
        }
    }
}

fn set_ai_toggle<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    let list = players(h, e.player, sim_world);
    let Some(toggle) = AiToggle::from_code(e.ai_toggle) else { return };
    h.computer_effect(&list, ComputerEffect::Toggle(toggle, e.is_on), sim_world);
}

fn set_ai_variable<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    let mut writes = Vec::new();
    let deferred = ai_variable(e, &mut writes);
    let list = players(h, e.player, sim_world);
    h.computer_effect(&list, ComputerEffect::Variables { writes: &writes, deferred }, sim_world);
}

fn set_favorite_units<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    let list = players(h, e.player, sim_world);
    let choices = [(Favorite::Air, e.object as i32), (Favorite::Land, e.int_value1), (Favorite::Sea, e.int_value2)]
        .map(|(slot, number)| (slot, ClassId::from_record(number)));
    h.computer_effect(&list, ComputerEffect::Favorites(choices), sim_world);
}

/// `0.02f`: a zoom step.
const ZOOM_STEP: f32 = 0.02;
/// No point yet (`GE3DPoint(-10000, 0, 0)`).
const NO_POINT: (f32, f32, f32) = (-10000.0, 0.0, 0.0);

/// Script-Camera: along an object's camera-object units, else from the start area or unit to the end area or unit
/// over `int_value1`, at zoom level `int_value2`.
pub fn script_camera<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    let mut exists_object = |h: &mut H, o: u32| h.read(ScenarioRead::ObjectExists(o as i32), sim_world) != 0;
    let start_object = exists_object(h, e.target_object);
    let end_object = exists_object(h, e.location_object);
    let duration = e.int_value1;
    let mut zoom = e.int_value2;
    let start_is_area = e.uses_target_area;
    let tracking = [e.is_attack, e.uses_favorites];
    h.camera_reset(sim_world);
    if !start_is_area
        && start_object
        && e.target_object != 0
        && !e.uses_location_area
        && end_object
        && e.location_object != 0
        && e.location_object == e.target_object
    {
        evaluate(h, e.location_object, sim_world);
        let n = count(h, e.location_object, sim_world);
        let units: Vec<i64> = (0..n).map(|i| unit_at(h, e.location_object, i, sim_world)).collect();
        let mut all = true;
        for &id in &units {
            if unit(h, id, sim_world).unit_type != known::unit::X_CAMERA_OBJECT {
                all = false;
            }
        }
        if all {
            let level = (zoom != 0).then(|| (zoom.wrapping_sub(1) as f32 * ZOOM_STEP - 1.0).max(0.0));
            let count = units.len();
            let keys = units
                .into_iter()
                .enumerate()
                .map(|(j, id)| {
                    let step = if count == 1 || j != 0 { duration } else { 0 };
                    (crate::ids::SavedUnitId::new(id as u32), step)
                })
                .collect();
            h.camera_path(level, keys, sim_world);
            return;
        }
    }
    let mut end_unit = None;
    let mut start_unit = None;
    let mut end = NO_POINT;
    let mut start = NO_POINT;
    let first_unit = |sim_world: &mut crate::World, h: &mut H, o: u32| -> Option<u32> {
        evaluate(h, o, sim_world);
        if count(h, o, sim_world) == 0 {
            return None;
        }
        let id = unit_at(h, o, 0, sim_world);
        (exists(h, id, sim_world) && id >= 0).then_some(id as u32)
    };
    if e.uses_location_area {
        if let Some(p) = area_point(h, e.location_area, sim_world) {
            end = p;
        }
    } else if end_object && e.location_object != 0 {
        end_unit = first_unit(sim_world, h, e.location_object);
    }
    if !start_is_area {
        if start_object && e.target_object != 0 {
            start_unit = first_unit(sim_world, h, e.target_object);
        }
    } else if let Some(p) = area_point(h, e.target_area, sim_world) {
        start = p;
    }
    let level = if zoom == 0 {
        -1.1f32
    } else {
        zoom = zoom.wrapping_sub(1);
        let level = zoom as f32 * ZOOM_STEP - 1.0;
        h.camera_mode(sim_world);
        level
    };
    for (is_start, p) in [(false, end), (true, start)] {
        h.camera_point(is_start, ee_base::math::types::Ge3DPoint { x: p.0, y: p.1, z: p.2 });
    }
    h.camera_move(end_unit, start_unit, tracking, duration, level, sim_world);
}

/// A set, on-map area's centre tile as a camera point (its middle, at the tile's height), `None` for no map tile.
/// (The original read through a missing area; none gives no point.)
fn area_point<H: EffectHost>(h: &mut H, area: u32, sim_world: &mut crate::World) -> Option<(f32, f32, f32)> {
    let center = h.area_center(area, sim_world)?;
    let (x, y) = center.tile;
    Some((x as f32 + 0.5, y as f32 + 0.5, center.height?))
}

#[cfg(test)]
#[path = "effect_tests.rs"]
mod tests;
