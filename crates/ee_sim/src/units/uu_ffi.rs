//! Unit utilities and UUTL captures. Wall plans and farm searches use Rust-owned
//! vectors. Each capture retains the original order of inputs, result and outputs.

#![cfg(not(test))]

use crate::ids::UnitClassHandle;
use ee_base::math::types::Ge2DPoint;
use ee_base::math::types::GeTransformation;

use crate::units::uu::{self, PlacementReader};
use crate::units::uu_host::Session as Scoped;
pub(super) use crate::units::uu_note::{block_ring_in, stand_check};
pub use crate::units::uu_note::{heading_between, tile_direction, tile_in_direction};
use crate::units::uu_note::{recorded_actor, recorded_id, units_in_rectangle_in, Note, Session};
use crate::units::uu_place;
use crate::units::uu_reads;
use crate::units::uu_spots;
use crate::units::uu_tiles::{self, Tile};
use crate::units::uu_world;
use crate::world::game_hooks::GameWorld;
use crate::world::UnitView;

pub(crate) use super::uu_direct::square_ring;

/// `EEGetSquareRingTiles` (33).
pub(crate) fn square_ring_tiles(recording: &crate::app::capture::Recording, x: i32, y: i32, radius: i32) -> Vec<Tile> {
    let n = Note::for_session(33, Some(Session::borrowed(recording)));
    n.i(x.into()).i(y.into()).i(radius.into());
    let tiles = uu_tiles::square_ring_tiles(x, y, radius);
    n.t(&tiles);
    tiles
}

/// `EEGetTilesInRadius` (35): appended to `tiles`.
pub fn tiles_in_radius(
    recording: &crate::app::capture::Recording,
    x: i32,
    y: i32,
    radius: u32,
    inclusive: bool,
    tiles: &mut Vec<Tile>,
) {
    let n = Note::for_session(35, Some(Session::borrowed(recording)));
    n.i(x.into()).i(y.into()).i(radius.into()).b(inclusive).t(tiles);
    uu_tiles::tiles_in_radius(x, y, radius, inclusive, tiles);
    n.t(tiles);
}

/// `EEGetTilesNearPoint` (34): appended to `tiles`.
pub(crate) fn tiles_near_point_recorded(
    recording: &crate::app::capture::Recording,
    p: [f32; 3],
    distance: f32,
    tiles: &mut Vec<Tile>,
) {
    let n = Note::for_session(34, Some(Session::borrowed(recording)));
    n.p(p).f(distance).t(tiles);
    uu_tiles::tiles_near_point(p[0], p[1], distance, tiles);
    n.t(tiles);
}

/// `EEMoveInDirection` (31).
pub fn move_in_direction(
    recording: &crate::app::capture::Recording,
    x: f32,
    y: f32,
    direction: i32,
    distance: i32,
) -> [f32; 2] {
    let n = Note::for_session(31, Some(Session::borrowed(recording)));
    n.f(x).f(y).i(direction.into()).i(distance.into());
    let p = uu_tiles::move_in_direction(x, y, direction, distance);
    n.f(p[0]).f(p[1]);
    p
}

/// `EEGetSlotTile` (45).
pub fn slot_tile(recording: &crate::app::capture::Recording, [x, y]: Tile, direction: i32) -> Tile {
    let n = Note::for_session(45, Some(Session::borrowed(recording)));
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
    let n = Note::for_session(23, Some(Session::borrowed(&world.shared.recording)));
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

/// Two EEGetSortedRingTiles records, emitted inner ring first. Their
/// combined distance sort starts with the outer ring for equal distances.
fn firing_tiles(reader: &mut super::uu_cases::View<'_>, from: [f32; 3], target: u64, range: i32) -> Vec<Tile> {
    let square = super::rec::unit_and_class_in(reader.0, target)
        .map(|(u, class)| [u.rts.mTileX, u.rts.mTileY, class.map_or(0, |c| c.fields.mTileSize)])
        .unwrap_or_default();
    let [x, y, size] = square;
    let [inner, outer] = [range, range.wrapping_add(1)].map(|radius| {
        let n = Note::for_session(6, Some(Session::from_world(reader.0)));
        n.p(from).i(x.into()).i(y.into()).i(size.into()).i(radius.into()).i(0);
        let tiles = uu::sorted_ring_tiles_in(reader, from, square, radius, 0);
        n.t(&tiles);
        tiles
    });
    uu::combine_rings(from, inner, outer)
}

/// Capture the existing prefix and appended occupants under the same borrow.
/// Utility notes are emitted outside the roster walk.
struct UnitsOn {
    before: usize,
    count: i32,
    ids: Vec<u32>,
    session: Session<'static>,
}

impl UnitsOn {
    fn collect(
        reader: &mut super::uu_cases::View<'_>,
        tiles: &[Tile],
        units: &mut Vec<u64>,
        _sim_world: &crate::World,
    ) -> Self {
        let before = units.len();
        let count = uu::units_on_in(reader, tiles, units);
        let session = Session::from_world(reader.0);
        Self { before, count, ids: session.unit_ids(reader.0, units), session }
    }

    fn record(self, tiles: &[Tile]) {
        let n = Note::for_session(42, Some(self.session));
        n.t(tiles).appended(self.ids, self.before, self.count);
    }
}

pub(super) fn units_on_tiles(
    reader: &mut super::uu_cases::View<'_>,
    tiles: &[Tile],
    units: &mut Vec<u64>,
    sim_world: &crate::World,
) {
    UnitsOn::collect(reader, tiles, units, sim_world).record(tiles)
}

/// `EEGetUnitsOnTile` (41): record the count and return the ordered list.
pub fn units_on_tile_in(world: &crate::World, [x, y]: Tile) -> Vec<u64> {
    let mut units = Vec::new();
    let count = uu::units_on_in(&mut super::uu_cases::View(world), &[[x, y]], &mut units);
    let recording = Session::borrowed(&world.shared.recording);
    let ids = recording.unit_ids(world, &units);
    let n = Note::for_session(41, Some(recording));
    n.i(x.into()).i(y.into()).i(count.into()).ids(ids.into_iter());
    units
}

/// `EEGetUnitsInRectangle` (38) into a Rust list (appended).
impl uu_reads::VolcanoSite {
    pub fn collect_units(
        &self,
        world: &crate::World,
        recording: &crate::app::capture::Recording,
        units: &mut Vec<u64>,
    ) {
        units_in_rectangle_in(&mut super::uu_cases::View(world), recording, self.area, units, world);
    }
}

/// `EEGetWallUnitsOfTypeOnTiles` (43): appended to `units`; their number.
pub(super) fn units_of_type_on_tiles_in(
    reader: &mut super::uu_cases::View<'_>,
    tiles: &[Tile],
    unit_type: i32,
    units: &mut Vec<u64>,
    _sim_world: &crate::World,
) -> i32 {
    let before = units.len();
    let count = uu::units_of_type_on_tiles_in(reader, tiles, None, unit_type, units);
    let recording = Session::from_world(reader.0);
    let ids = recording.unit_ids(reader.0, units);
    let n = Note::for_session(43, Some(recording));
    n.t(tiles).i(unit_type.into()).appended(ids, before, count);
    count
}

/// `EEGetTileUnitOfType` (39).
pub(crate) fn tile_unit_of_type_in(world: &crate::World, [x, y]: Tile, unit_type: u32) -> u64 {
    let r = uu::tile_unit_of_type_in(&mut super::uu_cases::View(world), [x, y], unit_type, None);
    let recording = Session::borrowed(&world.shared.recording);
    let id = recording.unit_id(world, r);
    let n = Note::for_session(39, Some(recording));
    n.i(x.into()).i(y.into()).i(unit_type.into()).i(id);
    r
}

/// `EEGetPlayerUnitsOfType` (40): appended to `units`; their number.
pub fn player_units_of_type_in(
    owner: &dyn GameWorld,
    unit_type: i32,
    index: i32,
    units: &mut Vec<u64>,
    sim_world: &crate::World,
) -> i32 {
    units_of_player(owner, unit_type, PlayerSource::Slot(index), units, sim_world)
}

pub(super) enum PlayerSource {
    Slot(i32),
    Handle(u64),
    /// Gate highlighting defaults to player zero for a missing owner.
    WallOwner(u64),
}

/// A production search starts with a player handle. Resolve its slot with
/// the roster, and skip the capture if the player no longer exists.
pub(super) fn units_of_player(
    owner: &dyn GameWorld,
    unit_type: i32,
    source: PlayerSource,
    units: &mut Vec<u64>,
    sim_world: &crate::World,
) -> i32 {
    let Some(search) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let world = reader.0;
            let index = match source {
                PlayerSource::Slot(index) => index,
                PlayerSource::WallOwner(player) => world.player_by_handle(player).map_or(0, |p| p.raw_id() as i32),
                PlayerSource::Handle(player) => {
                    crate::units::player::with_player_in(world, player, |pl| pl.raw_id() as i32)?
                }
            };
            Some(PlayerUnits::collect(world, unit_type, index, units))
        },
        sim_world,
    ) else {
        units.clear();
        return 0;
    };
    search.record()
}

