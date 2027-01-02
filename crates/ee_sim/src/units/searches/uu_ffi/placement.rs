//! Whether a unit or a building may stand somewhere, and the next place where it may.

use super::*;

/// UUTL 4. Gatherers search the entire requested tile, with a one-tile
/// footprint based at that same tile. The record includes both coordinates.
pub fn find_place_on_tile_in(
    world: &crate::World,
    (unit, unit_class): (Option<UnitHandle>, Option<UnitClassHandle>),
    tile @ [x, y]: Tile,
    io: &mut [f32; 3],
) -> bool {
    let reader = &mut super::super::uu_cases::View(world);
    let actor = uu::PlacementActor::read(reader, unit, unit_class);
    let n = Note::begin(world, 4);
    let class_id = if unit_class.is_none() { -2 } else { actor.class.unit_type().raw().into() };
    let area = uu_tiles::TileSquare::new(tile, 1);
    n.i(actor.unit.as_ref().map_or(-2, recorded_id))
        .i(class_id)
        .i(x.into())
        .i(y.into())
        .i(area.side.into())
        .i(x.into())
        .i(y.into())
        .b(true);
    let found = uu::place_on_tile(reader, actor, uu::SubTileSearch::Whole(area), io);
    n.b(found).p(*io);
    found
}

pub(crate) enum Approach {
    Adjacent,
    Firing,
}

fn adjacent_tiles(
    reader: &mut super::super::uu_cases::View<'_>,
    actors: (Option<UnitHandle>, Option<UnitHandle>),
) -> Vec<Tile> {
    let (unit, target) = actors;
    let world = reader.0;
    let actor = UnitView::from_world_handle(world, unit).map_or(-2, |u| i64::from(u.id()));
    let dst = UnitView::from_world_handle(world, target);
    let destination = dst.as_ref().map_or(-2, |u| i64::from(u.id()));
    let (x, y) = dst.as_ref().map_or((0, 0), UnitView::tile_or_far);
    let size = dst.and_then(|u| u.class_in(world)).map_or(0, |c| c.unit_class().fields.tile_size);
    let n = Note::begin(world, 5);
    n.i(actor).i(destination).i(1).i(0).b(false);
    let tiles = uu::surrounding(reader, actors, uu_tiles::TileSquare::new([x as i32, y as i32], size), 1, 0, false);
    n.t(&tiles);
    tiles
}

