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
use super::place_host::{AreaSite, Building, LandAccess, Layout};
use super::place_host::{EeCpUnitInfo, PlaceHost, Rect, RectFilter, SiteSafety, Tile};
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
    pub(crate) publication: crate::world::view::WorldPublication,
    pub(crate) session: std::sync::Arc<crate::ai::Session>,
    /// the `EEComputerPlayer*` (its `EEPlayer*`: the first base)
    pub player: u64,
    /// `mPlayerID`
    pub player_id: u32,
    /// `EESimCaptureRecord::Active()`: the tile lists go through the noted entry points (their TEST ONLY notes)
    pub capture: bool,
}

impl EeCpPlaceCtx {
    pub(crate) fn lobby_options(&self) -> crate::app::options_fields::EeAppOptionsFields {
        self.publication.clone().read().view().map(|world| *world.lobby_options().get()).unwrap_or_default()
    }
    pub(crate) fn game_options(&self) -> crate::app::options_fields::EeAppOptionsFields {
        self.publication.clone().read().view().map(|world| *world.game_options().get()).unwrap_or_default()
    }
}

use super::{place_world as pw, player_world as players, Owner};
use crate::astar::{cm_queries::CmArea, continent_grid::TilePoint, world_view::RegisteredManager};

struct Game<'a> {
    cp: &'a Cp<'a>,
    scopes: Vec<Option<pc::EeCpPlaceScope>>,
    #[allow(clippy::vec_box)]
    pending_centers: Vec<Box<lists::CpCenter>>,
}

/// A region lookup is valid only during the matching world read.
struct Regions;
impl Selection for Regions {
    type Matched<'w> = &'w crate::astar::cm::EeAStarCmRecord;

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        RegisteredManager::in_world(world).record()
    }
}

/// Threat evaluation lazily creates strategy memory. Inspect the same map's
/// hazards before releasing the player, without querying terrain for a
/// threatened site or a non-strict search.
struct AssessSite {
    player: crate::ai::CpHandle,
    tile: Tile,
    strict: bool,
    access: Option<LandAccess>,
}

