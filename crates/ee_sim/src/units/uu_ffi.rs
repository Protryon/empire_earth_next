//! Unit utilities and UUTL captures. Wall plans and farm searches use Rust-owned
//! vectors. Each capture retains the original order of inputs, result and outputs.

#![cfg(not(test))]

mod near;
mod placement;
mod walls;

use crate::game_ids::ResourceType;
use crate::ids::TechnologyId;
use crate::ids::{ClassId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::Domains;
use ee_base::math::types::Ge2DPoint;
use ee_base::math::types::GeTransformation;
use ee_data::known;

use crate::units::uu::{self, PlacementReader};
use crate::units::uu_host::Session as Scoped;
pub(super) use crate::units::uu_note::{block_ring_in, stand_check};
pub use crate::units::uu_note::{heading_between, tile_direction, tile_in_direction};
use crate::units::uu_note::{
    noted_pieces, noted_player, noted_unit, noted_units, recorded_id, units_in_rectangle_in, Note, OpenNote,
};
use crate::units::uu_place;
use crate::units::uu_reads;
use crate::units::uu_spots;
use crate::units::uu_tiles::{self, Tile};
use crate::units::uu_world;
use crate::world::game_hooks::GameWorld;
use crate::world::UnitView;

pub(crate) use super::uu_direct::square_ring;

use near::{firing_tiles, UnitsOn};
pub use near::{player_units_of_type_in, units_on_tile_in};
pub(crate) use near::{tile_unit_of_type_in, PlayerUnits};
pub(super) use near::{units_of_player, units_of_type_on_tiles_in, units_on_tiles, PlayerSource};
pub(crate) use placement::{
    block_takes_at, block_takes_in, can_place_unit_on_tile_in, footprint_distance_in, pick_tile_near_in, Approach,
    PlaceTileCheck,
};
pub use placement::{
    can_build_at, dock_ship_placement_in, find_next_free_tile_in, find_place_on_tile_in, find_placement_of_in,
    find_resource_spot_in, wall_spot_in,
};
pub(super) use placement::{place_at, PlacementSource};
pub(super) use walls::WallShape;
pub use walls::{build_wall, plan_wall_in, shape_wall_in, WallSource};

/// `EEGetSquareRingTiles` (33).
pub(crate) fn square_ring_tiles(world: &crate::World, x: i32, y: i32, radius: i32) -> Vec<Tile> {
    let n = Note::begin(world, 33);
    n.i(x.into()).i(y.into()).i(radius.into());
    let tiles = uu_tiles::square_ring_tiles(x, y, radius);
    n.t(&tiles);
    tiles
}

/// `EEGetTilesInRadius` (35): appended to `tiles`.
pub fn tiles_in_radius(world: &crate::World, x: i32, y: i32, radius: u32, inclusive: bool, tiles: &mut Vec<Tile>) {
    let n = Note::begin(world, 35);
    n.i(x.into()).i(y.into()).i(radius.into()).b(inclusive).t(tiles);
    uu_tiles::tiles_in_radius(x, y, radius, inclusive, tiles);
    n.t(tiles);
}

/// `EEGetTilesNearPoint` (34): appended to `tiles`.
pub(crate) fn tiles_near_point_recorded(world: &crate::World, p: [f32; 3], distance: f32, tiles: &mut Vec<Tile>) {
    let n = Note::begin(world, 34);
    n.p(p).f(distance).t(tiles);
    uu_tiles::tiles_near_point(p[0], p[1], distance, tiles);
    n.t(tiles);
}

/// `EEMoveInDirection` (31).
pub fn move_in_direction(world: &crate::World, x: f32, y: f32, direction: i32, distance: i32) -> [f32; 2] {
    let n = Note::begin(world, 31);
    n.f(x).f(y).i(direction.into()).i(distance.into());
    let p = uu_tiles::move_in_direction(x, y, direction, distance);
    n.f(p[0]).f(p[1]);
    p
}

/// `EEGetSlotTile` (45).
pub fn slot_tile(world: &crate::World, [x, y]: Tile, direction: i32) -> Tile {
    let n = Note::begin(world, 45);
    n.i(x.into()).i(y.into()).i(direction.into());
    let t = uu_tiles::slot_tile([x, y], direction);
    n.i(t[0].into()).i(t[1].into());
    t
}

/// `EEOrientWallPiece(transformation, corner, raised)`: the piece's frame set; a turning piece faces its yaw
/// (`SetOrientationYPR(yaw, 0, 0)`; the raised corners are unused, as in the original).
pub fn orient_wall_piece(t: &mut GeTransformation, corner: i32) -> i32 {
    let piece = uu_tiles::wall_piece(corner);
    if piece.turns != 0 {
        t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, piece.yaw, 0.0, 0.0);
    }
    piece.frame_set
}