/// Resolve the roster and replay IDs on the same borrow as the action
/// initiating a search. Publish the utility record after that borrow ends.
#[must_use]
pub(crate) struct PlayerUnits {
    recording: Session<'static>,
    unit_type: i32,
    index: i32,
    before: usize,
    count: i32,
    ids: Vec<u32>,
}

impl PlayerUnits {
    pub(crate) fn collect(world: &crate::World, unit_type: i32, index: i32, units: &mut Vec<u64>) -> Self {
        let before = units.len();
        let player = if let Some(view) = crate::world::WorldView::from_world(world) {
            view.player(index as usize)
        } else {
            usize::try_from(index)
                .ok()
                .and_then(crate::ids::PlayerId::from_index)
                .and_then(|id| crate::world::PlayerView::from_world(world, id))
        };
        let handles = player.into_iter().flat_map(|p| p.units_in(world)).map(|unit| unit.handle()).filter(|&h| h != 0);
        let count = uu::player_units_of_type_in(&mut super::uu_cases::View(world), handles, unit_type, units);
        let session = Session::from_world(world);
        Self { unit_type, index, before, count, ids: session.unit_ids(world, units), recording: session }
    }

    pub(crate) fn record(self) -> i32 {
        let n = Note::for_session(40, Some(self.recording));
        n.i(self.unit_type.into()).i(self.index.into()).appended(self.ids, self.before, self.count);
        self.count
    }
}

/// Accumulate the utility record in the caller's existing world read.
/// Drop the returned note after releasing the borrow, before any region query.
pub(crate) fn footprint_note(world: &crate::World, unit: u64, tiles: &mut Vec<Tile>) -> Note<'static> {
    let (actor, session) = recorded_actor(world, unit);
    let note = Note::for_session(36, Some(session));
    note.i(recorded_id(&actor)).t(tiles);
    uu::footprint_from(&mut super::uu_cases::View(world), actor, tiles);
    note.t(tiles);
    note
}

struct ResourceSpots {
    source: i64,
    session: Session<'static>,
    before: usize,
}

impl ResourceSpots {
    fn collect(
        reader: &mut super::uu_cases::View<'_>,
        resource: u64,
        tiles: &mut Vec<Tile>,
        _sim_world: &crate::World,
    ) -> Self {
        let before = tiles.len();
        let (record, session) = recorded_actor(reader.0, resource);
        let map = reader.map_handle();
        uu::resource_spots(reader, record, map, tiles);
        Self { source: recorded_id(&record), session, before }
    }

    fn record(self, tiles: &[Tile]) {
        let n = Note::for_session(44, Some(self.session));
        n.i(self.source).t(&tiles[..self.before]).t(tiles);
    }
}

pub fn resource_spots_in(world: &crate::World, unit: u64, tiles: &mut Vec<Tile>) {
    ResourceSpots::collect(&mut super::uu_cases::View(world), unit, tiles, world).record(tiles);
}

/// Release the gatherer and inspect all the surrounding tiles in that edit.
/// The two capture scopes must close in order before drawing the permutation.
pub(super) struct ResourceSearch {
    resource: u64,
    tiles: Vec<Tile>,
    spots: ResourceSpots,
    units: Vec<u64>,
    occupants: UnitsOn,
}

impl ResourceSearch {
    /// The outer option indicates that there was a resource to release.
    /// A cancelled search emits no capture and consumes no random draw.
    pub(super) fn release(step: &mut super::step::UnitStep<'_>) -> Option<Option<Self>> {
        let resource = step.release_resource()?;
        if resource == 0 || step.world.shared.shutting_down() {
            return Some(None);
        }
        let mut reader = super::uu_cases::View(step.world);
        let mut tiles = Vec::new();
        let spots = ResourceSpots::collect(&mut reader, resource, &mut tiles, step.world);
        let mut units = Vec::new();
        let occupants = UnitsOn::collect(&mut reader, &tiles, &mut units, step.world);
        Some(Some(Self { resource, tiles, spots, units, occupants }))
    }

    pub(super) fn record(self) -> (u64, Vec<u64>) {
        self.spots.record(&self.tiles);
        self.occupants.record(&self.tiles);
        (self.resource, self.units)
    }
}

