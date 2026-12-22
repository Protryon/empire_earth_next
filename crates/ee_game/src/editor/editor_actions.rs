//! Scenario editor gestures queue paint records on the UI thread.
//! The action drains its pending rectangles under the world writer.
//! The paint actions (group 1):
//! - the terrain paint (`EESEAPaintTerrain`): each queued area painted with the terrain and its texture (unless the
//!   terrain only scatters ambient units), its ambient units scattered at random by the terrain's chance (the random
//!   seeded from the clock, as the original's), the cliffs and the minimap updated;
//! - the elevation paint (`EESEAPaintElevation`): each area raised as the elevation tab's radio says (a plateau at
//!   the level, rough hills, or flat ground), its flat cliffs removed, the cliffs and the minimap updated; the
//!   effects told about the last area only;
//! - the bulldozer (`EESEAPaintMoutains`): every unit on each area's tiles removed (multi-part units whole, path
//!   points first);
//! - the trigger area's rectangle (`EESEAPaintArea::SetCorner`): the rectangle between the drag's two corners.
//!
//! Every host call is in the original's order; the floats are the original's operations (`f32`, in order).

use std::collections::VecDeque;

use ee_base::math::types::GeRectangle;
use ee_base::random::URandom;

use crate::editor::editor_elevation::ElevationTool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmbientUnits {
    pub chance: i32,
    pub classes: i32,
    pub only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevationChange {
    pub raise: bool,
    pub height: f32,
    pub plateau: f32,
    pub slope: f32,
    pub roughness: f32,
}

/// The height of one elevation level (0x445618, once EEUIFSEPaintElevation.cpp's `kSEPELevelHeight`).
const EE_SCREENS_SEA_LEVEL_HEIGHT: f32 = 0.204_124_14;

/// The hills' height per level and the height from which they are less rough (0x44598c, 0x445988).
const SEA_HILL_HEIGHT: f32 = 0.816_496_55;
const SEA_HILL_LIMIT: f32 = 1.632_993_1;
/// The raise's slopes and plateau (the original's constants).
const SEA_SLOPE_GENTLE: f32 = 0.408_248_29;
const SEA_SLOPE_STEEP: f32 = 1.632_993_1;

/// The world-edit host.
pub trait SeaHost {
    fn has_tile(&self, tile: [i32; 2], world: &ee_sim::World) -> bool;
    fn point_height(&mut self, point: [i32; 2], world: &mut ee_sim::World) -> Option<f32>;
    fn ambient(&mut self, terrain: i32, world: &mut ee_sim::World) -> AmbientUnits;
    fn ambient_class(&self, terrain: i32, index: i32) -> i32;
    fn seed(&self) -> u32;
    fn elevation_tool(&self) -> ElevationTool;
    fn raise(&mut self, area: SeaRect, change: ElevationChange, world: &mut ee_sim::World) -> SeaRect;
    fn stop_follow(&mut self, world: &mut ee_sim::World);
    fn paint(&mut self, area: SeaRect, terrain: i32, texture: i32, world: &mut ee_sim::World);
    fn plant(&mut self, class: i32, tile: [i32; 2], world: &mut ee_sim::World);
    fn cliffs(&mut self, area: SeaRect, world: &mut ee_sim::World);
    fn remove_flat(&mut self, area: SeaRect, world: &mut ee_sim::World);
    fn redraw(&mut self, area: SeaRect, world: &mut ee_sim::World);
    fn refresh(&mut self, world: &mut ee_sim::World);
    fn store_tile(&mut self, world: &mut ee_sim::World);
    fn elevation_changed(&mut self, area: SeaRect, world: &mut ee_sim::World);
    /// The units on the tile (x, y), each the first part of its unit and referenced, with whether it is a path
    /// point: in the tile's list order.
    fn tile_units(&mut self, x: i32, y: i32, sim_world: &mut ee_sim::World) -> Vec<(usize, bool)>;
    /// A unit removed as the bulldozer removes it (a resource emptied first, killed, taken from its player) and its
    /// reference released.
    fn remove_unit(&mut self, unit: usize, sim_world: &mut ee_sim::World);
}

/// An area in tiles (top >= bottom: the loops count y down).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeaRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Which paint an action is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SePaintKind {
    /// `EESEAPaintTerrain(terrain, texture)`.
    Terrain { terrain: i32, texture: i32 },
    /// `EESEAPaintElevation(level)`.
    Elevation { level: i8 },
    /// `EESEAPaintMoutains`.
    Bulldozer,
}

impl SeaRect {
    fn cliff_bounds(self) -> Self {
        Self {
            left: self.left.wrapping_sub(2),
            right: self.right.wrapping_add(3),
            bottom: self.bottom.wrapping_sub(2),
            top: self.top.wrapping_add(3),
        }
    }
}
/// Typed shared reference to a paint action's record (`game_actions.rs`).
#[derive(Clone)]
pub struct PaintRef(std::sync::Arc<std::sync::Mutex<Option<SePaint>>>);

impl PaintRef {
    pub fn new(kind: SePaintKind) -> Self {
        Self(std::sync::Arc::new(std::sync::Mutex::new(Some(SePaint::new(kind)))))
    }

    /// Takes the inner `SePaint` out while running `f` so re-entrant callbacks never deadlock.
    pub fn with<R>(&self, f: impl FnOnce(&mut SePaint) -> R) -> Option<R> {
        let mut val = self.0.lock().unwrap_or_else(|e| e.into_inner()).take()?;
        let out = f(&mut val);
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(val);
        Some(out)
    }

    /// Drops the inner `SePaint` explicitly.
    pub fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
}

impl core::fmt::Debug for PaintRef {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("PaintRef").field(&std::sync::Arc::as_ptr(&self.0)).finish()
    }
}

impl PartialEq for PaintRef {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for PaintRef {}

/// A paint action's record: its kind and queued areas (and the elevation's painted ones, kept as the original kept
/// them).
#[derive(Clone, Debug, PartialEq)]
pub struct SePaint {
    pub kind: SePaintKind,
    pub pending: VecDeque<SeaRect>,
    pub painted: Vec<SeaRect>,
}

impl SePaint {
    pub fn new(kind: SePaintKind) -> Self {
        SePaint { kind, pending: VecDeque::new(), painted: Vec::new() }
    }

