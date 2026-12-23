//! Scenario editor actions. A queued game action owns a shared payload and runs it
//! after registration. Each action variant holds its own inputs and pending state.
//! - the save, test and exit actions (`EESEASaveScenario`, `EESEATestScenario`, `EESEAExitScenario`): the save
//!   screen opened (the map prepared first in the editor), the editor left to test the scenario or not;
//! - the quick save (`EESEAQuickSaveScenario`): the tab's settings stored, the editor's quick save action posted in
//!   save mode, written to disk;
//! - the tech lists' move (`EESEATechTree`): the lines `first..last` refilled in the left or right list;
//! - the rotation (`EESEARotateUnits`): the selection turned to a yaw;
//! - the trigger area's rectangle (`EESEAPaintArea`): the drag's rectangle as the editor's paint area;
//! - the blank map (`EESEACreateBlankMap`): a new world over a map of one terrain, its heights from the map tab's
//!   elevation file when one is picked (the file's heights rotated 45 degrees onto the diamond, scaled to the land
//!   height and water depth, then water, shorelines and cliffs);
//! - the random map (`EESEACreateRandomMap`): a new world from a random map generator for the players not observing;
//! - the wall and gate placements (`EESEAPlaceWall`, `EESEAPlaceGate`): queued lines and gates built for their
//!   players;
//! - the unit placement and move (`EESEAPlaceUnit`, `EESEAMoveUnit`: `editor_place.rs`);
//! - the deletion (`EESEADeleteUnit`, round 20): one unit (posted only when it exists, its player read then) or a
//!   player's selection, whole or its first unit (`editor_actions::delete_units`).
//!
//! The world, the screens and the files are the host's ([`ActionHost`]); every call is in the original's order and
//! the elevation file's floats are the original's operations (`f32`, in order; Windows' `min` and `max` macros).

use ee_base::math::types::GeTransformation;
use ee_base::math::um::lrintf;
use ee_sim::ids::{PlayerId, SavedUnitId};
use ee_sim::units::map_save::GridHeader;
use ee_sim::World;

use crate::editor::editor_actions::{area_rectangle, SeuDelete};
use crate::editor::editor_place::{PlacementHost, SepMove, SepPlace};
use crate::editor::editor_selt::Localization;

/// The elevation file picked on the map tab, read whole.
#[derive(Clone, Debug, PartialEq)]
pub struct SewElevation {
    pub width: u32,
    pub height: u32,
    /// the heights, `width * height` (row by row)
    pub data: Vec<i16>,
    pub water_cutoff: i32,
    pub water_depth: i32,
    pub land_height: i32,
    pub land_cutoff: i32,
}

/// A player as the random map sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapPlayer {
    pub observer: bool,
    pub human: bool,
    /// The first epoch of its tech tree.
    pub start_epoch: i32,
}

/// What a random map is generated for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RandomMapPlan {
    /// The slots of the players on the map.
    pub players: Vec<usize>,
    /// The local player's place among them.
    pub local: u32,
    pub style: u32,
    pub epoch: i32,
}

/// The world, the screens and the files as the actions change them.
pub trait ActionHost: PlacementHost {
    fn localize(&mut self, job: &Localization, world: &mut World);
    fn retain_save(&mut self, save: usize);
    fn release_save(&mut self, save: usize, world: &mut World);

    /// Leave the editor, to test the scenario or not.
    fn exit_editor(&mut self, test: bool, world: &mut World);
    /// Store the settings of the editor's open tab.
    fn store_tab(&mut self, world: &mut World);
    fn in_editor(&self) -> bool;
    fn prepare_save(&mut self, world: &mut World);
    fn open_save_screen(&mut self, scenario: bool);
    /// Fill the left or the right tech list with the lines `first..=last`.
    fn fill_tech_list(&mut self, left: bool, first: i32, last: i32, world: &mut World);
    fn rotate_selection(&mut self, yaw: f32, world: &mut World);
    /// `EESEADeleteUnit::Virtual4`'s deletion (`editor_actions::delete_units` over the selection's host).
    fn delete(&mut self, what: SeuDelete, world: &mut World);
    /// Highlight the rectangle left, top, right, bottom.
    fn set_paint_area(&mut self, rectangle: [i32; 4]);
    /// The player that owns the unit; none when the unit is gone.
    fn unit_player(&self, unit: SavedUnitId, world: &World) -> Option<PlayerId>;

    /// Reset the world, with a new scenario manager and environment manager.
    fn reset_world(&mut self, world: &mut World);
    fn new_map(&mut self, grid: GridHeader, terrain: i32, world: &mut World);
    /// The map tab's elevation file when one is picked and reads whole (`CreateMap`'s files).
    fn elevation(&mut self) -> Option<SewElevation>;
    fn clear_continents(&mut self, world: &mut World);
    fn build_continents(&mut self, world: &mut World);
    fn scatters_units(&self, terrain: i32) -> bool;
    /// Post a paint of the terrain, in its own colour, over a map of `size` tiles.
    fn post_ambient_paint(&mut self, terrain: i32, size: u32, world: &mut World);
    fn create_influence_table(&mut self, world: &mut World);
    fn place_camera(&mut self, at: [f32; 3], world: &mut World);
    /// Give the minimap the new map.
    fn set_minimap(&mut self, world: &mut World);
    fn redraw_minimap(&mut self, world: &mut World);
    /// Make the scene again and let the renderer go on.
    fn resume(&mut self, world: &mut World);

    fn map_size(&self, world: &World) -> u32;
    fn valid_point(&self, x: u32, y: u32, world: &World) -> bool;
    fn valid_tile(&self, x: u32, y: u32, world: &World) -> bool;
    fn height(&self, x: u32, y: u32, world: &World) -> f32;
    fn set_height(&mut self, x: u32, y: u32, z: f32, world: &mut World);
    fn compute_normal(&mut self, x: u32, y: u32, world: &mut World);
    /// Set the tile's height, with water on it or without.
    fn set_tile(&mut self, x: u32, y: u32, water: bool, z: f32, world: &mut World);
    fn compute_shorelines(&mut self, x: u32, y: u32, world: &mut World);
    fn paint_tile(&mut self, x: u32, y: u32, terrain: i32, world: &mut World);
    fn set_water_color(&mut self, x: u32, y: u32, world: &mut World);
    /// Update the cliffs of a map of `size` tiles.
    fn update_cliffs(&mut self, size: u32, world: &mut World);