/// `EEIsCornerBlocked` (23).
pub(crate) fn is_corner_blocked_in(world: &crate::World, [x1, y1]: Tile, [x2, y2]: Tile) -> bool {
    let r = uu::corner_blocked_in(&mut super::uu_cases::View(world), [x1, y1], [x2, y2]);
    let n = Note::begin(world, 23);
    n.i(x1.into()).i(y1.into()).i(x2.into()).i(y2.into());
    n.b(r);
    r
}

/// `EEGetRingCorners` (24; `square`: `EEGetCornerTiles`, 25).
#[allow(clippy::too_many_arguments)]
pub(crate) fn ring_corners(
    owner: &dyn GameWorld,
    corners: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    square: bool,
    sim_world: &crate::World,
) -> Vec<Tile> {
    super::uu_cases::read_records_in(
        owner,
        |reader| super::uu_direct::corners_in(reader.0, corners, [x, y], [width, height], square),
        sim_world,
    )
}

/// Accumulate the utility record in the caller's existing world read.
/// Drop the returned note before any region query.
pub(crate) fn footprint_note<'w>(world: &'w crate::World, unit: Option<UnitHandle>, tiles: &mut Vec<Tile>) -> Note<'w> {
    let actor = uu::UuView(uu::unit_record(world, unit));
    let note = Note::begin(world, 36);
    note.i(recorded_id(&actor)).t(tiles);
    uu::footprint_from(&mut super::uu_cases::View(world), actor, tiles);
    note.t(tiles);
    note
}

struct ResourceSpots {
    source: i64,
    before: usize,
}

impl ResourceSpots {
    fn collect(
        reader: &mut super::uu_cases::View<'_>,
        resource: Option<UnitHandle>,
        tiles: &mut Vec<Tile>,
        _sim_world: &crate::World,
    ) -> Self {
        let before = tiles.len();
        let record = uu::UuView(uu::unit_record(reader.0, resource));
        let map = reader.map_handle();
        uu::resource_spots(reader, record, map, tiles);
        Self { source: recorded_id(&record), before }
    }

    fn record(self, tiles: &[Tile], world: &crate::World) {
        let n = Note::begin(world, 44);
        n.i(self.source).t(&tiles[..self.before]).t(tiles);
    }
}

pub fn resource_spots_in(world: &crate::World, unit: Option<UnitHandle>, tiles: &mut Vec<Tile>) {
    ResourceSpots::collect(&mut super::uu_cases::View(world), unit, tiles, world).record(tiles, world);
}

/// Release the gatherer and inspect all the surrounding tiles in that edit.
/// The two capture scopes must close in order before drawing the permutation.
pub(super) struct ResourceSearch {
    resource: Option<UnitHandle>,
    tiles: Vec<Tile>,
    spots: ResourceSpots,
    units: Vec<UnitHandle>,
    occupants: UnitsOn,
}

impl ResourceSearch {
    /// The outer option indicates that there was a resource to release.
    /// A cancelled search emits no capture and consumes no random draw.
    pub(super) fn release(step: &mut super::step::UnitStep<'_>) -> Option<Option<Self>> {
        let resource = step.release_resource()?;
        if resource.is_none() || step.world.shared.shutting_down() {
            return Some(None);
        }
        let mut reader = super::uu_cases::View(step.world);
        let mut tiles = Vec::new();
        let spots = ResourceSpots::collect(&mut reader, resource, &mut tiles, step.world);
        let mut units = Vec::new();
        let occupants = UnitsOn::collect(&mut reader, &tiles, &mut units, step.world);
        Some(Some(Self { resource, tiles, spots, units, occupants }))
    }

