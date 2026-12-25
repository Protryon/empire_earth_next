//! The unit utilities over the world (the unit utilities lane, round 1): the tile and unit searches, the placement
//! tests and the wall lines of `src/Empire Earth/User Interface Thread/EEFOFindNewTargetNearOldTarget.cpp` (the
//! original's "EEUnitUtilities.cpp"), whole. Their pure geometry is [`super::uu_tiles`].
//!
//! The world is the [`UuHost`]: the map's tiles and their unit lists (walked in node order, as the C++ did), the
//! virtuals a body called (`IsPassableBy`, `CanMoveOnTerrain`, `GetPosition`, `GetSurroundingTiles`), the continent
//! manager, the C++ leaves that stay (`EEGetTileLine` with its CBTL record, `EEIsLineBlocked`) and the few writes
//! (a wall piece's frame set and facing). A unit's plain members are read in place, in the records its object
//! derives from ([`EeUnitsUuUnit`]: `EeUnitsRtsUnitFields`, `EeUnitsUnitFields`, `EeUnitsComplexUnitFields`,
//! `EeUnitsUnitClassFields`), one field at a time and never across a host call.
//!
//! Determinism (RUST_PLAN 2.1): the C++'s statements in order, its float operations in order, the C++ sorts as MSVC
//! sorts (`crate::msvc_sort`: an insertion sort up to 32 tiles, the introsort above), the random draws through the host in
//! the C++'s order and number.

// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there. The C++'s negated float comparisons
// (`!(a < b)`) are kept as written: they differ from the flipped comparison for a NaN.
#![allow(clippy::unnecessary_cast, clippy::neg_cmp_op_on_partial_ord)]

mod farms;
mod places;
mod rings;
mod standing;
mod walls;

use crate::astar::cm_query::PathRegion;
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{
    AreaHandle, ClassId, FamilyId, GroupId, MapHandle, PlayerHandle, TileHandle, UnitClassHandle, UnitHandle,
};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::units::uu_tiles::{
    jitter_heading, square_ring, sub_tile_steps, turn_direction, Tile, RING_ORDER_12, RING_ORDER_9,
};
use crate::world::{ClassView, UnitView};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
use ee_base::math::um::{floor, um_arctan2};
use ee_data::known;
use ee_data::unit_roles::Role;

#[cfg(not(test))]
pub(crate) use farms::installed_harvest_target;
#[cfg(test)]
pub(super) use farms::{available_farm, FarmScan};
pub use farms::{farm_drop_sites, resource_spots};
pub(super) use farms::{find_free_farm, installed_farm};
pub use places::{distance_squared_to_tile, find_place_on_tile, nearest_footprint_tile, pick_tile_near, tiles_around};
pub(super) use places::{find_placement, turn_away, PlacementActor, PlacementSearch};
#[cfg(not(test))]
pub(super) use places::{nearest_footprint_tile_from, pick_near, place_on_tile, surrounding};
#[cfg(not(test))]
pub(super) use rings::corner_blocked_in;
pub use rings::{block_ring, is_corner_blocked, remove_edge_tiles, ring_corners, ring_tiles, sorted_ring_tiles};
pub(crate) use rings::{block_ring_in, ring_corners_in};
pub(super) use rings::{combine_rings, sorted_ring_tiles_in};
#[cfg(not(test))]
pub(super) use standing::standing_of;
pub(super) use standing::{
    can_stand_at, collect_standing, is_tile_unblocked, stand_on_tile, StandingCheck, TileOccupancy,
};
pub use standing::{can_stand_on, tile_unit_standing, tile_units_standing};
pub(crate) use walls::pick_wall_pieces_in;
pub use walls::{extend_wall, extend_wall_line, make_wall_junctions, pick_wall_pieces, wall_line};
pub(super) use walls::{install_junction, wall_junction, wall_pieces_in};

/// The plain `EEComplexUnit` fields read by [`UuView`].
#[derive(Clone, Copy, Debug, Default)]
pub struct UuComplexFields {
    pub garrison_count: i32,
    pub animation: u32,
    pub water_state: i32,
    pub physics_action: u32,
    pub launch_yaw: f32,
    pub num_builders: i32,
    pub is_built: bool,
}

impl UuComplexFields {
    pub fn from_fields(f: &EeUnitsComplexUnitFields) -> Self {
        Self {
            garrison_count: f.garrison_count as i32,
            animation: f.animation as u32,
            water_state: f.water_state as i32,
            physics_action: f.current_physics_action as u32,
            launch_yaw: f.launch_yaw,
            num_builders: f.num_builders as i32,
            is_built: f.is_built,
        }
    }
}

/// A unit as the utilities read it: its object (`EEUnit*`), owned snapshots of its plain records, and the pointer
/// members and virtuals' answers the host reads once. `cx` / `class_fields` are `None` for a missing part; `obj` 0 is
/// no unit.
#[derive(Clone, Copy, Debug)]
pub struct EeUnitsUuUnit {
    pub obj: Option<UnitHandle>,
    pub rts: EeUnitsRtsUnitFields,
    pub unit: EeUnitsUnitFields,
    /// `complex_unit`'s record snapshot
    pub cx: Option<UuComplexFields>,
    /// `unit_class`'s record snapshot
    pub class_fields: Option<EeUnitsUnitClassFields>,
    pub class_obj: Option<UnitClassHandle>,
    pub complex: Option<UnitHandle>,
    /// The linked complex unit answers IsFoundation. Plain units always answer false.
    pub foundation: bool,
    pub own_foundation: bool,
    pub player: Option<PlayerHandle>,
    /// `tile` (`EETile*`)
    pub tile: Option<TileHandle>,
    /// the complex unit's `active_group`
    pub active_group: Option<GroupId>,
    /// `mPlayer->GetPlayerID()` (-1: no player)
    pub player_id: i32,
    /// `tile_node != NULL`
    pub on_map: u8,
    /// the class's `IsLandBuilding()`, `FliesOver()` (virtuals)
    pub land_building: u8,
    pub flies_over: u8,
    /// the complex unit's location (`mPhysicalModel.GetLocation()`'s x, y, z)
    pub location: [f32; 3],
    /// the complex unit's `mStats->mMaxVelocity`, `mStats->mAttack`
    pub stats_max_velocity: f32,
    pub stats_attack: f32,
    /// the complex unit's `stats != NULL`; its current command's `kind` (0: none)
    pub has_stats: u8,
    pub command: EEUnitActionID,
}

