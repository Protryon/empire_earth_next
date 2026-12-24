//! Test double for unit-class behavior. Records typed changes, creation events and model queries.

use crate::combat::captured::FormulaTrace;
use crate::game_ids::TerrainType;
use crate::ids::ClassId;
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::uc_body::{PlacementSite, TickCall, UcHost, UnitActionHost, UnitEdit};
use crate::units::uc_create::{CreationEvent, Placement, UcCreateRust};
use crate::units::uc_produce::{FindPlacement, UcRust};
use crate::world::graphic_effects::GraphicEffectId;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Mock {
    /// The player whose units are placed.
    pub placed_for: Option<PlayerHandle>,
    pub launch_tags: Vec<u64>,
    pub pitch_maps: Vec<Option<crate::ids::MapHandle>>,
    pub roll_maps: Vec<Option<crate::ids::MapHandle>>,
    pub wall: bool,
    pub computer: bool,
    pub flying: Option<f32>,
    pub launches: Vec<(usize, u64, u64, [f32; 3])>,
    pub next_parts: BTreeMap<u64, u64>,
    pub previous_parts: BTreeMap<u64, u64>,
    pub group_inverse: Option<f32>,
    pub assigned: Vec<(u64, GoalId)>,
    pub owners: Vec<(u64, u64)>,
    pub attacks: Vec<[f32; 3]>,
    pub sound_params: [f32; 3],
    pub spawn_tiles: Vec<(u64, u64, [i32; 2], i32)>,
    pub spawn_points: Vec<(u64, u64, [[f32; 4]; 4], i32)>,
    pub path_drops: Vec<(u64, usize, usize)>,
    pub in_cinematic: bool,
    pub visible_to_current: bool,
    pub seen_reads: Vec<(usize, u64)>,
    /// Unit, edit count before placement, and resulting requested translation.
    pub tile_updates: Vec<(u64, usize, [f32; 3])>,
    pub frame: u32,
    pub rot_time: i32,
    pub ticks: Vec<TickCall>,
    pub foundation_reads: Vec<u64>,
    pub timers_at: usize,
    pub life: std::collections::VecDeque<bool>,
    pub life_reads: Vec<u64>,
    pub production: i32,
    pub instant: bool,
    pub number: u32,
    pub animation_time: u32,
    pub fires_over_walls: bool,
    pub animation_speeds: (f32, f32, f32),
    pub animation_random: ee_base::random::LcgRandom,
    pub animation_state: u32,
    pub animation_paused: bool,
    pub terrain: TerrainType,
    pub animations: Vec<(u64, u32)>,

    pub trail: i32,
    pub trail_reads: Vec<u64>,
    pub trail_emissions: Vec<(u64, u64, usize)>,
    pub trail_duration: i32,
    pub wake: i32,
    pub wake_reads: Vec<u64>,
    pub ripple_interval: [u32; 2],
    pub ripple_points: Vec<[f32; 3]>,
    pub ripple_sources: Vec<u64>,
    pub ripple_emissions: Vec<(GraphicEffectId, [f32; 3])>,
    pub velocity: f32,
    pub velocity_reads: Vec<u64>,
    pub command: EEUnitActionID,
    pub command_reads: Vec<(u64, usize)>,
    pub stopped_effects: Vec<u64>,
    pub owner_id: u32,
    pub(super) clock: crate::units::rec::Tick,
    pub health_changes: Vec<(u64, i32)>,
    pub selected_unit: Option<u64>,
    pub panel_resets: usize,
    pub shots: crate::units::ucs_shots::fixture::Shots,
    pub regeneration: crate::combat::EeCombatRegenerateIn,
    pub regeneration_reads: Vec<u64>,
    pub healing: crate::combat::EeCombatHealIn,
    pub physical: [f32; 3],
    pub physical_reads: Vec<u64>,
    pub position: [f32; 3],
    pub position_reads: Vec<(usize, u64)>,
    pub transport: crate::units::ucx_transports::tests::Transport,
    pub grounded: Option<[f32; 3]>,
    pub ground_calls: Vec<(u64, [f32; 3])>,
    pub locations_2d: Vec<[f32; 2]>,
    pub locations_3d: Vec<[f32; 3]>,
    pub forced_move: Option<GoalId>,
    pub new_goal_2d: Option<GoalId>,
    pub start_actions: Vec<(u64, EEUnitActionID)>,
    pub class_actions: Vec<(u64, u64, usize, usize)>,
    pub changed_actions: Vec<u64>,
    pub action_at: usize,
    pub goals_queued: Vec<(u64, Option<GoalId>)>,
    pub copied_goal: Option<GoalId>,
    pub goal_cleared: Vec<u64>,
    pub sea: crate::units::ucg_sea::tests::Sea,
    pub coords: [i32; 2],
    pub coord_reads: Vec<u64>,
    pub tile_queries: Vec<[i32; 2]>,
    pub current_tile: u64,
    pub tile_answer: u64,
    pub tile_results: std::collections::VecDeque<u64>,
    /// Statement count, unit handle and height for each transformation applied.
    pub transform_writes: Vec<(usize, u64, f32)>,
    /// Unit, statements and edits completed when reading its transformation.
    pub transform_reads: Vec<(u64, usize, usize)>,
    pub queue_reads: Vec<(u64, usize)>,
    pub first_goal: Option<GoalId>,
    pub goal_location: Option<[f32; 3]>,
    pub goal_kind: Option<EEUnitGoalKind>,
    pub goal_handle: Option<GoalId>,
    pub goal_queries: Vec<Option<GoalId>>,
    pub linked_unit: u64,
    pub complex_reads: Vec<u64>,
    pub animation_models: BTreeMap<u32, crate::units::animate::EeUnitsAnimateIn>,
    pub model_reads: Vec<(u64, u32)>,
    pub conversion_records:
        Vec<(crate::combat::decide::EeCombatCanConvertIn, crate::combat::decide::EeCombatCanConvertOut)>,
    pub ground: crate::units::ucg_ground::tests::Ground,
    pub volcano_missing: bool,
    pub eruption: Option<(u64, [f32; 3])>,
    pub creation: crate::units::uc_create::ClassProfile,
    pub allocations: Vec<(u64, u64, Placement)>,
    pub attack_goal: Option<GoalId>,
    pub death_calls: Vec<(u64, u64)>,
    pub death_audio: usize,
    pub sounds_played: Vec<(u64, [f32; 3])>,
    pub farm: Option<ClassId>,
    pub moves: Vec<(u64, [i32; 2])>,
    pub projectile: Option<UnitClassHandle>,
    pub projections_to_tile: Vec<[f32; 3]>,
    pub turret_reads: Vec<usize>,
    pub turret_angles: Vec<f32>,
    pub turret_rate: f32,
    pub turret_models: Vec<u64>,
    pub attack_frame: u32,
    pub fired_shots: Vec<(u64, u64)>,
    pub restored: Vec<u64>,
    pub new_unit: u64,
    pub notices: Vec<CreationEvent>,
    pub projections: Vec<[f32; 3]>,
    pub projected: Option<[f32; 3]>,
    pub levels: Vec<f32>,
    pub leveled: Option<f32>,
    pub creation_reads: Vec<(usize, u64)>,
    /// Number of host calls completed at each edit, target handle and value.
    pub edits: Vec<(usize, u64, UnitEdit)>,
    pub tile_units: BTreeMap<u64, Vec<UnitHandle>>,
    pub tag_reads: Vec<u64>,
    pub weapon_count: Option<usize>,
    pub turret: Option<u32>,
    pub planet_units: Vec<u64>,
    pub class_by_unit: BTreeMap<u64, u64>,
    pub class_queries: Vec<ClassId>,
    pub passengers: u32,
    pub elevation: f32,
    pub launch_tag: Option<crate::units::uc_create::TagChain>,
    pub log: Vec<(i32, u64, i64, i64)>,
    pub floats: BTreeMap<i32, [f32; 4]>,
    pub placement: bool,
    pub placements: Vec<FindPlacement>,
    pub takes: bool,
    pub escape: Option<[f32; 2]>,
    pub garrison: Vec<Option<UnitHandle>>,
    pub building: crate::units::ucb_release::tests::Building,
    pub rings: Vec<(i32, [i32; 4], usize, bool)>,
    pub rest: crate::units::uc_rest::tests::RestFixture,
}

