//! `EEInfluenceTable` (RTTI EEInfluenceTable > RTSRegionTable<std::pair<unsigned long, long> >, 0xa5589..0xa5c31)
//! whole in Rust: per map region (9 x 9 tiles) and player, the summed influence (`EEUnitClass::mInfluence`, +0x244)
//! of the units there, and the total. The live world owns the table and its region size.
//!
//! The original held a `std::vector<std::pair<player, value>>` per region with `players + 1` entries (`Init` pushed
//! `(i, 0)` for each player, then the total); the pairs' first members were the indices, so the values are one flat
//! array here, `players + 1` per region, regions in the original's order (`x * regions_y + y`).
//!
//! Kept: the region count per side is `UMCeilUnsigned(size / 9.0f)`; a region outside the grid reads 0 (the
//! coordinates as unsigned: a negative one is off the grid); `GetValue` of a player past the entries reads 0 (the
//! route planner passes -1); the removals clamp at 0; `SumValue`'s rectangle is not clipped, `SumOthersValue`'s and
//! `SumEnemyValue`'s start corner is clipped at 0. The enemies are read through the world's views: the players at
//! war with the given one (`enemies[id] != 0`), player 0 only when asked.

use crate::ids::{PlayerHandle, PlayerId};
use ee_base::random::float_to_long;

use crate::world::{PlayerView, WorldView};

/// Region totals in tile order.
#[derive(Debug, PartialEq, Eq)]
pub struct EeCpInfluence {
    regions_x: u32,
    regions_y: u32,
    region_size: i32,
    players: u32,
    values: Vec<i32>,
}

/// A rectangle of regions or tiles, edges included (`U2DRectangle<long>`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCpRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// `UMCeilUnsigned`: rounded to nearest, then up when below.
fn ceil_unsigned(v: f32) -> u32 {
    let mut r = float_to_long(v) as u32;
    if (r as f32) < v {
        r = r.wrapping_add(1);
    }
    r
}

impl EeCpInfluence {
    /// `EEInfluenceTable(map, players)`: `RTSRegionTable(map, region_size)` and `Init` (every entry 0).
    pub fn new(map_size: u32, region_size: i32, players: u32) -> EeCpInfluence {
        let count = ceil_unsigned(map_size as f32 / region_size as f32);
        let regions = count as usize * count as usize;
        EeCpInfluence {
            regions_x: count,
            regions_y: count,
            region_size,
            players,
            values: vec![0; regions * (players as usize + 1)],
        }
    }

    pub fn region_size(&self) -> i32 {
        self.region_size
    }

    /// The first entry of region (x, y) (`GetRegion`: None off the grid).
    fn region(&self, [x, y]: [u32; 2]) -> Option<usize> {
        (x < self.regions_x && y < self.regions_y)
            .then(|| (x as usize * self.regions_y as usize + y as usize) * (self.players as usize + 1))
    }

    /// `GetValue`: `player`'s value in region (x, y); 0 off the grid or past the entries.
    pub fn value(&self, player: u32, region: [u32; 2]) -> i32 {
        match self.region(region) {
            Some(at) if player <= self.players => self.values[at + player as usize],
            _ => 0,
        }
    }

    /// `GetOthersValue`: the total minus `player`'s; 0 off the grid.
    pub fn others_value(&self, player: PlayerId, region: [u32; 2]) -> i32 {
        match self.region(region) {
            Some(at) => {
                let own = if player.index() <= self.players as usize { self.values[at + player.index()] } else { 0 };
                self.values[at + self.players as usize].wrapping_sub(own)
            }
            None => 0,
        }
    }

    /// `SumValue`: `player`'s values over the regions of `r` (not clipped).
    pub fn sum_value(&self, player: u32, r: EeCpRect) -> i32 {
        let mut total = 0i32;
        for x in r.left..=r.right {
            for y in r.top..=r.bottom {
                total = total.wrapping_add(self.value(player, [x as u32, y as u32]));
            }
        }
        total
    }

    /// `SumOthersValue`: the others' values over the regions of `r`, its start corner clipped at 0.
    pub fn sum_others_value(&self, player: PlayerId, r: EeCpRect) -> i32 {
        let mut total = 0i32;
        for x in r.left.max(0)..=r.right {
            for y in r.top.max(0)..=r.bottom {
                total = total.wrapping_add(self.others_value(player, [x as u32, y as u32]));
            }
        }
        total
    }