    fn player_count(&self, world: &World) -> u32;
    fn player_slots(&self, world: &World) -> i32;
    fn set_player_slots(&mut self, count: u32, world: &mut World);
    fn local_player(&self, world: &World) -> i32;
    /// The width and height of a random map of this size.
    fn map_dimensions(&self, size: u32) -> (i32, i32);
    fn default_terrain(&self) -> i32;
    fn map_player(&self, slot: usize, world: &World) -> Option<MapPlayer>;
    /// Build the map; returns the camera's location.
    fn random_map(&mut self, plan: &RandomMapPlan, world: &mut World) -> [f32; 3];
    /// Load the media of the player's pending units and put them in the world.
    fn add_pending(&mut self, slot: usize, world: &mut World);

    /// Load the media of the class a technology builds.
    fn load_technology_media(&mut self, player: PlayerId, technology: i32, world: &mut World);
    fn unload_technology_media(&mut self, player: PlayerId, technology: i32, world: &mut World);
    fn plan_wall(&mut self, wall: SewWall, world: &mut World);
    fn build_gate(&mut self, gate: SewGate, world: &mut World);
    /// The unit tab places its selected class again.
    fn select_unit_type(&mut self, world: &mut World);
}

/// A queued wall line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SewWall {
    pub start: (f32, f32),
    pub end: (f32, f32),
    pub player: PlayerId,
    pub technology: i32,
}

/// A queued gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SewGate {
    pub x: i32,
    pub y: i32,
    pub player: PlayerId,
    pub technology: i32,
    pub direction: i32,
}

/// What an action does.
#[derive(Clone, Debug, PartialEq)]
pub enum SewKind {
    Save,
    Test,
    Exit,
    QuickSave {
        quick_save: usize,
    },
    TechTree {
        first: i32,
        last: i32,
        left: bool,
    },
    Rotate {
        yaw: f32,
    },
    PaintArea {
        start: (i32, i32),
        end: (i32, i32),
        rectangle: [i32; 4],
    },
    BlankMap {
        width: u32,
        height: u32,
        terrain: i32,
    },
    RandomMap {
        size: u32,
        style: u32,
    },
    PlaceWall {
        walls: Vec<SewWall>,
    },
    PlaceGate {
        gates: Vec<SewGate>,
    },
    PlaceUnit(SepPlace),
    MoveUnit(SepMove),
    DeleteUnit {
        id: SavedUnitId,
        /// Its owner, read when the action is posted.
        player: Option<PlayerId>,
    },
    /// The whole selection, or its first unit.
    DeleteSelection {
        group: bool,
    },
    PlayerCount {
        count: u32,
    },
    Text(Localization),
}

impl SewKind {
    pub(crate) fn paint_area(x: i32, y: i32) -> Self {
        Self::PaintArea { start: (x, y), end: (x, y), rectangle: [x, y, x, y] }
    }
    /// The id of no unit stands for the first selected one.
    pub(crate) fn delete_unit(id: u32) -> Self {
        if id == u32::MAX {
            return Self::DeleteSelection { group: false };
        }
        Self::DeleteUnit { id: SavedUnitId::new(id), player: None }
    }
}

/// A shared editor action. The queue and a placement gesture may both retain it.
#[derive(Clone)]
pub struct SewActionRef(std::sync::Arc<std::sync::Mutex<PostedAction>>);

// Pick-up posts work that may run after the tab has been replaced. Retain
// only its placement preview, without retaining the editor or the world.
#[derive(Default)]
struct PostedAction {
    value: Option<SewAction>,
    preview: Option<crate::gamecpp::ghost_preview::PlacementOwner>,
}

impl SewActionRef {
    pub fn from_action(action: SewAction) -> Self {
        Self(std::sync::Arc::new(std::sync::Mutex::new(PostedAction { value: Some(action), ..Default::default() })))
    }

    #[cfg(test)]
    pub fn empty_for_test() -> Self {
        Self(Default::default())
    }

    pub(crate) fn retain_placement(&self, preview: &crate::gamecpp::ghost_preview::PlacementOwner) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).preview = Some(preview.clone());
    }

    pub(crate) fn placement(&self) -> Option<crate::gamecpp::ghost_preview::PlacementOwner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).preview.clone()
    }

    /// Takes the inner `SewAction` out while running `f` so re-entrant callbacks never deadlock.
    pub fn with<R>(&self, f: impl FnOnce(&mut SewAction) -> R) -> Option<R> {
        let mut val = self.0.lock().unwrap_or_else(|e| e.into_inner()).value.take()?;
        let out = f(&mut val);
        self.0.lock().unwrap_or_else(|e| e.into_inner()).value = Some(val);
        Some(out)
    }

    /// Borrows the inner `SewAction` immutably for short non-reentrant reads.
    pub fn with_ref<R>(&self, f: impl FnOnce(&SewAction) -> R) -> Option<R> {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.value.as_ref().map(f)
    }

    /// A new map takes the place of the one the renderer draws, so the renderer must have paused before the action runs.
    pub(crate) fn makes_a_map(&self) -> bool {
        self.with_ref(|a| matches!(a.kind, SewKind::BlankMap { .. } | SewKind::RandomMap { .. })).unwrap_or(false)
    }

    /// Takes the inner `SewAction` out permanently (for explicit destructor teardown).
    pub fn take(&self) -> Option<SewAction> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).value.take()
    }
}

#[test]
fn posted_move_retains_the_section_after_pickup_returns() {
    let action = SewActionRef::from_action(SewAction { owner: 1, kind: SewKind::MoveUnit(SepMove::default()) });
    let queued = action.clone();
    let session = ee_sim::world::game_hooks::SharedWorld::default();
    action
        .with(|_| {
            action.retain_placement(&crate::gamecpp::ghost_preview::PlacementOwner::new(
                crate::sim_world::cell(),
                &session,
            ))
        })
        .unwrap();
    drop(action);
    let preview = queued.placement().unwrap();
    assert!(std::ptr::eq(preview.world, crate::sim_world::cell()));
    assert!(std::sync::Arc::ptr_eq(&preview.preview, &session.ghost_units));
    drop(session);
    let _guard = preview.world.ghost_section.lock();
}

