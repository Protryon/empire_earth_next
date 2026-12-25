//! Unit-class behavior. Unit and class handles identify live records. Host reads return
//! owned values so the world borrow ends before actions, sounds or effects run.

mod edits;
mod host;

use crate::combat::captured::FormulaTrace;
use crate::game_ids::ResourceType;
use crate::ids::{ClassId, GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
#[cfg(test)]
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::rec::UnitRef;
use crate::world::effects::{EffectCreated, EffectHandle, EffectPlace, EffectRequest};
use crate::world::graphic_effects::GraphicEffectId;

use edits::emit_trail_if_due;
pub(super) use edits::ready_placed_unit;
#[cfg(test)]
pub(super) use edits::trail_remaining;
pub use edits::{EditTarget, UnitEdit};
pub use host::{UcHost, UnitActionHost};

/// The effect kinds `Heal` draws between the healer and its target, and those it puts on the target.
const HEAL_BETWEEN_KINDS: [u32; 5] = [0x14, 0x16, 0x21, 0x26, 0x40];
const HEAL_ON_TARGET_KINDS: [u32; 24] = [
    2, 3, 4, 5, 6, 7, 8, 9, 0xa, 0xd, 0xe, 0xf, 0x10, 0x12, 0x1e, 0x23, 0x24, 0x27, 0x28, 0x29, 0x2b, 0x2c, 0x3a, 0x3b,
];

/// Immutable inputs used before the first physics or production callback.
/// Later statements must re-read any state those callbacks can change.
#[derive(Clone, Copy, Default)]
pub struct UnitTick {
    pub(super) frame: u32,
    pub(super) on_map: bool,
    alive: bool,
    disabled: bool,
    standing_foundation: bool,
}

/// Armed buildings skip living disabled units and standing foundations.
/// Animal and priest ticks instead record health before entering physics.
#[derive(Clone, Copy)]
pub enum TickStart {
    Armed,
    RememberHealth,
}

#[derive(Clone, Copy)]
pub enum CommandTick {
    Priest { class: Option<UnitClassHandle> },
    Body,
    BodyOrResources,
}

impl super::step::UnitStep<'_> {
    fn start_tick(self, class: Option<UnitClassHandle>, start: TickStart) -> Option<(u32, bool)> {
        let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else {
            // Missing rows previously read frame zero and tile [0, 0].
            // Only the dispatch class can then rule out physics.
            let missing = UnitTick { on_map: true, ..Default::default() };
            return Some((missing.frame, missing.physics(self.world, class)));
        };
        let tick = match start {
            TickStart::Armed => {
                let tick = UnitTick::read(unit);
                if tick.skip_armed() {
                    return None;
                }
                tick
            }
            TickStart::RememberHealth => UnitTick::read_and_remember(unit),
        };
        Some((tick.frame, tick.physics(self.world, class)))
    }
}

/// A tick either skips the building, leaves it running, or expires an order.
/// Expiry must leave the timer visible to research and creation callbacks.
pub enum ProductionTick<T = Option<Option<UnitClassHandle>>> {
    Disabled,
    Running,
    Expired(T),
}

fn remaining_production(time: i32, tick: i32, instant: bool) -> Option<i32> {
    let left = time.wrapping_sub(if tick == 0 { 1 } else { tick });
    (!instant && left > 0).then_some(left)
}

impl ProductionTick<super::tech_cases::CompletionPlan> {
    fn begin(world: &mut crate::World, unit: Option<UnitHandle>) -> Self {
        let Some(u) = world.units().get_by_handle(unit) else { return Self::Running };
        if u.unit.hit_points <= 0 {
            return Self::Running;
        }
        if u.complex.is_disabled {
            return Self::Disabled;
        }
        let time = u.complex.production_time;
        if time <= 0 || world.in_cinematic() {
            return Self::Running;
        }
        let tick = world.unit_clock().map_or(0, |p| p.tick_time_ms);
        let instant = u.rts.player.and_then(|id| world.player(id)).is_some_and(|p| p.fields.instant_build);
        if let Some(left) = remaining_production(time, tick, instant) {
            UnitEdit::ProductionTime(left).apply_in(world, unit);
            Self::Running
        } else {
            let plan = unit.and_then(|unit| super::tech_cases::Completion::Queued.plan(world, unit));
            Self::Expired(plan.unwrap_or_default())
        }
    }
}

