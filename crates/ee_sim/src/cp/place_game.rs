//! The live placement and resource centre host. Host methods read the
//! simulation's typed records and return owned values to the search.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast)]
#![allow(clippy::too_many_arguments)]

use super::events::{self as ev, PlayerHost};
use super::fields::EeCpFields;
use super::file::SaveFile;
use super::lists;
use super::place_capture as pc;
use super::place_host::{AreaSite, Block, Building, CandidateAreas, Layout, SiteAccess};
use super::place_host::{EeCpUnitInfo, PlaceHost, RectFilter, SiteSafety, Tile};
use super::placement::{self as pl, EeCpPlaceResult, EeCpPlacement};
use super::{player_game::Cp, Selection};
impl Selection for AreaSite {
    type Matched<'w> = (Tile, i32);
    fn select_in(self, world: &crate::World) -> Option<(Tile, i32)> {
        match self {
            Self::Unit(unit) => {
                // Stale center entries used the default unit tile (0,0).
                let tile = crate::world::UnitView::from_world_handle(world, unit).map_or([0, 0], |u| {
                    let (x, y) = u.tile_xy();
                    [x as i32, y as i32]
                });
                Some((tile, 1))
            }
            Self::Footprint(class, tile) => Some((tile, pw::SiteClass(class).select_in(world)?.fields.mTileSize)),
        }
    }
}

/// Player identity and capture session. The live placement belongs to the world.
#[derive(Clone)]
pub struct EeCpPlaceCtx {
    /// Placement and trace work can continue after the controller borrow ends.
    pub(crate) data: std::sync::Arc<ee_data::tables::SimulationData>,
    pub(crate) random: std::sync::Arc<ee_base::random::RandomStream>,
    pub(crate) session: std::sync::Arc<crate::ai::Session>,
    /// the `EEComputerPlayer*` (its `EEPlayer*`: the first base)
    pub player: u64,
    /// `mPlayerID`
    pub player_id: u32,
    /// `EESimCaptureRecord::Active()`: the tile lists go through the noted entry points (their TEST ONLY notes)
    pub capture: bool,
}

use super::{place_world as pw, player_world as players, Owner};
use crate::astar::{cm_queries::CmArea, continent_grid::TilePoint, world_view::search_terrain};

struct Game<'a> {
    cp: &'a Cp<'a>,
    random: &'a ee_base::random::RandomStream,
    scopes: Vec<Option<pc::EeCpPlaceScope>>,
    #[allow(clippy::vec_box)]
    pending_centers: Vec<Box<lists::CpCenter>>,
}

/// A region lookup is valid only during the matching world read.
struct Regions;
impl Selection for Regions {
    type Matched<'w> = &'w crate::astar::cm::EeAStarCmRecord;

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        search_terrain(world)
    }
}

struct RecountMorale {
    player: u64,
    main: u64,
    anchor: Option<u64>,
}

impl crate::units::player::PlayerMutation for RecountMorale {
    type Output = super::resource_center::Housing;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let anchor = self.anchor.map(|unit| {
            let (_, x, y) = crate::astar::cm_queries::unit_facts_in(world, unit);
            let cm = search_terrain(world).expect("live continent manager");
            let continent = cm.region_id_in(world, TilePoint { x, y }, 2);
            let (tx, ty) = crate::world::UnitView::from_world_handle(world, unit).map_or((0, 0), |u| u.tile_xy());
            (continent, [tx as i32, ty as i32])
        });
        let unit = crate::world::UnitView::from_world_handle(world, self.main);
        let main = unit.map(|u| pw::unit_info_in(world, u)).unwrap_or_default();
        let effect = unit.and_then(|u| pw::morale_effect(u, &world.area_effects));
        let radius = effect.map_or(0., |e| world.area_effects.radius_in(world, e));
        let morale = effect.map(|effect| {
            world.area_effects.mark_dirty(effect.raw());
            crate::tech::area_records::AreaEffects::recount_in(world, effect);
            let records = &world.area_effects;
            (records.level_in(world, effect), records.max_level(effect.raw()), records.radius_in(world, effect))
        });
        super::resource_center::Housing::collect(
            main,
            anchor,
            radius,
            morale,
            |rect, filter| {
                let mut units = Vec::new();
                let bounds = (rect.left, rect.top, rect.right, rect.bottom);
                pw::houses_in_rect(world, bounds, self.player, filter == RectFilter::LiveHouse, &mut units);
                units
            },
            |handle| {
                let (x, y) = crate::world::UnitView::from_world_handle(world, handle).expect("living house").tile_xy();
                [x as i32, y as i32]
            },
        )
    }
}

