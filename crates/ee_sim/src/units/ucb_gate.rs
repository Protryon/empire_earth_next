//! Gate building, replacement and placement. Tile and unit lists belong to the
//! current query, including nested fits during an editor highlight pass.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
#[cfg(test)]
use ee_base::math::um::floor;

use super::unit_queries::UnitQueries;

/// A gate is built for the player named in the record, independently of
/// the sender's network slot. Both AI and network commands use this layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateOrder {
    pub tile: [i32; 2],
    pub player: i32,
    pub technology: i32,
    pub direction: i32,
}

/// Numeric values identify the animation and UCBD capture slots. The chain
/// traverses them in a different order from replacement and rotation.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GatePart {
    FirstPost = 0,
    FirstDoor = 1,
    Head = 2,
    SecondDoor = 3,
    SecondPost = 4,
}

impl GatePart {
    const ACROSS: [Self; 5] = [Self::FirstPost, Self::FirstDoor, Self::Head, Self::SecondDoor, Self::SecondPost];
    const CHAIN: [Self; 5] = [Self::SecondPost, Self::FirstPost, Self::SecondDoor, Self::FirstDoor, Self::Head];
}

/// Every build has exactly five slots. A destroyed part leaves its slot empty.
#[derive(Default)]
struct GatePieces([Option<UnitHandle>; 5]);

impl std::ops::Index<GatePart> for GatePieces {
    type Output = Option<UnitHandle>;

    fn index(&self, part: GatePart) -> &Option<UnitHandle> {
        &self.0[part as usize]
    }
}

impl std::ops::IndexMut<GatePart> for GatePieces {
    fn index_mut(&mut self, part: GatePart) -> &mut Option<UnitHandle> {
        &mut self.0[part as usize]
    }
}

const ACTION_IDLE: u32 = 5000;
const ACTION_CLOSED: u32 = 15001;
/// a slow request's speed (`SpaceBuildingHasArrived`)
#[cfg(test)]
const ARRIVED_SPEED: f32 = 0.05;

#[derive(Clone, Copy)]
pub struct GatePlan {
    pub player: Option<PlayerHandle>,
    pub class: Option<UnitClassHandle>,
}
#[derive(Clone, Copy)]
pub enum WallFacing {
    Turned(u32),
    Highlight(u32),
    Clear,
}

impl WallFacing {
    /// Turning addresses the piece itself. Highlighting starts with a wall
    /// record and must follow its live complex link before changing colour.
    pub(super) fn apply(self, step: crate::units::step::UnitStep<'_>) -> Option<()> {
        let units = step.world.units_mut();
        let (tinted, direction) = match self {
            Self::Turned(direction) => {
                units.get_mut(step.key?)?.complex.mGateDirection = direction;
                return Some(());
            }
            Self::Clear => (false, 0),
            Self::Highlight(direction) => (true, direction),
        };
        let linked = units.get(step.key?)?.unit.mComplexUnit?;
        let c = &mut units.get_mut(linked)?.complex;
        if tinted && c.mIsTinted {
            return Some(());
        }
        let component = if tinted { 0. } else { 1. };
        c.mColor = ee_base::math::types::GeColor { red: component, green: 1., blue: component };
        c.mIsTinted = tinted;
        c.mGateDirection = direction;
        Some(())
    }
}

/// A gate survey uses one borrowed map and unit table. Construction can
/// invoke replacement callbacks only after this read has ended.
pub(super) trait GateSite {
    fn gate_tiles(&mut self, tile: [i32; 2], direction: i32) -> Vec<[i32; 2]>;
    fn on_tiles(
        &mut self,
        tiles: &[[i32; 2]],
        kind: Option<i32>,
        units: &mut Vec<UnitHandle>,
        sim_world: &crate::World,
    );
    fn level(&mut self, tiles: &[[i32; 2]]) -> bool;
    fn wall_type(&mut self, unit: Option<UnitHandle>) -> Option<u32>;
    fn all_built_alive(&mut self, units: &[UnitHandle]) -> bool;
}

fn walls_on_site(
    h: &mut impl GateSite,
    tile: [i32; 2],
    direction: i32,
    sim_world: &crate::World,
) -> Vec<(Option<UnitHandle>, u32)> {
    let tiles = h.gate_tiles(tile, direction);
    let mut candidates = Vec::new();
    h.on_tiles(&tiles, None, &mut candidates, sim_world);
    candidates.into_iter().map(Some).filter_map(|u| h.wall_type(u).map(|kind| (u, kind))).collect()
}

