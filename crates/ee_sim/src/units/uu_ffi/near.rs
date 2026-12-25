//! Units on tiles, in a radius and of a player.

use super::*;

/// Two EEGetSortedRingTiles records, emitted inner ring first. Their
/// combined distance sort starts with the outer ring for equal distances.
pub(super) fn firing_tiles(
    reader: &mut super::super::uu_cases::View<'_>,
    from: [f32; 3],
    target: Option<UnitHandle>,
    range: i32,
) -> Vec<Tile> {
    let square = super::super::rec::unit_and_class_in(reader.0, target)
        .map(|(u, class)| {
            let [x, y] = u.rts.tile_or_far();
            [x, y, class.map_or(0, |c| c.fields.tile_size)]
        })
        .unwrap_or_default();
    let [x, y, size] = square;
    let [inner, outer] = [range, range.wrapping_add(1)].map(|radius| {
        let n = Note::begin(reader.0, 6);
        n.p(from).i(x.into()).i(y.into()).i(size.into()).i(radius.into()).i(0);
        let tiles = uu::sorted_ring_tiles_in(reader, from, square, radius, 0);
        n.t(&tiles);
        tiles
    });
    uu::combine_rings(from, inner, outer)
}

/// Capture the existing prefix and appended occupants under the same borrow.
/// Utility notes are emitted outside the roster walk.
pub(super) struct UnitsOn {
    pub(super) before: usize,
    count: i32,
    pub(super) ids: Vec<u32>,
}

impl UnitsOn {
    pub(super) fn collect(
        reader: &mut super::super::uu_cases::View<'_>,
        tiles: &[Tile],
        units: &mut Vec<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Self {
        let before = units.len();
        let count = uu::units_on_in(reader, tiles, units);
        Self { before, count, ids: noted_units(reader.0, units) }
    }

    pub(super) fn record(self, tiles: &[Tile], world: &crate::World) {
        let n = Note::begin(world, 42);
        n.t(tiles).appended(self.ids, self.before, self.count);
    }
}

pub(in crate::units) fn units_on_tiles(
    reader: &mut super::super::uu_cases::View<'_>,
    tiles: &[Tile],
    units: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) {
    UnitsOn::collect(reader, tiles, units, sim_world).record(tiles, reader.0)
}

/// `EEGetUnitsOnTile` (41): record the count and return the ordered list.
pub fn units_on_tile_in(world: &crate::World, [x, y]: Tile) -> Vec<UnitHandle> {
    let mut units = Vec::new();
    let count = uu::units_on_in(&mut super::super::uu_cases::View(world), &[[x, y]], &mut units);
    let ids = noted_units(world, &units);
    let n = Note::begin(world, 41);
    n.i(x.into()).i(y.into()).i(count.into()).ids(ids.into_iter());
    units
}

/// `EEGetUnitsInRectangle` (38) into a Rust list (appended).
impl uu_reads::VolcanoSite {
    pub fn collect_units(&self, world: &crate::World, units: &mut Vec<UnitHandle>) {
        units_in_rectangle_in(&mut super::super::uu_cases::View(world), self.area, units);
    }
}

/// `EEGetWallUnitsOfTypeOnTiles` (43): appended to `units`; their number.
pub(in crate::units) fn units_of_type_on_tiles_in(
    reader: &mut super::super::uu_cases::View<'_>,
    tiles: &[Tile],
    unit_type: ClassId,
    units: &mut Vec<UnitHandle>,
    _sim_world: &crate::World,
) -> i32 {
    let before = units.len();
    let count = uu::units_of_type_on_tiles_in(reader, tiles, None, unit_type, units);
    let ids = noted_units(reader.0, units);
    let n = Note::begin(reader.0, 43);
    n.t(tiles).i(unit_type.raw().into()).appended(ids, before, count);
    count
}

/// `EEGetTileUnitOfType` (39).
pub(crate) fn tile_unit_of_type_in(world: &crate::World, [x, y]: Tile, unit_type: ClassId) -> Option<UnitHandle> {
    let r = uu::tile_unit_of_type_in(&mut super::super::uu_cases::View(world), [x, y], unit_type, None);
    let id = noted_unit(world, r);
    let n = Note::begin(world, 39);
    n.i(x.into()).i(y.into()).i(unit_type.raw().into()).i(id);
    r
}

/// `EEGetPlayerUnitsOfType` (40): appended to `units`; their number.
pub fn player_units_of_type_in(
    owner: &dyn GameWorld,
    unit_type: ClassId,
    index: i32,
    units: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) -> i32 {
    units_of_player(owner, unit_type, PlayerSource::Slot(index), units, sim_world)
}

pub(in crate::units) enum PlayerSource {
    Slot(i32),
    Handle(Option<PlayerHandle>),
    /// Gate highlighting defaults to player zero for a missing owner.
    WallOwner(Option<PlayerHandle>),
}

/// A production search starts with a player handle. Resolve its slot with
/// the roster, and skip the capture if the player no longer exists.
pub(in crate::units) fn units_of_player(
    owner: &dyn GameWorld,
    unit_type: ClassId,
    source: PlayerSource,
    units: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) -> i32 {
    let Some(search) = super::super::uu_cases::read_records_in(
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
    search.record(sim_world)
}

/// Resolve the roster and replay IDs on the same borrow as the action
/// initiating a search. Publish the utility record after that borrow ends.
#[must_use]
pub(crate) struct PlayerUnits {
    unit_type: ClassId,
    index: i32,
    before: usize,
    count: i32,
    ids: Vec<u32>,
}

impl PlayerUnits {
    pub(crate) fn collect(world: &crate::World, unit_type: ClassId, index: i32, units: &mut Vec<UnitHandle>) -> Self {
        let before = units.len();
        let player = if let Some(view) = crate::world::WorldView::from_world(world) {
            view.player(index as usize)
        } else {
            usize::try_from(index)
                .ok()
                .and_then(crate::ids::PlayerId::from_index)
                .and_then(|id| crate::world::PlayerView::from_world(world, id))
        };
        let handles = player.into_iter().flat_map(|p| p.units_in(world)).map(|unit| unit.key());
        let count = uu::player_units_of_type_in(&mut super::super::uu_cases::View(world), handles, unit_type, units);
        Self { unit_type, index, before, count, ids: noted_units(world, units) }
    }

    pub(crate) fn record(self, world: &crate::World) -> i32 {
        let n = Note::begin(world, 40);
        n.i(self.unit_type.raw().into()).i(self.index.into()).appended(self.ids, self.before, self.count);
        self.count
    }
}
