//! `EEComplexUnit::SightOn` and `SightOff` (R5b.4, the thirty-fifth round): the unit's line of sight added to or
//! removed from a tile for its player, its sight sharers (a land building's) and, for a unit of a kind-4 tech node,
//! every player; the mini map's cells and the terrain mesh's tiles counted for the viewing player. The two C++ bodies
//! were one statement list with Add and Remove swapped, except that SightOff does not test the tiles it removes from
//! for NULL (the host's remove takes the tile as it is).

/// A unit as the body reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsSightUnit {
    /// `GetLineOfSight()`
    pub line_of_sight: f32,
    pub updates_enabled: bool,
    pub foundation: bool,
    pub footprint_visible: bool,
    /// `mPlayer`
    pub player: u64,
    /// the player's `mSaveVisMap`
    pub save_vis_map: u8,
    pub hit_points: i32,
    pub is_built: u8,
    /// the class's `IsLandBuilding()`; the unit's `IsFoundation()` (asked only of a land building)
    pub land_building: u8,
    pub tile_size: i32,
    /// the class's `mWonderBonus`
    pub wonder_bonus: i32,
    /// `GetTechTreeNode()->mData->mKind` (-1: no node)
    pub node_kind: i32,
}

/// The sharer order and wonder radius are fixed after the circle callback.
/// Visibility is sampled separately before each sharer's tiles are changed.
pub struct BuildingSight {
    source: Option<(u64, bool)>,
    pending: std::vec::IntoIter<u64>,
    radius: Option<f32>,
}

impl BuildingSight {
    fn new(player: u64, wonder: bool) -> Self {
        Self { source: Some((player, wonder)), pending: Default::default(), radius: None }
    }

    /// Only the initial owner or the local viewer can require live records.
    pub(super) fn records_for(&self, current: u64) -> Option<u64> {
        self.source
            .map(|(owner, _)| owner)
            .or_else(|| (current != 0 && self.pending.as_slice().first() == Some(&current)).then_some(current))
    }

    pub fn advance(
        &mut self,
        current: u64,
        load: impl FnOnce(u64, bool) -> (Vec<u64>, Option<f32>),
        shares: impl FnOnce(u64) -> bool,
    ) -> Option<(u64, bool)> {
        if let Some((player, wonder)) = self.source.take() {
            let (sharers, radius) = load(player, wonder);
            self.pending = sharers.into_iter();
            self.radius = radius;
        }
        let sharer = self.pending.next()?;
        Some((sharer, sharer == current && shares(current)))
    }

    pub(super) fn next_remote(&mut self) -> Option<(u64, bool)> {
        self.pending.next().map(|p| (p, false))
    }
}

/// The world the body acts on (players and tiles are handles).
pub trait SightHost {
    /// `gWorld.GetCurrentPlayer()`
    fn current_player(&mut self, world: &crate::World) -> u64;
    fn next_sharer(&mut self, building: &mut BuildingSight, sim_world: &crate::World) -> Option<(u64, bool)>;
    /// `EEAddSightCircle` / `EERemoveSightCircle(x, y, radius, player)`
    fn circle(&mut self, on: bool, x: f32, y: f32, radius: f32, player: u64, sim_world: &mut crate::World);
    /// `gWorld.mMap->GetTile(x, y)`
    fn tile(&mut self, x: i32, y: i32, _world: &crate::World) -> u64;
    /// the tile's `AddSight(player)` / `RemoveSight(player)`
    fn tile_sight(&mut self, on: bool, tile: u64, player: u64, sim_world: &mut crate::World);
    /// the player's `AddSharedSight(tile, x, y)` / `RemoveSharedSight(tile)`
    fn shared_sight(&mut self, on: bool, player: u64, tile: u64, x: i32, y: i32, sim_world: &mut crate::World);
    /// `gMiniMap->CountCellOn/Off(x, y)`, then the terrain mesh's `ReferenceTile/DereferenceTile(x, y)`
    fn show(&mut self, on: bool, x: i32, y: i32, sim_world: &mut crate::World);
    /// `gWorld.mMap->AddSight/RemoveSight(player, x, y, the wonder sight radius, false)`
    fn wonder_sight(&mut self, on: bool, player: u64, at: [f32; 2], radius: f32, sim_world: &mut crate::World);
    /// `gWorld.mNumPlayers`; `gWorld.mPlayers[i]`
    fn num_players(&mut self, world: &crate::World) -> u32;
    fn player_at(&mut self, i: u32, world: &crate::World) -> u64;
    fn footprint(&mut self, area: Footprint, recipients: Recipients, sim_world: &mut crate::World) {
        area.published(self, recipients, sim_world);
    }
}

/// The same footprint is visited for each recipient, x first and y inside.
#[derive(Clone, Copy)]
pub struct Footprint {
    pub origin: [u32; 2],
    pub size: i32,
    pub on: bool,
}

#[derive(Clone, Copy)]
pub enum Recipients {
    Sharer { player: u64, visible: bool },
    Owner { player: u64, visible: bool },
    Everyone,
}