pub struct GateSurvey {
    plan: GatePlan,
    walls: Vec<(Option<UnitHandle>, u32)>,
}

pub trait GateConstruction: GateHost {
    fn survey(&mut self, order: GateOrder, sim_world: &crate::World) -> Option<GateSurvey>;
    fn player_walls(&mut self, kind: i32, player: Option<PlayerHandle>, sim_world: &crate::World) -> Vec<UnitHandle>;
    fn created(&mut self, building: UnitQueries, sim_world: &mut crate::World);
    fn close_head(&mut self, building: UnitQueries, sim_world: &mut crate::World);
    fn complete_space(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn posts(&mut self, pieces: [Option<UnitHandle>; 2], sim_world: &crate::World) -> [([f32; 3], f32); 2];
    fn place_post(&mut self, piece: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World);
    fn set_health(&mut self, piece: Option<UnitHandle>, health: f32, sim_world: &mut crate::World);
    fn fits(
        &mut self,
        tile: [i32; 2],
        direction: i32,
        kind: u32,
        units: &mut Vec<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool;
}

pub trait GateHost {
    fn wall_replacement(&mut self, unit: Option<UnitHandle>, plan: GatePlan, sim_world: &crate::World) -> (f32, u32);
    fn rotate(&mut self, piece: Option<UnitHandle>, direction: i32, part: GatePart, sim_world: &mut crate::World);
    fn link_parts(&mut self, a: Option<UnitHandle>, b: Option<UnitHandle>, sim_world: &mut crate::World);
    fn start(&mut self, piece: Option<UnitHandle>, action: u32, sim_world: &mut crate::World);
    fn replacement(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> (Option<UnitClassHandle>, i32);
    #[cfg(test)]
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    fn child(
        &mut self,
        gate: UnitQueries,
        replacement: Option<UnitHandle>,
        part: GatePart,
        sim_world: &crate::World,
    ) -> Option<(Option<UnitHandle>, u32)>;
    fn start_door(&mut self, piece: Option<UnitHandle>, gate: Option<UnitHandle>, sim_world: &mut crate::World);
    fn tile(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [i32; 2];
    fn face(&mut self, unit: Option<UnitHandle>, facing: WallFacing, sim_world: &mut crate::World);
    fn clear_faces(&mut self, walls: &[UnitHandle], sim_world: &mut crate::World) {
        for &u in walls {
            self.face(Some(u), WallFacing::Clear, sim_world);
        }
    }
    fn highlighted_on(&mut self, tile: [i32; 2], sim_world: &crate::World) -> Option<u32>;
    #[cfg(not(test))]
    fn is_head(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    #[cfg(test)]
    fn is_head(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        self.previous(unit).is_none() && self.next(unit).is_some()
    }
    #[cfg(test)]
    fn previous(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    #[cfg(test)]
    fn next(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    #[cfg(test)]
    fn append_part(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        corners: i32,
        out: &mut Vec<[i32; 2]>,
    );
    #[cfg(test)]
    fn sinking(&mut self, unit: Option<UnitHandle>) -> bool;
    #[cfg(test)]
    fn waypoint(&mut self, unit: Option<UnitHandle>) -> [f32; 3];
}

/// The five pieces linked post 4, post 0, door 3, door 1, gate 2
/// (a missing piece's two links skipped: `gate_replaced`'s divergence; `build_gate` always has five)
fn link<H: GateHost + ?Sized>(h: &mut H, p: &GatePieces, sim_world: &mut crate::World) {
    let chain = GatePart::CHAIN.map(|part| p[part]);
    for &[a, b] in chain.array_windows::<2>() {
        if a.is_some() && b.is_some() {
            h.link_parts(a, b, sim_world);
        }
    }
}

/// `EEBuildGate(tile, player, technology, direction)`: the five wall pieces across a tile turned into a closed gate
/// of the technology's class for a player (the weakest wall's health, the posts on the lower ground); the energy
/// wall once space gates are available.
fn build_gate<H: GateConstruction + ?Sized>(
    h: &mut H,
    order: GateOrder,
    mut replace: impl FnMut(&mut H, crate::units::uu_body::Replacement, &mut crate::World) -> Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<(GatePlan, Option<UnitHandle>)> {
    let GateSurvey { plan, walls } = h.survey(order, sim_world)?;
    let mut health = 1.0f32;
    let mut gate = GatePieces::default();
    let walls = walls.first_chunk::<5>()?;
    for (part, &(wall, _)) in GatePart::ACROSS.into_iter().zip(walls) {
        let (ratio, id) = h.wall_replacement(wall, plan, sim_world);
        if health >= ratio {
            health = ratio;
        }
        let piece = replace(
            h,
            crate::units::uu_body::Replacement { unit: wall, player: i64::from(id), class: plan.class },
            sim_world,
        );
        h.rotate(piece, order.direction, part, sim_world);
        gate[part] = piece;
    }
    let [(mut post4, z4), (mut post0, z0)] =
        h.posts([gate[GatePart::SecondPost], gate[GatePart::FirstPost]], sim_world);
    // `min(a, b)`: the macro's `a < b ? a : b`
    let z = if z4 < z0 { z4 } else { z0 };
    post4[2] = z;
    post0[2] = z;
    h.place_post(gate[GatePart::SecondPost], post4, sim_world);
    h.place_post(gate[GatePart::FirstPost], post0, sim_world);
    link(h, &gate, sim_world);
    for part in GatePart::CHAIN {
        let action = match part {
            GatePart::FirstPost | GatePart::SecondPost => ACTION_IDLE,
            GatePart::FirstDoor | GatePart::Head | GatePart::SecondDoor => ACTION_CLOSED,
        };
        h.start(gate[part], action, sim_world);
    }
    h.set_health(gate[GatePart::Head], health, sim_world);
    Some((plan, gate[GatePart::Head]))
}

/// `GateGateReplaced(gate, unit)`: the other four pieces of a gate whose gate piece was replaced (new owner and
/// class), turned and relinked; the posts idle, the doors on the new gate piece's action.
///
/// A deliberate divergence from the original (EEUCGate::GateReplaced, 0x6104ef): a piece that is gone
/// (`GetPart` null: a post or door destroyed while the gate piece lived) is skipped, with its links and its
/// action, where the original replaced the null unit and faulted (the transport capture's seed 7 at about 4,450
/// game s, an epoch's unit replacement on such a gate). On a broken chain `GetPart` can also answer the gate
/// piece itself or a piece already taken (the last linked part's previous part is then the gate): those are
/// skipped too, and a replacement inside a replacement (a piece left without a previous part looks like a gate
/// head to `EEReplaceUnit`) does nothing, where both recursed until the stack overflowed. A gate with all five
/// pieces is unchanged.
fn gate_replaced<H: GateHost + ?Sized>(
    h: &mut H,
    gate: UnitQueries,
    unit: Option<UnitHandle>,
    mut replace_child: impl FnMut(&mut H, crate::units::uu_body::Replacement, &mut crate::World) -> Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let mut taken: Vec<Option<UnitHandle>> = Vec::with_capacity(4);
    let (new_class, direction) = h.replacement(unit, sim_world);
    let mut pieces = GatePieces::default();
    pieces[GatePart::Head] = unit;
    for part in GatePart::ACROSS {
        if part == GatePart::Head {
            continue;
        }
        let Some((old, id)) = h.child(gate, unit, part, sim_world) else {
            continue;
        };
        if taken.contains(&old) {
            continue;
        }
        taken.push(old);
        let piece = replace_child(
            h,
            crate::units::uu_body::Replacement { unit: old, player: i64::from(id), class: new_class },
            sim_world,
        );
        h.rotate(piece, direction, part, sim_world);
        pieces[part] = piece;
    }
    link(h, &pieces, sim_world);
    let mut start = |h: &mut H, piece: Option<UnitHandle>, action: u32| {
        if piece.is_some() {
            h.start(piece, action, sim_world);
        }
    };
    start(h, pieces[GatePart::SecondPost], ACTION_IDLE);
    start(h, pieces[GatePart::FirstPost], ACTION_IDLE);
    for door in [pieces[GatePart::SecondDoor], pieces[GatePart::FirstDoor]] {
        if door.is_some() {
            h.start_door(door, pieces[GatePart::Head], sim_world);
        }
    }
}

/// `EEDoesWallGateFit(tile, direction, unit type, out)`: five built, living walls of the type on level tiles across
/// the tile (else `out` emptied).
pub(super) fn wall_gate_fit<H: GateSite + ?Sized>(
    h: &mut H,
    tile: [i32; 2],
    direction: i32,
    kind: i32,
    out: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    let tiles = h.gate_tiles(tile, direction);
    h.on_tiles(&tiles, Some(kind), out, sim_world);
    if h.all_built_alive(out) && out.len() == 5 {
        // The original keeps the five walls when only the level check fails.
        h.level(&tiles)
    } else {
        out.clear();
        false
    }
}

/// `EEClearGateHighlights(player, unit type)`: the normal colour back on the player's walls of a type, their gate
/// direction cleared.
pub fn clear_gate_highlights<H: GateConstruction + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    kind: i64,
    sim_world: &mut crate::World,
) {
    let walls = h.player_walls(kind as i32, player, sim_world);
    if !walls.is_empty() {
        h.clear_faces(&walls, sim_world);
    }
}

/// `EEHighlightGateWalls(player, unit type)`: the middle wall of a gate line through each of the player's walls of a
/// type highlighted when one or three of the four directions fit (the first fitting direction's).
pub fn highlight_gate_walls<H: GateConstruction + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    kind: i64,
    sim_world: &mut crate::World,
) {
    clear_gate_highlights(&mut *h, player, kind, sim_world);
    for u in h.player_walls(kind as i32, player, sim_world) {
        let mut sides: [Vec<UnitHandle>; 4] = Default::default();
        let fits: [bool; 4] = std::array::from_fn(|d| {
            let tile = h.tile(Some(u), sim_world);
            h.fits(tile, d as i32 + 1, kind as u32, &mut sides[d], sim_world)
        });
        if fits[0] ^ fits[1] ^ fits[2] ^ fits[3] {
            if let Some(d) = fits.iter().position(|&f| f) {
                let side = &sides[d];
                let n = side.len();
                let middle = if n.is_multiple_of(2) { n / 2 - 1 } else { n / 2 };
                h.face(Some(side[middle]), WallFacing::Highlight(d as u32 + 1), sim_world);
            }
        }
    }
}

/// `EEFindGateWall(tile, direction)`: a highlighted living wall on the tile that can take a gate, its direction.
pub fn find_gate_wall<H: GateHost + ?Sized>(h: &mut H, tile: [i32; 2], sim_world: &crate::World) -> Option<i64> {
    h.highlighted_on(tile, sim_world).map(i64::from)
}

/// `FindNearestTargetBuilding(unit)`: the first living targetable land building in rings 1..19 around the unit's
/// tile.
pub(super) fn nearest_target_building(world: &crate::World, unit: Option<UnitHandle>) -> Option<UnitHandle> {
    use super::rec;
    let [x, y] = rec::unit_in(world, unit).map_or([0, 0], |u| [u.rts.mTileX, u.rts.mTileY]);
    let map = rec::MapSource::Active(0).select(world);
    search_rings(|radius| {
        #[cfg(test)]
        let tiles = super::uu_tiles::square_ring_tiles(x, y, radius);
        #[cfg(not(test))]
        let tiles = super::uu_ffi::square_ring_tiles(world, x, y, radius);
        tiles.into_iter().find_map(|[i, j]| {
            map?.tile(i.into(), j.into())?.units().iter().copied().find(|&unit| targetable_building(world, Some(unit)))
        })
    })
}

fn search_rings(find: impl FnMut(i32) -> Option<UnitHandle>) -> Option<UnitHandle> {
    (1..0x14).find_map(find)
}

fn targetable_building(world: &crate::World, unit: Option<UnitHandle>) -> bool {
    let Some(view) = crate::world::UnitView::from_world_handle(world, unit) else { return false };
    let Some(class) = view.class_in(world) else { return false };
    view.hit_points() > 0
        && super::cls_dispatch::is_land_building(class.category() as usize)
        && crate::combat::leaves::targetable(&super::uh_body::targetable_input(world, 0, class))
}

/// `GateGetSurroundingTiles(unit, out, corners, append)`: the footprint tiles of every gate piece not left out,
/// sorted and unique.
#[cfg(test)]
pub fn gate_surrounding<H: GateHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    out: &mut Vec<[i32; 2]>,
    corners: i64,
    append: bool,
) {
    if !append {
        out.clear();
    }
    let mut piece = h.complex(unit);
    loop {
        let previous = h.previous(piece);
        if previous.is_none() {
            break;
        }
        piece = previous;
    }
    while piece.is_some() {
        h.append_part(class, piece, corners as i32, out);
        piece = h.next(piece);
    }
    sort_surrounding(out);
}

fn sort_surrounding(out: &mut Vec<[i32; 2]>) {
    crate::units::msvc_sort::sort_by(out, |p, q| p[1] < q[1] || (p[1] == q[1] && p[0] > q[0]));
    out.dedup();
}

/// `GateUnitCreated(unit)`: a building's set-up; the chain's first piece starts closed.
pub(super) fn gate_unit_created<H: GateConstruction + ?Sized>(
    h: &mut H,
    building: UnitQueries,
    sim_world: &mut crate::World,
) {
    h.created(building, sim_world);
    if h.is_head(building.unit, sim_world) {
        h.close_head(building, sim_world);
    }
}

/// A space building enters play fully built after normal setup.
pub(super) fn space_unit_created<H: GateConstruction + ?Sized>(
    h: &mut H,
    building: UnitQueries,
    sim_world: &mut crate::World,
) {
    h.created(building, sim_world);
    h.complete_space(building.unit, sim_world);
}

/// `SpaceBuildingHasArrived(unit, value)`: already sinking, a slow request, or at the next waypoint's tile.
#[cfg(test)]
pub fn space_arrived<H: GateHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    value: f32,
    sim_world: &crate::World,
) -> bool {
    if h.sinking(unit) || value <= ARRIVED_SPEED {
        return true;
    }
    let p = h.waypoint(unit);
    h.tile(unit, sim_world) == [floor(p[0]) as i32, floor(p[1]) as i32]
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::cu_body::game::Game;
    use crate::units::{
        cu_body, cu_misc, eu_body, rec, tech_cases, u12a_small, uc_rest, ucb_release, uck_dispatch, uck_kinds,
        ucn_noted, unit_geom, uu_ffi,
    };
    pub struct OwnedGate<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);
    impl OwnedGate<'_> {
        fn inspect_unit<R>(
            &self,
            unit: Option<UnitHandle>,
            f: impl FnOnce(&crate::World, &crate::world::UnitView<'_>) -> R,
            sim_world: &crate::World,
        ) -> Option<R> {
            UnitQueries { unit, class: None }.inspect_target_for(
                self.0,
                |t| t.view().map(|u| f(t.world, &u)),
                sim_world,
            )
        }
    }

    pub(crate) fn collect_surrounding(
        world: &crate::World,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        corners: i32,
        append: bool,
        tiles: &mut Vec<[i32; 2]>,
    ) {
        if !append {
            tiles.clear();
        }
        for piece in uc_rest::linked_parts(world, unit) {
            let part = piece.as_handle();
            if !uck_dispatch::part_left_out_in(world, class, UnitHandle::from_u64(part)) {
                uc_rest::game::base_ring(world, (class, UnitHandle::from_u64(part)), corners, true, tiles);
            }
        }
        sort_surrounding(tiles);
    }

    /// Replace the five wall pieces in order, synchronously issuing any inputs
    /// before measuring and turning the next one.
    impl GateOrder {
        pub fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
            let mut host = OwnedGate(owner);
            let Some((GatePlan { player, class }, gate)) = build_gate(
                &mut host,
                self,
                |_, request, sim_world| crate::units::uu_body::game::replace_for_owner(owner, request, sim_world),
                sim_world,
            ) else {
                return;
            };
            use crate::units::player::PlayerQuery;
            let space_gates = |sim_world: &crate::World, phase: tech_cases::GateResearch| {
                UnitQueries { unit: gate, class }.inspect_link_for(
                    owner,
                    |world, unit| {
                        let node = phase.read(world, player)?;
                        Some(
                            tech_cases::space_gates(world, node, class)
                                .then(|| world.units().handle_of_opt(unit.and_then(|u| u.unit.mComplexUnit))),
                        )
                    },
                    sim_world,
                )
            };
            let space = space_gates(sim_world, tech_cases::GateResearch::BeforePlacement).unwrap_or_else(|| {
                crate::units::placement::flush_in(owner, sim_world);
                if let Some(player) = player {
                    crate::units::player_units::add_pending_units(owner, player, false, true, sim_world);
                    crate::units::player_roster::remove_killed_units(owner, player, sim_world);
                }
                space_gates(sim_world, tech_cases::GateResearch::AfterPlacement).expect("gate research after placement")
            });
            if let Some(complex) = space {
                crate::units::uu_body::space_energy_wall(
                    &mut crate::units::uu_body::game::Game::for_owner(owner),
                    UnitHandle::from_u64(complex),
                    true,
                    sim_world,
                );
            }
        }
    }

    /// Child replacements share the parent conversion's command sink. Resolve
    /// the class before replacing any parts, outside the world borrow.
    pub(crate) fn on_replaced(
        owner: &dyn crate::world::game_hooks::GameWorld,
        gate: UnitQueries,
        unit: Option<UnitHandle>,
        mut replace_child: impl FnMut(crate::units::uu_body::Replacement, &mut crate::World) -> Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        gate_replaced(
            &mut OwnedGate(owner),
            gate,
            unit,
            |_, request, sim_world| replace_child(request, sim_world),
            sim_world,
        );
    }

    /// The nested fit body has its own tile lists. Only the selected walls
    /// cross the call boundary, including any incoming contents for tracing.
    impl GateSite for crate::units::uu_cases::View<'_> {
        fn gate_tiles(&mut self, [x, y]: [i32; 2], direction: i32) -> Vec<[i32; 2]> {
            let mut tiles = Vec::new();
            ucn_noted::wall_gate_tiles_into(self.0, x, y, direction, &mut tiles);
            tiles
        }
        fn on_tiles(
            &mut self,
            tiles: &[[i32; 2]],
            kind: Option<i32>,
            units: &mut Vec<UnitHandle>,
            sim_world: &crate::World,
        ) {
            let mut found = Vec::new();
            if let Some(kind) = kind {
                uu_ffi::units_of_type_on_tiles_in(self, tiles, kind, &mut found, sim_world);
            } else {
                uu_ffi::units_on_tiles(self, tiles, &mut found, sim_world);
            }
            units.extend(UnitHandle::list(found));
        }
        fn level(&mut self, tiles: &[[i32; 2]]) -> bool {
            ucn_noted::tiles_level_in(self.0, tiles)
        }
        fn wall_type(&mut self, unit: Option<UnitHandle>) -> Option<u32> {
            let class = crate::world::UnitView::from_world_handle(self.0, unit)?.class_in(self.0)?;
            class.wall().then(|| class.unit_type() as u32)
        }
        fn all_built_alive(&mut self, units: &[UnitHandle]) -> bool {
            units.iter().all(|&unit| {
                crate::world::UnitView::from_world_handle(self.0, unit)
                    .is_some_and(|u| u.complex_unit_in(self.0).is_some_and(|c| c.is_built()) && u.hit_points() > 0)
            })
        }
    }
    impl GateConstruction for OwnedGate<'_> {
        fn survey(
            &mut self,
            GateOrder { tile, direction, player: index, technology }: GateOrder,
            sim_world: &crate::World,
        ) -> Option<GateSurvey> {
            crate::units::uu_cases::read_records_in(
                self.0,
                |reader| {
                    let plan = tech_cases::gate_plan(reader.0, index, technology);
                    let walls = walls_on_site(reader, tile, direction, sim_world);
                    let &(_, kind) = walls.first()?;
                    ucn_noted::wall_gate_fit_in(reader, tile, direction, kind, &mut Vec::new(), sim_world)
                        .then_some(GateSurvey { plan, walls })
                },
                sim_world,
            )
        }
        fn player_walls(
            &mut self,
            kind: i32,
            player: Option<PlayerHandle>,
            sim_world: &crate::World,
        ) -> Vec<UnitHandle> {
            let mut out = Vec::new();
            uu_ffi::units_of_player(self.0, kind, uu_ffi::PlayerSource::WallOwner(player), &mut out, sim_world);
            UnitHandle::list(out)
        }
        fn created(&mut self, UnitQueries { class, unit }: UnitQueries, sim_world: &mut crate::World) {
            ucb_release::unit_created(&mut crate::units::uc_body::game::Game::for_owner(self.0), class, unit, sim_world)
        }
        fn close_head(&mut self, UnitQueries { class, unit }: UnitQueries, sim_world: &mut crate::World) {
            cu_body::start_action(&mut Game::for_owner(self.0), unit, i64::from(ACTION_CLOSED), sim_world);
            uck_kinds::game::action_for_owner(self.0, class, unit, sim_world);
        }
        fn complete_space(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            cu_body::game::complete_building(self.0, unit, false, sim_world);
        }
        fn posts(&mut self, pieces: [Option<UnitHandle>; 2], sim_world: &crate::World) -> [([f32; 3], f32); 2] {
            rec::MapSource::Order
                .read(
                    self.0,
                    |world, map| {
                        let points = pieces.map(|piece| {
                            unit_geom::position_of_in(world, rec::UnitKey::ComplexOf(UnitHandle::opt_u64(piece)))
                        });
                        points.map(|p| (p, map.terrain.mesh_z(p[0], p[1])))
                    },
                    sim_world,
                )
                .expect("terrain map")
        }
        fn place_post(&mut self, piece: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World) {
            let complex = rec::with_unit_in(
                self.0,
                rec::UnitKey::ComplexOf(UnitHandle::opt_u64(piece)),
                crate::world::Unit::key,
                sim_world,
            )
            .flatten();
            u12a_small::game::cu_set_location(self.0, complex, point[0], point[1], point[2], true, sim_world);
        }
        fn set_health(&mut self, piece: Option<UnitHandle>, health: f32, sim_world: &mut crate::World) {
            if let Some(max) =
                self.inspect_unit(piece, |_, u| u.stats().map(|s| s.max_hit_points()), sim_world).flatten()
            {
                let hp = ee_base::math::um::rint((max as i32 as f32) * health) as i32 as i64;
                eu_body::game::set_hit_points_in(self.0, UnitHandle::opt_u64(piece), hp, sim_world);
            }
        }
        fn fits(
            &mut self,
            [x, y]: [i32; 2],
            direction: i32,
            kind: u32,
            units: &mut Vec<UnitHandle>,
            sim_world: &crate::World,
        ) -> bool {
            crate::units::ucn_noted::wall_gate_fit(self.0, [x, y], direction, kind, units, sim_world)
        }
    }

