//! The simulation operations that run during each class update.
#![cfg(not(test))]
use crate::game_ids::EECalamityEnum as Calamity;
use crate::game_ids::ResourceType;
use crate::ids::FamilyId;
use crate::ids::{ClassId, UnitClassHandle, UnitId};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::player_stats::Statistic;
use crate::units::uc_anim::*;
use crate::world::unit_fields::TurnOrder;

use crate::units::uc_rest::*;

use crate::units::ucb_release;
use crate::units::ucg_ground::*;
use crate::units::ucg_sea::*;
use crate::units::uck_kinds::game::update_effects;

use super::notes::UpdateNote;
use super::rec::UnitRef;
use super::unit_queries::UnitQueries;
use super::update::{MiningTick, Read, TickData, UpdateSequence, UpdateSteps};
use super::update_views::{UnitStore, UpdateTrace};
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::{PlayerView, Unit, UnitClass};

use crate::units::ucp_people::game as people;

/// The original class, frame and capture target stay fixed. Each read
/// resolves the current records again after the preceding action returns.
pub(super) struct Sequence {
    pub kind: UpdateSequence,
    pub target: super::upd_entry::UpdateTarget,
    pub class: UnitClassHandle,
    pub capture: bool,
}

impl Sequence {
    fn queries(&self) -> UnitQueries<UnitRef> {
        UnitQueries { unit: self.target.unit, class: Some(self.class) }
    }

    /// Alternate the reads and the actions they decide on until the update ends.
    pub(super) fn run(&self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let mut read = Read::Begin;
        loop {
            let mut tick = LiveTick::new(sim_world, self.queries(), self.capture);
            let action = read.prepare(self.kind, &mut tick);
            let mut effects =
                LiveUpdate { owner, queries: self.queries(), capture: self.capture, conversion_due: false };
            let next = action.run(self.kind, self.target.frame, &mut effects, sim_world);
            if effects.conversion_due {
                people::convert_due(owner, Some(self.class), self.target.unit.handle, sim_world);
            }
            match next {
                Some(next) => read = next,
                None => return,
            }
        }
    }
}

struct LiveUpdate<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    queries: UnitQueries<UnitRef>,
    capture: bool,
    conversion_due: bool,
}

struct LiveTick<'w> {
    world: &'w mut crate::World,
    queries: UnitQueries<UnitRef>,
    capture: bool,
    /// The unit and its class, if it is a complex unit with a class. No callback runs during a read, and its own
    /// edits change neither, so one lookup serves the whole read.
    row: Option<(UnitId, ClassId)>,
}

impl<'w> LiveTick<'w> {
    fn new(world: &'w mut crate::World, queries: UnitQueries<UnitRef>, capture: bool) -> Self {
        let row = queries.resolve(world).inspect_class(|_, unit, _| Some((unit.unit_id()?, unit.class_id()?)));
        Self { world, queries, capture, row }
    }

    fn unit(&self) -> Option<&Unit> {
        self.world.units().get(self.row?.0)
    }

    fn unit_class(&self) -> Option<&UnitClass> {
        self.world.class(self.row?.1)
    }

    fn stats(&self) -> Option<&EeUnitsUnitClassUpgradeFields> {
        Some(&self.world.upgrade(self.unit()?.unit.stats?)?.fields)
    }

    /// The dispatching class, for a unit that has a class of its own.
    fn dispatch(&self) -> Option<&UnitClass> {
        self.row?;
        self.world.unit_classes().by_handle(self.queries.class)
    }

    fn timer_note(&self, op: UpdateNote) {
        if self.capture {
            self.world.unit_notes().update(op, 0, 0);
        }
    }
}
impl LiveUpdate<'_> {
    fn by_handle(&self) -> UnitQueries {
        UnitQueries { unit: self.queries.unit.handle, class: self.queries.class }
    }

    fn note(&self, op: UpdateNote, a: i64, b: i64, world: &crate::World) {
        if self.capture {
            world.unit_notes().update(op, a, b);
        }
    }
}

