//! The mods' part in the live scenario editor (docs/MODS.md "The scenario editor"): the editor's events for the
//! handlers, the rows, controls and keys that the mods declared, and what the handlers ask of the editor.
//!
//! A handler reads the editor and its world, and changes neither: what it asks for waits in a list, and the editor
//! does it at its next pass ([`run_asked`]). Nothing here runs in a game, nor in a scenario that is tested from the
//! editor.

use std::sync::Arc;

use ee_base::math::types::Ge3DPoint;
use ee_data::mod_events::{EditorAction, ScriptValue, ViewEvent};
use ee_mods::editor::{ControlName, ControlValue, Editor, EditorRequest, EditorUnit, UnitPlace};
use ee_sim::World;
use parking_lot::Mutex;

use super::presentation;
use super::running::is_edited;
use crate::commands::game_actions::{ActionKind, GaState};
use crate::editor::editor_actions::SePaintKind;
use crate::editor::editor_form_ffi as form;
use crate::editor::editor_map::MapMode;
use crate::editor::editor_mods::{self, ControlChange, ModPanel};
use crate::editor::editor_unit::ListLine;
use crate::editor::editor_whole::SewKind;
use crate::input::camera::{CameraEvent, ScrollDirection};
use crate::ui_runtime::world_form::FormKey;

/// What the handlers asked for, and the mod that holds a new map back. An editor begins and ends without either.
struct Waiting {
    asked: Vec<EditorRequest>,
    held_by: Option<usize>,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting { asked: Vec::new(), held_by: None });

/// The open editor with its world, as a handler has it.
struct Open<'a>(&'a World);

impl Editor for Open<'_> {
    fn value(&self, control: &ControlName) -> Option<ControlValue> {
        let model = form::current_model()?;
        match control {
            ControlName::Own(role) => editor_mods::own_value(&model, role),
            ControlName::Mods { of, name } => model.mods.value(*of, name),
        }
    }

    fn selection(&self) -> Option<Vec<u32>> {
        let units = 0..form::selected_unit_count();
        is_edited(self.0).then(|| units.map(form::selected_unit_id).filter(|id| *id != u32::MAX).collect())
    }

    fn unit(&self, id: u32) -> Option<EditorUnit> {
        let world = self.0;
        if !is_edited(world) {
            return None;
        }
        let unit = ee_sim::units::ffi::resolve_unit_in(world, id)?;
        let place = world.units().get(unit.unit.mComplexUnit?)?.physical_model.location;
        let class = world.class(unit.unit.mUnitClass?)?;
        Some(EditorUnit {
            x: place.m[0][3],
            y: place.m[1][3],
            facing: place.yaw(),
            unit_class: class.fields.mUnitType as i32,
            player: unit.rts.mPlayer.map_or(0, |player| player.index() as i32),
            size: class.fields.mInnerCollisionSphere,
        })
    }

    fn is_on_map(&self, x: f32, y: f32) -> bool {
        let map = crate::gamecpp::map::map_in(self.0);
        crate::gamecpp::map::map_tile(map, x.floor() as i64, y.floor() as i64, self.0) != 0
    }

    fn ask(&self, request: EditorRequest) -> bool {
        let mut waiting = WAITING.lock();
        if let EditorRequest::CreateMap { of } = request {
            if waiting.held_by != Some(of) {
                return false;
            }
            waiting.held_by = None;
        }
        if form::current_model().is_none() {
            return false;
        }
        waiting.asked.push(request);
        true
    }
}

/// Tells the handlers of an event of the editor's.
pub(crate) fn show(world: &World, event: ViewEvent, args: &[ScriptValue]) {
    if presentation::hears(event) {
        presentation::with(world, |handlers, seen| handlers.show_editor(seen, &Open(world), event, args));
    }
}

/// Asks the handlers of the editor a yes or no.
fn ask_yes(world: &World, event: ViewEvent, args: &[ScriptValue], answer: bool) -> bool {
    let asked =
        presentation::with(world, |handlers, seen| handlers.ask_editor(seen, &Open(world), event, args, answer));
    asked.unwrap_or(answer)
}

fn whole(n: impl Into<i64>) -> ScriptValue {
    ScriptValue::Whole(n.into())
}

fn number(n: f32) -> ScriptValue {
    ScriptValue::Number(n.into())
}

