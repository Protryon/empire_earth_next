//! Placement footprints and cursor previews. Ghosts are checked simulation handles.
//! Editor simulation fills the same squares without querying a viewport.
use super::obj_fields::{GhostEdit, GhostObj};
use crate::game_ids::TerrainType;
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{GhostId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use ee_data::known;

/// Class data copied before running media or placement operations.
#[derive(Default, Clone, Copy, Debug)]
pub struct Class {
    pub handle: Option<crate::ids::UnitClassHandle>,
    pub kind: ClassId,
    pub category: EEUnitCategory,
    pub size: i64,
    pub fixed: bool,
    pub complex: bool,
    pub overlap: i32,
    pub set_roles: Option<ee_data::unit_roles::Roles>,
}

impl Class {
    pub fn has_role(&self, role: ee_data::unit_roles::Role) -> bool {
        role.is_of(self.set_roles, self.kind, Some(self.category))
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Placement {
    pub class: Class,
    pub tile: [i32; 2],
    pub transformation: ee_base::math::types::GeTransformation,
    pub player: Option<PlayerHandle>,
    pub player_id: Option<u32>,
    pub free_camera: bool,
    pub placeable: bool,
    pub model: Option<crate::ids::GraphicObjectHandle>,
}

impl Placement {
    pub(super) fn position(&self) -> [f32; 3] {
        std::array::from_fn(|i| self.transformation.m[i][3])
    }
}

#[derive(Default, Clone, Copy)]
pub struct Wall {
    pub tile: [i32; 2],
    pub marked_direction: Option<i64>,
}

/// The three preview slots and the first wall on the cursor tile must
/// agree with the direction used by the recorded gate geometry query.
pub struct GateSite {
    pub ghosts: [Option<GhostId>; 3],
    pub marked: Option<i64>,
    pub points: Vec<[i32; 2]>,
}

/// Operations that can reenter gameplay take copied values. Ghost edits
/// operate only on the checked record and must not reenter the simulation.
pub trait GhostHost {
    type Records: GhostRecords;
    fn read_ghosts<R>(&self, read: impl FnOnce(&Self::Records) -> R, sim_world: &crate::World) -> R;
    fn edit_ghosts<R>(&mut self, edit: impl FnOnce(&mut Self::Records) -> R, sim_world: &mut crate::World) -> R;
    fn changed(&mut self, on: bool);
    fn clear(&mut self, sim_world: &mut crate::World);
    fn create(&mut self, class: Class, player: Option<PlayerHandle>, sim_world: &mut crate::World) -> Option<GhostId>;
    fn wall_piece(&mut self, index: i32) -> (usize, bool);
    fn can_place(&mut self, p: Placement, at: [f32; 3], x: i32, y: i32, sim_world: &crate::World) -> bool;
    fn space_site_open(&self, p: Placement, sim_world: &crate::World) -> bool;
    fn space_yaw(&self, tile: [i32; 2], sim_world: &crate::World) -> f32;
    fn facing(&self, tile: [i32; 2], airport: bool, sim_world: &crate::World) -> usize;
    fn in_view(&self) -> bool;
    fn ground(&mut self, sim_world: &crate::World) -> (bool, [f32; 3]);
    fn pick(&self, sim_world: &mut crate::World) -> Option<UnitHandle>;
    fn release(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    fn cursor_tile(&self, sim_world: &crate::World) -> [i32; 2];
    /// Whether somebody judges each placed ghost after the game ([`GhostHost::judge`]).
    fn has_judge(&self, _: &crate::World) -> bool {
        false
    }
    fn judge(&mut self, p: Placement, _: &crate::World) -> bool {
        p.placeable
    }
}

/// A placement operation may borrow the live list, class table and terrain
/// together. Only GhostHost operations may invoke services outside that borrow.
pub trait GhostRecords {
    fn farm_slot(&self, tile: [i32; 2], direction: i32) -> [i32; 2];
    fn parts<const N: usize>(&self, i: usize) -> (usize, [Option<GhostId>; N]);
    fn count(&self) -> usize {
        self.parts::<0>(0).0
    }
    fn at(&self, i: usize) -> Option<GhostId> {
        self.parts::<1>(i).1[0]
    }
    fn add(&mut self, g: GhostId) {
        self.edit(GhostEdit::Publish(g), |_| ());
    }
    fn classes<const N: usize>(&self, types: [ClassId; N]) -> [Class; N];
    fn class(&self, unit_type: ClassId) -> Class {
        self.classes([unit_type])[0]
    }
    fn gate_class(&self, handle: Option<crate::ids::UnitClassHandle>) -> Class;
    fn wall_class(&self, player: Option<PlayerHandle>, tech: TechnologyId) -> Class;
    fn farm_type(&self, player: Option<PlayerHandle>) -> ClassId;
    fn orient_wall(&mut self, g: GhostId, corner: i32);
    fn animate(&mut self, g: GhostId, index: i32);
    fn placement(&self, g: GhostId) -> Placement;
    fn placeable_at(&self, index: usize) -> bool {
        self.at(index).is_some_and(|g| self.placement(g).placeable)
    }
    fn edit(&mut self, g: impl Into<GhostEdit>, edit: impl FnOnce(&mut GhostObj));
    fn terrain(&self, x: i64, y: i64) -> Option<TerrainType>;
    fn terrain_height(&self, x: i32, y: i32) -> f32;
    fn mesh_height(&self, x: f32, y: f32) -> f32;
    fn unblocked(&mut self, g: GhostId, x: i32, y: i32) -> bool;
    fn edge(&self, x: i32, y: i32) -> bool;
    fn volcano_blocked(&self, g: GhostId, tile: [i32; 2]) -> bool;
    fn mining_site(&mut self, g: GhostId) -> (Placement, bool);
    fn land_building(&self, class: Class) -> bool;
    fn locate(&mut self, g: GhostId, position: [f32; 3]);
    fn wall(&self, unit: UnitHandle) -> Option<Wall>;
    fn gate_site(&self, tile: [i32; 2], direction: i64) -> Option<GateSite>;
    fn turn_gate(&mut self, g: GhostId, direction: i32, part: i32);
}

impl GhostObj {
    pub(crate) fn tile(&mut self, x: i32, y: i32) {
        self.fields.tile_x = x;
        self.fields.tile_y = y;
    }
    pub(crate) fn position(&mut self, at: [f32; 3]) {
        for (row, v) in self.transformation.m.iter_mut().zip(at) {
            row[3] = v;
        }
    }
    pub(crate) fn yaw(&mut self, yaw: f32) {
        self.transformation.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, 0., 0.);
    }
    fn height(&mut self, index: i64, z: f32) {
        if let Some(h) = self.fields.heights.get_mut(index as usize) {
            *h = z;
        }
    }
    fn footprint(&mut self, x: i64, y: i64, on: bool) {
        if let Some(cell) = self.fields.footprint.get_mut(x as usize).and_then(|r| r.get_mut(y as usize)) {
            *cell = on;
        }
    }
}
/// .rdata 0x446dc0: the four facing yaws (docks, robotic farm pieces)
const WALL_ROTATIONS: [f32; 4] = [0.0, std::f32::consts::PI, -std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2];
/// the footprint's row length (`heights` is 12 x 12)
const ROW: i64 = 12;

/// One sample of the terrain. Missing tiles and water are at sea level.
fn sample<H: GhostRecords + ?Sized>(
    h: &mut H,
    g: GhostId,
    index: i64,
    [x, y]: [i64; 2],
    space: bool,
) -> Option<TerrainType> {
    let terrain = h.terrain(x, y);
    let z = match terrain {
        None | Some(TerrainType::DEEP_WATER | TerrainType::SHALLOW_WATER) => 0.,
        Some(TerrainType::SPACE) if space => 0.,
        _ => h.terrain_height(x as i32, y as i32),
    };
    h.edit(g, |o| o.height(index, z));
    terrain
}

fn offset(size: i64) -> f32 {
    if size <= 1 {
        1.
    } else if size & 1 != 0 {
        (size as f32 * 0.5).ceil()
    } else {
        size as f32 * 0.5 + 0.5
    }
}

pub fn footprint_offset<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, sim_world: &crate::World) -> f32 {
    h.read_ghosts(|r| offset(r.placement(g).class.size), sim_world)
}

fn square(p: Placement) -> [i64; 4] {
    let [x, y] = p.tile.map(|v| v as f32);
    let d = offset(p.class.size);
    [x - d, y - d, x + d, y + d].map(|v| i64::from(v as i32))
}

fn paint(o: &mut GhostObj, [left, bottom, right, top]: [i64; 4], value: bool) {
    for i in left + 1..right {
        for j in bottom + 1..top {
            o.footprint(i - left - 1, j - bottom - 1, value);
        }
    }
}

pub fn fill_dock_square<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, sim_world: &mut crate::World) {
    let p = h.read_ghosts(|r| r.placement(g), sim_world);
    rim(h, g, p, true, sim_world);
}
pub fn fill_rim_square<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, sim_world: &mut crate::World) {
    let p = h.read_ghosts(|r| r.placement(g), sim_world);
    rim(h, g, p, false, sim_world);
}

