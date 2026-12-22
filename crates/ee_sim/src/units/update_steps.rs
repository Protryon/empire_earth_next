//! The simulation operations that run during each class update.
#![cfg(not(test))]
use crate::units::uc_anim::*;

use crate::units::uc_rest::*;

use crate::units::ucb_release;
use crate::units::ucg_ground::*;
use crate::units::ucg_sea::*;
use crate::units::uck_kinds::game::update_effects;

use super::rec::UnitRef;
use super::unit_queries::UnitQueries;
use super::update::{Action, Completion, MiningTick, Read, TickData, UpdateSequence, UpdateSteps};
use super::update_views::{UnitStore, UpdateTrace};

use crate::units::ucp_people::game as people;

/// The original class, frame and capture target stay fixed. Each read
/// resolves the current records again after the preceding action returns.
pub(super) struct Sequence {
    pub kind: UpdateSequence,
    pub target: super::upd_entry::UpdateTarget,
    pub class: u64,
    pub capture: Option<std::sync::Arc<crate::app::capture::Recording>>,
}

/// Only medics call a goal. Boxed, the call does not widen every other action.
pub(super) type ClassAction = Action<Box<super::goal_obj::GoalCall>>;

impl Sequence {
    fn queries(&self) -> UnitQueries<UnitRef> {
        UnitQueries { unit: self.target.unit, class: self.class }
    }

    pub(super) fn prepare(&self, world: &mut crate::World, read: Read) -> ClassAction {
        let mut tick =
            LiveTick { world, id: self.target.id, queries: self.queries(), capture: self.capture.as_deref() };
        read.prepare(self.kind, &mut tick)
    }

    pub(super) fn run(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        action: ClassAction,
        sim_world: &mut crate::World,
    ) -> Option<Read> {
        let mut effects =
            LiveUpdate { owner, queries: self.queries(), capture: self.capture.as_deref(), conversion_due: false };
        let next = action.run(self.kind, self.target.frame, &mut effects, sim_world);
        if effects.conversion_due {
            people::convert_due(owner, self.class, self.target.unit.handle, sim_world);
        }
        next
    }
}

struct LiveUpdate<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    queries: UnitQueries<UnitRef>,
    capture: Option<&'a crate::app::capture::Recording>,
    conversion_due: bool,
}

struct LiveTick<'w> {
    world: &'w mut crate::World,
    queries: UnitQueries<UnitRef>,
    capture: Option<&'w crate::app::capture::Recording>,
    id: u32,
}

impl LiveTick<'_> {
    /// Resolve fresh class and unit views on every read, including after reentrant callbacks.
    fn inspect_class<R>(
        &self,
        f: impl FnOnce(
            &crate::World,
            crate::world::UnitView<'_>,
            crate::world::ClassView<'_>,
            Option<crate::world::ClassView<'_>>,
        ) -> Option<R>,
    ) -> Option<R> {
        self.queries.resolve(self.world).inspect_class(f)
    }

    fn timer_note(&self, op: i32) {
        if let Some(owner) = self.capture {
            owner.unit_notes().update(op, 0, 0);
        }
    }
}
impl LiveUpdate<'_> {
    fn by_handle(&self) -> UnitQueries {
        UnitQueries { unit: self.queries.unit.handle, class: self.queries.class }
    }

    fn note(&self, op: i32, a: i64, b: i64) {
        if let Some(owner) = self.capture {
            owner.unit_notes().update(op, a, b);
        }
    }
}

impl Completion for LiveUpdate<'_> {
    fn done(&mut self) {
        self.note(38, 0, 0);
    }
}

impl Completion for LiveTick<'_> {
    fn done(&mut self) {
        self.timer_note(38);
    }
}

