//! A complete placed population. The x chain, tile lists and combat search
//! lists have independent tie orders. Store each in traversal order. The
//! terrain and optional empty region grid belong to the caller. Untiled
//! actors participate in traversal and checksums without a tile reference,
//! tile list or combat region. A mapless chain records side zero.
use super::{Row, UnitArchive};
use crate::{
    ids::{SavedUnitId, TilePos},
    units::{
        kinds::{class_kinds_of, ClassKinds},
        placement::link_in,
    },
    world::{
        unit::{Before, UnitsById},
        Map,
    },
    World,
};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};
use ee_data::known;
use std::collections::{BTreeMap, BTreeSet};

/// Each placement format adds fields to the preceding one. The same
/// format determines the archive tag, the node records and the list bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlacementFormat {
    Tiled,
    Chain,
    TileFootprints,
    RegionFootprints,
}

impl PlacementFormat {
    fn tile_flags(self) -> bool {
        self != Self::Tiled
    }

    fn tile_footprints(self) -> bool {
        matches!(self, Self::TileFootprints | Self::RegionFootprints)
    }

    fn region_widths(self) -> bool {
        self == Self::RegionFootprints
    }
}

type Rows = BTreeMap<SavedUnitId, Row>;
type Lists = BTreeMap<usize, Vec<SavedUnitId>>;
/// The placed tile of a unit whose rows were checked to have one on the map.
fn tile_pos(rts: &crate::world::unit_fields::EeUnitsRtsUnitFields) -> TilePos {
    let [x, y] = rts.tile_or_far();
    TilePos::new(x as u16, y as u16)
}

const NO_COMPLEX: SavedUnitId = SavedUnitId::new(u32::MAX);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Node {
    id: SavedUnitId,
    tiled: bool,
    // BuildingClearance registers every region under the class square,
    // even when the map has no tiles in one corner of that square.
    region_width: u16,
}

fn building(kinds: crate::units::kinds::ClassKinds) -> bool {
    kinds.is(ClassKinds::BUILDING | ClassKinds::FORTRESS)
}

// Mirror EeCombatUnitRegions::footprint (signed division for
// zero-width classes), clipping to the table before walking.
fn region_axis(coord: i32, width: u16, size: usize, side: usize) -> std::ops::RangeInclusive<i32> {
    let end = (coord + i32::from(width) - 1) / size as i32;
    coord / size as i32..=end.min(side as i32 - 1)
}