/// Height sampling precedes each dock check. Publish the previous cell
/// before walking the next stretch of shoreline, stopping at live callbacks.
fn rim<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, p: Placement, space: bool, sim_world: &mut crate::World) {
    let sq = square(p);
    let [left, bottom, right, top] = sq;
    let mut border = 0;
    let mut valid = true;
    if space && p.class.kind == known::unit::B_SPACE_DOCK {
        valid = h.space_site_open(p, sim_world);
        if valid {
            border = 2;
            h.edit_ghosts(|r| r.edit(g, |o| paint(o, sq, true)), sim_world);
        }
    } else {
        let mut cells = (left..=right).flat_map(|x| (bottom..=top).map(move |y| [x, y]));
        let mut previous: Option<([i64; 2], bool)> = None;
        loop {
            let call = h.edit_ghosts(
                |r| {
                    if let Some(([i, j], cell)) = previous.take() {
                        r.edit(g, |o| o.footprint(i, j, cell));
                    }
                    for [x, y] in cells.by_ref() {
                        let terrain = sample(r, g, (x - left) * ROW + y - bottom, [x, y], space);
                        if x == left || x == right || y == bottom || y == top {
                            if terrain.is_some_and(|v| {
                                !matches!(
                                    v,
                                    TerrainType::DEEP_WATER
                                        | TerrainType::SHALLOW_WATER
                                        | TerrainType::CLIFF
                                        | TerrainType::SPACE
                                )
                            }) {
                                border += 1;
                            }
                        } else if terrain.is_some() {
                            return Some(([x, y], r.placement(g)));
                        } else {
                            r.edit(g, |o| o.footprint(x - left - 1, y - bottom - 1, false));
                            valid = false;
                        }
                    }
                    None
                },
                sim_world,
            );
            let Some(([x, y], live)) = call else {
                break;
            };
            let cell = h.can_place(live, p.position(), x as i32, y as i32, sim_world);
            valid &= cell;
            previous = Some(([x - left - 1, y - bottom - 1], cell));
        }
    }
    // Facing emits a note even when a short border later vetoes the site.
    let yaw = if valid && space {
        let now = h.read_ghosts(|r| r.placement(g), sim_world);
        if now.class.kind == known::unit::B_SPACE_DOCK {
            h.space_yaw(now.tile, sim_world)
        } else {
            WALL_ROTATIONS[h.facing(now.tile, false, sim_world)]
        }
    } else {
        0.
    };
    h.edit_ghosts(
        |r| {
            r.edit(g, |o| {
                if border < if space { 2 } else { 3 } {
                    paint(o, sq, false);
                    valid = false;
                }
                o.fields.can_place = valid;
                if space && valid {
                    o.yaw(yaw);
                }
            })
        },
        sim_world,
    );
}