/// Threat evaluation lazily creates strategy memory. Inspect the same map's
/// hazards before releasing the player, without querying terrain for a
/// threatened site or a non-strict search.
struct AssessSite<'a> {
    player: crate::ai::CpHandle,
    tile: Tile,
    strict_class: Option<i32>,
    access: SiteAccess<'a>,
}

impl crate::units::player::PlayerMutation for AssessSite<'_> {
    type Output = SiteSafety;

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        // A rejected site must not initialize the strategy VM or run its threat check.
        if let SiteAccess::Perimeter { tiles, continent } = self.access {
            if tiles.is_empty() {
                return SiteSafety::Disconnected;
            }
            let regions = Regions.select_in(world).expect("live continent manager");
            if !tiles.iter().any(|&[x, y]| regions.region_id_in(world, TilePoint { x, y }, 2) == continent) {
                return SiteSafety::Disconnected;
            }
        }
        if let SiteAccess::Land { from, continent } = self.access {
            let power = crate::tech_consts::EECivPowerID::kCivPowerPathfinding as i32;
            let pathfinding = world
                .player_by_handle(self.player.0)
                .is_some_and(|player| crate::units::player_civ::has_power(world.data(), player, power));
            let regions = Regions.select_in(world).expect("live continent manager");
            let reachable = if pathfinding && from != [-1, -1] {
                let target = super::place_host::CitizenTarget::Site { tile: self.tile, land_mass: continent };
                pw::citizen_connected(world, regions, self.player.0, from, target)
            } else {
                let [x, y] = self.tile;
                regions.region_id_in(world, TilePoint { x, y }, 2) == continent
            };
            if !reachable {
                return SiteSafety::Blocked;
            }
        }
        if crate::ai::next_game::next_site_threat(world, self.player, self.tile) {
            return SiteSafety::Blocked;
        }
        let Some(class) = self.strict_class else { return SiteSafety::Clear };
        let flags = world.map().map_or(0, |m| m.fields.mMapCharacteristics);
        let regions = Regions.select_in(world).expect("live continent manager");
        let [x, y] = self.tile;
        let safety = pl::strict_site(flags, |area| regions.area_at_in(world, area, TilePoint { x, y }) != 0);
        pl::farm_clearance(safety, class, || {
            crate::units::uu_ffi::tile_unit_of_type_in(world, self.tile, pl::names::CP_TYPE_FORAGE_BUSH as u32) != 0
        })
    }
}

impl Game<'_> {
    fn capture(&self) -> bool {
        self.cp.ctx.capture
    }
}