impl core::fmt::Debug for SewActionRef {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("SewActionRef").finish_non_exhaustive()
    }
}

impl PartialEq for SewActionRef {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SewActionRef {}

/// An action: its kind and its `EESEARust` (the object posted).
#[derive(Clone, Debug, PartialEq)]
pub struct SewAction {
    pub owner: usize,
    pub kind: SewKind,
}

impl SewAction {
    /// A quick save retains its target until the matching release in `free`.
    pub fn new<H: ActionHost + ?Sized>(h: &mut H, owner: usize, kind: SewKind) -> Self {
        if let SewKind::QuickSave { quick_save } = kind {
            h.retain_save(quick_save);
        }
        Self { owner, kind }
    }

    /// After the C++ object holds the action: the kinds whose constructor posted them post now (a deletion of one
    /// unit only when the unit exists, its player read first).
    pub fn begin<H: ActionHost + ?Sized>(&mut self, h: &mut H, world: &mut World) {
        match &mut self.kind {
            SewKind::TechTree { .. }
            | SewKind::PaintArea { .. }
            | SewKind::BlankMap { .. }
            | SewKind::RandomMap { .. }
            | SewKind::DeleteSelection { .. } => {}
            SewKind::DeleteUnit { id, player } => {
                let Some(owner) = h.unit_player(*id, world) else { return };
                *player = Some(owner);
            }
            _ => return,
        }
        h.post(self.owner);
    }

    /// Quick save retains an additional reference until the action is freed.
    pub fn free<H: ActionHost + ?Sized>(&self, h: &mut H, world: &mut World) {
        if let SewKind::QuickSave { quick_save } = self.kind {
            h.release_save(quick_save, world);
        }
    }

    /// `EESEARotateUnits::Rotate`: the yaw kept and the action posted.
    pub fn rotate<H: ActionHost + ?Sized>(&mut self, h: &mut H, to: f32) {
        if let SewKind::Rotate { yaw } = &mut self.kind {
            *yaw = to;
            h.post(self.owner);
        }
    }

    /// `EESEAPaintArea::SetCorner`: when the dragged corner moved, the rectangle between it and the first corner,
    /// and the action posted.
    pub fn area_corner<H: ActionHost + ?Sized>(&mut self, h: &mut H, x: i32, y: i32) {
        if let SewKind::PaintArea { start, end, rectangle } = &mut self.kind {
            if *end == (x, y) {
                return;
            }
            *end = (x, y);
            let (l, t, r, b) = area_rectangle(start.0, start.1, x, y);
            *rectangle = [l, t, r, b];
            h.post(self.owner);
        }
    }

    /// The trigger area's rectangle (left, top, right, bottom).
    pub fn area(&self) -> [i32; 4] {
        match self.kind {
            SewKind::PaintArea { rectangle, .. } => rectangle,
            _ => [0; 4],
        }
    }

    /// `EESEAPlaceWall::Place`: the wall's media loaded, the line queued, the action posted.
    pub fn place_wall<H: ActionHost + ?Sized>(&mut self, h: &mut H, wall: SewWall, world: &mut World) {
        if let SewKind::PlaceWall { walls } = &mut self.kind {
            h.load_technology_media(wall.player, wall.technology, world);
            walls.push(wall);
            h.post(self.owner);
        }
    }

    /// `EESEAPlaceGate::Place`: when every ghost can be placed, the gate's media loaded, the gate queued and the
    /// action posted (under the ghosts' lock); whether it was.
    pub fn place_gate<H: ActionHost + ?Sized>(&mut self, h: &mut H, gate: SewGate, world: &mut World) -> bool {
        let owner = self.owner;
        let SewKind::PlaceGate { gates } = &mut self.kind else { return false };
        h.with_placement(|h| {
            let placed = (0..h.ghost_count(world)).all(|k| h.ghost(k, world).is_some_and(|ghost| ghost.can_place));
            if placed {
                h.load_technology_media(gate.player, gate.technology, world);
                gates.push(gate);
                h.post(owner);
            }
            placed
        })
    }

    /// `Virtual4`: the action run (on the UI thread, under the UI copy lock and the world's write lock).
    pub fn run<H: ActionHost + ?Sized>(&mut self, h: &mut H, world: &mut World) {
        match &mut self.kind {
            SewKind::Test => h.exit_editor(true, world),
            SewKind::Exit => h.exit_editor(false, world),
            SewKind::Save => {
                h.store_tab(world);
                let scenario = h.in_editor();
                if scenario {
                    h.prepare_save(world);
                }
                h.open_save_screen(scenario);
            }
            SewKind::QuickSave { quick_save } => {
                h.store_tab(world);
                h.post(*quick_save);
            }
            SewKind::TechTree { first, last, left } => h.fill_tech_list(*left, *first, *last, world),
            SewKind::Rotate { yaw } => h.rotate_selection(*yaw, world),
            SewKind::PaintArea { rectangle, .. } => h.set_paint_area(*rectangle),
            SewKind::BlankMap { width, height, terrain } => blank_map(h, *width, height, *terrain, world),
            SewKind::RandomMap { size, style } => random_map(h, *size, *style, world),
            SewKind::PlaceWall { walls } => {
                while let Some(wall) = walls.pop() {
                    h.plan_wall(wall, world);
                    h.unload_technology_media(wall.player, wall.technology, world);
                }
            }
            SewKind::PlaceGate { gates } => {
                while let Some(gate) = gates.pop() {
                    h.build_gate(gate, world);
                    h.unload_technology_media(gate.player, gate.technology, world);
                }
                h.select_unit_type(world);
            }
            SewKind::PlaceUnit(place) => place.run(h, world),
            SewKind::MoveUnit(moving) => moving.run(h, world),
            SewKind::DeleteUnit { id, player } => {
                if let Some(player) = *player {
                    h.delete(SeuDelete::Unit { player, id: *id }, world);
                }
            }
            SewKind::DeleteSelection { group } => h.delete(SeuDelete::Selection { group: *group }, world),
            SewKind::PlayerCount { count } => h.set_player_slots(*count, world),
            SewKind::Text(job) => h.localize(job, world),
        }
    }