    /// The last column holds the total. It can be read directly but
    /// cannot be a unit's owner, even when the world has more player slots.
    fn entries(&self, player: PlayerId, [x, y]: [i32; 2]) -> Option<[usize; 2]> {
        if player.index() >= self.players as usize {
            return None;
        }
        let at = self.region([(x / self.region_size) as u32, (y / self.region_size) as u32])?;
        Some([at + player.index(), at + self.players as usize])
    }

    /// Add the unit's influence to its owner and the region total.
    pub fn add(&mut self, player: PlayerId, influence: i32, tile: [i32; 2]) {
        if let Some(entries) = self.entries(player, tile) {
            for i in entries {
                self.values[i] = self.values[i].wrapping_add(influence);
            }
        }
    }

    /// Subtract the same contribution, clamping each column independently.
    pub fn remove(&mut self, player: PlayerId, influence: i32, tile: [i32; 2]) {
        if let Some(entries) = self.entries(player, tile) {
            for i in entries {
                self.values[i] = self.values[i].wrapping_sub(influence).max(0);
            }
        }
    }

    /// `GetEnemyValue`: the values in region (x, y) of the players `enemies` lists ([`enemy_indices`]).
    pub fn enemy_value(&self, enemies: &[usize], x: i32, y: i32) -> i32 {
        let Some(at) = self.region([x as u32, y as u32]) else {
            return 0;
        };
        let mut total = 0i32;
        for &i in enemies {
            total = total.wrapping_add(self.values[at + i]);
        }
        total
    }

    /// `SumEnemyValue`: [`enemy_value`](Self::enemy_value) over the regions of `r`, its start corner clipped at 0.
    pub fn sum_enemy_value(&self, enemies: &[usize], r: EeCpRect) -> i32 {
        let mut total = 0i32;
        for x in r.left.max(0)..=r.right {
            for y in r.top.max(0)..=r.bottom {
                for &i in enemies {
                    total = total.wrapping_add(self.value(i as u32, [x as u32, y as u32]));
                }
            }
        }
        total
    }

    pub fn players(&self) -> u32 {
        self.players
    }
}

/// The enemies' loop of `GetEnemyValue` and `SumEnemyValue`: the slots from `!with_first` (player 0 only when asked)
/// to the table's `players` whose player (`slot(i)`: its handle and id) is not `me` and with which `me` is at war
/// (`at_war(id)`: `enemies[id] != 0`). None when `me` has no player (the original's `thePlayer != NULL`).
pub fn enemy_indices(
    players: u32,
    with_first: bool,
    me: Option<PlayerHandle>,
    slot: impl Fn(usize) -> Option<(PlayerHandle, PlayerId)>,
    at_war: impl Fn(PlayerId) -> bool,
) -> Option<Vec<usize>> {
    let me = me?;
    let mut out = Vec::new();
    for i in usize::from(!with_first)..players as usize {
        if let Some((handle, id)) = slot(i) {
            if handle != me && at_war(id) {
                out.push(i);
            }
        }
    }
    Some(out)
}

/// [`enemy_indices`] over the world's views: `player`'s slot of `world`.
pub fn world_enemies(
    world: &crate::world::ArenaView<'_>,
    player: PlayerId,
    players: u32,
    with_first: bool,
) -> Option<Vec<usize>> {
    let me: Option<PlayerView<'_>> = world.player(player.index());
    enemy_indices(
        players,
        with_first,
        me.as_ref().map(|p| p.key()),
        |i| world.player(i).map(|p| (p.key(), p.player_id())),
        |id| me.as_ref().is_some_and(|p| p.enemy(id.index()) != 0),
    )
}

/// Placement and region changes skip zero-influence classes. Final removal
/// still clamps both values at zero even when the class contributes nothing.
#[derive(Clone, Copy)]
pub(crate) enum InfluenceChange {
    Place,
    Enter([i32; 2]),
    Leave,
    Remove,
}

struct UnitInfluence {
    player: PlayerId,
    value: i32,
    tile: [i32; 2],
    add: bool,
}

impl InfluenceChange {
    fn read(self, world: &crate::World, unit: crate::world::UnitView<'_>) -> Option<UnitInfluence> {
        let value = unit.class_in(world)?.unit_class().fields.influence;
        if value == 0 && !matches!(self, Self::Remove) {
            return None;
        }
        let player = unit.player_in(world)?.player_id();
        let tile = match self {
            Self::Enter(tile) => tile,
            _ => unit.rts_fields().tile_or_far(),
        };
        Some(UnitInfluence { player, value, tile, add: matches!(self, Self::Place | Self::Enter(..)) })
    }