pub fn update_footprint<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, sim_world: &mut crate::World) {
    h.edit_ghosts(
        |r| {
            let (p, can) = r.mining_site(g);
            r.edit(g, |o| {
                o.fields.can_place = can;
                paint(o, square(p), can);
            });
        },
        sim_world,
    )
}

pub fn fill_volcano_square<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, sim_world: &mut crate::World) {
    let p = h.read_ghosts(|r| r.placement(g), sim_world);
    plain(h, g, p, true, sim_world);
}

/// The extra row and column contribute heights and flags but never veto
/// placement. Volcano tests are entirely local. Ordinary sites can reenter
/// during CanPlace, so sample their height only after that call returns.
fn plain<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, p: Placement, volcano: bool, sim_world: &mut crate::World) {
    let size = p.class.size.max(1);
    let half = i64::from((size as f32 * 0.5) as i32);
    let [left, bottom] = p.tile.map(|v| i64::from(v) - half);
    let mut cells = (0..=size).flat_map(|i| (0..=size).map(move |j| [i, j]));
    let mut valid = true;
    let mut previous: Option<([i64; 2], bool)> = None;
    loop {
        let call = h.edit_ghosts(
            |r| loop {
                let ([i, j], allowed) = if let Some((at, result)) = previous.take() {
                    (at, Some(result))
                } else if let Some(at) = cells.next() {
                    (at, None)
                } else {
                    r.edit(g, |o| o.fields.can_place = valid);
                    return None;
                };
                let (x, y) = (left + i, bottom + j);
                let tile = [x as i32, y as i32];
                let index = i * ROW + j;
                let cell = if let Some(result) = allowed {
                    sample(r, g, index, [x, y], false);
                    result
                } else if r.terrain(x, y).is_none() {
                    r.edit(g, |o| o.height(index, 0.));
                    false
                } else if volcano {
                    let allowed = r.unblocked(g, tile[0], tile[1]);
                    sample(r, g, index, [x, y], false);
                    allowed && !r.edge(tile[0], tile[1]) && !r.volcano_blocked(g, tile)
                } else {
                    return Some(([i, j], tile, r.placement(g)));
                };
                r.edit(g, |o| o.footprint(i, j, cell));
                if i < size && j < size {
                    valid &= cell;
                }
            },
            sim_world,
        );
        let Some((at, [x, y], live)) = call else {
            return;
        };
        previous = Some((at, h.can_place(live, p.position(), x, y, sim_world)));
    }
}