    pub(super) fn record(self, world: &crate::World) -> (Option<UnitHandle>, Vec<UnitHandle>) {
        self.spots.record(&self.tiles, world);
        self.occupants.record(&self.tiles, world);
        (self.resource, self.units)
    }
}

/// `EEGetFarmDropSites` (16) into an empty list: whether any, the sites.
pub fn farm_drop_sites_in(world: &crate::World, unit: Option<UnitHandle>) -> Vec<UnitHandle> {
    let mut notes = super::gather_world::FarmNotes::default();
    let sites = notes.drop_sites(world, unit);
    notes.publish(world);
    sites
}

/// `EEPickWallPieces`: one piece per tile into `out`.
pub fn pick_wall_pieces(
    owner: &dyn GameWorld,
    map: Option<crate::ids::MapHandle>,
    tiles: &[Tile],
    out: &mut [i32],
    sim_world: &crate::World,
) {
    let pieces = uu::pick_wall_pieces(&mut Scoped(owner), map, tiles, sim_world);
    for (dst, &src) in out.iter_mut().zip(&pieces) {
        *dst = src;
    }
}

/// `EEGetTileUnitStanding` (11).
pub(super) fn tile_unit_standing_in(
    reader: &mut super::uu_cases::View<'_>,
    (unit, player): (Option<UnitHandle>, Option<PlayerHandle>),
    unit_type: ClassId,
    _sim_world: &crate::World,
) -> i32 {
    let player_id = noted_player(reader.0, player);
    let (record, overlap) = reader.placed(unit, Some(uu::Overlap::Class(unit_type)));
    let unit = uu::UuView(record);
    let result = uu::standing_of(reader, unit, overlap, player, false);
    let unit_id = recorded_id(&unit);
    let n = Note::begin(reader.0, 11);
    n.i(unit_id).i(player_id).i(unit_type.raw().into()).i(0).i(i64::from(result as i8));
    result
}

/// A tile handle can belong to the editor map even while an RTS map is active.
/// Capture the list before any host checks. A unit that is gone keeps its place in it.
fn standing_tile(
    world: &crate::World,
    source: super::rec::TileSource,
    player: Option<PlayerHandle>,
) -> (uu::TileOccupancy, i64) {
    let tile = source.in_world(world).map(crate::world::TileView::from_tile);
    let occupancy = tile
        .map(|tile| {
            let units = tile.units_in(world).map(|u| u.map(|u| u.key())).collect();
            uu::TileOccupancy { terrain: tile.terrain_type(), units }
        })
        .unwrap_or_default();
    (occupancy, noted_player(world, player))
}

pub(super) struct StandingUnits {
    units: Vec<UnitHandle>,
    ids: Vec<u32>,
    player_id: i64,
    unit_type: ClassId,
    standing: i32,
    ignore_owner: bool,
}

impl StandingUnits {
    pub(super) fn finish(self, world: &crate::World) -> (bool, Vec<UnitHandle>) {
        let Self { units, ids, player_id, unit_type, standing, ignore_owner } = self;
        let any = !units.is_empty();
        let n = Note::begin(world, if standing == 2 { 2 } else { 3 });
        n.i(player_id).i(unit_type.raw().into()).b(ignore_owner).b(any).ids(ids.into_iter());
        (any, units)
    }
}

pub(super) fn standing_units(
    reader: &mut super::uu_cases::View<'_>,
    (player, tile): (Option<PlayerHandle>, super::rec::TileSource),
    (unit_type, standing): (ClassId, i32),
    ignore_owner: bool,
    _sim_world: &crate::World,
) -> StandingUnits {
    let (occupancy, player_id) = standing_tile(reader.0, tile, player);
    let mut units = Vec::new();
    let check = uu::StandingCheck { player, unit_type, ignore_owner };
    uu::collect_standing(reader, &check, &occupancy.units, standing, &mut units);
    let ids = noted_units(reader.0, &units);
    StandingUnits { units, ids, player_id, unit_type, standing, ignore_owner }
}