impl TickData for LiveTick<'_> {
    fn done(&mut self) {
        self.timer_note(UpdateNote::Done);
    }
    fn regenerate_power(&mut self) {
        self.timer_note(UpdateNote::RegeneratePower);
        super::step::UnitStep::for_tick(self.world, self.queries.unit).regenerate_power(self.queries.class);
    }
    fn fanaticism_color(&mut self) -> Option<super::cu_life::PulseSample> {
        self.timer_note(UpdateNote::FanaticismColor);
        super::cu_life::PulseSample::live(super::step::UnitStep::for_tick(self.world, self.queries.unit))
    }
    fn apply_palette(&mut self, tint: super::cu_life::PulseTint) {
        tint.apply(super::step::UnitStep::for_tick(self.world, self.queries.unit));
    }
    fn calamity_camouflage(&self) -> bool {
        self.world.active_casts.is_active(Calamity::kCalamityCloaking)
    }
    type Heal = Box<super::goal_obj::GoalCall>;
    fn prepare_heal(&mut self) -> Self::Heal {
        let step = super::step::UnitStep::for_tick(self.world, self.queries.unit);
        if step.capture {
            step.world.unit_notes().update(UpdateNote::GoalWork, 0, 0);
        }
        Box::new(step.current_goal_call(super::rust_goal::GoalAction::Work))
    }
    fn production_pending(&mut self) -> bool {
        self.timer_note(UpdateNote::ContinueProduction);
        self.queries
            .resolve(self.world)
            .unit()
            .is_some_and(|u| u.complex.production_time == 0 && !u.complex.build_queue.is_empty())
    }
    fn animal_on_map(&self) -> bool {
        self.unit().is_some_and(|u| crate::cp::herd_world::game::is_placed_animal(self.world, u))
    }
    fn physics_model(&self) -> bool {
        let w = &*self.world;
        w.unit_classes().by_handle(self.queries.class).is_some_and(|c| c.links.physics_model.is_some())
    }
    fn medic(&self) -> bool {
        self.dispatch().is_some_and(|c| c.fields.is_medic)
    }
    fn regenerates(&self) -> bool {
        self.stats().is_some_and(|s| s.regeneration > 0)
    }
    fn herd(&self) -> bool {
        self.unit().is_some_and(|u| u.complex.herd.is_some())
    }
    fn owner(&self) -> u32 {
        let player = self.unit().and_then(|u| PlayerView::from_slot_in(self.world, u.rts.player?));
        player.map_or(0, |p| p.id())
    }
    fn on_map(&self) -> bool {
        self.unit().is_none_or(|u| u.rts.tile_xy.is_some())
    }
    fn command(&self) -> EEUnitActionID {
        self.unit().map_or(EEUnitActionID::kActionInvalid, |u| {
            crate::units::script::command_kind(self.world, u.complex.command)
        })
    }
    fn goal_kind(&self) -> Option<EEUnitGoalKind> {
        let goals = self.world.goals();
        goals.kind(self.unit()?.complex.goal_state)
    }
    fn unit_type(&self) -> ClassId {
        self.unit_class().map(|c| c.fields.unit_type).unwrap_or_default()
    }
    fn hit_points(&self) -> i32 {
        self.unit().map_or(0, |u| u.unit.hit_points)
    }
    fn family(&self) -> FamilyId {
        self.unit_class().map(|c| c.fields.family).unwrap_or_default()
    }
    fn built(&self) -> bool {
        self.unit().is_some_and(|u| u.complex.is_built)
    }
    fn flight_time(&self) -> i32 {
        self.unit().map_or(0, |u| u.complex.flight_time)
    }
    fn conversion_start(&self) -> u32 {
        self.unit().map_or(0, |u| u.complex.conversion_start_time)
    }
    fn cinematic(&self) -> bool {
        self.row.is_some() && self.world.in_cinematic()
    }
    fn tick_ms(&self) -> i32 {
        self.row.and_then(|_| self.world.unit_clock()).map_or(0, |clock| clock.tick_time_ms)
    }
    fn physics_order(&self) -> TurnOrder {
        self.unit().map_or(TurnOrder::Left, |u| u.complex.current_physics_order)
    }
    fn physics_action(&self) -> u32 {
        self.unit().map_or(0, |u| u.complex.current_physics_action)
    }
    fn position_z(&self) -> f32 {
        self.unit().map_or(0., |u| u.physical_model.location.m[2][3])
    }
    fn class_unarmed(&self) -> bool {
        self.dispatch().is_some_and(|c| c.fields.attack == 0)
    }
    fn is_priest(&self) -> bool {
        crate::units::uc_is::is_priest(self.queries.class, self.world)
    }
    fn stats_power(&self) -> i32 {
        self.stats().map_or(0, |s| s.power)
    }
    fn game_time(&self) -> u32 {
        self.row.map_or(0, |_| self.world.game_time_ms())
    }
    fn graze_time(&self) -> u32 {
        self.unit().map_or(0, |u| u.complex.graze_time)
    }
    fn gather_time_2(&self) -> i32 {
        self.stats().map_or(0, |s| s.gather_times[2])
    }
    fn grazing_rate(&self) -> (i32, f32) {
        let ticks = self.stats().map_or(0, |s| s.gather_times[6]);
        (ticks, crate::world::view::game_variant(self.world).unwrap_or_default().work_time_factor)
    }
    fn mining_tick(&self) -> MiningTick {
        let world = &*self.world;
        let unit = self.queries.resolve(world).unit();
        let Some(unit) = unit else { return MiningTick::default() };
        let mine = unit.complex.mine.map(|id| world.units().key_of(id));
        if !unit.rts.object_kind.is_complex() || unit.unit.unit_class.and_then(|id| world.class(id)).is_none() {
            return MiningTick { mine, ..Default::default() };
        }
        MiningTick {
            mine,
            time: unit.complex.work_timer,
            elapsed: world.unit_clock().map_or(0, |clock| clock.tick_time_ms),
        }
    }
    fn harvest(&mut self, resource: ResourceType) {
        if self.capture {
            self.world.unit_notes().update(UpdateNote::AddResource, i64::from(resource.saved()), 1);
        }
        let id = self.queries.resolve(self.world).unit().and_then(|u| u.rts.player);
        if let Some(player) = id.and_then(|id| self.world.player_key(id)) {
            crate::units::player_kind::add_resource_in(self.world, player, resource, 1);
        }
    }
    fn record_farm_food(&mut self) {
        self.timer_note(UpdateNote::SavedGroupsReset);
        let player = crate::units::player_units::Roster::OwnerOf(self.queries.unit.handle);
        crate::units::player_stats::series(player, Statistic::Food).raise_in(self.world, 1);
    }
    fn mine_resource_type(&self) -> ResourceType {
        let w = &*self.world;
        let u = self.queries.resolve(w).unit();
        u.and_then(|u| w.units().get(u.complex.mine?)).map_or(ResourceType::NONE, |mine| mine.unit.resource_type)
    }
    fn gate_opening(&self) -> Option<f32> {
        let gate = &self.unit()?.complex;
        let units = self.world.units();
        (units.key_of_opt(gate.previous_part).is_none() && units.key_of_opt(gate.next_part).is_some())
            .then_some(gate.open_fraction)
    }
    fn combat_timers(&mut self) {
        self.timer_note(UpdateNote::ReloadTimer);
        self.timer_note(UpdateNote::TargetSearchTimer);
        people::combat_timers(self.world, self.queries.unit);
    }
    fn clear_conversion_start(&mut self) {
        UnitStore::ConversionStart(0).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: UpdateNote::ClearConversionStart, value: 0 },
        );
    }
    fn set_work_timer(&mut self, time: i32) {
        UnitStore::WorkTimer(time).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: UpdateNote::SetWorkTimer, value: i64::from(time) },
        );
    }
    fn set_graze_time(&mut self, time: u32) {
        UnitStore::GrazeTime(time).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: UpdateNote::SetGrazeTime, value: i64::from(time) },
        );
    }
    fn set_flight_time(&mut self, time: i32) {
        UnitStore::FlightTime(time).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: UpdateNote::SetFlightTime, value: i64::from(time) },
        );
    }
    fn set_physics_order(&mut self, order: TurnOrder) {
        UnitStore::PhysicsOrder(order).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: UpdateNote::SetPhysicsOrder, value: i64::from(order.raw()) },
        );
    }
    fn set_parts_rotting(&mut self, time: i32) {
        UnitStore::PartsRotting(time).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: UpdateNote::SetPartsRotting, value: i64::from(time) },
        );
    }
    fn last_hit_points(&mut self) {
        UnitStore::LastHitPoints.commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: UpdateNote::LastHitPoints, value: 0 },
        );
    }
    fn rotting(&mut self) -> i32 {
        self.timer_note(UpdateNote::Rotting);
        people::rotting_time(self.world, self.queries.unit)
    }
    fn heal_search_timer(&mut self) {
        self.timer_note(UpdateNote::HealSearchTimer);
        people::heal_search(self.world, self.queries.unit);
    }
    fn resources_rotting(&mut self) {
        self.timer_note(UpdateNote::ResourcesRotting);
        people::resources_rotting(self.world, self.queries.unit);
    }
    fn set_open_fraction(&mut self, fraction: f32) {
        UnitStore::Gate(fraction).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: UpdateNote::SetOpenFraction, value: i64::from(fraction.to_bits()) },
        );
    }
    fn opacity_chain(&mut self, opacity: f32) {
        if self.capture {
            self.world.unit_notes().update(UpdateNote::OpacityChain, i64::from(opacity.to_bits()), 0);
        }
        super::player_rest::CloakChange::Opacity(opacity).apply_in(self.world.units_mut(), self.queries.unit.handle);
    }
}

