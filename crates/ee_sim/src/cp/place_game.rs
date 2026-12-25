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
use crate::astar::cm_query::PathRegion;
use crate::astar::kinds::ContinentCategory;
use crate::ids::{AreaHandle, CenterHandle, ClassId, PlayerHandle, PlayerId, UnitHandle};
use crate::rmap::kinds::MapCharacteristics;
use crate::units::player::PlayerMutation;
use ee_data::known;
use ee_data::unit_roles::Role;
impl Selection for AreaSite {
    type Matched<'w> = (Tile, i32);
    fn select_in(self, world: &crate::World) -> Option<(Tile, i32)> {
        match self {
            Self::Unit(unit) => {
                // Stale center entries used the default unit tile (0,0).
                let tile = crate::world::UnitView::from_world_handle(world, unit).map_or([0, 0], |u| {
                    let (x, y) = u.tile_or_far();
                    [x as i32, y as i32]
                });
                Some((tile, 1))
            }
            Self::Footprint(class, tile) => Some((tile, pw::SiteClass(class).select_in(world)?.fields.tile_size)),
        }
    }
}

/// Player identity and capture session. The live placement belongs to the world.
#[derive(Clone)]
pub struct EeCpPlaceCtx {
    /// Placement and trace work can continue after the controller borrow ends.
    pub(crate) data: std::sync::Arc<ee_data::tables::SimulationData>,
    pub(crate) session: std::sync::Arc<crate::ai::Session>,
    /// the `EEComputerPlayer*` (its `EEPlayer*`: the first base)
    pub player: PlayerHandle,
    /// `player_id`
    pub player_id: PlayerId,
    /// `EESimCaptureRecord::Active()`: the tile lists go through the noted entry points (their TEST ONLY notes)
    pub capture: bool,
}

use super::{place_world as pw, player_world as players, Owner};
use crate::astar::{cm_queries::CmArea, continent_grid::TilePoint, world_view::search_terrain};

struct Game<'a> {
    world: &'a mut crate::World,
    ctx: &'a EeCpPlaceCtx,
    scopes: Vec<Option<pc::EeCpPlaceScope>>,
    /// The centres under construction, by the key each will be listed under.
    pending_centers: Vec<(CenterHandle, lists::CpCenter)>,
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
    player: PlayerHandle,
    main: UnitHandle,
    anchor: Option<Option<UnitHandle>>,
}

impl crate::units::player::PlayerMutation for RecountMorale {
    type Output = super::resource_center::Housing;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let anchor = self.anchor.map(|unit| {
            let (_, x, y) = crate::astar::cm_queries::unit_facts_in(world, unit);
            let cm = search_terrain(world).expect("live continent manager");
            let continent = cm.region_id_in(world, TilePoint { x, y }, PathRegion::LandMass);
            let (tx, ty) = crate::world::UnitView::from_world_handle(world, unit).map_or((0, 0), |u| u.tile_or_far());
            (continent, [tx as i32, ty as i32])
        });
        let unit = crate::world::UnitView::from_world_handle(world, self.main);
        let main = unit.map(|u| pw::unit_info_in(world, u)).unwrap_or_default();
        let effect = unit.and_then(|u| pw::morale_effect(u, &world.area_effects));
        let radius = effect.map_or(0., |e| world.area_effects.radius_in(world, e));
        let morale = effect.map(|effect| {
            world.area_effects.mark_dirty(effect);
            crate::tech::area_records::AreaEffects::recount_in(world, effect);
            let records = &world.area_effects;
            (records.level_in(world, effect), records.max_level(effect), records.radius_in(world, effect))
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
                let (x, y) =
                    crate::world::UnitView::from_world_handle(world, handle).expect("living house").tile_or_far();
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
    strict_class: Option<ClassId>,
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
            if !tiles
                .iter()
                .any(|&[x, y]| regions.region_id_in(world, TilePoint { x, y }, PathRegion::LandMass) == continent)
            {
                return SiteSafety::Disconnected;
            }
        }
        if let SiteAccess::Land { from, continent } = self.access {
            let power = known::civ_power::PATHFINDING;
            let pathfinding = world
                .player_by_handle(self.player.0)
                .is_some_and(|player| crate::units::player_civ::has_power(world.data(), player, power));
            let regions = Regions.select_in(world).expect("live continent manager");
            let reachable = if pathfinding && from != [-1, -1] {
                let target = super::place_host::CitizenTarget::Site { tile: self.tile, land_mass: continent };
                pw::citizen_connected(world, regions, self.player.0, from, target)
            } else {
                let [x, y] = self.tile;
                regions.region_id_in(world, TilePoint { x, y }, PathRegion::LandMass) == continent
            };
            if !reachable {
                return SiteSafety::Blocked;
            }
        }
        if crate::ai::next_game::next_site_threat(world, self.player, self.tile) {
            return SiteSafety::Blocked;
        }
        let Some(class) = self.strict_class else { return SiteSafety::Clear };
        let flags = world.map().map_or(MapCharacteristics::NONE, |m| m.fields.map_characteristics);
        let regions = Regions.select_in(world).expect("live continent manager");
        let [x, y] = self.tile;
        let safety = pl::strict_site(flags, |area| regions.area_at_in(world, area, TilePoint { x, y }).is_some());
        pl::farm_clearance(safety, world.type_has_role(Role::Farm, class), || {
            crate::units::uu_ffi::tile_unit_of_type_in(world, self.tile, known::unit::RES_FORAGE_BUSH).is_some()
        })
    }
}