    /// Snapshot the class and player before borrowing the destination table.
    /// Only completed region scans publish movement, after any nested releases.
    pub(crate) fn apply_in(self, world: &mut crate::World, unit: impl crate::ids::UnitHandleKey) -> bool {
        let Some(Some(movement)) = crate::cp::read_unit_in(world, unit, |world, unit| self.read(world, unit)) else {
            return false;
        };
        let table = if WorldView::from_world(world).is_some() {
            world.live_influence.as_mut()
        } else {
            world.map_mut().and_then(|m| m.standalone_influence.as_deref_mut())
        };
        let Some(table) = table.filter(|t| movement.player.index() < t.players() as usize) else { return false };
        movement.apply(table);
        true
    }
}

impl crate::World {
    /// Start an empty table at game setup or after the editor changes maps.
    pub fn create_influence_table(&mut self) {
        self.live_influence = WorldView::from_world(self).and_then(|view| {
            let map = self.map_by_handle(view.map_handle()?)?;
            Some(EeCpInfluence::new(map.size() as u32, EeCpInfluence::INSTALLED_SIZE, view.num_players() as u32))
        });
    }

    pub fn clear_influence_table(&mut self) {
        self.live_influence = None;
    }
}

impl EeCpInfluence {
    const INSTALLED_SIZE: i32 = 9;

    /// Area geometry can be rebuilt before the first influence query.
    /// Use the same region width without eagerly indexing the unit roster.
    pub(crate) fn region_size_in(world: &crate::World) -> i32 {
        if WorldView::from_world(world).is_some() {
            return world.live_influence.as_ref().map_or(0, Self::region_size);
        }
        if !world.standalone_match() {
            return 0;
        }
        world
            .map()
            .filter(|map| map.unit_regions_ref().is_some())
            .map_or(0, |map| map.standalone_influence.as_deref().map_or(Self::INSTALLED_SIZE, Self::region_size))
    }

    /// Rebuild at the first standalone query. Both new and restored maps start
    /// empty. Walk the arena in slot order and exclude units still off the map.
    pub(crate) fn ensure_installed(world: &mut crate::World) -> Option<()> {
        if world.map()?.standalone_influence.is_none() {
            let table = Self::from_placement(world)?;
            world.map_mut()?.standalone_influence = Some(Box::new(table));
        }
        Some(())
    }

    /// A checkpoint may omit the cache only between complete movements.
    /// A pending leave/enter pair can temporarily disagree with placement.
    pub(crate) fn matches_placement(&self, world: &crate::World) -> bool {
        Self::from_placement(world).as_ref() == Some(self)
    }

    fn from_placement(world: &crate::World) -> Option<Self> {
        use crate::ids::PlayerId;
        let map = world.map()?;
        map.unit_regions_ref()?;
        let side = u32::try_from(map.size()).ok()?;
        if side == 0 || (side as usize).checked_mul(side as usize)? > map.grid_len() {
            return None;
        }
        // WCreateInfluenceTable uses nine tiles per region. Include empty
        // player slots so sparse rosters keep their original indices.
        let mut table = Self::new(side, Self::INSTALLED_SIZE, PlayerId::MAX_SLOTS as u32);
        for (id, record) in world.units().iter() {
            // Match PlacementEntry::read. Retained attackers keep their
            // tile and a detached node for queries after leaving the map.
            if !record.rts.is_valid
                || record.rts.tile_node.is_none()
                || record.rts.tile.and_then(|pos| map.tile_at_pos(pos)).is_none()
            {
                continue;
            }
            let Some(unit) = crate::world::UnitView::from_world_id(world, id).filter(|u| u.is_unit()) else {
                continue;
            };
            if let Some(change) = InfluenceChange::Place.read(world, unit) {
                change.apply(&mut table);
            }
        }
        Some(table)
    }

    pub(crate) fn installed_enemy_sum(&self, world: &crate::World, player: PlayerId, r: EeCpRect) -> i32 {
        let Some(me) = world.player(player) else { return 0 };
        enemy_indices(
            self.players(),
            true,
            Some(me.handle()),
            |i| {
                let p = world.player(PlayerId::from_index(i)?)?;
                Some((p.handle(), p.player_id()))
            },
            |id| me.saved.enemies.get(id.index()).is_some_and(|&v| v != 0),
        )
        .map_or(0, |enemies| self.sum_enemy_value(&enemies, r))
    }
}

impl UnitInfluence {
    fn apply(self, table: &mut EeCpInfluence) {
        if self.add {
            table.add(self.player, self.value, self.tile);
        } else {
            table.remove(self.player, self.value, self.tile);
        }
    }
}

#[cfg(test)]
#[path = "influence_tests.rs"]
mod tests;