/// The editor is made, each tab in it: it takes the mods' rows, controls and keys.
pub(crate) fn made(world: &World) {
    *WAITING.lock() = Waiting { asked: Vec::new(), held_by: None };
    let parts = presentation::with(world, |handlers, _| {
        let parts = handlers.editor_parts();
        if parts.is_empty() {
            return None;
        }
        let (panel, left_out) = ModPanel::new(parts, |key| handlers.text(key));
        for (of, why) in left_out {
            handlers.say(of, &why);
        }
        Some(panel)
    });
    if let Some(panel) = parts.flatten() {
        form::take_mods(panel);
    }
    for event in [
        ViewEvent::EditorMapMade,
        ViewEvent::EditorElevationMade,
        ViewEvent::EditorTerrainMade,
        ViewEvent::EditorUnitsMade,
        ViewEvent::EditorGamePageMade,
        ViewEvent::EditorMade,
    ] {
        show(world, event, &[]);
    }
}

/// The editor goes, with all it holds.
pub(crate) fn closed(world: &World) {
    for event in [
        ViewEvent::EditorGamePageClosed,
        ViewEvent::EditorUnitsClosed,
        ViewEvent::EditorTerrainClosed,
        ViewEvent::EditorElevationClosed,
        ViewEvent::EditorMapClosed,
    ] {
        show(world, event, &[]);
    }
    *WAITING.lock() = Waiting { asked: Vec::new(), held_by: None };
}

/// A pass of the unit tab: whether a class, a wall or a gate is being placed.
pub(crate) fn units_update(world: &World, placing: bool) {
    show(world, ViewEvent::EditorUnitsUpdate, &[ScriptValue::YesNo(placing)]);
}

/// Whether the unit list shows the line. Its layer is the owner that the scripts get: 0 World, 1 Players.
pub(crate) fn unit_listed(world: &World, line: ListLine, listed: bool) -> bool {
    if !presentation::hears(ViewEvent::EditorUnitListed) {
        return listed;
    }
    ask_yes(world, ViewEvent::EditorUnitListed, &[whole(line.class), whole(line.palette), whole(line.layer)], listed)
}

/// Create Map is asked for: whether it is made now, or a mod after the place `after` holds it back.
pub(crate) fn creates_map(world: &World, mode: MapMode, size: usize, after: Option<usize>) -> bool {
    if !presentation::hears(ViewEvent::EditorCreateMap) {
        return true;
    }
    let kind = match mode {
        MapMode::Blank => 0,
        MapMode::Random => 1,
        MapMode::Seeded => 2,
    };
    let args = [whole(kind), whole(size as i64)];
    let held = presentation::with(world, |handlers, seen| handlers.holds_map(seen, &Open(world), &args, after));
    let held = held.flatten();
    WAITING.lock().held_by = held;
    held.is_none()
}

/// Whether the handlers hear of each unit that would be placed in this world.
pub(crate) fn asks_can_place(world: &World) -> bool {
    presentation::hears(ViewEvent::EditorCanPlace) && is_edited(world)
}

/// Whether the unit of the class goes where the pointer is.
pub(crate) fn can_place(world: &World, class: i32, player: ScriptValue, [x, y]: [i32; 2], can_place: bool) -> bool {
    ask_yes(world, ViewEvent::EditorCanPlace, &[whole(class), player, whole(x), whole(y)], can_place)
}

/// Whether the handlers hear of each tile that the brush paints in this world.
pub(crate) fn asks_paint_tile(world: &World) -> bool {
    presentation::hears(ViewEvent::EditorPaintTile) && is_edited(world)
}

const CLIFF: i32 = ee_sim::game_ids::EETerrainType::kTerrainCliff as i32;

/// Whether the brush paints the tile, or plants something on it.
pub(crate) fn paints_tile(world: &World, [x, y]: [i32; 2]) -> bool {
    let terrain = crate::gamecpp::map::terrain_in(world);
    let corner = |x: i32, y: i32| terrain.z(x as u32, y as u32);
    let corners = [corner(x, y), corner(x + 1, y), corner(x, y + 1), corner(x + 1, y + 1)];
    let (low, high) = corners.iter().fold((f32::MAX, f32::MIN), |(low, high), z| (low.min(*z), high.max(*z)));
    let map = world.map_by_handle(crate::gamecpp::map::map_in(world) as u64);
    let is_cliff = map.and_then(|map| map.tile(x.into(), y.into())).is_some_and(|tile| tile.terrain_type() == CLIFF);
    let height = terrain.mesh_z(x as f32 + 0.5, y as f32 + 0.5);
    let args = [whole(x), whole(y), number(height), number(high - low), ScriptValue::YesNo(is_cliff)];
    ask_yes(world, ViewEvent::EditorPaintTile, &args, true)
}

/// The selected units are turned by a drag of the right button that began at the point.
pub(crate) fn right_drag(world: &World, from: Ge3DPoint, facing: f32) {
    show(world, ViewEvent::EditorRightDrag, &[number(from.x), number(from.y), number(facing)]);
}