fn region_width(
    class: Option<&crate::world::UnitClass>,
    tile: [i32; 2],
    size: usize,
    side: usize,
) -> Result<u16, &'static str> {
    let Some(class) = class.filter(|c| building(class_kinds_of(c.fields.category))) else { return Ok(1) };
    let width = u16::try_from(class.fields.tile_size).map_err(|_| "invalid combat region footprint")?;
    // Keep the original format whenever membership is just the origin,
    // including large buildings entirely within one combat region.
    let side = side.div_ceil(size);
    Ok(if tile.into_iter().all(|v| region_axis(v, width, size, side) == region_axis(v, 1, size, side)) {
        1
    } else {
        width
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Placement {
    side: usize,
    region_size: usize,
    chain: Vec<Node>,
    tile_only: Vec<SavedUnitId>,
    tiles: Lists,
    regions: Lists,
}

fn dimensions(map: &Map) -> Result<(usize, usize), &'static str> {
    let side = usize::try_from(map.size()).map_err(|_| "invalid map side")?;
    if side == 0 || side > usize::from(u16::MAX) || map.grid_len() != side * side {
        return Err("unsupported unit terrain");
    }
    let Some(regions) = map.unit_regions_ref() else { return Ok((side, 0)) };
    let size = usize::try_from(regions.size()).map_err(|_| "invalid region size")?;
    if size == 0 || side.div_ceil(size).pow(2) != regions.count() {
        return Err("invalid region grid");
    }
    Ok((side, size))
}

fn empty_lists(world: &World) -> bool {
    world.units().chain_first.is_none()
        && world.map().is_none_or(|map| {
            (0..map.tile_array_len()).all(|i| map.tile_by_array_index(i).unwrap().is_units_empty())
                && map
                    .unit_regions_ref()
                    .is_none_or(|table| (0..table.count()).all(|i| table.at(i).unwrap().is_empty()))
        })
}

impl Placement {
    pub(super) fn capture(
        world: &World,
        ids: &UnitsById,
        mut placed: BTreeSet<SavedUnitId>,
        mut tile_only: Vec<SavedUnitId>,
        complete: bool,
    ) -> Result<Option<Self>, &'static str> {
        if let Some(table) = world.map().and_then(|map| map.standalone_influence.as_deref()) {
            if !complete || !table.matches_placement(world) {
                return Err("influence table differs from unit placement");
            }
        }
        if placed.is_empty() && tile_only.is_empty() {
            if complete && !empty_lists(world) {
                return Err("unit lists without placed units");
            }
            return Ok(None);
        }
        tile_only.sort_unstable();
        let saved = |handle: crate::ids::UnitHandle| ids.saved(world, handle).map_err(|_| "invalid placed unit");
        let (side, region_size) = world.map().map(dimensions).transpose()?.unwrap_or_default();
        let mut chain = Vec::new();
        let mut prev = Before::Head;
        let mut next = world.units().chain_first;
        while let Some(key) = next {
            let unit = world.units().get(key).ok_or("broken unit chain")?;
            let link = unit.tile_node.ok_or("missing chain node")?;
            let handle = unit.key().ok_or("broken unit chain")?;
            let id = saved(handle)?;
            if !placed.remove(&id) || link.prev != Some(prev) {
                return Err("duplicate, foreign or mislinked placed unit");
            }
            let tiled = unit.rts.tile.is_some();
            let region_width = if tiled && region_size != 0 {
                let tile = unit.rts.tile_or_far();
                region_width(unit.unit.unit_class.and_then(|id| world.class(id)), tile, region_size, side)?
            } else {
                1
            };
            chain.push(Node { id, tiled, region_width });
            prev = Before::Unit(handle);
            next = match link.next {
                None => None,
                Some(next) => Some(world.units().id_of_handle(next).ok_or("stale chain link")?),
            };
        }
        if !placed.is_empty() {
            return Err("placed unit missing from chain");
        }
        let mut tiles = Lists::new();
        let mut regions = Lists::new();
        let Some(map) = world.map() else {
            return Ok(Some(Self { side: 0, region_size: 0, chain, tile_only, tiles, regions }));
        };
        let mut occupied = BTreeSet::new();
        for i in 0..map.grid_len() {
            let Some(tile) = map.tile_by_grid_index(i).filter(|t| !t.is_units_empty()) else { continue };
            if !occupied.insert(tile.key()) {
                return Err("aliased unit tile");
            }
            tiles.insert(i, tile.units().iter().copied().map(saved).collect::<Result<_, _>>()?);
        }
        if (0..map.tile_array_len())
            .any(|i| map.tile_by_array_index(i).is_some_and(|t| !t.is_units_empty() && !occupied.contains(&t.key())))
        {
            return Err("detached occupied tile");
        }
        if let Some(table) = map.unit_regions_ref() {
            for i in 0..table.count() {
                let Some(list) = table.at(i).filter(|list| !list.is_empty()) else { continue };
                let units = list.iter().map(|&h| h.map_or(Ok(NO_COMPLEX), saved));
                regions.insert(i, units.collect::<Result<_, _>>()?);
            }
        }
        Ok(Some(Self { side, region_size, chain, tile_only, tiles, regions }))
    }

    pub(super) fn contains_tiled(&self, ids: &BTreeSet<SavedUnitId>) -> bool {
        self.tile_holders().any(|id| ids.contains(&id))
    }

    pub(super) fn tile_holders(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.tiles.values().flatten().copied()
    }

    pub(super) fn format(&self) -> PlacementFormat {
        let mut tiled = 0;
        for node in &self.chain {
            if node.region_width != 1 {
                return PlacementFormat::RegionFootprints;
            }
            tiled += usize::from(node.tiled);
        }
        if !self.tile_only.is_empty() || self.tile_holders().count() > tiled {
            PlacementFormat::TileFootprints
        } else if tiled != self.chain.len() {
            PlacementFormat::Chain
        } else {
            PlacementFormat::Tiled
        }
    }

    fn tiled(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.chain.iter().filter(|n| n.tiled).map(|n| n.id).chain(self.tile_only.iter().copied())
    }

    pub(super) fn validate(&self, rows: &Rows, cargo: &super::Cargo) -> Result<(), &'static str> {
        if (self.chain.is_empty() && self.tile_only.is_empty())
            || (self.side == 0 && self.region_size != 0)
            || self.side > usize::from(u16::MAX)
            || self.region_size > i32::MAX as usize
        {
            return Err("invalid unit grid");
        }
        let mut seen = BTreeSet::new();
        let mut regions = Lists::new();
        let mut remaining: usize = self.regions.values().map(Vec::len).sum();
        let departed: BTreeSet<_> = cargo.spell_departures().collect();
        let mut last_x = None;
        for &Node { id, tiled, region_width } in &self.chain {
            let row = rows.get(&id).ok_or("unknown placed unit")?;
            if !seen.insert(id) || !row.valid || row.node_freed {
                return Err("invalid unit chain entry");
            }
            // A spell can leave its passenger in the x chain while
            // removing the tile. The off-map sentinel sorts before x=0.
            if !tiled && region_width == 1 && last_x.is_none() && departed.contains(&id) {
                continue;
            }
            let [x, y] = row.tile.map(|v| v as usize);
            let limit = if self.side == 0 { usize::from(u16::MAX) + 1 } else { self.side };
            if last_x.is_some_and(|prev| x < prev) || x >= limit || y >= limit {
                return Err("invalid unit chain order or coordinates");
            }
            last_x = Some(x);
            let class = row.binding.class.as_ref();
            let kinds = class.map_or(ClassKinds::NONE, |c| class_kinds_of(c.category));
            if region_width != 1 && (!tiled || self.region_size == 0 || !building(kinds)) {
                return Err("unexpected combat region footprint");
            }
            if !tiled {
                continue;
            }
            if self.side == 0 {
                return Err("tiled unit without terrain");
            }

            let size = self.region_size;
            if size == 0
                || kinds.is(ClassKinds::MISSILE | ClassKinds::PROJECTILE)
                || (!building(kinds)
                    && class.is_some_and(|c| [known::unit::WAYPOINT, known::unit::PATHPOINT].contains(&c.kind)))
            {
                continue;
            }
            let side = self.side.div_ceil(size);
            let member = if row.idle.is_some() { id } else { NO_COMPLEX };
            let [xs, ys] = row.tile.map(|coord| region_axis(coord, region_width, size, side));
            let count = xs.clone().count() * ys.clone().count();
            if region_width != 1 && count == 1 {
                return Err("redundant combat region footprint");
            }
            remaining = remaining.checked_sub(count).ok_or("missing region occupants")?;
            for rx in xs {
                for ry in ys.clone() {
                    regions.entry(rx as usize * side + ry as usize).or_default().push(member);
                }
            }
        }
        // Native placement publishes unlinked units on the terrain, but
        // only linked units enter the x chain and combat search regions.
        for &id in &self.tile_only {
            if !seen.insert(id) || !rows.get(&id).is_some_and(|row| row.valid) {
                return Err("invalid tile-only unit");
            }
        }
        if self.regions.len() != regions.len() {
            return Err("missing or extra occupied regions");
        }
        for (index, mut units) in regions {
            let mut list = self.regions.get(&index).ok_or("misplaced region list")?.clone();
            list.sort_unstable();
            units.sort_unstable();
            if units != list {
                return Err("inconsistent region membership");
            }
        }
        let tiled = self.tiled().collect::<BTreeSet<_>>();
        let mut occupied = BTreeSet::new();
        for (&index, list) in &self.tiles {
            if index >= self.side * self.side {
                return Err("invalid tile index");
            }
            for &id in list {
                if !tiled.contains(&id) || !occupied.insert((id, index)) {
                    return Err("inconsistent tile membership");
                }
            }
        }
        for id in tiled {
            let [x, y] = rows[&id].tile.map(|v| v as usize);
            if x >= self.side || y >= self.side || !occupied.contains(&(id, y * self.side + x)) {
                return Err("missing unit origin");
            }
        }
        Ok(())
    }

    /// A footprint clips to the installed map, including its diamond holes.
    /// Check the exact cells before mutating the destination or accepting a save.
    pub(super) fn check_footprints(&self, world: &World, rows: &Rows) -> Result<(), &'static str> {
        let Some(map) = world.map() else { return Ok(()) };
        if self.region_size != 0 {
            for node in self.chain.iter().filter(|n| n.tiled) {
                let class = rows[&node.id].binding.class.as_ref().and_then(|c| world.class(c.id));
                if region_width(class, rows[&node.id].tile, self.region_size, self.side)? != node.region_width {
                    return Err("class combat region footprint mismatch");
                }
            }
        }
        let mut actual = self
            .tiles
            .iter()
            .flat_map(|(&index, list)| list.iter().map(move |&id| (id, index)))
            .collect::<BTreeSet<_>>();
        for id in self.tiled() {
            let row = &rows[&id];
            let size = match &row.binding.class {
                Some(c) => crate::units::uck_dispatch::footprint_size(world.class(c.id).ok_or("missing unit class")?),
                None => 1,
            };
            let [x, y] = row.tile.map(|v| v as usize);
            for tx in x..self.side.min(x + size as usize) {
                for ty in y..self.side.min(y + size as usize) {
                    let index = ty * self.side + tx;
                    if map.tile_by_grid_index(index).is_some() && !actual.remove(&(id, index)) {
                        return Err("missing footprint tile");
                    }
                }
            }
        }
        if !actual.is_empty() {
            return Err("unexpected footprint tile");
        }
        Ok(())
    }

    /// A fresh destination may have holes, but every occupied coordinate
    /// must resolve uniquely and no existing links may be overwritten.
    pub(super) fn check_empty(&self, world: &World) -> Result<(), &'static str> {
        if self.side == 0 && world.map().is_none() && empty_lists(world) {
            return Ok(());
        }
        let map = world.map().ok_or("missing destination map")?;
        if map.standalone_influence.is_some()
            || dimensions(map)? != (self.side, self.region_size)
            || !empty_lists(world)
        {
            return Err("destination map does not match empty terrain");
        }
        let mut occupied = BTreeMap::new();
        for &i in self.tiles.keys() {
            let tile = map.tile_by_grid_index(i).ok_or("missing occupied tile")?;
            occupied.insert(tile.key(), i);
        }
        for i in 0..map.grid_len() {
            if map.tile_by_grid_index(i).and_then(|t| occupied.get(&t.key())).is_some_and(|&index| index != i) {
                return Err("aliased destination tile");
            }
        }
        Ok(())
    }

    pub(super) fn attach(&self, world: &mut World, ids: &UnitsById) {
        let mut previous = Before::Head;
        for &Node { id, tiled, .. } in &self.chain {
            let key = ids.resolve(id).expect("validated unit");
            let unit = world.units_mut().get_mut(key).expect("validated unit");
            unit.rts.tile = tiled.then(|| tile_pos(&unit.rts));
            unit.rts.tile_node = Some(key);
            unit.tile_node = Some(Default::default());
            let handle = unit.key().expect("validated handle");
            link_in(world, handle, previous);
            previous = Before::Unit(handle);
        }
        for &id in &self.tile_only {
            let key = ids.resolve(id).expect("validated unit");
            let rts = &mut world.units_mut().get_mut(key).unwrap().rts;
            rts.tile = Some(tile_pos(rts));
        }
        let handle = |world: &World, id| {
            world.units().key_of(ids.resolve(id).expect("validated unit")).expect("validated handle")
        };
        for (&index, units) in &self.tiles {
            // add_unit_raw prepends, while combat regions append.
            for &id in units.iter().rev() {
                world.units_mut().add_holder(ids.resolve(id).expect("validated tile unit"));
                let unit = handle(world, id);
                world.map_mut().unwrap().tile_by_grid_index_mut(index).unwrap().add_unit_raw(unit);
            }
        }
        if self.region_size != 0 {
            let side = self.side.div_ceil(self.region_size);
            for (&index, units) in &self.regions {
                for &id in units {
                    let unit = (id != NO_COMPLEX).then(|| handle(world, id));
                    world.map_mut().unwrap().unit_regions_mut().unwrap().add(
                        (index / side) as u32,
                        (index % side) as u32,
                        unit,
                    );
                }
            }
        }
    }
}

