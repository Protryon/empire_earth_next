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
use ee_sim::game_ids::TerrainType;
use ee_sim::World;
use parking_lot::Mutex;

use super::presentation::{self, ask_yes, show};
use super::running::is_edited;
use crate::commands::game_actions::{ActionKind, GaState};
use crate::editor::editor_actions::SePaintKind;
use crate::editor::editor_form_ffi as form;
use crate::editor::editor_map::MapMode;
use crate::editor::editor_mods::{ControlChange, ModPanel};
use crate::editor::editor_open;
use crate::editor::editor_unit::ListLine;
use crate::editor::editor_whole::SewKind;
use crate::input::camera::{CameraEvent, ScrollDirection};
use crate::ui_runtime::world_form::FormKey;

/// What the handlers asked of one editor, and the mod that holds its new map back. The editor has it, and hands it to the
/// other threads with its view, since handlers run there too. The lock is held only for one entry, and nothing is
/// called under it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Requests(Arc<Mutex<Waiting>>);

#[derive(Debug, Default)]
struct Waiting {
    asked: Vec<EditorRequest>,
    held_by: Option<usize>,
}

/// The same editor's.
impl PartialEq for Requests {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Requests {
    /// Whether the editor will do it: only the mod that holds the new map back may have it made.
    fn add(&self, request: EditorRequest) -> bool {
        let mut waiting = self.0.lock();
        if let EditorRequest::CreateMap { of } = request {
            if waiting.held_by != Some(of) {
                return false;
            }
            waiting.held_by = None;
        }
        waiting.asked.push(request);
        true
    }

    fn take(&self) -> Vec<EditorRequest> {
        std::mem::take(&mut self.0.lock().asked)
    }

    fn hold_map(&self, by: Option<usize>) {
        self.0.lock().held_by = by;
    }
}

/// The open editor with its world, as a handler has it.
struct OpenEditor<'a>(&'a World);

impl Editor for OpenEditor<'_> {
    fn value(&self, control: &ControlName) -> Option<ControlValue> {
        editor_open::values()?.value(control)
    }

    fn selection(&self) -> Option<Vec<u32>> {
        is_edited(self.0).then(|| self.0.editor.selected.iter().map(|id| id.raw()).collect())
    }

    fn unit(&self, id: u32) -> Option<EditorUnit> {
        let world = self.0;
        if !is_edited(world) {
            return None;
        }
        let unit = ee_sim::units::ffi::resolve_unit_in(world, id)?;
        let place = world.units().get(unit.unit.complex_unit?)?.physical_model.location;
        let class = world.class(unit.unit.unit_class?)?;
        Some(EditorUnit {
            x: place.m[0][3],
            y: place.m[1][3],
            facing: place.yaw(),
            unit_class: class.fields.unit_type as i32,
            player: unit.rts.player.map_or(0, |player| player.index() as i32),
            size: class.fields.inner_collision_sphere,
        })
    }

    fn is_on_map(&self, x: f32, y: f32) -> bool {
        let map = crate::gamecpp::map::map_in(self.0);
        crate::gamecpp::map::map_tile(map, x.floor() as i64, y.floor() as i64, self.0).is_some()
    }

    fn ask(&self, request: EditorRequest) -> bool {
        // (the editor stays when it is left: in a game nothing would do what waits)
        is_edited(self.0) && editor_open::requests().is_some_and(|requests| requests.add(request))
    }
}

/// The editor with its world, also while it is made and while it goes.
pub(super) fn open(world: &World) -> Option<Box<dyn Editor + '_>> {
    editor_open::is_open().then(|| Box::new(OpenEditor(world)) as Box<dyn Editor>)
}

fn whole(n: impl Into<i64>) -> ScriptValue {
    ScriptValue::Whole(n.into())
}

fn number(n: f32) -> ScriptValue {
    ScriptValue::Number(n.into())
}

/// The editor is made, each tab in it: it takes the mods' rows, controls and keys.
pub(crate) fn made(world: &World) {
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
}