impl UnitTick {
    fn physics(self, world: &crate::World, class: Option<UnitClassHandle>) -> bool {
        self.on_map && world.unit_classes().by_handle(class).is_some_and(|c| c.links.physics_model.is_some())
    }

    pub(super) fn read(u: &crate::world::Unit) -> Self {
        let cx = &u.complex;
        let complex = u.rts.object_kind.is_complex();
        Self {
            frame: u.physical_model.frame,
            on_map: u.rts.tile_xy.is_some(),
            alive: u.unit.hit_points > 0,
            disabled: cx.is_disabled,
            standing_foundation: complex && cx.is_foundation && cx.current_physics_action != 2,
        }
    }
    pub(super) fn read_and_remember(u: &mut crate::world::Unit) -> Self {
        let start = Self::read(u);
        u.complex.last_hit_points = u.unit.hit_points;
        start
    }

    /// Animals and priests sample the frame before recording health. The
    /// physics test uses the dispatch class even when it differs from the unit's.
    pub(super) fn remember(
        h: &mut (impl UcHost + ?Sized),
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (u32, bool) {
        #[cfg(not(test))]
        {
            h.start_tick(class, unit, TickStart::RememberHealth, sim_world).unwrap_or_default()
        }
        #[cfg(test)]
        {
            let frame = h.animation_frame(unit, sim_world);
            h.edit_unit(unit, UnitEdit::RememberHitPoints, sim_world);
            (frame, h.class_profile(class, sim_world).physics && h.on_map(unit, sim_world))
        }
    }

    pub(super) fn skip_armed(self) -> bool {
        self.alive && (self.disabled || self.standing_foundation)
    }
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TickCall {
    Physics(Option<UnitClassHandle>, Option<UnitHandle>),
    Orbitals(Option<UnitHandle>),
    Camouflage(Option<UnitClassHandle>, Option<UnitHandle>),
    Effects(Option<UnitClassHandle>, Option<UnitHandle>),
    Rot(Option<UnitHandle>),
    Resources(Option<UnitHandle>),
    CombatTimers(Option<UnitHandle>),
}

/// A dying unit's owner launches the spawn at its container, or at itself.
pub struct DeathSpawn {
    pub class: UnitClassHandle,
    pub owner: Option<crate::ids::PlayerId>,
    pub position: [f32; 3],
    pub tile: [i32; 2],
}

/// A positional sound, with the initiating class retained for virtual sound projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnitSound {
    pub class: Option<UnitClassHandle>,
    pub unit: Option<UnitHandle>,
    pub sound: crate::ids::SoundObjectHandle,
}

/// Placement owns its inputs. Terrain edits resolve the published map again
/// after any slope capture or creation callback.
#[derive(Default)]
pub struct PlacementWorld {
    pub(super) map: Option<crate::ids::MapHandle>,
    pub player: Option<PlayerHandle>,
    pub land_building: bool,
    pub(super) profile: super::uc_create::ClassProfile,
}

struct PlacementForClass(Option<UnitClassHandle>);

impl super::player::PlayerQuery for PlacementForClass {
    type Output = PlacementWorld;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> PlacementWorld {
        // A pending class can suppress button checks. Construction itself
        // still needs a registered profile, as does the class media lookup.
        let land_building = world
            .unit_classes()
            .by_handle_or_pending(self.0)
            .is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.category));
        let profile = super::uc_create::ClassProfile::in_world(world, self.0).unwrap_or_default();
        let map = super::rec::order_map(world).and_then(|map| map.key());
        PlacementWorld { map, player, land_building, profile }
    }
}