pub fn fill_square<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, sim_world: &mut crate::World) {
    let p = h.read_ghosts(|r| r.placement(g), sim_world);
    match p.class.kind {
        _ if p.class.category == EEUnitCategory::kUnitCategoryMiningBuilding => update_footprint(h, g, sim_world),
        known::unit::B_DOCK | known::unit::B_NAVY_YARD => rim(h, g, p, false, sim_world),
        known::unit::B_SPACE_DOCK | known::unit::B_SPACE_TURRET | known::unit::W_ORBITAL_SPACE_STATION => {
            rim(h, g, p, true, sim_world)
        }
        known::unit::VOLCANO => plain(h, g, p, true, sim_world),
        _ => plain(h, g, p, false, sim_world),
    }
}

/// The cursor position is shared by successive parts, including the last
/// height when a snapped part falls outside the map.
pub fn preview_placement<H: GhostHost + ?Sized>(h: &mut H, sim_world: &mut crate::World) {
    if !h.in_view() || h.read_ghosts(|r| r.count(), sim_world) == 0 {
        h.changed(false);
        return;
    }
    h.changed(true);
    let (on_map, position) = h.ground(sim_world);
    preview_position(h, on_map, position, sim_world);
}

/// The same placement pass for a ground point already picked by the host.
pub fn preview_position<H: GhostHost + ?Sized>(
    h: &mut H,
    on_map: bool,
    mut position: [f32; 3],
    sim_world: &mut crate::World,
) {
    let [x, y, _] = position.map(|v| v as i32);
    let mut direction = 0;
    let mut i = 0;
    // The previous part may have invoked a placement callback.
    while let Some((count, g, initial, half)) = h.edit_ghosts(
        |r| {
            let (count, [Some(g)]) = r.parts(i) else { return None };
            r.edit(g, |o| o.tile(x, y));
            let initial = r.placement(g);
            let half = (initial.class.kind == known::unit::B_AIRPORT)
                .then(|| (r.class(known::unit::B_AIRPORT).size / 2) as i32);
            Some((count, g, initial, half))
        },
        sim_world,
    ) {
        if let Some(half) = half {
            direction = h.facing([x.wrapping_sub(half), y.wrapping_sub(half)], true, sim_world);
        }
        let c = h.edit_ghosts(
            |h| {
                match initial.class.kind {
                    known::unit::B_AIRPORT => {
                        if let Some(&angle) = WALL_ROTATIONS.get(direction) {
                            h.edit(g, |o| o.yaw(angle));
                        }
                    }
                    known::unit::B_AIRPORT_RUNWAY => {
                        let d = ((initial.class.size as u32).wrapping_mul(i as u32) as f32) as i32;
                        h.edit(g, |o| match direction {
                            0 => o.fields.tile_y = y.wrapping_add(d),
                            1 => o.fields.tile_y = y.wrapping_sub(d),
                            2 => o.fields.tile_x = x.wrapping_add(d),
                            3 => o.fields.tile_x = x.wrapping_sub(d),
                            _ => {}
                        });
                    }
                    _ if initial.class.has_role(ee_data::unit_roles::Role::Farm) && count != 1 => {
                        let [tx, ty] = h.farm_slot(initial.tile, i as i32);
                        h.edit(g, |o| o.tile(tx, ty));
                    }
                    _ => {}
                }
                let p = h.placement(g);
                let c = p.class;
                if (c.size > 1 || h.land_building(c) || (c.kind != known::unit::PATHPOINT && !c.complex)) && on_map {
                    let [tx, ty] = p.tile;
                    let d = if c.size & 1 == 0 { 0. } else { 0.5 };
                    position[0] = tx as f32 + d;
                    position[1] = ty as f32 + d;
                    if h.terrain(tx.into(), ty.into()).is_some() {
                        position[2] = h.mesh_height(position[0], position[1]);
                        if position[2] < 0. {
                            position[2] = 0.;
                        }
                    }
                }
                h.edit(g, |o| {
                    o.position(position);
                    if !on_map {
                        o.fields.can_place = false;
                    }
                });
                if !on_map {
                    h.locate(g, position);
                }
                c
            },
            sim_world,
        );
        if on_map {
            if c.kind == known::unit::B_AIRPORT_RUNWAY {
                // Each prior part triggers its own placement callback in order.
                for j in 0..i {
                    if h.edit_ghosts(
                        |r| {
                            r.edit(g, |o| o.fields.can_place = true);
                            if !r.placeable_at(j) {
                                r.edit(g, |o| o.fields.can_place = false);
                            }
                            r.placement(g).placeable
                        },
                        sim_world,
                    ) {
                        fill_square(h, g, sim_world);
                    }
                }
            } else {
                fill_square(h, g, sim_world);
            }
            h.edit_ghosts(
                |r| {
                    if c.kind == known::unit::B_AIRPORT_RUNWAY && !r.placement(g).placeable {
                        for k in 0..i {
                            if let Some(other) = r.at(k) {
                                r.edit(other, |o| o.fields.can_place = false);
                            }
                        }
                    }
                    r.locate(g, position);
                },
                sim_world,
            );
            if h.has_judge(sim_world) {
                judge_ghost(h, g, i, sim_world);
            }
        }
        i += 1;
    }
}

