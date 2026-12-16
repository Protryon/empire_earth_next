//! The simulation operations that run during each class update.
#![cfg(not(test))]
use crate::units::uc_anim::*;

use crate::units::uc_rest::*;

use crate::units::ucb_release;
use crate::units::ucg_ground::*;
use crate::units::ucg_sea::*;
use crate::units::uck_kinds::game::update_effects;

use super::unit_queries::UnitQueries;
use super::update::{Harvest, MiningTick, TickData, UpdateSteps};
use super::update_views::{UnitStore, UpdateTrace};

use crate::units::ucp_people::game as people;

pub(super) struct LiveUpdate<'a> {
    pub id: u32,
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub calamities: &'a crate::tech::calamity_record::Calamities,
    pub queries: UnitQueries,
    pub capture: Option<&'a crate::app::capture::Recording>,
    pub conversion_due: bool,
}

pub(super) struct LiveTick<'w> {
    world: &'w mut crate::World,
    queries: UnitQueries,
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
    fn note(&self, op: i32, a: i64, b: i64) {
        if let Some(owner) = self.capture {
            owner.unit_notes().update(op, a, b);
        }
    }
}

impl TickData for LiveTick<'_> {
    fn record(&self) -> Option<crate::units::store::EeUnitRecord> {
        self.world.update_record(self.id, self.queries.unit)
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
        self.inspect_class(|w, _, _, _| Some(crate::world::WorldView::from_world(w)?.in_cinematic()))
            .unwrap_or_default()
    }
    fn tick_ms(&self) -> i32 {
        self.inspect_class(|w, _, _, _| Some(crate::world::WorldView::from_world(w)?.tick_ms() as i32))
            .unwrap_or_default()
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
        crate::units::uc_is::is_priest(self.queries.class)
    }
    fn stats_power(&self) -> i32 {
        self.inspect_class(|_, u, _, _| Some(u.stats()?.upgrade().fields.mPower)).unwrap_or_default()
    }
    fn game_time(&self) -> u32 {
        self.inspect_class(|w, _, _, _| Some(crate::world::WorldView::from_world(w)?.game_time() as u32))
            .unwrap_or_default()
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
            elapsed: crate::world::WorldView::from_world(world).map_or(0, |w| w.tick_ms() as i32),
        }
    }
    fn harvest(&self, resource: i32) -> Harvest {
        if let Some(recording) = self.capture {
            recording.unit_notes().update(55, i64::from(resource), 1);
        }
        let id = self.queries.resolve(self.world).unit().and_then(|u| u.rts.mPlayer);
        Harvest { resource, player: crate::units::rec::player_handle_in(self.world, id) }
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
}