    /// `EESEAPlaceUnit::Place(player)`.
    pub fn place_unit<H: ActionHost + ?Sized>(&mut self, h: &mut H, player: PlayerId, world: &mut World) -> bool {
        let owner = self.owner;
        match &mut self.kind {
            SewKind::PlaceUnit(place) => place.place(h, owner, player, world),
            _ => false,
        }
    }

    /// A unit queued as `Place` queues one, without a ghost (the original's `mUnits.push_back`; not posted).
    pub fn place_push(&mut self, entry: crate::editor::editor_place::SepPlaced) {
        if let SewKind::PlaceUnit(place) = &mut self.kind {
            place.units.push(entry);
        }
    }

    /// `EESEAMoveUnit::PickUp(id)`.
    pub fn pick_up<H: ActionHost + ?Sized>(&mut self, h: &mut H, id: SavedUnitId, world: &mut World) {
        let owner = self.owner;
        if let SewKind::MoveUnit(moving) = &mut self.kind {
            moving.pick_up(h, owner, id, world);
        }
    }

    /// `EESEAMoveUnit::PutDown`.
    pub fn put_down<H: ActionHost + ?Sized>(&mut self, h: &mut H, world: &mut World) {
        let owner = self.owner;
        if let SewKind::MoveUnit(moving) = &mut self.kind {
            moving.put_down(h, owner, world);
        }
    }

    /// `EESEAMoveUnit::Cancel`.
    pub fn cancel<H: ActionHost + ?Sized>(&mut self, h: &mut H, world: &mut World) {
        if let SewKind::MoveUnit(moving) = &mut self.kind {
            moving.cancel(h, world);
        }
    }