/// `EEGetFarmDropSites` (16) into an empty list: whether any, the sites.
pub fn farm_drop_sites_in(world: &crate::World, unit: u64) -> Vec<u64> {
    let mut notes = super::gather_world::FarmNotes::default();
    let sites = notes.drop_sites(world, unit);
    notes.publish();
    sites
}

/// `EEPickWallPieces`: one piece per tile into `out`.
pub fn ee_units_uu_pick_wall_pieces(
    owner: &dyn GameWorld,
    map: u64,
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
    (unit, player): (u64, u64),
    unit_type: i32,
    _sim_world: &crate::World,
) -> i32 {
    let session = Session::from_world(reader.0);
    let player_id = session.player_id(reader.0, player);
    let (record, overlap) = reader.placed(unit, Some(uu::Overlap::Class(unit_type)));
    let unit = uu::UuView(record);
    let result = uu::standing_of(reader, unit, overlap, player, false);
    let unit_id = recorded_id(&unit);
    let n = Note::for_session(11, Some(session));
    n.i(unit_id).i(player_id).i(unit_type.into()).i(0).i(i64::from(result as i8));
    result
}

/// A tile handle can belong to the editor map even while an RTS map is active.
/// Capture the chain before any host checks. Preserve null nodes in the list.
fn standing_tile(
    world: &crate::World,
    source: super::rec::TileSource,
    player: u64,
) -> (uu::TileOccupancy, i64, Session<'static>) {
    let tile = source.in_world(world).map(crate::world::TileView::from_tile);
    let occupancy = tile
        .map(|tile| {
            let units = tile.units_in(world).map(|u| u.map_or(0, |u| u.handle())).collect();
            uu::TileOccupancy { terrain: tile.terrain_type() as i32, units }
        })
        .unwrap_or_default();
    let session = Session::from_world(world);
    (occupancy, session.player_id(world, player), session)
}

pub(super) struct StandingUnits {
    units: Vec<u64>,
    ids: Vec<u32>,
    player_id: i64,
    session: Session<'static>,
    unit_type: i32,
    standing: i32,
    ignore_owner: bool,
}

impl StandingUnits {
    pub(super) fn finish(self) -> (bool, Vec<u64>) {
        let Self { units, ids, player_id, session, unit_type, standing, ignore_owner } = self;
        let any = !units.is_empty();
        let n = Note::for_session(if standing == 2 { 2 } else { 3 }, Some(session));
        n.i(player_id).i(unit_type.into()).b(ignore_owner).b(any).ids(ids.into_iter());
        (any, units)
    }
}

pub(super) fn standing_units(
    reader: &mut super::uu_cases::View<'_>,
    (player, tile): (u64, super::rec::TileSource),
    (unit_type, standing): (i32, i32),
    ignore_owner: bool,
    _sim_world: &crate::World,
) -> StandingUnits {
    let (occupancy, player_id, session) = standing_tile(reader.0, tile, player);
    let mut units = Vec::new();
    let check = uu::StandingCheck { player, unit_type, ignore_owner };
    uu::collect_standing(reader, &check, &occupancy.units, standing, &mut units);
    let ids = session.unit_ids(reader.0, &units);
    StandingUnits { units, ids, player_id, session, unit_type, standing, ignore_owner }
}

/// `EEIsTileUnblocked` (50).
pub(crate) fn is_tile_unblocked_in_world(world: &crate::World, (player, tile): (u64, u64), unit_class: i32) -> bool {
    let (occupancy, player_id, session) = standing_tile(world, super::rec::TileSource::Handle(tile), player);
    let r = uu::is_tile_unblocked(&mut super::uu_cases::View(world), player, unit_class, occupancy);
    let n = Note::for_session(50, Some(session));
    n.i(player_id).i(unit_class.into()).b(r);
    r
}

/// `EECanStandOn` (8).
pub fn can_stand_on_in(owner: &dyn GameWorld, tile: Tile, unit: u64, sim_world: &crate::World) -> bool {
    super::uu_cases::read_records_in(owner, |reader| super::uu_direct::can_stand_on(reader.0, tile, unit), sim_world)
}

/// `EEFindPlaceOnTile` (4): `io` (the location) gets the spot's x and y (its z stays).
#[allow(clippy::too_many_arguments)]
pub fn find_place_on_tile_in(
    world: &crate::World,
    (unit, unit_class): (u64, Option<UnitClassHandle>),
    [x, y]: Tile,
    size: i32,
    [to_x, to_y]: Tile,
    square: i32,
    io: &mut [f32; 3],
) -> bool {
    let reader = &mut super::uu_cases::View(world);
    let actor = uu::PlacementActor::read(reader, unit, unit_class);
    let session = Session::from_world(reader.0);
    let n = Note::for_session(4, Some(session));
    let class_id = if unit_class.is_none() { -2 } else { i64::from(actor.class.unit_type()) };
    n.i(actor.unit.as_ref().map_or(-2, recorded_id))
        .i(class_id)
        .i(x.into())
        .i(y.into())
        .i(size.into())
        .i(to_x.into())
        .i(to_y.into())
        .i(square.into());
    let mut p = *io;
    let found = uu::place_on_tile(reader, actor, [x, y], size, [to_x, to_y], square, &mut p, world);
    io[0] = p[0];
    io[1] = p[1];
    n.b(found).p(*io);
    found
}

pub(crate) enum Approach {
    Adjacent,
    Firing,
}

fn adjacent_tiles(reader: &mut super::uu_cases::View<'_>, actors: (u64, u64), sim_world: &crate::World) -> Vec<Tile> {
    let (unit, target) = actors;
    let world = reader.0;
    let actor = UnitView::from_world_handle(world, unit).map_or(-2, |u| i64::from(u.id()));
    let dst = UnitView::from_world_handle(world, target);
    let destination = dst.as_ref().map_or(-2, |u| i64::from(u.id()));
    let (x, y) = dst.as_ref().map_or((0, 0), UnitView::tile_xy);
    let size = dst.and_then(|u| u.class_in(world)).map_or(0, |c| c.unit_class().fields.mTileSize);
    let n = Note::for_session(5, Some(Session::from_world(world)));
    n.i(actor).i(destination).i(1).i(0).b(false);
    let tiles = uu::surrounding(reader, actors, [x as i32, y as i32], size, (1, 0), false, sim_world);
    n.t(&tiles);
    tiles
}

