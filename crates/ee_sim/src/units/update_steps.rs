//! The simulation operations that run during each class update.
#![cfg(not(test))]
use crate::ids::{ClassId, UnitClassHandle, UnitHandle, UnitId};
use crate::units::uc_anim::*;

use crate::units::uc_rest::*;

use crate::units::ucb_release;
use crate::units::ucg_ground::*;
use crate::units::ucg_sea::*;
use crate::units::uck_kinds::game::update_effects;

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
                people::convert_due(owner, Some(self.class), UnitHandle::from_u64(self.target.unit.handle), sim_world);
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
        Some(&self.world.upgrade(self.unit()?.unit.mStats?.raw_u64())?.fields)
    }

    /// The dispatching class, for a unit that has a class of its own.
    fn dispatch(&self) -> Option<&UnitClass> {
        self.row?;
        self.world.unit_classes().by_handle(self.queries.class)
    }

    fn timer_note(&self, op: i32) {
        if self.capture {
            self.world.unit_notes().update(op, 0, 0);
        }
    }
}
impl LiveUpdate<'_> {
    fn by_handle(&self) -> UnitQueries {
        UnitQueries { unit: UnitHandle::from_u64(self.queries.unit.handle), class: self.queries.class }
    }

    fn note(&self, op: i32, a: i64, b: i64, world: &crate::World) {
        if self.capture {
            world.unit_notes().update(op, a, b);
        }
    }
}