impl PlaceHost for Game<'_> {
    fn player_id(&mut self) -> u32 {
        self.cp.ctx.player_id
    }
    fn player_handle(&mut self) -> u64 {
        self.cp.me()
    }
    fn layout(&mut self) -> Layout {
        self.cp.select(Owner::Player(self.cp.me()), pw::layout_in).expect("registered player")
    }
    fn building(&mut self, class: i32) -> Building {
        self.cp
            .select(Owner::Player(self.cp.me()), |world, player| {
                let record = pw::SiteClass(class).select_in(world);
                let range = player
                    .objects
                    .upgrades
                    .get(class as usize)
                    .and_then(|&id| world.upgrade(id))
                    .map_or(0.0, |u| u.fields.mRange);
                let kind = record.and_then(|c| players::tech_kind(world, player, c.fields.mTechnology));
                Building { size: record.map(|c| c.fields.mTileSize), range, kind }
            })
            .expect("registered player")
    }
    fn wonders(&mut self) -> Vec<u64> {
        self.cp.select(Owner::Player(self.cp.me()), players::wonders).unwrap_or_default()
    }
    fn claim_range_on(&mut self) -> bool {
        self.cp.session().switches_for(self.cp.ctx.data.clone()).claim_range_on(self.cp.ctx.player_id as u64)
    }
    fn claim_range(&mut self) -> i32 {
        crate::ai::personality::CLAIM_RANGE as i32
    }
    fn owned_placements(&mut self) -> Vec<super::place_host::OwnedPlacement> {
        self.cp.select(Owner::Player(self.cp.me()), pw::owned_placements_in).unwrap_or_default()
    }
    fn units_of_type(&mut self, unit_type: i32, player_id: u32, units: &mut Vec<u64>) {
        crate::units::uu_ffi::player_units_of_type_in(self.cp.owner, unit_type, player_id as i32, units);
    }
    fn dock_inputs(&mut self, class: i32) -> Option<super::place_host::DockInputs> {
        use super::place_host::{existing_docks, DockInputs};
        self.cp.select((pw::SiteClass(class), Owner::Slot(0)), |world, (dock, gaia)| {
            let nature = players::units(world, gaia);
            let docks = Owner::Player(self.cp.me())
                .select_in(world)
                .map(|owner| existing_docks(class, pw::owned_placements_in(world, owner)))
                .unwrap_or_default();
            DockInputs { nature, docks, size: dock.fields.mTileSize }
        })
    }
    fn runway_end(&mut self, airport: u64) -> (u32, Tile) {
        self.cp
            .select(super::UnitKey::Handle(airport), |world, id| {
                super::place_host::runway(airport, |handle| {
                    let view = if handle == airport {
                        crate::world::UnitView::from_world_id(world, id)
                    } else {
                        crate::world::UnitView::from_world_handle(world, handle)
                    };
                    view.map(|unit| pw::unit_info_in(world, unit)).unwrap_or_default()
                })
            })
            .unwrap_or_default()
    }
    fn next_town_shore(&mut self, towns: &mut CandidateAreas<(u64, Tile)>) -> Option<(Tile, Vec<Tile>)> {
        if towns.exhausted() {
            return None;
        }
        self.cp
            .select(pw::Grid, |world, terrain| {
                towns.next_open(
                    |town| {
                        let Some(player) = world.player_by_handle(self.cp.me()) else { return Vec::new() };
                        pw::town_continents_in(world, search_terrain(world), player, town)
                    },
                    |(continent, center)| {
                        let tiles = terrain.shore_tiles(continent);
                        (!tiles.is_empty()).then_some((center, tiles))
                    },
                )
            })
            .flatten()
    }
    fn centers(&mut self) -> Vec<u64> {
        self.cp.read_fields(|f| f.lists().handles().collect())
    }
    fn center_units(&mut self, center: u64) -> Vec<u32> {
        if center == 0 {
            return Vec::new();
        }
        self.with_center(center, |c| c.units.clone())
    }
    fn center_unit(&mut self, center: u64) -> u32 {
        if center == 0 {
            return u32::MAX;
        }
        self.with_center(center, |c| c.main)
    }
    fn center_active(&mut self, center: u64) -> bool {
        self.with_center(center, |c| c.active)
    }
    fn center_set_order(&mut self, center: u64, ids: &[u32]) {
        self.with_center(center, |c| {
            for (slot, &id) in c.units.iter_mut().zip(ids) {
                *slot = id;
            }
        });
    }
    fn with_center_mut(&mut self, center: u64, f: &mut dyn FnMut(&mut lists::CpCenter)) {
        if let Some(c) = self.pending_centers.iter_mut().find(|cc| lists::center_addr(cc) == center) {
            f(c);
            return;
        }
        self.cp.edit_fields(|r| {
            if let Some(c) = r.lists_mut().center_mut(center) {
                f(c);
            }
        });
    }
    fn unit_reference(&mut self, unit: u64) {
        crate::units::cu_fwd_view::add_unit_ref_in(self.cp.owner, unit);
    }
    fn unit_dereference(&mut self, unit: u64) {
        crate::units::cu_fwd_view::release_unit_ref_in(self.cp.owner, unit);
    }
    fn unit_handle(&mut self, unit: u64) -> u32 {
        self.unit(unit).id
    }
    fn scope_open(&mut self, method: u32, unit: Option<u64>) -> u64 {
        let Some(s) =
            pc::scope_begin_in(self.cp.owner, &self.cp.session().recording, self.cp.me(), method, false, unit)
        else {
            return 0;
        };
        self.scopes.push(Some(s));
        self.scopes.len() as u64
    }
    fn scope_on(&mut self, scope: u64) -> bool {
        scope != 0
    }
    fn scope_word(&mut self, scope: u64, word: u32) {
        if let Some(Some(s)) = scope.checked_sub(1).and_then(|i| self.scopes.get_mut(i as usize)) {
            s.word(word);
        }
    }
    fn scope_close(&mut self, scope: u64) {
        let s = scope.checked_sub(1).and_then(|i| self.scopes.get_mut(i as usize)).and_then(Option::take);
        pc::scope_end_in(self.cp.owner, s, false);
    }
    fn resolve(&mut self, id: u32) -> u64 {
        if id == crate::units::host::EE_UNIT_ID_NONE {
            return 0;
        }
        self.cp
            .select(pw::Grid, |world, _| crate::units::ffi::UnitLookup::Live.resolve_in(world, id) as u64)
            .unwrap_or(0)
    }
    fn unit(&mut self, unit: u64) -> EeCpUnitInfo {
        if unit == 0 {
            return EeCpUnitInfo::default();
        }
        self.cp.read_unit(unit, pw::unit_info_in).unwrap_or_default()
    }
    fn within_drop_distance(&mut self, site: u64, ids: &[u32], area: f32) -> bool {
        use crate::units::unit_geom::{distance_squared_y_first, physical_xy, target_xy};
        self.cp
            .select(super::UnitKey::Handle(site), |world, id| {
                let from = physical_xy(world.units().get(id));
                ids.iter().any(|&id| {
                    let target = crate::units::ffi::resolve_unit_in(world, id);
                    distance_squared_y_first(from, target_xy(world, target)) < area
                })
            })
            .unwrap_or(false)
    }
    fn border_open(&mut self, builder: i32, tiles: &[Tile], site: bool) -> bool {
        self.cp.select(pw::Grid, |_, grid| pl::border_passes(tiles, site, grid.walkable(builder))).unwrap_or_default()
    }
    fn center_tile(&mut self, center: u64) -> Option<Tile> {
        if center == 0 {
            return None;
        }
        self.cp
            .select(Owner::Player(self.cp.me()), |world, player| {
                let record = self
                    .pending_centers
                    .iter()
                    .find(|c| lists::center_addr(c) == center)
                    .or_else(|| {
                        player.computer()?.fields.lists().centers.iter().find(|c| lists::center_addr(c) == center)
                    })
                    .expect("live resource centre");
                center_tile(world, record, self.capture().then_some(self.cp.session().recording.as_ref()))
            })
            .flatten()
    }
    fn shore_at(&mut self, [x, y]: Tile) -> Vec<Tile> {
        self.cp
            .select(Regions, |w, r| {
                let coast = r.continent_at_in(w, TilePoint { x, y });
                if coast == 0 {
                    Vec::new()
                } else {
                    pw::Terrain::from_world(w).shore_tiles(coast)
                }
            })
            .expect("live continent manager")
    }
    fn citizen_connected(&mut self, from: Tile, target: super::place_host::CitizenTarget) -> bool {
        self.cp
            .select(Regions, |w, r| pw::citizen_connected(w, r, self.cp.me(), from, target))
            .expect("live continent manager")
    }
    fn tile_continent(&mut self, t: Tile) -> u16 {
        self.cp
            .select(Regions, |w, r| r.region_id_in(w, TilePoint { x: t[0], y: t[1] }, 2))
            .expect("live continent manager")
    }
    fn has_builder_for(&mut self, tile: Tile, class: i32) -> bool {
        self.cp
            .select(Owner::Player(self.cp.me()), |mut world, player| {
                let [x, y] = tile;
                if class == pl::names::CP_TYPE_SPACE_DOCK
                    && !crate::units::uu_cloak::space_dock_site_open(&mut world, x, y, self.cp.me())
                {
                    return false;
                }
                let cm = search_terrain(world).expect("live continent manager");
                let area = cm.area_at_in(world, CmArea::PathArea, TilePoint { x, y });
                let layout = pw::layout_in(world, player);
                let edge = world.map().is_some_and(|m| crate::terrain::ground::is_edge_tile(&m.rts, x, y));
                let site = pl::BuilderSite::new(tile, class, &layout, || {
                    pw::SiteClass(class).select_in(world).map_or(0, |c| c.fields.mTileSize)
                });
                crate::world::PlayerView::from_player(player).units_in(world).any(|u| {
                    site.accepts(
                        pw::unit_info_in(world, u),
                        |unit| edge || cm.unit_area_at_in(world, CmArea::PathArea, unit) == area,
                        |[x, y]| {
                            let coast = cm.continent_at_in(world, TilePoint { x, y });
                            if coast == 0 {
                                Vec::new()
                            } else {
                                pw::Terrain::from_world(world).shore_tiles(coast)
                            }
                        },
                    )
                })
            })
            .expect("registered player")
    }
    fn next_open_choke(
        &mut self,
        chokes: &mut CandidateAreas<u64>,
        class: i32,
        units: &mut Vec<u64>,
    ) -> Option<Vec<Tile>> {
        if chokes.exhausted() {
            return None;
        }
        self.cp
            .select(Owner::Player(self.cp.me()), |world, player| {
                chokes.next_open(
                    |town| {
                        let cm = search_terrain(world).expect("live continent manager");
                        pw::tower_chokes_in(world, cm, player, town)
                    },
                    |choke| {
                        let tiles = pw::open_choke_tiles_in(world, player, choke, class, units);
                        (!tiles.is_empty()).then_some(tiles)
                    },
                )
            })
            .flatten()
    }
    fn next_open_block(
        &mut self,
        class: i32,
        size: i32,
        block: Block,
        tiles: &mut std::slice::Iter<'_, Tile>,
    ) -> Option<Tile> {
        if tiles.as_slice().is_empty() {
            return None;
        }
        self.cp
            .select(pw::Grid, |world, grid| {
                let player = self.cp.me();
                tiles.find_map(|&tile| {
                    let (at, dimensions) = block.footprint(
                        tile,
                        size,
                        || grid.walkable(class)(tile),
                        |center| {
                            grid.terrain(tile)?;
                            let manager = search_terrain(world).expect("live continent manager");
                            pw::citizen_connected(
                                world,
                                manager,
                                player,
                                center,
                                super::place_host::CitizenTarget::Tile(tile),
                            )
                            .then(|| crate::units::ucn_noted::facing_quarter_in(world, tile[0], tile[1]))
                        },
                    )?;
                    crate::units::uu_ffi::block_takes_at(world, player, class, at, dimensions).then_some(tile)
                })
            })
            .flatten()
    }
    fn site_safety(&mut self, tile: Tile, strict_class: Option<i32>, access: SiteAccess<'_>) -> SiteSafety {
        self.cp.notify(AssessSite { player: self.cp.cp_handle(), tile, strict_class, access })
    }
    fn random(&mut self, max: i32) -> i32 {
        self.random.generate_int(0, max)
    }
    fn sort_order(&mut self, keys: &[i64]) -> Vec<usize> {
        super::place_world::sort_order(keys).into_iter().map(|i| i as usize).collect()
    }
    fn has_area_effect(&mut self, kind: i32, site: AreaSite, player: u32) -> bool {
        self.cp
            .select(site, |world, (tile, size)| {
                let areas =
                    world.area_effects.search_in(world, crate::tech::area_records::Search::Effect(kind), player, None);
                super::place_host::effect_in_square(tile, size, |x, y| {
                    areas.find_in(world, ee_base::math::types::Ge2DPoint { x: x as f32, y: y as f32 }).is_some()
                })
            })
            .unwrap_or(false)
    }
    fn housing(&mut self, main: u64, anchor: Option<u64>) -> super::resource_center::Housing {
        self.cp.notify(RecountMorale { player: self.cp.me(), main, anchor })
    }
    fn effect_radii(&mut self, class: i32) -> [Option<f32>; 4] {
        self.cp
            .select(players::Upgrade(Owner::Player(self.cp.me()), class), |world, u| {
                u.fields.mAreaEffectTemplates.map(|index| {
                    (index != 0).then(|| {
                        let t = world.area_template(index as u32).expect("live area template");
                        t.fields.mRadius
                    })
                })
            })
            .unwrap_or_default()
    }
    // the tile lists: the pure math, or the noted entry points (the same Rust) while the capture records
    fn square_ring_tiles(&mut self, t: Tile, radius: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring_tiles(&self.cp.session().recording, t[0], t[1], radius);
        }
        crate::units::uu_tiles::square_ring_tiles(t[0], t[1], radius)
    }
    fn square_block_ring(&mut self, t: Tile, size: i32, tiles: &mut Vec<Tile>) {
        super::resource_center::block_ring(
            self.capture().then_some(self.cp.session().recording.as_ref()),
            t,
            size,
            tiles,
        );
    }
    fn square_ring(&mut self, t: Tile, w: i32, h: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring(&self.cp.session().recording, t[0], t[1], w, h, false);
        }
        crate::units::uu_tiles::square_ring(t[0], t[1], w, h)
    }
    fn side_tiles(&mut self, t: Tile, size: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring(&self.cp.session().recording, t[0], t[1], size, size, true);
        }
        crate::units::uu_tiles::square_ring(t[0], t[1], size, size)
    }
    fn corner_tiles(&mut self, t: Tile, size: i32) -> Vec<Tile> {
        let corners = super::place_host::corner_tiles_all(t[0], t[1], size);
        if self.capture() {
            use crate::units::uu_note::{Note, Session};
            let recording = &self.cp.session().recording;
            let n = Note::for_session(25, Some(Session::borrowed(recording)));
            n.i(1).i(t[0].into()).i(t[1].into()).i(size.into()).t(&corners);
        }
        corners
    }
    fn tiles_in_radius(&mut self, t: Tile, radius: u32, inclusive: bool, tiles: &mut Vec<Tile>) {
        super::resource_center::center_radius(
            self.capture().then_some(self.cp.session().recording.as_ref()),
            t,
            radius,
            inclusive,
            tiles,
        );
    }
}