pub(crate) fn pick_tile_near_in(
    owner: &dyn GameWorld,
    (unit, container): (u64, u64),
    approach: Approach,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    super::uu_cases::read_records_in(
        owner,
        |reader| {
            let tiles = match approach {
                Approach::Adjacent => adjacent_tiles(reader, (unit, container), sim_world),
                Approach::Firing => {
                    let (origin, range) = crate::combat::leaves::firing_ring_in(reader.0, unit, container);
                    firing_tiles(reader, origin, container, range)
                }
            };
            let actors = (reader.record(unit), reader.record(container));
            let session = Session::from_world(reader.0);
            let n = Note::for_session(7, Some(session));
            n.t(&tiles).i(recorded_id(&actors.0)).i(recorded_id(&actors.1)).b(false);
            let mut p = *io;
            let found = uu::pick_near(&mut reader.0, &tiles, unit, container, actors, false, &mut p, sim_world);
            io[0] = p[0];
            io[1] = p[1];
            n.b(found).p(*io);
            found
        },
        sim_world,
    )
}

/// Safe `EEFindPlacement` (10) over Rust values.
pub fn find_placement_of_in(
    owner: &dyn GameWorld,
    p: &crate::units::uc_produce::FindPlacement,
    m: &mut [[f32; 4]; 4],
    sim_world: &crate::World,
) -> bool {
    let (found, _, transform) =
        PlacementSource::At(*p, GeTransformation { m: *m }).place(owner, sim_world).expect("explicit placement");
    *m = transform.m;
    found
}

pub(super) enum PlacementSource {
    At(super::uc_produce::FindPlacement, GeTransformation),
    Remains(super::uc_create::RemainsSource),
}

impl PlacementSource {
    pub(super) fn place(
        self,
        owner: &dyn GameWorld,
        sim_world: &crate::World,
    ) -> Option<(bool, super::uc_produce::FindPlacement, GeTransformation)> {
        super::uu_cases::read_records_in(
            owner,
            |reader| {
                let (p, mut t) = match self {
                    Self::At(p, t) => (p, t),
                    Self::Remains(source) => source.placement(reader.0)?,
                };
                let found = place_at(reader, p, &mut t, sim_world);
                Some((found, p, t))
            },
            sim_world,
        )
    }
}

/// Keep site selection and the recorded search on the same map.
pub(super) fn place_at(
    reader: &mut super::uu_cases::View<'_>,
    p: super::uc_produce::FindPlacement,
    t: &mut GeTransformation,
    sim_world: &crate::World,
) -> bool {
    let session = Session::from_world(reader.0);
    let search = uu::PlacementSearch::read(reader, p, sim_world);
    let unit_id = session.unit_id(reader.0, p.unit);
    let target_id = session.unit_id(reader.0, p.target);
    let n = Note::for_session(10, Some(session));
    let class_id = if p.class.is_none() { -2 } else { i64::from(search.class.unit_type()) };
    n.p(p.point).i(unit_id).i(class_id).i(p.x.into()).i(p.y.into()).i(p.size.into()).i(p.rings.into());
    n.i(i64::from(p.flags[0])).i(i64::from(p.flags[1])).i(i64::from(p.flags[2])).i(i64::from(p.flags[3])).i(target_id);
    let found = uu::find_placement(&mut reader.0, search, t, sim_world);
    n.b(found).m(&t.m);
    found
}

/// Squared distance from the tile centre to the nearest footprint tile.
pub(crate) fn footprint_distance_in(world: &crate::World, unit: u64, tile: (i32, i32)) -> f32 {
    let record = super::uu_cases::View(world).record(unit);
    let map = super::rec::MapSource::Order.select(world);
    let point = super::uu_adapt::tile_center(tile);
    uu::nearest_footprint_tile_from(record, point, |x, y| map.expect("terrain map").terrain.mesh_z(x, y)).0
}

/// Inputs for [`can_place_unit_on_tile_in`].
pub(crate) struct PlaceTileCheck {
    pub player: u64,
    pub unit: u64,
    pub unit_type: i32,
    pub tile: [i32; 2],
    pub skip_player_checks: bool,
    pub ignore_owner: bool,
}

/// `EECanPlaceUnitOnTile` (49): safe Rust entry point returning `(ok, blockers_flag)`.
pub(crate) fn can_place_unit_on_tile_in(world: &crate::World, req: PlaceTileCheck) -> (bool, Option<bool>) {
    let reader = &mut super::uu_cases::View(world);
    let session = Session::borrowed(&world.shared.recording);
    let site = uu_place::PlacementSite::read(reader, req.unit_type, req.tile);
    let player_id = session.player_id(reader.0, req.player);
    let unit_id = session.unit_id(reader.0, req.unit);
    let n = Note::for_session(49, Some(session));
    n.i(player_id)
        .i(unit_id)
        .i(req.unit_type.into())
        .i(req.tile[0].into())
        .i(req.tile[1].into())
        .i(u8::from(req.skip_player_checks).into());
    n.i(i64::from(req.ignore_owner));
    let mut f = None;
    let ok = uu_place::check_site(
        reader,
        req.player,
        req.unit,
        site,
        req.skip_player_checks,
        req.ignore_owner,
        &mut f,
        world,
    );
    n.b(ok);
    (ok, f)
}

/// Check a new building without an existing unit or blocker flag.
pub fn can_build_at(
    owner: &dyn GameWorld,
    player: u64,
    unit_type: i32,
    tile: Tile,
    ignore_owner: bool,
    sim_world: &crate::World,
) -> bool {
    // The ordinary placement query checks just the anchor. Ground levelling
    // reads all corners of the foundation, even on the diamond map boundary.
    let Some(class) = super::rec::ClassRef::at(unit_type as usize).and_then(|c| c.resolve(sim_world)) else {
        return false;
    };
    let Some(map) = sim_world.map() else { return false };
    let size = class.fields.mTileSize as i64;
    let [x, y] = tile.map(i64::from);
    if !(y..y + size).all(|j| (x..x + size).all(|i| map.terrain.is_valid_tile(i as u32, j as u32))) {
        return false;
    }
    super::uu_cases::read_records_in(
        owner,
        |reader| {
            can_place_unit_on_tile_in(
                reader.0,
                PlaceTileCheck { player, unit: 0, unit_type, tile, skip_player_checks: false, ignore_owner },
            )
            .0
        },
        sim_world,
    )
}

/// `EEPlayerBlockTakes` (13).
pub(crate) fn block_takes_in(
    owner: &dyn GameWorld,
    player: u64,
    unit_type: i32,
    tile: Tile,
    size: [i32; 2],
    sim_world: &crate::World,
) -> bool {
    super::uu_cases::read_records_in(owner, |reader| block_takes_at(reader.0, player, unit_type, tile, size), sim_world)
}

