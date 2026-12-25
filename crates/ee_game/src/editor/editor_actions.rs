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

use ee_data::known;
use ee_sim::app::map::{CliffBounds, PaintRect};
use std::collections::VecDeque;

use ee_base::math::types::GeRectangle;
use ee_base::random::URandom;
use ee_sim::ids::{ClassId, PlayerId, SavedUnitId, UnitId};
use ee_sim::world::unit::Unit;
use ee_sim::World;

use crate::editor::editor_elevation::ElevationTool;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
    fn has_tile(&self, tile: [i32; 2], world: &World) -> bool;
    fn point_height(&self, point: [i32; 2], world: &World) -> Option<f32>;
    fn ambient(&self, terrain: i32) -> AmbientUnits;
    fn ambient_class(&self, terrain: i32, index: i32) -> Option<ClassId>;
    fn seed(&self) -> u32;
    fn elevation_tool(&self) -> ElevationTool;
    fn raise(&mut self, area: PaintRect, change: ElevationChange, world: &mut World) -> PaintRect;
    fn stop_follow(&mut self, world: &mut World);
    fn paint(&mut self, area: PaintRect, terrain: i32, texture: i32, world: &mut World);
    fn plant(&mut self, class: ClassId, tile: [i32; 2], world: &mut World);
    fn cliffs(&mut self, area: CliffBounds, world: &mut World);
    fn remove_flat(&mut self, area: CliffBounds, world: &mut World);
    fn redraw(&mut self, area: PaintRect, world: &mut World);
    fn store_tile(&mut self, world: &mut World);
    fn elevation_changed(&mut self, area: PaintRect, world: &mut World);
    /// The units on the tile (x, y), each the first part of its unit and referenced, with whether it is a path
    /// point: in the tile's list order.
    fn tile_units(&mut self, x: i32, y: i32, world: &mut World) -> Vec<(UnitId, bool)>;
    /// A unit removed as the bulldozer removes it (a resource emptied first, killed, taken from its player) and its
    /// reference released.
    fn remove_unit(&mut self, unit: UnitId, world: &mut World);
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
}

#[cfg(test)]
impl PaintRef {
    /// How many hold the record: a test sees with it whether an action that has it is gone.
    pub(crate) fn holders(&self) -> usize {
        std::sync::Arc::strong_count(&self.0)
    }
}

impl core::fmt::Debug for PaintRef {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("PaintRef").finish_non_exhaustive()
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
    pub pending: VecDeque<PaintRect>,
    pub painted: Vec<PaintRect>,
}

impl SePaint {
    pub fn new(kind: SePaintKind) -> Self {
        SePaint { kind, pending: VecDeque::new(), painted: Vec::new() }
    }

    /// `SetArea`: queues the area when it changes anything; whether it queued.
    pub fn set_area<H: SeaHost + ?Sized>(&mut self, h: &mut H, rect: PaintRect, sim_world: &mut World) -> bool {
        let PaintRect { left, top, right, bottom } = rect;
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
    pub fn run<H: SeaHost + ?Sized>(&mut self, h: &mut H, sim_world: &mut World) {
        match self.kind {
            SePaintKind::Terrain { terrain, texture } => self.run_terrain(h, terrain, texture, sim_world),
            SePaintKind::Elevation { level } => self.run_elevation(h, level, sim_world),
            SePaintKind::Bulldozer => self.run_bulldozer(h, sim_world),
        }
    }

    fn run_terrain<H: SeaHost + ?Sized>(&mut self, h: &mut H, terrain: i32, texture: i32, sim_world: &mut World) {
        let ambients_only = h.ambient(terrain).only;
        h.stop_follow(sim_world);
        while let Some(r) = self.pending.pop_back() {
            if !ambients_only {
                h.paint(r, terrain, texture, sim_world);
            }
            plant_terrain_units(h, terrain, r, sim_world);
            h.cliffs(r.cliff_bounds(2), sim_world);
            h.redraw(r, sim_world);
        }
    }

    fn run_elevation<H: SeaHost + ?Sized>(&mut self, h: &mut H, level: i8, sim_world: &mut World) {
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
        let mut region = PaintRect::default();
        while let Some(r) = self.pending.pop_back() {
            self.painted.push(r);
            region = h.raise(r, ElevationChange { raise, height, plateau, slope, roughness }, sim_world);
            h.remove_flat(region.cliff_bounds(0), sim_world);
            h.cliffs(region.cliff_bounds(2), sim_world);
            h.redraw(region, sim_world);
        }
        h.store_tile(sim_world);
        h.elevation_changed(region, sim_world);
    }

    fn run_bulldozer<H: SeaHost + ?Sized>(&mut self, h: &mut H, sim_world: &mut World) {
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
pub fn remove_in_order<H: SeaHost + ?Sized>(h: &mut H, mut units: Vec<(UnitId, bool)>, sim_world: &mut World) {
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
pub fn plant_terrain_units<H: SeaHost + ?Sized>(h: &mut H, terrain: i32, r: PaintRect, sim_world: &mut World) {
    let AmbientUnits { chance, classes, .. } = h.ambient(terrain);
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
            if let Some(class) = h.ambient_class(terrain, index) {
                h.plant(class, [x, y], sim_world);
            }
        }
    }
}

/// The initial and current tile of a trigger area. Moving back across
/// the first corner reverses the drag without moving the anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaDrag {
    start: [i32; 2],
    end: [i32; 2],
}

impl AreaDrag {
    pub(crate) fn new(start: [i32; 2]) -> Self {
        Self { start, end: start }
    }