impl Mock {
    fn ground_height_at(&mut self, xy: [i32; 2]) -> f32 {
        if self.tile_at(xy) == 0 {
            0.
        } else {
            self.elevation
        }
    }

    pub fn visible(mut self) -> Self {
        self.visible_to_current = true;
        self
    }
    pub fn during_cinematic(mut self) -> Self {
        self.in_cinematic = true;
        self
    }

    pub fn with_frame(mut self, frame: u32) -> Self {
        self.frame = frame;
        self
    }
    pub fn with_life(mut self, living: &[bool]) -> Self {
        self.life = living.iter().copied().collect();
        self
    }
    pub fn with_production(mut self, time: i32) -> Self {
        self.production = time;
        self
    }
    pub fn with_number(mut self, number: u32) -> Self {
        self.number = number;
        self
    }
    pub fn with_instant_build(mut self) -> Self {
        self.instant = true;
        self
    }

    pub fn with_velocity(mut self, v: f32) -> Self {
        self.velocity = v;
        self
    }
    pub fn with_command(mut self, command: EEUnitActionID) -> Self {
        self.command = command;
        self
    }
    pub fn with_ms(mut self, ms: i32) -> Self {
        self.clock.ms = ms;
        self
    }
    pub fn with_seconds(mut self, seconds: f32) -> Self {
        self.clock.seconds = seconds;
        self
    }
    pub fn allocating(mut self, unit: Option<UnitHandle>) -> Self {
        self.new_unit = UnitHandle::opt_u64(unit);
        self
    }
    pub fn with_physical(mut self, point: [f32; 3]) -> Self {
        self.physical = point;
        self
    }
    pub fn with_position(mut self, point: [f32; 3]) -> Self {
        self.position = point;
        self
    }
    pub fn with_coords(mut self, x: i32, y: i32) -> Self {
        self.coords = [x, y];
        self
    }
    pub fn on_tile(mut self, tile: u64) -> Self {
        self.current_tile = tile;
        self
    }
    pub fn with_tile(mut self, tile: u64) -> Self {
        self.tile_answer = tile;
        self
    }
    pub fn with_tiles(mut self, tiles: &[u64]) -> Self {
        self.tile_results.extend(tiles);
        self
    }
    pub fn with_first_goal(mut self, goal: Option<GoalId>) -> Self {
        self.first_goal = goal;
        self
    }
    pub fn with_location(mut self, location: [f32; 3]) -> Self {
        self.goal_location = Some(location);
        self
    }
    pub fn with_goal(mut self, goal: Option<GoalId>) -> Self {
        self.goal_handle = goal;
        self
    }
    pub fn with_goal_kind(mut self, kind: EEUnitGoalKind) -> Self {
        self.goal_kind = Some(kind);
        self
    }
    pub fn with_complex(mut self, unit: Option<UnitHandle>) -> Self {
        self.linked_unit = UnitHandle::opt_u64(unit);
        self
    }
    pub fn tile_size(mut self, size: i32) -> Self {
        self.creation.tile_size = size;
        self
    }
    pub fn cruise(mut self, altitude: f32) -> Self {
        self.creation.cruise = altitude;
        self
    }
    pub fn physics(mut self) -> Self {
        self.creation.physics = true;
        self
    }