impl TickData for LiveTick<'_> {
    fn done(&mut self) {
        self.timer_note(38);
    }
    fn regenerate_power(&mut self) {
        self.timer_note(31);
        super::step::UnitStep::for_tick(self.world, self.queries.unit).regenerate_power(self.queries.class);
    }
    fn fanaticism_color(&mut self) -> Option<super::cu_life::PulseSample> {
        self.timer_note(32);
        super::cu_life::PulseSample::live(super::step::UnitStep::for_tick(self.world, self.queries.unit))
    }
    fn apply_palette(&mut self, tint: super::cu_life::PulseTint) {
        tint.apply(super::step::UnitStep::for_tick(self.world, self.queries.unit));
    }
    fn calamity_camouflage(&self) -> bool {
        self.world.active_casts.is_active(crate::tech::calamity_update::kind::CLOAKING)
    }
    type Heal = Box<super::goal_obj::GoalCall>;
    fn prepare_heal(&mut self) -> Self::Heal {
        let step = super::step::UnitStep::for_tick(self.world, self.queries.unit);
        if step.capture {
            step.world.unit_notes().update(36, 0, 0);
        }
        Box::new(step.current_goal_call(super::rust_goal::GoalAction::Work))
    }
    fn production_pending(&mut self) -> bool {
        self.timer_note(41);
        self.queries
            .resolve(self.world)
            .unit()
            .is_some_and(|u| u.complex.mProductionTime == 0 && !u.complex.mBuildQueue.is_empty())
    }
    fn animal_on_map(&self) -> bool {
        self.unit().is_some_and(|u| crate::cp::herd_world::game::is_placed_animal(self.world, u))
    }
    fn physics_model(&self) -> bool {
        let w = &*self.world;
        w.unit_classes().by_handle(self.queries.class).is_some_and(|c| c.links.mPhysicsModel.is_some())
    }
    fn medic(&self) -> bool {
        self.dispatch().is_some_and(|c| c.fields.mIsMedic)
    }
    fn regenerates(&self) -> bool {
        self.stats().is_some_and(|s| s.mRegeneration > 0)
    }
    fn herd(&self) -> bool {
        self.unit().is_some_and(|u| u.complex.mHerd.is_some())
    }
    fn owner(&self) -> u32 {
        let player = self.unit().and_then(|u| PlayerView::from_slot_in(self.world, u.rts.mPlayer?));
        player.map_or(0, |p| p.id())
    }
    fn tile_x(&self) -> i32 {
        self.unit().map_or(0, |u| u.rts.mTileX)
    }
    fn command(&self) -> u32 {
        self.unit().map_or(0, |u| crate::units::script::command_kind(self.world, u.complex.mCommand))
    }
    fn goal_kind(&self) -> i32 {
        let goals = self.world.goals();
        self.unit().map_or(0, |u| u.complex.mGoalState.map_or(-1, |id| i32::from(goals.kind_id(id).0)))
    }
    fn unit_type(&self) -> u32 {
        self.unit_class().map_or(0, |c| c.fields.mUnitType)
    }
    fn hit_points(&self) -> i32 {
        self.unit().map_or(0, |u| u.unit.mHitPoints)
    }
    fn family(&self) -> u32 {
        self.unit_class().map_or(0, |c| c.fields.mFamily)
    }
    fn built(&self) -> bool {
        self.unit().is_some_and(|u| u.complex.mIsBuilt)
    }
    fn flight_time(&self) -> i32 {
        self.unit().map_or(0, |u| u.complex.mFlightTime)
    }
    fn conversion_start(&self) -> u32 {
        self.unit().map_or(0, |u| u.complex.mConversionStartTime)
    }
    fn cinematic(&self) -> bool {
        self.row.is_some() && self.world.in_cinematic()
    }
    fn tick_ms(&self) -> i32 {
        self.row.and_then(|_| self.world.unit_clock()).map_or(0, |clock| clock.mTickTimeMs)
    }
    fn physics_order(&self) -> u32 {
        self.unit().map_or(0, |u| u.complex.mCurrentPhysicsOrder)
    }
    fn physics_action(&self) -> u32 {
        self.unit().map_or(0, |u| u.complex.mCurrentPhysicsAction)
    }
    fn position_z(&self) -> f32 {
        self.unit().map_or(0., |u| u.physical_model.location.m[2][3])
    }
    fn class_unarmed(&self) -> bool {
        self.dispatch().is_some_and(|c| c.fields.mAttack == 0)
    }
    fn is_priest(&self) -> bool {
        crate::units::uc_is::is_priest(self.queries.class, self.world)
    }
    fn stats_power(&self) -> i32 {
        self.stats().map_or(0, |s| s.mPower)
    }
    fn game_time(&self) -> u32 {
        self.row.map_or(0, |_| self.world.game_time_ms())
    }
    fn graze_time(&self) -> u32 {
        self.unit().map_or(0, |u| u.complex.mGrazeTime)
    }
    fn gather_time_2(&self) -> i32 {
        self.stats().map_or(0, |s| s.mGatherTimes[2])
    }
    fn grazing_rate(&self) -> (i32, f32) {
        let ticks = self.stats().map_or(0, |s| s.mGatherTimes[6]);
        (ticks, crate::world::view::game_variant(self.world).unwrap_or_default().mWorkTimeFactor)
    }
    fn mining_tick(&self) -> MiningTick {
        let world = &*self.world;
        let unit = self.queries.resolve(world).unit();
        let Some(unit) = unit else { return MiningTick::default() };
        let mine = unit.complex.mMine.map(|id| world.units().key_of(id));
        if unit.rts.mObjectKind.mValue != crate::units::kinds::EE_OBJECT_COMPLEX_UNIT
            || unit.unit.mUnitClass.and_then(|id| world.class(id)).is_none()
        {
            return MiningTick { mine, ..Default::default() };
        }
        MiningTick {
            mine,
            time: unit.complex.mWorkTimer,
            elapsed: world.unit_clock().map_or(0, |clock| clock.mTickTimeMs),
        }
    }
    fn harvest(&mut self, resource: i32) {
        if self.capture {
            self.world.unit_notes().update(55, i64::from(resource), 1);
        }
        let id = self.queries.resolve(self.world).unit().and_then(|u| u.rts.mPlayer);
        if let Some(player) = id.and_then(|id| self.world.player_key(id)) {
            crate::units::player_kind::add_resource_in(self.world, player, resource, 1);
        }
    }
    fn record_farm_food(&mut self) {
        self.timer_note(56);
        let player = crate::units::player_units::Roster::OwnerOf(UnitHandle::from_u64(self.queries.unit.handle));
        crate::units::player_stats::series(player, 7).raise_in(self.world, 1);
    }
    fn mine_resource_type(&self) -> i32 {
        let w = &*self.world;
        let u = self.queries.resolve(w).unit();
        u.and_then(|u| w.units().get(u.complex.mMine?)).map_or(0, |mine| mine.unit.mResourceType as i32)
    }
    fn gate_opening(&self) -> Option<f32> {
        let gate = &self.unit()?.complex;
        let units = self.world.units();
        (units.handle_of_opt(gate.mPreviousPart) == 0 && units.handle_of_opt(gate.mNextPart) != 0)
            .then_some(gate.mOpenFraction)
    }
    fn combat_timers(&mut self) {
        self.timer_note(26);
        self.timer_note(27);
        people::combat_timers(self.world, self.queries.unit);
    }
    fn clear_conversion_start(&mut self) {
        UnitStore::ConversionStart(0).commit_update(self.world, self.queries.unit, UpdateTrace { code: 44, value: 0 });
    }
    fn set_work_timer(&mut self, time: i32) {
        UnitStore::WorkTimer(time).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: 59, value: i64::from(time) },
        );
    }
    fn set_graze_time(&mut self, time: u32) {
        UnitStore::GrazeTime(time).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: 57, value: i64::from(time) },
        );
    }
    fn set_flight_time(&mut self, time: i32) {
        UnitStore::FlightTime(time).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: 48, value: i64::from(time) },
        );
    }
    fn set_physics_order(&mut self, order: u32) {
        UnitStore::PhysicsOrder(order).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: 50, value: i64::from(order) },
        );
    }
    fn set_parts_rotting(&mut self, time: i32) {
        UnitStore::PartsRotting(time).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: 61, value: i64::from(time) },
        );
    }
    fn last_hit_points(&mut self) {
        UnitStore::LastHitPoints.commit_update(self.world, self.queries.unit, UpdateTrace { code: 20, value: 0 });
    }
    fn rotting(&mut self) -> i32 {
        self.timer_note(34);
        people::rotting_time(self.world, self.queries.unit)
    }
    fn heal_search_timer(&mut self) {
        self.timer_note(35);
        people::heal_search(self.world, self.queries.unit);
    }
    fn resources_rotting(&mut self) {
        self.timer_note(47);
        people::resources_rotting(self.world, self.queries.unit);
    }
    fn set_open_fraction(&mut self, fraction: f32) {
        UnitStore::Gate(fraction).commit_update(
            self.world,
            self.queries.unit,
            UpdateTrace { code: 58, value: i64::from(fraction.to_bits()) },
        );
    }
    fn opacity_chain(&mut self, opacity: f32) {
        if self.capture {
            self.world.unit_notes().update(52, i64::from(opacity.to_bits()), 0);
        }
        super::player_rest::CloakChange::Opacity(opacity)
            .apply_in(self.world.units_mut(), crate::ids::UnitHandle::from_u64(self.queries.unit.handle));
    }
}