pub(crate) fn block_takes_at(
    world: &crate::World,
    player: u64,
    unit_type: i32,
    [x, y]: Tile,
    [width, height]: [i32; 2],
) -> bool {
    let session = Session::from_world(world);
    let player_id = session.player_id(world, player);
    let n = Note::for_session(13, Some(session));
    n.i(player_id).i(unit_type.into()).i(x.into()).i(y.into()).i(width.into()).i(height.into()).b(false);
    let result = uu_place::block_takes(
        &mut super::uu_cases::View(world),
        player,
        unit_type,
        [x, y],
        [width, height],
        false,
        world,
    );
    n.b(result);
    result
}

/// `EEGetDockShipPlacement` (9): `m` (a `GETransformation`'s matrix) gets the place and yaw.
pub fn dock_ship_placement_in(
    world: &mut crate::World,
    point: [f32; 3],
    (unit_class, unit): (Option<UnitClassHandle>, u64),
    (face_point, facing_only): (bool, bool),
    m: &mut [[f32; 4]; 4],
) -> bool {
    let step = super::step::UnitStep::resolve(world, unit);
    let reader = &mut super::uu_cases::View(step.world);
    let site = uu_place::DockSite::read(reader, unit_class, unit);
    let session = Session::from_world(reader.0);
    let n = Note::for_session(9, Some(session));
    let class_id = if unit_class.is_none() { -2 } else { i64::from(site.class.unit_type()) };
    n.p(point).i(class_id).i(recorded_id(&site.actor)).i(i64::from(face_point)).i(i64::from(facing_only));
    let mut t = GeTransformation { m: *m };
    let launch = uu_place::dock_ship_placement(reader, point, site, face_point, facing_only, &mut t);
    *m = t.m;
    if launch.yaw.is_some() || n.on() {
        let yaw = launch.finish(step, n.on());
        if let Some(yaw) = yaw {
            n.b(launch.found).m(&t.m).f(yaw);
        }
    }
    launch.found
}

/// A spot search may choose a different linked piece. UUTL still records
/// the original target. Resolve both before any pathfinding calls.
enum Spot {
    Resource(uu::UuView),
    Next(uu_spots::FreeTileTarget),
    Wall(uu::UuView),
}

fn find_spot(
    owner: &dyn GameWorld,
    unit: u64,
    target: u64,
    io: &mut [f32; 3],
    read: impl FnOnce(&mut dyn PlacementReader) -> Spot,
    sim_world: &crate::World,
) -> bool {
    super::uu_cases::read_records_in(
        owner,
        |reader| {
            let session = Session::from_world(reader.0);
            let site = read(reader);
            let target_id = match &site {
                Spot::Resource(record) | Spot::Wall(record) => recorded_id(record),
                Spot::Next(_) => session.unit_id(reader.0, target),
            };
            let unit_id = session.unit_id(reader.0, unit);
            let tag = match &site {
                Spot::Resource(_) => 27,
                Spot::Next(_) => 28,
                Spot::Wall(_) => 29,
            };
            let n = Note::for_session(tag, Some(session));
            n.i(unit_id).i(target_id);
            let mut host = reader.0;
            let found = match site {
                Spot::Resource(record) => uu_spots::find_resource_spot(&mut host, unit, target, record, io, sim_world),
                Spot::Next(piece) => uu_spots::find_next_free_tile(&mut host, unit, piece, io, sim_world),
                Spot::Wall(record) => uu_spots::wall_spot(&mut host, unit, target, record, io, sim_world),
            };
            n.b(found).p(*io);
            found
        },
        sim_world,
    )
}

pub fn find_resource_spot_in(
    owner: &dyn GameWorld,
    unit: u64,
    target: u64,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    find_spot(owner, unit, target, io, |reader| Spot::Resource(reader.record(target)), sim_world)
}

pub fn find_next_free_tile_in(
    owner: &dyn GameWorld,
    unit: u64,
    target: u64,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    find_spot(
        owner,
        unit,
        target,
        io,
        |reader| Spot::Next(uu_spots::FreeTileTarget::read(reader, unit, target)),
        sim_world,
    )
}

pub fn wall_spot_in(
    owner: &dyn GameWorld,
    unit: u64,
    target: u64,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    find_spot(owner, unit, target, io, |reader| Spot::Wall(reader.record(target)), sim_world)
}

// ---- round 2 (uu_world.rs) ----

impl uu_world::Dive {
    pub(super) fn sample(self, owner: &dyn GameWorld, at: [f32; 3], sim_world: &crate::World) -> (u64, f32) {
        let (unit, z, tag, id, session) = super::uu_cases::read_records_in(
            owner,
            |reader| {
                let unit = self.unit(reader.0);
                let session = Session::from_world(reader.0);
                let map = reader.map_handle();
                let id = session.unit_id(reader.0, unit);
                let (z, tag) = match self {
                    Self::Placement(_) => (uu_world::seabed_depth(reader, unit, map, at, sim_world), 51),
                    Self::Motion(_) => (uu_world::adjust_dive_depth(reader, unit, map, at, sim_world), 52),
                };
                (unit, z, tag, id, session)
            },
            sim_world,
        );
        let n = Note::for_session(tag, Some(session));
        n.i(id).p(at).p([at[0], at[1], z]);
        (unit, z)
    }
}

/// A filtered walker has no UUTL entry when its class does not match.
/// Capture each footprint before the next contact in the same terrain view.
pub(crate) fn unit_tiles_matching(world: &crate::World, unit: u64, margin: f32, domains: Option<u8>) -> Vec<Tile> {
    if let Some(domains) = domains {
        let matches = super::rec::unit_and_class_in(world, unit)
            .and_then(|(_, class)| class)
            .is_some_and(|class| class.fields.mDomains & domains != 0);
        if !matches {
            return Vec::new();
        }
    }
    let mut tiles = Vec::new();
    let reader = &mut super::uu_cases::View(world);
    let actor = reader.record(unit);
    uu_world::unit_tiles_from(reader, unit, actor, &mut tiles, margin, world);
    if world.shared.recording.active() {
        let n = Note::for_session(53, Some(Session::borrowed(&world.shared.recording)));
        n.i(recorded_id(&actor)).f(margin).t(&[]).t(&tiles);
    }
    tiles
}

pub fn unit_radius_in(world: &crate::World, unit: u64, other: u64) -> f32 {
    let (actor, origin, other_id, transform, session) = {
        let reader = &mut super::uu_cases::View(world);
        let from = reader.record(other);
        let actor = reader.record(unit);
        (
            actor,
            from.0.location,
            recorded_id(&from),
            reader.transform(actor.0.complex),
            Session::borrowed(&world.shared.recording),
        )
    };
    let n = Note::for_session(55, Some(session));
    n.i(recorded_id(&actor)).i(other_id);
    let r = uu_world::unit_radius(&actor, origin, transform);
    n.f(r);
    r
}