/// A pass of the unit tab: whether a class, a wall or a gate is being placed.
pub(crate) fn units_update(world: &World, placing: bool) {
    show(world, ViewEvent::EditorUnitsUpdate, &[ScriptValue::YesNo(placing)]);
}

/// Whether the unit list shows the line. The scripts get the palette by its place and the owner as 0 World, 1 Players.
pub(crate) fn unit_listed(world: &World, line: ListLine, listed: bool) -> bool {
    if !presentation::hears(ViewEvent::EditorUnitListed) {
        return listed;
    }
    let owner = if line.world { 0 } else { 1 };
    let args = [whole(i32::from(line.class.raw())), whole(line.palette as i32), whole(owner)];
    ask_yes(world, ViewEvent::EditorUnitListed, &args, listed)
}

/// Create Map is asked for: whether it is made now, or a mod after the place `after` holds it back.
pub(crate) fn creates_map(
    requests: &Requests,
    world: &World,
    mode: MapMode,
    size: usize,
    after: Option<usize>,
) -> bool {
    if !presentation::hears(ViewEvent::EditorCreateMap) {
        return true;
    }
    let kind = match mode {
        MapMode::Blank => 0,
        MapMode::Random => 1,
        MapMode::Seeded => 2,
    };
    let args = [whole(kind), whole(size as i64)];
    let held = presentation::with(world, |handlers, seen| handlers.holds_map(seen, &args, after));
    let held = held.flatten();
    requests.hold_map(held);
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

/// Whether the brush paints the tile, or plants something on it.
pub(crate) fn paints_tile(world: &World, [x, y]: [i32; 2]) -> bool {
    let terrain = crate::gamecpp::map::terrain_in(world);
    let corner = |x: i32, y: i32| terrain.z(x as u32, y as u32);
    let corners = [corner(x, y), corner(x + 1, y), corner(x, y + 1), corner(x + 1, y + 1)];
    let (low, high) = corners.iter().fold((f32::MAX, f32::MIN), |(low, high), z| (low.min(*z), high.max(*z)));
    let map = world.map_by_handle(crate::gamecpp::map::map_in(world));
    let is_cliff =
        map.and_then(|map| map.tile(x.into(), y.into())).is_some_and(|tile| tile.terrain_type() == TerrainType::CLIFF);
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
    let paint = fields.paint.as_ref().and_then(|paint| paint.with(|paint| paint.kind));
    let action = match (fields.kind, &fields.action) {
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

/// The user works a control of a mod's, and its handlers hear of it.
pub(crate) fn control_changed(editor: Option<FormKey>, at: usize, change: ControlChange, world: &World) {
    let mut words = None;
    form::update_model(editor, |model| words = Arc::make_mut(&mut model.mods).change(at, change));
    if let Some(words) = words {
        presentation::with(world, |handlers, seen| handlers.editor_control_did(seen, at, words));
    }
}

/// A key that a mod gave the editor goes down, stays down or comes up.
pub(crate) fn key(world: &World, key: usize) {
    presentation::with(world, |handlers, seen| handlers.editor_key(seen, key));
}

/// Does what the handlers asked for: at each pass of the editor.
pub(crate) fn run_asked(requests: &Requests, world: &mut World) {
    if !presentation::is_there() {
        return;
    }
    for request in requests.take() {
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
    crate::gamecpp::editor_actions_host::post(&action);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_mod_that_holds_the_map_has_it_made_and_only_once() {
        let (first, second) = (Requests::default(), Requests::default());
        let make = |of| EditorRequest::CreateMap { of };
        first.hold_map(Some(3));
        assert!(!first.add(make(2)) && !second.add(make(3)));
        assert!(first.add(EditorRequest::Refill) && first.add(make(3)) && !first.add(make(3)));
        // the next editor begins without them
        assert_eq!(second.take(), []);
        assert_eq!(first.take(), [EditorRequest::Refill, make(3)]);
        assert_eq!(first.take(), []);
    }
}