impl PlayerHost for Game<'_> {
    fn with_fields<R>(&mut self, f: impl FnOnce(&mut EeCpFields) -> R) -> R {
        self.cp.edit_fields(f)
    }
    fn center_create(&mut self, unit: u64) -> u64 {
        let c = lists::create(self, unit);
        let addr = lists::center_addr(&c);
        self.pending_centers.push(c);
        addr
    }
    fn center_list(&mut self, center: u64, front: bool) {
        let idx = self
            .pending_centers
            .iter()
            .position(|c| lists::center_addr(c) == center)
            .expect("ee_sim::cp: centre made by center_create");
        let c = self.pending_centers.remove(idx);
        self.cp.edit_fields(|r| r.lists_mut().list_center(c, front));
    }
    fn center_is_within(&mut self, center: u64, unit: u64) -> bool {
        lists::is_within_radius(self, center, unit)
    }
    fn center_add(&mut self, center: u64, unit: u64) {
        lists::add_unit(self, center, unit);
    }
    fn center_contains(&mut self, center: u64, unit: u64) -> bool {
        lists::contains(self, center, unit)
    }
    fn center_adopt(&mut self, center: u64, unit: u64) {
        lists::adopt_drop_site(self, center, unit);
    }
    fn center_set_main(&mut self, center: u64, unit: u64) {
        lists::set_unit(self, center, unit);
    }
    fn center_get_center(&mut self, center: u64, tile: &mut Tile) {
        lists::get_center(self, center, tile);
    }
    fn center_set_active(&mut self, center: u64, active: bool) {
        lists::set_active(self, center, active, 0);
    }
    fn centers_sort(&mut self, from: Tile) {
        let centers = self.centers();
        // the original's std::sort by the centres' GetCenter (each with its PLCE record): MSVC's, the same order of ties
        let mut order = centers.clone();
        let cp = self.cp;
        let key = |c: u64| {
            let mut t = [0i32; 2];
            lists::get_center(&mut game_in(cp), c, &mut t);
            let (dx, dy) = ((from[0] as i32).wrapping_sub(t[0] as i32), (from[1] as i32).wrapping_sub(t[1] as i32));
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        crate::units::msvc_sort::sort_by(&mut order, |&a, &b| key(a) < key(b));
        // the sort only read the centres
        self.cp.edit_fields(|r| {
            let l = r.lists_mut();
            let mut boxes: Vec<Option<Box<lists::CpCenter>>> =
                std::mem::take(&mut l.centers).into_iter().map(Some).collect();
            for c in order {
                let i = centers.iter().position(|&h| h == c).expect("a sorted centre");
                l.centers.push(boxes[i].take().expect("each centre once"));
            }
        });
    }
}