/// `EEIsTileUnblocked` (50).
pub(crate) fn is_tile_unblocked_in_world(
    world: &crate::World,
    (player, tile): (Option<PlayerHandle>, Option<crate::ids::TileHandle>),
    unit_type: ClassId,
) -> bool {
    let (occupancy, player_id) = standing_tile(world, super::rec::TileSource::Handle(tile), player);
    let r = uu::is_tile_unblocked(&mut super::uu_cases::View(world), player, unit_type, occupancy);
    let n = Note::begin(world, 50);
    n.i(player_id).i(unit_type.raw().into()).b(r);
    r
}

/// `EECanStandOn` (8).
pub fn can_stand_on_in(owner: &dyn GameWorld, tile: Tile, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
    super::uu_cases::read_records_in(owner, |reader| super::uu_direct::can_stand_on(reader.0, tile, unit), sim_world)
}

/// A filtered walker has no UUTL entry when its class does not match.
/// Capture each footprint before the next contact in the same terrain view.
pub(crate) fn unit_tiles_matching(
    world: &crate::World,
    unit: Option<UnitHandle>,
    margin: f32,
    domains: Option<Domains>,
) -> Vec<Tile> {
    if let Some(domains) = domains {
        let matches = super::rec::unit_and_class_in(world, unit)
            .and_then(|(_, class)| class)
            .is_some_and(|class| class.fields.domains.has(domains));
        if !matches {
            return Vec::new();
        }
    }
    let mut tiles = Vec::new();
    let reader = &mut super::uu_cases::View(world);
    let actor = reader.record(unit);
    uu_world::unit_tiles_from(reader, unit, actor, &mut tiles, margin, world);
    if world.shared.recording.active() {
        let n = Note::begin(world, 53);
        n.i(recorded_id(&actor)).f(margin).t(&[]).t(&tiles);
    }
    tiles
}

pub fn unit_radius_in(world: &crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) -> f32 {
    let (actor, origin, other_id, transform) = {
        let reader = &mut super::uu_cases::View(world);
        let from = reader.record(other);
        let actor = reader.record(unit);
        (actor, from.0.location, recorded_id(&from), reader.transform(actor.0.complex))
    };
    let n = Note::begin(world, 55);
    n.i(recorded_id(&actor)).i(other_id);
    let r = uu_world::unit_radius(&actor, origin, transform);
    n.f(r);
    r
}

/// `EEIsWithinReach` (`at` None, 60) and `EEIsWithinReachOf` (61).
pub(super) fn within_reach_in(
    world: &crate::World,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    at: Option<[f32; 3]>,
) -> bool {
    // Resolve the worker and target from the path decision's world. CBRT
    // must still be emitted before the UUTL note is closed.
    let ids = [unit, target].map(|u| noted_unit(world, u));
    let distance = uu_world::gather_distance_squared(&mut super::uu_cases::View(world), unit, target, at, world);
    let recording = super::uu_note::recording(world).then_some(world.shared.recording.as_ref());
    let measurement = crate::combat::cg_query::cgq_in_gather_reach(world, distance, unit, target);
    let n = Note::begin(world, if at.is_none() { 60 } else { 61 });
    if let Some(p) = at {
        n.p(p);
    }
    n.i(ids[0]).i(ids[1]);
    let r = measurement.finish(recording);
    n.b(r);
    r
}