/// Takes the host's word on the ghost `g`, the `i`th. A runway that is refused refuses the airport's other parts, and
/// one off the map stays refused.
fn judge_ghost<H: GhostHost + ?Sized>(h: &mut H, g: GhostId, i: usize, sim_world: &mut crate::World) {
    let placement = h.read_ghosts(|r| r.placement(g), sim_world);
    let placeable = h.judge(placement, sim_world);
    h.edit_ghosts(
        |r| {
            let Placement { class, tile: [x, y], .. } = r.placement(g);
            if !placeable && class.kind == known::unit::B_AIRPORT_RUNWAY {
                for k in 0..i {
                    if let Some(other) = r.at(k) {
                        r.edit(other, |o| o.fields.can_place = false);
                    }
                }
            }
            let is_on_map = r.terrain(x.into(), y.into()).is_some();
            r.edit(g, |o| o.fields.can_place = placeable && is_on_map);
        },
        sim_world,
    );
}

/// Turn and place the three pieces in centre, left, right order. The centre
/// tests the cursor's tile for water, the others test their own tiles.
pub fn preview_gate<H: GhostHost + ?Sized>(h: &mut H, direction: &mut i64, sim_world: &mut crate::World) {
    if !h.in_view() {
        h.changed(false);
        return;
    }
    h.changed(true);
    let unit = h.pick(sim_world);
    let tile = unit
        .and_then(|unit| h.read_ghosts(|r| r.wall(unit), sim_world))
        .map_or_else(|| h.cursor_tile(sim_world), |w| w.tile);
    if let Some(unit) = unit {
        h.release(unit, sim_world);
    }
    h.edit_ghosts(|r| place_gate(r, tile, direction), sim_world);
}