impl UnitArchive {
    /// Tiles per map side and tiles per combat region (zero for no grid).
    pub(crate) fn placement_dimensions(&self) -> Option<(usize, usize)> {
        self.placement.as_ref().map(|order| (order.side, order.region_size))
    }

    pub(super) fn new_placement(&self, world: &World, current: &Self) -> Result<Option<&Placement>, &'static str> {
        match (&self.placement, &current.placement) {
            (Some(order), None) => {
                order.check_empty(world)?;
                order.check_footprints(world, &self.rows)?;
                Ok(Some(order))
            }
            (Some(order), Some(existing))
                if order == existing
                    && order
                        .chain
                        .iter()
                        .map(|node| node.id)
                        .chain(order.tile_only.iter().copied())
                        .all(|id| self.rows[&id].tile == current.rows[&id].tile) =>
            {
                Ok(None)
            }
            (None, None) => Ok(None),
            _ => Err("destination placement mismatch"),
        }
    }
}

impl Placement {
    pub(super) fn write(&self, file: &mut MemoryBuffer, format: PlacementFormat) -> ee_base::fs::Result<()> {
        file.write_u32(self.side as u32)?;
        file.write_u32(self.region_size as u32)?;
        file.write_u32(self.chain.len() as u32)?;
        for node in &self.chain {
            file.write_u32(node.id.raw())?;
            if format.tile_flags() {
                file.write_u8(u8::from(node.tiled))?;
            }
            if format.region_widths() {
                file.write_u16(node.region_width)?;
            }
        }
        if format.tile_footprints() {
            file.write_u32(self.tile_only.len() as u32)?;
            for id in &self.tile_only {
                file.write_u32(id.raw())?;
            }
        }
        for lists in [&self.tiles, &self.regions] {
            file.write_u32(lists.len() as u32)?;
            for (&index, list) in lists {
                file.write_u32(index as u32)?;
                file.write_u32(list.len() as u32)?;
                for id in list {
                    file.write_u32(id.raw())?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, count: usize, format: PlacementFormat) -> ee_base::fs::Result<Self> {
        use ee_base::fs::Error::Failed;
        let side = file.read_u32()? as usize;
        let region_size = file.read_u32()? as usize;
        let read_units = |file: &mut MemoryBuffer, limit| {
            let n = file.read_u32()? as usize;
            if n == 0 || n > limit {
                return Err(Failed);
            }
            (0..n).map(|_| file.read_u32().map(SavedUnitId::new)).collect::<ee_base::fs::Result<Vec<_>>>()
        };
        let len = file.read_u32()? as usize;
        if (!format.tile_footprints() && len == 0) || len > count {
            return Err(Failed);
        }
        let mut chain = Vec::with_capacity(len);
        for _ in 0..len {
            let id = SavedUnitId::new(file.read_u32()?);
            let tiled = if format.tile_flags() {
                match file.read_u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Failed),
                }
            } else {
                true
            };
            let region_width = if format.region_widths() { file.read_u16()? } else { 1 };
            chain.push(Node { id, tiled, region_width });
        }
        let mut tile_only = Vec::new();
        if format.tile_footprints() {
            let n = file.read_u32()? as usize;
            if n > count - len {
                return Err(Failed);
            }
            for _ in 0..n {
                let id = SavedUnitId::new(file.read_u32()?);
                if tile_only.last().is_some_and(|&last| last >= id) {
                    return Err(Failed);
                }
                tile_only.push(id);
            }
        }
        if format == PlacementFormat::Chain && chain.iter().all(|node| node.tiled) {
            return Err(Failed);
        }
        let mut read_lists = |footprint: bool| {
            let mut remaining = chain.len() + tile_only.len();
            let mut lists = Lists::new();
            for _ in 0..file.read_u32()? {
                let index = file.read_u32()? as usize;
                if lists.last_key_value().is_some_and(|(&last, _)| last >= index) {
                    return Err(Failed);
                }
                let units = read_units(file, remaining)?;
                if !footprint {
                    remaining -= units.len();
                }
                lists.insert(index, units);
            }
            Ok(lists)
        };
        let tiles = read_lists(format.tile_footprints())?;
        let regions = read_lists(format.region_widths())?;
        let order = Self { side, region_size, chain, tile_only, tiles, regions };
        if format != order.format() {
            return Err(Failed);
        }
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_uses_the_smallest_format_that_keeps_each_link() {
        use PlacementFormat::*;

        let id = SavedUnitId::new(1);
        let mut order = Placement {
            side: 2,
            region_size: 1,
            chain: vec![Node { id, tiled: true, region_width: 1 }],
            tile_only: vec![],
            tiles: BTreeMap::from([(0, vec![id])]),
            regions: BTreeMap::new(),
        };
        let round_trip = |order: &Placement, format| {
            let mut buffer = MemoryBuffer::new(256, true, 1);
            order.write(&mut buffer, format).unwrap();
            let mut input = MemoryBuffer::over(buffer.contents().into(), 256, true);
            Placement::read(&mut input, 1, format)
        };
        assert_eq!(order.format(), Tiled);
        assert_eq!(&round_trip(&order, Tiled).unwrap(), &order);
        for extra in [Chain, TileFootprints, RegionFootprints] {
            assert!(round_trip(&order, extra).is_err());
        }

        order.chain[0].tiled = false;
        order.tiles.clear();
        assert_eq!(order.format(), Chain);
        assert_eq!(&round_trip(&order, Chain).unwrap(), &order);
        assert!(round_trip(&order, TileFootprints).is_err());

        order.chain[0].tiled = true;
        order.tiles = BTreeMap::from([(0, vec![id]), (1, vec![id])]);
        assert_eq!(order.format(), TileFootprints);
        assert_eq!(&round_trip(&order, TileFootprints).unwrap(), &order);
        assert!(round_trip(&order, RegionFootprints).is_err());

        order.chain[0].region_width = 2;
        assert_eq!(order.format(), RegionFootprints);
        assert_eq!(&round_trip(&order, RegionFootprints).unwrap(), &order);

        order.chain.clear();
        order.tile_only.push(id);
        assert_eq!(order.format(), TileFootprints);
        assert_eq!(&round_trip(&order, TileFootprints).unwrap(), &order);
    }
}