/// `EEIsWithinReach` (`at` None, 60) and `EEIsWithinReachOf` (61).
pub(super) fn within_reach_in(world: &crate::World, unit: u64, target: u64, at: Option<[f32; 3]>) -> bool {
    // Resolve the worker and target from the path decision's world. CBRT
    // must still be emitted before the UUTL note is closed.
    let session = Session::borrowed(&world.shared.recording);
    let ids = [unit, target].map(|u| session.unit_id(world, u));
    let distance = uu_world::gather_distance_squared(&mut super::uu_cases::View(world), unit, target, at, world);
    let recording = session.active().then_some(world.shared.recording.as_ref());
    let measurement = crate::combat::cg_query::cgq_in_gather_reach(world, distance, unit, target);
    let n = Note::for_session(if at.is_none() { 60 } else { 61 }, Some(session));
    if let Some(p) = at {
        n.p(p);
    }
    n.i(ids[0]).i(ids[1]);
    let r = measurement.finish(recording);
    n.b(r);
    r
}

/// `EEIsFootprintVisibleTo` (62).
pub fn footprint_visible_in(world: &crate::World, unit: u64, player: u64) -> bool {
    let (id, player_id, visible, session) = {
        let reader = &mut super::uu_cases::View(world);
        let session = Session::borrowed(&world.shared.recording);
        let map = reader.map_handle();
        let record = reader.record(unit);
        let player_id = session.player_id(reader.0, player);
        (recorded_id(&record), player_id, uu_world::footprint_visible(reader, record, map, player), session)
    };
    let n = Note::for_session(62, Some(session));
    n.i(id).i(player_id).b(visible);
    visible
}

/// `EEGetEscapePoint` (18) is only called, and recorded, for computer units.
pub(super) fn computer_escape_point(world: &crate::World, unit: u64) -> Option<[f32; 2]> {
    let reader = &mut super::uu_cases::View(world);
    let player = UnitView::from_world_handle(world, unit)?.player_in(world)?;
    if player.computer_player_handle() == 0 {
        return None;
    }
    let mut point = [0.; 2];
    let record = reader.record(unit);
    let result = uu_world::escape_point(reader, unit, record.0.complex, &mut point, world);
    let n = Note::for_session(18, Some(Session::borrowed(&world.shared.recording)));
    n.i(recorded_id(&record)).b(result).f(point[0]).f(point[1]);
    result.then_some(point)
}

/// Record the unit, class and player in one visit. The movement calls run
/// afterwards because they can change the site and its occupants.
fn note_site(
    w: &crate::World,
    unit: u64,
    class: Option<UnitClassHandle>,
    player: u64,
    [x, y]: Tile,
    force: bool,
) -> Note<'static> {
    let n = Note::for_session(71, Some(Session::from_world(w)));
    if n.on() {
        let kind = if class.is_none() {
            -2
        } else {
            crate::world::ClassView::from_world_handle(w, class).map_or(0, |c| c.unit_type() as i64)
        };
        let side = if player == 0 {
            -2
        } else {
            crate::world::PlayerView::from_world_handle(w, player).map_or(0, |p| i64::from(p.id()))
        };
        n.i(super::uu_note::unit_id_in(w, unit)).i(kind).i(side).i(x.into()).i(y.into()).b(force);
    }
    n
}

pub(crate) fn step_aside_in(owner: &dyn GameWorld, site: uu_world::ClearanceSite, sim_world: &mut crate::World) {
    use super::uu_world_ops::Records;
    let mut state = None;
    while let Some((movement, stream)) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let (_, scan) = state.get_or_insert_with(|| {
                let w = reader.0;
                let uu_world::SiteInputs { unit, class, player, at, force } = site.resolve(w);
                let note = note_site(w, unit, class, player, at, force);
                (note, uu_world::SiteClearance::new(reader, unit, (class, player, at), force))
            });
            Some((scan.next_move(reader)?, reader.utility_stream()))
        },
        sim_world,
    ) {
        super::uu_world_ops::step_aside(&mut super::uu_cases::OwnedOps(owner), movement, stream, sim_world);
    }
}

/// `EEBuildWall` (73).
pub fn build_wall(owner: &dyn GameWorld, group: u64, pieces: &[u64], sim_world: &mut crate::World) {
    uu_world::build_wall(&mut Scoped(owner), group, pieces, sim_world);
}

pub enum WallSource {
    Class { class: Option<UnitClassHandle>, player: u64 },
    Technology { technology: i32, player: u64 },
}

impl From<(Option<UnitClassHandle>, u64)> for WallSource {
    fn from((class, player): (Option<UnitClassHandle>, u64)) -> Self {
        Self::Class { class, player }
    }
}

/// `EEPlanWall` (74) appends new pieces to the supplied plan.
pub fn plan_wall_in(
    owner: &dyn GameWorld,
    ([start_x, start_y], [end_x, end_y]): ([f32; 2], [f32; 2]),
    source: impl Into<WallSource>,
    mut placement: uu_world::WallPlacement<'_>,
    skip_player_checks: bool,
    pieces: &mut Vec<u64>,
    sim_world: &mut crate::World,
) {
    use super::uu_world::{WallAction, WallPlan};
    enum Progress {
        Deliver,
        Apply(WallAction),
        Done,
    }
    let foundation = matches!(placement, uu_world::WallPlacement::Foundation);
    let source = source.into();
    let player = match source {
        WallSource::Class { player, .. } | WallSource::Technology { player, .. } => player,
    };
    let mut active = None;
    loop {
        let action = super::player::PlayerEdit::run(
            owner,
            player,
            |edit| {
                let world = &mut *edit.world;
                let (plan, note) = active.get_or_insert_with(|| {
                    let class = match source {
                        WallSource::Class { class, .. } => class,
                        WallSource::Technology { technology, .. } => {
                            super::tech_cases::wall_class_in(world, player, i64::from(technology))
                        }
                    };
                    let wall = uu_world::WallClass::read(&mut super::uu_cases::View(world), class);
                    let session = Session::from_world(world);
                    let player_id = session.player_id(world, player);
                    let prefix = session.unit_ids(world, pieces);
                    let note = Note::for_session(74, Some(session));
                    note.f(start_x)
                        .f(start_y)
                        .f(end_x)
                        .f(end_y)
                        .i(wall.record_type())
                        .i(player_id)
                        .i(i64::from(foundation));
                    note.i(i64::from(skip_player_checks)).ids(prefix.into_iter());
                    let plan = WallPlan::new(
                        &mut &*world,
                        [start_x, start_y],
                        [end_x, end_y],
                        wall,
                        player,
                        foundation,
                        world,
                    );
                    (plan, note)
                });
                loop {
                    match plan.next(&mut super::uu_cases::View(world), skip_player_checks, world) {
                        Some(WallAction::CheckCost(class)) => {
                            let class = super::rec::ClassRef::from(class).resolve(world);
                            let owner = world.player_by_handle(player);
                            let tech = class.map_or(0, |class| world.technology_of(owner, class));
                            let allowed = super::player_kind::can_produce_in(
                                world,
                                player,
                                (tech, ee_data::known::unit::CITIZEN as _, 1),
                                true,
                                3,
                                None,
                            );
                            plan.priced(allowed);
                            // Delivery can change terrain. Keep the price decision,
                            // then examine the tile exactly once after delivery.
                            if world.has_outputs() {
                                return Progress::Deliver;
                            }
                        }
                        Some(action) => return Progress::Apply(action),
                        None => {
                            if note.on() {
                                note.ids(super::uu_note::unit_ids_in(world, pieces).into_iter());
                            }
                            return Progress::Done;
                        }
                    }
                }
            },
            sim_world,
        );
        match action {
            Progress::Apply(action) => active.as_ref().expect("active wall").0.apply(
                &mut Scoped(owner),
                action,
                &mut placement,
                pieces,
                sim_world,
            ),
            Progress::Deliver => continue,
            Progress::Done => break,
        }
    }
}