    /// `SetArea`: queues the area when it changes anything; whether it queued.
    pub fn set_area<H: SeaHost + ?Sized>(&mut self, h: &mut H, rect: SeaRect, sim_world: &mut ee_sim::World) -> bool {
        let SeaRect { left, top, right, bottom } = rect;
        let changed = match self.kind {
            // any of its tiles on the map
            SePaintKind::Terrain { .. } => {
                let mut any = false;
                for y in (bottom..=top).rev() {
                    for x in left..=right {
                        if h.has_tile([x, y], sim_world) {
                            any = true;
                        }
                    }
                }
                any
            }
            // a point not yet at the level's height
            SePaintKind::Elevation { level } => {
                let height = elevation_height(h, level);
                let mut any = false;
                for y in (bottom..=top.wrapping_add(1)).rev() {
                    for x in left..=right.wrapping_add(1) {
                        if h.point_height([x, y], sim_world).is_some_and(|z| z != height) {
                            any = true;
                        }
                    }
                }
                any
            }
            SePaintKind::Bulldozer => true,
        };
        if changed {
            self.pending.push_back(rect);
        }
        changed
    }

    /// `Virtual4`: every queued area painted, the last queued first.
    pub fn run<H: SeaHost + ?Sized>(&mut self, h: &mut H, sim_world: &mut ee_sim::World) {
        match self.kind {
            SePaintKind::Terrain { terrain, texture } => self.run_terrain(h, terrain, texture, sim_world),
            SePaintKind::Elevation { level } => self.run_elevation(h, level, sim_world),
            SePaintKind::Bulldozer => self.run_bulldozer(h, sim_world),
        }
    }

    fn run_terrain<H: SeaHost + ?Sized>(
        &mut self,
        h: &mut H,
        terrain: i32,
        texture: i32,
        sim_world: &mut ee_sim::World,
    ) {
        let ambients_only = h.ambient(terrain, sim_world).only;
        h.stop_follow(sim_world);
        while let Some(r) = self.pending.pop_back() {
            if !ambients_only {
                h.paint(r, terrain, texture, sim_world);
            }
            plant_terrain_units(h, terrain, r, sim_world);
            h.cliffs(r.cliff_bounds(), sim_world);
            h.redraw(r, sim_world);
        }
        h.refresh(sim_world);
    }

    fn run_elevation<H: SeaHost + ?Sized>(&mut self, h: &mut H, level: i8, sim_world: &mut ee_sim::World) {
        h.stop_follow(sim_world);
        let (height, raise, slope, plateau, roughness) = match h.elevation_tool() {
            ElevationTool::Hills => {
                (f32::from(level) * EE_SCREENS_SEA_LEVEL_HEIGHT, true, SEA_SLOPE_GENTLE, 0.0f32, 1.0f32)
            }
            ElevationTool::Cliffs => {
                let height = f32::from(level) * SEA_HILL_HEIGHT;
                (height, true, SEA_SLOPE_STEEP, 0.0, if height < SEA_HILL_LIMIT { 0.4 } else { 0.26 })
            }
            ElevationTool::CliffPaths => (0.0, false, SEA_SLOPE_STEEP, SEA_SLOPE_GENTLE, 1.0),
        };
        let mut region = SeaRect::default();
        while let Some(r) = self.pending.pop_back() {
            self.painted.push(r);
            region = h.raise(r, ElevationChange { raise, height, plateau, slope, roughness }, sim_world);
            h.remove_flat(
                SeaRect { right: region.right.wrapping_add(1), top: region.top.wrapping_add(1), ..region },
                sim_world,
            );
            h.cliffs(region.cliff_bounds(), sim_world);
            h.redraw(region, sim_world);
        }
        h.store_tile(sim_world);
        h.elevation_changed(region, sim_world);
        h.refresh(sim_world);
    }