/// `EEIsFootprintVisibleTo` (62).
pub fn footprint_visible_in(world: &crate::World, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> bool {
    let (id, player_id, visible) = {
        let reader = &mut super::uu_cases::View(world);
        let map = reader.map_handle();
        let record = reader.record(unit);
        let player_id = noted_player(reader.0, player);
        (recorded_id(&record), player_id, uu_world::footprint_visible(reader, record, map, player))
    };
    let n = Note::begin(world, 62);
    n.i(id).i(player_id).b(visible);
    visible
}

/// `EEGetEscapePoint` (18) is only called, and recorded, for computer units.
pub(super) fn computer_escape_point(world: &crate::World, unit: Option<UnitHandle>) -> Option<[f32; 2]> {
    let reader = &mut super::uu_cases::View(world);
    let player = UnitView::from_world_handle(world, unit)?.player_in(world)?;
    if !player.has_computer_player() {
        return None;
    }
    let mut point = [0.; 2];
    let record = reader.record(unit);
    let result = uu_world::escape_point(reader, unit, record.0.complex, &mut point, world);
    let n = Note::begin(world, 18);
    n.i(recorded_id(&record)).b(result).f(point[0]).f(point[1]);
    result.then_some(point)
}

/// Record the unit, class and player in one visit. The movement calls run
/// afterwards because they can change the site and its occupants.
fn note_site(
    w: &crate::World,
    unit: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    player: Option<PlayerHandle>,
    [x, y]: Tile,
    force: bool,
) -> OpenNote {
    let n = Note::begin(w, 71);
    if n.on() {
        let kind = if class.is_none() {
            -2
        } else {
            crate::world::ClassView::from_world_handle(w, class).map_or(0, |c| c.unit_type().raw() as i64)
        };
        let side = if player.is_none() {
            -2
        } else {
            crate::world::PlayerView::from_world_handle(w, player).map_or(0, |p| i64::from(p.id()))
        };
        n.i(super::uu_note::unit_id_in(w, unit)).i(kind).i(side).i(x.into()).i(y.into()).b(force);
    }
    n.pause()
}

pub(crate) fn step_aside_in(owner: &dyn GameWorld, site: uu_world::ClearanceSite, sim_world: &mut crate::World) {
    let mut state = None;
    while let Some(movement) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let (_, scan) = state.get_or_insert_with(|| {
                let w = reader.0;
                let uu_world::SiteInputs { unit, class, player, at, force } = site.resolve(w);
                let note = note_site(w, unit, class, player, at, force);
                (note, uu_world::SiteClearance::new(reader, unit, (class, player, at), force))
            });
            scan.next_move(reader)
        },
        sim_world,
    ) {
        super::uu_world_ops::step_aside(&mut super::uu_cases::OwnedOps(owner), movement, sim_world);
    }
    if let Some((note, _)) = state {
        note.resume(sim_world);
    }
}

/// `EEIsTileTopAbove` (77) (`wall`: the wall found, 0 for none).
pub fn tile_top_above_in(
    owner: &dyn GameWorld,
    [x, y]: Tile,
    height: f32,
    bare: bool,
    sim_world: &crate::World,
) -> (bool, Option<UnitHandle>) {
    let (top, id) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let top = uu_world::TileTop::read(reader, [x, y]);
            let id = noted_unit(reader.0, top.wall);
            (top, id)
        },
        sim_world,
    );
    let n = Note::begin(sim_world, 77);
    n.i(x.into()).i(y.into()).f(height).i(i64::from(bare));
    let (above, found) = top.above(&mut Scoped(owner), height, bare, sim_world);
    n.i(id).b(above);
    (above, found)
}

/// `EEIsLineBlocked` (78) (`wall` Some when a tile was asked, `last`: the last free tile).
pub fn line_blocked_in(
    world: &crate::World,
    [x1, y1]: Tile,
    [x2, y2]: Tile,
) -> (bool, Option<Option<UnitHandle>>, [i32; 2]) {
    let reader = &mut super::uu_cases::View(world);
    let endpoints = uu_world::LineEndpoints::read(reader, [x1, y1], [x2, y2]);
    let n = Note::begin(world, 78);
    n.i(x1.into()).i(y1.into()).i(x2.into()).i(y2.into());
    let (blocked, found, last_x, last_y) = uu_world::check_line(reader, endpoints);
    n.b(blocked).i(last_x.into()).i(last_y.into());
    (blocked, found, [last_x, last_y])
}

/// `EEGetPathLengthTo` (80) (`tile` in and out).
pub fn path_length_to_in(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    tile: &mut [i32; 2],
    limit: u32,
    walls: bool,
    sim_world: &mut crate::World,
) -> f32 {
    let (record, map) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let record = uu::UuView(uu::unit_record(reader.0, unit));
            let map = super::rec::MapSource::Order
                .select(reader.0)
                .map(|m| uu::PublishedMap { handle: m.key(), size: m.size() as i32 })
                .unwrap_or_default();
            (record, map)
        },
        sim_world,
    );
    let n = Note::begin(sim_world, 80);
    n.i(recorded_id(&record)).i(tile[0].into()).i(tile[1].into()).i(limit.into()).i(i64::from(walls));
    let n = n.pause();
    let r = uu_world::path_length_to(
        &mut Scoped(owner),
        unit,
        map,
        [record.tile_x(), record.tile_y()],
        tile,
        limit,
        walls,
        sim_world,
    );
    n.resume(sim_world).f(r).i(tile[0].into()).i(tile[1].into());
    r
}