#[test]
fn placement_keeps_the_resolved_player_and_pending_class() {
    use super::player::PlayerQuery;
    let mut world = crate::World::new();
    let pending = world.unit_classes_mut().alloc_pending();
    world.unit_classes_mut().by_handle_mut(pending).unwrap().fields.category = EEUnitCategory::kUnitCategoryBuilding;
    let placement = PlacementForClass(Some(pending)).read(&world, Some(PlayerHandle::fixture(71)));
    assert_eq!(placement.player, Some(PlayerHandle::fixture(71)));
    assert!(placement.land_building);
    assert_eq!(placement.map, None);
    assert_eq!(placement.profile.handle, None);
    let handle = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), crate::world::UnitClass::new());
    world.unit_classes_mut().by_handle_mut(handle).unwrap().fields.category = EEUnitCategory::kUnitCategoryBuilding;
    let snapshot = PlacementForClass(Some(handle)).read(&world, Some(PlayerHandle::fixture(71)));
    world.unit_classes_mut().by_handle_mut(handle).unwrap().fields.category = EEUnitCategory::kUnitCategoryResource;
    assert_eq!(snapshot.profile.category, EEUnitCategory::kUnitCategoryBuilding);
    assert_eq!(
        PlacementForClass(Some(handle)).read(&world, Some(PlayerHandle::fixture(71))).profile.category,
        EEUnitCategory::kUnitCategoryResource
    );
}

/// The passenger count is fixed after the timer capture. The occupants are
/// resolved again after each heal, which can run other gameplay callbacks.
pub struct GarrisonScan {
    pub(super) carrier: Option<UnitHandle>,
    slots: Option<core::ops::Range<u32>>,
}

impl GarrisonScan {
    pub(super) fn new(carrier: Option<UnitHandle>) -> Self {
        Self { carrier, slots: None }
    }

    pub(super) fn remaining(&mut self, count: u32) -> &mut core::ops::Range<u32> {
        self.slots.get_or_insert(0..count)
    }

    pub(super) fn finished(&self) -> bool {
        self.slots.as_ref().is_some_and(|r| r.is_empty())
    }

    pub(super) fn next_in(
        &mut self,
        w: &crate::World,
        unit: Option<UnitHandle>,
    ) -> Option<(Option<UnitHandle>, crate::combat::EeCombatHealIn)> {
        let u = crate::units::rec::unit_in(w, unit)?;
        let healer_stats = w.upgrade(u.unit.stats)?;
        self.remaining(u.complex.cargo.len() as u32).find_map(|index| {
            let target = w.units().get((*u.complex.cargo.get(index as usize)?)?)?;
            let target_stats = w.upgrade(target.unit.stats)?;
            Some((
                target.key(),
                crate::combat::EeCombatHealIn {
                    hit_points: target.unit.hit_points,
                    healing: healer_stats.fields.healing_points,
                    max_hit_points: target_stats.fields.max_hit_points,
                },
            ))
        })
    }
}

/// A published map has to match the installed one. Before publication,
/// use the active map, as the original tile lookup did.
pub(super) fn placement_tile(
    world: &crate::World,
    [x, y]: [i32; 2],
) -> Option<(&crate::world::Map, &crate::world::Tile)> {
    use super::rec::MapSource;
    let handle = MapSource::Published.select(world).and_then(|m| m.key());
    let map = MapSource::Active(handle).select(world)?;
    Some((map, map.tile(x.into(), y.into())?))
}

/// Check the computed launch tile before consulting the order terrain.
/// A valid tile from the installed map works even before publication.
pub(super) fn launch_tile_in(world: &crate::World, tile: [i32; 2], point: [f32; 3]) -> [i32; 2] {
    if placement_tile(world, tile).is_some() {
        return tile;
    }
    let map = super::rec::MapSource::Order.select(world).expect("terrain map");
    let (_, x, y) = crate::terrain::ground::closest_tile_in(map, point);
    [x, y]
}

/// Snapshot the physical frame only on ticks requiring a visibility test.
struct SoundView {
    models: std::sync::Arc<crate::geom::catalog::ModelCatalog>,
    location: ee_base::math::types::GeTransformation,
    scale: f32,
    model: Option<crate::geom::catalog::ModelId>,
    frame: u32,
    built: Option<crate::world::unit::ModelVolumes>,
}