    fn run_bulldozer<H: SeaHost + ?Sized>(&mut self, h: &mut H, sim_world: &mut ee_sim::World) {
        h.stop_follow(sim_world);
        while let Some(r) = self.pending.pop_back() {
            let mut units = Vec::new();
            for y in (r.bottom..=r.top).rev() {
                for x in r.left..=r.right {
                    units.extend(h.tile_units(x, y, sim_world));
                }
            }
            remove_in_order(h, units, sim_world);
            h.redraw(r, sim_world);
        }
    }
}

/// The units removed path points first, the others after them, each group in its gathered order (the original's
/// `std::sort` with "a path point before a unit that is not": an order its ties leave to the library).
pub fn remove_in_order<H: SeaHost + ?Sized>(h: &mut H, mut units: Vec<(usize, bool)>, sim_world: &mut ee_sim::World) {
    units.sort_by_key(|&(_, path_point)| !path_point);
    for (unit, _) in units {
        h.remove_unit(unit, sim_world);
    }
}

fn elevation_height<H: SeaHost + ?Sized>(h: &H, level: i8) -> f32 {
    match h.elevation_tool() {
        ElevationTool::Hills => f32::from(level) * EE_SCREENS_SEA_LEVEL_HEIGHT,
        ElevationTool::Cliffs => f32::from(level) * SEA_HILL_HEIGHT,
        ElevationTool::CliffPaths => 0.,
    }
}

/// `PlantTerrainUnits`: the terrain's ambient units over the area's tiles, one draw (1..100 against the chance) per
/// tile on the map and one more for the class when it hits; the random seeded from the clock.
pub fn plant_terrain_units<H: SeaHost + ?Sized>(h: &mut H, terrain: i32, r: SeaRect, sim_world: &mut ee_sim::World) {
    let AmbientUnits { chance, classes, .. } = h.ambient(terrain, sim_world);
    if chance <= 0 {
        return;
    }
    let mut random = URandom { seed: h.seed() };
    for y in (r.bottom..=r.top).rev() {
        for x in r.left..=r.right {
            if !h.has_tile([x, y], sim_world) || random.generate_int(1, 100) >= chance {
                continue;
            }
            let index = random.generate_int(0, classes.wrapping_sub(1));
            let class = h.ambient_class(terrain, index);
            h.plant(class, [x, y], sim_world);
        }
    }
}

/// `EESEAPaintArea::SetCorner`'s rectangle: the drag's start and new end corners -> (left, top, right, bottom), the
/// smaller coordinate first on each axis.
pub fn area_rectangle(start_x: i32, start_y: i32, end_x: i32, end_y: i32) -> (i32, i32, i32, i32) {
    let (left, right) = if start_x > end_x { (end_x, start_x) } else { (start_x, end_x) };
    let (top, bottom) = if start_y > end_y { (end_y, start_y) } else { (start_y, end_y) };
    (left, top, right, bottom)
}

// ---- group 2: the selection's actions (the click, the lasso, the rotation, the deletion)

/// The selection host's ops (`ee_screenscpp_seu(op, unit, a, f)`; a unit is an `EEUnit*`, 0 for none).
/// -> the editor's selection count.
pub const EE_SCREENS_SEU_SELECTED_COUNT: u32 = 1;
/// -> the selection's unit a (`GetSelectedUnit`).
pub const EE_SCREENS_SEU_SELECTED: u32 = 2;
/// -> the selection's first unit (`GetFirstSelectedUnit`, 0 when none).
pub const EE_SCREENS_SEU_FIRST_SELECTED: u32 = 3;
/// `ClearSelection`.
pub const EE_SCREENS_SEU_CLEAR: u32 = 4;
/// `DeselectFirstUnit`.
pub const EE_SCREENS_SEU_DESELECT_FIRST: u32 = 5;
/// `SelectUnit(unit)`.
pub const EE_SCREENS_SEU_SELECT: u32 = 6;
/// `DeselectUnit(unit)` (the unit may be NULL, as the click's toggle passes it).
pub const EE_SCREENS_SEU_DESELECT: u32 = 7;
/// The unit tab's `UpdateSelection`.
pub const EE_SCREENS_SEU_UPDATE_SELECTION: u32 = 8;
/// -> the world's unit of id a (`gWorld.GetUnit`).
pub const EE_SCREENS_SEU_UNIT: u32 = 9;
/// -> the unit of id a of the player whose index is `unit` (`gWorld.GetPlayer(index)->GetUnit(id)`).
pub const EE_SCREENS_SEU_PLAYER_UNIT: u32 = 10;
/// -> the unit's editor selection flag.
pub const EE_SCREENS_SEU_IS_SELECTED: u32 = 11;
/// -> whether the unit has a complex unit.
pub const EE_SCREENS_SEU_HAS_COMPLEX: u32 = 12;
/// -> whether the unit's class turns (angular acceleration above 0).
pub const EE_SCREENS_SEU_TURNS: u32 = 13;
/// The complex unit turned to the yaw f (its location's orientation, pitch and roll 0).
pub const EE_SCREENS_SEU_ROTATE: u32 = 14;
/// -> whether the unit is a path point.
pub const EE_SCREENS_SEU_PATH_POINT: u32 = 15;
/// -> whether the unit is off the map (its tile -10000, -10000).
pub const EE_SCREENS_SEU_OFF_MAP: u32 = 16;
/// -> whether the unit is on a tile's list (`mTileNode`: a complex unit's).
pub const EE_SCREENS_SEU_ON_TILE: u32 = 17;
/// A simple unit removed: a resource emptied, killed, taken from its player.
pub const EE_SCREENS_SEU_REMOVE_SIMPLE: u32 = 18;
/// -> the complex unit's player (`mPlayer`, an `EEPlayer*`).
pub const EE_SCREENS_SEU_PLAYER: u32 = 19;
/// An airport building leaves its player's air traffic list (when the unit is a land building with air traffic).
pub const EE_SCREENS_SEU_LEAVE_AIR_TRAFFIC: u32 = 20;
/// -> the complex unit's cargo count.
pub const EE_SCREENS_SEU_CARGO_COUNT: u32 = 21;
/// The complex unit's cargo killed (`KillCargo`).
pub const EE_SCREENS_SEU_KILL_CARGO: u32 = 22;
/// The complex unit killed and taken from the player a (an `EEPlayer*`: the first part's).
pub const EE_SCREENS_SEU_KILL_PART: u32 = 23;
/// -> the part after the complex unit (`mNextPart`).
pub const EE_SCREENS_SEU_NEXT_PART: u32 = 24;
/// -> the transport or building carrying the unit (`mContainer`).
pub const EE_SCREENS_SEU_CONTAINER: u32 = 25;
/// -> the container's cargo a.
pub const EE_SCREENS_SEU_CARGO: u32 = 26;
/// The container's cargo a unloaded at the container's location.
pub const EE_SCREENS_SEU_UNLOAD: u32 = 27;
/// -> the message's type (`unit`: an `EEMessage*`).
pub const EE_SCREENS_SEU_MESSAGE_TYPE: u32 = 28;
/// -> the message's unit id (an `EEMAddUnitToSelectedGroup`'s or `EEMSelectUnit`'s).
pub const EE_SCREENS_SEU_MESSAGE_UNIT: u32 = 29;
/// The message's reference released.
pub const EE_SCREENS_SEU_MESSAGE_RELEASE: u32 = 30;
/// -> the lasso message's unit type (`EEMSelectUnits::mL30`).
pub const EE_SCREENS_SEU_MESSAGE_UNIT_TYPE: u32 = 31;
/// -> the unit under the mouse, referenced (`gUnitPicker.PickUnit(gMouse->mPosition, 0)`), or 0.
pub const EE_SCREENS_SEU_PICK_AT_MOUSE: u32 = 32;
/// The unit's reference released.
pub const EE_SCREENS_SEU_UNIT_RELEASE: u32 = 33;
/// -> a new `EEMAddUnitToSelectedGroup` of the unit's id (an `EEMessage*`).
pub const EE_SCREENS_SEU_NEW_TOGGLE: u32 = 34;
/// -> a new `EEMUnselectAllUnits` (an `EEMessage*`).
pub const EE_SCREENS_SEU_NEW_UNSELECT_ALL: u32 = 35;
/// Post the selection action.
pub const EE_SCREENS_SEU_POST: u32 = 37;

/// The message types the click and the lasso apply (`EEMessageID.h`).
pub const EE_SCREENS_SEU_MSG_SELECT_UNIT: usize = 0x48;
pub const EE_SCREENS_SEU_MSG_ADD_UNIT: usize = 0x49;
pub const EE_SCREENS_SEU_MSG_ALWAYS_ADD_UNIT: usize = 0x76;
pub const EE_SCREENS_SEU_MSG_UNSELECT_ALL: usize = 0x4b;
pub const EE_SCREENS_SEU_MSG_SELECT_UNITS: usize = 0x4e;
pub const EE_SCREENS_SEU_MSG_ADD_UNITS: usize = 0x4f;
pub const EE_SCREENS_SEU_MSG_ADD_REMOVE_UNITS: usize = 0x50;

/// The selection host.
pub trait SeuHost {
    fn op(&mut self, op: u32, unit: usize, a: isize, f: f32, sim_world: &mut ee_sim::World) -> usize;
    /// The ids of the units of `unit_type` picked in the screen rectangle (`gUnitPicker.PickUnitsInRectangle`; the
    /// rectangle is in screen coordinates).
    fn pick(&mut self, rectangle: GeRectangle, unit_type: i32, sim_world: &ee_sim::World) -> Vec<u32>;
}

fn seu<H: SeuHost + ?Sized>(h: &mut H, op: u32, unit: usize, sim_world: &mut ee_sim::World) -> usize {
    h.op(op, unit, 0, 0.0, sim_world)
}

/// `EESEAMouseClick::Virtual4`: the click's message applied (select only the unit, toggle it, clear, always add),
/// the unit tab refreshed, the message released (the caller forgets it).
pub fn apply_click<H: SeuHost + ?Sized>(h: &mut H, message: usize, sim_world: &mut ee_sim::World) {
    if message == 0 {
        return;
    }
    let unit_of = |h: &mut H, sim_world: &mut ee_sim::World| {
        let id = seu(h, EE_SCREENS_SEU_MESSAGE_UNIT, message, sim_world);
        h.op(EE_SCREENS_SEU_UNIT, 0, id as isize, 0.0, sim_world)
    };
    match seu(h, EE_SCREENS_SEU_MESSAGE_TYPE, message, sim_world) {
        EE_SCREENS_SEU_MSG_SELECT_UNIT => {
            seu(h, EE_SCREENS_SEU_CLEAR, 0, sim_world);
            let unit = unit_of(h, sim_world);
            if unit != 0 {
                seu(h, EE_SCREENS_SEU_SELECT, unit, sim_world);
            }
        }
        EE_SCREENS_SEU_MSG_ADD_UNIT => {
            let unit = unit_of(h, sim_world);
            if unit != 0 && seu(h, EE_SCREENS_SEU_IS_SELECTED, unit, sim_world) == 0 {
                seu(h, EE_SCREENS_SEU_SELECT, unit, sim_world);
            } else {
                seu(h, EE_SCREENS_SEU_DESELECT, unit, sim_world);
            }
        }
        EE_SCREENS_SEU_MSG_UNSELECT_ALL => {
            seu(h, EE_SCREENS_SEU_CLEAR, 0, sim_world);
        }
        EE_SCREENS_SEU_MSG_ALWAYS_ADD_UNIT => {
            let unit = unit_of(h, sim_world);
            if unit != 0 && seu(h, EE_SCREENS_SEU_IS_SELECTED, unit, sim_world) == 0 {
                seu(h, EE_SCREENS_SEU_SELECT, unit, sim_world);
            }
        }
        _ => {}
    }
    seu(h, EE_SCREENS_SEU_UPDATE_SELECTION, 0, sim_world);
    seu(h, EE_SCREENS_SEU_MESSAGE_RELEASE, message, sim_world);
}

/// `EESEAMouseClick::Execute` (not while rotating): a selected unit under the mouse is toggled off (the toggle
/// message), empty ground clears the selection (the unselect-all message), an unselected unit does nothing; the
/// return the message to the owner for posting after releasing the picked unit.
pub fn click_execute<H: SeuHost + ?Sized>(h: &mut H, rotating: bool, sim_world: &mut ee_sim::World) -> usize {
    if rotating {
        return 0;
    }
    let unit = seu(h, EE_SCREENS_SEU_PICK_AT_MOUSE, 0, sim_world);
    let mut message = 0;
    if unit != 0 {
        if seu(h, EE_SCREENS_SEU_HAS_COMPLEX, unit, sim_world) != 0
            && seu(h, EE_SCREENS_SEU_IS_SELECTED, unit, sim_world) != 0
        {
            message = seu(h, EE_SCREENS_SEU_NEW_TOGGLE, unit, sim_world);
        }
        seu(h, EE_SCREENS_SEU_UNIT_RELEASE, unit, sim_world);
    } else {
        message = seu(h, EE_SCREENS_SEU_NEW_UNSELECT_ALL, 0, sim_world);
    }
    message
}

/// `EESEALasso::SelectInRectangle`: the selected units in the rectangle deselected, the action (`action`: its
/// `EEAction*`) posted (the original's second argument is unused).
pub fn lasso_in_rectangle<H: SeuHost + ?Sized>(
    h: &mut H,
    action: usize,
    rectangle: GeRectangle,
    sim_world: &mut ee_sim::World,
) {
    lasso_select(h, rectangle, 0, true, true, sim_world);
    seu(h, EE_SCREENS_SEU_POST, action, sim_world);
}

/// `EESEALasso::SelectUnits`: the units of the type picked in the rectangle selected when not yet (unless only
/// deselecting), else deselected when asked.
pub fn lasso_select<H: SeuHost + ?Sized>(
    h: &mut H,
    rectangle: GeRectangle,
    unit_type: i32,
    deselect: bool,
    deselect_only: bool,
    sim_world: &mut ee_sim::World,
) {
    for id in h.pick(rectangle, unit_type, sim_world) {
        let unit = h.op(EE_SCREENS_SEU_UNIT, 0, id as isize, 0.0, sim_world);
        if unit == 0 {
            continue;
        }
        if seu(h, EE_SCREENS_SEU_IS_SELECTED, unit, sim_world) == 0 && !deselect_only {
            seu(h, EE_SCREENS_SEU_SELECT, unit, sim_world);
        } else if deselect {
            seu(h, EE_SCREENS_SEU_DESELECT, unit, sim_world);
        }
    }
}

/// `EESEALasso::Virtual4`: the lasso's message applied (replace the selection, add, or toggle the units in its
/// rectangle; `rectangle` is the message's), the unit tab refreshed, the message released.
pub fn apply_lasso<H: SeuHost + ?Sized>(
    h: &mut H,
    message: usize,
    rectangle: GeRectangle,
    sim_world: &mut ee_sim::World,
) {
    if message == 0 {
        return;
    }
    let unit_type = seu(h, EE_SCREENS_SEU_MESSAGE_UNIT_TYPE, message, sim_world) as i32;
    match seu(h, EE_SCREENS_SEU_MESSAGE_TYPE, message, sim_world) {
        EE_SCREENS_SEU_MSG_SELECT_UNITS => {
            seu(h, EE_SCREENS_SEU_CLEAR, 0, sim_world);
            lasso_select(h, rectangle, unit_type, false, false, sim_world);
        }
        EE_SCREENS_SEU_MSG_ADD_UNITS => lasso_select(h, rectangle, unit_type, false, false, sim_world),
        EE_SCREENS_SEU_MSG_ADD_REMOVE_UNITS => lasso_select(h, rectangle, unit_type, true, false, sim_world),
        _ => {}
    }
    seu(h, EE_SCREENS_SEU_UPDATE_SELECTION, 0, sim_world);
    seu(h, EE_SCREENS_SEU_MESSAGE_RELEASE, message, sim_world);
}

/// `EESEARotateUnits::Virtual4`: every selected unit that can turn turned to the yaw.
pub fn rotate_selection<H: SeuHost + ?Sized>(h: &mut H, yaw: f32, sim_world: &mut ee_sim::World) {
    let count = seu(h, EE_SCREENS_SEU_SELECTED_COUNT, 0, sim_world);
    for k in 0..count {
        let unit = h.op(EE_SCREENS_SEU_SELECTED, 0, k as isize, 0.0, sim_world);
        if seu(h, EE_SCREENS_SEU_HAS_COMPLEX, unit, sim_world) == 0
            || seu(h, EE_SCREENS_SEU_TURNS, unit, sim_world) == 0
        {
            continue;
        }
        h.op(EE_SCREENS_SEU_ROTATE, unit, 0, yaw, sim_world);
    }
}

/// What a delete action removes: one unit of a player (`EESEADeleteUnit(id)`) or the selection, whole or its first
/// unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeuDelete {
    Unit { player: i32, id: u32 },
    Selection { group: bool },
}