impl Game<'_> {
    fn capture(&self) -> bool {
        self.ctx.capture
    }
}

impl PlaceHost for Game<'_> {
    fn player_id(&mut self) -> PlayerId {
        self.ctx.player_id
    }
    fn player_handle(&mut self) -> PlayerHandle {
        self.ctx.player
    }
    fn layout(&mut self) -> Layout {
        Owner::Player(self.ctx.player).read_in(self.world, pw::layout_in).expect("registered player")
    }
    fn has_role(&mut self, role: Role, class: ClassId) -> bool {
        self.world.type_has_role(role, class)
    }
    fn building(&mut self, class: ClassId) -> Building {
        Owner::Player(self.ctx.player)
            .read_in(self.world, |world, player| {
                let record = pw::SiteClass(class).select_in(world);
                let range = player
                    .objects
                    .upgrades
                    .get(class.index())
                    .and_then(|&id| world.upgrade(id))
                    .map_or(0.0, |u| u.fields.range);
                let kind = record.and_then(|c| players::tech_kind(world, player, c.fields.technology?));
                Building { size: record.map(|c| c.fields.tile_size), range, kind }
            })
            .expect("registered player")
    }
    fn wonders(&mut self) -> Vec<UnitHandle> {
        Owner::Player(self.ctx.player).read_in(self.world, players::wonders).unwrap_or_default()
    }
    fn claim_range_on(&mut self) -> bool {
        self.ctx.session.switches_for(self.ctx.data.clone()).claim_range_on(self.ctx.player_id)
    }
    fn claim_range(&mut self) -> i32 {
        crate::ai::personality::CLAIM_RANGE as i32
    }
    fn owned_placements(&mut self) -> Vec<super::place_host::OwnedPlacement> {
        Owner::Player(self.ctx.player).read_in(self.world, pw::owned_placements_in).unwrap_or_default()
    }
    fn units_of_type(&mut self, unit_type: ClassId, player: PlayerId, units: &mut Vec<UnitHandle>) {
        crate::units::uu_ffi::PlayerUnits::collect(self.world, unit_type, player.raw().into(), units)
            .record(self.world);
    }
    fn dock_inputs(&mut self, class: ClassId) -> Option<super::place_host::DockInputs> {
        use super::place_host::{existing_docks, DockInputs};
        (pw::SiteClass(class), Owner::Slot(0)).read_in(self.world, |world, (dock, gaia)| {
            let nature = players::units(world, gaia);
            let docks = Owner::Player(self.ctx.player)
                .select_in(world)
                .map(|owner| existing_docks(class, pw::owned_placements_in(world, owner)))
                .unwrap_or_default();
            DockInputs { nature, docks, size: dock.fields.tile_size }
        })
    }
    fn runway_end(&mut self, airport: UnitHandle) -> (u32, Tile) {
        super::UnitKey::from(airport)
            .read_in(self.world, |world, id| {
                super::place_host::runway(airport, |handle| {
                    let view = if handle == Some(airport) {
                        crate::world::UnitView::from_world_id(world, id)
                    } else {
                        crate::world::UnitView::from_world_handle(world, handle)
                    };
                    view.map(|unit| pw::unit_info_in(world, unit)).unwrap_or_default()
                })
            })
            .unwrap_or_default()
    }
    fn next_town_shore(&mut self, towns: &mut CandidateAreas<(Option<AreaHandle>, Tile)>) -> Option<(Tile, Vec<Tile>)> {
        if towns.exhausted() {
            return None;
        }
        pw::Grid
            .read_in(self.world, |world, terrain| {
                towns.next_open(
                    |town| {
                        let Some(player) = world.player_by_handle(self.ctx.player) else { return Vec::new() };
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
    fn centers(&mut self) -> Vec<CenterHandle> {
        self.with_fields(|f| f.lists().handles().collect())
    }
    fn center_units(&mut self, center: CenterHandle) -> Vec<u32> {
        self.with_center(center, |c| c.units.clone())
    }
    fn center_unit(&mut self, center: CenterHandle) -> u32 {
        self.with_center(center, |c| c.main)
    }
    fn center_active(&mut self, center: CenterHandle) -> bool {
        self.with_center(center, |c| c.active)
    }
    fn center_set_order(&mut self, center: CenterHandle, ids: &[u32]) {
        self.with_center(center, |c| {
            for (slot, &id) in c.units.iter_mut().zip(ids) {
                *slot = id;
            }
        });
    }
    fn with_center_mut(&mut self, center: CenterHandle, f: &mut dyn FnMut(&mut lists::CpCenter)) {
        if let Some((_, c)) = self.pending_centers.iter_mut().find(|(key, _)| *key == center) {
            f(c);
            return;
        }
        self.with_fields(|r| {
            if let Some(c) = r.lists_mut().center_mut(center) {
                f(c);
            }
        });
    }
    fn unit_reference(&mut self, unit: UnitHandle) {
        crate::units::step::UnitStep::for_tick(self.world, unit).retain();
    }
    fn unit_handle(&mut self, unit: UnitHandle) -> u32 {
        self.unit(unit).id
    }
    fn scope_open(&mut self, method: u32, unit: Option<UnitHandle>) -> u64 {
        let Some(mut s) = pc::placement_in(self.world, &self.ctx.session.recording, self.ctx.player, method) else {
            return 0;
        };
        if let Some(unit) = unit {
            s.word(super::LiveUnit(unit.into()).select_in(self.world).map_or(0xffff_fffe, |u| u.id()));
        }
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
        if let Some(s) = s {
            s.finish_placement(self.world);
        }
    }
    fn resolve(&mut self, id: u32) -> Option<UnitHandle> {
        if id == crate::units::host::EE_UNIT_ID_NONE {
            return None;
        }
        crate::units::ffi::UnitLookup::Live.resolve_in(self.world, id)
    }
    fn unit(&mut self, unit: impl Into<Option<UnitHandle>>) -> EeCpUnitInfo {
        unit.into().and_then(|unit| super::read_unit_in(self.world, unit, pw::unit_info_in)).unwrap_or_default()
    }
    fn within_drop_distance(&mut self, site: UnitHandle, ids: &[u32], area: f32) -> bool {
        use crate::units::unit_geom::{distance_squared_y_first, physical_xy, target_xy};
        super::UnitKey::from(site)
            .read_in(self.world, |world, id| {
                let from = physical_xy(world.units().get(id));
                ids.iter().any(|&id| {
                    let target = crate::units::ffi::resolve_unit_in(world, id);
                    distance_squared_y_first(from, target_xy(world, target)) < area
                })
            })
            .unwrap_or(false)
    }
    fn border_open(&mut self, builder: ClassId, tiles: &[Tile], site: bool) -> bool {
        pw::Grid
            .read_in(self.world, |_, grid| pl::border_passes(tiles, site, grid.walkable(builder)))
            .unwrap_or_default()
    }
    fn center_tile(&mut self, center: CenterHandle) -> Option<Tile> {
        Owner::Player(self.ctx.player)
            .read_in(self.world, |world, player| {
                let record = self
                    .pending_centers
                    .iter()
                    .find(|(key, _)| *key == center)
                    .map(|(_, c)| c)
                    .or_else(|| player.computer()?.fields.lists().center(center))
                    .expect("live resource centre");
                center_tile(world, record, self.capture())
            })
            .flatten()
    }
    fn shore_at(&mut self, [x, y]: Tile) -> Vec<Tile> {
        Regions
            .read_in(self.world, |w, r| {
                let coast = r.continent_at_in(w, TilePoint { x, y });
                if coast.is_none() {
                    Vec::new()
                } else {
                    pw::Terrain::from_world(w).shore_tiles(coast)
                }
            })
            .expect("live continent manager")
    }
    fn citizen_connected(&mut self, from: Tile, target: super::place_host::CitizenTarget) -> bool {
        Regions
            .read_in(self.world, |w, r| pw::citizen_connected(w, r, self.ctx.player, from, target))
            .expect("live continent manager")
    }
    fn tile_continent(&mut self, t: Tile) -> u16 {
        Regions
            .read_in(self.world, |w, r| r.region_id_in(w, TilePoint { x: t[0], y: t[1] }, PathRegion::LandMass))
            .expect("live continent manager")
    }
    fn has_builder_for(&mut self, tile: Tile, class: ClassId) -> bool {
        Owner::Player(self.ctx.player)
            .read_in(self.world, |mut world, player| {
                let [x, y] = tile;
                if class == known::unit::B_SPACE_DOCK
                    && !crate::units::uu_cloak::space_dock_site_open(&mut world, x, y, Some(self.ctx.player))
                {
                    return false;
                }
                let cm = search_terrain(world).expect("live continent manager");
                let area = cm.area_at_in(world, CmArea::PathArea, TilePoint { x, y });
                let layout = pw::layout_in(world, player);
                let edge = world.map().is_some_and(|m| crate::terrain::ground::is_edge_tile(&m.rts, x, y));
                let shore = world.type_has_role(Role::ShoreSite, class);
                let site = pl::BuilderSite::new(tile, class, shore, &layout, || {
                    pw::SiteClass(class).select_in(world).map_or(0, |c| c.fields.tile_size)
                });
                crate::world::PlayerView::from_player(player).units_in(world).any(|u| {
                    site.accepts(
                        pw::unit_info_in(world, u),
                        |unit| edge || cm.unit_area_at_in(world, CmArea::PathArea, Some(unit)) == area,
                        |[x, y]| {
                            let coast = cm.continent_at_in(world, TilePoint { x, y });
                            if coast.is_none() {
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
        chokes: &mut CandidateAreas<Option<AreaHandle>>,
        class: ClassId,
        units: &mut Vec<UnitHandle>,
    ) -> Option<Vec<Tile>> {
        if chokes.exhausted() {
            return None;
        }
        Owner::Player(self.ctx.player)
            .read_in(self.world, |world, player| {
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
        class: ClassId,
        size: i32,
        block: Block,
        tiles: &mut std::slice::Iter<'_, Tile>,
    ) -> Option<Tile> {
        if tiles.as_slice().is_empty() {
            return None;
        }
        pw::Grid
            .read_in(self.world, |world, grid| {
                let player = self.ctx.player;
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
                    crate::units::uu_ffi::block_takes_at(world, Some(player), class, at, dimensions).then_some(tile)
                })
            })
            .flatten()
    }
    fn site_safety(&mut self, tile: Tile, strict_class: Option<ClassId>, access: SiteAccess<'_>) -> SiteSafety {
        AssessSite { player: crate::ai::CpHandle(self.ctx.player), tile, strict_class, access }.apply_in(self.world)
    }
    fn random(&mut self, max: i32) -> i32 {
        self.world.draw_int(0, max)
    }
    fn sort_order(&mut self, keys: &[i64]) -> Vec<usize> {
        super::place_world::sort_order(keys).into_iter().map(|i| i as usize).collect()
    }
    fn has_area_effect(&mut self, kind: i32, site: AreaSite, player: PlayerId) -> bool {
        let Some(kind) = crate::tech_consts::EEAreaEffectKind::from_id(kind as u32) else { return false };
        site.read_in(self.world, |world, (tile, size)| {
            let areas = world.area_effects.search_in(
                world,
                crate::tech::area_records::Search::Effect(kind),
                player.raw().into(),
                None,
            );
            super::place_host::effect_in_square(tile, size, |x, y| {
                areas.find_in(world, ee_base::math::types::Ge2DPoint { x: x as f32, y: y as f32 }).is_some()
            })
        })
        .unwrap_or(false)
    }
    fn housing(&mut self, main: UnitHandle, anchor: Option<Option<UnitHandle>>) -> super::resource_center::Housing {
        RecountMorale { player: self.ctx.player, main, anchor }.apply_in(self.world)
    }
    fn effect_radii(&mut self, class: ClassId) -> [Option<f32>; 4] {
        players::Upgrade(Owner::Player(self.ctx.player), class)
            .read_in(self.world, |world, u| {
                u.fields.area_effect_templates.map(|index| {
                    (index != 0).then(|| {
                        let t = world.area_template(index as u32).expect("live area template");
                        t.fields.radius
                    })
                })
            })
            .unwrap_or_default()
    }
    // the tile lists: the pure math, or the noted entry points (the same Rust) while the capture records
    fn square_ring_tiles(&mut self, t: Tile, radius: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring_tiles(self.world, t[0], t[1], radius);
        }
        crate::units::uu_tiles::square_ring_tiles(t[0], t[1], radius)
    }
    fn square_block_ring(&mut self, t: Tile, size: i32, tiles: &mut Vec<Tile>) {
        super::resource_center::block_ring(self.capture().then_some(&*self.world), t, size, tiles);
    }
    fn square_ring(&mut self, t: Tile, w: i32, h: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring(self.world, t[0], t[1], w, h, false);
        }
        crate::units::uu_tiles::square_ring(t[0], t[1], w, h)
    }
    fn side_tiles(&mut self, t: Tile, size: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring(self.world, t[0], t[1], size, size, true);
        }
        crate::units::uu_tiles::square_ring(t[0], t[1], size, size)
    }
    fn corner_tiles(&mut self, t: Tile, size: i32) -> Vec<Tile> {
        let corners = super::place_host::corner_tiles_all(t[0], t[1], size);
        if self.capture() {
            let n = crate::units::uu_note::Note::begin(self.world, 25);
            n.i(1).i(t[0].into()).i(t[1].into()).i(size.into()).t(&corners);
        }
        corners
    }
    fn tiles_in_radius(&mut self, t: Tile, radius: u32, inclusive: bool, tiles: &mut Vec<Tile>) {
        super::resource_center::center_radius(self.capture().then_some(&*self.world), t, radius, inclusive, tiles);
    }
}

impl PlayerHost for Game<'_> {
    fn with_fields<R>(&mut self, f: impl FnOnce(&mut EeCpFields) -> R) -> R {
        crate::units::player::with_player_mut_in(self.world, self.ctx.player, |player| {
            f(&mut player.computer_mut().expect("computer player").fields)
        })
        .expect("registered player")
    }
    fn center_create(&mut self, unit: Option<UnitHandle>) -> CenterHandle {
        let c = lists::create(self, unit);
        let key = self.with_fields(|r| r.lists_mut().centers.reserve());
        self.pending_centers.push((key, c));
        key
    }
    fn center_list(&mut self, center: CenterHandle, front: bool) {
        let idx = self
            .pending_centers
            .iter()
            .position(|(key, _)| *key == center)
            .expect("ee_sim::cp: centre made by center_create");
        let (key, c) = self.pending_centers.remove(idx);
        self.with_fields(|r| r.lists_mut().centers.list(key, c, front));
    }
    fn center_is_within(&mut self, center: CenterHandle, unit: UnitHandle) -> bool {
        lists::is_within_radius(self, center, unit)
    }
    fn center_add(&mut self, center: CenterHandle, unit: UnitHandle) {
        lists::add_unit(self, center, unit);
    }
    fn center_contains(&mut self, center: CenterHandle, unit: UnitHandle) -> bool {
        lists::contains(self, center, unit)
    }
    fn center_adopt(&mut self, center: CenterHandle, unit: UnitHandle) {
        lists::adopt_drop_site(self, center, unit);
    }
    fn center_set_main(&mut self, center: CenterHandle, unit: UnitHandle) {
        lists::set_initial_unit(self, center, unit);
    }
    fn center_get_center(&mut self, center: CenterHandle, tile: &mut Tile) {
        lists::get_center(self, center, tile);
    }
    fn center_set_active(&mut self, center: CenterHandle, active: bool) {
        lists::set_active(self, center, active, 0);
    }
    fn centers_sort(&mut self, from: Tile) {
        let centers = self.centers();
        // the original's std::sort by the centres' GetCenter (each with its PLCE record): MSVC's, the same order of ties
        let mut order = centers;
        let mut key = |c: CenterHandle| {
            let mut t = [0i32; 2];
            lists::get_center(self, c, &mut t);
            let (dx, dy) = ((from[0] as i32).wrapping_sub(t[0] as i32), (from[1] as i32).wrapping_sub(t[1] as i32));
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        crate::units::msvc_sort::sort_by(&mut order, |&a, &b| key(a) < key(b));
        // the sort only read the centres
        self.with_fields(|r| r.lists_mut().centers.reorder(order));
    }
}

impl Game<'_> {
    fn with_center<R>(&mut self, center: CenterHandle, f: impl FnOnce(&mut lists::CpCenter) -> R) -> R {
        if let Some((_, c)) = self.pending_centers.iter_mut().find(|(key, _)| *key == center) {
            return f(c);
        }
        self.with_fields(|r| f(r.lists_mut().center_mut(center).expect("live resource centre")))
    }
}

/// Searches and nested centre callbacks use the same player and world.
fn game_in<'a>(world: &'a mut crate::World, ctx: &'a EeCpPlaceCtx) -> Game<'a> {
    Game { world, ctx, scopes: Vec::new(), pending_centers: Vec::new() }
}

/// The first search for a dock or a space dock collects the shore tiles, as the original's build manager did in its first
/// turn. A load collects them again.
fn collect_sites(world: &mut crate::World, ctx: &EeCpPlaceCtx, request: &pl::SiteRequest<'_>) {
    let wanted = request.mode == pl::PlacementMode::Classic && pl::uses_collected_sites(request.class);
    if !wanted || search_terrain(world).is_none() {
        return;
    }
    let placement = world.player_by_handle(ctx.player).and_then(|p| p.computer()?.objects.placement.as_ref());
    let Some(town) = placement.filter(|p| !p.rust.site_tiles_collected).map(|p| p.town) else { return };
    let sites = restored_sites(world, ctx, town);
    let player = world.player_by_handle_mut(ctx.player).expect("registered player");
    if let Some(placement) = &mut player.computer_mut().expect("computer player").objects.placement {
        std::sync::Arc::make_mut(placement).restore_sites(sites);
    }
}

/// Build replacement site lists without retaining a player borrow during
/// ring capture. Install both lists together after the final callback.
pub(super) fn restored_sites(world: &crate::World, ctx: &EeCpPlaceCtx, town: Option<Tile>) -> EeCpPlacement {
    let mut sites = EeCpPlacement::default();
    let grid = pw::Terrain::from_world(world);
    let Some(center) = town.filter(|_| grid.map.is_some()) else { return sites };
    let regions = Regions.select_in(world).expect("live continent manager");
    for category in [ContinentCategory::Water, ContinentCategory::Space] {
        let shore = pw::site_shore_in(world, regions, center, category);
        pl::collect_site_tiles(
            &mut sites,
            center,
            category,
            shore,
            |[x, y]| {
                if ctx.capture {
                    crate::units::uu_ffi::square_ring_tiles(world, x, y, 1)
                } else {
                    crate::units::uu_tiles::square_ring_tiles(x, y, 1)
                }
            },
            |tile| grid.terrain(tile),
        );
    }
    sites
}

/// Ring searches need the origin's region, adjacent ones the town's region.
struct SiteSearch {
    placement: std::sync::Arc<pl::EeCpPlacementObj>,
    area: pl::SearchArea,
}

impl SiteSearch {
    fn read(world: &crate::World, player: &crate::world::Player, request: &pl::SiteRequest<'_>) -> Option<Self> {
        use pl::PlacementMode::*;
        let placement = player.computer()?.objects.placement.clone()?;
        let grid = pw::Terrain::from_world(world);
        grid.map?;
        let class = grid.classes.get(request.class)?;
        let manager = search_terrain(world)?;
        let town = placement.town_or_far();
        let region = |[x, y]: Tile| manager.region_id_in(world, TilePoint { x, y }, PathRegion::LandMass);
        let mut area = pl::SearchArea { size: class.fields.tile_size, town, ..Default::default() };
        match request.mode {
            Ring | Tower => {
                area.continent = region(request.at);
                if request.mode == Tower {
                    area.range = player
                        .objects
                        .upgrades
                        .get(request.class.index())
                        .and_then(|&id| world.upgrade(id))
                        .map_or(0., |upgrade| upgrade.fields.range);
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
}

/// Record the request, run the candidate search, and digest the resulting
/// centres before returning to Lua. No game callbacks interrupt placement.
pub(crate) fn search_site(world: &mut crate::World, me: PlayerHandle, request: pl::SiteRequest<'_>) -> EeCpPlaceResult {
    const PLCE_NEXT_PLACE_SEARCH: u32 = 47;
    let player = world.player_by_handle(me).expect("registered player");
    let mut ctx = super::player_game::controller(world, player).expect("computer player");
    collect_sites(world, &ctx, &request);
    let player = world.player_by_handle(me).expect("registered player");
    let mut scope = pc::placement_in(world, &ctx.session.recording, me, PLCE_NEXT_PLACE_SEARCH);
    let search = SiteSearch::read(world, player, &request);
    ctx.capture = ctx.session.recording.active();
    if let Some(note) = &mut scope {
        note.word(request.class.raw() as u32);
        note.word(request.mode.capture_id() as u32);
        for word in [request.at[0], request.at[1], request.first, request.last] {
            note.word(word as u32);
        }
        note.word(request.units.len() as u32);
        for &id in request.units {
            note.word(id as u32);
        }
        note.word(request.site as u32);
    }
    let found = search.map_or(EeCpPlaceResult::MISSING, |s| {
        let mut game = game_in(world, &ctx);
        pl::next_place_search(&mut game, &s.placement.rust, request, &s.area)
    });
    if let Some(mut note) = scope {
        note.word(u32::from(found.found));
        note.word(found.x as u32);
        note.word(found.y as u32);
        note.word(found.gap as u32);
        note.record_centers_in(world, me);
        note.finish_placement(world);
    }
    found
}

// ---- the computer player's lists (cp::lists): made, dropped, the C++'s loops over the centres

/// The centre destructor releases members in list order, never the main
/// building. Resolve later members only after a final release has finished.
pub(super) fn clear_centers_and_placement(cp: &Cp<'_>, sim_world: &mut crate::World) {
    let mut centers = None;
    let mut index = 0;
    while let Some(last) = cp.owner.update_in(sim_world, |world| {
        let mut game = game_in(world, &cp.ctx);
        let remaining = centers.get_or_insert_with(|| game.with_fields(|r| r.lists_mut().centers.take()).into_iter());
        while let Some(center) = remaining.as_slice().first() {
            while let Some(&id) = center.units.get(index) {
                index += 1;
                let unit = game.resolve(id);
                if let Some(last) = crate::units::FinalRelease::take(game.world, unit) {
                    return Some(last);
                }
            }
            remaining.next();
            index = 0;
        }
        super::player_ops::ClearAfterCenters { player: cp.me(), recording: &cp.session().recording }
            .apply_in(game.world);
        None
    }) {
        last.finish(cp.owner, sim_world);
    }
}

pub(super) fn centers_adopt_in(
    world: &mut crate::World,
    ctx: &EeCpPlaceCtx,
    centers: &[CenterHandle],
    unit: UnitHandle,
) {
    lists::adopt_by_all(&mut game_in(world, ctx), centers, unit);
}

/// Release the main building while its link is still observable. If it
/// was the last holder, close the PLCE record only after unit teardown.
pub(super) struct CenterReleases {
    remaining: std::vec::IntoIter<CenterHandle>,
    pending: Option<(CenterHandle, Option<pc::EeCpPlaceScope>)>,
}

impl CenterReleases {
    pub(super) fn new(centers: Vec<CenterHandle>) -> Self {
        Self { remaining: centers.into_iter(), pending: None }
    }

    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        ctx: &EeCpPlaceCtx,
        unit: UnitHandle,
    ) -> Option<crate::units::FinalRelease> {
        let mut game = game_in(world, ctx);
        loop {
            let (center, mut scope, clear) = if let Some((center, scope)) = self.pending.take() {
                (center, scope, true)
            } else {
                let center = self.remaining.next()?;
                let mut scope = pc::placement_in(
                    game.world,
                    &ctx.session.recording,
                    ctx.player,
                    lists::EE_CP_PLCE_CENTER_RELEASE_UNIT,
                );
                if let Some(s) = &mut scope {
                    s.word(super::LiveUnit(unit.into()).select_in(game.world).map_or(0xffff_fffe, |u| u.id()));
                }
                let id = game.center_unit(center);
                let clear = game.resolve(id) == Some(unit);
                if clear {
                    if let Some(last) = crate::units::FinalRelease::take(game.world, Some(unit)) {
                        self.pending = Some((center, scope));
                        return Some(last);
                    }
                }
                (center, scope, clear)
            };
            game.with_center(center, |record| {
                if clear {
                    record.main = lists::EE_CP_LISTS_NONE;
                }
                if let Some(s) = &mut scope {
                    s.center_state(record);
                }
            });
            if let Some(s) = scope {
                s.finish_placement(game.world);
            }
        }
    }
}

pub(super) fn center_load_in(
    cp: &Cp<'_>,
    f: &mut SaveFile<'_>,
    version: (u32, u32),
    sim_world: &mut crate::World,
) -> i32 {
    let mut scope = pc::scope_begin_in(
        cp.owner,
        &cp.session().recording,
        cp.me(),
        lists::EE_CP_PLCE_CENTER_LOAD,
        false,
        None,
        sim_world,
    );
    let (r, center) = lists::load(version.0, version.1, f, |word| {
        if let Some(scope) = &mut scope {
            scope.word(word);
        }
    });
    if let Some(scope) = scope {
        scope.finish_placement(sim_world);
    }
    cp.owner.update_in(sim_world, |world| {
        game_in(world, &cp.ctx).with_fields(|r| r.lists_mut().centers.push(center));
    });
    r
}

pub(super) fn center_save_at_in(
    cp: &Cp<'_>,
    i: usize,
    f: &mut SaveFile<'_>,
    version: (u32, u32),
    sim_world: &mut crate::World,
) -> i32 {
    let (scope, record) = cp.owner.update_in(sim_world, |world| {
        let mut h = game_in(world, &cp.ctx);
        let c = h.with_fields(|r| r.lists().handle_at(i));
        let mut scope = pc::placement_in(h.world, &cp.session().recording, cp.me(), lists::EE_CP_PLCE_CENTER_SAVE);
        if let Some(scope) = &mut scope {
            scope.word(version.0);
            scope.word(version.1);
            h.with_center(c, |center| scope.center_state(center));
        }
        (scope, super::resource_center::save_record(&mut h, c))
    });
    let status = super::resource_center::save(f, &record);
    if let Some(mut scope) = scope {
        scope.word(status as u32);
        scope.finish_placement(sim_world);
    }
    status
}

fn center_tile(world: &crate::World, center: &lists::CpCenter, noted: bool) -> Option<Tile> {
    let grid = pw::Terrain::from_world(world);
    super::resource_center::center_tile(
        &center.units,
        center.main,
        |id| {
            if id == crate::units::host::EE_UNIT_ID_NONE {
                return None;
            }
            let handle = crate::units::ffi::UnitLookup::Live.resolve_in(world, id)?;
            let unit = crate::world::UnitView::from_world_handle(world, handle)
                .map(|u| pw::unit_info_in(world, u))
                .unwrap_or_default();
            Some((unit.tile, unit.tile_size))
        },
        |t| grid.map.and_then(|m| pw::tile_in(m, t)).is_some_and(|tile| tile.units().is_empty()),
        noted.then_some(world),
    )
}

/// The strategy asks for a centre with a default output tile. PLCE records
/// the original ids before any radius or block-ring utility capture.
pub(crate) fn strategy_center(world: &crate::World, player: PlayerHandle, index: usize) -> Tile {
    let owner = world.player_by_handle(player).expect("registered computer player");
    let center = &owner.computer().expect("computer player").fields.lists().centers[index];
    let recording = &owner.ai_session().recording;
    let mut scope = pc::placement_in(world, recording, player, lists::EE_CP_PLCE_CENTER_GET_CENTER);
    if let Some(s) = &mut scope {
        s.center_state(center);
    }
    let tile = center_tile(world, center, recording.active()).unwrap_or_default();
    if let Some(mut s) = scope {
        s.word(tile[0] as u32);
        s.word(tile[1] as u32);
        s.finish_placement(world);
    }
    tile
}

// ---- EEComputerPlayer's own bodies (ee_sim::cp::events)

pub(super) fn group_resources(
    world: &crate::World,
    player: &crate::world::Player,
    capture: bool,
) -> Option<ev::Resources> {
    let me = player.handle();
    let layout = pw::layout_in(world, player);
    let grid = pw::Terrain::from_world(world);
    let resources = Owner::Slot(0)
        .select_in(world)
        .into_iter()
        .flat_map(|gaia| crate::world::PlayerView::from_player(gaia).units_in(world))
        .map(|u| (u.key(), pw::unit_info_in(world, u)));
    ev::resources_near_town(layout, resources, |town, unit, [x, y]| {
        // Keep the town lookup per eligible object, before the ring note
        // and its PathAreaAt captures. Only different regions need connectivity.
        let id = grid.path_region(&[town]);
        let tiles = if capture {
            crate::units::uu_ffi::square_ring_tiles(world, x, y, 1)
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

pub(super) fn apply_groups(world: &mut crate::World, ctx: &EeCpPlaceCtx, resources: ev::Resources, rebuild: bool) {
    let mut game = game_in(world, ctx);
    if rebuild {
        ev::regroup(&mut game, resources);
    } else {
        ev::update_groups(&mut game, resources);
    }
}