    /// An unchanged corner needs neither a post nor a new preview.
    pub(crate) fn update(&mut self, end: [i32; 2]) -> bool {
        if end == self.end {
            return false;
        }
        self.end = end;
        true
    }

    /// The trigger's top edge has the smaller y, opposite to a terrain brush.
    pub(crate) fn rectangle(self) -> [i32; 4] {
        let [x, y] = self.start;
        let [u, v] = self.end;
        [x.min(u), y.min(v), x.max(u), y.max(v)]
    }

    pub(crate) fn bounds(self) -> [f32; 4] {
        self.rectangle().map(|n| n as f32)
    }
}

/// Configure the save once, before the editor or the action queue can reference it.
pub(crate) fn prepare_quick_save(fields: &mut crate::commands::game_actions::EeScreensGaFields) {
    fields.is_load = false;
    fields.write_to_file = true;
}

// ---- group 2: the selection's actions (the click, the lasso, the rotation, the deletion)

/// What a click does to the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// Select this unit only.
    Select(SavedUnitId),
    /// Select the unit, or deselect it when it is selected.
    Toggle(SavedUnitId),
    Add(SavedUnitId),
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LassoMode {
    Replace,
    Add,
    Toggle,
    /// Deselect the units.
    Remove,
}

/// The units of a class, or of every class, in a rectangle of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lasso {
    pub mode: LassoMode,
    pub rectangle: GeRectangle,
    pub class: Option<ClassId>,
}

/// The editor's selection and the ways its actions change the selected units.
pub trait SelectionHost {
    fn selected_count(&self, world: &World) -> usize;
    /// The selected unit at `index`; none when it is gone.
    fn selected(&self, index: usize, world: &World) -> Option<UnitId>;
    fn select(&mut self, unit: UnitId, world: &mut World);
    /// Without a unit, the first selected one that is gone is taken out.
    fn deselect(&mut self, unit: Option<UnitId>, world: &mut World);
    fn deselect_first(&mut self, world: &mut World);
    fn clear_selection(&mut self, world: &mut World);
    /// Show the selection in the unit tab again.
    fn refresh_selection(&mut self, world: &mut World);

    fn unit(&self, id: SavedUnitId, world: &World) -> Option<UnitId>;
    fn player_unit(&self, player: PlayerId, id: SavedUnitId, world: &World) -> Option<UnitId>;
    /// The units picked in the screen rectangle: those of `class`, or all.
    fn pick(&mut self, rectangle: GeRectangle, class: Option<ClassId>, world: &World) -> Vec<SavedUnitId>;
    /// The unit under the mouse, referenced.
    fn pick_at_mouse(&mut self, world: &mut World) -> Option<UnitId>;
    fn release(&mut self, unit: UnitId, world: &mut World);

    /// Turn a complex unit to `yaw`, its pitch and roll 0.
    fn rotate(&mut self, unit: UnitId, yaw: f32, world: &mut World);
    /// Remove a simple unit: a resource emptied, killed, taken from its player.
    fn remove_simple(&mut self, unit: UnitId, world: &mut World);
    /// Take an airport building off its player's air traffic list.
    fn leave_air_traffic(&mut self, unit: UnitId, world: &mut World);
    fn kill_cargo(&mut self, unit: UnitId, world: &mut World);
    /// Kill a part and take it from `player`, the first part's.
    fn kill_part(&mut self, unit: UnitId, player: Option<PlayerId>, world: &mut World);
    /// Unload the cargo at `index` where the container stands.
    fn unload(&mut self, container: UnitId, index: usize, world: &mut World);
}

fn read(world: &World, id: UnitId) -> &Unit {
    world.units().get(id).expect("live editor unit")
}

fn is_selected(world: &World, id: UnitId) -> bool {
    read(world, id).rts.is_editor_selected
}

/// A link to a unit that is still there.
fn linked(world: &World, id: Option<UnitId>) -> Option<UnitId> {
    id.filter(|&id| world.units().get(id).is_some())
}

fn class_fields(world: &World, id: UnitId) -> &ee_sim::world::unit_class_fields::EeUnitsUnitClassFields {
    let class = read(world, id).unit.unit_class.and_then(|class| world.class(class));
    &class.expect("live editor class").fields
}