impl crate::units::player::PlayerMutation for AssessSite {
    type Output = SiteSafety;

    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        // A rejected site must not initialize the strategy VM or run its threat check.
        if let Some(LandAccess { from, continent }) = self.access {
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
        if !self.strict {
            return SiteSafety::Clear;
        }
        let flags = world.map().map_or(0, |m| m.fields.mMapCharacteristics);
        let regions = Regions.select_in(world).expect("live continent manager");
        let [x, y] = self.tile;
        pl::strict_site(flags, |area| regions.area_at_in(world, area, TilePoint { x, y }) != 0)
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
        self.cp.session().switches().claim_range_on(self.cp.ctx.player_id as u64)
    }
    fn claim_range(&mut self) -> i32 {
        crate::ai::personality::CLAIM_RANGE as i32
    }
    fn owned_placements(&mut self) -> Vec<super::place_host::OwnedPlacement> {
        self.cp.select(Owner::Player(self.cp.me()), pw::owned_placements_in).unwrap_or_default()
    }
    fn own_units(&mut self) -> Vec<u64> {
        self.cp.select(Owner::Player(self.cp.me()), players::units).unwrap_or_default()
    }
    fn units_of_type(&mut self, unit_type: i32, player_id: u32, units: &mut Vec<u64>) {
        crate::units::uu_ffi::player_units_of_type_in(self.cp.owner, unit_type, player_id as i32, units);
    }
    fn nature_units(&mut self) -> Option<Vec<u64>> {
        self.cp.select(Owner::Slot(0), players::units)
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
    fn town_continents(&mut self, from: Tile) -> Vec<(u64, Tile)> {
        self.cp
            .select(Owner::Player(self.cp.me()), |w, p| {
                pw::town_continents_in(w, RegisteredManager::in_world(w).record(), p, from)
            })
            .unwrap_or_default()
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
    fn center_clear_units(&mut self, center: u64) {
        self.with_center(center, |c| c.units.clear());
    }
    fn center_add_unit(&mut self, center: u64, unit: u64) {
        lists::add_unit(self, center, unit);
    }
    fn center_restore_main(&mut self, center: u64, id: u32) -> i32 {
        if id as i32 != -1 {
            let handle = self
                .cp
                .select(pw::Grid, |world, _| {
                    let unit = crate::units::player_units::UnitQuery::WorldComplex(id).resolve(world)?;
                    Some(world.units().get_by_handle(unit)?.rts.mUnitID)
                })
                .flatten()
                .unwrap_or(lists::EE_CP_LISTS_NONE);
            self.with_center(center, |c| c.main = handle);
            let main = self.resolve(handle);
            if main != 0 {
                self.unit_reference(main);
            } else {
                return 3;
            }
        } else {
            self.with_center(center, |c| c.main = lists::EE_CP_LISTS_NONE);
        }
        0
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
    fn scope_open(&mut self, method: u32) -> u64 {
        let Some(s) =
            pc::scope_begin_in(self.cp.owner, &self.cp.session().shared.recording, self.cp.me(), method, false)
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
    fn scope_unit(&mut self, scope: u64, unit: u64) {
        let owner = self.cp.owner;
        if let Some(Some(s)) = scope.checked_sub(1).and_then(|i| self.scopes.get_mut(i as usize)) {
            s.record_unit_in(owner, unit);
        }
    }
    fn scope_close(&mut self, scope: u64) {
        let s = scope.checked_sub(1).and_then(|i| self.scopes.get_mut(i as usize)).and_then(Option::take);
        pc::scope_end_in(self.cp.owner, s, false);
    }
    fn has_player0(&mut self) -> bool {
        self.cp.select(Owner::Slot(0), |_, _| ()).is_some()
    }
    fn resolve(&mut self, id: u32) -> u64 {
        if id == crate::units::host::EE_UNIT_ID_NONE {
            return 0;
        }
        self.cp
            .select(pw::Grid, |world, _| crate::units::ffi::UnitLookup::Live.resolve_in(world, id) as u64)
            .unwrap_or(0)
    }
    fn restored_member(&mut self, id: u32) -> u64 {
        self.cp.select(Owner::Slot(0), |world, _| crate::units::uu_cases::world_unit_in(world, id)).unwrap_or(0)
    }
    fn adjacent_footprints(&mut self, ids: &[i64]) -> Vec<(Tile, i32)> {
        self.cp.select(pw::Grid, |_, grid| grid.adjacent_footprints(ids)).unwrap_or_default()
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
    fn can_stand(&mut self, class: i32, tile: Tile) -> bool {
        self.cp.select(pw::Grid, |_, grid| grid.walkable(class)(tile)).unwrap_or_default()
    }
    fn border_open(&mut self, builder: i32, tiles: &[Tile], site: bool) -> bool {
        self.cp.select(pw::Grid, |_, grid| pl::border_passes(tiles, site, grid.walkable(builder))).unwrap_or_default()
    }
    fn tile_free(&mut self, t: Tile) -> Option<bool> {
        self.cp.select(pw::Grid, |_, grid| Some(pw::tile_in(grid.map?, t)?.units().is_empty())).flatten()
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
    fn shore_tiles(&mut self, continent: u64) -> Vec<Tile> {
        self.cp.select(pw::Grid, |_, terrain| terrain.shore_tiles(continent)).unwrap_or_default()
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
    fn unit_continent(&mut self, unit: u64) -> u16 {
        self.cp
            .select(Regions, |w, r| {
                let (_, x, y) = crate::astar::cm_queries::unit_facts_in(w, unit);
                r.region_id_in(w, TilePoint { x, y }, 2)
            })
            .expect("live continent manager")
    }
    fn touches_continent(&mut self, tiles: &[Tile], continent: u16) -> bool {
        !tiles.is_empty()
            && self
                .cp
                .select(Regions, |w, r| {
                    tiles.iter().any(|&[x, y]| r.region_id_in(w, TilePoint { x, y }, 2) == continent)
                })
                .expect("live continent manager")
    }
    fn has_builder_for(&mut self, tile: Tile, class: i32) -> bool {
        self.cp
            .select((Regions, Owner::Player(self.cp.me())), |world, (cm, player)| {
                let [x, y] = tile;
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
            .expect("live continent manager and player")
    }
    fn tower_chokes(&mut self, town: Tile) -> Vec<u64> {
        self.cp
            .select(Regions, |world, cm| {
                let Some(player) = world.player_by_handle(self.cp.me()) else { return Vec::new() };
                pw::tower_chokes_in(world, cm, player, town)
            })
            .expect("live continent manager")
    }
    fn open_choke_tiles(&mut self, choke: u64, class: i32, units: &mut Vec<u64>) -> Vec<Tile> {
        self.cp
            .select(Owner::Player(self.cp.me()), |world, player| {
                pw::open_choke_tiles_in(world, player, choke, class, units)
            })
            .unwrap_or_default()
    }
    fn block_takes(&mut self, unit_type: i32, x: i32, y: i32, w: i32, h: i32) -> bool {
        crate::units::uu_ffi::block_takes_in(self.cp.owner, self.cp.me(), unit_type, [x, y], [w, h])
    }
    fn airport_facing(&mut self, center: Tile, t: Tile) -> Option<i32> {
        self.cp
            .select(pw::Grid, |world, grid| {
                grid.terrain(t)?;
                let manager = RegisteredManager::in_world(world).record().expect("live continent manager");
                pw::citizen_connected(world, manager, self.cp.me(), center, super::place_host::CitizenTarget::Tile(t))
                    .then(|| crate::units::ucn_noted::facing_quarter_in(world, t[0], t[1]))
            })
            .flatten()
    }
    fn site_safety(&mut self, tile: Tile, strict: bool, access: Option<LandAccess>) -> SiteSafety {
        self.cp.notify(AssessSite { player: self.cp.cp_handle(), tile, strict, access })
    }
    fn tile_unit_of_type(&mut self, t: Tile, unit_type: i32) -> bool {
        crate::units::uu_ffi::tile_unit_of_type_in(self.cp.owner, t, unit_type as u32) != 0
    }
    fn units_in_rect(&mut self, rect: Rect, filter: RectFilter, units: &mut Vec<u64>) {
        let bounds = (rect.left, rect.top, rect.right, rect.bottom);
        self.cp.select(pw::Grid, |_, grid| grid.houses(bounds, self.cp.me(), filter == RectFilter::LiveHouse, units));
    }
    fn random(&mut self, max: i32) -> i32 {
        self.cp.session().shared.random.generate_int(0, max)
    }
    fn space_dock_open(&mut self, t: Tile) -> bool {
        crate::units::uu_cloak::space_dock_site_open(
            &mut crate::units::uu_cloak::game::Dock(self.cp.owner),
            t[0],
            t[1],
            self.cp.me(),
        )
    }
    fn sort_order(&mut self, keys: &[i64]) -> Vec<usize> {
        super::place_world::sort_order(keys).into_iter().map(|i| i as usize).collect()
    }
    fn has_area_effect(&mut self, kind: i32, site: AreaSite, player: u32) -> bool {
        self.cp
            .select(site, |world, (tile, size)| {
                let areas = self.cp.session().shared.areas.search_in(
                    world,
                    crate::tech::area_records::Search::Effect(kind),
                    player,
                    None,
                );
                super::place_host::effect_in_square(tile, size, |x, y| {
                    areas.find_in(world, ee_base::math::types::Ge2DPoint { x: x as f32, y: y as f32 }).is_some()
                })
            })
            .unwrap_or(false)
    }
    fn morale_radius(&mut self, unit: u64) -> Option<f32> {
        let records = &self.cp.session().shared.areas;
        self.cp
            .read_unit(unit, |world, unit| {
                let effect = pw::morale_effect(unit, records)?;
                Some(records.radius_in(world, effect))
            })
            .flatten()
    }
    fn morale_recount(&mut self, unit: u64) -> Option<(i32, i32, f32)> {
        let records = &self.cp.session().shared.areas;
        self.cp
            .read_unit(unit, |world, u| {
                let effect = pw::morale_effect(u, records)?;
                records.mark_dirty(effect.raw());
                records.recount_in(world, effect);
                Some((
                    records.level_in(world, effect),
                    records.max_level(effect.raw()),
                    records.radius_in(world, effect),
                ))
            })
            .flatten()
    }
    fn effect_templates(&mut self, class: i32) -> [u32; 4] {
        self.cp
            .select(players::Upgrade(Owner::Player(self.cp.me()), class), |_, u| {
                u.fields.mAreaEffectTemplates.map(|id| id as u32)
            })
            .unwrap_or_default()
    }
    fn template_radius(&mut self, template: u32) -> f32 {
        self.cp.session().shared.areas.template_radius(template)
    }
    // the tile lists: the pure math, or the noted entry points (the same Rust) while the capture records
    fn square_ring_tiles(&mut self, t: Tile, radius: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring_tiles(&self.cp.session().shared.recording, t[0], t[1], radius);
        }
        crate::units::uu_tiles::square_ring_tiles(t[0], t[1], radius)
    }
    fn square_block_ring(&mut self, t: Tile, size: i32, tiles: &mut Vec<Tile>) {
        if self.capture() {
            crate::units::uu_ffi::block_ring(self.cp.owner, 1, t[0], t[1], size, size, tiles, false, true);
            return;
        }
        *tiles = super::place_host::square_block_ring_all(t[0], t[1], size);
    }
    fn square_ring(&mut self, t: Tile, w: i32, h: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring(&self.cp.session().shared.recording, t[0], t[1], w, h, false);
        }
        crate::units::uu_tiles::square_ring(t[0], t[1], w, h)
    }
    fn side_tiles(&mut self, t: Tile, size: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::square_ring(
                &self.cp.session().shared.recording,
                t[0],
                t[1],
                size,
                size,
                true,
            );
        }
        crate::units::uu_tiles::square_ring(t[0], t[1], size, size)
    }
    fn corner_tiles(&mut self, t: Tile, size: i32) -> Vec<Tile> {
        if self.capture() {
            return crate::units::uu_ffi::ring_corners(self.cp.owner, 1, t[0], t[1], size, size, true);
        }
        super::place_host::corner_tiles_all(t[0], t[1], size)
    }
    fn tiles_in_radius(&mut self, t: Tile, radius: u32, inclusive: bool, tiles: &mut Vec<Tile>) {
        if self.capture() {
            crate::units::uu_ffi::tiles_in_radius(
                &self.cp.session().shared.recording,
                t[0],
                t[1],
                radius,
                inclusive,
                tiles,
            );
            return;
        }
        crate::units::uu_tiles::tiles_in_radius(t[0], t[1], radius, inclusive, tiles)
    }
}

impl PlayerHost for Game<'_> {
    fn with_fields<R>(&mut self, f: impl FnOnce(&mut EeCpFields) -> R) -> R {
        self.cp.edit_fields(f)
    }
    fn behavior_float(&mut self, i: i32) -> f32 {
        self.cp.session().data().cp_behavior(i as usize).mFloatValue
    }
    fn cheat_on(&mut self, cheat: i32) -> bool {
        self.cp.session().switches().cheat_on(
            self.cp.ctx.player_id as u64,
            self.cp.ctx.lobby_options().mDifficulty,
            cheat,
        )
    }
    fn retirement_targets(&mut self) -> Vec<u64> {
        let cp = self.cp;
        cp.select(Owner::Player(cp.me()), |world, player| {
            if crate::world::WorldView::from_world(world).is_some_and(|v| v.loading_saved_game()) {
                return Vec::new();
            }
            let epoch =
                player.objects.mTechnologies.and_then(|id| world.tech().tree(id)).map_or(0, |t| t.mCurrentEpoch);
            if !self.cheat_on(ev::CP_CHEAT_RETIRE) || epoch < ev::CP_EPOCH_WW1 {
                return Vec::new();
            }
            let humans = pw::human_players_in(world, super::player_game::player_count(world));
            let candidates = crate::world::PlayerView::from_player(player).units_in(world).filter_map(|u| {
                let complex = u.complex_unit_in(world)?;
                let tree = complex.player_in(world)?.player().objects.mTechnologies?;
                let class = complex.class_in(world)?;
                let node = world.tech().tree_get(tree, class.unit_class().fields.mTechnology)?;
                (world.tech().is_obsolete(node) && complex.hit_points() > 0)
                    .then(|| (complex.handle(), class.unit_type() as i32))
            });
            ev::unseen_retirements(&humans, candidates, |unit, viewer| {
                crate::combat::leaves::seen_by_in(world, unit, Some(viewer), true)
            })
        })
        .unwrap_or_default()
    }
    fn population_policy(&mut self) -> super::events::PopulationPolicy {
        use crate::app::teams_ffi::{contains_in, count_in, has_enough_wonders_in};
        let player = self.cp.ctx.player_id;
        let deathmatch = super::player_game::is_deathmatch(&self.cp.ctx.game_options());
        self.cp
            .select(Owner::Player(self.cp.me()), |w, p| {
                super::events::PopulationPolicy::resolve(
                    &p.computer().expect("computer player").fields,
                    crate::units::player_econ::base_population_limit(w, p),
                    deathmatch,
                    || (0..count_in(w)).any(|team| !contains_in(w, team, player) && has_enough_wonders_in(w, team)),
                    || super::place_world::human_players_in(w, super::player_game::player_count(w)),
                )
            })
            .expect("registered player")
    }
    fn player_population(&mut self, player: u64) -> i32 {
        super::player_world::total_population(self.cp.owner, player, true, true) as i32
    }
    fn path_region(&mut self, tiles: &[Tile]) -> u16 {
        self.cp.select(pw::Grid, |_, grid| grid.path_region(tiles)).unwrap_or(0)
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
    fn favorite_candidates(&mut self, kind: i32) -> Vec<(i32, i32)> {
        super::player_game::favorite_candidates_in(self.cp, kind)
    }
    fn commit_favorite(&mut self, domain: i32, selected: Option<u32>) {
        self.cp.notify(ev::FavoriteChoice { player: self.cp.me(), domain, selected });
    }
    fn kill(&mut self, unit: u64) {
        crate::units::unit_calls::game::kill_for(self.cp.owner, unit, true, false, false);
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
    Game { cp, scopes: Vec::new(), pending_centers: Vec::new() }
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
                    crate::units::uu_ffi::square_ring_tiles(&ctx.session.shared.recording, x, y, 1)
                } else {
                    crate::units::uu_tiles::square_ring_tiles(x, y, 1)
                }
            },
            |tile| grid.terrain(tile),
        );
    }
    sites
}

pub(super) fn count_own_in(cp: &Cp<'_>, unit_type: i32) -> i32 {
    pl::count_own(&mut game_in(cp), unit_type)
}

/// `EECPNextPlaceSearch`
#[allow(clippy::too_many_arguments)]
pub(crate) fn next_place_search(
    cp: &Cp<'_>,
    placement: Option<&pl::EeCpPlacementObj>,
    class: i32,
    mode: pl::PlacementMode,
    x: i32,
    y: i32,
    first: i32,
    last: i32,
    ids: &[i64],
    site: i32,
) -> EeCpPlaceResult {
    pl::next_place_search(&mut game_in(cp), placement.map(|p| &p.rust), class, mode, [x, y], first, last, ids, site)
}

/// `EECPGateClass`
pub fn ee_cp_gate_class(epoch: i32) -> i32 {
    pl::gate_class(epoch)
}
/// `EECPWallClass`
pub fn ee_cp_wall_class(epoch: i32) -> i32 {
    pl::wall_class(epoch)
}

// ---- the computer player's lists (cp::lists): made, dropped, the C++'s loops over the centres

pub(super) fn centers_delete_in(cp: &Cp<'_>) {
    let centers = cp.edit_fields(|r| std::mem::take(&mut r.lists_mut().centers));
    lists::delete_centers(&mut game_in(cp), centers);
}

pub(super) fn centers_adopt_in(cp: &Cp<'_>, unit: u64) {
    let mut h = game_in(cp);
    let centers = h.centers();
    lists::adopt_by_all(&mut h, &centers, unit);
}

pub(super) fn centers_release_in(cp: &Cp<'_>, unit: u64) {
    let mut h = game_in(cp);
    let centers = h.centers();
    lists::release_by_all(&mut h, &centers, unit);
}

pub(super) fn centers_restore_in(cp: &Cp<'_>, version: (u32, u32), centers: &[u64]) -> i32 {
    lists::restore_all(&mut game_in(cp), centers, version.0, version.1)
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

/// Centre `i`'s `GetCenter` on a default tile (the next engine's view).
pub(crate) fn center_get_center_at(cp: &Cp<'_>, i: usize, tile: &mut Tile) {
    let mut h = game_in(cp);
    let c = cp.read_fields(|r| r.lists().handle_at(i));
    lists::get_center(&mut h, c, tile);
}

// ---- EEComputerPlayer's own bodies (ee_sim::cp::events)

pub(super) fn work_out_population_in(cp: &Cp<'_>) {
    ev::work_out_population(&mut game_in(cp))
}

pub(super) fn regroup_in(cp: &Cp<'_>) {
    ev::regroup(&mut game_in(cp))
}

pub(super) fn update_groups_in(cp: &Cp<'_>) {
    ev::update_groups(&mut game_in(cp))
}

pub(super) fn choose_favorite_in(cp: &Cp<'_>, domain_kind: i32) {
    ev::choose_favorite(&mut game_in(cp), domain_kind)
}

pub(super) fn restore_favorites_in(cp: &Cp<'_>) {
    ev::restore_favorites(&mut game_in(cp))
}

pub(super) fn choose_civilization_in(cp: &Cp<'_>, epoch: i32, waterless: bool, space: bool) -> Option<&'static [u8]> {
    let index = ev::choose_civilization(&mut game_in(cp), epoch, waterless, space)?;
    let bytes = ev::CP_CIVILIZATIONS[index].as_bytes();
    Some(bytes.strip_suffix(&[0]).unwrap_or(bytes))
}

pub(super) fn retire_obsolete_units_in(cp: &Cp<'_>) {
    ev::retire_obsolete_units(&mut game_in(cp))
}