impl UpdateSteps for LiveUpdate<'_> {
    fn done(&mut self, sim_world: &crate::World) {
        self.note(38, 0, 0, sim_world);
    }
    type Heal = Box<super::goal_obj::GoalCall>;
    fn goal_queues(&mut self, sim_world: &mut crate::World) {
        self.note(51, 0, 0, sim_world);
        crate::units::goals::tick(self.owner, &self.by_handle(), sim_world);
    }
    fn hide_conversion_effects(&mut self, sim_world: &mut crate::World) {
        self.note(46, 0, 0, sim_world);
        people::hide_effects(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn release_conversion_effect(&mut self, sim_world: &mut crate::World) {
        self.note(45, 0, 0, sim_world);
        crate::units::cu_world::release_conversion_effect(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::ids::UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn start_production(&mut self, sim_world: &mut crate::World) {
        crate::units::cu_body::start_production(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::ids::UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn goal_work(&mut self, heal: Self::Heal, sim_world: &mut crate::World) {
        heal.invoke_in(
            self.owner,
            crate::units::rust_goal::GoalArgs::Unit(crate::ids::UnitHandle::from_u64(self.queries.unit.handle)),
            sim_world,
        );
    }
    fn refresh_sound(&mut self, sim_world: &mut crate::World) {
        self.note(30, 0, 0, sim_world);
        crate::units::uc_body::refresh_sound(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
            sim_world,
        );
    }
    fn turrets(&mut self, sim_world: &mut crate::World) {
        self.note(22, 0, 0, sim_world);
        crate::units::uc_body::game::Game::for_owner(self.owner)
            .update_turrets(UnitHandle::from_u64(self.queries.unit.handle), sim_world);
    }

    fn physics_step(&mut self, sim_world: &mut crate::World) {
        self.note(21, 0, 0, sim_world);
        crate::units::pm::step_of_class_in(self.owner, self.queries.class, self.queries.unit, sim_world);
    }
    fn wheels(&mut self, sim_world: &mut crate::World) {
        self.note(23, 0, 0, sim_world);
        update_wheels(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn orbitals(&mut self, sim_world: &mut crate::World) {
        self.note(24, 0, 0, sim_world);
        update_orbitals(&mut crate::units::uc_body::game::Game::for_owner(self.owner), self.queries.unit, sim_world);
    }
    fn effects(&mut self, sim_world: &mut crate::World) {
        self.note(25, 0, 0, sim_world);
        update_effects(self.owner, self.queries.class, self.queries.unit, sim_world);
    }
    fn update_citizen(&mut self, sim_world: &mut crate::World) {
        self.note(42, 0, 0, sim_world);
        people::citizen(self.owner, self.queries.unit, sim_world);
    }
    fn update_conversion(&mut self, sim_world: &crate::World) {
        self.note(43, 0, 0, sim_world);
        // Conversion runs last, after returning control to the command handler.
        self.conversion_due = true;
    }
    fn camouflage_timer(&mut self, sim_world: &mut crate::World) {
        self.note(28, 0, 0, sim_world);
        crate::units::cls_status_host::ee_units_st_camouflage_in(
            self.owner,
            self.queries.class,
            UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn animate(&mut self, sim_world: &mut crate::World) -> u32 {
        self.note(29, 0, 0, sim_world);
        animate(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
            sim_world,
        )
    }
    fn fire_on_attack_frame(&mut self, steps: u32, frame: u32, sim_world: &mut crate::World) {
        // The trace sign-extends the step count but zero-extends the original frame.
        self.note(33, i64::from(steps as i32), i64::from(frame), sim_world);
        fire_on_attack_frame(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            UnitHandle::from_u64(self.queries.unit.handle),
            steps,
            frame,
            sim_world,
        );
    }
    fn regenerate(&mut self, sim_world: &mut crate::World) {
        self.note(37, 0, 0, sim_world);
        regenerate(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn animal(&mut self, sim_world: &mut crate::World) {
        self.note(39, 0, 0, sim_world);
        crate::units::uc_body::update_animal(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn update_building(&mut self, sim_world: &mut crate::World) {
        self.note(53, 0, 0, sim_world);
        crate::units::uc_body::update_building(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn resource_unit(&mut self, sim_world: &mut crate::World) {
        self.note(40, 0, 0, sim_world);
        update_resource_unit(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn next_flight_state(&mut self, sim_world: &crate::World) -> u32 {
        self.note(49, 0, 0, sim_world);
        crate::units::ucn_noted::next_flight_state(self.owner, self.by_handle(), sim_world)
    }
    fn update_armed(&mut self, sim_world: &mut crate::World) {
        self.note(54, 0, 0, sim_world);
        ucb_release::update_armed(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            UnitHandle::from_u64(self.queries.unit.handle),
            sim_world,
        );
    }
    fn deplete_mine(&mut self, mine: Option<crate::ids::UnitHandle>, sim_world: &mut crate::World) {
        self.note(60, 0, 0, sim_world);
        crate::units::eu_body::game::deplete_resource_in(self.owner, UnitHandle::opt_u64(mine), 1, sim_world);
    }
}