/// The first part of the unit standing on a tile.
pub(crate) fn first_part(world: &World, id: UnitId) -> UnitId {
    let mut first = id;
    if read(world, id).rts.tile_node.is_some() {
        let previous = |id: UnitId| {
            let complex = linked(world, read(world, id).unit.complex_unit)?;
            linked(world, read(world, complex).complex.previous_part)
        };
        while let Some(part) = previous(first) {
            first = part;
        }
    }
    first
}

pub(crate) fn is_path_point(world: &World, id: UnitId) -> bool {
    class_fields(world, id).unit_type == known::unit::PATHPOINT
}

/// `EESEAMouseClick::Virtual4`: the click applied and the unit tab refreshed.
pub fn apply_click<H: SelectionHost + ?Sized>(h: &mut H, click: Option<Click>, world: &mut World) {
    match click {
        Some(Click::Select(id)) => {
            h.clear_selection(world);
            if let Some(unit) = h.unit(id, world) {
                h.select(unit, world);
            }
        }
        Some(Click::Toggle(id)) => match h.unit(id, world) {
            Some(unit) if !is_selected(world, unit) => h.select(unit, world),
            unit => h.deselect(unit, world),
        },
        Some(Click::Add(id)) => {
            if let Some(unit) = h.unit(id, world).filter(|&unit| !is_selected(world, unit)) {
                h.select(unit, world);
            }
        }
        Some(Click::Clear) => h.clear_selection(world),
        None => {}
    }
    h.refresh_selection(world);
}

/// `EESEAMouseClick::Execute` (not while rotating): a selected unit under the mouse is toggled off, empty ground
/// clears the selection, an unselected unit does nothing. The owner posts the click.
pub fn click_execute<H: SelectionHost + ?Sized>(h: &mut H, rotating: bool, world: &mut World) -> Option<Click> {
    if rotating {
        return None;
    }
    let Some(id) = h.pick_at_mouse(world) else { return Some(Click::Clear) };
    let unit = read(world, id);
    let click = (unit.unit.complex_unit.is_some() && unit.rts.is_editor_selected)
        .then(|| Click::Toggle(SavedUnitId::new(unit.rts.unit_id)));
    h.release(id, world);
    click
}

/// `EESEALasso::SelectUnits`: the units of the type picked in the rectangle selected or deselected.
pub fn lasso_select<H: SelectionHost + ?Sized>(h: &mut H, lasso: Lasso, world: &mut World) {
    for id in h.pick(lasso.rectangle, lasso.class, world) {
        let Some(unit) = h.unit(id, world) else { continue };
        match (lasso.mode, is_selected(world, unit)) {
            (LassoMode::Replace | LassoMode::Add | LassoMode::Toggle, false) => h.select(unit, world),
            (LassoMode::Replace | LassoMode::Add, true) => {}
            (LassoMode::Toggle, true) | (LassoMode::Remove, _) => h.deselect(Some(unit), world),
        }
    }
}

/// `EESEALasso::Virtual4`: the lasso applied and the unit tab refreshed.
pub fn apply_lasso<H: SelectionHost + ?Sized>(h: &mut H, lasso: Option<Lasso>, world: &mut World) {
    if let Some(lasso) = lasso {
        if lasso.mode == LassoMode::Replace {
            h.clear_selection(world);
        }
        lasso_select(h, lasso, world);
    }
    h.refresh_selection(world);
}

/// `EESEARotateUnits::Virtual4`: every selected unit that can turn turned to the yaw.
pub fn rotate_selection<H: SelectionHost + ?Sized>(h: &mut H, yaw: f32, world: &mut World) {
    for k in 0..h.selected_count(world) {
        let Some(unit) = h.selected(k, world) else { continue };
        if read(world, unit).unit.complex_unit.is_some() && class_fields(world, unit).angular_acceleration > 0.0 {
            h.rotate(unit, yaw, world);
        }
    }
}

/// What a delete action removes: one unit of a player (`EESEADeleteUnit(id)`) or the selection, whole or its first
/// unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeuDelete {
    Unit { player: PlayerId, id: SavedUnitId },
    Selection { group: bool },
}

/// `EESEADeleteUnit::Virtual4`: the units gathered (the one unit, deselected; or the selection, cleared, or its
/// first unit, deselected), path points first; off-map units skipped, units on a tile removed part by part
/// (`DeleteComplexUnit`), the others emptied of resources and killed; the unit tab refreshed when a selected
/// transport changed.
pub fn delete_units<H: SelectionHost + ?Sized>(h: &mut H, what: SeuDelete, world: &mut World) {
    let count = h.selected_count(world);
    let units: Vec<UnitId> = match what {
        SeuDelete::Unit { player, id } => {
            let unit = h.player_unit(player, id, world);
            if let Some(unit) = unit.filter(|&unit| is_selected(world, unit)) {
                h.deselect(Some(unit), world);
            }
            unit.into_iter().collect()
        }
        SeuDelete::Selection { group: true } if count > 0 => {
            let units = (0..count).filter_map(|k| h.selected(k, world)).collect();
            h.clear_selection(world);
            units
        }
        SeuDelete::Selection { group: false } if count > 0 => {
            let first = h.selected(0, world);
            h.deselect_first(world);
            first.into_iter().collect()
        }
        SeuDelete::Selection { .. } => Vec::new(),
    };
    // path points first (the original's std::sort with that order; ties in their gathered order)
    let mut units: Vec<(UnitId, bool)> = units.into_iter().map(|unit| (unit, is_path_point(world, unit))).collect();
    units.sort_by_key(|&(_, path_point)| !path_point);
    let mut update = false;
    for (id, _) in units {
        let unit = &read(world, id).rts;
        if unit.tile_xy.is_none() {
            continue;
        }
        if unit.tile_node.is_some() {
            update |= delete_complex_unit(h, id, world);
        } else {
            h.remove_simple(id, world);
        }
    }
    if update {
        h.refresh_selection(world);
    }
}