impl UpdateSteps for LiveUpdate<'_> {
    type Data<'w> = LiveTick<'w>;
    fn phase<R>(&mut self, run: impl FnOnce(&mut Self::Data<'_>) -> R) -> R {
        self.owner
            .update(|world| run(&mut LiveTick { world, id: self.id, queries: self.queries, capture: self.capture }))
    }
    fn calamity_camouflage(&self) -> bool {
        self.calamities.is_active(0x17)
    }
    fn saved_groups_reset(&mut self) {
        self.note(56, 0, 0);
        let player = crate::units::player_units::Roster::OwnerOf(self.queries.unit);
        crate::units::player_stats::series(player, 7).raise(self.owner, 1);
    }
    fn opacity_chain(&mut self, opacity: f32) {
        self.note(52, i64::from(opacity.to_bits()), 0);
        crate::units::player_rest::game::CloakChange::Opacity(opacity).apply_for(self.owner, self.queries.unit);
    }
    fn goal_queues(&mut self) {
        self.note(51, 0, 0);
        crate::units::goals::tick(self.owner, &self.queries);
    }
    fn hide_conversion_effects(&mut self) {
        self.note(46, 0, 0);
        people::hide_effects(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
        );
    }
    fn release_conversion_effect(&mut self) {
        self.note(45, 0, 0);
        crate::units::cu_world::release_conversion_effect(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            self.queries.unit,
        );
    }
    fn continue_production(&mut self) {
        self.note(41, 0, 0);
        let should_start = self.owner.inspect(|world| {
            self.queries
                .resolve(world)
                .unit()
                .is_some_and(|u| u.complex.mProductionTime == 0 && !u.complex.mBuildQueue.is_empty())
        });
        if should_start {
            crate::units::cu_body::start_production(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                self.queries.unit,
            );
        }
    }
    fn done(&mut self) {
        self.note(38, 0, 0);
    }
    fn goal_work(&mut self) {
        let unit = self.queries.unit;
        let call = self.owner.update(|world| {
            let step = crate::units::step::UnitStep::for_tick(world, unit);
            if step.capture {
                step.world.shared.recording.unit_notes().update(36, 0, 0);
            }
            step.current_goal_call(crate::units::rust_goal::GoalAction::Work)
        });
        call.invoke_in(self.owner, (unit, 0));
    }
    fn regenerate_power(&mut self) {
        self.note(31, 0, 0);
        crate::units::cls_status_host::ee_units_st_power_in(self.owner, self.queries.class, self.queries.unit);
    }
    fn refresh_sound(&mut self) {
        self.note(30, 0, 0);
        crate::units::uc_body::refresh_sound(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
        );
    }
    fn turrets(&mut self) {
        self.note(22, 0, 0);
        crate::units::uc_body::game::Game::for_owner(self.owner).update_turrets(self.queries.unit);
    }

    fn physics_step(&mut self) {
        self.note(21, 0, 0);
        crate::units::pm::step_of_class_in(self.owner, self.queries.class, self.queries.unit);
    }
    fn wheels(&mut self) {
        self.note(23, 0, 0);
        update_wheels(&mut crate::units::uc_body::game::Game::for_owner(self.owner), self.queries.unit);
    }
    fn orbitals(&mut self) {
        self.note(24, 0, 0);
        update_orbitals(&mut crate::units::uc_body::game::Game::for_owner(self.owner), self.queries.unit);
    }
    fn effects(&mut self) {
        self.note(25, 0, 0);
        update_effects(self.owner, self.queries.class, self.queries.unit);
    }
    fn update_citizen(&mut self) {
        self.note(42, 0, 0);
        people::citizen(self.owner, self.queries.class, self.queries.unit);
    }
    fn update_conversion(&mut self) {
        self.note(43, 0, 0);
        // Conversion runs last, after returning control to the command handler.
        self.conversion_due = true;
    }
    fn camouflage_timer(&mut self) {
        self.note(28, 0, 0);
        crate::units::cls_status_host::ee_units_st_camouflage_in(self.owner, self.queries.class, self.queries.unit);
    }
    fn animate(&mut self) -> u32 {
        self.note(29, 0, 0);
        animate(&mut crate::units::uc_body::game::Game::for_owner(self.owner), self.queries.class, self.queries.unit)
    }
    fn fanaticism_color(&mut self) {
        self.note(32, 0, 0);
        crate::units::cu_life::pulse_live_colors(self.owner, self.queries.unit);
    }
    fn fire_on_attack_frame(&mut self, steps: u32, frame: u32) {
        // The trace sign-extends the step count but zero-extends the original frame.
        self.note(33, i64::from(steps as i32), i64::from(frame));
        fire_on_attack_frame(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
            steps,
            frame,
        );
    }
    fn regenerate(&mut self) {
        self.note(37, 0, 0);
        regenerate(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
        );
    }
    fn animal(&mut self) {
        self.note(39, 0, 0);
        crate::units::uc_body::update_animal(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
        );
    }
    fn update_building(&mut self) {
        self.note(53, 0, 0);
        crate::units::uc_body::update_building(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
        );
    }
    fn resource_unit(&mut self) {
        self.note(40, 0, 0);
        update_resource_unit(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
        );
    }
    fn next_flight_state(&mut self) -> u32 {
        self.note(49, 0, 0);
        crate::units::ucn_noted::ee_units_ucn_next_flight_state(self.owner, self.queries.class, self.queries.unit)
    }
    fn update_armed(&mut self) {
        self.note(54, 0, 0);
        ucb_release::update_armed(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            self.queries.class,
            self.queries.unit,
        );
    }
    fn deplete_mine(&mut self, mine: u64) {
        self.note(60, 0, 0);
        crate::units::eu_body::game::deplete_resource_in(self.owner, mine, 1);
    }
    fn add_resource(&mut self, harvest: Harvest) {
        crate::units::player_kind::add_resource(self.owner, harvest.player, harvest.resource, 1);
    }
}