impl Footprint {
    pub(super) fn tiles(self) -> impl Iterator<Item = [i32; 2]> {
        let [x, y] = self.origin;
        let end_x = x.wrapping_add(self.size as u32) as i32;
        let end_y = y.wrapping_add(self.size as u32) as i32;
        (x as i32..end_x).flat_map(move |tx| (y as i32..end_y).map(move |ty| [tx, ty]))
    }

    pub(super) fn published<H: SightHost + ?Sized>(
        self,
        h: &mut H,
        recipients: Recipients,
        sim_world: &mut crate::World,
    ) {
        let apply = |h: &mut H, player: u64, visible: bool, count_only: bool, sim_world: &mut crate::World| {
            for [x, y] in self.tiles() {
                let tile = h.tile(x, y, sim_world);
                // SightOff also records the removal of a missing tile.
                if self.on && tile == 0 {
                    continue;
                }
                if count_only {
                    h.tile_sight(self.on, tile, player, sim_world);
                } else {
                    h.shared_sight(self.on, player, tile, x, y, sim_world);
                }
                if visible {
                    h.show(self.on, x, y, sim_world);
                }
            }
        };
        match recipients {
            Recipients::Sharer { player, visible } => apply(h, player, visible, true, sim_world),
            Recipients::Owner { player, visible } => apply(h, player, visible, false, sim_world),
            Recipients::Everyone => {
                for slot in 1..h.num_players(sim_world) {
                    let player = h.player_at(slot, sim_world);
                    if player != 0 {
                        let visible = player == h.current_player(sim_world);
                        apply(h, player, visible, false, sim_world);
                    }
                }
            }
        }
    }
}