    pub fn orientation(&self, unit: Option<UnitHandle>) -> ee_base::math::types::GeOrientation {
        self.edits
            .iter()
            .find_map(|&(_, target, edit)| match edit {
                UnitEdit::Orientation(value) if target == UnitHandle::opt_u64(unit) => Some(value),
                _ => None,
            })
            .expect("orientation edit")
    }
    pub fn with_passengers(mut self, count: u32) -> Self {
        self.passengers = count;
        self
    }
    pub fn at_height(mut self, height: f32) -> Self {
        self.elevation = height;
        self
    }
    pub fn complex(mut self, complex: i32) -> Self {
        self.creation.complex = complex;
        self
    }
    pub fn unit_type(mut self, unit_type: ClassId) -> Self {
        self.creation.unit_type = unit_type;
        self
    }
    pub fn pitch(mut self) -> Self {
        self.creation.pitch = true;
        self
    }
    pub fn domains(mut self, domains: Domains) -> Self {
        self.creation.domains = domains;
        self
    }
    pub fn edited(&self, unit: Option<UnitHandle>, change: UnitEdit) -> bool {
        self.edits.iter().any(|&(_, target, edit)| target == UnitHandle::opt_u64(unit) && edit == change)
    }
    pub fn edit_at(&self, change: UnitEdit) -> usize {
        self.edits.iter().find(|e| e.2 == change).expect("unit edit").0
    }

    pub fn units_at(mut self, tile: u64, units: &[usize]) -> Self {
        self.tile_units.insert(tile, units.iter().map(|&unit| UnitHandle::fixture(unit)).collect());
        self
    }

    pub fn float(mut self, op: i32, f: [f32; 4]) -> Self {
        self.floats.insert(op, f);
        self
    }
    pub fn ops(&self) -> Vec<i32> {
        self.log.iter().map(|e| e.0).collect()
    }
    pub fn args(&self, op: i32) -> Vec<(u64, i64, i64)> {
        self.log.iter().filter(|e| e.0 == op).map(|e| (e.1, e.2, e.3)).collect()
    }
}

impl crate::units::uc_body::PlacementHost for Mock {
    fn place_death_class(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) {
        self.death_calls.push((UnitClassHandle::opt_u64(class), UnitHandle::opt_u64(unit)));
    }
    fn spawn_at(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        m: [[f32; 4]; 4],
        player: i32,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.spawn_points.push((UnitClassHandle::opt_u64(class), UnitHandle::opt_u64(creator), m, player));
        UnitHandle::from_u64(self.new_unit)
    }
    fn allocate_unit(
        &mut self,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        placement: Placement,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.allocations.push((UnitClassHandle::opt_u64(class), PlayerHandle::opt_u64(player), placement));
        UnitHandle::from_u64(self.new_unit)
    }
    fn move_unit_to(
        &mut self,
        unit: Option<UnitHandle>,
        xy: [i32; 2],
        _sim_world: &mut crate::World,
    ) -> Option<UnitClassHandle> {
        self.moves.push((UnitHandle::opt_u64(unit), xy));
        UnitClassHandle::from_u64(self.class_by_unit.get(&UnitHandle::opt_u64(unit)).copied().unwrap_or_default())
    }
    fn update_unit_tile(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], _sim_world: &mut crate::World) {
        self.tile_updates.push((UnitHandle::opt_u64(unit), self.edits.len(), [m[0][3], m[1][3], m[2][3]]));
    }
    fn level_ground(
        &mut self,
        _class: Option<UnitClassHandle>,
        _map: Option<crate::ids::MapHandle>,
        _xy: [i32; 2],
        height: &mut f32,
        _sim_world: &mut crate::World,
    ) {
        self.levels.push(*height);
        if let Some(z) = self.leveled {
            *height = z;
        }
    }
    fn created(&mut self, class: Option<UnitClassHandle>, event: CreationEvent, sim_world: &mut crate::World) {
        if let CreationEvent::Settle { complex, orientation } = event {
            if self.class_profile(class, sim_world).reaches_planet() {
                self.set_land_planet(complex);
            }
            if let Some(orientation) = orientation {
                self.edit_unit(complex, UnitEdit::Orientation(orientation), sim_world);
            }
            return;
        }
        self.notices.push(event);
    }
    fn placement_world(
        &mut self,
        class: Option<UnitClassHandle>,
        _: usize,
        site: PlacementSite<'_>,
        sim_world: &mut crate::World,
    ) -> crate::units::uc_body::PlacementWorld {
        let profile = self.class_profile(class, sim_world);
        match site {
            PlacementSite::TileCenter(center) if profile.needs_transform() => {
                *center = self.project_ground(None, *center)
            }
            PlacementSite::Building(tile, point) => {
                *point = crate::units::ucb_release::building_site(profile.unit_type, tile, |center| {
                    (self.tile_at(tile) != 0).then(|| self.project_ground(None, center))
                });
            }
            PlacementSite::Mine(tile, height) => *height = self.ground_height_at(tile),
            PlacementSite::Matrix | PlacementSite::TileCenter(_) => {}
        }
        crate::units::uc_body::PlacementWorld { profile, player: self.placed_for, ..Default::default() }
    }
}
impl crate::units::uc_body::TickHost for Mock {
    fn fire_shot(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.fired_shots.push((UnitClassHandle::opt_u64(class), UnitHandle::opt_u64(unit)));
    }
    fn step_physics(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.ticks.push(TickCall::Physics(class, unit));
    }
    fn advance_camouflage(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.ticks.push(TickCall::Camouflage(class, unit));
    }
    fn advance_effects(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.ticks.push(TickCall::Effects(class, unit));
    }
}