/// `EEShapeWall` (76) (its raised corners unused but noted).
pub fn shape_wall_in(
    owner: &dyn GameWorld,
    complex: u64,
    map: u64,
    ([x, y], corner): (Tile, i32),
    sim_world: &mut crate::World,
) {
    super::uu_cases::read_records_in(
        owner,
        |reader| {
            let raised = reader.0.map_by_handle(map).map_or(0, |m| m.raised_corners(x as u32, y as u32));
            WallShape::read(reader.0, complex, raised)
        },
        sim_world,
    )
    .apply(owner, corner, sim_world);
}

/// The wall and its geometry are selected after creation, before animation
/// callbacks. The placement returns the final transform for tracing.
pub(super) struct WallShape {
    complex: u64,
    raised: i32,
    id: i64,
    transform: GeTransformation,
    session: Session<'static>,
}

impl WallShape {
    pub(super) fn read(world: &crate::World, complex: u64, raised: i32) -> Self {
        let actor = UnitView::from_world_handle(world, complex);
        let id = actor.as_ref().map_or(-2, |u| i64::from(u.id()));
        let transform = GeTransformation { m: actor.map(|u| u.transform_in(world)).unwrap_or_default() };
        Self { complex, raised, id, transform, session: Session::from_world(world) }
    }
    pub(super) fn apply(self, owner: &dyn GameWorld, corner: i32, sim_world: &mut crate::World) -> u64 {
        let n = Note::for_session(76, Some(self.session));
        n.i(self.id).i(corner.into()).i(self.raised.into());
        let final_pose = uu_world::shape_wall(&mut Scoped(owner), self.complex, corner, self.transform, sim_world);
        if n.on() {
            n.m(&final_pose);
        }
        self.complex
    }
}

/// `EEIsTileTopAbove` (77) (`wall`: the wall found, 0 for none).
pub fn tile_top_above_in(
    owner: &dyn GameWorld,
    [x, y]: Tile,
    height: f32,
    bare: bool,
    sim_world: &crate::World,
) -> (bool, u64) {
    let (top, id, session) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let session = Session::from_world(reader.0);
            let top = uu_world::TileTop::read(reader, [x, y]);
            let id = session.unit_id(reader.0, top.wall);
            (top, id, session)
        },
        sim_world,
    );
    let n = Note::for_session(77, Some(session));
    n.i(x.into()).i(y.into()).f(height).i(i64::from(bare));
    let (above, found) = top.above(&mut Scoped(owner), height, bare, sim_world);
    n.i(id).b(above);
    (above, found)
}

/// `EEIsLineBlocked` (78) (`wall` Some when a tile was asked, `last`: the last free tile).
pub fn line_blocked_in(world: &crate::World, [x1, y1]: Tile, [x2, y2]: Tile) -> (bool, Option<u64>, [i32; 2]) {
    let reader = &mut super::uu_cases::View(world);
    let endpoints = uu_world::LineEndpoints::read(reader, [x1, y1], [x2, y2]);
    let n = Note::for_session(78, Some(Session::borrowed(&world.shared.recording)));
    n.i(x1.into()).i(y1.into()).i(x2.into()).i(y2.into());
    let (blocked, found, last_x, last_y) = uu_world::check_line(reader, endpoints);
    n.b(blocked).i(last_x.into()).i(last_y.into());
    (blocked, found, [last_x, last_y])
}

/// `EEGetPathLengthTo` (80) (`tile` in and out).
pub fn path_length_to_in(
    owner: &dyn GameWorld,
    unit: u64,
    tile: &mut [i32; 2],
    limit: u32,
    walls: bool,
    sim_world: &mut crate::World,
) -> f32 {
    let (record, map, session) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let (record, session) = recorded_actor(reader.0, unit);
            let map = super::rec::MapSource::Order
                .select(reader.0)
                .map(|m| uu::PublishedMap { handle: m.as_handle(), size: m.size() as i32 })
                .unwrap_or_default();
            (record, map, session)
        },
        sim_world,
    );
    let n = Note::for_session(80, Some(session));
    n.i(recorded_id(&record)).i(tile[0].into()).i(tile[1].into()).i(limit.into()).i(i64::from(walls));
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
    n.f(r).i(tile[0].into()).i(tile[1].into());
    r
}

/// `EEComputeSoundParameters` whole: returns `[volume, pan, pitch]`.
pub fn compute_sound_in(volume: f32, at: [f32; 3], sim_world: &crate::World) -> [f32; 3] {
    let camera = super::audio::sound_camera(sim_world, Some(at));
    let recording = &sim_world.shared.recording;
    super::audio::project_audio(&sim_world.camera, recording, camera, volume, at)
}

/// `EEEditorCanPlace` (72).
pub fn editor_can_place_in(world: &crate::World, player: u64, unit_type: i32, at: [f32; 3], [x, y]: Tile) -> bool {
    let reader = &mut super::uu_cases::View(world);
    let site = uu_place::PlacementSite::read(reader, unit_type, [x, y]);
    let session = Session::borrowed(&reader.0.shared.recording);
    let player_id = session.player_id(reader.0, player);
    let n = Note::for_session(72, Some(session));
    n.i(player_id).i(unit_type.into()).p(at).i(x.into()).i(y.into());
    let result = uu_world::editor_can_place(reader, player, at, site, world);
    n.b(result);
    result
}