/// `EEComputeSoundParameters` whole: returns `[volume, pan, pitch]`.
pub fn compute_sound_in(volume: f32, at: [f32; 3], sim_world: &crate::World) -> [f32; 3] {
    let camera = super::audio::sound_camera(sim_world, Some(at));
    super::audio::project_audio(&sim_world.camera, camera, volume, at)
}

/// `EEEditorCanPlace` (72).
pub fn editor_can_place_in(
    world: &crate::World,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    at: [f32; 3],
    [x, y]: Tile,
) -> bool {
    let reader = &mut super::uu_cases::View(world);
    let site = uu_place::PlacementSite::read(reader, unit_type, [x, y]);
    let player_id = noted_player(reader.0, player);
    let n = Note::begin(world, 72);
    n.i(player_id).i(unit_type.raw().into()).p(at).i(x.into()).i(y.into());
    let result = uu_world::editor_can_place(reader, player, at, site, world);
    n.b(result);
    result
}

fn deposit_trace(
    world: &crate::World,
    container: Option<UnitHandle>,
    carrier: Option<UnitHandle>,
    credit: uu_world::DepositCredit,
    player: Option<PlayerHandle>,
    resource: ResourceType,
) -> Option<(crate::ai::CpHandle, String)> {
    let pl = world.player_by_handle(player)?;
    if !pl.is_computer()
        || !crate::ai::personality::trace_on(pl.ai_session())
        || !pl.ai_session().switches_for(world.data().clone()).experiment(u64::from(pl.raw_id()), "deposits")
    {
        return None;
    }
    let cp = crate::ai::CpHandle::for_player(pl)?;
    let target = super::unit_queries::UnitQueries { unit: carrier, class: None }.resolve(world);
    let unit = target.unit();
    let class = unit.and_then(|u| world.class(u.unit.unit_class?));
    let store = crate::units::rec::unit_in(world, container);
    let now = world.simulation_time_ms() as i32;

    let b_id = unit.map_or(0, |u| u.rts.unit_id);
    let b_cls = class.map(|c| c.fields.unit_type).unwrap_or_default();
    let a_id = store.map_or(0, |u| u.rts.unit_id);
    let super::uu_world::DepositCredit { carried, amount, bonus, .. } = credit;
    let msg = format!(
        "unit={} cls={} res={} carried={} amount={} bonus={:.3} store={} t={}",
        b_id,
        b_cls.raw(),
        resource.saved(),
        carried,
        amount,
        f64::from(bonus),
        a_id,
        i64::from(now),
    );
    Some((cp, msg))
}