impl crate::units::uc_body::TileSpawn for Mock {
    fn spawn_on_tile(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        tile: [i32; 2],
        player: i32,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.spawn_tiles.push((UnitClassHandle::opt_u64(class), UnitHandle::opt_u64(creator), tile, player));
        UnitHandle::from_u64(self.new_unit)
    }
}
impl crate::units::uc_body::UnitActionHost for Mock {
    fn ripple_source(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<super::uc_anim::RippleSource> {
        self.ripple_sources.push(UnitHandle::opt_u64(unit));
        if self.ripple_points.is_empty() || !self.seen_by_current(unit, sim_world) {
            return None;
        }
        let mut model = ee_base::math::types::GeTransformation::IDENTITY;
        self.read_transform(unit, &mut model.m, sim_world);
        let handle = crate::geom::catalog::ModelId::from_raw(1).unwrap();
        let tags = (0..self.ripple_points.len()).map(|idx| (handle, idx as u32)).collect();
        Some(super::uc_anim::RippleSource { model, tags })
    }
    fn ripple_sample(
        &mut self,
        class: Option<UnitClassHandle>,
        _: Option<UnitHandle>,
        model: &ee_base::math::types::GeTransformation,
        (_, index): crate::geom::graphic::Tag,
    ) -> Option<(ee_base::math::types::Ge3DPoint, f32, GraphicEffectId)> {
        use ee_base::math::um::floor;
        let [x, y, z] = self.ripple_points[index as usize];
        let location = model.apply_point(ee_base::math::types::Ge3DPoint::new(x, y, z));
        let ground = self.ground_height_at([floor(location.x) as i32, floor(location.y) as i32]);
        Some((location, ground, GraphicEffectId::from_handle(UnitClassHandle::opt_raw(class))?))
    }

    fn set_land_planet(&mut self, unit: Option<UnitHandle>) {
        self.planet_units.push(UnitHandle::opt_u64(unit));
    }

    fn attack_unit_target(&mut self, _goal: Option<GoalId>) -> Option<UnitHandle> {
        None
    }
    fn sound_parameters(&mut self, _: crate::units::uc_body::UnitSound, _sim_world: &crate::World) -> [f32; 3] {
        self.sound_params
    }
    fn seen_by_current(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.seen_reads.push((self.log.len(), UnitHandle::opt_u64(u)));
        self.visible_to_current
    }
}

impl UcHost for Mock {
    fn begin_dying_animation(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.edit_unit(unit, UnitEdit::PhysicsAction(2), sim_world);
        !self.wall
    }
    fn centre_move(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> super::uc_create::CentreMove {
        use super::uc_create::CentreMove;
        if self.current_goal(unit, sim_world).is_none() {
            self.edit_unit(unit, UnitEdit::PhysicsAction(0), sim_world);
            self.drop_unit_path(unit);
            let [x, y] = self.tile_coords(unit, sim_world).map(|v| v as f32 + 0.5);
            return CentreMove::Assign(self.new_location([x, y, self.flying.unwrap_or(self.elevation)], sim_world));
        }
        let (edit, pose) = super::uc_create::centre_pose(
            self.tile_coords(unit, sim_world),
            self.physical_position(unit, sim_world),
            0.25,
        );
        self.edit_unit(unit, edit, sim_world);
        CentreMove::Step(pose)
    }
    fn launch_projectile(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        location: [f32; 3],
        _sim_world: &mut crate::World,
    ) {
        self.launches.push((self.edits.len(), UnitClassHandle::opt_u64(class), UnitHandle::opt_u64(unit), location));
    }
    fn tile_is_free(&mut self, xy: [i32; 2], _sim_world: &crate::World) -> bool {
        if self.tile_at(xy) == 0 || !super::uc_rest::free_terrain(self.rest.terrain) {
            return false;
        }
        self.rest.edges.push(xy);
        true
    }

    fn next_part(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.next_parts.get(&UnitHandle::opt_u64(unit)).copied().unwrap_or_default())
    }
    fn previous_part(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.previous_parts.get(&UnitHandle::opt_u64(unit)).copied().unwrap_or_default())
    }
    fn set_projectile_owner(&mut self, shot: Option<UnitHandle>, owner: Option<UnitHandle>) {
        self.owners.push((UnitHandle::opt_u64(shot), UnitHandle::opt_u64(owner)));
    }
    fn assign_unit_goal(&mut self, unit: Option<UnitHandle>, goal: GoalId, _sim_world: &mut crate::World) {
        self.assigned.push((UnitHandle::opt_u64(unit), goal));
    }
    fn ground_attack(&mut self, location: [f32; 3]) -> GoalId {
        self.attacks.push(location);
        GoalId::fixture(77)
    }

