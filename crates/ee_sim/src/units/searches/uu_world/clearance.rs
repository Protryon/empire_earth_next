//! Units that make room for a building.

use super::*;

// ---- the buildings' footprint and regions ----

/// The origin is always visited, including for zero-size footprints. After
/// the origin, walk x first and then y within each column.
pub(crate) fn footprint_order([x, y]: Tile, size: i32) -> impl Iterator<Item = Tile> {
    let columns = x..x.wrapping_add(size);
    let rows = y..y.wrapping_add(size);
    std::iter::once([x, y]).chain(columns.flat_map(move |tx| rows.clone().map(move |ty| [tx, ty])).skip(1))
}

/// Commit tile membership and its ownership together. Only a final release
/// needs to yield to the class destructor. The cursor then resumes at the
/// next tile, checking that the original map is still active.
pub(in crate::units) fn link_footprint(
    mut step: super::super::step::UnitStep<'_>,
    map: Option<MapHandle>,
    tiles: &mut impl Iterator<Item = Tile>,
    add: bool,
) -> Option<super::super::cu_records::FinalRelease> {
    let unit = step.handle?;
    for [x, y] in tiles {
        let Some(active) = step.world.map_mut().filter(|m| map.is_none() || m.key() == map) else { break };
        let Some(tile) = active.tile_mut(x.into(), y.into()) else { continue };
        if add {
            tile.add_unit_raw(unit);
            step.retain();
        } else if tile.remove_unit_raw(unit) {
            if let Some(last) = super::super::cu_records::FinalRelease::take(step.world, step.handle) {
                return Some(last);
            }
        }
    }
    None
}

/// Keep a snapshot of the current tile only. Moving or killing an occupant
/// can change a later tile, or the eligibility of the next unit on this one.
pub(super) struct SiteOccupants {
    map: Option<MapHandle>,
    tiles: SiteTiles,
    at: Tile,
    occupants: std::vec::IntoIter<Option<UnitHandle>>,
}

impl SiteOccupants {
    pub(super) fn new(reader: &mut dyn PlacementReader, tiles: SiteTiles) -> Self {
        Self { map: reader.map_handle(), tiles, at: [0; 2], occupants: Vec::new().into_iter() }
    }

    pub(super) fn next(&mut self, reader: &mut dyn PlacementReader) -> Option<Option<UnitHandle>> {
        loop {
            if let Some(unit) = self.occupants.find(|unit| unit.is_some()) {
                return Some(unit);
            }
            self.at = self.tiles.next()?;
            self.occupants = reader.occupants(self.map, self.at).into_iter();
        }
    }
}

/// A building's square is walked lazily. Gates and runways provide an
/// explicit list whose order was fixed before the first movement.
pub(super) enum SiteTiles {
    Square { columns: std::ops::Range<i32>, rows: std::ops::Range<i32>, y: i32 },
    Footprint(std::vec::IntoIter<Tile>),
}

impl SiteTiles {
    fn square([x, y]: Tile, size: i32) -> Self {
        Self::Square { columns: x..x.wrapping_add(size), rows: y..y.wrapping_add(size), y }
    }

    pub(super) fn next(&mut self) -> Option<Tile> {
        match self {
            Self::Footprint(tiles) => tiles.next(),
            Self::Square { columns, rows, y } => {
                if columns.start >= columns.end || rows.start >= rows.end {
                    return None;
                }
                let at = [columns.start, *y];
                *y += 1;
                if *y == rows.end {
                    columns.start += 1;
                    *y = rows.start;
                }
                Some(at)
            }
        }
    }
}

/// A building enters the region table before any ambient units are cleared.
/// Reload the next link after the last callback for this piece.
pub(in crate::units) struct BuildingClearance {
    pub(super) site: SiteOccupants,
    link: Option<Option<UnitHandle>>,
}

impl BuildingClearance {
    pub(in crate::units) fn register(world: &mut crate::World, u: UuView, add: bool) -> bool {
        u.on_map()
            && world.change_footprint(
                crate::units::uu_tiles::TileSquare::new(u.tile(), u.class().tile_size()),
                u.0.complex,
                add,
            )
    }

    pub(in crate::units) fn begin(world: &mut crate::World, u: UuView, add: bool) -> Option<Self> {
        if !Self::register(world, u, add) {
            return None;
        }
        let class = u.class();
        if matches!(
            class.category(),
            EEUnitCategory::kUnitCategoryNavalBuilding | EEUnitCategory::kUnitCategorySpaceBuilding
        ) && class.air_traffic_type() != 0
        {
            return None;
        }
        Some(Self::piece(&mut super::super::uu_cases::View(world), u))
    }

    fn piece(reader: &mut dyn PlacementReader, u: UuView) -> Self {
        Self {
            site: SiteOccupants::new(reader, SiteTiles::square(u.tile(), u.class().tile_size())),
            link: u.on_map().then_some(u.0.complex),
        }
    }