impl Game<'_> {
    fn with_center<R>(&mut self, center: u64, f: impl FnOnce(&mut lists::CpCenter) -> R) -> R {
        if let Some(c) = self.pending_centers.iter_mut().find(|cc| lists::center_addr(cc) == center) {
            return f(c);
        }
        self.cp.edit_fields(|r| f(r.lists_mut().center_mut(center).expect("live resource centre")))
    }
}

/// Searches and nested centre callbacks use the same player and world.
fn game_in<'a>(cp: &'a Cp<'a>) -> Game<'a> {
    Game { cp, random: &cp.ctx.random, scopes: Vec::new(), pending_centers: Vec::new() }
}

/// Build replacement site lists without retaining a player borrow during
/// ring capture. Install both lists together after the final callback.
pub(super) fn restored_sites(world: &crate::World, ctx: &EeCpPlaceCtx, center: Tile) -> EeCpPlacement {
    let mut sites = EeCpPlacement::default();
    let grid = pw::Terrain::from_world(world);
    if grid.map.is_none() || center.contains(&super::place_host::CP_NO_TILE) {
        return sites;
    }
    let regions = Regions.select_in(world).expect("live continent manager");
    for kind in [2, 4] {
        let shore = pw::site_shore_in(world, regions, center, kind);
        pl::collect_site_tiles(
            &mut sites,
            center,
            kind,
            shore,
            |[x, y]| {
                if ctx.capture {
                    crate::units::uu_ffi::square_ring_tiles(&ctx.session.recording, x, y, 1)
                } else {
                    crate::units::uu_tiles::square_ring_tiles(x, y, 1)
                }
            },
            |tile| grid.terrain(tile),
        );
    }
    sites
}