impl Default for EeUnitsUuUnit {
    fn default() -> Self {
        EeUnitsUuUnit {
            obj: None,
            rts: EeUnitsRtsUnitFields::default(),
            unit: EeUnitsUnitFields::default(),
            cx: None,
            class_fields: None,
            class_obj: None,
            complex: None,
            foundation: false,
            own_foundation: false,
            player: None,
            tile: None,
            active_group: None,
            player_id: -1,
            on_map: 0,
            land_building: 0,
            flies_over: 0,
            location: [0.0; 3],
            stats_max_velocity: 0.0,
            stats_attack: 0.0,
            has_stats: 0,
            command: EEUnitActionID::kActionInvalid,
        }
    }
}

/// A class's `IsLandBuilding()` and `FliesOver()` (the dispatch table's bodies, EEUnitClassKinds.cpp).
pub(crate) fn class_flags(c: &ClassView<'_>) -> (u8, u8) {
    let category = c.category();
    (
        u8::from(crate::units::cls_dispatch::is_land_building(category)),
        u8::from(crate::units::cls_dispatch::flies_over(category, c.domains())),
    )
}

/// A unit's record (`ee_units_uu_host_unit` was): its records, pointers and the class's two virtuals' answers.
pub(crate) fn unit_record(world: &crate::World, obj: Option<UnitHandle>) -> EeUnitsUuUnit {
    let Some(u) = UnitView::from_world_handle(world, obj) else { return EeUnitsUuUnit::default() };
    let complex = u.complex_unit_in(world);
    let class = u.class_in(world);
    let player = u.player_in(world);
    let (land_building, flies_over) = class.as_ref().map_or((0, 0), class_flags);
    let mut out = EeUnitsUuUnit {
        obj: Some(u.key()),
        rts: *u.rts_fields(),
        unit: *u.unit_fields(),
        cx: complex.as_ref().map(|c| UuComplexFields::from_fields(c.complex_fields())),
        class_fields: class.as_ref().map(|c| c.unit_class().fields),
        class_obj: class.as_ref().map(|c| c.handle()),
        complex: complex.map(|c| c.key()),
        own_foundation: u.is_complex() && u.complex_fields().is_foundation,
        foundation: complex.is_some_and(|c| c.is_complex() && c.complex_fields().is_foundation),
        player: player.as_ref().map(|p| p.key()),
        tile: u.tile_in(world).and_then(|t| t.as_tile().key()),
        player_id: player.as_ref().map_or(-1, |p| p.id() as i32),
        on_map: u8::from(u.has_tile_node()),
        land_building,
        flies_over,
        ..EeUnitsUuUnit::default()
    };
    let Some(c) = complex else { return out };
    out.active_group = c.active_group_id();
    out.location = c.location_in(world);
    if let Some(s) = world.upgrade(c.unit_fields().stats) {
        let sf = &s.fields;
        out.stats_max_velocity = sf.max_velocity;
        out.stats_attack = sf.attack;
        out.has_stats = 1;
    }
    out.command = c.command_type();
    out
}

/// Editor spacing already has the placed class. Tile checks start with its slot.
#[derive(Clone, Copy)]
pub enum Overlap {
    Class(ClassId),
    Set(i32),
}

/// Read the placed class, occupant and set membership from the same world.
/// No set lookup is needed outside placement.
pub(super) fn inspect_unit(
    world: &crate::World,
    obj: Option<UnitHandle>,
    overlap: Option<Overlap>,
) -> (EeUnitsUuUnit, bool) {
    let unit = unit_record(world, obj);
    let allowed = overlap.is_some_and(|source| {
        let set = match source {
            Overlap::Class(slot) => crate::units::rec::ClassRef::Slot(slot).resolve(world).map_or_else(
                || EeUnitsUuClass::default().fields.overlap_unit_set,
                |class| class.fields.overlap_unit_set,
            ),
            Overlap::Set(set) => set,
        };
        crate::app::unit_sets::contains_in(world, set as u32 as usize, UuView(unit).class().unit_type())
    });
    (unit, allowed)
}

/// A unit class as the utilities read it: its owned record snapshot and its two virtuals' answers.
#[derive(Clone, Copy, Debug, Default)]
pub struct EeUnitsUuClass {
    pub obj: Option<UnitClassHandle>,
    pub fields: EeUnitsUnitClassFields,
    pub land_building: u8,
    pub flies_over: u8,
}

/// A unit class record's members.
#[derive(Clone, Copy, Debug)]
pub struct UuClassView(pub EeUnitsUnitClassFields, pub Option<UnitClassHandle>);

macro_rules! class_field {
    ($name:ident, $field:ident, $ty:ty) => {
        pub fn $name(&self) -> $ty {
            self.fields().$field as $ty
        }
    };
}
macro_rules! class_flag {
    ($name:ident, $field:ident) => {
        pub fn $name(&self) -> bool {
            self.fields().$field
        }
    };
}

impl UuClassView {
    fn fields(&self) -> &EeUnitsUnitClassFields {
        &self.0
    }
    pub fn domains(&self) -> Domains {
        self.0.domains
    }
    pub fn family(&self) -> FamilyId {
        self.0.family
    }
    class_field!(unit_type, unit_type, ClassId);
    class_field!(category, category, EEUnitCategory);
    class_field!(tile_size, tile_size, i32);
    class_field!(inner, inner_collision_sphere, f32);
    class_field!(outer, outer_collision_sphere, f32);
    class_field!(max_velocity, max_velocity, f32);
    class_field!(overlap_unit_set, overlap_unit_set, i32);
    class_field!(cruise_altitude, cruise_altitude, f32);
    class_field!(is_complex, is_complex, i32);
    class_field!(air_traffic_type, air_traffic_type, i32);
    class_field!(garrison_capacity, garrison_capacity, i32);
    class_field!(garrison_bonus, garrison_bonus, f32);
    class_flag!(is_wall, is_wall);
    class_flag!(is_tower, is_tower);
    class_flag!(is_tree, is_tree);
    class_flag!(is_decoration, is_decoration);
    class_flag!(blocks_tile, blocks_tile);
    class_flag!(is_collidable, is_collidable);
    class_flag!(can_fly, can_fly);
    class_flag!(builds_on_elevation, builds_on_elevation);
    class_flag!(pitches_with_terrain, pitches_with_terrain);
    class_flag!(rolls_with_terrain, rolls_with_terrain);
    /// `terrain_types[terrain]` (the C++ indexes its 17 bools unchecked; another index is false here)
    pub fn terrain(&self, terrain: TerrainType) -> bool {
        self.fields().terrain_types.get(terrain.index()).copied().unwrap_or(false)
    }
}