/// The kind of an action, as the scripts have it.
pub(crate) fn action_of(whole: Option<&SewKind>, paint: Option<SePaintKind>) -> EditorAction {
    match (whole, paint) {
        (_, Some(SePaintKind::Terrain { .. })) => EditorAction::PaintTerrain,
        (_, Some(SePaintKind::Elevation { .. })) => EditorAction::PaintElevation,
        (_, Some(SePaintKind::Bulldozer)) => EditorAction::PaintMountains,
        (Some(kind), None) => match kind {
            SewKind::Save => EditorAction::Save,
            SewKind::Test => EditorAction::Test,
            SewKind::Exit => EditorAction::Exit,
            SewKind::QuickSave { .. } => EditorAction::QuickSave,
            SewKind::Rotate { .. } => EditorAction::RotateUnits,
            SewKind::PaintArea { .. } => EditorAction::PaintArea,
            SewKind::BlankMap { .. } => EditorAction::CreateBlankMap,
            SewKind::RandomMap { .. } => EditorAction::CreateRandomMap,
            SewKind::PlaceWall { .. } => EditorAction::PlaceWall,
            SewKind::PlaceGate { .. } => EditorAction::PlaceGate,
            SewKind::PlaceUnit(_) => EditorAction::PlaceUnit,
            SewKind::PlaceUnitsAt { .. } => EditorAction::PlaceUnitsAt,
            SewKind::MoveUnit(_) => EditorAction::MoveUnits,
            SewKind::DeleteUnit { .. } | SewKind::DeleteSelection { .. } => EditorAction::DeleteUnits,
            SewKind::TechTree { .. } | SewKind::PlayerCount { .. } | SewKind::Text(_) => EditorAction::Other,
        },
        (None, None) => EditorAction::Other,
    }
}

/// An action is about to run -> its kind, when the handlers hear of the editor's actions; [`action_ends`] takes it.
pub(crate) fn action_begins(fields: &GaState, world: &World) -> Option<EditorAction> {
    if !presentation::hears(ViewEvent::EditorAction) || !is_edited(world) {
        return None;
    }
    let paint = fields.mPaint.as_ref().and_then(|paint| paint.with(|paint| paint.kind));
    let action = match (fields.mKind, &fields.mAction) {
        (ActionKind::EditorPaint, _) => action_of(None, paint),
        (ActionKind::EditorWhole, Some(whole)) => whole.with_ref(|action| action_of(Some(&action.kind), None))?,
        (ActionKind::Quick | ActionKind::EditorQuick, _) => EditorAction::QuickSaveLoad,
        _ => EditorAction::Other,
    };
    tell_action(world, action, false);
    Some(action)
}

pub(crate) fn action_ends(action: EditorAction, world: &World) {
    tell_action(world, action, true);
}

fn tell_action(world: &World, action: EditorAction, done: bool) {
    show(world, ViewEvent::EditorAction, &[whole(action as i64), ScriptValue::YesNo(done)]);
}

/// The user works a control of a mod's.
pub(crate) fn control_changed(editor: Option<FormKey>, at: usize, change: ControlChange) {
    form::update_model(editor, |model| {
        Arc::make_mut(&mut model.mods).change(at, change);
    });
}

/// A key that a mod gave the editor goes down, stays down or comes up.
pub(crate) fn key(world: &World, key: usize) {
    presentation::with(world, |handlers, seen| handlers.editor_key(seen, &Open(world), key));
}

/// Does what the handlers asked for: at each pass of the editor.
pub(crate) fn run_asked(world: &mut World) {
    if !presentation::is_there() {
        return;
    }
    let asked = std::mem::take(&mut WAITING.lock().asked);
    for request in asked {
        match request {
            EditorRequest::Refill => form::refill_unit_list(world),
            EditorRequest::CreateMap { of } => crate::editor::editor_map_ffi::create_after(Some(of), world),
            EditorRequest::Place(places) => place(places, world),
            EditorRequest::Scroll { x, y } => scroll(x, y, world),
        }
    }
}

/// One step of the arrow keys, right for `x` and up for `y` above 0.
fn scroll(x: i32, y: i32, world: &mut World) {
    let across = if x > 0 { ScrollDirection::Right } else { ScrollDirection::Left };
    let along = if y > 0 { ScrollDirection::Up } else { ScrollDirection::Down };
    for (direction, by) in [(along, y), (across, x)] {
        if by != 0 {
            crate::input::camera_ffi::dispatch(CameraEvent::Scroll(direction), world);
        }
    }
}

fn place(places: Vec<UnitPlace>, world: &mut World) {
    let action = crate::gamecpp::editor_actions_host::sea_new(SewKind::PlaceUnitsAt { places }, world);
    crate::commands::runtime::post(action);
    crate::gamecpp::game_actions_cpp_host::release(action, world);
}