impl TickData for LiveTick<'_> {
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
            step.world.shared.recording.unit_notes().update(36, 0, 0);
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
    fn record(&self) -> Option<crate::units::store::EeUnitRecord> {
        self.world.update_record(self.id, self.queries.unit.handle)
    }
    fn recorded_stats(&self, handle: u64) -> Option<crate::units::stats::EeUnitStatsRecord> {
        crate::units::stats::stats_of(self.world, handle)
    }
    fn animal_on_map(&self) -> bool {
        self.inspect_class(|_, _, _, _| Some(())).is_some()
            && self
                .queries
                .resolve(self.world)
                .unit()
                .is_some_and(|u| crate::cp::herd_world::game::is_placed_animal(self.world, u))
    }
    fn physics_model(&self) -> bool {
        let w = &*self.world;
        w.unit_classes().by_handle(self.queries.class).is_some_and(|c| !c.links.mPhysicsModel.is_null())
    }
    fn medic(&self) -> bool {
        self.inspect_class(|_, _, _, host| Some(host?.unit_class().fields.mIsMedic)).unwrap_or_default()
    }
    fn regenerates(&self) -> bool {
        self.inspect_class(|_, u, _, _| Some(u.stats()?.upgrade().fields.mRegeneration > 0)).unwrap_or_default()
    }
    fn herd(&self) -> bool {
        self.inspect_class(|_, u, _, _| Some(u.herd_handle() != 0)).unwrap_or_default()
    }
    fn owner(&self) -> u32 {
        self.inspect_class(|w, u, _, _| Some(u.player_in(w)?.id())).unwrap_or_default()
    }
    fn tile_x(&self) -> i32 {
        self.inspect_class(|_, u, _, _| Some(u.rts_fields().mTileX)).unwrap_or_default()
    }
    fn command(&self) -> u32 {
        self.inspect_class(|_, u, _, _| Some(u.command_type())).unwrap_or_default()
    }
    fn goal_kind(&self) -> i32 {
        self.inspect_class(|w, u, _, _| Some(u.goal_in(w).map_or(-1, |g| i32::from(g.0)))).unwrap_or_default()
    }
    fn unit_type(&self) -> u32 {
        self.inspect_class(|_, _, class, _| Some(class.unit_class().fields.mUnitType)).unwrap_or_default()
    }
    fn hit_points(&self) -> i32 {
        self.inspect_class(|_, u, _, _| Some(u.unit_fields().mHitPoints)).unwrap_or_default()
    }
    fn family(&self) -> u32 {
        self.inspect_class(|_, _, class, _| Some(class.unit_class().fields.mFamily)).unwrap_or_default()
    }
    fn built(&self) -> bool {
        self.inspect_class(|_, u, _, _| Some(u.is_built())).unwrap_or_default()
    }
    fn flight_time(&self) -> i32 {
        self.inspect_class(|_, u, _, _| Some(u.complex_fields().mFlightTime)).unwrap_or_default()
    }
    fn conversion_start(&self) -> u32 {
        self.inspect_class(|_, u, _, _| Some(u.complex_fields().mConversionStartTime)).unwrap_or_default()
    }
    fn cinematic(&self) -> bool {
        self.inspect_class(|w, _, _, _| Some(w.in_cinematic())).unwrap_or_default()
    }
    fn tick_ms(&self) -> i32 {
        self.inspect_class(|w, _, _, _| Some(w.unit_clock()?.mTickTimeMs)).unwrap_or_default()
    }
    fn physics_order(&self) -> u32 {
        self.inspect_class(|_, u, _, _| Some(u.complex_fields().mCurrentPhysicsOrder)).unwrap_or_default()
    }
    fn physics_action(&self) -> u32 {
        self.inspect_class(|_, u, _, _| Some(u.complex_fields().mCurrentPhysicsAction)).unwrap_or_default()
    }
    fn position_z(&self) -> f32 {
        self.inspect_class(|_, u, _, _| Some(crate::units::unit_geom::position(&u)[2])).unwrap_or_default()
    }
    fn class_unarmed(&self) -> bool {
        self.inspect_class(|_, _, _, host| Some(host?.unit_class().fields.mAttack == 0)).unwrap_or_default()
    }
    fn is_priest(&self) -> bool {
        crate::units::uc_is::is_priest(self.queries.class, self.world)
    }
    fn stats_power(&self) -> i32 {
        self.inspect_class(|_, u, _, _| Some(u.stats()?.upgrade().fields.mPower)).unwrap_or_default()
    }
    fn game_time(&self) -> u32 {
        self.inspect_class(|w, _, _, _| Some(w.game_time_ms())).unwrap_or_default()
    }
    fn graze_time(&self) -> u32 {
        self.inspect_class(|_, u, _, _| Some(u.complex_fields().mGrazeTime)).unwrap_or_default()
    }
    fn gather_time_2(&self) -> i32 {
        self.inspect_class(|_, u, _, _| Some(u.stats()?.upgrade().fields.mGatherTimes[2])).unwrap_or_default()
    }
    fn grazing_rate(&self, recorded: Option<i32>) -> (i32, f32) {
        let world = &*self.world;
        let target = self.queries.resolve(world);
        let ticks = recorded
            .or_else(|| {
                let unit = target.view().filter(|u| u.is_complex())?;
                unit.class_in(target.world)?;
                Some(unit.stats()?.upgrade().fields.mGatherTimes[6])
            })
            .unwrap_or_default();
        (ticks, crate::world::view::game_variant(world).unwrap_or_default().mWorkTimeFactor)
    }
    fn mining_tick(&self) -> MiningTick {
        let world = &*self.world;
        let unit = self.queries.resolve(world).unit();
        let Some(unit) = unit else { return MiningTick::default() };
        let mine = unit.complex.mMine.map(|id| world.units().handle_of(id).unwrap_or(0));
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
        if let Some(recording) = self.capture {
            recording.unit_notes().update(55, i64::from(resource), 1);
        }
        let id = self.queries.resolve(self.world).unit().and_then(|u| u.rts.mPlayer);
        let player = crate::units::rec::player_handle_in(self.world, id);
        crate::units::player_kind::add_resource_in(self.world, player, resource, 1);
    }
    fn record_farm_food(&mut self) {
        self.timer_note(56);
        let player = crate::units::player_units::Roster::OwnerOf(self.queries.unit.handle);
        crate::units::player_stats::series(player, 7).raise_in(self.world, 1);
    }
    fn mine_resource_type(&self) -> i32 {
        let w = &*self.world;
        let u = self.queries.resolve(w).unit();
        u.and_then(|u| w.units().get(u.complex.mMine?)).map_or(0, |mine| mine.unit.mResourceType as i32)
    }
    fn gate_opening(&self) -> Option<f32> {
        self.inspect_class(|w, u, _, _| {
            let gate = u.complex_fields();
            (w.units().handle_of_opt(gate.mPreviousPart) == 0 && w.units().handle_of_opt(gate.mNextPart) != 0)
                .then_some(gate.mOpenFraction)
        })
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
        if let Some(owner) = self.capture {
            owner.unit_notes().update(52, i64::from(opacity.to_bits()), 0);
        }
        super::player_rest::CloakChange::Opacity(opacity).apply_in(self.world.units_mut(), self.queries.unit.handle);
    }
}