    pub(in crate::units) fn next_removal(&mut self, world: &mut crate::World) -> Option<Option<UnitHandle>> {
        loop {
            while let Some(unit) = self.site.next(&mut super::super::uu_cases::View(world)) {
                if super::super::step::UnitStep::for_tick(world, unit).prepare_ambient_removal() {
                    return Some(unit);
                }
            }
            let mut reader = super::super::uu_cases::View(world);
            let next = reader.linked_part(self.link?, true)?;
            let piece = reader.record(Some(next));
            *self = Self::piece(&mut reader, piece);
        }
    }
}

/// Resolve the initial footprint and capture inputs together before issuing
/// any movement. A replacement keeps the source tile for the UUTL record.
#[derive(Clone, Copy)]
pub(crate) enum ClearanceSite {
    Current { unit: Option<UnitHandle> },
    Unpack { source: Option<UnitHandle>, replacement: Option<UnitHandle>, player: Option<PlayerHandle> },
    Volcano { caster: Option<UnitHandle>, class: ClassId, at: Tile },
}

#[derive(Debug, PartialEq)]
pub(in crate::units) struct SiteInputs {
    pub unit: Option<UnitHandle>,
    pub class: Option<UnitClassHandle>,
    pub player: Option<PlayerHandle>,
    pub at: Tile,
    pub force: bool,
}

impl ClearanceSite {
    pub(in crate::units) fn resolve(self, world: &crate::World) -> SiteInputs {
        match self {
            Self::Current { unit } => {
                let u = crate::world::UnitView::from_world_handle(world, unit).expect("a unit");
                let (x, y) = u.tile_or_far();
                SiteInputs {
                    unit,
                    class: u.class_in(world).map(|c| c.handle()),
                    player: u.player_in(world).map(|p| p.key()),
                    at: [x as i32, y as i32],
                    force: false,
                }
            }
            Self::Unpack { source, replacement, player } => {
                let old = world.units().get_by_handle(source).expect("source retained during replacement");
                SiteInputs {
                    unit: replacement,
                    class: super::super::rec::unit_class_handle_in(world, replacement),
                    player,
                    at: old.rts.tile_or_far(),
                    force: true,
                }
            }
            Self::Volcano { caster, class, at } => {
                let caster = super::super::unit_queries::UnitQueries { unit: caster, class: None }.resolve(world);
                SiteInputs {
                    unit: None,
                    class: world.class(class).map(|class| class.as_handle()),
                    player: super::super::rec::player_key_in(world, caster.unit().and_then(|u| u.rts.player)),
                    at,
                    force: true,
                }
            }
        }
    }
}

/// `EEStepAsideFromSite` stops at each movement. The original footprint
/// stays fixed, while commands, ownership and flying height are live.
pub(in crate::units) struct SiteClearance {
    pub(super) site: SiteOccupants,
    pub(super) player: Option<PlayerHandle>,
    pub(super) class: Option<UnitClassHandle>,
    pub(super) force: bool,
}

#[derive(Debug, PartialEq)]
pub struct SiteMove {
    pub player: Option<PlayerHandle>,
    pub class: Option<UnitClassHandle>,
    pub force: bool,
    pub complex: Option<UnitHandle>,
    pub id: i32,
    pub at: Tile,
}

impl SiteClearance {
    pub(in crate::units) fn new(
        reader: &mut dyn PlacementReader,
        unit: Option<UnitHandle>,
        (class, player, at): (Option<UnitClassHandle>, Option<PlayerHandle>, Tile),
        force: bool,
    ) -> Self {
        let tiles = if unit.is_some() {
            let mut tiles = Vec::new();
            let u = reader.record(unit);
            crate::units::uu::footprint_from(reader, u, &mut tiles);
            SiteTiles::Footprint(tiles.into_iter())
        } else {
            let size = UuClassView(reader.class_record_for(class).fields, class).tile_size();
            let half = floor_unsigned(size as f32 * 0.5) as i32;
            SiteTiles::square(at.map(|coordinate| coordinate.wrapping_sub(half)), size)
        };
        Self { site: SiteOccupants::new(reader, tiles), player, class, force }
    }

    pub(in crate::units) fn next_move(&mut self, reader: &mut dyn PlacementReader) -> Option<SiteMove> {
        while let Some(other) = self.site.next(reader) {
            let o = reader.record(other).0;
            if o.complex.is_none() || o.foundation {
                continue;
            }
            let c = reader.record(o.complex).0;
            if !UuView(o).is_valid() || o.tile.is_none() || c.has_stats == 0 || c.class_fields.is_none() {
                continue;
            }
            let cc = UuView(c).class();
            if (cc.family() != known::family::ANIMAL || c.stats_attack != 0.0) && !self.force {
                if o.player != self.player
                    && (o.player.is_none() || self.player.is_none() || reader.hostile(self.player, o.player_id))
                {
                    continue;
                }
                if !matches!(
                    c.command,
                    EEUnitActionID::kActionIdle
                        | EEUnitActionID::kActionWaitForOpenPosition
                        | EEUnitActionID::kActionGatherResource
                ) {
                    continue;
                }
            }
            if !cc.can_fly() || c.location[2] <= reader.height(c.tile) {
                return Some(SiteMove {
                    player: self.player,
                    class: self.class,
                    force: self.force,
                    complex: o.complex,
                    id: c.rts.unit_id as i32,
                    at: self.site.at,
                });
            }
        }
        None
    }
}