    fn unit_audio(&self, _: Option<UnitHandle>) -> crate::units::audio::UnitAudio {
        Default::default()
    }
    fn model_sounds(&self, _: Option<UnitHandle>, _: Option<usize>) -> [Option<crate::ids::SoundObjectHandle>; 2] {
        [None; 2]
    }

    fn drop_unit_path(&mut self, unit: Option<UnitHandle>) {
        self.path_drops.push((UnitHandle::opt_u64(unit), self.log.len(), self.edits.len()));
    }
    fn cinematic(&self) -> bool {
        self.in_cinematic
    }
    fn idle_draw(&mut self) -> f32 {
        self.animation_random.generate()
    }
    fn animation_clock(
        &mut self,
        _: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        input: &mut crate::units::animate::EeUnitsAnimateIn,
        sim_world: &crate::World,
    ) {
        input.tick_ms = self.tick_ms() as u32;
        input.time = self.animation_time;
        input.frame = self.animation_frame(unit, sim_world);
        if !input.paused && input.speed_scaled {
            input.velocity = self.unit_velocity(unit, sim_world);
            (input.max_velocity, input.yaw_velocity, input.max_angular_velocity) = self.animation_speeds;
        }
    }
    fn fires_over_walls(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.fires_over_walls
    }
    fn animation_progress(&mut self, _: Option<UnitHandle>) -> (u32, bool, u32) {
        (self.animation_state, self.animation_paused, self.frame)
    }
    fn animation_frame(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> u32 {
        self.frame
    }
    fn foundation(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.foundation_reads.push(UnitHandle::opt_u64(unit));
        false
    }

    fn advance_orbitals(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.ticks.push(TickCall::Orbitals(unit));
    }

    fn regenerate_power(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) {
        self.building.power = Some((class, unit));
    }
    fn advance_rot(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.ticks.push(TickCall::Rot(unit));
        self.rot_time
    }
    fn decay_resources(&mut self, unit: Option<UnitHandle>) {
        self.ticks.push(TickCall::Resources(unit));
    }
    fn advance_combat_timers(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.ticks.push(TickCall::CombatTimers(unit));
        self.timers_at = self.log.len();
    }
    fn projectile_class(
        &mut self,
        _: Option<UnitClassHandle>,
        _sim_world: &mut crate::World,
    ) -> Option<UnitClassHandle> {
        self.projectile
    }
    fn launch_site(
        &mut self,
        _: Option<UnitHandle>,
        tile: [i32; 2],
        point: [f32; 3],
        _: bool,
    ) -> ([i32; 2], super::uc_create::SpecialShot) {
        let tile = if self.tile_at(tile) != 0 {
            tile
        } else {
            self.projections_to_tile.push(point);
            [0, 0]
        };
        (tile, super::uc_create::SpecialShot::Ordinary)
    }
    fn turn_mounts(
        &mut self,
        unit: Option<UnitHandle>,
        mut input: super::turret::EeUnitsTurretsIn,
        sim_world: &mut crate::World,
    ) {
        input.alive = self.living(unit, sim_world);
        if !input.aim && !input.alive {
            return;
        }
        input.turn_rate = self.turret_rate;
        input.tick_seconds = self.clock.seconds;
        self.read_transform(unit, &mut input.location, sim_world);
        self.turret_models.push(UnitHandle::opt_u64(unit));
        let mut parts: Vec<_> = self
            .turret_angles
            .iter()
            .map(|&angle| super::turret::EeUnitsTurretPart { angle, ..Default::default() })
            .collect();
        super::turret::turn_turrets(&input, &mut parts);
        for (index, part) in parts.iter().enumerate() {
            self.turret_reads.push(index);
            if self.turret_angles[index] != part.angle {
                self.edit_unit(unit, UnitEdit::TurretAngle(index, part.angle), sim_world);
            }
        }
    }
    fn attack_animation(&mut self, unit: Option<UnitHandle>) -> crate::units::animate::EeUnitsAnimateIn {
        let mut frames = crate::units::animate::EeUnitsAnimateIn { state: self.attack_frame, ..Default::default() };
        self.animation_model(unit, &mut frames);
        frames
    }

    fn initialize_health(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.edit_unit(unit, UnitEdit::HealDelayFrom(class), sim_world);
        self.restored.push(UnitHandle::opt_u64(unit));
    }
    fn initialize_loadout(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.edit_unit(unit, UnitEdit::RememberMaxHitPoints, sim_world);
        self.edit_unit(unit, UnitEdit::Velocity(0.), sim_world);
        self.edit_unit(unit, UnitEdit::LoadoutFrom(class), sim_world);
    }
    fn living(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.life_reads.push(UnitHandle::opt_u64(unit));
        self.life.pop_front().unwrap_or(false)
    }
    fn sound_schedule(&self, _: Option<UnitHandle>) -> Option<crate::units::uc_body::SoundSchedule> {
        None
    }
    fn instant_build(&self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.instant
    }
    fn production_time(&self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> i32 {
        self.production
    }
    fn play_animation(&mut self, unit: Option<UnitHandle>, animation: u32, _sim_world: &mut crate::World) {
        self.animations.push((UnitHandle::opt_u64(unit), animation));
    }

    fn unit_player_id(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> u32 {
        self.owner_id
    }
    fn stop_unit_effect(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.stopped_effects.push(UnitHandle::opt_u64(unit))
    }
    fn unit_command(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> EEUnitActionID {
        self.command_reads.push((UnitHandle::opt_u64(unit), self.log.len()));
        self.command
    }
    fn tick_ms(&mut self) -> i32 {
        self.clock.ms
    }

    fn advance_trail(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.trail_reads.push(UnitHandle::opt_u64(unit));
        if self.trail <= 0 {
            return false;
        }
        let left = super::uc_body::trail_remaining(self.trail, self.clock.ms);
        self.edit_unit(unit, UnitEdit::TrailTimer(left), sim_world);
        true
    }
    fn emit_trail(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> Option<i32> {
        self.trail_emissions.push((UnitClassHandle::opt_u64(class), UnitHandle::opt_u64(unit), self.edits.len()));
        Some(self.trail_duration)
    }
    fn ripple_step(
        &mut self,
        _: Option<UnitClassHandle>,
        unit: crate::units::rec::UnitRef,
        projectile: bool,
        sim_world: &crate::World,
    ) -> Option<crate::units::uc_anim::RippleStep> {
        use crate::units::uc_anim::RippleStep;
        if projectile || self.current_tile == 0 || !RippleStep::water(self.terrain) {
            return None;
        }
        self.wake_reads.push(UnitHandle::opt_u64(unit.handle));
        Some(RippleStep {
            timer: self.wake,
            rate: self.group_inverse.unwrap_or(0.25) * self.unit_velocity(unit.handle, sim_world),
            interval: self.ripple_interval,
            tick: self.clock.ms,
        })
    }
    fn emit_ripple(&mut self, graphic: GraphicEffectId, at: &ee_base::math::types::GeTransformation) {
        self.ripple_emissions.push((graphic, [at.m[0][3], at.m[1][3], at.m[2][3]]));
    }
    fn unit_velocity(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> f32 {
        self.velocity_reads.push(UnitHandle::opt_u64(unit));
        self.velocity
    }
    fn assign_projectile_goal(
        &mut self,
        shot: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        let complex = self.complex_handle(shot, sim_world);
        let goal = if target.is_some() { self.attack_goal.unwrap() } else { self.ground_attack(point) };
        self.assign_unit_goal(complex, goal, sim_world);
    }
    fn death_sound(&mut self, _: Option<UnitHandle>) -> Option<crate::units::audio::Cue> {
        (self.death_audio != 0).then(|| crate::units::audio::Cue::mock(self.death_audio))
    }
    fn play_death_sound(
        &mut self,
        sound: crate::units::audio::Cue,
        parameters: [f32; 3],
        _sim_world: &mut crate::World,
    ) {
        self.sounds_played.push((sound.handle.raw_u64(), parameters));
    }
    fn new_location(&mut self, p: [f32; 3], _sim_world: &mut crate::World) -> GoalId {
        self.locations_3d.push(p);
        self.forced_move.unwrap()
    }
    fn is_land_building(&mut self, _: Option<UnitClassHandle>, _sim_world: &crate::World) -> bool {
        false
    }

    fn attach_effect(
        &mut self,
        unit: Option<UnitHandle>,
        effect: GraphicEffectId,
        keep: bool,
        _sim_world: &mut crate::World,
    ) {
        self.notices.push(CreationEvent::Attach { unit, effect, keep });
    }

    fn project_ground(&mut self, _map: Option<crate::ids::MapHandle>, point: [f32; 3]) -> [f32; 3] {
        self.projections.push(point);
        self.projected.unwrap_or(point)
    }

    fn world_position(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> [f32; 3] {
        self.position_reads.push((self.log.len(), UnitHandle::opt_u64(unit)));
        self.position
    }
    fn physical_position(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> [f32; 3] {
        self.physical_reads.push(UnitHandle::opt_u64(unit));
        self.physical
    }
    fn unit_tile(&mut self, _unit: Option<UnitHandle>) -> u64 {
        self.current_tile
    }
    fn on_map(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.tile_coords(unit, sim_world)[0] != -10000
    }
    fn tile_coords(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> [i32; 2] {
        self.coord_reads.push(UnitHandle::opt_u64(unit));
        self.coords
    }
    fn class_by_type(
        &mut self,
        unit_type: ClassId,
        _sim_world: &mut crate::World,
    ) -> (Option<UnitClassHandle>, crate::units::uc_create::ClassProfile) {
        self.class_queries.push(unit_type);
        (None, self.creation)
    }
    fn class_of_unit(&mut self, unit: Option<UnitHandle>) -> Option<UnitClassHandle> {
        UnitClassHandle::from_u64(self.class_by_unit.get(&UnitHandle::opt_u64(unit)).copied().unwrap_or_default())
    }
    fn passenger_count(&self, _: Option<UnitHandle>, _sim_world: &crate::World) -> u32 {
        self.passengers
    }
    fn unit_ground_height(&mut self, _: Option<UnitHandle>) -> f32 {
        self.elevation
    }
    fn tile_at(&mut self, xy: [i32; 2]) -> u64 {
        self.tile_queries.push(xy);
        self.tile_results.pop_front().unwrap_or(self.tile_answer)
    }

    fn apply_transform(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], _sim_world: &mut crate::World) {
        self.transform_writes.push((self.log.len(), UnitHandle::opt_u64(unit), m[2][3]));
    }
    fn read_transform(&mut self, unit: Option<UnitHandle>, _: &mut [[f32; 4]; 4], _sim_world: &crate::World) {
        self.transform_reads.push((UnitHandle::opt_u64(unit), self.log.len(), self.edits.len()));
    }
    fn queued_goal_at(
        &mut self,
        _: Option<UnitHandle>,
        _: (usize, usize),
        _sim_world: &mut crate::World,
    ) -> Option<Option<GoalId>> {
        None
    }
    fn first_queued_goal(
        &mut self,
        unit: Option<UnitHandle>,
        queue: usize,
        _sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        self.queue_reads.push((UnitHandle::opt_u64(unit), queue));
        self.first_goal
    }

    fn read_goal_location(&mut self, _goal: Option<GoalId>, point: &mut [f32; 3], _sim_world: &mut crate::World) {
        if let Some(p) = self.goal_location {
            *point = p;
        }
    }

    fn ground_location(
        &mut self,
        class: Option<UnitClassHandle>,
        map: Option<crate::ids::MapHandle>,
        at: &mut [f32; 3],
        _sim_world: &crate::World,
    ) {
        if map.is_some() {
            *at = self.project_ground(map, *at);
        }
        self.ground_calls.push((UnitClassHandle::opt_u64(class), *at));
        if let Some(p) = self.grounded {
            *at = p;
        }
    }
    fn new_location_2d(&mut self, xy: [f32; 2], _sim_world: &mut crate::World) -> GoalId {
        self.locations_2d.push(xy);
        self.new_goal_2d.unwrap()
    }
    fn start_unit_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, _sim_world: &mut crate::World) {
        self.action_at = self.log.len();
        self.start_actions.push((UnitHandle::opt_u64(unit), action));
    }
    fn class_action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.class_actions.push((
            UnitClassHandle::opt_u64(class),
            UnitHandle::opt_u64(unit),
            self.log.len(),
            self.edits.len(),
        ));
    }
    fn unit_action_changed(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.changed_actions.push(UnitHandle::opt_u64(unit))
    }
    fn unit_type_id(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> ClassId {
        self.creation.unit_type
    }
    fn paratrooper_bomber(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        false
    }

    fn goal_suits(&mut self, _: Option<GoalId>, _: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        self.copied_goal.is_some()
    }
    fn clone_goal(&mut self, _: Option<GoalId>, _sim_world: &mut crate::World) -> Option<GoalId> {
        self.copied_goal
    }
    fn queue_goal(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, _sim_world: &mut crate::World) {
        self.goals_queued.push((UnitHandle::opt_u64(unit), goal))
    }
    fn clear_goal_queue(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.goal_cleared.push(UnitHandle::opt_u64(unit))
    }
    fn complex_handle(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        self.complex_reads.push(UnitHandle::opt_u64(unit));
        UnitHandle::from_u64(self.linked_unit)
    }
    fn current_goal(&mut self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<GoalId> {
        self.shots.events.push(crate::units::ucs_shots::fixture::Event::Goal);
        self.goal_handle
    }
    fn goal_type(&mut self, goal: Option<GoalId>, _sim_world: &crate::World) -> Option<EEUnitGoalKind> {
        self.goal_queries.push(goal);
        self.goal_kind
    }
    fn set_unit_hit_points(&mut self, unit: Option<UnitHandle>, hit_points: i32, _sim_world: &mut crate::World) {
        self.health_changes.push((UnitHandle::opt_u64(unit), hit_points));
    }
    fn finish_regeneration(
        &mut self,
        unit: Option<UnitHandle>,
        timer: i32,
        healed: bool,
        sim_world: &mut crate::World,
    ) {
        if healed && self.selected_unit == Some(UnitHandle::opt_u64(unit)) {
            self.panel_resets += 1;
        }
        self.edit_unit(unit, UnitEdit::RegenerationTimer(timer), sim_world);
    }
    fn regeneration_input(
        &mut self,
        unit: Option<UnitHandle>,
        garrison: bool,
        sim_world: &crate::World,
    ) -> Option<(crate::combat::EeCombatRegenerateIn, FormulaTrace)> {
        if (garrison && (self.healing.healing == 0 || self.passenger_count(unit, sim_world) == 0)) || self.cinematic() {
            return None;
        }
        self.regeneration_reads.push(UnitHandle::opt_u64(unit));
        Some((self.regeneration, Default::default()))
    }
    fn healing_input(
        &mut self,
        scan: &mut crate::units::uc_body::GarrisonScan,
        sim_world: &crate::World,
    ) -> Option<(Option<UnitHandle>, crate::combat::EeCombatHealIn)> {
        scan.remaining(self.passenger_count(scan.carrier, sim_world)).find_map(|index| {
            let unit = self.garrison.get(index as usize).copied().flatten()?;
            Some((Some(unit), self.healing))
        })
    }

    fn animation_model(&mut self, unit: Option<UnitHandle>, input: &mut crate::units::animate::EeUnitsAnimateIn) {
        self.model_reads.push((UnitHandle::opt_u64(unit), input.state));
        if let Some(frames) = self.animation_models.get(&input.state) {
            *input = crate::units::animate::EeUnitsAnimateIn { state: input.state, paused: input.paused, ..*frames };
        }
    }
    fn class_profile(
        &mut self,
        class: Option<UnitClassHandle>,
        _sim_world: &crate::World,
    ) -> crate::units::uc_create::ClassProfile {
        self.creation_reads.push((self.log.len(), UnitClassHandle::opt_u64(class)));
        self.creation
    }
    fn terrain_tilt(
        &mut self,
        map: Option<crate::ids::MapHandle>,
        _location: &ee_base::math::types::GeTransformation,
        axis: crate::terrain::ground::SlopeAxis,
        _sim_world: &crate::World,
    ) -> f32 {
        use crate::terrain::ground::SlopeAxis;
        match axis {
            SlopeAxis::Pitch => self.pitch_maps.push(map),
            SlopeAxis::Roll => self.roll_maps.push(map),
        }
        0.
    }

    fn edit_unit(
        &mut self,
        unit: impl Into<crate::units::rec::UnitRef>,
        edit: UnitEdit,
        _sim_world: &mut crate::World,
    ) {
        let unit = unit.into().handle;
        self.edits.push((self.log.len(), UnitHandle::opt_u64(unit), edit));
    }

    fn snapshot_units(&mut self, tile: u64) -> Vec<UnitHandle> {
        self.tile_units.get(&tile).cloned().unwrap_or_default()
    }

    fn capture_formula(&mut self, _trace: FormulaTrace, record: crate::combat::captured::UnitCapture<'_>) {
        use crate::combat::captured::UnitCapture;
        match record {
            UnitCapture::Launch { tag, .. } => self.launch_tags.push(u64::from(tag)),
            UnitCapture::Impact { water, .. } => {
                self.shots.events.push(crate::units::ucs_shots::fixture::Event::Capture(water))
            }
            UnitCapture::CanConvert { input, output } => self.conversion_records.push((*input, *output)),
        }
    }
}

impl UcRust for Mock {
    fn find_placement(&mut self, p: &FindPlacement, m: &mut [[f32; 4]; 4], _sim_world: &crate::World) -> bool {
        self.placements.push(*p);
        m[2][3] = -1.0;
        self.placement
    }
}

impl crate::units::uc_create::EscapeHost for Mock {
    fn escape_point(&mut self, _unit: Option<UnitHandle>) -> Option<[f32; 2]> {
        if self.computer {
            self.escape
        } else {
            None
        }
    }
}

impl crate::units::uc_create::FarmHost for Mock {
    fn farm_type(&mut self, _: Option<PlayerHandle>) -> Option<ClassId> {
        self.farm
    }
    fn farm_owner(&mut self, _: Option<PlayerHandle>, _: Option<UnitClassHandle>) -> Option<u32> {
        self.farm.map(|_| 0)
    }
    fn block_takes(
        &mut self,
        _player: Option<PlayerHandle>,
        _unit_type: ClassId,
        _at: [i32; 2],
        _size: i32,
        _sim_world: &crate::World,
    ) -> bool {
        self.takes
    }
}
impl UcCreateRust for Mock {
    fn prepare_launch(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        prefer_turret: bool,
        sim_world: &mut crate::World,
    ) -> super::uc_create::LaunchSource {
        if let Some(index) = self.turret.filter(|_| prefer_turret).map(|index| index as usize) {
            let mut location = ee_base::math::types::GeTransformation::IDENTITY;
            self.read_transform(unit, &mut location.m, sim_world);
            self.turret_reads.push(index);
            return super::uc_create::TurretLaunch {
                chain: self.launch_tag.take(),
                location,
                scale: 0.,
                yaw: self.turret_angles.get(index).copied().unwrap_or_default(),
                trace: Default::default(),
            }
            .into_source();
        }
        self.tag_reads.push(UnitHandle::opt_u64(unit));
        let projectile = self.projectile_class(class, sim_world);
        let unit_type = self.unit_type_id(unit, sim_world);
        let has_special = self.class_profile(class, sim_world).special_attack;
        let tag = 0;
        let building = self.class_profile(class, sim_world).category == EEUnitCategory::kUnitCategoryBuilding;
        let bomb = projectile.is_some()
            && self.class_profile(projectile, sim_world).category == EEUnitCategory::kUnitCategoryBomb;
        let mut location = ee_base::math::types::GeTransformation::IDENTITY;
        self.read_transform(unit, &mut location.m, sim_world);
        super::uc_create::Shot {
            projectile,
            unit_type,
            special: false,
            has_special,
            tag,
            building,
            bomb,
            location,
            scale: 0.,
        }
        .prepare(self.weapon_count.unwrap_or_default(), Default::default(), |_| self.launch_tag.take())
    }
    fn inherit_motion(
        &mut self,
        unit: Option<UnitHandle>,
        shot: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let velocity = self.unit_velocity(unit, sim_world);
        let complex = self.complex_handle(shot, sim_world);
        self.edit_unit(complex, UnitEdit::Velocity(velocity), sim_world);
        let here = self.physical_position(unit, sim_world);
        let complex = self.complex_handle(shot, sim_world);
        self.edit_unit(complex, UnitEdit::Height(here[2]), sim_world);
        complex
    }
}