/// `EEDepositLoad` (84). Keep the capture open across both callbacks. A
/// deposit with neither a bonus nor an AI trace completes in one edit.
pub fn deposit_load_in(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    container: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    use super::uu_cases::{Attachment, View};
    use uu_world::{Deposit, DepositCredit};
    enum Stage {
        Begin,
        AfterBonus(Deposit<Attachment>),
        AfterTrace(DepositCredit),
    }
    enum Pause {
        Bonus(Attachment, Deposit<Attachment>),
        Trace(crate::ai::CpHandle, String, DepositCredit),
    }
    let mut stage = Stage::Begin;
    let mut note = None;
    loop {
        let pause = owner.update_in(sim_world, |world| {
            let deposit = match stage {
                Stage::Begin => {
                    let load = uu::UuView(uu::unit_record(world, unit));
                    let container_id = noted_unit(world, container);
                    let mut deposit = uu_world::deposit_load(&mut View(world), unit, container, load, world);
                    let n = Note::begin(world, 84);
                    n.i(recorded_id(&load));
                    n.i(container_id).i(i64::from(load.resource_amount())).i(i64::from(load.resource_type().saved()));
                    note = Some(n.pause());
                    if let Some(target) = deposit.effect.take() {
                        return Some(Pause::Bonus(target, deposit));
                    }
                    deposit
                }
                Stage::AfterBonus(deposit) => deposit,
                Stage::AfterTrace(credit) => {
                    credit.finish(world, container, unit);
                    return None;
                }
            };
            let credit = deposit.record(world);
            let (player, kind) = credit.credit(world, container, unit);
            if let Some((player, msg)) = deposit_trace(world, container, unit, credit, player, kind) {
                return Some(Pause::Trace(player, msg, credit));
            }
            credit.finish(world, container, unit);
            None
        });
        stage = match pause {
            None => {
                note.expect("a begun deposit").resume(sim_world);
                return;
            }
            Some(Pause::Bonus(target, deposit)) => {
                target.emit(
                    owner,
                    crate::game_ids::EEGraphicEffectID::kGraphicEffectDisbandUnitEmitter,
                    true,
                    sim_world,
                );
                Stage::AfterBonus(deposit)
            }
            Some(Pause::Trace(player, msg, credit)) => {
                // AI sees the stock change before statistics and load clearing.
                crate::ai::trace_line::trace_out(sim_world, player, None, b"deposit", msg.as_bytes());
                Stage::AfterTrace(credit)
            }
        };
    }
}

// ---- round 3: the plain reads (uu_reads.rs) over the world views

/// The caller applies the transform before any path reset or idle action.
pub struct Displacement {
    pub unit: Option<UnitHandle>,
    pub point: [f32; 3],
    pub reset_path: bool,
}

impl uu_reads::VolcanoSite {
    /// Resolve each current complex unit after the previous movement callback.
    /// A surviving outside waypoint takes priority over the surrounding ring.
    pub fn displacement(
        &self,
        world: &mut crate::World,
        part: Option<UnitHandle>,
        tiles: &mut Vec<Tile>,
    ) -> Option<Displacement> {
        let unit = world.units().key_of(world.units().get_by_handle(part)?.unit.complex_unit?)?;
        let actor = UnitView::from_world_handle(world, unit)?;
        let class = actor.class_in(world).expect("a unit has a class");
        if !uu_reads::is_unit_movable(actor.hit_points(), &class.unit_class().fields) {
            return None;
        }
        let source = super::rec::unit_mut_in(world, unit)?;
        if let Some(point) = super::waypoints::advance_outside(source, self.area) {
            return Some(Displacement { unit: Some(unit), point, reset_path: false });
        }
        let z = source.physical_model.location.z();
        block_ring_in(world, 0, self.square, tiles, false, true);
        self.order_ring(tiles);
        let map = super::rec::MapSource::Order.select(world)?;
        let mut reader = super::uu_cases::View(world);
        for &[x, y] in tiles.iter() {
            if !map.tile(i64::from(x as u32), i64::from(y as u32)).is_some_and(|tile| tile.is_units_empty()) {
                continue;
            }
            let tile = reader.tile_handle(map.key(), [x, y]);
            if !stand_check(&mut reader, [x, y], Some(unit), tile, world) {
                continue;
            }
            let actor = world.units().get_by_handle(unit).expect("displaced unit");
            let class = world.class(actor.unit.unit_class.expect("displaced unit class")).expect("live class");
            let mut point = [x as f32 + 0.5, y as f32 + 0.5, z];
            if class.fields.domains.has(Domains::AIR) {
                point[2] = super::ucn_noted::height_at_in(world, Some(class.as_handle()), Some(unit), point);
            } else if map.terrain.is_valid_tile(x as u32, y as u32) {
                point[2] = map.terrain.mesh_z(point[0], point[1]);
            }
            return Some(Displacement { unit: Some(unit), point, reset_path: true });
        }
        None
    }
}

/// `EEGetDistanceSquared`: the squared ground distance between two complex units.
pub fn distance_squared_in(world: &crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) -> f32 {
    let [a, b] = {
        let reader = &mut super::uu_cases::View(world);
        [unit, other]
            .map(|handle| UnitView::from_world_handle(reader.0, handle).map_or([0.0; 3], |u| u.location_in(reader.0)))
    };
    Ge2DPoint { x: a[0], y: a[1] }.distance_to_squared(Ge2DPoint { x: b[0], y: b[1] })
}