/// Resolve the query before the search can call back into the map. Ring
/// searches need the origin's region, adjacent ones the town's region.
pub(crate) struct SiteSearch {
    placement: std::sync::Arc<pl::EeCpPlacementObj>,
    area: pl::SearchArea,
}

impl SiteSearch {
    pub(crate) fn read(
        world: &crate::World,
        player: &crate::world::Player,
        request: &pl::SiteRequest<'_>,
    ) -> Option<Self> {
        use pl::PlacementMode::*;
        let placement = player.computer()?.objects.placement.clone()?;
        let grid = pw::Terrain::from_world(world);
        grid.map?;
        let class = grid.classes.get(crate::ids::ClassId::new(request.class.try_into().ok()?))?;
        let manager = search_terrain(world)?;
        let town = placement.town_tile();
        let region = |[x, y]: Tile| manager.region_id_in(world, TilePoint { x, y }, 2);
        let mut area = pl::SearchArea { size: class.fields.mTileSize, town, ..Default::default() };
        match request.mode {
            Ring | Tower => {
                area.continent = region(request.at);
                if request.mode == Tower {
                    area.range = player
                        .objects
                        .upgrades
                        .get(request.class as usize)
                        .and_then(|&id| world.upgrade(id))
                        .map_or(0., |upgrade| upgrade.fields.mRange);
                }
            }
            Adjacent => {
                area.adjacent = grid.adjacent_footprints(request.units);
                area.continent = region(town);
            }
            Centre | Classic | Dock => {}
        }
        Some(Self { placement, area })
    }