/// `EESEADeleteUnit::Virtual4`: the units gathered (the one unit, deselected; or the selection, cleared, or its
/// first unit, deselected), path points first; off-map units skipped, units on a tile removed part by part
/// (`DeleteComplexUnit`), the others emptied of resources and killed; the unit tab refreshed when a selected
/// transport changed.
pub fn delete_units<H: SeuHost + ?Sized>(h: &mut H, what: SeuDelete, sim_world: &mut ee_sim::World) {
    let mut update = false;
    let count = seu(h, EE_SCREENS_SEU_SELECTED_COUNT, 0, sim_world);
    let mut units = Vec::new();
    match what {
        SeuDelete::Unit { player, id } => {
            let unit = h.op(EE_SCREENS_SEU_PLAYER_UNIT, player as usize, id as isize, 0.0, sim_world);
            units.push(unit);
            if seu(h, EE_SCREENS_SEU_IS_SELECTED, unit, sim_world) != 0 {
                seu(h, EE_SCREENS_SEU_DESELECT, unit, sim_world);
            }
        }
        SeuDelete::Selection { group: true } if count > 0 => {
            for k in 0..count {
                let unit = h.op(EE_SCREENS_SEU_SELECTED, 0, k as isize, 0.0, sim_world);
                if unit != 0 {
                    units.push(unit);
                }
            }
            seu(h, EE_SCREENS_SEU_CLEAR, 0, sim_world);
        }
        SeuDelete::Selection { group: false } if count > 0 => {
            let unit = seu(h, EE_SCREENS_SEU_FIRST_SELECTED, 0, sim_world);
            if unit != 0 {
                units.push(unit);
            }
            seu(h, EE_SCREENS_SEU_DESELECT_FIRST, 0, sim_world);
        }
        SeuDelete::Selection { .. } => {}
    }
    // path points first (the original's std::sort with that order; ties in their gathered order)
    let mut keyed: Vec<(usize, bool)> =
        units.into_iter().map(|u| (u, seu(h, EE_SCREENS_SEU_PATH_POINT, u, sim_world) != 0)).collect();
    keyed.sort_by_key(|&(_, path_point)| !path_point);
    for (unit, _) in keyed {
        if seu(h, EE_SCREENS_SEU_OFF_MAP, unit, sim_world) != 0 {
            continue;
        }
        if seu(h, EE_SCREENS_SEU_ON_TILE, unit, sim_world) != 0 {
            delete_complex_unit(h, unit, &mut update, sim_world);
        } else {
            seu(h, EE_SCREENS_SEU_REMOVE_SIMPLE, unit, sim_world);
        }
    }
    if update {
        seu(h, EE_SCREENS_SEU_UPDATE_SELECTION, 0, sim_world);
    }
}