impl SoundView {
    fn read(world: &crate::World, model: &crate::world::UnitPhysicalModel) -> Self {
        Self {
            models: world.graphics().models().clone(),
            location: model.location,
            scale: model.scale,
            model: model.model,
            frame: model.frame,
            built: model.built_volumes(),
        }
    }

    fn visible(&self, (viewport, ortho): &(crate::geom::viewport::GeViewport, bool)) -> bool {
        use crate::geom::visibility::{frame_visible, volumes_visible};
        match &self.built {
            Some(volumes) => volumes_visible(&self.location, self.scale, volumes, viewport, *ortho),
            None => self
                .model
                .and_then(|id| self.models.info(id))
                .is_some_and(|info| frame_visible(&self.location, self.scale, info, self.frame, viewport, *ortho)),
        }
    }
}

/// Off-screen voices only need the slower update. Do not query the camera
/// on a full refresh tick or when this unit has no work.
fn refresh_due(id: u32, tick: u32, visible: impl FnOnce() -> bool) -> bool {
    refresh_phase(id, tick) && (id % 21 == tick % 21 || visible())
}

/// The ticks on which a visible unit's voice is refreshed.
fn refresh_phase(id: u32, tick: u32) -> bool {
    id % 3 == tick % 3
}

fn scheduled_sound(world: &crate::World, unit: UnitRef) -> Option<crate::ids::SoundObjectHandle> {
    let u = unit.get_in(world.units())?;
    let current = u.complex.sound.filter(|_| !world.shared.sounds.unheard())?;
    let tick = world.simulation_clock().map_or(0, |p| p.num_ticks_done);
    if !refresh_phase(u.rts.unit_id, tick) {
        return None;
    }
    let audio = super::audio::UnitAudio::of_sound(world, Some(current));
    let sample = audio.sample()?;
    if !refresh_due(u.rts.unit_id, tick, || SoundView::read(world, &u.physical_model).visible(&world.camera.game)) {
        return None;
    }
    let class = u.unit.unit_class.and_then(|id| world.class(id));
    let graphic = super::uu_body::linked_graphic(world, u, class);
    let sounds = world.graphics().part(graphic, u.complex.animation as usize, crate::geom::graphic::Tags::Count).sounds;
    sounds.into_iter().flatten().find(|&s| audio.catalog.sample_id(s).unwrap_or(u32::MAX) == sample)
}

fn refresh_voice(world: &mut crate::World, unit: UnitRef, class: Option<UnitClassHandle>) -> bool {
    let Some(sound) = scheduled_sound(world, unit) else { return false };
    let params = super::uck_dispatch::SpatialSound::read(
        world,
        unit.handle,
        crate::units::unit_queries::DispatchClass::Given(class),
    )
    .parameters(world, sound);
    super::step::UnitStep::for_tick(world, unit).adjust_sound(params);
    true
}

#[cfg(test)]
pub struct SoundSchedule {
    pub tick: u32,
    pub id: u32,
    pub audio: crate::units::audio::UnitAudio,
}

/// `Heal(unit)`: the healer's path dropped; in range of its heal goal's target, the heal animation and the class's
/// heal effect (between the two or on the target, by the effect's kind), kept as the unit's heal effect.
pub fn heal<H: UnitActionHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::cu_body::ActionAnimation::Heal.play(h.action_owner(), unit, sim_world);
    #[cfg(test)]
    {
        let goal = h.current_goal(unit, sim_world);
        let healing = goal.is_some() && h.goal_type(goal, sim_world) == Some(EEUnitGoalKind::kGoalHealUnit);
        h.drop_unit_path(unit);
        if !healing || !h.can_reach_patient(unit, goal) {
            return;
        }
        h.play_animation(unit, 3, sim_world);
        h.start_heal_effect(unit, goal);
    }
}

fn replacement_heal_effect(created: EffectCreated, old: EffectHandle) -> Option<EffectHandle> {
    (created.result == 0 && created.handle != old).then_some(created.handle)
}