fn deposit_trace(
    world: &crate::World,
    container: u64,
    carrier: u64,
    credit: uu_world::DepositCredit,
    player: u64,
    res_type: u32,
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
    let class = unit.and_then(|u| world.class(u.unit.mUnitClass?));
    let store = crate::units::rec::unit_in(world, container);
    let now = world.simulation_time_ms() as i32;

    let b_id = unit.map_or(0, |u| u.rts.mUnitID);
    let b_cls = class.map_or(0, |c| c.fields.mUnitType);
    let a_id = store.map_or(0, |u| u.rts.mUnitID);
    let super::uu_world::DepositCredit { carried, amount, bonus, .. } = credit;
    let msg = format!(
        "unit={} cls={} res={} carried={} amount={} bonus={:.3} store={} t={}",
        b_id,
        b_cls,
        res_type,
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
pub fn deposit_load_in(owner: &dyn GameWorld, unit: u64, container: u64, sim_world: &mut crate::World) {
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
        let pause = (|world: &mut crate::World| {
            let deposit = match stage {
                Stage::Begin => {
                    let (load, session) = recorded_actor(world, unit);
                    let container_id = session.unit_id(world, container);
                    let mut deposit = uu_world::deposit_load(&mut View(world), unit, container, load, world);
                    let n = note.insert(Note::for_session(84, Some(session)));
                    n.i(recorded_id(&load));
                    n.i(container_id).i(i64::from(load.resource_amount())).i(i64::from(load.resource_type()));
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
            let credit = deposit.record();
            let (player, kind) = credit.credit(world, container, unit);
            if let Some((player, msg)) = deposit_trace(world, container, unit, credit, player, kind) {
                return Some(Pause::Trace(player, msg, credit));
            }
            credit.finish(world, container, unit);
            None
        })(sim_world);
        stage = match pause {
            None => return,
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
    pub unit: u64,
    pub point: [f32; 3],
    pub reset_path: bool,
}

impl uu_reads::VolcanoSite {
    /// Resolve each current complex unit after the previous movement callback.
    /// A surviving outside waypoint takes priority over the surrounding ring.
    pub fn displacement(&self, world: &mut crate::World, part: u64, tiles: &mut Vec<Tile>) -> Option<Displacement> {
        let unit = world.units().handle_of(world.units().get_by_handle(part)?.unit.mComplexUnit?)?;
        let actor = UnitView::from_world_handle(world, unit)?;
        let class = actor.class_in(world).expect("a unit has a class");
        if !uu_reads::is_unit_movable(actor.hit_points(), class.category(), class.unit_class().fields.mMaxVelocity) {
            return None;
        }
        let source = super::rec::unit_mut_in(world, unit)?;
        if let Some(point) = super::waypoints::advance_outside(source, self.area) {
            return Some(Displacement { unit, point, reset_path: false });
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
            let tile = reader.tile_handle(map.as_handle(), [x, y]);
            if !stand_check(&mut reader, [x, y], unit, tile, world) {
                continue;
            }
            let actor = world.units().get_by_handle(unit).expect("displaced unit");
            let class = world.class(actor.unit.mUnitClass.expect("displaced unit class")).expect("live class");
            let mut point = [x as f32 + 0.5, y as f32 + 0.5, z];
            if class.fields.mDomains & uu::k::UU_MOVEMENT_AIR != 0 {
                point[2] = super::ucn_noted::height_at_in(world, Some(class.as_handle()), unit, point);
            } else if map.terrain.is_valid_tile(x as u32, y as u32) {
                point[2] = map.terrain.mesh_z(point[0], point[1]);
            }
            return Some(Displacement { unit, point, reset_path: true });
        }
        None
    }
}

/// `EEGetDistanceSquared`: the squared ground distance between two complex units.
pub fn distance_squared_in(world: &crate::World, unit: u64, other: u64) -> f32 {
    let [a, b] = {
        let reader = &mut super::uu_cases::View(world);
        [unit, other]
            .map(|handle| UnitView::from_world_handle(reader.0, handle).map_or([0.0; 3], |u| u.location_in(reader.0)))
    };
    Ge2DPoint { x: a[0], y: a[1] }.distance_to_squared(Ge2DPoint { x: b[0], y: b[1] })
}

/// `EEGetAimPoint` (63).
pub fn aim_point_in(owner: &dyn GameWorld, unit: u64, target: [f32; 3], sim_world: &crate::World) -> [f32; 3] {
    let ((id, position, range), recording) = super::uu_cases::read_records_in(
        owner,
        |reader| {
            let world = reader.0;
            let input = UnitView::from_world_handle(world, unit).map_or((-2, [0.0; 3], 0.0), |u| {
                (i64::from(u.id()), u.location_in(world), u.stats().map_or(0.0, |s| s.range()))
            });
            (input, Session::from_world(world))
        },
        sim_world,
    );
    let n = Note::for_session(63, Some(recording));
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
    out: &mut Vec<u64>,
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
        RegionFilter::Morale { slot, .. } => crate::app::active::player_at(world, *slot).unwrap_or(0),
        _ => 0,
    };
    let footprint = |handle| {
        let Some(u) = world.units().get_by_handle(handle) else { return Default::default() };
        let size = u.unit.mUnitClass.and_then(|class| world.class(class)).map_or(0, |c| c.fields.mTileSize);
        ([u.rts.mTileX, u.rts.mTileY], u.rts.mUnitID, size)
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
                u.player_in(world).map_or(0, |p| p.handle()) == owner
                    && u.hit_points() as i32 > 0
                    && u.is_built()
                    && area.includes(u.tile_xy(), class.tile_size())
                    && types.contains(&(class.unit_type() as i32))
            }),
        }
    };
    uu_reads::units_in_rectangle(regions, rect, footprint, keep, out)
}

/// `EEGetUnitsNear` (the units within `radius` of `center`).
pub fn units_near_in(world: &crate::World, center: [f32; 3], radius: f32) -> Vec<u64> {
    let mut out = Vec::new();
    collect_matching(world, uu_reads::near_rect(center, radius), RegionFilter::Near(center, radius), &mut out);
    out
}

/// `EEGetUnitsInRadius`: the units around (x, y).
pub fn units_in_radius_in(world: &crate::World, [x, y]: [f32; 2], radius: f32) -> Vec<u64> {
    let mut units = Vec::new();
    if let Some(rect) = uu_reads::radius_rect([x, y], radius) {
        collect_matching(world, rect, RegionFilter::All, &mut units);
    }
    units
}