/// A unit's plain members, read in place.
#[derive(Clone, Copy, Debug)]
pub struct UuView(pub EeUnitsUuUnit);

impl UuView {
    pub fn obj(&self) -> Option<UnitHandle> {
        self.0.obj
    }
    pub fn class(&self) -> UuClassView {
        UuClassView(self.0.class_fields.unwrap_or_default(), self.0.class_obj)
    }
    fn rts(&self) -> &EeUnitsRtsUnitFields {
        &self.0.rts
    }
    pub fn id(&self) -> u32 {
        self.rts().unit_id as u32
    }
    pub fn tile_x(&self) -> i32 {
        self.rts().tile_or_far()[0]
    }
    pub fn tile_y(&self) -> i32 {
        self.rts().tile_or_far()[1]
    }
    pub fn is_valid(&self) -> bool {
        self.rts().is_valid
    }
    fn unit_fields(&self) -> &EeUnitsUnitFields {
        &self.0.unit
    }
    pub fn hit_points(&self) -> i32 {
        self.unit_fields().hit_points as i32
    }
    pub fn resource_type(&self) -> ResourceType {
        self.unit_fields().resource_type
    }
    pub fn resource_amount(&self) -> i32 {
        self.unit_fields().resource_amount as i32
    }
    pub fn has_complex(&self) -> bool {
        self.0.cx.is_some()
    }
    /// the complex unit's fields (the caller checked `has_complex`)
    fn cx(&self) -> UuComplexFields {
        self.0.cx.unwrap_or_default()
    }
    pub fn garrison_count(&self) -> i32 {
        if self.has_complex() {
            self.cx().garrison_count
        } else {
            0
        }
    }
    pub fn animation(&self) -> u32 {
        self.cx().animation
    }
    pub fn water_state(&self) -> i32 {
        self.cx().water_state
    }
    pub fn physics_action(&self) -> u32 {
        self.cx().physics_action
    }
    pub fn launch_yaw(&self) -> f32 {
        self.cx().launch_yaw
    }
    pub fn num_builders(&self) -> i32 {
        self.cx().num_builders
    }
    pub fn is_built(&self) -> bool {
        self.cx().is_built
    }
    pub fn on_map(&self) -> bool {
        self.0.on_map != 0
    }
    pub fn land_building(&self) -> bool {
        self.0.land_building != 0
    }
}

/// Identity and extent of the same published RTS map (both zero before publication).
#[derive(Clone, Copy, Default)]
pub struct PublishedMap {
    pub handle: Option<MapHandle>,
    pub size: i32,
}

/// A class's record (`ee_units_uu_host_class` was).
pub(super) fn class_record(c: &ClassView<'_>) -> EeUnitsUuClass {
    let (land_building, flies_over) = class_flags(c);
    EeUnitsUuClass { obj: Some(c.handle()), fields: c.unit_class().fields, land_building, flies_over }
}

/// Immutable placement data, including terrain and movement masks. Callbacks
/// that change the world stay outside the walk.
pub trait PlacementReader {
    fn obstruction_line(&mut self, capture: &super::uu_line::CombatCapture, from: Tile, to: Tile) -> Vec<Tile> {
        super::uu_line::tile_line_recorded(crate::app::capture_record::Record::commit, capture, from, to, false, true)
            .into_iter()
            .map(|(x, y)| [x, y])
            .collect()
    }
    fn moves_on(&mut self, actor: super::unit_queries::UnitQueries, terrain: TerrainType) -> bool;
    fn terrain_allows(&mut self, at: Tile, tile: TileHandle, actor: super::unit_queries::UnitQueries) -> bool;
    fn water_flag(&mut self, at: Tile) -> i32;
    fn naval_obstacle(&mut self, at: Tile) -> bool;
    fn airport_facing(&mut self, at: Tile) -> i32;
    fn sees_tile(&mut self, tile: TileHandle, player: Option<PlayerHandle>) -> bool;
    fn ground_at(&mut self, x: f32, y: f32) -> f32;

    fn wall_corners(&mut self, map: Option<MapHandle>, at: Tile) -> i32;
    fn mesh_elevation(&mut self, map: Option<MapHandle>, at: Tile) -> f32;
    fn hostile(&mut self, player: Option<PlayerHandle>, other_id: i32) -> bool;
    fn human(&mut self, player: Option<PlayerHandle>) -> bool;
    fn height(&mut self, tile: Option<TileHandle>) -> f32;
    /// `None` without a goal, `Some(None)` for one that is gone
    fn goal(&mut self, unit: Option<UnitHandle>) -> Option<Option<EEUnitGoalKind>>;
    fn range(&mut self, unit: Option<UnitHandle>) -> f32;
    fn placement_visible(&mut self, tile: TileHandle, player: Option<PlayerHandle>) -> bool;
    fn linked_part(&mut self, complex: Option<UnitHandle>, next: bool) -> Option<UnitHandle>;
    fn excluded_part(&mut self, piece: Option<UnitHandle>) -> bool;
    fn path_area(&mut self, tile: Tile) -> u16;
    fn passable(&mut self, obj: Option<UnitHandle>, by: Option<UnitHandle>) -> bool;
    fn capture(&self) -> crate::units::uu_line::CombatCapture;
    fn class_record_for(&mut self, handle: Option<UnitClassHandle>) -> EeUnitsUuClass;
    fn map_handle(&mut self) -> Option<MapHandle>;
    fn tile_handle(&mut self, map: Option<MapHandle>, at: Tile) -> Option<TileHandle>;
    fn class_at(&mut self, unit_type: ClassId) -> Option<EeUnitsUuClass>;
    /// Every place of the tile's list, in its order: `None` for a unit that is gone.
    fn occupants(&mut self, map: Option<MapHandle>, at: Tile) -> Vec<Option<UnitHandle>>;
    /// Editor placement keeps the original tile even if a callback switches the active map.
    fn tile_occupants(&mut self, tile: TileHandle) -> Vec<Option<UnitHandle>>;
    fn placed(&mut self, obj: Option<UnitHandle>, overlap: Option<Overlap>) -> (EeUnitsUuUnit, bool);
    fn reservation(&mut self, group: GroupId, point: [f32; 3]) -> bool;
    fn gate_points(&mut self, gate: Option<UnitHandle>) -> [[f32; 3]; 2];
    fn transform(&mut self, complex: Option<UnitHandle>) -> GeTransformation;
    fn record(&mut self, obj: Option<UnitHandle>) -> UuView {
        UuView(self.placed(obj, None).0)
    }
    fn id(&mut self, obj: Option<UnitHandle>) -> u32 {
        self.record(obj).id()
    }
}