    pub(crate) fn run(
        self,
        cp: &Cp<'_>,
        request: pl::SiteRequest<'_>,
        random: &ee_base::random::RandomStream,
    ) -> EeCpPlaceResult {
        pl::next_place_search(&mut Game { random, ..game_in(cp) }, &self.placement.rust, request, &self.area)
    }
}

// ---- the computer player's lists (cp::lists): made, dropped, the C++'s loops over the centres

pub(super) fn centers_delete_in(cp: &Cp<'_>) {
    let centers = cp.edit_fields(|r| std::mem::take(&mut r.lists_mut().centers));
    lists::delete_centers(&mut game_in(cp), centers);
}

pub(super) fn centers_adopt_in(cp: &Cp<'_>, centers: &[u64], unit: u64) {
    lists::adopt_by_all(&mut game_in(cp), centers, unit);
}

pub(super) fn centers_release_in(cp: &Cp<'_>, centers: &[u64], unit: u64) {
    lists::release_by_all(&mut game_in(cp), centers, unit);
}

pub(super) fn center_load_in(cp: &Cp<'_>, f: &mut SaveFile<'_>, version: (u32, u32)) -> i32 {
    let mut h = game_in(cp);
    let (r, c) = lists::load(&mut h, version.0, version.1, f);
    cp.edit_fields(|r| r.lists_mut().centers.push(c));
    r
}