    impl GateHost for OwnedGate<'_> {
        fn wall_replacement(
            &mut self,
            unit: Option<UnitHandle>,
            plan: GatePlan,
            sim_world: &crate::World,
        ) -> (f32, u32) {
            UnitQueries { unit, class: plan.class }.inspect_target_for(
                self.0,
                |target| {
                    let world = target.world;
                    let ratio = target
                        .view()
                        .and_then(|u| Some(u.hit_points() as i32 as f32 / u.stats()?.max_hit_points() as i32 as f32))
                        .unwrap_or(0.);
                    (ratio, world.player_by_handle(plan.player).map_or(0, crate::world::Player::raw_id))
                },
                sim_world,
            )
        }
        fn rotate(&mut self, piece: Option<UnitHandle>, direction: i32, part: GatePart, sim_world: &mut crate::World) {
            let (t, action) = UnitQueries { unit: piece, class: None }.inspect_link_for(
                self.0,
                |world, unit| {
                    let mut t = unit
                        .map(|u| u.physical_model.location)
                        .unwrap_or(ee_base::math::types::GeTransformation::IDENTITY);
                    let action = ucn_noted::turn_gate_part(world, &mut t, direction, part as i32);
                    (t, action)
                },
                sim_world,
            );
            u12a_small::game::set_transformation_of(self.0, piece, &t.m, true, sim_world);
            cu_body::set_animation(&mut Game::for_owner(self.0), piece, action.into(), -1, false, sim_world);
            self.face(piece, WallFacing::Turned(direction as u32), sim_world);
        }
        fn link_parts(&mut self, a: Option<UnitHandle>, b: Option<UnitHandle>, sim_world: &mut crate::World) {
            // Resolve both generations before link_part can release an old part.
            let (piece, previous) = UnitQueries { unit: a, class: None }.inspect_link_for(
                self.0,
                |world, first| {
                    let piece = world.units().handle_of_opt(first.and_then(|u| u.unit.mComplexUnit));
                    let previous = rec::UnitKey::ComplexOf(UnitHandle::opt_u64(b))
                        .resolve(world)
                        .map_or(0, |(_, u)| u.as_handle());
                    (piece, previous)
                },
                sim_world,
            );
            cu_misc::link_part(
                &mut Game::for_owner(self.0),
                UnitHandle::from_u64(piece),
                UnitHandle::from_u64(previous),
                sim_world,
            );
        }
        fn start(&mut self, piece: Option<UnitHandle>, action: u32, sim_world: &mut crate::World) {
            let complex = rec::with_unit_in(
                self.0,
                rec::UnitKey::ComplexOf(UnitHandle::opt_u64(piece)),
                crate::world::Unit::as_handle,
                sim_world,
            )
            .unwrap_or_default();
            cu_body::start_action(
                &mut Game::for_owner(self.0),
                UnitHandle::from_u64(complex),
                i64::from(action as i32),
                sim_world,
            );
        }
        fn replacement(
            &mut self,
            unit: Option<UnitHandle>,
            sim_world: &crate::World,
        ) -> (Option<UnitClassHandle>, i32) {
            self.inspect_unit(
                unit,
                |w, u| {
                    (
                        u.class_in(w).map(|c| c.handle()),
                        u.complex_unit_in(w).map_or(0, |c| c.complex_fields().mGateDirection as i32),
                    )
                },
                sim_world,
            )
            .unwrap_or_default()
        }
        fn child(
            &mut self,
            gate: UnitQueries,
            replacement: Option<UnitHandle>,
            part: GatePart,
            sim_world: &crate::World,
        ) -> Option<(Option<UnitHandle>, u32)> {
            gate.inspect_link_for(
                self.0,
                |world, head| {
                    let complex = world.units().handle_of_opt(head.and_then(|u| u.unit.mComplexUnit));
                    let old = ucn_noted::gate_part(
                        world,
                        UnitQueries { class: gate.class, unit: UnitHandle::from_u64(complex) },
                        part,
                    );
                    if old.is_none() || old == UnitHandle::from_u64(complex) {
                        return None;
                    }
                    let id = UnitQueries { unit: replacement, class: None }
                        .resolve(world)
                        .owner()
                        .map_or(0, crate::world::Player::raw_id);
                    Some((old, id))
                },
                sim_world,
            )
        }
        fn start_door(&mut self, piece: Option<UnitHandle>, gate: Option<UnitHandle>, sim_world: &mut crate::World) {
            // Starting one door may change the gate's command before the next.
            let (complex, action) = UnitQueries { unit: gate, class: None }.inspect_target_for(
                self.0,
                |target| {
                    let world = target.world;
                    let action = target.view().and_then(|u| u.complex_unit_in(world)).map_or(0, |c| c.command_type());
                    (rec::complex_of(world, piece), action)
                },
                sim_world,
            );
            cu_body::start_action(&mut Game::for_owner(self.0), complex, i64::from(action as i32), sim_world);
        }
        fn tile(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [i32; 2] {
            self.inspect_unit(
                unit,
                |_, u| {
                    let (x, y) = u.tile_xy();
                    [x as i32, y as i32]
                },
                sim_world,
            )
            .unwrap_or_default()
        }
        fn face(&mut self, unit: Option<UnitHandle>, facing: WallFacing, sim_world: &mut crate::World) {
            crate::units::cls_level_host::Construction::Walls(unit.as_slice(), facing).run(self.0, sim_world);
        }
        fn clear_faces(&mut self, walls: &[UnitHandle], sim_world: &mut crate::World) {
            crate::units::cls_level_host::Construction::Walls(walls, WallFacing::Clear).run(self.0, sim_world);
        }
        fn highlighted_on(&mut self, tile: [i32; 2], sim_world: &crate::World) -> Option<u32> {
            use crate::units::uu::PlacementReader;
            crate::units::uu_cases::read_records_in(
                self.0,
                |view| {
                    let world = view.0;
                    let map = view.map_handle();
                    view.occupants(map, tile).into_iter().find_map(|unit| {
                        let u = crate::world::UnitView::from_world_handle(world, unit)?;
                        if !u.class_in(world)?.wall() || u.hit_points() <= 0 || !u.has_tile_node() {
                            return None;
                        }
                        let c = u.complex_unit_in(world)?;
                        c.complex_fields().mIsTinted.then_some(c.complex_fields().mGateDirection)
                    })
                },
                sim_world,
            )
        }
        fn is_head(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
            self.inspect_unit(unit, |_, u| u.previous_part_handle() == 0 && u.next_part_handle() != 0, sim_world)
                .unwrap_or(false)
        }
    }
}

#[cfg(test)]
#[path = "ucb_gate_tests.rs"]
mod tests;