fn place_gate(h: &mut impl GhostRecords, tile: [i32; 2], direction: &mut i64) {
    if let Some(site) = h.gate_site(tile, *direction) {
        place_gate_on(h, tile, direction, site);
    }
}

/// The viewer holds the highlight separately from the wall record.
pub fn preview_marked_gate(h: &mut impl GhostRecords, tile: [i32; 2], direction: u32) {
    let mut direction = i64::from(direction);
    if let Some(mut site) = h.gate_site(tile, direction) {
        site.marked = Some(direction);
        place_gate_on(h, tile, &mut direction, site);
    }
}

fn place_gate_on(
    h: &mut impl GhostRecords,
    tile: [i32; 2],
    direction: &mut i64,
    GateSite { ghosts: [left, middle, right], marked, points }: GateSite,
) {
    if let Some(d) = marked {
        *direction = d;
    }
    for (g, part) in [(middle, 2), (left, 0), (right, 4)] {
        let Some(g) = g else { continue };
        h.turn_gate(g, *direction as i32, part as i32);
        let [tx, ty] = points[part];
        h.edit(g, |o| o.tile(tx, ty));
        let at = h.placement(g).tile;
        let [fx, fy] = at.map(|v| v as f32 + 0.5);
        let [wx, wy] = if part == 2 { tile } else { at };
        let z = match h.terrain(wx.into(), wy.into()) {
            None | Some(TerrainType::DEEP_WATER | TerrainType::SHALLOW_WATER) => 0.,
            _ => h.mesh_height(fx, fy),
        };
        h.edit(g, |o| o.position([fx, fy, z]));
        let [sx, sy] = at.map(i64::from);
        for i in 0..2 {
            for j in 0..2 {
                if h.terrain(sx + i, sy + j).is_some() {
                    sample(h, g, i * ROW + j, [sx + i, sy + j], false);
                }
            }
        }
        h.edit(g, |o| {
            o.fields.can_place = marked.is_some();
            o.footprint(0, 0, marked.is_some());
        });
    }
}
#[cfg(test)]
#[path = "ghost_body_tests.rs"]
pub(crate) mod tests;