pub(super) fn center_save_at_in(cp: &Cp<'_>, i: usize, f: &mut SaveFile<'_>, version: (u32, u32)) -> i32 {
    let mut h = game_in(cp);
    let c = cp.read_fields(|r| r.lists().handle_at(i));
    lists::save(&mut h, c, version.0, version.1, f)
}

fn center_tile(
    world: &crate::World,
    center: &lists::CpCenter,
    recording: Option<&crate::app::capture::Recording>,
) -> Option<Tile> {
    let grid = pw::Terrain::from_world(world);
    super::resource_center::center_tile(
        &center.units,
        center.main,
        |id| {
            if id == crate::units::host::EE_UNIT_ID_NONE {
                return None;
            }
            let handle = crate::units::ffi::UnitLookup::Live.resolve_in(world, id) as u64;
            if handle == 0 {
                return None;
            }
            let unit = crate::world::UnitView::from_world_handle(world, handle)
                .map(|u| pw::unit_info_in(world, u))
                .unwrap_or_default();
            Some((unit.tile, unit.tile_size))
        },
        |t| grid.map.and_then(|m| pw::tile_in(m, t)).is_some_and(|tile| tile.units().is_empty()),
        recording,
    )
}

/// The strategy asks for a centre with a default output tile. PLCE records
/// the original ids before any radius or block-ring utility capture.
pub(crate) fn strategy_center(world: &crate::World, player: u64, index: usize) -> Tile {
    let owner = world.player_by_handle(player).expect("registered computer player");
    let center = &owner.computer().expect("computer player").fields.lists().centers[index];
    let recording = &owner.ai_session().recording;
    let mut scope = pc::placement_in(world, recording, player, lists::EE_CP_PLCE_CENTER_GET_CENTER);
    if let Some(s) = &mut scope {
        s.center_state(center);
    }
    let tile = center_tile(world, center, recording.active().then_some(recording.as_ref())).unwrap_or_default();
    if let Some(mut s) = scope {
        s.word(tile[0] as u32);
        s.word(tile[1] as u32);
        s.finish_placement(None);
    }
    tile
}

// ---- EEComputerPlayer's own bodies (ee_sim::cp::events)

pub(super) fn group_resources(
    world: &crate::World,
    player: &crate::world::Player,
    recording: &crate::app::capture::Recording,
    capture: bool,
) -> Option<ev::Resources> {
    let me = player.as_handle();
    let layout = pw::layout_in(world, player);
    let grid = pw::Terrain::from_world(world);
    let resources = Owner::Slot(0)
        .select_in(world)
        .into_iter()
        .flat_map(|gaia| crate::world::PlayerView::from_player(gaia).units_in(world))
        .map(|u| (u.handle(), pw::unit_info_in(world, u)));
    ev::resources_near_town(layout, resources, |town, unit, [x, y]| {
        // Keep the town lookup per eligible object, before the ring note
        // and its PathAreaAt captures. Only different regions need connectivity.
        let id = grid.path_region(&[town]);
        let tiles = if capture {
            crate::units::uu_ffi::square_ring_tiles(recording, x, y, 1)
        } else {
            crate::units::uu_tiles::square_ring_tiles(x, y, 1)
        };
        id == grid.path_region(&tiles)
            || pw::citizen_connected(
                world,
                search_terrain(world).expect("live continent manager"),
                me,
                town,
                super::place_host::CitizenTarget::Unit(unit),
            )
    })
}

pub(super) fn apply_groups(cp: &Cp<'_>, resources: ev::Resources, rebuild: bool) {
    let mut game = game_in(cp);
    if rebuild {
        ev::regroup(&mut game, resources);
    } else {
        ev::update_groups(&mut game, resources);
    }
}