impl UpdateSteps for LiveUpdate<'_> {
    fn done(&mut self, sim_world: &crate::World) {
        self.note(UpdateNote::Done, 0, 0, sim_world);
    }
    type Heal = Box<super::goal_obj::GoalCall>;
    fn goal_queues(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::GoalQueues, 0, 0, sim_world);
        crate::units::goals::tick(self.owner, &self.by_handle(), sim_world);
    }
    fn hide_conversion_effects(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::HideConversionEffects, 0, 0, sim_world);
        people::hide_effects(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn release_conversion_effect(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::ReleaseConversionEffect, 0, 0, sim_world);
        crate::units::cu_world::release_conversion_effect(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn start_production(&mut self, sim_world: &mut crate::World) {
        crate::units::cu_body::start_production(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn goal_work(&mut self, heal: Self::Heal, sim_world: &mut crate::World) {
        heal.invoke_in(self.owner, crate::units::rust_goal::GoalArgs::Unit(self.queries.unit.handle), sim_world);
    }
    fn refresh_sound(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::RefreshSound, 0, 0, sim_world);
        crate::units::uc_body::refresh_sound(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
            sim_world,
        );
    }
    fn turrets(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::Turrets, 0, 0, sim_world);
        crate::units::uc_body::game::Game::for_owner(self.owner).update_turrets(self.queries.unit.handle, sim_world);
    }

    fn physics_step(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::PhysicsStep, 0, 0, sim_world);
        crate::units::pm::step_of_class_in(self.owner, self.queries.class, self.queries.unit, sim_world);
    }
    fn wheels(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::Wheels, 0, 0, sim_world);
        update_wheels(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn orbitals(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::Orbitals, 0, 0, sim_world);
        update_orbitals(&mut crate::units::uc_body::game::Game::for_owner(self.owner), self.queries.unit, sim_world);
    }
    fn effects(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::Effects, 0, 0, sim_world);
        update_effects(self.owner, self.queries.class, self.queries.unit, sim_world);
    }
    fn update_citizen(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::UpdateCitizen, 0, 0, sim_world);
        people::citizen(self.owner, self.queries.unit, sim_world);
    }
    fn update_conversion(&mut self, sim_world: &crate::World) {
        self.note(UpdateNote::UpdateConversion, 0, 0, sim_world);
        // Conversion runs last, after returning control to the command handler.
        self.conversion_due = true;
    }
    fn camouflage_timer(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::CamouflageTimer, 0, 0, sim_world);
        crate::units::cls_status_host::class_camouflage(
            self.owner,
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn animate(&mut self, sim_world: &mut crate::World) -> u32 {
        self.note(UpdateNote::Animate, 0, 0, sim_world);
        animate(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
            sim_world,
        )
    }
    fn fire_on_attack_frame(&mut self, steps: u32, frame: u32, sim_world: &mut crate::World) {
        // The trace sign-extends the step count but zero-extends the original frame.
        self.note(UpdateNote::FireOnAttackFrame, i64::from(steps as i32), i64::from(frame), sim_world);
        fire_on_attack_frame(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            steps,
            frame,
            sim_world,
        );
    }
    fn regenerate(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::Regenerate, 0, 0, sim_world);
        regenerate(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn animal(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::Animal, 0, 0, sim_world);
        crate::units::uc_body::update_animal(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn update_building(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::UpdateBuilding, 0, 0, sim_world);
        crate::units::uc_body::update_building(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn resource_unit(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::ResourceUnit, 0, 0, sim_world);
        update_resource_unit(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn next_flight_state(&mut self, sim_world: &crate::World) -> TurnOrder {
        self.note(UpdateNote::NextFlightState, 0, 0, sim_world);
        crate::units::ucn_noted::next_flight_state(self.owner, self.by_handle(), sim_world)
    }
    fn update_armed(&mut self, sim_world: &mut crate::World) {
        self.note(UpdateNote::UpdateArmed, 0, 0, sim_world);
        ucb_release::update_armed(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn deplete_mine(&mut self, mine: Option<crate::ids::UnitHandle>, sim_world: &mut crate::World) {
        self.note(UpdateNote::DepleteMine, 0, 0, sim_world);
        crate::units::eu_body::game::deplete_resource_in(self.owner, mine, 1, sim_world);
    }
}