    /// The move's `mIsMoving`: a unit is picked up.
    pub fn moving(&self) -> bool {
        matches!(&self.kind, SewKind::MoveUnit(m) if m.moving)
    }
}

/// Windows' `max(a, b)` macro: `a > b ? a : b`.
fn max_macro(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

/// Windows' `min(a, b)` macro: `a < b ? a : b`.
fn min_macro(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}

/// `EESEACreateBlankMap::Virtual4`. The renderer is paused already ([`SewActionRef::makes_a_map`]).
fn blank_map<H: ActionHost + ?Sized>(h: &mut H, width: u32, height: &mut u32, terrain: i32, world: &mut World) {
    h.reset_world(world);
    create_map(h, width, height, terrain, world);
    h.clear_continents(world);
    let size = h.map_size(world);
    if h.scatters_units(terrain) {
        h.post_ambient_paint(terrain, size, world);
    }
    h.build_continents(world);
    h.create_influence_table(world);
    let centre = size as f32 * 0.5;
    h.place_camera([centre, centre, 0.0], world);
    h.set_minimap(world);
    h.redraw_minimap(world);
    h.resume(world);
}

/// The file's height at the map's point (x, y): the point through the transformation, rounded, clamped to the file.
fn file_point(t: &GeTransformation, x: u32, y: u32, file: &SewElevation) -> usize {
    let (px, py) = (x as f32, y as f32);
    let m = &t.m;
    let wx = py * m[0][1] + px * m[0][0] + m[0][3];
    let wy = px * m[1][0] + py * m[1][1] + m[1][3];
    // unsigned long theX = max(UMFloatToLong(x), 0); min(theX, width - 1) (unsigned)
    let fx = (lrintf(wx).max(0) as u32).min(file.width.wrapping_sub(1));
    let fy = (lrintf(wy).max(0) as u32).min(file.height.wrapping_sub(1));
    fy.wrapping_mul(file.width).wrapping_add(fx) as usize
}

/// `EESEACreateBlankMap::CreateMap`: the map of the terrain, shaped by the elevation file when one is picked (its
/// height follows the file's aspect then).
pub fn create_map<H: ActionHost + ?Sized>(h: &mut H, width: u32, height: &mut u32, terrain: i32, world: &mut World) {
    let file = h.elevation();
    if let Some(e) = &file {
        *height = width.wrapping_mul(e.height) / e.width;
    }
    let players = h.player_count(world);
    h.new_map(GridHeader { width: width as i32, height: *height as i32, players }, terrain, world);
    let Some(file) = file else { return };
    let land_scale =
        if file.land_cutoff as f32 == 0.0 { 0.0 } else { (file.land_height as f32 / file.land_cutoff as f32).abs() };
    let water_scale =
        if file.water_cutoff as f32 == 0.0 { 0.0 } else { (file.water_depth as f32 / file.water_cutoff as f32).abs() };
    let mut t = GeTransformation::IDENTITY;
    t.rotate(-core::f32::consts::FRAC_PI_4, 0.0, 0.0);
    t.scale(1.0, -((file.height as f32 - 1.0) / (*height as f32 * core::f32::consts::SQRT_2)), 1.0);
    let (cx, cy) = {
        let m = &t.m;
        let (px, py) = (0.0f32, *height as f32);
        (py * m[0][1] + px * m[0][0] + m[0][3], px * m[1][0] + py * m[1][1] + m[1][3])
    };
    // Translate(-cx, -cy, 0)
    t.m[0][3] += -cx;
    t.m[1][3] += -cy;
    t.m[2][3] += 0.0;
    t.scale((file.width as f32 - 1.0) / (width as f32 * core::f32::consts::SQRT_2), 1.0, 1.0);
    let size = h.map_size(world);
    // (float)-depth: the integer negated (no -0.0)
    let water_depth = file.water_depth.wrapping_neg() as f32;
    let land_height = file.land_height as f32;
    for x in 0..size {
        for y in 0..size {
            if !h.valid_point(x, y, world) {
                continue;
            }
            let mut z = file.data[file_point(&t, x, y, &file)] as f32;
            if z < 0.0 {
                z = max_macro(z * water_scale, water_depth);
            } else {
                z = min_macro(z * land_scale, land_height);
            }
            if z < 0.0 && z > -0.1 {
                z = 0.0;
            }
            h.set_height(x, y, z, world);
        }
    }
    for x in 0..size {
        for y in 0..size {
            if !h.valid_point(x, y, world) {
                continue;
            }
            h.compute_normal(x, y, world);
            if !h.valid_tile(x, y, world) {
                continue;
            }
            let mut least = min_macro(h.height(x, y, world), h.height(x + 1, y, world));
            least = min_macro(least, h.height(x, y + 1, world));
            least = min_macro(least, h.height(x + 1, y + 1, world));
            h.set_tile(x, y, least < 0.0, least, world);
        }
    }
    for x in 0..size {
        for y in 0..size {
            if h.valid_tile(x, y, world) {
                h.compute_shorelines(x, y, world);
            }
        }
    }
    // the neighbours in the original's order (x - 1 at 0 wraps: no point there)
    const AROUND: [(i32, i32); 8] = [(-1, 1), (0, 1), (1, 1), (-1, 0), (1, 0), (-1, -1), (0, -1), (1, -1)];
    for x in 0..size {
        for y in 0..size {
            if !h.valid_point(x, y, world) {
                continue;
            }
            let depth = h.height(x, y, world);
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !(depth < 0.0) {
                continue;
            }
            if h.valid_tile(x, y, world) {
                h.paint_tile(x, y, 0x1f, world);
            }
            let mut highest = 0.0f32;
            for (dx, dy) in AROUND {
                let (nx, ny) = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
                if h.valid_point(nx, ny, world) {
                    highest = max_macro(highest, h.height(nx, ny, world));
                }
            }
            if -depth > highest {
                h.set_water_color(x, y, world);
            }
        }
    }
    h.update_cliffs(h.map_size(world), world);
}

/// `EESEACreateRandomMap::Virtual4`: the new world's map from the generator of `style` for the players not
/// observing (the local player's index among them; the start epoch the lowest of the human players', at most 14). The
/// renderer is paused already.
fn random_map<H: ActionHost + ?Sized>(h: &mut H, size: u32, style: u32, world: &mut World) {
    let local = h.local_player(world);
    let (width, height) = h.map_dimensions(size);
    let players = h.player_count(world);
    h.reset_world(world);
    h.new_map(GridHeader { width, height, players }, h.default_terrain(), world);
    h.clear_continents(world);
    h.create_influence_table(world);
    h.set_minimap(world);
    let slots = h.player_slots(world).max(0) as usize;
    let mut plan = RandomMapPlan { players: Vec::new(), local: 0, style, epoch: 14 };
    for slot in 0..slots {
        let Some(player) = h.map_player(slot, world).filter(|player| !player.observer) else { continue };
        if slot as i32 == local {
            plan.local = plan.players.len() as u32;
        }
        plan.players.push(slot);
        if slot != 0 && player.human {
            plan.epoch = plan.epoch.min(player.start_epoch);
        }
    }
    let camera = h.random_map(&plan, world);
    h.place_camera(camera, world);
    for slot in 0..slots {
        h.add_pending(slot, world);
    }
    h.clear_continents(world);
    h.build_continents(world);
    h.redraw_minimap(world);
    h.resume(world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::editor_place::{Boarding, Ghost, MovedUnit, SepPlaced};
    use ee_sim::ids::ClassId;

    /// A recording host over a square mesh of `size` points (heights kept), with an optional elevation file. The unit
    /// 7 is player 3's; there is no other. The terrain 9 scatters units.
    struct Rec {
        log: Vec<String>,
        size: u32,
        z: Vec<f32>,
        file: Option<SewElevation>,
        ghosts_ok: bool,
        players: Vec<MapPlayer>,
    }

    impl Rec {
        fn new() -> Rec {
            Rec { log: Vec::new(), size: 4, z: vec![0.0; 16], file: None, ghosts_ok: true, players: Vec::new() }
        }
        fn note(&mut self, line: impl Into<String>) {
            self.log.push(line.into());
        }
        /// The first words of the log's lines.
        fn steps(&self) -> Vec<&str> {
            self.log.iter().map(|line| line.split(':').next().unwrap()).collect()
        }
    }

    /// The actions here place no units: only the lock, the ghosts and the posts are asked for.
    impl PlacementHost for Rec {
        fn with_placement<R: Default>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
            self.note("enter");
            let result = work(self);
            self.note("leave");
            result
        }
        fn post(&mut self, action: usize) {
            self.note(format!("post: {action}"));
        }
        fn ghost_count(&self, _: &World) -> usize {
            2
        }
        fn ghost(&self, index: usize, _: &World) -> Option<Ghost> {
            Some(Ghost { can_place: index == 0 || self.ghosts_ok, ..Ghost::default() })
        }
        fn clear_ghosts(&mut self, _: &mut World) {
            unreachable!()
        }
        fn show_ghost(&mut self, _: SavedUnitId, _: f32, _: &mut World) {
            unreachable!()
        }
        fn tile_height(&self, _: [i32; 2], _: &World) -> Option<f32> {
            unreachable!()
        }
        fn class_pitches(&self, _: ClassId, _: &World) -> bool {
            unreachable!()
        }
        fn terrain_pitch(&self, _: &GeTransformation, _: &World) -> f32 {
            unreachable!()
        }
        fn board(&mut self, _: Boarding, _: ClassId, _: &mut World) -> Option<SavedUnitId> {
            unreachable!()
        }
        fn load_class_media(&mut self, _: PlayerId, _: ClassId, _: &mut World) {
            unreachable!()
        }
        fn create(&mut self, _: SepPlaced, _: &mut World) {
            unreachable!()
        }
        fn hold_parts(&mut self, _: SavedUnitId, _: &mut World) -> Vec<SavedUnitId> {
            unreachable!()
        }
        fn release(&mut self, _: SavedUnitId, _: &mut World) {
            unreachable!()
        }
        fn lift(&mut self, _: SavedUnitId, _: &mut World) {
            unreachable!()
        }
        fn moved_unit(&self, _: SavedUnitId, _: &World) -> Option<MovedUnit> {
            unreachable!()
        }
        fn load_into(&mut self, _: SavedUnitId, _: SavedUnitId, _: &mut World) {
            unreachable!()
        }
        fn move_to(&mut self, _: SavedUnitId, _: [i32; 2], _: &mut World) {
            unreachable!()
        }
        fn set_location(&mut self, _: SavedUnitId, _: &GeTransformation, _: &mut World) {
            unreachable!()
        }
        fn align_airport(&mut self, _: SavedUnitId, _: f32, _: &mut World) -> f32 {
            unreachable!()
        }
        fn level_ground(&mut self, _: SavedUnitId, _: [i32; 2], _: f32, _: &mut World) -> f32 {
            unreachable!()
        }
        fn delete_unit(&mut self, _: SavedUnitId, _: &mut World) {
            unreachable!()
        }
    }

    impl ActionHost for Rec {
        fn localize(&mut self, job: &Localization, _: &mut World) {
            self.note(format!("{job:?}"));
        }
        fn retain_save(&mut self, save: usize) {
            self.note(format!("retain: {save}"));
        }
        fn release_save(&mut self, save: usize, _: &mut World) {
            self.note(format!("release: {save}"));
        }
        fn exit_editor(&mut self, test: bool, _: &mut World) {
            self.note(format!("exit: test {test}"));
        }
        fn store_tab(&mut self, _: &mut World) {
            self.note("store tab");
        }
        fn in_editor(&self) -> bool {
            true
        }
        fn prepare_save(&mut self, _: &mut World) {
            self.note("prepare save");
        }
        fn open_save_screen(&mut self, scenario: bool) {
            self.note(format!("save screen: scenario {scenario}"));
        }
        fn fill_tech_list(&mut self, left: bool, first: i32, last: i32, _: &mut World) {
            self.note(format!("tech list: left {left} {first}..={last}"));
        }
        fn rotate_selection(&mut self, yaw: f32, _: &mut World) {
            self.note(format!("rotate: {yaw}"));
        }
        fn delete(&mut self, what: SeuDelete, _: &mut World) {
            self.note(format!("delete: {what:?}"));
        }
        fn set_paint_area(&mut self, rectangle: [i32; 4]) {
            self.note(format!("paint area: {rectangle:?}"));
        }
        fn unit_player(&self, unit: SavedUnitId, _: &World) -> Option<PlayerId> {
            PlayerId::from_index(3).filter(|_| unit.raw() == 7)
        }

        fn reset_world(&mut self, _: &mut World) {
            self.note("reset");
        }
        fn new_map(&mut self, grid: GridHeader, terrain: i32, _: &mut World) {
            self.note(format!("map: {}x{} players {} terrain {terrain}", grid.width, grid.height, grid.players));
        }
        fn elevation(&mut self) -> Option<SewElevation> {
            self.file.clone()
        }
        fn clear_continents(&mut self, _: &mut World) {
            self.note("clear continents");
        }
        fn build_continents(&mut self, _: &mut World) {
            self.note("build continents");
        }
        fn scatters_units(&self, terrain: i32) -> bool {
            terrain == 9
        }
        fn post_ambient_paint(&mut self, terrain: i32, size: u32, _: &mut World) {
            self.note(format!("paint: terrain {terrain} size {size}"));
        }
        fn create_influence_table(&mut self, _: &mut World) {
            self.note("influence");
        }
        fn place_camera(&mut self, at: [f32; 3], _: &mut World) {
            self.note(format!("camera: {at:?}"));
        }
        fn set_minimap(&mut self, _: &mut World) {
            self.note("set minimap");
        }
        fn redraw_minimap(&mut self, _: &mut World) {
            self.note("redraw minimap");
        }
        fn resume(&mut self, _: &mut World) {
            self.note("resume");
        }

        fn map_size(&self, _: &World) -> u32 {
            self.size
        }
        fn valid_point(&self, x: u32, y: u32, _: &World) -> bool {
            x < self.size && y < self.size
        }
        fn valid_tile(&self, x: u32, y: u32, _: &World) -> bool {
            x < self.size - 1 && y < self.size - 1
        }
        fn height(&self, x: u32, y: u32, _: &World) -> f32 {
            self.z[(x * self.size + y) as usize]
        }
        fn set_height(&mut self, x: u32, y: u32, z: f32, _: &mut World) {
            self.z[(x * self.size + y) as usize] = z;
        }
        fn compute_normal(&mut self, x: u32, y: u32, _: &mut World) {
            self.note(format!("normal: {x} {y}"));
        }
        fn set_tile(&mut self, x: u32, y: u32, water: bool, z: f32, _: &mut World) {
            self.note(format!("tile: {x} {y} water {water} {z}"));
        }
        fn compute_shorelines(&mut self, x: u32, y: u32, _: &mut World) {
            self.note(format!("shorelines: {x} {y}"));
        }
        fn paint_tile(&mut self, x: u32, y: u32, terrain: i32, _: &mut World) {
            self.note(format!("paint tile: {x} {y} terrain {terrain}"));
        }
        fn set_water_color(&mut self, x: u32, y: u32, _: &mut World) {
            self.note(format!("water color: {x} {y}"));
        }
        fn update_cliffs(&mut self, size: u32, _: &mut World) {
            self.note(format!("cliffs: {size}"));
        }

        fn player_count(&self, _: &World) -> u32 {
            6
        }
        fn player_slots(&self, _: &World) -> i32 {
            self.players.len() as i32
        }
        fn set_player_slots(&mut self, count: u32, _: &mut World) {
            self.note(format!("player slots: {count}"));
        }
        fn local_player(&self, _: &World) -> i32 {
            3
        }
        fn map_dimensions(&self, _: u32) -> (i32, i32) {
            (100, 90)
        }
        fn default_terrain(&self) -> i32 {
            5
        }
        fn map_player(&self, slot: usize, _: &World) -> Option<MapPlayer> {
            self.players.get(slot).copied()
        }
        fn random_map(&mut self, plan: &RandomMapPlan, _: &mut World) -> [f32; 3] {
            self.note(format!("{plan:?}"));
            [5.0, 6.0, 0.0]
        }
        fn add_pending(&mut self, slot: usize, _: &mut World) {
            self.note(format!("add pending: {slot}"));
        }

        fn load_technology_media(&mut self, player: PlayerId, technology: i32, _: &mut World) {
            self.note(format!("load media: {} {technology}", player.index()));
        }
        fn unload_technology_media(&mut self, player: PlayerId, technology: i32, _: &mut World) {
            self.note(format!("unload media: {} {technology}", player.index()));
        }
        fn plan_wall(&mut self, wall: SewWall, _: &mut World) {
            self.note(format!("wall: {:?} to {:?} {} {}", wall.start, wall.end, wall.player.index(), wall.technology));
        }
        fn build_gate(&mut self, gate: SewGate, _: &mut World) {
            self.note(format!(
                "gate: {} {} {} {} {}",
                gate.x,
                gate.y,
                gate.player.index(),
                gate.technology,
                gate.direction
            ));
        }
        fn select_unit_type(&mut self, _: &mut World) {
            self.note("select unit type");
        }
    }

    fn make(h: &mut Rec, kind: SewKind, world: &mut World) -> SewAction {
        let mut action = SewAction::new(h, 256, kind);
        action.begin(h, world);
        action
    }

    #[test]
    fn player_count_sets_the_world_count_when_it_runs() {
        let world = &mut World::new();
        let mut h = Rec::new();
        let mut a = make(&mut h, SewKind::PlayerCount { count: 5 }, world);
        assert!(h.log.is_empty());
        a.run(&mut h, world);
        assert_eq!(h.log, ["player slots: 5"]);
    }

    #[test]
    fn delete_posts_one_unit_only_when_it_exists_with_its_player() {
        let world = &mut World::new();
        let mut h = Rec::new();
        make(&mut h, SewKind::delete_unit(7), world).run(&mut h, world);
        let unit = SeuDelete::Unit { player: PlayerId::from_index(3).unwrap(), id: SavedUnitId::new(7) };
        assert_eq!(h.log, ["post: 256".to_string(), format!("delete: {unit:?}")]);
        h.log.clear();
        let mut gone = make(&mut h, SewKind::delete_unit(8), world);
        gone.run(&mut h, world);
        assert!(h.log.is_empty());
    }

    #[test]
    fn delete_of_a_selection_posts_at_once() {
        let world = &mut World::new();
        let mut h = Rec::new();
        for kind in [SewKind::DeleteSelection { group: true }, SewKind::delete_unit(u32::MAX)] {
            make(&mut h, kind, world).run(&mut h, world);
        }
        assert_eq!(
            h.log,
            ["post: 256", "delete: Selection { group: true }", "post: 256", "delete: Selection { group: false }"]
        );
    }

    #[test]
    fn paint_area_starts_at_the_initial_corner() {
        let world = &mut World::new();
        let mut h = Rec::new();
        let mut action = make(&mut h, SewKind::paint_area(-1, 5), world);
        assert_eq!(action.area(), [-1, 5, -1, 5]);
        action.area_corner(&mut h, -1, 5);
        assert_eq!(h.log.len(), 1);
    }

    #[test]
    fn save_test_exit() {
        let world = &mut World::new();
        let mut h = Rec::new();
        for kind in [SewKind::Save, SewKind::Test, SewKind::Exit] {
            make(&mut h, kind, world).run(&mut h, world);
        }
        assert_eq!(
            h.log,
            ["store tab", "prepare save", "save screen: scenario true", "exit: test true", "exit: test false"]
        );
    }

    #[test]
    fn quick_save_references_its_object() {
        let world = &mut World::new();
        let mut h = Rec::new();
        let mut a = make(&mut h, SewKind::QuickSave { quick_save: 85 }, world);
        a.run(&mut h, world);
        a.free(&mut h, world);
        assert_eq!(h.log, ["retain: 85", "store tab", "post: 85", "release: 85"]);
    }

    #[test]
    fn text_actions_own_the_filename_and_run_only_when_dispatched() {
        let world = &mut World::new();
        for job in
            [Localization::Export(b"a.lcl".to_vec()), Localization::Import { file: b"b.lcl".to_vec(), validate: true }]
        {
            let mut h = Rec::new();
            let expected = format!("{job:?}");
            let mut action = SewAction { owner: 0x100, kind: SewKind::Text(job) };
            action.begin(&mut h, world);
            assert!(h.log.is_empty());
            action.run(&mut h, world);
            action.free(&mut h, world);
            assert_eq!(h.log, [expected]);
        }
    }

    #[test]
    fn tech_tree_posts_when_made_and_fills_the_list() {
        let world = &mut World::new();
        let mut h = Rec::new();
        make(&mut h, SewKind::TechTree { first: 3, last: 9, left: true }, world).run(&mut h, world);
        assert_eq!(h.log, ["post: 256", "tech list: left true 3..=9"]);
    }

    #[test]
    fn rotation_keeps_the_yaw() {
        let world = &mut World::new();
        let mut h = Rec::new();
        let mut a = make(&mut h, SewKind::Rotate { yaw: 0. }, world);
        assert!(h.log.is_empty());
        a.rotate(&mut h, 0.75);
        a.run(&mut h, world);
        assert_eq!(h.log, ["post: 256", "rotate: 0.75"]);
    }

    #[test]
    fn paint_area_follows_the_corner() {
        let world = &mut World::new();
        let mut h = Rec::new();
        let mut a = make(&mut h, SewKind::paint_area(5, 6), world);
        assert_eq!(a.area(), [5, 6, 5, 6]);
        a.area_corner(&mut h, 2, 9);
        assert_eq!(a.area(), [2, 6, 5, 9]);
        a.area_corner(&mut h, 2, 9); // unchanged: not posted again
        a.run(&mut h, world);
        assert_eq!(h.log, ["post: 256", "post: 256", "paint area: [2, 6, 5, 9]"]);
    }

    #[test]
    fn walls_and_gates_run_last_queued_first() {
        let player = |slot| PlayerId::new(slot).unwrap();
        let world = &mut World::new();
        let mut h = Rec::new();
        let mut w = make(&mut h, SewKind::PlaceWall { walls: Vec::new() }, world);
        w.place_wall(&mut h, SewWall { start: (1.0, 2.0), end: (3.0, 4.0), player: player(1), technology: 7 }, world);
        w.place_wall(&mut h, SewWall { start: (5.0, 6.0), end: (7.0, 8.0), player: player(2), technology: 8 }, world);
        assert_eq!(h.log, ["load media: 1 7", "post: 256", "load media: 2 8", "post: 256"]);
        h.log.clear();
        w.run(&mut h, world);
        assert_eq!(
            h.log,
            [
                "wall: (5.0, 6.0) to (7.0, 8.0) 2 8",
                "unload media: 2 8",
                "wall: (1.0, 2.0) to (3.0, 4.0) 1 7",
                "unload media: 1 7"
            ]
        );
        let mut g = make(&mut h, SewKind::PlaceGate { gates: Vec::new() }, world);
        h.ghosts_ok = false;
        h.log.clear();
        assert!(!g.place_gate(&mut h, SewGate { x: 1, y: 2, player: player(1), technology: 3, direction: 2 }, world));
        assert_eq!(h.log, ["enter", "leave"]);
        h.log.clear();
        h.ghosts_ok = true;
        assert!(g.place_gate(&mut h, SewGate { x: 4, y: 5, player: player(1), technology: 3, direction: 0 }, world));
        assert_eq!(h.log, ["enter", "load media: 1 3", "post: 256", "leave"]);
        h.log.clear();
        g.run(&mut h, world);
        assert_eq!(h.log, ["gate: 4 5 1 3 0", "unload media: 1 3", "select unit type"]);
    }

    #[test]
    fn blank_map_without_a_file_scatters_ambients_of_its_terrain() {
        let world = &mut World::new();
        let mut h = Rec::new();
        make(&mut h, SewKind::BlankMap { width: 40, height: 40, terrain: 9 }, world).run(&mut h, world);
        assert_eq!(
            h.log,
            [
                "post: 256",
                "reset",
                "map: 40x40 players 6 terrain 9",
                "clear continents",
                "paint: terrain 9 size 4",
                "build continents",
                "influence",
                "camera: [2.0, 2.0, 0.0]",
                "set minimap",
                "redraw minimap",
                "resume"
            ]
        );
        h.log.clear();
        make(&mut h, SewKind::BlankMap { width: 40, height: 40, terrain: 3 }, world).run(&mut h, world);
        assert!(!h.steps().contains(&"paint"));
    }

    #[test]
    fn blank_map_from_a_file_follows_its_aspect_and_heights() {
        let world = &mut World::new();
        let mut h = Rec::new();
        h.file = Some(SewElevation {
            width: 4,
            height: 2,
            data: vec![-200, -5, 100, 300, -1, 0, 50, 1000],
            water_cutoff: 100,
            water_depth: 4,
            land_height: 12,
            land_cutoff: 100,
        });
        let mut height = 40;
        create_map(&mut h, 8, &mut height, 3, world);
        assert_eq!(height, 4);
        assert_eq!(h.log[0], "map: 8x4 players 6 terrain 3");
        // every height is the file's scaled and clamped: water at most 4 deep, land at most 12 high, the shallowest
        // water (above -0.1) flat
        for z in &h.z {
            assert!((-4.0..=12.0).contains(z), "{z}");
            assert!(!(*z < 0.0 && *z > -0.1));
        }
        assert_eq!(h.log.last().unwrap(), "cliffs: 4");
        // each tile lies at its lowest corner, water below the sea
        for x in 0..3 {
            for y in 0..3 {
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| h.height(x + dx, y + dy, world));
                let least = corners.into_iter().fold(f32::INFINITY, f32::min);
                let line = format!("tile: {x} {y} water {} {least}", least < 0.0);
                assert!(h.log.contains(&line), "{line}");
            }
        }
        // the water tiles painted and coloured
        assert!(!h.steps().contains(&"paint tile") || h.z.iter().any(|z| *z < 0.0));
    }

    #[test]
    fn the_transformation_maps_the_diamond_onto_the_file() {
        // the original's arithmetic for a 64 x 48 file on a 40-wide map (height 30): the map's corner point (0, 30)
        // lands on the file's corner (0, 0)
        let file = SewElevation {
            width: 64,
            height: 48,
            data: vec![0; 64 * 48],
            water_cutoff: 0,
            water_depth: 0,
            land_height: 0,
            land_cutoff: 0,
        };
        let mut t = GeTransformation::IDENTITY;
        t.rotate(-core::f32::consts::FRAC_PI_4, 0.0, 0.0);
        t.scale(1.0, -((48.0f32 - 1.0) / (30.0f32 * core::f32::consts::SQRT_2)), 1.0);
        let (cx, cy) = (30.0 * t.m[0][1] + t.m[0][3], 30.0 * t.m[1][1] + t.m[1][3]);
        t.m[0][3] += -cx;
        t.m[1][3] += -cy;
        t.scale((64.0f32 - 1.0) / (40.0f32 * core::f32::consts::SQRT_2), 1.0, 1.0);
        assert_eq!(file_point(&t, 0, 30, &file), 0);
        // far points clamp to the file's last row and column
        assert!(file_point(&t, 1000, 1000, &file) < 64 * 48);
    }

    #[test]
    fn macros_keep_the_second_on_ties() {
        assert_eq!(max_macro(-0.0, 0.0).to_bits(), 0.0f32.to_bits());
        assert_eq!(min_macro(0.0, -0.0).to_bits(), (-0.0f32).to_bits());
    }

    #[test]
    fn random_map_for_the_players_not_observing() {
        let world = &mut World::new();
        let mut h = Rec::new();
        // gaia, a human at epoch 5, an observer, the local human at epoch 3, a computer at epoch 1
        h.players = [(false, false, 0), (false, true, 5), (true, true, 1), (false, true, 3), (false, false, 1)]
            .map(|(observer, human, start_epoch)| MapPlayer { observer, human, start_epoch })
            .to_vec();
        SewAction::new(&mut h, 1, SewKind::RandomMap { size: 2, style: 4 }).run(&mut h, world);
        let plan = RandomMapPlan { players: vec![0, 1, 3, 4], local: 2, style: 4, epoch: 3 };
        assert_eq!(h.log[0], "reset");
        assert_eq!(h.log[1], "map: 100x90 players 6 terrain 5");
        assert_eq!(h.log[2..5], ["clear continents", "influence", "set minimap"]);
        assert_eq!(h.log[5..7], [format!("{plan:?}"), "camera: [5.0, 6.0, 0.0]".to_string()]);
        assert_eq!(h.log[7..12], [0, 1, 2, 3, 4].map(|slot| format!("add pending: {slot}")));
        assert_eq!(h.log[12..], ["clear continents", "build continents", "redraw minimap", "resume"]);
    }
}