/// `EEGetAimPoint` (63).
pub fn aim_point_in(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    target: [f32; 3],
    sim_world: &crate::World,
) -> [f32; 3] {
    let (id, position, range) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let world = reader.0;
            let input = UnitView::from_world_handle(world, unit).map_or((-2, [0.0; 3], 0.0), |u| {
                (i64::from(u.id()), u.location_in(world), u.stats().map_or(0.0, |s| s.range()))
            });
            input
        },
        sim_world,
    );
    let n = Note::begin(sim_world, 63);
    n.i(id).p(target);
    let p = uu_reads::aim_point(position, target, range);
    n.p(p);
    p
}

/// Collect from a region grid. Keep all predicates local to this
/// traversal so a filter cannot reenter the world while a region is borrowed.
pub(crate) enum RegionFilter<'a> {
    All,
    Alive,
    Near([f32; 3], f32),
    Morale { slot: usize, area: &'a crate::tech::area_effect::BuildingSearch, types: &'a [i32] },
}

pub(crate) fn collect_matching(
    world: &crate::World,
    rect: uu_reads::TileRect,
    filter: RegionFilter<'_>,
    out: &mut Vec<UnitHandle>,
) -> i32 {
    // Area generation and morale also run on installed standalone terrain.
    // Preserve the live header's map choice, including a null map during load.
    let map = if matches!(&filter, RegionFilter::Alive | RegionFilter::Morale { .. })
        && crate::world::WorldView::from_world(world).is_none()
    {
        world.map()
    } else {
        // Gate, radius and contagion queries use the same active order map.
        super::rec::MapSource::Order.select(world)
    };
    let Some(map) = map else { return out.len() as i32 };
    let Some(regions) = map.unit_regions_ref() else { return out.len() as i32 };
    let owner = match &filter {
        RegionFilter::Morale { slot, .. } => crate::app::active::player_at(world, *slot),
        _ => None,
    };
    let footprint = |handle| {
        let Some(u) = world.units().get_by_handle(handle) else { return Default::default() };
        let size = u.unit.unit_class.and_then(|class| world.class(class)).map_or(0, |c| c.fields.tile_size);
        (u.rts.tile_or_far(), u.rts.unit_id, size)
    };
    let keep = |handle| {
        let unit = || UnitView::from_world_handle(world, handle);
        match &filter {
            RegionFilter::All => true,
            RegionFilter::Alive => unit().is_some_and(|u| u.hit_points() as i32 > 0),
            RegionFilter::Near(center, radius) => {
                uu_reads::in_circle(unit().map_or([0.; 3], |u| u.location_in(world)), *center, *radius)
            }
            RegionFilter::Morale { area, types, .. } => unit().is_some_and(|u| {
                let Some(class) = u.class_in(world) else { return false };
                u.player_in(world).map(|p| p.key()) == owner
                    && u.hit_points() as i32 > 0
                    && u.is_built()
                    && area.includes(u.tile_or_far(), class.tile_size())
                    && types.contains(&(class.unit_type().raw() as i32))
            }),
        }
    };
    uu_reads::units_in_rectangle(regions, rect, footprint, keep, out)
}

/// `EEGetUnitsNear` (the units within `radius` of `center`).
pub fn units_near_in(world: &crate::World, center: [f32; 3], radius: f32) -> Vec<UnitHandle> {
    let mut out = Vec::new();
    collect_matching(world, uu_reads::near_rect(center, radius), RegionFilter::Near(center, radius), &mut out);
    out
}

/// `EEGetUnitsInRadius`: the units around (x, y).
pub fn units_in_radius_in(world: &crate::World, [x, y]: [f32; 2], radius: f32) -> Vec<UnitHandle> {
    let mut units = Vec::new();
    if let Some(rect) = uu_reads::radius_rect([x, y], radius) {
        collect_matching(world, rect, RegionFilter::All, &mut units);
    }
    units
}