fn heal_request(
    unit: Option<UnitHandle>,
    (graphic_effect, kind): (GraphicEffectId, u32),
    target: impl FnOnce() -> Option<UnitHandle>,
) -> Option<EffectRequest<'static>> {
    let place = if HEAL_BETWEEN_KINDS.contains(&kind) {
        EffectPlace::BetweenUnits { from: unit, to: target() }
    } else if HEAL_ON_TARGET_KINDS.contains(&kind) {
        EffectPlace::Unit { unit: target(), keeps_unit: false, tag_point: 0, goal_index: 0 }
    } else {
        return None;
    };
    Some(EffectRequest { graphic_effect: Some(graphic_effect), place })
}

impl super::step::UnitStep<'_> {
    /// Effect reservation only queues output. Compare and install the result
    /// against the same healer generation after the animation callback.
    pub(super) fn install_heal_effect(self, goal: GoalId) {
        let Some(key) = self.key else { return };
        let Some(class) =
            self.world.units().get(key).and_then(|healer| healer.unit.unit_class).and_then(|id| self.world.class(id))
        else {
            return;
        };
        let Some(graphic) = class.links.heal_effect else { return };
        let fields = self.world.shared.graphic_effects.active_fields(graphic).unwrap_or_default();
        let request =
            heal_request(self.handle, (graphic, fields.kind as u32), || match self.world.goals().kind_state(goal) {
                Some(crate::world::GoalKind::Heal(h)) => h.target,
                _ => None,
            });
        let created = request.map_or_else(EffectCreated::default, |req| self.world.create_effect(req));
        let Some(healer) = self.world.units_mut().get_mut(key) else { return };
        let handle = &mut healer.complex.heal_effect.value;
        if let Some(replacement) = replacement_heal_effect(created, EffectHandle(*handle)) {
            *handle = replacement.0;
        }
    }

    pub(super) fn begin_heal(&mut self) -> Option<GoalId> {
        let goal =
            super::unit_queries::UnitQueries { unit: self.handle, class: None }.resolve(self.world).current_goal();
        let healing = goal.is_kind(EEUnitGoalKind::kGoalHealUnit);
        let handle = goal.id.filter(|_| healing);
        self.drop_path();
        let handle = handle?;
        let patient = super::goal_obj::GoalRecord::in_world(self.world, handle).heal().target;
        crate::combat::reads::heal_in_range(self.world, self.handle, patient).then_some(handle)
    }

    /// Heal delay and health precede the loadout. A selected unit may
    /// need its panel refreshed before the next class lookup.
    pub(super) fn initialize_health(
        &mut self,
        class: Option<UnitClassHandle>,
    ) -> Option<crate::world::ui_posts::IconRefresh> {
        UnitEdit::HealDelayFrom(class).apply_in(self.world, self.handle);
        let maximum = crate::world::UnitView::from_world_handle(self.world, self.handle)?.stats()?.max_hit_points();
        super::eu_body::set_points_in(self.world, self.handle, maximum)
    }

    pub(super) fn initialize_loadout(&mut self, class: Option<UnitClassHandle>) {
        for edit in [UnitEdit::RememberMaxHitPoints, UnitEdit::Velocity(0.), UnitEdit::LoadoutFrom(class)] {
            edit.apply_in(self.world, self.handle);
        }
    }
}

/// Staged players can have a gameplay ID different from their table slot.
pub(super) fn spawn_owner_in(world: &crate::World, unit: Option<UnitHandle>) -> Option<crate::ids::PlayerId> {
    Some(crate::world::UnitView::from_world_handle(world, unit)?.player_in(world)?.player_id())
}

