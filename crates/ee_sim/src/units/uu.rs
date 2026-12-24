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

use crate::astar::cm_query::PathRegion;
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{AreaHandle, FamilyId, GroupId, MapHandle, PlayerHandle, TileHandle, UnitClassHandle, UnitHandle};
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
use ee_data::unit_roles::Role;

/// The unit types, categories, families, movement bits and terrains the bodies test (the C++ enums' values).
pub mod k {
    pub const UU_TYPE_FARM: u32 = ee_data::known::unit::B_FARM as u32;
    pub const UU_TYPE_GRANARY: u32 = ee_data::known::unit::B_GRANARY as u32;
    pub const UU_TYPE_AIRPORT: u32 = ee_data::known::unit::B_AIRPORT as u32;
    pub const UU_TYPE_PATH_POINT: u32 = ee_data::known::unit::PATHPOINT as u32;
    pub const UU_TYPE_AIRPORT_RUNWAY: u32 = ee_data::known::unit::B_AIRPORT_RUNWAY as u32;
    pub const UU_TYPE_WAYPOINT: u32 = ee_data::known::unit::WAYPOINT as u32;
    pub const UU_TYPE_GRANARY_IMPROVED: u32 = ee_data::known::unit::B_GRANARY_IMPROVED as u32;
    pub const UU_TYPE_ROBOTIC_FARM: u32 = ee_data::known::unit::B_ROBOTIC_FARM as u32;
}
use k::*;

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
    Class(i32),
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
            Overlap::Class(slot) => {
                crate::units::rec::ClassRef::at(slot as usize).and_then(|id| id.resolve(world)).map_or_else(
                    || EeUnitsUuClass::default().fields.overlap_unit_set,
                    |class| class.fields.overlap_unit_set,
                )
            }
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
    class_field!(unit_type, unit_type, u32);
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
    fn class_at(&mut self, slot: usize) -> Option<EeUnitsUuClass>;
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
    fn class_at(&mut self, slot: usize) -> Option<EeUnitsUuClass> {
        let class = crate::units::rec::ClassRef::at(slot)?.resolve(self.0)?;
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
    fn class_at(&mut self, slot: usize) -> Option<EeUnitsUuClass> {
        let sim_world = &mut crate::World::new();
        Some(self.class_of_type(slot as i32, sim_world))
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
    fn class_of_type(&mut self, unit_type: i32, sim_world: &crate::World) -> EeUnitsUuClass {
        self.read_placement(|reader| reader.class_at(unit_type as usize).unwrap_or_default(), sim_world)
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

// ---- the rings ----

/// `EEIsCornerBlocked` (0x246edc): whether both tiles hold a wall piece (each list read until its first wall, or a
/// node without a unit).
pub fn is_corner_blocked<H: UuHost + ?Sized>(
    h: &mut H,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    sim_world: &crate::World,
) -> bool {
    h.read_placement(|reader| corner_blocked_in(reader, [x1, y1], [x2, y2]), sim_world)
}

pub(super) fn corner_blocked_in(reader: &mut dyn PlacementReader, first: Tile, second: Tile) -> bool {
    let map = reader.map_handle();
    if reader.tile_handle(map, first).is_none() || reader.tile_handle(map, second).is_none() {
        return false;
    }
    let mut wall = |at| {
        reader
            .occupants(map, at)
            .into_iter()
            .map_while(|unit| unit)
            .any(|unit| reader.record(Some(unit)).class().is_wall())
    };
    let a = wall(first);
    let b = wall(second);
    a && b
}

/// The four corners of the `EEGetBlockRing` / `EEGetRingCorners` families: each unless closed by two wall pieces
/// (`(char)corners` keeps them all).
fn ring_corner_tiles(
    reader: &mut dyn PlacementReader,
    corners: i32,
    [x, y]: Tile,
    [width, height]: Tile,
    out: &mut Vec<Tile>,
) {
    let all = corners as u8 != 0;
    let bottom = y.wrapping_add(height);
    let right = x.wrapping_add(width);
    if all || !corner_blocked_in(reader, [x - 1, y], [x, y - 1]) {
        out.push([x - 1, y - 1]);
    }
    if all || !corner_blocked_in(reader, [x - 1, bottom - 1], [x, height + 1]) {
        out.push([x - 1, bottom]);
    }
    if all || !corner_blocked_in(reader, [right, y], [right - 1, y - 1]) {
        out.push([right, y - 1]);
    }
    if all || !corner_blocked_in(reader, [right - 1, bottom], [right, bottom - 1]) {
        out.push([right, bottom]);
    }
}

/// `EEGetRingCorners` (0x247021) / `EEGetCornerTiles` (the square's).
pub fn ring_corners<H: UuHost + ?Sized>(
    h: &mut H,
    corners: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    sim_world: &crate::World,
) -> Vec<Tile> {
    h.read_placement(|r| ring_corners_in(r, corners, [x, y], [width, height]), sim_world)
}

pub(crate) fn ring_corners_in(reader: &mut dyn PlacementReader, corners: i32, at: Tile, size: Tile) -> Vec<Tile> {
    let mut out = Vec::new();
    ring_corner_tiles(reader, corners, at, size, &mut out);
    out
}

/// `EEGetBlockRing` (0x246a42): the sides of the rectangle (per row its left and right tile, per column its top and
/// bottom one), then its open corners; appended to `out` when `append`.
#[allow(clippy::too_many_arguments)]
pub fn block_ring<H: UuHost + ?Sized>(
    h: &mut H,
    corners: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    out: &mut Vec<Tile>,
    append: bool,
    sim_world: &crate::World,
) {
    h.read_placement(|r| block_ring_in(r, corners, [x, y], [width, height], out, append), sim_world);
}

pub(crate) fn block_ring_in(
    reader: &mut dyn PlacementReader,
    corners: i32,
    [x, y]: Tile,
    [width, height]: Tile,
    out: &mut Vec<Tile>,
    append: bool,
) {
    if !append {
        out.clear();
    }
    let bottom = height.wrapping_add(y);
    let mut ty = y;
    while ty < bottom {
        out.push([x - 1, ty]);
        out.push([width + x, ty]);
        ty += 1;
    }
    let right = width.wrapping_add(x);
    let mut tx = x;
    while tx < right {
        out.push([tx, y - 1]);
        out.push([tx, bottom]);
        tx += 1;
    }
    ring_corner_tiles(reader, corners, [x, y], [width, height], out);
}

/// `EERemoveEdgeTiles` (0x24ba75): drops the tiles off the map or on its edge.
pub fn remove_edge_tiles<H: UuHost + ?Sized>(h: &mut H, tiles: &mut Vec<Tile>, sim_world: &crate::World) {
    let map = h.map(sim_world);
    let mut i = 0;
    while i < tiles.len() {
        let [x, y] = tiles[i];
        if h.map_tile(map, x, y, sim_world).is_none() || h.is_edge_tile(x, y, sim_world) {
            tiles.remove(i);
        } else {
            i += 1;
        }
    }
}

/// The sides then the open corners of ring `ring` around the `size` square at (`x`, `y`).
fn ring_sides_and_corners(
    reader: &mut dyn PlacementReader,
    [x, y, size]: [i32; 3],
    ring: i32,
    corners: i32,
) -> Vec<Tile> {
    let side = size + ring * 2 - 2;
    let mut tiles = square_ring(x - ring + 1, y - ring + 1, side, side);
    ring_corner_tiles(reader, corners, [x - ring + 1, y - ring + 1], [side; 2], &mut tiles);
    tiles
}

/// `EEGetRingTiles` (0x24bb36): ring `ring` around the `size` square at (`x`, `y`) (a two- or one-tile square's in
/// the C++'s fixed orders, the one-tile square's with its centre first), off-map and edge tiles dropped; ring 0 is
/// the tile itself.
pub fn ring_tiles<H: UuHost + ?Sized>(
    h: &mut H,
    x: i32,
    y: i32,
    size: i32,
    ring: i32,
    corners: i32,
    sim_world: &crate::World,
) -> Vec<Tile> {
    let mut out = Vec::new();
    if ring > 0 {
        let mut tiles = h.read_placement(|r| ring_sides_and_corners(r, [x, y, size], ring, corners), sim_world);
        if tiles.len() == 12 {
            out.extend(RING_ORDER_12.iter().map(|&i| tiles[i]));
        } else if tiles.len() == 8 {
            tiles.push([x, y]);
            out.extend(RING_ORDER_9.iter().map(|&i| tiles[i]));
        } else {
            out = tiles;
        }
    } else {
        out.push([x, y]);
    }
    remove_edge_tiles(h, &mut out, sim_world);
    out
}

/// `EEGetSortedRingTiles` (0x241299): ring `range` around the square, sorted (MSVC's `std::sort`) by the squared
/// distance from the point's truncated tile; range 0 is the tile itself.
#[allow(clippy::too_many_arguments)]
pub fn sorted_ring_tiles<H: UuHost + ?Sized>(
    h: &mut H,
    from: [f32; 3],
    x: i32,
    y: i32,
    size: i32,
    range: i32,
    corners: i32,
    sim_world: &crate::World,
) -> Vec<Tile> {
    if range <= 0 {
        return vec![[x, y]];
    }
    h.read_placement(|r| sorted_ring_tiles_in(r, from, [x, y, size], range, corners), sim_world)
}

pub(super) fn sorted_ring_tiles_in(
    reader: &mut dyn PlacementReader,
    from: [f32; 3],
    square: [i32; 3],
    range: i32,
    corners: i32,
) -> Vec<Tile> {
    if range <= 0 {
        return vec![[square[0], square[1]]];
    }
    let mut out = ring_sides_and_corners(reader, square, range, corners);
    let center = [crate::units::uu_tiles::trunc_long(from[0]), crate::units::uu_tiles::trunc_long(from[1])];
    let distance = |t: &Tile| {
        let dy = center[1].wrapping_sub(t[1]);
        let dx = center[0].wrapping_sub(t[0]);
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
    };
    crate::units::msvc_sort::sort_by(&mut out, |a, b| distance(a) < distance(b));
    out
}

pub(super) fn combine_rings(origin: [f32; 3], inner: Vec<Tile>, mut outer: Vec<Tile>) -> Vec<Tile> {
    // Equal distances depend on the original outer-before-inner input order.
    outer.extend(inner);
    let distance = |tile: &Tile| distance_squared_to_tile(origin, *tile);
    crate::units::msvc_sort::sort_by(&mut outer, |a, b| distance(a) < distance(b));
    outer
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
    unit_type: i32,
    out: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) -> i32 {
    h.read_placement(|reader| units_of_type_on_tiles_in(reader, tiles, player, unit_type, out), sim_world)
}

pub(super) fn units_of_type_on_tiles_in(
    reader: &mut dyn PlacementReader,
    tiles: &[Tile],
    player: Option<Option<PlayerHandle>>,
    unit_type: i32,
    out: &mut Vec<UnitHandle>,
) -> i32 {
    let map = reader.map_handle();
    let mut count = 0;
    if map.is_some() {
        for &[x, y] in tiles {
            for u in reader.occupants(map, [x, y]).into_iter().flatten() {
                let unit = reader.record(Some(u));
                if unit.class().unit_type() == unit_type as u32 && player.is_none_or(|p| unit.0.player == p) {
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
    unit_type: u32,
    player: Option<Option<PlayerHandle>>,
    sim_world: &crate::World,
) -> Option<UnitHandle> {
    h.read_placement(|reader| tile_unit_of_type_in(reader, at, unit_type, player), sim_world)
}

pub(super) fn tile_unit_of_type_in(
    reader: &mut dyn PlacementReader,
    at: Tile,
    unit_type: u32,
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
    unit_type: i32,
    out: &mut Vec<UnitHandle>,
) -> i32 {
    let mut count = 0;
    for u in units {
        if reader.record(Some(u)).class().unit_type() == unit_type as u32 {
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
    if cls.unit_type() == UU_TYPE_AIRPORT {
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

/// `EEGetResourceSpots` (0x24c6fc): appends the tiles around the unit (the ring's corners first, then its sides) that
/// are empty or hold only citizens and units the unit's complex unit may pass that are not foundations.
pub fn resource_spots(h: &mut dyn PlacementReader, unit: UuView, map: Option<MapHandle>, out: &mut Vec<Tile>) {
    if map.is_none() {
        return;
    }
    let size = unit.class().tile_size() + 2;
    let (x, y) = (unit.tile_x() - 1, unit.tile_y() - 1);
    let mut tiles = ring_corners_in(h, 0, [x, y], [size, size]);
    tiles.extend(square_ring(x, y, size, size));
    for t in tiles {
        if h.tile_handle(map, t).is_none() {
            continue;
        }
        let free = h.occupants(map, t).into_iter().flatten().all(|u| {
            let other = h.record(Some(u));
            matches!(
                other.class().category(),
                EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen
            ) || (h.passable(Some(u), unit.0.complex) && !other.0.own_foundation)
        });
        if free {
            out.push(t);
        }
    }
}

/// `EEGetFarmDropSites` (0x245903): appends the unit's player's granaries on the corners and sides of its footprint
/// (and on it, for a granary); whether `out` holds any.
pub fn farm_drop_sites(h: &mut dyn PlacementReader, unit: UuView, out: &mut Vec<UnitHandle>) -> bool {
    let cls = unit.class();
    let size = cls.tile_size();
    // The steps below are one footprint wide. Without a farm, or for a class without a size, they would never end.
    if size <= 0 {
        return false;
    }
    let (x, y) = (unit.tile_x(), unit.tile_y());
    let mut tiles = Vec::new();
    let mut dx = -size;
    while dx <= size {
        let mut dy = -size;
        while dy <= size {
            let t = cls.unit_type();
            if t == UU_TYPE_GRANARY_IMPROVED || t == UU_TYPE_GRANARY || dx != 0 || dy != 0 {
                tiles.push([x + dx, dy + y]);
            }
            dy += size;
        }
        dx += size;
    }
    let mut units = Vec::new();
    units_on_in(h, &tiles, &mut units);
    for u in units {
        let other = h.record(Some(u));
        let t = other.class().unit_type();
        if (t == UU_TYPE_GRANARY_IMPROVED || t == UU_TYPE_GRANARY) && other.0.player == unit.0.player {
            out.push(u);
        }
    }
    !out.is_empty()
}

/// Gather goals resolve targets by saved ID and sample height at their
/// tile centres. An installed grid can extend beyond the playable mesh.
pub(crate) fn installed_harvest_target(world: &crate::World, id: u32, target: UnitView<'_>) -> bool {
    let (x, y) = target.tile_or_far();
    world.unit_store.object_of(id) == Some(target.key())
        && target.class_in(world).is_some()
        && target.tile_in(world).is_some()
        && world.map().is_some_and(|map| map.terrain.is_valid_tile(x as u32, y as u32))
}

/// A field can be reached via a tile occupant or a retained gather
/// goal. Verify the complex owner before converting back to an order ID.
pub(super) fn installed_farm(world: &crate::World, farm: Option<UnitHandle>) -> bool {
    UnitView::from_world_handle(world, farm).is_some_and(|u| {
        u.valid() && u.class_in(world).is_some_and(|c| c.tile_size() > 0) && installed_harvest_target(world, u.id(), u)
    })
}

/// The full ring search holds one mutable borrow because checking a farm's
/// worker count can materialize an entry in the resource users table.
pub(super) trait FarmScan {
    fn placement<R>(&mut self, f: impl FnOnce(&mut dyn PlacementReader) -> R) -> R;
    fn farm_candidate(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        free_only: bool,
    ) -> Option<UnitHandle>;
}

impl FarmScan for crate::World {
    fn placement<R>(&mut self, f: impl FnOnce(&mut dyn PlacementReader) -> R) -> R {
        f(&mut super::uu_cases::View(self))
    }
    fn farm_candidate(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        free_only: bool,
    ) -> Option<UnitHandle> {
        super::step::UnitStep::for_tick(self, unit).farm_candidate(player, free_only)
    }
}

/// `EEGetTownCenterLastRing`: max(granary size, 3)^2 - 1.
fn town_center_last_ring(h: &mut dyn PlacementReader) -> i32 {
    let size = UuClassView(h.class_at(UU_TYPE_GRANARY as usize).unwrap_or_default().fields, None).tile_size();
    let m = size.max(3);
    m * m - 1
}

/// Reading the users map creates an entry. Only a built ordinary farm
/// needs this query, and only in a free-farm search.
pub(super) fn available_farm(
    complex: UuView,
    player: Option<PlayerHandle>,
    free_only: bool,
    users: impl FnOnce(Option<UnitHandle>) -> u32,
) -> Option<UnitHandle> {
    let ty = complex.class().unit_type();
    if !complex.class().fields().has_role(Role::Farm) || complex.hit_points() <= 0 || complex.0.player != player {
        return None;
    }
    let free = !free_only
        || (ty == UU_TYPE_FARM && complex.is_built() && users(complex.obj()) == 0)
        || (!complex.is_built() && complex.num_builders() == 0);
    // Only a unit's record has a farm's class, so the record names one.
    complex.obj().filter(|_| free)
}

impl super::step::UnitStep<'_> {
    pub(super) fn farm_candidate(self, player: Option<PlayerHandle>, free_only: bool) -> Option<UnitHandle> {
        let unit = self.world.units().get(self.key?)?;
        unit.rts.tile_node?;
        let farm = self.world.units().key_of_opt(unit.unit.complex_unit);
        if super::rec::standalone_orders(self.world) && !installed_farm(self.world, farm) {
            return None;
        }
        let candidate = UuView(unit_record(self.world, farm));
        available_farm(candidate, player, free_only, |handle| self.world.units_mut().resource_users(handle))
    }
}

/// `EEFindFreeFarm` (0x245a19): the unit's player's first farm (or robotic farm) on the slot tiles ring by ring from
/// `ring` (free: a built farm nobody works or an unbuilt one nobody builds, with `free_only`); the units of every
/// ring so far are read again each ring, as the C++'s list grows. The ring reached goes back.
pub(super) fn find_free_farm<H: FarmScan + ?Sized>(
    h: &mut H,
    unit: UuView,
    free_only: bool,
    ring: &mut i32,
) -> Option<UnitHandle> {
    let mut r = *ring;
    let last = h.placement(town_center_last_ring);
    let from = [unit.tile_x(), unit.tile_y()];
    let mut units = Vec::new();
    let mut result = None;
    let mut found = false;
    loop {
        if r > last {
            break;
        }
        let tiles = [crate::units::uu_tiles::slot_tile(from, r)];
        h.placement(|reader| units_on_in(reader, &tiles, &mut units));
        let mut i = 0;
        while !found && !units.is_empty() && i < units.len() {
            let other = units[i];
            i += 1;
            if let Some(farm) = h.farm_candidate(Some(other), unit.0.player, free_only) {
                found = true;
                result = Some(farm);
            }
        }
        r += 1;
        if found {
            break;
        }
    }
    *ring = r;
    result
}

// ---- the walls ----

/// `EEExtendWall` (0x24b6db): from `to`, the line's next tiles away from `from` while they hold the player's live
/// unit of the type, each inserted at the front of `tiles`.
pub fn extend_wall<H: UuHost + ?Sized>(
    h: &mut H,
    from: Tile,
    to: Tile,
    player: Option<PlayerHandle>,
    unit_type: u32,
    tiles: &mut Vec<Tile>,
    sim_world: &crate::World,
) {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let mut t = [to[0] + dx, to[1] + dy];
    while tile_unit_of_type(h, t, unit_type, Some(player), sim_world).is_some() {
        tiles.insert(0, t);
        t = [t[0] + dx, t[1] + dy];
    }
}

/// `EEGetWallLine` (0x24b794): the tile line between two tiles (ends included, thin), its diagonal corners and
/// repeats dropped; the tile itself when both are one.
pub fn wall_line<H: UuHost + ?Sized>(
    h: &mut H,
    capture: &crate::units::uu_line::CombatCapture,
    from: Tile,
    to: Tile,
) -> Vec<Tile> {
    if from == to {
        return vec![from];
    }
    let mut out = h.tile_line(capture, from, to, true, true);
    crate::units::uu_tiles::drop_diagonal_corners(&mut out);
    crate::units::uu_tiles::drop_repeated_tiles(&mut out);
    out
}

/// `EEExtendWallLine` (0x247bef): the wall line through `tiles` joined to the player's walls of the type at its ends
/// (a single tile: to the one or two such walls around it), into `out`; the number of tiles extended before it.
pub fn extend_wall_line<H: UuHost + ?Sized>(
    h: &mut H,
    tiles: &[Tile],
    player: Option<PlayerHandle>,
    unit_type: u32,
    out: &mut Vec<Tile>,
    sim_world: &crate::World,
) -> i32 {
    let n = tiles.len();
    if n == 0 {
        // (the C++ reads the first tile of an empty list)
        return 0;
    }
    if n >= 2 {
        extend_wall(h, tiles[1], tiles[0], player, unit_type, out, sim_world);
        let result = out.len() as i32;
        out.extend_from_slice(tiles);
        let mut line = Vec::new();
        extend_wall(h, tiles[n - 2], tiles[n - 1], player, unit_type, &mut line, sim_world);
        out.extend(line.iter().rev());
        return result;
    }
    let [x, y] = tiles[0];
    let mut around = ring_corners(h, 0, x, y, 1, 1, sim_world);
    around.extend(square_ring(x, y, 1, 1));
    let mut units = Vec::new();
    units_of_type_on_tiles(h, &around, Some(player), unit_type as i32, &mut units, sim_world);
    let tile_of = |h: &mut H, u: Option<UnitHandle>| {
        let unit = UuView(h.unit(u, sim_world));
        [unit.tile_x(), unit.tile_y()]
    };
    if units.len() == 2 {
        let to = tile_of(h, Some(units[0]));
        extend_wall(h, tiles[0], to, player, unit_type, out, sim_world);
        out.push(to);
        out.push(tiles[0]);
        let other = tile_of(h, Some(units[1]));
        out.push(other);
        let mut line = Vec::new();
        extend_wall(h, tiles[0], other, player, unit_type, &mut line, sim_world);
        out.extend(line.iter().rev());
    } else if units.len() == 1 {
        let to = tile_of(h, Some(units[0]));
        extend_wall(h, tiles[0], to, player, unit_type, out, sim_world);
        out.push(to);
        out.push(tiles[0]);
    } else {
        out.extend_from_slice(tiles);
    }
    0
}

/// `EEPickWallPieces` (0x24cca5): each wall tile's piece (0: flat) from the step to the next tile and the heights
/// (the tile's, its raised corners, the terrain corners), as the C++'s run states pick them.
pub fn pick_wall_pieces<H: UuHost + ?Sized>(
    h: &mut H,
    map: Option<MapHandle>,
    tiles: &[Tile],
    sim_world: &crate::World,
) -> Vec<i32> {
    h.read_placement(|reader| wall_pieces_in(reader, map, tiles), sim_world)
}

/// Choose pieces in the map borrow that filtered the wall line.
pub(crate) fn pick_wall_pieces_in(world: &crate::World, map: Option<MapHandle>, tiles: &[Tile]) -> Vec<i32> {
    wall_pieces_in(&mut super::uu_cases::View(world), map, tiles)
}

pub(super) fn wall_pieces_in(h: &mut dyn PlacementReader, map: Option<MapHandle>, tiles: &[Tile]) -> Vec<i32> {
    let count = tiles.len();
    let mut out = vec![0; count];
    let mut prev_height = 0.0f32;
    let mut prev_raised = 0;
    let mut run = 0;
    let mut prev_x = 0;
    let mut prev_y = 0;
    for i in 1..count {
        let [x, y] = tiles[i];
        let mut dx = tiles[i - 1][0] - x;
        let x_up = dx >= 0;
        if !x_up {
            dx = -dx;
        }
        let mut dy = tiles[i - 1][1] - y;
        let y_up = dy >= 0;
        if !y_up {
            dy = -dy;
        }
        let t = h.tile_handle(map, [x, y]);
        let raised = h.wall_corners(map, [x, y]);
        let height = h.height(t);
        let z = |h: &mut dyn PlacementReader, zx: i32, zy: i32| h.mesh_elevation(map, [zx, zy]);
        let o = i - 1;
        if dx == 0 && dy == 1 {
            if run == 2 {
                out[o] = if prev_height - height >= 0.4 {
                    if prev_raised == 2 {
                        if y_up {
                            5
                        } else {
                            7
                        }
                    } else {
                        0
                    }
                } else if height - prev_height >= 0.4 {
                    if prev_raised == 2 {
                        if y_up {
                            7
                        } else {
                            5
                        }
                    } else {
                        0
                    }
                } else if prev_raised == 2 {
                    let flat = (z(h, prev_x, prev_y) - z(h, x, y)).abs() < 0.4
                        && (z(h, prev_x + 1, prev_y) - z(h, x + 1, y)).abs() < 0.4
                        && (z(h, prev_x, prev_y + 1) - z(h, x, y + 1)).abs() < 0.4
                        && (z(h, prev_x + 1, prev_y + 1) - z(h, x + 1, y + 1)).abs() < 0.4;
                    if flat {
                        2
                    } else if raised != 1
                        || (z(h, prev_x, prev_y) <= z(h, prev_x + 1, prev_y)
                            && z(h, prev_x + 1, prev_y) <= z(h, prev_x, prev_y))
                    {
                        if z(h, prev_x + 1, prev_y + 1) < z(h, prev_x, prev_y) {
                            7
                        } else {
                            5
                        }
                    } else {
                        2
                    }
                } else if prev_raised == 1 {
                    0
                } else {
                    2
                };
            } else {
                run = 2;
            }
        } else if dy == 0 {
            if dx == 1 {
                if run == 4 {
                    out[o] = if prev_height - height >= 0.4 {
                        if prev_raised == 2 {
                            if x_up {
                                8
                            } else {
                                6
                            }
                        } else {
                            0
                        }
                    } else if height - prev_height >= 0.4 {
                        if prev_raised == 2 {
                            if x_up {
                                6
                            } else {
                                8
                            }
                        } else {
                            0
                        }
                    } else if prev_raised == 2 {
                        let flat = (z(h, prev_x, prev_y) - z(h, x, y)).abs() < 0.4
                            && (z(h, prev_x + 1, prev_y) - z(h, x + 1, y)).abs() < 0.4
                            && (z(h, prev_x, prev_y + 1) - z(h, x, y + 1)).abs() < 0.4
                            && (z(h, prev_x + 1, prev_y + 1) - z(h, x + 1, y + 1)).abs() < 0.4;
                        if flat {
                            1
                        } else if raised != 1
                            || (z(h, prev_x, prev_y) <= z(h, prev_x, prev_y + 1)
                                && z(h, prev_x, prev_y + 1) <= z(h, prev_x, prev_y))
                        {
                            if z(h, prev_x + 1, prev_y + 1) < z(h, prev_x, prev_y) {
                                6
                            } else {
                                8
                            }
                        } else {
                            1
                        }
                    } else if prev_raised == 1 {
                        0
                    } else {
                        1
                    };
                }
                run = 4;
            }
        } else if dx == 1 && dy == 1 {
            if y_up == x_up {
                if run == 3 {
                    out[o] = if (prev_height - height).abs() < 0.4 {
                        if prev_raised == 2 {
                            if z(h, prev_x + 1, prev_y + 1) < z(h, prev_x, prev_y) {
                                12
                            } else {
                                10
                            }
                        } else {
                            4
                        }
                    } else if prev_raised != 2 {
                        0
                    } else if z(h, prev_x, prev_y) <= z(h, prev_x + 1, prev_y + 1) {
                        10
                    } else {
                        12
                    };
                }
                run = 3;
            } else if run == 1 {
                out[o] = if (prev_height - height).abs() < 0.4 {
                    if prev_raised == 2 {
                        if z(h, prev_x + 1, prev_y + 1) < z(h, prev_x, prev_y) {
                            9
                        } else {
                            11
                        }
                    } else {
                        3
                    }
                } else if prev_raised != 2 {
                    0
                } else if z(h, prev_x, prev_y) <= z(h, prev_x + 1, prev_y + 1) {
                    11
                } else {
                    9
                };
            } else {
                run = 1;
            }
        }
        prev_raised = raised;
        prev_height = height;
        prev_y = y;
        prev_x = x;
    }
    out
}

/// `EEMakeWallJunctions` (0x243ae1): each wall piece with three or more neighbours (the player's live wall pieces on
/// the eight tiles around it, and the placed tiles within one tile, the C++'s `unsigned long` differences) becomes the
/// plain junction piece (frame set 11) facing south.
pub fn make_wall_junctions<H: UnitEdits + ?Sized>(
    h: &mut H,
    units: &[UnitHandle],
    placed: &[Tile],
    player: Option<PlayerHandle>,
    map: Option<MapHandle>,
    sim_world: &mut crate::World,
) {
    for &u in units {
        if h.read_placement(|reader| wall_junction(reader, Some(u), placed, player, map), sim_world) {
            install_junction(h, Some(u), sim_world);
        }
    }
}

pub(super) fn wall_junction(
    reader: &mut dyn PlacementReader,
    u: Option<UnitHandle>,
    placed: &[Tile],
    player: Option<PlayerHandle>,
    map: Option<MapHandle>,
) -> bool {
    let unit = reader.record(u);
    let x = unit.tile_x() as u32;
    let y = unit.tile_y() as u32;
    let mut count = 0u32;
    let mut nx = x.wrapping_sub(1);
    while nx <= x.wrapping_add(1) {
        let mut ny = y.wrapping_sub(1);
        while ny <= y.wrapping_add(1) {
            if !(nx == x && ny == y) {
                for other in reader.occupants(map, [nx as i32, ny as i32]).into_iter().flatten() {
                    let o = reader.record(Some(other));
                    if o.0.player == player && o.hit_points() > 0 && o.class().is_wall() {
                        count += 1;
                    }
                }
            }
            ny = ny.wrapping_add(1);
        }
        nx = nx.wrapping_add(1);
    }
    for t in placed.iter().rev() {
        let dx = (t[0] as u32).wrapping_sub(x) as f32;
        let dy = (t[1] as u32).wrapping_sub(y) as f32;
        if dx.abs() <= 1.0 && dy.abs() <= 1.0 {
            count += 1;
        }
    }
    count >= 3
}

pub(super) fn install_junction(h: &mut (impl UnitEdits + ?Sized), u: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.set_animation(u, 0xb, sim_world);
    let mut m = h.read_placement(|reader| reader.transform(u), sim_world);
    m.set_orientation(RotationOrder::Ypr, 0.0, 0.0, 0.0);
    h.set_transformation(u, &m, sim_world);
}

// ---- the standing of units on a site ----

/// `EEGetTileUnitStanding` (0x243978): how a placement of `unit_type` for `player` sees a unit on its tile: 0 not at
/// all, 1 a unit that can make way, 2 a blocker.
pub fn tile_unit_standing<H: UuHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    unit_type: i32,
    ignore_owner: bool,
    sim_world: &crate::World,
) -> i32 {
    let check = StandingCheck { player, unit_type, ignore_owner };
    h.read_placement(|reader| check.standing_in(reader, obj), sim_world)
}

/// The same player and placement policy apply to every occupant of the tile.
pub(super) struct StandingCheck {
    pub player: Option<PlayerHandle>,
    pub unit_type: i32,
    pub ignore_owner: bool,
}

impl StandingCheck {
    fn standing_in(&self, reader: &mut dyn PlacementReader, obj: Option<UnitHandle>) -> i32 {
        let (record, overlap) = reader.placed(obj, Some(Overlap::Class(self.unit_type)));
        standing_of(reader, UuView(record), overlap, self.player, self.ignore_owner)
    }
}

pub(super) fn standing_of(
    h: &mut dyn PlacementReader,
    unit: UuView,
    overlap: bool,
    player: Option<PlayerHandle>,
    ignore_owner: bool,
) -> i32 {
    let owner = unit.0.player;
    let cls = unit.class();
    let t = cls.unit_type();
    if cls.is_decoration() || t == UU_TYPE_WAYPOINT || t == UU_TYPE_PATH_POINT {
        return 0;
    }
    if unit.hit_points() == 0 && cls.category() != EEUnitCategory::kUnitCategoryResource {
        return 0;
    }
    let complex = unit.0.complex.is_some();
    if cls.can_fly() && complex && unit.0.location[2] > h.height(unit.0.tile) {
        return 0;
    }
    if unit.land_building() && complex && unit.0.foundation && player.is_some() && h.human(player) && owner != player {
        return 0;
    }
    if overlap {
        return 0;
    }
    if player.is_none() {
        return 2;
    }
    let owner_id = unit.0.player_id;
    if (ignore_owner || (owner != player && h.hostile(player, owner_id))) && complex && unit.physics_action() == 0 {
        return 1;
    }
    if (ignore_owner || owner == player || !h.hostile(player, owner_id)) && complex && unit.0.stats_max_velocity > 0.0 {
        return 1;
    }
    if cls.family() == ee_data::known::family::ANIMAL && complex && unit.0.stats_attack == 0.0 {
        return 1;
    }
    2
}

/// `EEGetBlockingUnits` (0x23e530; `standing` 2) and `EEGetMovableTileUnits` (0x23e598; 1): the tile's units of that
/// standing (`out` cleared); whether there are any. A tile off the map holds none.
#[allow(clippy::too_many_arguments)]
pub fn tile_units_standing<H: UuHost + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    unit_type: i32,
    tile: Option<TileHandle>,
    ignore_owner: bool,
    standing: i32,
    out: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    let check = StandingCheck { player, unit_type, ignore_owner };
    h.read_placement(
        |reader| {
            let occupants = tile.map_or_else(Vec::new, |tile| reader.tile_occupants(tile));
            collect_standing(reader, &check, &occupants, standing, out)
        },
        sim_world,
    )
}

/// Preserve the list's order and skip the units that are gone while checking one tile.
pub(super) fn collect_standing(
    h: &mut dyn PlacementReader,
    check: &StandingCheck,
    occupants: &[Option<UnitHandle>],
    standing: i32,
    out: &mut Vec<UnitHandle>,
) -> bool {
    out.clear();
    for &u in occupants.iter().flatten() {
        if check.standing_in(h, Some(u)) == standing {
            out.push(u);
        }
    }
    !out.is_empty()
}

/// Terrain and ordered occupants from the same tile, `None` for a unit that is gone.
#[derive(Default)]
pub(super) struct TileOccupancy {
    pub terrain: TerrainType,
    pub units: Vec<Option<UnitHandle>>,
}

/// `EEIsTileUnblocked` (0x24f86d): not space, and no unit but trees blocks the class there.
pub(super) fn is_tile_unblocked(
    h: &mut dyn PlacementReader,
    player: Option<PlayerHandle>,
    unit_class: i32,
    tile: TileOccupancy,
) -> bool {
    if tile.terrain == TerrainType::SPACE {
        return false;
    }
    let check = StandingCheck { player, unit_type: unit_class, ignore_owner: true };
    let mut count = 0;
    for u in tile.units.into_iter().flatten() {
        if !h.record(Some(u)).class().is_tree() && check.standing_in(h, Some(u)) == 2 {
            count += 1;
        }
    }
    count == 0
}

// ---- standing and placing ----

/// `EECanStandOn` (0x241658): whether the complex unit may stand on the tile: an air unit that does not fly over
/// may anywhere; else the tile on the map, off its edge, of a terrain its class moves on; then a flyer or a space
/// unit may; a sea unit needs the tile's water side; and no unit on the tile may block it.
pub fn can_stand_on<H: UuHost + ?Sized>(
    h: &mut H,
    at: Tile,
    obj: Option<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    h.read_placement(|reader| can_stand_at(reader, at, obj), sim_world)
}

pub(super) fn can_stand_at(reader: &mut dyn PlacementReader, at: Tile, obj: Option<UnitHandle>) -> bool {
    let unit = reader.record(obj);
    let map = reader.map_handle();
    let tile = reader.tile_handle(map, at);
    stand_on_tile(reader, at, obj, unit, tile)
}

pub(super) fn stand_on_tile(
    h: &mut dyn PlacementReader,
    at: Tile,
    obj: Option<UnitHandle>,
    unit: UuView,
    t: Option<TileHandle>,
) -> bool {
    let cls = unit.class();
    if cls.domains().has(Domains::AIR) && unit.0.flies_over == 0 {
        return true;
    }
    let actor = super::unit_queries::UnitQueries { unit: obj, class: unit.0.class_obj };
    if !t.is_some_and(|t| h.terrain_allows(at, t, actor)) {
        return false;
    }
    if unit.0.flies_over != 0 || cls.domains().has(Domains::SPACE) {
        return true;
    }
    if cls.domains().has(Domains::SEA) {
        let flag = h.water_flag(at);
        if flag != 0 {
            let ok = if flag < 0 { unit.water_state() == 0 } else { unit.water_state() != 3 };
            if !ok {
                return false;
            }
        }
    }
    let map = h.map_handle();
    for u in h.occupants(map, at) {
        if !h.passable(u, obj) {
            return false;
        }
    }
    true
}

/// The actor can be absent when a class is placed by the editor. A supplied
/// class takes precedence over the actor's default class for collision checks.
pub(super) struct PlacementActor {
    handle: Option<UnitHandle>,
    pub unit: Option<UuView>,
    pub class: UuClassView,
}
impl PlacementActor {
    pub(super) fn read(
        reader: &mut dyn PlacementReader,
        handle: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
    ) -> Self {
        let unit = (handle.is_some()).then(|| reader.record(handle));
        let class = if class.is_some() {
            UuClassView(reader.class_record_for(class).fields, class)
        } else {
            unit.map_or_else(|| UuClassView(Default::default(), None), |u| u.class())
        };
        Self { handle, unit, class }
    }
}

/// `EEFindPlaceOnTile` (0x240ddb): a free spot for a unit (`obj`, or one of `class`) on tile (`to_x`, `to_y`), the
/// spots of [`sub_tile_steps`] tried in turn (entering from (`x`, `y`)); a spot is free of the tile's living units
/// (but farms and buildings) by the two collision spheres, of the units that do not let it pass, and of the unit's
/// active group's reserved spots. The spot found (or the last tried) goes to `out`'s x and y.
#[allow(clippy::too_many_arguments)]
pub fn find_place_on_tile<H: SearchHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    x: i32,
    y: i32,
    size: i32,
    to_x: i32,
    to_y: i32,
    square: i32,
    out: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    h.search_terrain(|reader| {
        let actor = PlacementActor::read(reader, obj, class);
        place_on_tile(reader, actor, [x, y], size, [to_x, to_y], square, out, sim_world)
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn place_on_tile(
    h: &mut dyn SearchTerrain,
    actor: PlacementActor,
    [x, y]: Tile,
    size: i32,
    [to_x, to_y]: Tile,
    square: i32,
    out: &mut [f32; 3],
    _sim_world: &crate::World,
) -> bool {
    let PlacementActor { handle: obj, unit: me, class: cls } = actor;
    let class_obj = cls.1;
    let own_size = cls.inner();
    let mut clamped = own_size;
    if 1.0 < clamped {
        clamped = 1.0;
    }
    let mut units = Vec::new();
    units_on_in(h, &[[to_x, to_y]], &mut units);
    let steps = sub_tile_steps(clamped, size, to_x - x, to_y - y, square != 0);
    let mut sx = steps.start_x;
    let mut sy = steps.start_y;
    let mut found = false;
    let mut i = 0;
    while steps.count > i && !found {
        found = true;
        out[0] = (to_x as u32) as f32 + sx;
        out[1] = (to_y as u32) as f32 + sy;
        let mut j = 0;
        while j < units.len() && found {
            let u = units[j];
            j += 1;
            let other = h.record(Some(u));
            let oc = other.class();
            if oc.fields().has_role(Role::Farm) {
                continue;
            }
            if other.hit_points() > 0
                && !other.land_building()
                && oc.inner() < 1.5
                && obj != Some(u)
                && (oc.blocks_tile() || oc.is_collidable())
            {
                let p = h.unit_point(Some(u));
                let mut other_size = oc.inner();
                if oc.is_tree() {
                    let moves = (obj.is_some()
                        && h.crosses_trees(super::unit_queries::UnitQueries {
                            class: me.and_then(|m| m.0.class_obj),
                            unit: obj,
                        }))
                        || (class_obj.is_some() && cls.terrain(TerrainType::FOREST));
                    other_size = if moves { 0.0 } else { 1.0 };
                }
                let distance = Ge2DPoint { x: out[0], y: out[1] }.distance_to_squared(Ge2DPoint { x: p[0], y: p[1] });
                let reach = (other_size + own_size) * 0.5;
                found = !(reach * reach > 0.1 * own_size + distance);
            } else {
                found = !oc.is_tree()
                    && (obj == Some(u)
                        || (h.passable(Some(u), obj)
                            && (!other.on_map() || !other.0.foundation)
                            && oc.unit_type() != UU_TYPE_AIRPORT_RUNWAY));
            }
        }
        if found {
            if let Some(m) = me {
                if m.0.active_group.is_some_and(|group| h.reservation(group, *out)) {
                    found = false;
                }
            }
        }
        i += 1;
        if found {
            continue;
        }
        if steps.step_y + sy > 1.0 {
            sy = steps.start_y;
            sx += steps.step_y;
        } else if steps.step_x + sx > 1.0 {
            sx = steps.start_x;
            sy += steps.step_x;
        } else {
            sx += steps.step_x;
            sy += steps.step_y;
        }
        while sx > 1.0 {
            sx -= 1.0;
        }
        while sx < 0.0 {
            sx += 1.0;
        }
        while sy > 1.0 {
            sy -= 1.0;
        }
        while sy < 0.0 {
            sy += 1.0;
        }
    }
    found
}

/// `EEGetTilesAround` (0x24119a): the target's surrounding tiles (its class's, through the vtable when
/// `virtual_call`), or the square ring of `range` around (`x`, `y`), sorted nearer to the unit first (MSVC's
/// `std::sort` by `DistanceSquaredToTile`); the centre tile first for a small or passable target that is no tree
/// nor farm, and with no target.
#[allow(clippy::too_many_arguments)]
pub fn tiles_around<H: SearchHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    target: Option<UnitHandle>,
    x: i32,
    y: i32,
    size: i32,
    range: i32,
    corners: i32,
    virtual_call: bool,
    sim_world: &crate::World,
) -> Vec<Tile> {
    h.search_terrain(|reader| {
        surrounding(reader, (obj, target), [x, y], size, (range, corners), virtual_call, sim_world)
    })
}

pub(super) fn surrounding(
    h: &mut dyn SearchTerrain,
    (obj, target): (Option<UnitHandle>, Option<UnitHandle>),
    [x, y]: Tile,
    size: i32,
    (range, corners): (i32, i32),
    virtual_call: bool,
    _sim_world: &crate::World,
) -> Vec<Tile> {
    let mut out = if target.is_some() {
        h.surrounding_tiles(target, virtual_call)
    } else {
        let mut ring = Vec::new();
        block_ring_in(h, corners, [x - range + 1, y - range + 1], [size + range * 2 - 2; 2], &mut ring, false);
        ring
    };
    let me = h.record(obj);
    let complex = h.record(me.0.complex);
    let location = complex.0.location;
    let distance = |t: &Tile| distance_squared_to_tile(location, *t);
    crate::units::msvc_sort::sort_by(&mut out, |a, b| distance(a) < distance(b));
    let first = if target.is_none() {
        true
    } else {
        let tc = h.record(target).class();
        (!tc.is_collidable() || tc.inner() < 0.6) && !tc.is_tree() && tc.unit_type() != UU_TYPE_FARM
    };
    if first {
        out.insert(0, [x, y]);
    }
    out
}

/// `EEComplexUnit::DistanceSquaredToTile(tile)`: the squared ground distance from the unit's location to the tile's
/// corner (its coordinates as floats; the x term first).
pub fn distance_squared_to_tile(location: [f32; 3], t: Tile) -> f32 {
    (location[0] - t[0] as f32) * (location[0] - t[0] as f32)
        + (location[1] - t[1] as f32) * (location[1] - t[1] as f32)
}

/// `EEPickTileNear` (0x241504): of `tiles` (in order), the first the unit can stand on, on a continent connected to
/// the container's (or linked for a sea unit), with a free spot entering from the container
/// ([`find_place_on_tile`]) and, unless `ignore_blocked_line`, no wall on the tile line back to it.
pub fn pick_tile_near<H: SearchHost + ?Sized>(
    h: &mut H,
    tiles: &[Tile],
    obj: Option<UnitHandle>,
    container: Option<UnitHandle>,
    ignore_blocked_line: bool,
    out: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    let actors = h.read_placement(|reader| (reader.record(obj), reader.record(container)), sim_world);
    pick_near(h, tiles, obj, container, actors, ignore_blocked_line, out, sim_world)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn pick_near<H: SearchHost + ?Sized>(
    h: &mut H,
    tiles: &[Tile],
    obj: Option<UnitHandle>,
    container: Option<UnitHandle>,
    (me, box_): (UuView, UuView),
    ignore_blocked_line: bool,
    out: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    let mut continent = None;
    let mut remaining = tiles.iter().copied();
    loop {
        let next = h.search_terrain(|reader| {
            let continent = *continent.get_or_insert_with(|| {
                if box_.on_map() {
                    reader.container_continent(container, me.0.complex)
                } else {
                    None
                }
            });
            remaining.find(|&t| {
                let stands = me.0.complex.is_none() || can_stand_at(reader, t, me.0.complex);
                let here = reader.tile_continent(t);
                if !stands
                    || !(here.is_none()
                        || continent.is_none()
                        || continent == here
                        || reader.connected_for(obj, [here, continent])
                        || (me.class().domains().has(Domains::SEA) && reader.linked(here, continent)))
                {
                    return false;
                }
                let actor = PlacementActor::read(reader, me.0.complex, None);
                place_on_tile(
                    reader,
                    actor,
                    [box_.tile_x(), box_.tile_y()],
                    box_.class().tile_size(),
                    t,
                    0,
                    out,
                    sim_world,
                )
            })
        });
        let Some([x, y]) = next else { return false };
        if ignore_blocked_line || !h.line_blocked(x, y, box_.tile_x(), box_.tile_y(), sim_world) {
            return true;
        }
    }
}

/// `EEGetNearestFootprintTile` (0x246d8d): the tile of the unit's footprint whose centre (on the terrain mesh) is
/// nearest the point, and that squared distance (a one-tile unit: its tile, the ground distance... in 3D from the
/// tile's centre at height 0).
pub fn nearest_footprint_tile<H: UuHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    point: [f32; 3],
    sim_world: &crate::World,
) -> (f32, Tile) {
    h.read_placement(
        |reader| nearest_footprint_tile_from(reader.record(obj), point, |x, y| reader.ground_at(x, y)),
        sim_world,
    )
}

pub(super) fn nearest_footprint_tile_from(
    unit: UuView,
    point: [f32; 3],
    mut ground: impl FnMut(f32, f32) -> f32,
) -> (f32, Tile) {
    let size = unit.class().tile_size();
    let mut best = f32::MAX;
    let mut at = [unit.tile_x(), unit.tile_y()];
    let p = Ge3DPoint { x: point[0], y: point[1], z: point[2] };
    if size > 1 {
        let right = unit.tile_x() + size;
        let bottom = unit.tile_y() + size;
        for tx in unit.tile_x()..right {
            for ty in unit.tile_y()..bottom {
                let cx = tx as f32 + 0.5;
                let cy = ty as f32 + 0.5;
                let c = Ge3DPoint { x: cx, y: cy, z: ground(cx, cy) };
                let d = c.distance_to_squared(p);
                if !(d < best) {
                    continue;
                }
                best = d;
                at = [tx, ty];
            }
        }
    } else {
        let c = Ge3DPoint { x: unit.tile_x() as f32 + 0.5, y: unit.tile_y() as f32 + 0.5, z: 0.0 };
        best = p.distance_to_squared(c);
    }
    (best, at)
}

pub(super) struct PlacementSearch {
    request: crate::units::uc_produce::FindPlacement,
    pub class: UuClassView,
    map: Option<MapHandle>,
    continent: Option<AreaHandle>,
    kind: i32,
}
impl PlacementSearch {
    pub(super) fn read(
        reader: &mut impl SearchTerrain,
        request: crate::units::uc_produce::FindPlacement,
        _sim_world: &crate::World,
    ) -> Self {
        let map = reader.map_handle();
        let class = if request.class.is_some() {
            UuClassView(reader.class_record_for(request.class).fields, request.class)
        } else if request.unit.is_some() {
            reader.record(request.unit).class()
        } else {
            UuClassView(Default::default(), None)
        };
        let kind = if class.1.is_none() { 0 } else { reader.passable_flags(class.1, request.unit) };
        let id = reader.build_continent([request.x as i32, request.y as i32]);
        let continent = if id == 0 { None } else { reader.build_region(id) };
        Self { request, class, map, kind, continent }
    }
}

/// `EEFindPlacement` (0x243561): a free place for a unit (`obj`, or one of `class`) around (`x`, `y`), ring by ring
/// up to `rings` (from the centre with `include_center`), on a terrain its class moves on, off the edge, reachable from
/// the start's continent (or linked for a sea unit or `linked`), with a clear line back to the target (or the centre)
/// when the rings have no corners, and a free spot ([`find_place_on_tile`]). `m` faces it from `point` (`face_point`)
/// or south, on the ground, pitched and rolled with the terrain as the class does. Whether a place was found.
pub(super) fn find_placement<H: SearchHost + ?Sized>(
    h: &mut H,
    search: PlacementSearch,
    m: &mut GeTransformation,
    sim_world: &crate::World,
) -> bool {
    let PlacementSearch { request, class: cls, map, kind, continent } = search;
    let crate::units::uc_produce::FindPlacement {
        point,
        unit: obj,
        x,
        y,
        size,
        rings,
        flags: [corners, include_center, face_point, linked],
        target,
        ..
    } = request;
    let class_obj = cls.1;
    let mut ring = i32::from(!include_center);
    let mut searching = true;
    let mut location = [0.0f32; 3];
    loop {
        if ring > rings {
            break;
        }
        let tiles = if face_point {
            sorted_ring_tiles(h, point, x as i32, y as i32, size, ring, i32::from(corners), sim_world)
        } else {
            ring_tiles(h, x as i32, y as i32, size, ring, i32::from(corners), sim_world)
        };
        let mut i = 0;
        while searching && i < tiles.len() {
            let [tx, ty] = tiles[i];
            i += 1;
            let Some([to_x, to_y]) = h.search_terrain(|reader| {
                let t = reader.tile_handle(map, [tx, ty]);
                let other = reader.tile_continent([tx, ty]);
                let actor = super::unit_queries::UnitQueries { class: class_obj, unit: obj };
                if !t.is_some_and(|t| reader.terrain_allows([tx, ty], t, actor))
                    || continent.is_none()
                    || other.is_none()
                {
                    return None;
                }
                if continent != other
                    && !reader.connected([continent, other], kind)
                    && !((cls.domains().has(Domains::SEA) || linked) && reader.linked(continent, other))
                {
                    return None;
                }
                if !corners && rings > 1 && target.is_some() {
                    return Some(
                        nearest_footprint_tile_from(
                            reader.record(target),
                            [tx as f32 + 0.5, ty as f32 + 0.5, 0.0],
                            |x, y| reader.ground_at(x, y),
                        )
                        .1,
                    );
                }
                Some([x as i32, y as i32])
            }) else {
                continue;
            };
            if !corners && rings > 1 && h.line_blocked(tx, ty, to_x, to_y, sim_world) {
                continue;
            }
            let (from_x, from_y) = if include_center { (tx, ty) } else { (x as i32, y as i32) };
            if find_place_on_tile(
                h,
                obj,
                class_obj,
                from_x,
                from_y,
                size,
                tx,
                ty,
                i32::from(include_center),
                &mut location,
                sim_world,
            ) {
                searching = false;
            }
        }
        ring += 1;
        if !searching {
            break;
        }
    }
    if !searching {
        let mut yaw = std::f32::consts::PI;
        if face_point {
            yaw = um_arctan2(-(point[0] - location[0]), point[1] - location[1]);
        }
        m.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
        h.search_terrain(|h| {
            let ground = h.ground_point(location);
            m.m[0][3] = ground[0];
            m.m[1][3] = ground[1];
            m.m[2][3] = ground[2];
            let mut pitch = 0.0;
            let mut roll = 0.0;
            if cls.pitches_with_terrain() {
                pitch = h.terrain_tilt(m, false);
            }
            if cls.rolls_with_terrain() {
                roll = h.terrain_tilt(m, true);
            }
            m.set_orientation(RotationOrder::Ypr, yaw, pitch, roll);
        });
    }
    !searching
}

// ---- the random turns ----

/// `EETurnAway` (0x248f86): the direction turned by a random amount within the spread (two draws: the turn, then the
/// side).
pub(super) fn turn_away([amount, side]: [f32; 2], direction: i32, spread: i32) -> i32 {
    use ee_base::random::RandomStream;
    let turn = RandomStream::integer_from_draw(amount, 0, spread * 2 + 1) + (4 - spread);
    let mut result = direction;
    let side = RandomStream::integer_from_draw(side, 0, 1) != 0;
    if turn != 0 {
        result = turn_direction(result, turn % 8, side);
    }
    result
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