/// `DeleteComplexUnit`: an airport leaves the air traffic, then each part (the first part's player for all): its
/// cargo killed, out of its container, killed. Whether a selected transport changed.
fn delete_complex_unit<H: SelectionHost + ?Sized>(h: &mut H, first: UnitId, world: &mut World) -> bool {
    let mut update = false;
    let player = read(world, first).rts.player;
    h.leave_air_traffic(first, world);
    let mut next = Some(first);
    while let Some(part) = next {
        if !read(world, part).complex.cargo.is_empty() {
            h.kill_cargo(part, world);
            update |= is_selected(world, part);
        }
        update |= remove_from_container(h, part, world);
        h.kill_part(part, player, world);
        next = linked(world, world.units().get(part).and_then(|part| part.complex.next_part));
    }
    update
}

/// `RemoveFromContainer`: the unit unloaded from the transport carrying it (the cargo count read again each turn).
/// Whether the transport is selected.
fn remove_from_container<H: SelectionHost + ?Sized>(h: &mut H, unit: UnitId, world: &mut World) -> bool {
    let Some(container) = linked(world, read(world, unit).complex.container) else { return false };
    let mut update = false;
    let mut k = 0;
    while let Some(&cargo) = read(world, container).complex.cargo.get(k) {
        if cargo == Some(unit) {
            h.unload(container, k, world);
            update |= is_selected(world, container);
        }
        k += 1;
    }
    update
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::ids::ClassId;

    /// A recording host over a small diamond map: tiles where |x - y| < 4 and 4 <= x + y <= 20, points one more.
    #[derive(Default)]
    struct Rec {
        log: Vec<String>,
        mode: i32,
        heights: std::collections::HashMap<(i32, i32), f32>,
        units: std::collections::HashMap<(i32, i32), Vec<(UnitId, bool)>>,
        chance: i32,
        ambients_only: bool,
        time: i32,
    }

    fn on_map(x: i32, y: i32) -> bool {
        (x - y).abs() < 4 && (4..=20).contains(&(x + y))
    }

    impl SeaHost for Rec {
        fn has_tile(&self, [x, y]: [i32; 2], _: &World) -> bool {
            on_map(x, y)
        }
        fn point_height(&self, [x, y]: [i32; 2], _: &World) -> Option<f32> {
            (x >= 0 && y >= 0 && on_map(x, y)).then(|| *self.heights.get(&(x, y)).unwrap_or(&0.))
        }
        fn ambient(&self, _: i32) -> AmbientUnits {
            AmbientUnits { chance: self.chance, only: self.ambients_only, classes: 3 }
        }
        fn ambient_class(&self, _: i32, index: i32) -> Option<ClassId> {
            Some(ClassId::new(100 + index as u16))
        }
        fn seed(&self) -> u32 {
            self.time as u32
        }
        fn elevation_tool(&self) -> ElevationTool {
            ElevationTool::ALL[self.mode as usize]
        }
        fn raise(&mut self, r: PaintRect, c: ElevationChange, _: &mut World) -> PaintRect {
            self.log.push(format!(
                "raise {:?} {:?}",
                [r.left, r.right, r.top, r.bottom, i32::from(c.raise)],
                [c.height, c.plateau, c.slope, c.roughness]
            ));
            PaintRect { left: r.left - 1, ..r }
        }
        fn stop_follow(&mut self, _: &mut World) {
            self.log.push("stop".into());
        }
        fn paint(&mut self, r: PaintRect, t: i32, x: i32, _: &mut World) {
            self.log.push(format!("paint {:?}", [r.left, r.right, r.top, r.bottom, t, x]));
        }
        fn plant(&mut self, class: ClassId, [x, y]: [i32; 2], _: &mut World) {
            self.log.push(format!("plant {:?}", [class.raw().into(), x, y]));
        }
        fn cliffs(&mut self, r: CliffBounds, _: &mut World) {
            self.log.push(format!("cliffs {:?}", [r.left, r.right, r.bottom, r.top]));
        }
        fn remove_flat(&mut self, r: CliffBounds, _: &mut World) {
            self.log.push(format!("flat {:?}", [r.left, r.right, r.bottom, r.top]));
        }
        fn redraw(&mut self, r: PaintRect, _: &mut World) {
            self.log.push(format!("redraw {:?}", [r.left, r.right, r.top, r.bottom]));
        }
        fn store_tile(&mut self, _: &mut World) {
            self.log.push("store".into());
        }
        fn elevation_changed(&mut self, r: PaintRect, _: &mut World) {
            self.log.push(format!("changed {:?}", [r.left, r.top, r.right, r.bottom]));
        }
        fn tile_units(&mut self, x: i32, y: i32, _sim_world: &mut World) -> Vec<(UnitId, bool)> {
            self.units.get(&(x, y)).cloned().unwrap_or_default()
        }
        fn remove_unit(&mut self, unit: UnitId, world: &mut World) {
            self.log.push(format!("remove {}", world.units().get(unit).unwrap().rts.unit_id));
        }
    }

    #[test]
    fn terrain_queues_only_areas_on_the_map() {
        let sim_world = &mut World::new();
        let mut h = Rec::default();
        let mut p = SePaint::new(SePaintKind::Terrain { terrain: 3, texture: 7 });
        assert!(!p.set_area(&mut h, PaintRect { left: 30, top: 2, right: 32, bottom: 0 }, sim_world));
        assert!(p.set_area(&mut h, PaintRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
        assert_eq!(p.pending.len(), 1);
    }

    #[test]
    fn terrain_paints_last_area_first_then_refreshes() {
        let sim_world = &mut World::new();
        let mut h = Rec::default();
        let mut p = SePaint::new(SePaintKind::Terrain { terrain: 3, texture: 7 });
        p.set_area(&mut h, PaintRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world);
        p.set_area(&mut h, PaintRect { left: 8, top: 9, right: 9, bottom: 8 }, sim_world);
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
            ]
        );
        assert!(p.pending.is_empty());
    }

    #[test]
    fn ambients_only_plants_without_painting_and_draws_per_tile() {
        let sim_world = &mut World::new();
        let mut h = Rec { chance: 100, ambients_only: true, time: 5000, ..Rec::default() };
        let mut p = SePaint::new(SePaintKind::Terrain { terrain: 41, texture: 2 });
        p.set_area(&mut h, PaintRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world);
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
        let sim_world = &mut World::new();
        let mut h = Rec { chance: 0, ..Rec::default() };
        plant_terrain_units(&mut h, 3, PaintRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world);
        assert!(h.log.is_empty());
    }

    #[test]
    fn elevation_set_area_tests_the_points_one_beyond() {
        let sim_world = &mut World::new();
        let mut h = Rec::default();
        let mut p = SePaint::new(SePaintKind::Elevation { level: 0 });
        h.mode = 2; // level ground: height 0 everywhere already
        assert!(!p.set_area(&mut h, PaintRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
        h.heights.insert((7, 7), 0.5); // right + 1, top + 1
        assert!(p.set_area(&mut h, PaintRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
    }

    #[test]
    fn elevation_modes_and_the_last_region() {
        let sim_world = &mut World::new();
        for (mode, level, want) in [
            (0, 3i8, "raise [5, 6, 6, 5, 1] [0.6123724, 0.0, 0.40824828, 1.0]"),
            (1, 1, "raise [5, 6, 6, 5, 1] [0.81649655, 0.0, 1.6329931, 0.4]"),
            (1, 2, "raise [5, 6, 6, 5, 1] [1.6329931, 0.0, 1.6329931, 0.26]"),
            (2, 4, "raise [5, 6, 6, 5, 0] [0.0, 0.40824828, 1.6329931, 1.0]"),
        ] {
            let mut h = Rec { mode, ..Rec::default() };
            h.heights.insert((5, 5), 9.0);
            let mut p = SePaint::new(SePaintKind::Elevation { level });
            assert!(p.set_area(&mut h, PaintRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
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
        let sim_world = &mut World::new();
        let mut h = Rec::default();
        let mut p = SePaint::new(SePaintKind::Elevation { level: 1 });
        p.run(&mut h, sim_world);
        assert_eq!(h.log[1..], ["store", "changed [0, 0, 0, 0]"]);
    }

    #[test]
    fn bulldozer_removes_path_points_first() {
        let sim_world = &mut World::new();
        let mut h = Rec::default();
        let [a, b, c, d] = [1, 2, 3, 4].map(|n| {
            let mut unit = Box::new(Unit::new(false));
            unit.rts.unit_id = n;
            sim_world.units_mut().insert(unit, false).0
        });
        h.units.insert((5, 6), vec![(a, false), (b, true)]);
        h.units.insert((6, 5), vec![(c, true), (d, false)]);
        let mut p = SePaint::new(SePaintKind::Bulldozer);
        assert!(p.set_area(&mut h, PaintRect { left: 5, top: 6, right: 6, bottom: 5 }, sim_world));
        p.run(&mut h, sim_world);
        assert_eq!(h.log, ["stop", "remove 2", "remove 3", "remove 1", "remove 4", "redraw [5, 6, 6, 5]",]);
    }

    #[test]
    fn area_drag_keeps_the_anchor_when_crossing_axes() {
        let mut drag = AreaDrag::new([3, 4]);
        assert!(!drag.update([3, 4]));
        assert!(drag.update([9, 12]));
        assert_eq!(drag.rectangle(), [3, 4, 9, 12]);
        assert!(drag.update([-1, 12]));
        assert_eq!(drag.bounds(), [-1., 4., 3., 12.]);
        assert!(!drag.update([-1, 12]));
        assert!(drag.update([i32::MAX, i32::MIN]));
        assert_eq!(drag.rectangle(), [3, i32::MIN, i32::MAX, 4]);
        assert!(drag.update([1, 2]));
        assert_eq!(drag.rectangle(), [1, 2, 3, 4]);
    }

    #[test]
    fn preparing_a_quick_save_overrides_load_flags_but_keeps_the_payload() {
        let mut fields = crate::commands::game_actions::EeScreensGaFields::zeroed(
            crate::commands::game_actions::ActionKind::EditorQuick,
        );
        fields.is_load = true;
        fields.write_to_file = false;
        fields.calamity_tile = [23, -5];
        prepare_quick_save(&mut fields);
        assert!(!fields.is_load);
        assert!(fields.write_to_file);
        assert_eq!(
            (fields.kind, fields.calamity_tile),
            (crate::commands::game_actions::ActionKind::EditorQuick, [23, -5])
        );
    }

    // ---- group 2

    const SIMPLE: ClassId = ClassId::new(1);
    const TURNS: ClassId = ClassId::new(2);
    const PATH_POINT: ClassId = known::unit::PATHPOINT;

    fn sim_world() -> World {
        let mut world = World::new();
        for id in [SIMPLE, TURNS, PATH_POINT] {
            let mut class = ee_sim::world::UnitClass::new();
            class.fields.unit_type = id;
            class.fields.angular_acceleration = if id == TURNS { 0.5 } else { 0.0 };
            world.unit_classes_mut().insert(id, class);
        }
        world
    }

    fn unit(world: &mut World, class: ClassId, edit: impl FnOnce(&mut Unit)) -> UnitId {
        let mut unit = Box::new(Unit::new(true));
        unit.unit.unit_class = Some(class);
        unit.rts.tile_xy = Some([0, 0]);
        edit(&mut unit);
        world.units_mut().insert(unit, false).0
    }

    fn complex(world: &mut World, class: ClassId, edit: impl FnOnce(&mut Unit)) -> UnitId {
        let id = unit(world, class, edit);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        id
    }

    /// The host's units are known by their place in `units`, from 1 on; their saved ids are the same numbers.
    #[derive(Default)]
    struct Sel {
        units: Vec<UnitId>,
        selection: Vec<UnitId>,
        picked: Vec<u32>,
        /// The unit under the mouse.
        mouse: Option<UnitId>,
        log: Vec<String>,
    }

    impl Sel {
        fn new(units: &[UnitId]) -> Self {
            Self { units: units.to_vec(), ..Self::default() }
        }
        fn select_all(mut self, units: &[UnitId], world: &mut World) -> Self {
            for &unit in units {
                self.select(unit, world);
            }
            self.log.clear();
            self
        }
        fn name(&self, unit: UnitId) -> usize {
            self.units.iter().position(|&u| u == unit).unwrap() + 1
        }
        fn note(&mut self, what: &str, unit: UnitId) {
            let name = self.name(unit);
            self.log.push(format!("{what} {name}"));
        }
        fn chosen(&self) -> Vec<usize> {
            self.selection.iter().map(|&unit| self.name(unit)).collect()
        }
        fn mark(world: &mut World, unit: UnitId, selected: bool) {
            world.units_mut().get_mut(unit).unwrap().rts.is_editor_selected = selected;
        }
    }

    impl SelectionHost for Sel {
        fn selected_count(&self, _: &World) -> usize {
            self.selection.len()
        }
        fn selected(&self, index: usize, _: &World) -> Option<UnitId> {
            self.selection.get(index).copied()
        }
        fn select(&mut self, unit: UnitId, world: &mut World) {
            Self::mark(world, unit, true);
            self.selection.push(unit);
            self.note("select", unit);
        }
        fn deselect(&mut self, unit: Option<UnitId>, world: &mut World) {
            let Some(unit) = unit else { return self.log.push("deselect a lost unit".into()) };
            Self::mark(world, unit, false);
            self.selection.retain(|&u| u != unit);
            self.note("deselect", unit);
        }
        fn deselect_first(&mut self, world: &mut World) {
            Self::mark(world, self.selection.remove(0), false);
            self.log.push("deselect first".into());
        }
        fn clear_selection(&mut self, world: &mut World) {
            for unit in std::mem::take(&mut self.selection) {
                Self::mark(world, unit, false);
            }
            self.log.push("clear".into());
        }
        fn refresh_selection(&mut self, _: &mut World) {
            self.log.push("refresh".into());
        }
        fn unit(&self, id: SavedUnitId, _: &World) -> Option<UnitId> {
            self.units.get(id.raw() as usize - 1).copied()
        }
        fn player_unit(&self, _: PlayerId, id: SavedUnitId, world: &World) -> Option<UnitId> {
            self.unit(id, world)
        }
        fn pick(&mut self, rectangle: GeRectangle, class: Option<ClassId>, _: &World) -> Vec<SavedUnitId> {
            self.log.push(format!("pick {} {:?}", rectangle.left, class.map(ClassId::raw)));
            self.picked.iter().copied().map(SavedUnitId::new).collect()
        }
        fn pick_at_mouse(&mut self, _: &mut World) -> Option<UnitId> {
            self.mouse
        }
        fn release(&mut self, unit: UnitId, _: &mut World) {
            self.note("release", unit);
        }
        fn rotate(&mut self, unit: UnitId, yaw: f32, _: &mut World) {
            self.note(&format!("turn to {yaw}"), unit);
        }
        fn remove_simple(&mut self, unit: UnitId, _: &mut World) {
            self.note("remove", unit);
        }
        fn leave_air_traffic(&mut self, unit: UnitId, _: &mut World) {
            self.note("leave air traffic", unit);
        }
        fn kill_cargo(&mut self, unit: UnitId, _: &mut World) {
            self.note("kill cargo", unit);
        }
        fn kill_part(&mut self, unit: UnitId, player: Option<PlayerId>, _: &mut World) {
            self.note(&format!("player {} kills", player.unwrap().raw()), unit);
        }
        fn unload(&mut self, container: UnitId, index: usize, world: &mut World) {
            world.units_mut().get_mut(container).unwrap().complex.cargo.remove(index);
            self.note(&format!("unload {index} of"), container);
        }
    }

    fn id(n: u32) -> SavedUnitId {
        SavedUnitId::new(n)
    }

    #[test]
    fn clicks_change_the_selection() {
        let world = &mut sim_world();
        let units: Vec<_> = (0..4).map(|_| unit(world, SIMPLE, |_| {})).collect();
        let mut h = Sel::new(&units);
        apply_click(&mut h, Some(Click::Select(id(2))), world);
        assert_eq!(h.chosen(), [2]);
        apply_click(&mut h, Some(Click::Add(id(3))), world);
        apply_click(&mut h, Some(Click::Add(id(3))), world);
        assert_eq!(h.chosen(), [2, 3]);
        apply_click(&mut h, Some(Click::Toggle(id(3))), world);
        assert_eq!(h.chosen(), [2]);
        apply_click(&mut h, Some(Click::Toggle(id(4))), world);
        assert_eq!(h.chosen(), [2, 4]);
        h.log.clear();
        apply_click(&mut h, Some(Click::Toggle(id(99))), world);
        assert_eq!(h.log, ["deselect a lost unit", "refresh"]);
        apply_click(&mut h, Some(Click::Clear), world);
        assert!(h.selection.is_empty());
        h.log.clear();
        // a message of another type
        apply_click(&mut h, None, world);
        assert_eq!(h.log, ["refresh"]);
    }

    #[test]
    fn lassos_replace_toggle_and_remove() {
        let world = &mut sim_world();
        let units: Vec<_> = (0..4).map(|_| unit(world, SIMPLE, |_| {})).collect();
        let mut h = Sel::new(&units);
        let rectangle = GeRectangle { left: 55.0, ..GeRectangle::default() };
        let lasso = |mode| Lasso { mode, rectangle, class: Some(ClassId::new(7)) };
        h.picked = vec![1, 2, 9];
        apply_lasso(&mut h, Some(lasso(LassoMode::Replace)), world);
        assert_eq!(h.chosen(), [1, 2]);
        assert_eq!(h.log, ["clear", "pick 55 Some(7)", "select 1", "select 2", "refresh"]);
        h.picked = vec![2, 3];
        apply_lasso(&mut h, Some(lasso(LassoMode::Add)), world);
        assert_eq!(h.chosen(), [1, 2, 3]);
        apply_lasso(&mut h, Some(lasso(LassoMode::Toggle)), world);
        assert_eq!(h.chosen(), [1]);
        h.picked = vec![1, 4];
        h.log.clear();
        lasso_select(&mut h, lasso(LassoMode::Remove), world);
        // (the original deselects an unselected unit too: DeselectUnit on it does nothing)
        assert_eq!(h.log, ["pick 55 Some(7)", "deselect 1", "deselect 4"]);
        h.log.clear();
        apply_lasso(&mut h, None, world);
        assert_eq!(h.log, ["refresh"]);
    }

    #[test]
    fn a_click_at_the_mouse_releases_its_pick() {
        let world = &mut sim_world();
        let picked = |unit: &mut Unit| (unit.rts.unit_id, unit.rts.is_editor_selected) = (20, true);
        let units = [complex(world, SIMPLE, |_| {}), complex(world, SIMPLE, picked), unit(world, SIMPLE, picked)];
        let mut h = Sel::new(&units);
        h.mouse = Some(units[1]);
        assert_eq!(click_execute(&mut h, true, world), None);
        assert!(h.log.is_empty());
        assert_eq!(click_execute(&mut h, false, world), Some(Click::Toggle(id(20))));
        for other in [units[0], units[2]] {
            h.mouse = Some(other);
            assert_eq!(click_execute(&mut h, false, world), None);
        }
        assert_eq!(h.log, ["release 2", "release 1", "release 3"]);
        h.mouse = None;
        assert_eq!(click_execute(&mut h, false, world), Some(Click::Clear));
        assert_eq!(h.log.len(), 3);
    }

    #[test]
    fn rotation_skips_units_that_cannot_turn() {
        let world = &mut sim_world();
        let units = [complex(world, TURNS, |_| {}), complex(world, SIMPLE, |_| {}), unit(world, TURNS, |_| {})];
        let mut h = Sel::new(&units).select_all(&units, world);
        rotate_selection(&mut h, 0.75, world);
        assert_eq!(h.log, ["turn to 0.75 1"]);
    }

    /// The unit stands on a tile, for the player.
    fn placed(unit: &mut Unit, player: usize) {
        unit.rts.tile_node = Some(ee_sim::ids::UnitId::from_parts(1, u32::MAX));
        unit.rts.player = PlayerId::from_index(player);
    }

    #[test]
    fn delete_one_unit_and_the_selection() {
        let world = &mut sim_world();
        let player = PlayerId::from_index(2).unwrap();
        let one = [complex(world, SIMPLE, |unit| placed(unit, 7))];
        let mut h = Sel::new(&one).select_all(&one, world);
        delete_units(&mut h, SeuDelete::Unit { player, id: id(1) }, world);
        assert_eq!(h.log, ["deselect 1", "leave air traffic 1", "player 7 kills 1"]);
        // a unit removed before its deletion ran
        h.log.clear();
        delete_units(&mut h, SeuDelete::Unit { player, id: id(5) }, world);
        assert!(h.log.is_empty());
        // the group: path points first, the off-map unit skipped, a simple unit removed whole
        let units = [
            unit(world, SIMPLE, |unit| unit.rts.tile_xy = None),
            unit(world, SIMPLE, |_| {}),
            unit(world, PATH_POINT, |_| {}),
        ];
        let mut h = Sel::new(&units).select_all(&units, world);
        delete_units(&mut h, SeuDelete::Selection { group: true }, world);
        assert_eq!(h.log, ["clear", "remove 3", "remove 2"]);
        // the first only
        let mut h = Sel::new(&units).select_all(&units[1..], world);
        delete_units(&mut h, SeuDelete::Selection { group: false }, world);
        assert_eq!(h.log, ["deselect first", "remove 2"]);
        assert_eq!(h.chosen(), [3]);
        // nothing selected: nothing
        let mut h = Sel::new(&units);
        delete_units(&mut h, SeuDelete::Selection { group: true }, world);
        assert!(h.log.is_empty());
    }

    #[test]
    fn delete_a_multi_part_transport_with_cargo() {
        let world = &mut sim_world();
        // 1 -> 2 parts; 1 carries 4 and is selected; 2 is in transport 3 (selected)
        let passenger = unit(world, SIMPLE, |_| {});
        let second = complex(world, SIMPLE, |_| {});
        let transport = complex(world, SIMPLE, |unit| unit.complex.cargo.extend([Some(passenger), Some(second)]));
        world.units_mut().get_mut(second).unwrap().complex.container = Some(transport);
        let first = complex(world, SIMPLE, |unit| {
            placed(unit, 9);
            unit.complex.cargo.push(Some(passenger));
            unit.complex.next_part = Some(second);
        });
        let mut h = Sel::new(&[first, second, transport, passenger]).select_all(&[first, transport], world);
        delete_units(&mut h, SeuDelete::Selection { group: false }, world);
        assert_eq!(
            h.log,
            [
                "deselect first",
                "leave air traffic 1",
                "kill cargo 1",
                "player 9 kills 1",
                "unload 1 of 3",
                "player 9 kills 2",
                "refresh"
            ]
        );
    }

    #[test]
    fn the_bulldozer_takes_a_unit_by_its_first_part() {
        let world = &mut sim_world();
        let first = complex(world, SIMPLE, |_| {});
        let middle = complex(world, SIMPLE, |unit| unit.complex.previous_part = Some(first));
        let last = complex(world, SIMPLE, |unit| {
            placed(unit, 1);
            unit.complex.previous_part = Some(middle);
        });
        assert_eq!(first_part(world, last), first);
        // off the tiles' lists a unit is its own
        assert_eq!(first_part(world, middle), middle);
    }
}