/// Allocating and publishing units must target the same session throughout placement.
pub trait TileSpawn: UcHost {
    fn spawn_on_tile(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        tile: [i32; 2],
        player: crate::ids::PlayerId,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
}
/// Resolve terrain against the same class and player as the placement.
pub enum PlacementSite<'a> {
    Matrix,
    TileCenter(&'a mut [f32; 3]),
    Building([i32; 2], &'a mut [f32; 3]),
    Mine([i32; 2], &'a mut f32),
}

pub trait PlacementHost: TileSpawn + UnitActionHost {
    fn spawn_at(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        m: [[f32; 4]; 4],
        player: crate::ids::PlayerId,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    #[cfg(test)]
    fn place_death_class(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>);
    #[cfg(not(test))]
    fn placement_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    fn created(
        &mut self,
        class: Option<UnitClassHandle>,
        event: crate::units::uc_create::CreationEvent,
        sim_world: &mut crate::World,
    );
    fn allocate_unit(
        &mut self,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        placement: crate::units::uc_create::Placement,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    fn placement_world(
        &mut self,
        class: Option<UnitClassHandle>,
        slot: Option<crate::ids::PlayerId>,
        site: PlacementSite<'_>,
        sim_world: &mut crate::World,
    ) -> PlacementWorld;
    fn level_ground(
        &mut self,
        class: Option<UnitClassHandle>,
        map: Option<crate::ids::MapHandle>,
        xy: [i32; 2],
        height: &mut f32,
        sim_world: &mut crate::World,
    );
    /// Return the dispatch class from before movement can trigger callbacks.
    fn move_unit_to(
        &mut self,
        unit: Option<UnitHandle>,
        xy: [i32; 2],
        sim_world: &mut crate::World,
    ) -> Option<UnitClassHandle>;
    /// Apply the transformation and let the movement code repair an off-map position.
    fn update_unit_tile(&mut self, unit: Option<UnitHandle>, matrix: &[[f32; 4]; 4], sim_world: &mut crate::World);
}
/// Class updates borrow the same session for physics, effects and camouflage.
pub trait TickHost: UnitActionHost {
    #[cfg(not(test))]
    fn fire_shot(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn fire_shot(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        panic!("unexpected shot for class {class:?} unit {unit:?}")
    }
    fn step_physics(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn advance_camouflage(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn advance_effects(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
}

/// The timer and its linked parts share a tick. No animation or queue
/// callback can interleave with propagation of this single time value.
fn copy_rot_time(world: &mut crate::World, unit: Option<UnitHandle>, time: i32) {
    let mut next = world.units().get_by_handle(unit).and_then(|u| u.complex.next_part);
    while let Some(id) = next {
        let Some(part) = world.units_mut().get_mut(id) else { break };
        part.complex.rotting_away_time = time;
        next = part.complex.next_part;
    }
}

/// Only building updates finish queued production.
pub trait BuildingHost: TickHost {
    #[cfg(not(test))]
    fn finish_building_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn finish_building_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if self.unit_command(unit, sim_world) == EEUnitActionID::kActionUnitRotting {
            let time = self.advance_rot(unit);
            let mut linked = self.next_part(unit);
            while linked.is_some() {
                self.edit_unit(linked, UnitEdit::RottingTime(time), sim_world);
                linked = self.next_part(linked);
            }
        }
        self.continue_production(unit);
    }

    #[cfg(test)]
    fn complete_research(&mut self, unit: Option<UnitHandle>) -> Option<Option<UnitClassHandle>>;
    #[cfg(not(test))]
    fn production_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> ProductionTick;
    #[cfg(test)]
    fn production_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> ProductionTick {
        if self.building_disabled(unit, sim_world) && self.living(unit, sim_world) {
            return ProductionTick::Disabled;
        }
        let time = self.production_time(unit, sim_world);
        if time > 0 && self.living(unit, sim_world) && !self.cinematic() {
            if let Some(left) = remaining_production(time, self.tick_ms(), self.instant_build(unit, sim_world)) {
                self.edit_unit(unit, UnitEdit::ProductionTime(left), sim_world);
            } else {
                return ProductionTick::Expired(self.complete_research(unit));
            }
        }
        ProductionTick::Running
    }
    fn finish_production(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        made: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
}

/// `UpdateBuilding(unit)` (EEUCBuilding::Update): production counted down (a finished unit produced, a finished
/// technology researched), the orbitals, camouflage, effects, the rotting parts, the production queue and the
/// garrison's healing.
pub fn update_building<H: BuildingHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    match h.production_tick(unit, sim_world) {
        ProductionTick::Disabled => return,
        ProductionTick::Running => {}
        ProductionTick::Expired(Some(made)) => {
            let retry = !h.is_land_building(made, sim_world) && !h.finish_production(class, unit, made, sim_world);
            h.edit_unit(unit, UnitEdit::ProductionTime(if retry { 5000 } else { 0 }), sim_world);
        }
        ProductionTick::Expired(None) => {
            #[cfg(not(test))]
            if let Some(unit) = unit {
                super::tech_cases::ResearchChange::FinishProduction { technology: None }.run(
                    h.action_owner(),
                    unit,
                    sim_world,
                );
            }
            #[cfg(test)]
            {
                h.stop_unit_effect(unit, sim_world);
                h.edit_unit(unit, UnitEdit::ProductionTime(0), sim_world);
            }
        }
    }
    h.advance_orbitals(unit, sim_world);
    h.advance_camouflage(class, unit, sim_world);
    h.advance_effects(class, unit, sim_world);
    h.finish_building_tick(unit, sim_world);
    crate::units::uc_anim::heal_garrison(h, class, unit, sim_world);
}

/// `UpdateAnimal(unit)`: physics, effects, timers and animation; fires on attack frames and lets its carcass rot.
pub fn update_animal<H: TickHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let (frame, physics) = UnitTick::remember(h, class, unit, sim_world);
    if physics {
        h.step_physics(class, unit, sim_world);
    }
    h.advance_effects(class, unit, sim_world);
    h.advance_combat_timers(unit, sim_world);
    let result = crate::units::uc_anim::animate(h, class, unit, sim_world);
    if matches!(
        h.finish_tick(unit.into(), Some(class), Some(CommandTick::BodyOrResources), sim_world),
        EEUnitActionID::kActionAttackEnemyUnit
            | EEUnitActionID::kActionAttackLocation
            | EEUnitActionID::kActionWaitForReload
    ) {
        crate::units::uc_anim::fire_on_attack_frame(h, class, unit, result, frame, sim_world);
    }
}

/// `RefreshSound(unit)`: the volume, pan and pitch of the unit's animation sound every third tick (off-screen every
/// 21st), when the sound playing is its animation's.
pub fn refresh_sound<H: UnitActionHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: impl Into<UnitRef>,
    sim_world: &mut crate::World,
) {
    h.finish_tick(unit.into(), Some(class), None, sim_world);
}

/// `CreateDeathUnit(unit)`: the class's death unit spawned on the unit's (or its container's) tile, launched at
/// that point (a ground attack from there, owned by the dying unit), with the muzzle flash.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // the original's `!(z > 0)`: a NaN height is raised too
pub fn create_death_unit<H: TileSpawn + ?Sized>(
    h: &mut H,
    plan: DeathSpawn,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let DeathSpawn { class: spawn, owner, position: mut point, tile } = plan;
    if !(point[2] > 0.0) {
        point[2] = 0.3;
    }
    let shot = owner.and_then(|id| h.spawn_on_tile(Some(spawn), None, tile, id, sim_world));
    #[cfg(not(test))]
    let created = super::uc_create::Projectile::Death.arm(h.action_owner(), unit, shot, point, sim_world);
    #[cfg(test)]
    let created = {
        let created = if owner.is_some() { h.complex_handle(shot, sim_world) } else { None };
        let goal = h.ground_attack(point);
        h.edit_unit(created, UnitEdit::Velocity(0.), sim_world);
        h.edit_unit(created, UnitEdit::OwnLauncher, sim_world);
        h.set_projectile_owner(created, unit);
        h.edit_unit(created, UnitEdit::ProjectileStart(point), sim_world);
        h.assign_unit_goal(created, goal, sim_world);
        created
    };
    h.start_unit_action(created, EEUnitActionID::kActionAdvance, sim_world);
    h.unit_action_changed(created, sim_world);
    if let Some(flash) = h.muzzle_flash(created, sim_world) {
        let [x, y, z] = point;
        let at = ee_base::math::types::Ge3DPoint { x, y, z };
        h.emit_effect_at(EffectRequest { graphic_effect: Some(flash), place: EffectPlace::Placed { at } }, sim_world);
    }
}

#[cfg(not(test))]
pub(crate) mod game;

#[cfg(test)]
#[path = "uc_body_tests.rs"]
mod tests;