/// `DeleteComplexUnit`: an airport leaves the air traffic, then each part (the first part's player for all): its
/// cargo killed, out of its container, killed.
fn delete_complex_unit<H: SeuHost + ?Sized>(h: &mut H, first: usize, update: &mut bool, sim_world: &mut ee_sim::World) {
    let player = seu(h, EE_SCREENS_SEU_PLAYER, first, sim_world);
    seu(h, EE_SCREENS_SEU_LEAVE_AIR_TRAFFIC, first, sim_world);
    let mut unit = first;
    while unit != 0 {
        if seu(h, EE_SCREENS_SEU_CARGO_COUNT, unit, sim_world) > 0 {
            seu(h, EE_SCREENS_SEU_KILL_CARGO, unit, sim_world);
            if seu(h, EE_SCREENS_SEU_IS_SELECTED, unit, sim_world) != 0 {
                *update = true;
            }
        }
        remove_from_container(h, unit, update, sim_world);
        h.op(EE_SCREENS_SEU_KILL_PART, unit, player as isize, 0.0, sim_world);
        unit = seu(h, EE_SCREENS_SEU_NEXT_PART, unit, sim_world);
    }
}

/// `RemoveFromContainer`: the unit unloaded from the transport carrying it (the cargo count read again each turn).
fn remove_from_container<H: SeuHost + ?Sized>(
    h: &mut H,
    unit: usize,
    update: &mut bool,
    sim_world: &mut ee_sim::World,
) {
    let container = seu(h, EE_SCREENS_SEU_CONTAINER, unit, sim_world);
    if container == 0 {
        return;
    }
    let mut k = 0;
    while k < seu(h, EE_SCREENS_SEU_CARGO_COUNT, container, sim_world) {
        if h.op(EE_SCREENS_SEU_CARGO, container, k as isize, 0.0, sim_world) == unit {
            h.op(EE_SCREENS_SEU_UNLOAD, container, k as isize, 0.0, sim_world);
            if seu(h, EE_SCREENS_SEU_IS_SELECTED, container, sim_world) != 0 {
                *update = true;
            }
        }
        k += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recording host over a small diamond map: tiles where |x - y| < 4 and 4 <= x + y <= 20, points one more.
    #[derive(Default)]
    struct Rec {
        log: Vec<String>,
        mode: i32,
        heights: std::collections::HashMap<(i32, i32), f32>,
        units: std::collections::HashMap<(i32, i32), Vec<(usize, bool)>>,
        chance: i32,
        ambients_only: bool,
        time: i32,
    }

    fn on_map(x: i32, y: i32) -> bool {
        (x - y).abs() < 4 && (4..=20).contains(&(x + y))
    }

    impl SeaHost for Rec {
        fn has_tile(&self, [x, y]: [i32; 2], _: &ee_sim::World) -> bool {
            on_map(x, y)
        }
        fn point_height(&mut self, [x, y]: [i32; 2], _: &mut ee_sim::World) -> Option<f32> {
            (x >= 0 && y >= 0 && on_map(x, y)).then(|| *self.heights.get(&(x, y)).unwrap_or(&0.))
        }
        fn ambient(&mut self, _: i32, _: &mut ee_sim::World) -> AmbientUnits {
            AmbientUnits { chance: self.chance, only: self.ambients_only, classes: 3 }
        }
        fn ambient_class(&self, _: i32, index: i32) -> i32 {
            100 + index
        }
        fn seed(&self) -> u32 {
            self.time as u32
        }
        fn elevation_tool(&self) -> ElevationTool {
            ElevationTool::ALL[self.mode as usize]
        }
        fn raise(&mut self, r: SeaRect, c: ElevationChange, _: &mut ee_sim::World) -> SeaRect {
            self.log.push(format!(
                "raise {:?} {:?}",
                [r.left, r.right, r.top, r.bottom, i32::from(c.raise)],
                [c.height, c.plateau, c.slope, c.roughness]
            ));
            SeaRect { left: r.left - 1, ..r }
        }
        fn stop_follow(&mut self, _: &mut ee_sim::World) {
            self.log.push("stop".into());
        }
        fn paint(&mut self, r: SeaRect, t: i32, x: i32, _: &mut ee_sim::World) {
            self.log.push(format!("paint {:?}", [r.left, r.right, r.top, r.bottom, t, x]));
        }
        fn plant(&mut self, class: i32, [x, y]: [i32; 2], _: &mut ee_sim::World) {
            self.log.push(format!("plant {:?}", [class, x, y]));
        }
        fn cliffs(&mut self, r: SeaRect, _: &mut ee_sim::World) {
            self.log.push(format!("cliffs {:?}", [r.left, r.right, r.bottom, r.top]));
        }
        fn remove_flat(&mut self, r: SeaRect, _: &mut ee_sim::World) {
            self.log.push(format!("flat {:?}", [r.left, r.right, r.bottom, r.top]));
        }
        fn redraw(&mut self, r: SeaRect, _: &mut ee_sim::World) {
            self.log.push(format!("redraw {:?}", [r.left, r.right, r.top, r.bottom]));
        }
        fn refresh(&mut self, _: &mut ee_sim::World) {
            self.log.push("refresh".into());
        }
        fn store_tile(&mut self, _: &mut ee_sim::World) {
            self.log.push("store".into());
        }
        fn elevation_changed(&mut self, r: SeaRect, _: &mut ee_sim::World) {
            self.log.push(format!("changed {:?}", [r.left, r.top, r.right, r.bottom]));
        }
        fn tile_units(&mut self, x: i32, y: i32, _sim_world: &mut ee_sim::World) -> Vec<(usize, bool)> {
            self.units.get(&(x, y)).cloned().unwrap_or_default()
        }
        fn remove_unit(&mut self, unit: usize, _sim_world: &mut ee_sim::World) {
            self.log.push(format!("remove {unit}"));
        }
    }

    #[test]
    fn terrain_queues_only_areas_on_the_map() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Rec::default();
        let mut p = SePaint::new(SePaintKind::Terrain { terrain: 3, texture: 7 });
        assert!(!p.set_area(&mut h, SeaRect { left: 30, top: 2, right: 32, bottom: 0 }, sim_world));
        assert!(p.set_area(&mut h, SeaRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
        assert_eq!(p.pending.len(), 1);
    }

    #[test]
    fn terrain_paints_last_area_first_then_refreshes() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Rec::default();
        let mut p = SePaint::new(SePaintKind::Terrain { terrain: 3, texture: 7 });
        p.set_area(&mut h, SeaRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world);
        p.set_area(&mut h, SeaRect { left: 8, top: 9, right: 9, bottom: 8 }, sim_world);
        p.run(&mut h, sim_world);
        assert_eq!(
            h.log,
            [
                "stop",
                "paint [8, 9, 9, 8, 3, 7]",
                "cliffs [6, 12, 6, 12]",
                "redraw [8, 9, 9, 8]",
                "paint [5, 6, 6, 5, 3, 7]",
                "cliffs [3, 9, 3, 9]",
                "redraw [5, 6, 6, 5]",
                "refresh",
            ]
        );
        assert!(p.pending.is_empty());
    }

    #[test]
    fn ambients_only_plants_without_painting_and_draws_per_tile() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Rec { chance: 100, ambients_only: true, time: 5000, ..Rec::default() };
        let mut p = SePaint::new(SePaintKind::Terrain { terrain: 41, texture: 2 });
        p.set_area(&mut h, SeaRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world);
        p.run(&mut h, sim_world);
        // no paint; four tiles on the map, every draw under 100 hits: one plant each, in y-down, x-up order
        let plants: Vec<&String> = h.log.iter().filter(|l| l.starts_with("plant")).collect();
        assert_eq!(plants.len(), 4);
        assert!(!h.log.iter().any(|l| l.starts_with("paint ")));
        let mut r = URandom { seed: 5000 };
        let mut want = Vec::new();
        for (x, y) in [(5, 6), (6, 6), (5, 5), (6, 5)] {
            assert!(r.generate_int(1, 100) < 100);
            want.push(format!("plant [{}, {x}, {y}]", 100 + r.generate_int(0, 2)));
        }
        assert_eq!(plants, want.iter().collect::<Vec<_>>());
    }

    #[test]
    fn no_chance_no_draw() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Rec { chance: 0, ..Rec::default() };
        plant_terrain_units(&mut h, 3, SeaRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world);
        assert!(h.log.is_empty());
    }

    #[test]
    fn elevation_set_area_tests_the_points_one_beyond() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Rec::default();
        let mut p = SePaint::new(SePaintKind::Elevation { level: 0 });
        h.mode = 2; // level ground: height 0 everywhere already
        assert!(!p.set_area(&mut h, SeaRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
        h.heights.insert((7, 7), 0.5); // right + 1, top + 1
        assert!(p.set_area(&mut h, SeaRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
    }

    #[test]
    fn elevation_modes_and_the_last_region() {
        let sim_world = &mut ee_sim::World::new();
        for (mode, level, want) in [
            (0, 3i8, "raise [5, 6, 6, 5, 1] [0.6123724, 0.0, 0.40824828, 1.0]"),
            (1, 1, "raise [5, 6, 6, 5, 1] [0.81649655, 0.0, 1.6329931, 0.4]"),
            (1, 2, "raise [5, 6, 6, 5, 1] [1.6329931, 0.0, 1.6329931, 0.26]"),
            (2, 4, "raise [5, 6, 6, 5, 0] [0.0, 0.40824828, 1.6329931, 1.0]"),
        ] {
            let mut h = Rec { mode, ..Rec::default() };
            h.heights.insert((5, 5), 9.0);
            let mut p = SePaint::new(SePaintKind::Elevation { level });
            assert!(p.set_area(&mut h, SeaRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
            p.run(&mut h, sim_world);
            assert_eq!(h.log[1], want, "mode {mode} level {level}");
            // the area as Raise left it (left - 1) goes on to the cliffs, the minimap and the effects
            assert_eq!(h.log[2], "flat [4, 7, 5, 7]");
            assert_eq!(h.log[3], "cliffs [2, 9, 3, 9]");
            assert_eq!(h.log[4], "redraw [4, 6, 6, 5]");
            assert_eq!(h.log[5], "store");
            assert_eq!(h.log[6], "changed [4, 6, 6, 5]");
            assert_eq!(p.painted.len(), 1);
        }
    }

    #[test]
    fn elevation_without_areas_tells_the_effects_an_empty_one() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Rec::default();
        let mut p = SePaint::new(SePaintKind::Elevation { level: 1 });
        p.run(&mut h, sim_world);
        assert_eq!(h.log[1..], ["store", "changed [0, 0, 0, 0]", "refresh"]);
    }

    #[test]
    fn bulldozer_removes_path_points_first() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Rec::default();
        h.units.insert((5, 6), vec![(1, false), (2, true)]);
        h.units.insert((6, 5), vec![(3, true), (4, false)]);
        let mut p = SePaint::new(SePaintKind::Bulldozer);
        assert!(p.set_area(&mut h, SeaRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
        p.run(&mut h, sim_world);
        assert_eq!(h.log, ["stop", "remove 2", "remove 3", "remove 1", "remove 4", "redraw [5, 6, 6, 5]",]);
    }

    #[test]
    fn cleared_paint_cannot_queue_more_tiles() {
        let paint = PaintRef::new(SePaintKind::Bulldozer);
        let handle = paint.clone();
        paint.clear();
        assert!(handle.with(|_| ()).is_none());
    }

    #[test]
    fn the_area_rectangle_orders_its_corners() {
        assert_eq!(area_rectangle(3, 4, 9, 12), (3, 4, 9, 12));
        assert_eq!(area_rectangle(9, 12, 3, 4), (3, 4, 9, 12));
        assert_eq!(area_rectangle(9, 4, 3, 12), (3, 4, 9, 12));
    }

    // ---- group 2

    #[derive(Clone, Default)]
    struct U {
        selected: bool,
        complex: bool,
        turns: bool,
        path: bool,
        off_map: bool,
        on_tile: bool,
        player: usize,
        cargo: Vec<usize>,
        container: usize,
        next: usize,
    }

    /// Units 1.. by handle; a message is 1000 + type with the unit id in `msg_unit`.
    #[derive(Default)]
    struct Sel {
        units: Vec<U>,
        selection: Vec<usize>,
        msg_unit: usize,
        picked: Vec<u32>,
        log: Vec<String>,
        /// the unit under the mouse
        mouse: usize,
    }

    impl Sel {
        fn with(n: usize) -> Self {
            Sel { units: vec![U::default(); n + 1], ..Sel::default() }
        }
    }

    impl SeuHost for Sel {
        fn op(&mut self, op: u32, unit: usize, a: isize, f: f32, _sim_world: &mut ee_sim::World) -> usize {
            let u = |s: &Sel| s.units[unit].clone();
            match op {
                EE_SCREENS_SEU_SELECTED_COUNT => self.selection.len(),
                EE_SCREENS_SEU_SELECTED => self.selection[a as usize],
                EE_SCREENS_SEU_FIRST_SELECTED => self.selection.first().copied().unwrap_or(0),
                EE_SCREENS_SEU_UNIT => {
                    if (a as usize) < self.units.len() {
                        a as usize
                    } else {
                        0
                    }
                }
                EE_SCREENS_SEU_PLAYER_UNIT => a as usize,
                EE_SCREENS_SEU_IS_SELECTED => usize::from(u(self).selected),
                EE_SCREENS_SEU_HAS_COMPLEX => usize::from(u(self).complex),
                EE_SCREENS_SEU_TURNS => usize::from(u(self).turns),
                EE_SCREENS_SEU_PATH_POINT => usize::from(u(self).path),
                EE_SCREENS_SEU_OFF_MAP => usize::from(u(self).off_map),
                EE_SCREENS_SEU_ON_TILE => usize::from(u(self).on_tile),
                EE_SCREENS_SEU_PLAYER => u(self).player,
                EE_SCREENS_SEU_CARGO_COUNT => u(self).cargo.len(),
                EE_SCREENS_SEU_CARGO => u(self).cargo[a as usize],
                EE_SCREENS_SEU_CONTAINER => u(self).container,
                EE_SCREENS_SEU_NEXT_PART => u(self).next,
                EE_SCREENS_SEU_MESSAGE_TYPE => unit - 1000,
                EE_SCREENS_SEU_MESSAGE_UNIT => self.msg_unit,
                EE_SCREENS_SEU_MESSAGE_UNIT_TYPE => 7,
                EE_SCREENS_SEU_PICK_AT_MOUSE => self.mouse,
                EE_SCREENS_SEU_NEW_TOGGLE => {
                    self.log.push(format!("toggle message {unit}"));
                    2000 + unit
                }
                EE_SCREENS_SEU_NEW_UNSELECT_ALL => {
                    self.log.push("unselect-all message".into());
                    3000
                }
                EE_SCREENS_SEU_SELECT => {
                    self.units[unit].selected = true;
                    self.selection.push(unit);
                    self.log.push(format!("select {unit}"));
                    0
                }
                EE_SCREENS_SEU_DESELECT => {
                    if unit != 0 {
                        self.units[unit].selected = false;
                    }
                    self.selection.retain(|&x| x != unit);
                    self.log.push(format!("deselect {unit}"));
                    0
                }
                EE_SCREENS_SEU_CLEAR => {
                    for &x in &self.selection {
                        self.units[x].selected = false;
                    }
                    self.selection.clear();
                    self.log.push("clear".into());
                    0
                }
                EE_SCREENS_SEU_DESELECT_FIRST => {
                    let x = self.selection.remove(0);
                    self.units[x].selected = false;
                    self.log.push("deselect first".into());
                    0
                }
                EE_SCREENS_SEU_UNLOAD => {
                    let x = self.units[unit].cargo.remove(a as usize);
                    self.units[x].container = 0;
                    self.log.push(format!("unload {unit}.{a}"));
                    0
                }
                EE_SCREENS_SEU_ROTATE => {
                    self.log.push(format!("rotate {unit} {f}"));
                    0
                }
                _ => {
                    self.log.push(format!("op {op} {unit} {a}"));
                    0
                }
            }
        }
        fn pick(&mut self, rectangle: GeRectangle, unit_type: i32, _sim_world: &ee_sim::World) -> Vec<u32> {
            self.log.push(format!("pick {} {unit_type}", rectangle.left));
            self.picked.clone()
        }
    }

    #[test]
    fn click_messages() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Sel::with(4);
        h.msg_unit = 2;
        apply_click(&mut h, 1000 + EE_SCREENS_SEU_MSG_SELECT_UNIT, sim_world);
        assert_eq!(h.selection, [2]);
        h.msg_unit = 3;
        apply_click(&mut h, 1000 + EE_SCREENS_SEU_MSG_ALWAYS_ADD_UNIT, sim_world);
        apply_click(&mut h, 1000 + EE_SCREENS_SEU_MSG_ALWAYS_ADD_UNIT, sim_world);
        assert_eq!(h.selection, [2, 3]);
        apply_click(&mut h, 1000 + EE_SCREENS_SEU_MSG_ADD_UNIT, sim_world); // the toggle: off
        assert_eq!(h.selection, [2]);
        h.msg_unit = 99; // no such unit: the toggle deselects NULL, as the original
        h.log.clear();
        apply_click(&mut h, 1000 + EE_SCREENS_SEU_MSG_ADD_UNIT, sim_world);
        assert_eq!(h.log, ["deselect 0", "op 8 0 0", "op 30 1073 0"]);
        apply_click(&mut h, 1000 + EE_SCREENS_SEU_MSG_UNSELECT_ALL, sim_world);
        assert!(h.selection.is_empty());
        h.log.clear();
        apply_click(&mut h, 0, sim_world);
        assert!(h.log.is_empty());
    }

    #[test]
    fn lasso_messages() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Sel::with(4);
        h.picked = vec![1, 2, 9];
        apply_lasso(
            &mut h,
            1000 + EE_SCREENS_SEU_MSG_SELECT_UNITS,
            GeRectangle { left: 55.0, ..GeRectangle::default() },
            sim_world,
        );
        assert_eq!(h.selection, [1, 2]);
        assert_eq!(h.log[0], "clear");
        assert_eq!(h.log[1], "pick 55 7");
        h.picked = vec![2, 3];
        apply_lasso(
            &mut h,
            1000 + EE_SCREENS_SEU_MSG_ADD_REMOVE_UNITS,
            GeRectangle { left: 55.0, ..GeRectangle::default() },
            sim_world,
        );
        assert_eq!(h.selection, [1, 3]);
        // SelectInRectangle: only the selected ones in the rectangle deselected
        h.picked = vec![1, 4];
        lasso_select(&mut h, GeRectangle { left: 55.0, ..GeRectangle::default() }, 0, true, true, sim_world);
        assert_eq!(h.selection, [3]);
    }

    #[test]
    fn click_execute_returns_the_message_after_releasing_the_pick() {
        let sim_world = &mut ee_sim::World::new();
        let rel = EE_SCREENS_SEU_UNIT_RELEASE;
        let mut h = Sel::with(3);
        h.mouse = 1;
        assert_eq!(click_execute(&mut h, true, sim_world), 0);
        assert!(h.log.is_empty());
        h.mouse = 0;
        assert_eq!(click_execute(&mut h, false, sim_world), 3000);
        assert_eq!(h.log, ["unselect-all message"]);
        h.log.clear();
        h.units[2] = U { complex: true, selected: true, ..U::default() };
        h.mouse = 2;
        assert_eq!(click_execute(&mut h, false, sim_world), 2002);
        assert_eq!(h.log, ["toggle message 2".to_string(), format!("op {rel} 2 0")]);
        h.log.clear();
        h.units[1] = U { complex: true, ..U::default() };
        h.mouse = 1;
        assert_eq!(click_execute(&mut h, false, sim_world), 0);
        h.units[3] = U { selected: true, ..U::default() };
        h.mouse = 3;
        assert_eq!(click_execute(&mut h, false, sim_world), 0);
        assert_eq!(h.log, [format!("op {rel} 1 0"), format!("op {rel} 3 0")]);
    }

    #[test]
    fn lasso_in_rectangle_deselects_then_posts() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Sel::with(4);
        h.units[1].selected = true;
        h.units[2].selected = true;
        h.selection = vec![1, 2];
        h.picked = vec![2, 3];
        lasso_in_rectangle(&mut h, 88, GeRectangle { left: 55.0, ..GeRectangle::default() }, sim_world);
        assert_eq!(h.selection, [1]);
        let post = EE_SCREENS_SEU_POST;
        // (the original deselects an unselected unit too: DeselectUnit on it does nothing)
        assert_eq!(
            h.log,
            ["pick 55 0".to_string(), "deselect 2".to_string(), "deselect 3".to_string(), format!("op {post} 88 0")]
        );
    }

    #[test]
    fn rotation_skips_units_that_cannot_turn() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Sel::with(3);
        h.units[1] = U { complex: true, turns: true, ..U::default() };
        h.units[2] = U { complex: true, ..U::default() };
        h.units[3] = U { turns: true, ..U::default() };
        h.selection = vec![1, 2, 3];
        rotate_selection(&mut h, 0.75, sim_world);
        assert_eq!(h.log, ["rotate 1 0.75"]);
    }

    #[test]
    fn delete_one_unit_and_the_selection() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Sel::with(5);
        h.units[1] = U { on_tile: true, selected: true, player: 77, ..U::default() };
        h.selection = vec![1];
        delete_units(&mut h, SeuDelete::Unit { player: 2, id: 1 }, sim_world);
        assert_eq!(h.log, ["deselect 1", "op 20 1 0", "op 23 1 77"]);
        // the group: path points first, the off-map unit skipped, a simple unit removed whole
        let mut h = Sel::with(5);
        h.units[2] = U { off_map: true, ..U::default() };
        h.units[3] = U { ..U::default() };
        h.units[4] = U { path: true, ..U::default() };
        h.selection = vec![2, 3, 4];
        delete_units(&mut h, SeuDelete::Selection { group: true }, sim_world);
        assert_eq!(h.log, ["clear", "op 18 4 0", "op 18 3 0"]);
        // the first only
        let mut h = Sel::with(5);
        h.selection = vec![3, 4];
        delete_units(&mut h, SeuDelete::Selection { group: false }, sim_world);
        assert_eq!(h.log, ["deselect first", "op 18 3 0"]);
        assert_eq!(h.selection, [4]);
        // nothing selected: nothing
        let mut h = Sel::with(2);
        delete_units(&mut h, SeuDelete::Selection { group: true }, sim_world);
        assert!(h.log.is_empty());
    }

    #[test]
    fn delete_a_multi_part_transport_with_cargo() {
        let sim_world = &mut ee_sim::World::new();
        let mut h = Sel::with(6);
        // 1 -> 2 parts; 1 carries 5 and is selected; 2 is in transport 6 (selected)
        h.units[1] = U { on_tile: true, player: 9, cargo: vec![5], next: 2, selected: true, ..U::default() };
        h.units[2] = U { container: 6, ..U::default() };
        h.units[6] = U { cargo: vec![3, 2], selected: true, ..U::default() };
        h.selection = vec![1];
        delete_units(&mut h, SeuDelete::Selection { group: false }, sim_world);
        assert_eq!(
            h.log,
            ["deselect first", "op 20 1 0", "op 22 1 0", "op 23 1 9", "unload 6.1", "op 23 2 9", "op 8 0 0",]
        );
    }
}