impl PlacementReader for super::uu_cases::View<'_> {
    fn terrain_allows(&mut self, [x, y]: Tile, tile: TileHandle, actor: super::unit_queries::UnitQueries) -> bool {
        if self.0.map().is_some_and(|m| crate::terrain::ground::is_edge_tile(&m.rts, x, y)) {
            return false;
        }
        let terrain =
            super::rec::TileSource::Handle(Some(tile)).in_world(self.0).map_or(TerrainType::LAND, |t| t.terrain_type());
        self.moves_on(actor, terrain)
    }
    fn moves_on(&mut self, actor: super::unit_queries::UnitQueries, terrain: TerrainType) -> bool {
        let target = actor.resolve(self.0);
        target
            .dispatch()
            .is_some_and(|d| super::cls_answers::can_move_on_terrain(&d.class.fields, target.stats(), terrain))
    }
    fn water_flag(&mut self, [x, y]: Tile) -> i32 {
        crate::astar::world_view::astar_tile_flag(self.0, x, y)
    }
    fn naval_obstacle(&mut self, at: Tile) -> bool {
        let map = super::rec::MapSource::Order.select(self.0).expect("naval path requires a region table");
        let regions = map.unit_regions_ref().expect("published unit regions");
        super::uu_place::naval_occupied(at, regions.size(), |rx, ry| {
            regions.region(rx as u32, ry as u32).map_or(-1, |v| v.len() as i32)
        })
    }
    fn airport_facing(&mut self, [x, y]: Tile) -> i32 {
        #[cfg(not(test))]
        {
            super::ucn_noted::facing_quarter_in(self.0, x, y)
        }
        #[cfg(test)]
        {
            super::cls_building::facing_quarter(self.0, x, y)
        }
    }
    fn sees_tile(&mut self, tile: TileHandle, player: Option<PlayerHandle>) -> bool {
        use super::player::PlayerQuery;
        super::tile_sight::VisibleTile(Some(tile)).query_in(self.0, player)
    }
    fn ground_at(&mut self, x: f32, y: f32) -> f32 {
        super::rec::MapSource::Order.select(self.0).expect("terrain map").terrain.mesh_z(x, y)
    }
    fn wall_corners(&mut self, map: Option<MapHandle>, [x, y]: Tile) -> i32 {
        super::rec::MapSource::Installed(map).select(self.0).map_or(0, |m| m.raised_corners(x as u32, y as u32))
    }
    fn mesh_elevation(&mut self, map: Option<MapHandle>, [x, y]: Tile) -> f32 {
        use super::rec::MapSource;
        let source = MapSource::order_terrain(map);
        source.select(self.0).expect("terrain map").terrain.z(x as u32, y as u32)
    }
    fn hostile(&mut self, player: Option<PlayerHandle>, other_id: i32) -> bool {
        crate::world::PlayerView::from_world_handle(self.0, player).is_some_and(|p| p.enemy(other_id as usize) != 0)
    }
    fn human(&mut self, player: Option<PlayerHandle>) -> bool {
        super::player_kind::kind_of(self.0, player) == super::player_kind::EeUnitsPlayerKindTag::Human
    }
    fn height(&mut self, tile: Option<TileHandle>) -> f32 {
        super::rec::TileSource::Handle(tile)
            .in_world(self.0)
            .map_or(0., |t| crate::world::TileView::from_tile(t).height())
    }
    fn goal(&mut self, unit: Option<UnitHandle>) -> Option<Option<EEUnitGoalKind>> {
        UnitView::from_world_handle(self.0, unit).and_then(|u| u.goal_in(self.0)).map(|g| g.0)
    }
    fn range(&mut self, unit: Option<UnitHandle>) -> f32 {
        super::unit_queries::UnitQueries { unit, class: None }.resolve(self.0).stats().map_or(0.0, |s| s.range)
    }
    fn placement_visible(&mut self, tile: TileHandle, player: Option<PlayerHandle>) -> bool {
        !crate::world::PlayerView::from_world_handle(self.0, player).is_some_and(|p| p.save_vis_map())
            || self.sees_tile(tile, player)
    }
    fn linked_part(&mut self, complex: Option<UnitHandle>, next: bool) -> Option<UnitHandle> {
        let u = super::rec::unit_in(self.0, complex)?;
        self.0.units().key_of_opt(if next { u.complex.next_part } else { u.complex.previous_part })
    }
    fn excluded_part(&mut self, _piece: Option<UnitHandle>) -> bool {
        false
    }
    fn path_area(&mut self, [x, y]: Tile) -> u16 {
        let Some(manager) = super::rec::order_terrain(self.0) else { return 0 };
        let area = manager.area_at_in(
            self.0,
            crate::astar::cm_queries::CmArea::PathArea,
            crate::astar::continent_grid::TilePoint { x, y },
        );
        self.0.areas().path_area(area).map_or(0, |pa| pa.rec.id)
    }
    fn passable(&mut self, obj: Option<UnitHandle>, by: Option<UnitHandle>) -> bool {
        super::rec::unit_and_class_in(self.0, obj)
            .is_some_and(|(unit, class)| super::unit_calls::unit_is_passable_by(self.0, unit, class, by))
    }
    fn capture(&self) -> crate::units::uu_line::CombatCapture {
        crate::units::uu_line::CombatCapture::new(&self.0.shared.recording)
    }
    fn class_record_for(&mut self, handle: Option<UnitClassHandle>) -> EeUnitsUuClass {
        super::rec::ClassRef::Handle(handle)
            .resolve(self.0)
            .map(|c| class_record(&ClassView::from_class(c)))
            .unwrap_or_default()
    }
    fn map_handle(&mut self) -> Option<MapHandle> {
        crate::units::rec::MapSource::Order.select(self.0).and_then(|map| map.key())
    }
    fn tile_handle(&mut self, map: Option<MapHandle>, [x, y]: Tile) -> Option<TileHandle> {
        crate::units::rec::MapSource::Active(map).select(self.0).and_then(|m| m.tile(x.into(), y.into())?.key())
    }
    fn class_at(&mut self, unit_type: ClassId) -> Option<EeUnitsUuClass> {
        let class = self.0.class(unit_type)?;
        Some(class_record(&ClassView::from_class(class)))
    }
    fn tile_occupants(&mut self, tile: TileHandle) -> Vec<Option<UnitHandle>> {
        super::rec::TileSource::Handle(Some(tile)).unit_handles_in(self.0).unwrap_or_default()
    }
    fn occupants(&mut self, map: Option<MapHandle>, [x, y]: Tile) -> Vec<Option<UnitHandle>> {
        // A published map can differ from the active editor map. Match
        // the original GetTile handle check before walking the tile.
        let Some(tile) =
            crate::units::rec::MapSource::Active(map).select(self.0).and_then(|m| m.tile(x.into(), y.into()))
        else {
            return Vec::new();
        };
        crate::world::TileView::from_tile(tile).units_in(self.0).map(|u| u.map(|u| u.key())).collect()
    }
    fn placed(&mut self, obj: Option<UnitHandle>, overlap: Option<Overlap>) -> (EeUnitsUuUnit, bool) {
        inspect_unit(self.0, obj, overlap)
    }
    fn id(&mut self, obj: Option<UnitHandle>) -> u32 {
        UnitView::from_world_handle(self.0, obj)
            .map_or_else(|| UuView(EeUnitsUuUnit::default()).id(), |u| u.rts_fields().unit_id as u32)
    }
    fn reservation(&mut self, group: GroupId, point: [f32; 3]) -> bool {
        let group = self.0.groups().get(group).expect("live group handle");
        crate::units::ag::is_reserved(self.0, group, point)
    }
    fn gate_points(&mut self, gate: Option<UnitHandle>) -> [[f32; 3]; 2] {
        super::uu_world_ops::Records::gate_positions(self, gate)
    }
    fn transform(&mut self, complex: Option<UnitHandle>) -> GeTransformation {
        GeTransformation {
            m: UnitView::from_world_handle(self.0, complex).map(|u| u.transform_in(self.0)).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
impl<H: UuHost> PlacementReader for H {
    fn obstruction_line(&mut self, capture: &super::uu_line::CombatCapture, from: Tile, to: Tile) -> Vec<Tile> {
        self.tile_line(capture, from, to, false, true)
    }
    fn terrain_allows(&mut self, [x, y]: Tile, tile: TileHandle, actor: super::unit_queries::UnitQueries) -> bool {
        let sim_world = &mut crate::World::new();
        if self.is_edge_tile(x, y, sim_world) {
            return false;
        }
        let terrain = self.tile_terrain(tile);
        self.moves_on(actor, terrain)
    }
    fn moves_on(&mut self, actor: super::unit_queries::UnitQueries, terrain: TerrainType) -> bool {
        self.can_move_on_terrain(actor.class, actor.unit, terrain)
    }
    fn water_flag(&mut self, [x, y]: Tile) -> i32 {
        self.continent_tile_flag(x, y)
    }
    fn naval_obstacle(&mut self, [x, y]: Tile) -> bool {
        self.naval_occupied(x, y)
    }
    fn airport_facing(&mut self, [x, y]: Tile) -> i32 {
        self.facing_quarter(x, y)
    }
    fn sees_tile(&mut self, tile: TileHandle, player: Option<PlayerHandle>) -> bool {
        self.tile_visible_to(tile, player)
    }
    fn ground_at(&mut self, x: f32, y: f32) -> f32 {
        self.mesh_ground(x, y)
    }

    fn passable(&mut self, obj: Option<UnitHandle>, by: Option<UnitHandle>) -> bool {
        self.passable_by(obj, by)
    }
    fn wall_corners(&mut self, map: Option<MapHandle>, [x, y]: Tile) -> i32 {
        self.raised_corners(map, x, y)
    }
    fn mesh_elevation(&mut self, map: Option<MapHandle>, [x, y]: Tile) -> f32 {
        self.mesh_z(map, x, y)
    }
    fn hostile(&mut self, player: Option<PlayerHandle>, other_id: i32) -> bool {
        let sim_world = &mut crate::World::new();
        self.enemy(player, other_id, sim_world)
    }
    fn human(&mut self, player: Option<PlayerHandle>) -> bool {
        let sim_world = &mut crate::World::new();
        self.is_human(player, sim_world)
    }
    fn height(&mut self, tile: Option<TileHandle>) -> f32 {
        tile.map_or(0., |tile| self.tile_height(tile))
    }
    fn goal(&mut self, unit: Option<UnitHandle>) -> Option<Option<EEUnitGoalKind>> {
        let sim_world = &mut crate::World::new();
        self.goal_kind(unit, sim_world)
    }
    fn range(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.stats_range(unit)
    }
    fn placement_visible(&mut self, tile: TileHandle, player: Option<PlayerHandle>) -> bool {
        !self.saves_visibility(player) || self.tile_visible_to(tile, player)
    }
    fn linked_part(&mut self, complex: Option<UnitHandle>, next: bool) -> Option<UnitHandle> {
        self.part(complex, next)
    }
    fn excluded_part(&mut self, piece: Option<UnitHandle>) -> bool {
        self.part_left_out(piece)
    }
    fn path_area(&mut self, [x, y]: Tile) -> u16 {
        self.path_area_id(x, y)
    }
    fn capture(&self) -> crate::units::uu_line::CombatCapture {
        Default::default()
    }
    fn class_record_for(&mut self, handle: Option<UnitClassHandle>) -> EeUnitsUuClass {
        self.class(handle)
    }
    fn map_handle(&mut self) -> Option<MapHandle> {
        let sim_world = &mut crate::World::new();
        self.map(sim_world)
    }
    fn tile_handle(&mut self, map: Option<MapHandle>, [x, y]: Tile) -> Option<TileHandle> {
        let sim_world = &mut crate::World::new();
        self.map_tile(map, x, y, sim_world)
    }
    fn class_at(&mut self, unit_type: ClassId) -> Option<EeUnitsUuClass> {
        let sim_world = &mut crate::World::new();
        Some(self.class_of_type(unit_type, sim_world))
    }
    fn tile_occupants(&mut self, tile: TileHandle) -> Vec<Option<UnitHandle>> {
        self.tile_units(tile)
    }
    fn occupants(&mut self, map: Option<MapHandle>, [x, y]: Tile) -> Vec<Option<UnitHandle>> {
        let sim_world = &mut crate::World::new();
        self.map_tile(map, x, y, sim_world).map_or_else(Vec::new, |tile| self.tile_units(tile))
    }
    fn placed(&mut self, obj: Option<UnitHandle>, overlap: Option<Overlap>) -> (EeUnitsUuUnit, bool) {
        let sim_world = &mut crate::World::new();
        self.inspect_unit(obj, overlap, sim_world)
    }
    fn reservation(&mut self, group: GroupId, point: [f32; 3]) -> bool {
        let sim_world = &mut crate::World::new();
        self.reserved(group, point, sim_world)
    }
    fn gate_points(&mut self, gate: Option<UnitHandle>) -> [[f32; 3]; 2] {
        self.gate_ends(gate)
    }
    fn transform(&mut self, complex: Option<UnitHandle>) -> GeTransformation {
        let sim_world = &mut crate::World::new();
        self.location(complex, sim_world)
    }
}

/// Allow callers including the dynamically dispatched goal hosts to return
/// an owned result from one synchronous placement walk.
pub(super) trait PlacementRead: UuHost {
    fn read_placement<R>(
        &mut self,
        mut read: impl FnMut(&mut dyn PlacementReader) -> R,
        sim_world: &crate::World,
    ) -> R {
        let mut result = None;
        self.visit_placement(&mut |view| result = Some(read(view)), sim_world);
        result.expect("the placement reader runs synchronously")
    }
}
impl<H: UuHost + ?Sized> PlacementRead for H {}

/// The pure part of a tile search. A blocked line may call back into the
/// game, so the candidate scan stops before testing that line.
pub trait SearchTerrain: PlacementReader {
    fn continent_of(&mut self, tile: Tile, kind: PathRegion) -> u16;
    /// `gWorld.mMap->GetGroundPoint(point, out)`, `GetTerrainPitch` / `GetTerrainRoll(transformation)`
    fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3];
    fn terrain_tilt(&mut self, m: &GeTransformation, roll: bool) -> f32;

    fn passable_flags(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> i32;
    fn build_continent(&mut self, at: Tile) -> u16;
    fn build_region(&mut self, id: u16) -> Option<AreaHandle>;
    fn selected_region(
        &mut self,
        player: Option<PlayerHandle>,
    ) -> Option<(AreaHandle, Option<crate::astar::kinds::ContinentCategory>)>;
    fn citizen_flags(&mut self, player: Option<PlayerHandle>) -> i32;
    fn surface(&mut self, tile: TileHandle) -> TerrainType;
    fn flat_site(&mut self, at: Tile) -> bool;
    fn surrounding_tiles(&mut self, target: Option<UnitHandle>, virtual_call: bool) -> Vec<Tile>;
    fn container_continent(&mut self, container: Option<UnitHandle>, unit: Option<UnitHandle>) -> Option<AreaHandle>;
    fn linked(&mut self, a: Option<AreaHandle>, b: Option<AreaHandle>) -> bool;
    fn tile_continent(&mut self, at: Tile) -> Option<AreaHandle>;
    fn connected_for(&mut self, unit: Option<UnitHandle>, pair: [Option<AreaHandle>; 2]) -> bool;
    fn connected(&mut self, pair: [Option<AreaHandle>; 2], flags: i32) -> bool;
    /// where a unit dropped onto the target stands: a dead complex unit's model top point (scaled, in its frame),
    /// else `GetPosition`
    fn drop_point(&mut self, target: Option<UnitHandle>) -> [f32; 3];
    /// The unit's tile, and whether it stands on the map there.
    fn unit_tile(&mut self, obj: Option<UnitHandle>) -> (bool, Tile) {
        let unit = self.record(obj);
        (unit.on_map(), [unit.tile_x(), unit.tile_y()])
    }
    fn unit_point(&mut self, obj: Option<UnitHandle>) -> [f32; 3];
    fn crosses_trees(&mut self, actor: super::unit_queries::UnitQueries) -> bool;
}

pub trait SearchHost: UuHost {
    fn search_terrain<R>(&mut self, read: impl FnOnce(&mut dyn SearchTerrain) -> R) -> R;
    fn position(&mut self, obj: Option<UnitHandle>) -> [f32; 3];
    fn line_blocked(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, sim_world: &crate::World) -> bool;
}

/// Wall and goal actions can change a model. Terrain searches cannot.
pub trait UnitEdits: UuHost {
    fn set_animation(&mut self, complex: Option<UnitHandle>, animation: i32, sim_world: &mut crate::World);
    fn set_transformation(
        &mut self,
        complex: Option<UnitHandle>,
        m: &GeTransformation,
        sim_world: &mut crate::World,
    ) -> [[f32; 4]; 4];
    fn center_offset(
        &mut self,
        complex: Option<UnitHandle>,
        x: f32,
        y: f32,
        sim_world: &mut crate::World,
    ) -> (f32, f32);
}

/// The world the utilities ask (the C++ in the game: `ee_units_uu_host_*`, EEFOFindNewTargetNearOldTarget.cpp).
pub trait UuHost {
    fn visit_placement(&mut self, read: &mut dyn FnMut(&mut dyn PlacementReader), sim_world: &crate::World);
    /// `gWorld.map`
    fn map(&mut self, sim_world: &crate::World) -> Option<MapHandle> {
        self.published_map(sim_world).handle
    }
    fn published_map(&mut self, sim_world: &crate::World) -> PublishedMap;
    /// `RTSMap::GetTile(x, y)` of `map` (its `unsigned long` bounds test; none off the map)
    fn map_tile(&mut self, map: Option<MapHandle>, x: i32, y: i32, sim_world: &crate::World) -> Option<TileHandle>;
    /// the tile's `terrain_type`, `GetHeight()`
    #[cfg(test)]
    fn tile_terrain(&mut self, tile: TileHandle) -> TerrainType;
    #[cfg(test)]
    fn tile_height(&mut self, tile: TileHandle) -> f32;
    /// the tile's unit list in node order (`units`, `next`): each node's unit
    #[cfg(test)]
    fn tile_units(&mut self, tile: TileHandle) -> Vec<Option<UnitHandle>>;
    /// `RTSMap::IsEdgeTile(x, y)`
    fn is_edge_tile(&mut self, x: i32, y: i32, sim_world: &crate::World) -> bool;
    /// `map->GetNumRaisedCorners(x, y)`, `map->mTerrainMesh.GetZ(x, y)`, `GetMeshZ(x, y)`
    #[cfg(test)]
    fn raised_corners(&mut self, map: Option<MapHandle>, x: i32, y: i32) -> i32;
    #[cfg(test)]
    fn mesh_z(&mut self, map: Option<MapHandle>, x: i32, y: i32) -> f32;
    #[cfg(test)]
    fn mesh_ground(&mut self, x: f32, y: f32) -> f32;
    /// a unit's records and pointer members (`obj` an `EEUnit*`)
    fn unit(&mut self, obj: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsUuUnit {
        self.inspect_unit(obj, None, sim_world).0
    }
    fn inspect_unit(
        &mut self,
        obj: Option<UnitHandle>,
        overlap: Option<Overlap>,
        sim_world: &crate::World,
    ) -> (EeUnitsUuUnit, bool) {
        self.read_placement(|r| r.placed(obj, overlap), sim_world)
    }
    /// `gUnitClassTable[unit_type]`'s record
    fn class_of_type(&mut self, unit_type: ClassId, sim_world: &crate::World) -> EeUnitsUuClass {
        self.read_placement(|reader| reader.class_at(unit_type).unwrap_or_default(), sim_world)
    }
    /// a class object's record
    #[cfg(test)]
    fn class(&mut self, class: Option<UnitClassHandle>) -> EeUnitsUuClass;
    /// `obj->IsPassableBy(by)` (virtual; `by` an `EEComplexUnit*` or 0)
    #[cfg(test)]
    fn passable_by(&mut self, obj: Option<UnitHandle>, by: Option<UnitHandle>) -> bool;
    /// `class->CanMoveOnTerrain(unit, terrain)`
    #[cfg(test)]
    fn can_move_on_terrain(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        terrain: TerrainType,
    ) -> bool;
    #[cfg(test)]
    fn continent_tile_flag(&mut self, x: i32, y: i32) -> i32;
    /// `EEGetTileLine(x1, y1, x2, y2, &out, ends, thin)` (the C++ leaf with its CBTL record)
    fn tile_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        ends: bool,
        thin: bool,
    ) -> Vec<Tile>;
    /// `group->IsReserved(point)`
    fn reserved(&mut self, group: GroupId, point: [f32; 3], sim_world: &crate::World) -> bool {
        self.read_placement(|r| r.reservation(group, point), sim_world)
    }
    /// the player's `enemies[id] != 0`, `IsHuman()`
    fn enemy(&mut self, player: Option<PlayerHandle>, other_id: i32, sim_world: &crate::World) -> bool {
        self.read_placement(|reader| reader.hostile(player, other_id), sim_world)
    }
    fn is_human(&mut self, player: Option<PlayerHandle>, sim_world: &crate::World) -> bool {
        self.read_placement(|reader| reader.human(player), sim_world)
    }
    /// a complex unit's `previous_part` (`next` false) or `next_part`
    #[cfg(test)]
    fn part(&mut self, complex: Option<UnitHandle>, next: bool) -> Option<UnitHandle>;
    /// `EEGetFacingQuarter(x, y)`
    #[cfg(test)]
    fn facing_quarter(&mut self, x: i32, y: i32) -> i32;
    /// A complex unit's `mPhysicalModel.GetLocation()`.
    fn location(&mut self, complex: Option<UnitHandle>, sim_world: &crate::World) -> GeTransformation {
        self.read_placement(|reader| reader.transform(complex), sim_world)
    }
    /// `gWorld.mMap->IsTileFlat(x, y)`; `tile->IsVisibleTo(player)`
    #[cfg(test)]
    fn is_tile_flat(&mut self, x: i32, y: i32) -> bool;
    #[cfg(test)]
    fn tile_visible_to(&mut self, tile: TileHandle, player: Option<PlayerHandle>) -> bool;
    #[cfg(test)]
    fn saves_visibility(&mut self, player: Option<PlayerHandle>) -> bool;
    /// The center and four corners of the ship's clearance square.
    #[cfg(test)]
    fn naval_occupied(&mut self, x: i32, y: i32) -> bool;
    /// a complex unit's goal's kind (`None`: no goal; `Some(None)`: one that is gone), `mStats->GetRange()`
    fn goal_kind(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<Option<EEUnitGoalKind>> {
        self.read_placement(|reader| reader.goal(unit), sim_world)
    }
    #[cfg(test)]
    fn stats_range(&mut self, unit: Option<UnitHandle>) -> f32;
    /// `piece->mUnitClass->IsPartLeftOut(piece)`
    #[cfg(test)]
    fn part_left_out(&mut self, piece: Option<UnitHandle>) -> bool;
    /// `gContinentManager.GetPathAreaAt(U2DPoint(x, y))`'s id (0: none)
    #[cfg(test)]
    fn path_area_id(&mut self, x: i32, y: i32) -> u16;
    /// a gate's two ends: the positions of its outermost carrier's last linked carrier and last linked piece
    #[cfg(test)]
    fn gate_ends(&mut self, gate: Option<UnitHandle>) -> [[f32; 3]; 2];
}

// ---- the units on tiles ----

/// `EEGetUnitsOn` (0x24c433): appends the units of the tiles' lists (in tile order, node order); their number.
pub fn units_on<H: UuHost + ?Sized>(
    h: &mut H,
    tiles: &[Tile],
    out: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) -> i32 {
    h.read_placement(|reader| units_on_in(reader, tiles, out), sim_world)
}

pub(super) fn units_on_in(reader: &mut dyn PlacementReader, tiles: &[Tile], out: &mut Vec<UnitHandle>) -> i32 {
    let map = reader.map_handle();
    let mut count = 0;
    if map.is_some() {
        for &[x, y] in tiles {
            for u in reader.occupants(map, [x, y]).into_iter().flatten() {
                out.push(u);
                count += 1;
            }
        }
    }
    count
}

/// `EEGetUnitsOnTiles` (0x24b7e9): appends the units of the tiles' lists, the tiles from the last; when a unit
/// bigger than a tile was among them, the whole list sorted by descending id and its repeats dropped. Its length.
pub(super) fn units_on_tiles_in(reader: &mut dyn PlacementReader, tiles: &[Tile], out: &mut Vec<UnitHandle>) -> i32 {
    let map = reader.map_handle();
    if map.is_some() {
        let mut large = false;
        for &[x, y] in tiles.iter().rev() {
            for u in reader.occupants(map, [x, y]).into_iter().flatten() {
                if large || reader.record(Some(u)).class().tile_size() > 1 {
                    large = true;
                }
                out.push(u);
            }
        }
        if large {
            sort_unique_by_id_descending(reader, out);
        }
    }
    out.len() as i32
}

/// `EESortUnique(units, EEUUUnitIDGreater, EEUUUnitIDSame)`: by descending id, one unit per id (equal ids are one
/// unit, so the sort's order of ties does not show).
pub(super) fn sort_unique_by_id_descending(reader: &mut dyn PlacementReader, units: &mut Vec<UnitHandle>) {
    let mut keyed: Vec<(u32, UnitHandle)> = units.iter().map(|&u| (reader.id(Some(u)), u)).collect();
    crate::units::msvc_sort::sort_by(&mut keyed, |a, b| a.0 > b.0);
    keyed.dedup_by(|b, a| a.0 == b.0);
    *units = keyed.into_iter().map(|(_, u)| u).collect();
}

/// The tile-list walks of `EEGetUnitsOfTypeOnTiles` (0x24c54a; `player` given) and `EEGetWallUnitsOfTypeOnTiles`
/// (0x24c627): appends the units of a type (and player); their number.
pub fn units_of_type_on_tiles<H: UuHost + ?Sized>(
    h: &mut H,
    tiles: &[Tile],
    player: Option<Option<PlayerHandle>>,
    unit_type: ClassId,
    out: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) -> i32 {
    h.read_placement(|reader| units_of_type_on_tiles_in(reader, tiles, player, unit_type, out), sim_world)
}

pub(super) fn units_of_type_on_tiles_in(
    reader: &mut dyn PlacementReader,
    tiles: &[Tile],
    player: Option<Option<PlayerHandle>>,
    unit_type: ClassId,
    out: &mut Vec<UnitHandle>,
) -> i32 {
    let map = reader.map_handle();
    let mut count = 0;
    if map.is_some() {
        for &[x, y] in tiles {
            for u in reader.occupants(map, [x, y]).into_iter().flatten() {
                let unit = reader.record(Some(u));
                if unit.class().unit_type() == unit_type && player.is_none_or(|p| unit.0.player == p) {
                    out.push(u);
                    count += 1;
                }
            }
        }
    }
    count
}

/// `EEGetTileUnitOfType` (0x24c312; `player` none) and `EEGetWallAt` (0x24c4be): the tile's first unit of the type
/// (and player) that is alive or a tree, else 0.
pub fn tile_unit_of_type<H: UuHost + ?Sized>(
    h: &mut H,
    at: Tile,
    unit_type: ClassId,
    player: Option<Option<PlayerHandle>>,
    sim_world: &crate::World,
) -> Option<UnitHandle> {
    h.read_placement(|reader| tile_unit_of_type_in(reader, at, unit_type, player), sim_world)
}

pub(super) fn tile_unit_of_type_in(
    reader: &mut dyn PlacementReader,
    at: Tile,
    unit_type: ClassId,
    player: Option<Option<PlayerHandle>>,
) -> Option<UnitHandle> {
    let map = reader.map_handle();
    map?;
    for u in reader.occupants(map, at).into_iter().flatten() {
        let unit = reader.record(Some(u));
        let cls = unit.class();
        if (unit.hit_points() <= 0 && !cls.is_tree())
            || player.is_some_and(|p| unit.0.player != p)
            || cls.unit_type() != unit_type
        {
            continue;
        }
        return Some(u);
    }
    None
}

/// `EEGetPlayerUnitsOfType` (0x24c395): appends player `index`'s units of the type (its list's order); their number.
pub(super) fn player_units_of_type_in(
    reader: &mut dyn PlacementReader,
    units: impl Iterator<Item = UnitHandle>,
    unit_type: ClassId,
    out: &mut Vec<UnitHandle>,
) -> i32 {
    let mut count = 0;
    for u in units {
        if reader.record(Some(u)).class().unit_type() == unit_type {
            out.push(u);
            count += 1;
        }
    }
    count
}

/// `EEGetFootprintTiles` (0x24b5b3): a gate's pieces' tiles (appended, from the first piece), else (the list
/// cleared) the unit's square, an airport's four tiles long the way its quarter faces. The coordinates are the C++'s
/// `unsigned long`s.
pub fn footprint_tiles<H: UuHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    out: &mut Vec<Tile>,
    sim_world: &crate::World,
) {
    h.read_placement(
        |reader| {
            let unit = reader.record(obj);
            footprint_from(reader, unit, out);
        },
        sim_world,
    );
}

pub(super) fn footprint_from(reader: &mut dyn PlacementReader, unit: UuView, out: &mut Vec<Tile>) {
    let cls = unit.class();
    let y = unit.tile_y() as u32;
    let mut size = cls.tile_size() as u32;
    let x = unit.tile_x() as u32;
    if cls.category() == EEUnitCategory::kUnitCategoryGate {
        let mut piece = unit.0.complex;
        loop {
            let prev = reader.linked_part(piece, false);
            if prev.is_none() {
                break;
            }
            piece = prev;
        }
        loop {
            let p = reader.record(piece);
            out.push([p.tile_x(), p.tile_y()]);
            let next = reader.linked_part(piece, true);
            if next.is_none() {
                break;
            }
            piece = next;
        }
        return;
    }
    let mut height = size;
    let mut start_x = x;
    let mut start_y = y;
    if cls.unit_type() == known::unit::B_AIRPORT {
        match reader.airport_facing([x as i32, y as i32]) {
            0 => height = size.wrapping_mul(4),
            1 => start_y = y.wrapping_sub(size.wrapping_mul(3)),
            2 => size = size.wrapping_mul(4),
            _ => start_x = x.wrapping_sub(size.wrapping_mul(3)),
        }
    }
    out.clear();
    let mut tx = start_x;
    while tx < x.wrapping_add(size) {
        let mut ty = start_y;
        while ty < height.wrapping_add(y) {
            out.push([tx as i32, ty as i32]);
            ty = ty.wrapping_add(1);
        }
        tx = tx.wrapping_add(1);
    }
}

/// `EEJitterHeading` (0x24db3f): the angle turned by a random share of a full turn (no draw when the bounds meet).
pub(super) fn jitter(
    owner: &dyn crate::world::game_hooks::GameWorld,
    wait: crate::world::game_hooks::PendingDraw,
    angle: f32,
    min: f32,
    max: f32,
    sim_world: &mut crate::World,
) -> Option<f32> {
    let turn = if min == max { min } else { wait.finish(owner, sim_world)? * (max - min) + min };
    Some(jitter_heading(angle, turn))
}

/// `floor` of a coordinate (`UMFloor`), for the FFI's callers.
pub fn floor_tile(x: f32, y: f32) -> Tile {
    [floor(x), floor(y)]
}