impl UpdateSteps for LiveUpdate<'_> {
    type Heal = Box<super::goal_obj::GoalCall>;
    fn goal_queues(&mut self, sim_world: &mut crate::World) {
        self.note(51, 0, 0);
        crate::units::goals::tick(self.owner, &self.by_handle(), sim_world);
    }
    fn hide_conversion_effects(&mut self, sim_world: &mut crate::World) {
        self.note(46, 0, 0);
        people::hide_effects(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn release_conversion_effect(&mut self, sim_world: &mut crate::World) {
        self.note(45, 0, 0);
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
        heal.invoke_in(self.owner, (self.queries.unit.handle, 0), sim_world);
    }
    fn refresh_sound(&mut self, sim_world: &mut crate::World) {
        self.note(30, 0, 0);
        crate::units::uc_body::refresh_sound(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
            sim_world,
        );
    }
    fn turrets(&mut self, sim_world: &mut crate::World) {
        self.note(22, 0, 0);
        crate::units::uc_body::game::Game::for_owner(self.owner).update_turrets(self.queries.unit.handle, sim_world);
    }

    fn physics_step(&mut self, sim_world: &mut crate::World) {
        self.note(21, 0, 0);
        crate::units::pm::step_of_class_in(self.owner, self.queries.class, self.queries.unit, sim_world);
    }
    fn wheels(&mut self, sim_world: &mut crate::World) {
        self.note(23, 0, 0);
        update_wheels(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn orbitals(&mut self, sim_world: &mut crate::World) {
        self.note(24, 0, 0);
        update_orbitals(&mut crate::units::uc_body::game::Game::for_owner(self.owner), self.queries.unit, sim_world);
    }
    fn effects(&mut self, sim_world: &mut crate::World) {
        self.note(25, 0, 0);
        update_effects(self.owner, self.queries.class, self.queries.unit, sim_world);
    }
    fn update_citizen(&mut self, sim_world: &mut crate::World) {
        self.note(42, 0, 0);
        people::citizen(self.owner, self.queries.unit, sim_world);
    }
    fn update_conversion(&mut self) {
        self.note(43, 0, 0);
        // Conversion runs last, after returning control to the command handler.
        self.conversion_due = true;
    }
    fn camouflage_timer(&mut self, sim_world: &mut crate::World) {
        self.note(28, 0, 0);
        crate::units::cls_status_host::ee_units_st_camouflage_in(
            self.owner,
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn animate(&mut self, sim_world: &mut crate::World) -> u32 {
        self.note(29, 0, 0);
        animate(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
            sim_world,
        )
    }
    fn fire_on_attack_frame(&mut self, steps: u32, frame: u32, sim_world: &mut crate::World) {
        // The trace sign-extends the step count but zero-extends the original frame.
        self.note(33, i64::from(steps as i32), i64::from(frame));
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
        self.note(37, 0, 0);
        regenerate(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn animal(&mut self, sim_world: &mut crate::World) {
        self.note(39, 0, 0);
        crate::units::uc_body::update_animal(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn update_building(&mut self, sim_world: &mut crate::World) {
        self.note(53, 0, 0);
        crate::units::uc_body::update_building(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn resource_unit(&mut self, sim_world: &mut crate::World) {
        self.note(40, 0, 0);
        update_resource_unit(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn next_flight_state(&mut self, sim_world: &crate::World) -> u32 {
        self.note(49, 0, 0);
        crate::units::ucn_noted::next_flight_state(self.owner, self.by_handle(), sim_world)
    }
    fn update_armed(&mut self, sim_world: &mut crate::World) {
        self.note(54, 0, 0);
        ucb_release::update_armed(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit.handle,
            sim_world,
        );
    }
    fn deplete_mine(&mut self, mine: u64, sim_world: &mut crate::World) {
        self.note(60, 0, 0);
        crate::units::eu_body::game::deplete_resource_in(self.owner, mine, 1, sim_world);
    }
}