pub(crate) fn pick_tile_near_in(
    owner: &dyn GameWorld,
    (unit, container): (Option<UnitHandle>, Option<UnitHandle>),
    approach: Approach,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    super::super::uu_cases::read_records_in(
        owner,
        |reader| {
            let tiles = match approach {
                Approach::Adjacent => adjacent_tiles(reader, (unit, container)),
                Approach::Firing => {
                    let (origin, range) = crate::combat::leaves::firing_ring_in(reader.0, unit, container);
                    firing_tiles(reader, origin, container, range)
                }
            };
            let actors = (reader.record(unit), reader.record(container));
            let n = Note::begin(reader.0, 7);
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

pub(in crate::units) enum PlacementSource {
    At(super::super::uc_produce::FindPlacement, GeTransformation),
    Remains(super::super::uc_create::RemainsSource),
}

impl PlacementSource {
    pub(in crate::units) fn place(
        self,
        owner: &dyn GameWorld,
        sim_world: &crate::World,
    ) -> Option<(bool, super::super::uc_produce::FindPlacement, GeTransformation)> {
        super::super::uu_cases::read_records_in(
            owner,
            |reader| {
                let (p, mut t) = match self {
                    Self::At(p, t) => (p, t),
                    Self::Remains(source) => source.placement(reader.0)?,
                };
                let found = place_at(reader, p, &mut t, sim_world, |_| true);
                Some((found, p, t))
            },
            sim_world,
        )
    }
}

/// Keep site selection and the recorded search on the same map.
pub(in crate::units) fn place_at(
    reader: &mut super::super::uu_cases::View<'_>,
    p: super::super::uc_produce::FindPlacement,
    t: &mut GeTransformation,
    sim_world: &crate::World,
    available: impl Fn([f32; 3]) -> bool,
) -> bool {
    let search = uu::PlacementSearch::read(reader, p, sim_world);
    let unit_id = noted_unit(reader.0, p.unit);
    let target_id = noted_unit(reader.0, p.target);
    let n = Note::begin(reader.0, 10);
    let class_id = if p.class.is_none() { -2 } else { search.class.unit_type().raw().into() };
    let [x, y] = p.footprint.origin;
    n.p(p.point).i(unit_id).i(class_id).i(x.into()).i(y.into()).i(p.footprint.side.into()).i(p.rings.into());
    n.b(p.corners).b(p.include_center).b(p.face_point).b(p.linked).i(target_id);
    let found = uu::find_placement(&mut reader.0, search, t, sim_world, available);
    n.b(found).m(&t.m);
    found
}

/// Squared distance from the tile centre to the nearest footprint tile.
pub(crate) fn footprint_distance_in(world: &crate::World, unit: Option<UnitHandle>, tile: (i32, i32)) -> f32 {
    let record = super::super::uu_cases::View(world).record(unit);
    let map = super::super::rec::MapSource::Order.select(world);
    let (x, y) = tile;
    let point = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
    uu::nearest_footprint_tile_from(record, point, |x, y| map.expect("terrain map").terrain.mesh_z(x, y)).0
}

/// UUTL 49 records the decision after both blocker passes.
pub(crate) fn can_place_unit_on_tile_in(
    world: &crate::World,
    unit_type: ClassId,
    tile: Tile,
    rules: uu_place::PlacementRules,
) -> uu_place::PlacementResult {
    let reader = &mut super::super::uu_cases::View(world);
    let site = uu_place::PlacementSite::read(reader, unit_type, tile);
    let player_id = noted_player(reader.0, rules.player);
    let unit_id = noted_unit(reader.0, rules.unit);
    let n = Note::begin(world, 49);
    n.i(player_id)
        .i(unit_id)
        .i(unit_type.raw().into())
        .i(tile[0].into())
        .i(tile[1].into())
        .i(i64::from(rules.skip_player_checks))
        .i(i64::from(rules.ignore_owner));
    let result = uu_place::check_site(reader, site, rules);
    n.b(result.allowed());
    result
}

/// `EECanPlace` tests the editor's exact position under the free camera.
/// All normal previews check a new unit on the requested tile with the
/// player's visibility, reachability and ownership rules.
pub fn can_place_at(
    world: &crate::World,
    free_camera: bool,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    at: [f32; 3],
    tile: Tile,
) -> bool {
    if free_camera {
        return editor_can_place_in(world, player, unit_type, at, tile);
    }
    let rules = uu_place::PlacementRules { player, ..Default::default() };
    can_place_unit_on_tile_in(world, unit_type, tile, rules).allowed()
}

/// Site search and order admission both need the full strip. The normal
/// anchor test can classify a stationary friendly building as movable when
/// ignoring ownership. Use construction's blocker rules instead.
pub(crate) fn airport_open(
    world: &crate::World,
    player: Option<PlayerHandle>,
    tile: Tile,
    side: i32,
    margin: bool,
    explored: impl Fn(i32, i32) -> bool,
) -> bool {
    let Some(map) = world.map() else { return false };
    if side <= 0 || side > map.rts.size || !map.terrain.is_valid_tile(tile[0] as u32, tile[1] as u32) {
        return false;
    }
    let facing = super::super::cls_building::facing_quarter(world, tile[0], tile[1]);
    let ([x, y], [width, height]) = uu::airport_block(tile, side, facing);
    let pad = i32::from(margin);
    let valid = |i, j| map.terrain.is_valid_tile(i as u32, j as u32) && explored(i, j);
    if !(y - pad..y + height + pad).all(|j| (x - pad..x + width + pad).all(|i| valid(i, j))) {
        return false;
    }
    let span = [width + 2 * pad, height + 2 * pad];
    block_takes_at(world, player, known::unit::B_AIRPORT, [x - pad, y - pad], span)
}

/// Check a new building without an existing unit or blocker flag.
pub fn can_build_at(
    owner: &dyn GameWorld,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    tile: Tile,
    ignore_owner: bool,
    sim_world: &crate::World,
) -> bool {
    // The ordinary placement query checks just the anchor. Ground levelling
    // reads all corners of the foundation, even on the diamond map boundary.
    let Some(class) = super::super::rec::ClassRef::at(unit_type.index()).and_then(|c| c.resolve(sim_world)) else {
        return false;
    };
    if unit_type == known::unit::B_AIRPORT {
        return airport_open(sim_world, player, tile, class.fields.tile_size, false, |_, _| true);
    }
    let Some(map) = sim_world.map() else { return false };
    let size = class.fields.tile_size as i64;
    let [x, y] = tile.map(i64::from);
    if !(y..y + size).all(|j| (x..x + size).all(|i| map.terrain.is_valid_tile(i as u32, j as u32))) {
        return false;
    }
    super::super::uu_cases::read_records_in(
        owner,
        |reader| {
            can_place_unit_on_tile_in(
                reader.0,
                unit_type,
                tile,
                uu_place::PlacementRules { player, ignore_owner, ..Default::default() },
            )
            .allowed()
        },
        sim_world,
    )
}

/// `EEPlayerBlockTakes` (13).
pub(crate) fn block_takes_in(
    owner: &dyn GameWorld,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    tile: Tile,
    size: [i32; 2],
    sim_world: &crate::World,
) -> bool {
    super::super::uu_cases::read_records_in(
        owner,
        |reader| block_takes_at(reader.0, player, unit_type, tile, size),
        sim_world,
    )
}

pub(crate) fn block_takes_at(
    world: &crate::World,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    [x, y]: Tile,
    [width, height]: [i32; 2],
) -> bool {
    let player_id = noted_player(world, player);
    let n = Note::begin(world, 13);
    n.i(player_id).i(unit_type.raw().into()).i(x.into()).i(y.into()).i(width.into()).i(height.into()).b(false);
    let result = uu_place::block_takes(
        &mut super::super::uu_cases::View(world),
        player,
        unit_type,
        [x, y],
        [width, height],
        false,
    );
    n.b(result);
    result
}

/// `EEGetDockShipPlacement` (9): `m` (a `GETransformation`'s matrix) gets the place and yaw.
pub fn dock_ship_placement_in(
    world: &mut crate::World,
    point: [f32; 3],
    (unit_class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    (face_point, facing_only): (bool, bool),
    m: &mut [[f32; 4]; 4],
) -> bool {
    let step = super::super::step::UnitStep::resolve(world, unit);
    let reader = &mut super::super::uu_cases::View(step.world);
    let site = uu_place::DockSite::read(reader, unit_class, unit);
    let n = Note::begin(reader.0, 9);
    let class_id = if unit_class.is_none() { -2 } else { site.class.unit_type().raw().into() };
    n.p(point).i(class_id).i(recorded_id(&site.actor)).i(i64::from(face_point)).i(i64::from(facing_only));
    let mut t = GeTransformation { m: *m };
    let launch = uu_place::dock_ship_placement(reader, point, site, face_point, facing_only, &mut t);
    *m = t.m;
    let n = n.pause();
    if launch.yaw.is_some() || n.on() {
        let yaw = launch.finish(step, n.on());
        if let Some(yaw) = yaw {
            n.resume(world).b(launch.found).m(&t.m).f(yaw);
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
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    io: &mut [f32; 3],
    read: impl FnOnce(&mut dyn PlacementReader) -> Spot,
    sim_world: &crate::World,
) -> bool {
    super::super::uu_cases::read_records_in(
        owner,
        |reader| {
            let site = read(reader);
            let target_id = match &site {
                Spot::Resource(record) | Spot::Wall(record) => recorded_id(record),
                Spot::Next(_) => noted_unit(reader.0, target),
            };
            let unit_id = noted_unit(reader.0, unit);
            let tag = match &site {
                Spot::Resource(_) => 27,
                Spot::Next(_) => 28,
                Spot::Wall(_) => 29,
            };
            let n = Note::begin(reader.0, tag);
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
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    find_spot(owner, unit, target, io, |reader| Spot::Resource(reader.record(target)), sim_world)
}

pub fn find_next_free_tile_in(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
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
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    io: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    find_spot(owner, unit, target, io, |reader| Spot::Wall(reader.record(target)), sim_world)
}

// ---- round 2 (uu_world.rs) ----

impl uu_world::Dive {
    pub(in crate::units) fn sample(
        self,
        owner: &dyn GameWorld,
        at: [f32; 3],
        sim_world: &crate::World,
    ) -> (Option<UnitHandle>, f32) {
        let (unit, z, tag, id) = super::super::uu_cases::read_records_in(
            owner,
            |reader| {
                let unit = self.unit(reader.0);
                let map = reader.map_handle();
                let id = noted_unit(reader.0, unit);
                let (z, tag) = match self {
                    Self::Placement(_) => (uu_world::seabed_depth(reader, unit, map, at, sim_world), 51),
                    Self::Motion(_) => (uu_world::adjust_dive_depth(reader, unit, map, at, sim_world), 52),
                };
                (unit, z, tag, id)
            },
            sim_world,
        );
        let n = Note::begin(sim_world, tag);
        n.i(id).p(at).p([at[0], at[1], z]);
        (unit, z)
    }
}