/// `SightOn(x, y)` (`on`) and `SightOff(x, y)`.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // the C++ test (NaN: no sight)
pub fn sight<H: SightHost + ?Sized>(
    s: EeUnitsSightUnit,
    h: &mut H,
    x: u32,
    y: u32,
    on: bool,
    sim_world: &mut crate::World,
) {
    let player = s.player;
    if !(s.line_of_sight > 0.0) || player == 0 || s.save_vis_map == 0 || x == -10000i32 as u32 || !s.updates_enabled {
        return;
    }
    if s.land_building != 0 && s.foundation {
        return;
    }
    let size = s.tile_size;
    let area = Footprint { origin: [x, y], size: size.max(1), on };
    if s.hit_points > 0 && s.is_built != 0 {
        let offset = size.max(1) as f32 * 0.5;
        let (fx, fy) = (x as i32 as f32 + offset, y as i32 as f32 + offset);
        h.circle(on, fx, fy, s.line_of_sight, player, sim_world);
        if s.land_building != 0 {
            let mut building = BuildingSight::new(player, s.wonder_bonus == 3);
            while building.source.is_some() || !building.pending.as_slice().is_empty() {
                let Some((sharer, visible)) = h.next_sharer(&mut building, sim_world) else { break };
                h.footprint(area, Recipients::Sharer { player: sharer, visible }, sim_world);
            }
            if let Some(radius) = building.radius {
                h.wonder_sight(on, player, [fx, fy], radius, sim_world);
            }
        }
    } else {
        h.footprint(area, Recipients::Owner { player, visible: s.footprint_visible }, sim_world);
    }
    if s.node_kind == 4 {
        h.footprint(Footprint { size, ..area }, Recipients::Everyone, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        unit: EeUnitsSightUnit,
        current: u64,
        shared: bool,
        sharers: Vec<u64>,
        players: Vec<u64>,
        missing: Option<(i32, i32)>,
        log: Vec<String>,
    }

    impl SightHost for Mock {
        fn current_player(&mut self, _: &crate::World) -> u64 {
            self.current
        }
        fn next_sharer(&mut self, building: &mut BuildingSight, _sim_world: &crate::World) -> Option<(u64, bool)> {
            if building.records_for(self.current).is_none() {
                return building.next_remote();
            }
            building.advance(self.current, |_, wonder| (self.sharers.clone(), wonder.then_some(8.)), |_| self.shared)
        }
        fn circle(&mut self, on: bool, x: f32, y: f32, radius: f32, player: u64, _sim_world: &mut crate::World) {
            self.log.push(format!("circle {on} {x} {y} {radius} {player}"));
        }
        fn tile(&mut self, x: i32, y: i32, _world: &crate::World) -> u64 {
            if self.missing == Some((x, y)) {
                0
            } else {
                (x * 100 + y) as u64 + 1
            }
        }
        fn tile_sight(&mut self, on: bool, tile: u64, player: u64, _sim_world: &mut crate::World) {
            self.log.push(format!("tile {on} {tile} {player}"));
        }
        fn shared_sight(&mut self, on: bool, player: u64, tile: u64, x: i32, y: i32, _sim_world: &mut crate::World) {
            self.log.push(format!("shared {on} {player} {tile} {x} {y}"));
        }
        fn show(&mut self, on: bool, x: i32, y: i32, _sim_world: &mut crate::World) {
            self.log.push(format!("show {on} {x} {y}"));
        }
        fn wonder_sight(
            &mut self,
            on: bool,
            player: u64,
            [x, y]: [f32; 2],
            radius: f32,
            _sim_world: &mut crate::World,
        ) {
            assert_eq!(radius, 8.);
            self.log.push(format!("wonder {on} {player} {x} {y}"));
        }
        fn num_players(&mut self, _: &crate::World) -> u32 {
            self.players.len() as u32
        }
        fn player_at(&mut self, i: u32, _: &crate::World) -> u64 {
            self.players[i as usize]
        }
    }

    fn mobile() -> Mock {
        Mock {
            unit: EeUnitsSightUnit {
                line_of_sight: 6.0,
                updates_enabled: true,
                footprint_visible: true,
                player: 7,
                save_vis_map: 1,
                hit_points: 5,
                is_built: 1,
                tile_size: 1,
                node_kind: -1,
                ..Default::default()
            },
            current: 7,
            ..Default::default()
        }
    }

    #[test]
    fn a_built_unit_adds_its_circle_only() {
        let sim_world = &mut crate::World::new();
        let mut m = mobile();
        sight(m.unit, &mut m, 3, 4, true, sim_world);
        assert_eq!(m.log, vec!["circle true 3.5 4.5 6 7"]);
        m.log.clear();
        m.unit.line_of_sight = 0.0;
        sight(m.unit, &mut m, 3, 4, true, sim_world);
        assert!(m.log.is_empty());
    }

    #[test]
    fn an_unbuilt_unit_shares_its_tiles_and_shows_them_to_its_player() {
        let sim_world = &mut crate::World::new();
        let mut m = mobile();
        m.unit.is_built = 0;
        m.unit.tile_size = 2;
        m.missing = Some((3, 5));
        sight(m.unit, &mut m, 3, 4, true, sim_world);
        assert_eq!(
            m.log,
            vec![
                "shared true 7 305 3 4",
                "show true 3 4",
                "shared true 7 405 4 4",
                "show true 4 4",
                "shared true 7 406 4 5",
                "show true 4 5"
            ]
        );
        // off: the missing tile is not skipped
        m.log.clear();
        m.current = 9;
        m.unit.footprint_visible = false;
        sight(m.unit, &mut m, 3, 4, false, sim_world);
        assert_eq!(
            m.log,
            vec!["shared false 7 305 3 4", "shared false 7 0 3 5", "shared false 7 405 4 4", "shared false 7 406 4 5"]
        );
    }

    #[test]
    fn sight_fixes_the_roster_but_rechecks_the_viewer_after_each_callback() {
        let sim_world = &mut crate::World::new();
        let mut m = mobile();
        m.shared = true;
        m.sharers = vec![7, 8, 7, 8];
        let mut building = BuildingSight::new(1, true);
        assert_eq!(m.next_sharer(&mut building, sim_world), Some((7, true)));
        m.sharers.clear();
        m.current = 8;
        assert_eq!(m.next_sharer(&mut building, sim_world), Some((8, true)));
        assert_eq!(m.next_sharer(&mut building, sim_world), Some((7, false)));
        m.shared = false;
        assert_eq!(m.next_sharer(&mut building, sim_world), Some((8, false)));
        assert_eq!(m.next_sharer(&mut building, sim_world), None);
        assert_eq!(building.radius, Some(8.));
    }

    #[test]
    fn a_land_building_lends_its_sharers_and_a_wonder_sees_far() {
        let sim_world = &mut crate::World::new();
        let mut m = mobile();
        m.unit.land_building = 1;
        m.unit.wonder_bonus = 3;
        m.sharers = vec![7, 8];
        m.shared = true;
        sight(m.unit, &mut m, 2, 2, false, sim_world);
        assert_eq!(
            m.log,
            vec![
                "circle false 2.5 2.5 6 7",
                "tile false 203 7",
                "show false 2 2",
                "tile false 203 8",
                "wonder false 7 2.5 2.5"
            ]
        );
        m.unit.foundation = true;
        m.log.clear();
        sight(m.unit, &mut m, 2, 2, true, sim_world);
        assert!(m.log.is_empty());
    }

    #[test]
    fn the_prepared_tile_size_centers_the_circle_unless_updates_are_disabled() {
        let sim_world = &mut crate::World::new();
        let mut m = mobile();
        m.unit.tile_size = 4;
        m.unit.updates_enabled = false;
        sight(m.unit, &mut m, 1, 2, true, sim_world);
        assert!(m.log.is_empty());
        m.unit.updates_enabled = true;
        sight(m.unit, &mut m, 1, 2, true, sim_world);
        assert_eq!(m.log, ["circle true 3 4 6 7"]);
    }

    #[test]
    fn a_kind_4_unit_shares_with_every_player() {
        let sim_world = &mut crate::World::new();
        let mut m = mobile();
        m.unit.node_kind = 4;
        m.players = vec![0, 7, 0, 9];
        sight(m.unit, &mut m, 1, 1, true, sim_world);
        assert_eq!(
            m.log,
            vec!["circle true 1.5 1.5 6 7", "shared true 7 102 1 1", "show true 1 1", "shared true 9 102 1 1"]
        );
    }
}
