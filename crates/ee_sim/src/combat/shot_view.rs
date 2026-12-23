//! Live shot operations. World reads produce owned values before any call that can
//! change the current order, class, physics model or visibility.

use super::shots::{AttackTarget, Flight, FlightTimer, IgnitionRoll, Impact, ImpactEffect, ShotAnimation, ShotEnd};
use crate::combat::world_views::stats_in;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::units::{
    audio::{self, Playback},
    step::UnitStep,
    uc_body::UnitEdit,
    unit_queries::{Target, UnitQueries},
};
#[cfg(not(test))]
use crate::units::{cu_body, rust_goal::GoalAction, uc_body};
use crate::world::effects::{EffectPlace, EffectRequest};
use crate::world::{game_hooks::GameWorld, goal::GoalKind, view::UnitView};

pub(super) struct Shot<'a> {
    pub owner: &'a dyn GameWorld,
    #[cfg(not(test))]
    pub action: Option<&'a crate::units::upd_entry::ActionEntry>,
    #[cfg_attr(test, allow(dead_code))]
    pub capture: crate::combat::cg_query::CaptureScope,
    pub unit: Option<UnitHandle>,
    pub class: Option<UnitClassHandle>,
}

fn attack_target(world: &crate::World, goal: Option<GoalId>) -> Option<UnitHandle> {
    match world.goals().kind_state(goal) {
        Some(GoalKind::AttackUnit(a)) => a.target,
        _ => None,
    }
}

impl ImpactEffect {
    fn queue(self, world: &mut crate::World, unit: Option<UnitHandle>) {
        use ee_base::math::types::Ge3DPoint;
        let request = match self {
            Self::Splash { graphic, at: [x, y, z] } => {
                EffectRequest { graphic_effect: graphic, place: EffectPlace::Placed { at: Ge3DPoint { x, y, z } } }
            }
            Self::Death { graphic, at: [x, y, z], project } => {
                // Project against the published map, which can differ from the map under construction.
                let height = if project { crate::terrain::ground::project_in(world, 0, [x, y, z])[2] } else { z };
                UnitEdit::Position(x, y, Some(height)).apply_in(world, unit);
                EffectRequest {
                    graphic_effect: graphic,
                    place: EffectPlace::Unit {
                        unit: UnitHandle::opt_u64(unit),
                        keeps_unit: false,
                        tag_point: 0,
                        goal_index: 0,
                    },
                }
            }
        };
        world.emit_effect(request);
    }
}

enum AnimationStage {
    Impact(Option<ImpactEffect>),
    Animation,
    Resume,
}

impl AnimationStage {
    fn advance(
        self,
        step: UnitStep<'_>,
        class: Option<UnitClassHandle>,
        animation: ShotAnimation,
    ) -> std::ops::ControlFlow<Flight, Self> {
        use std::ops::ControlFlow::{Break, Continue};
        let unit = step.handle;
        if let AnimationStage::Impact(effect) = self {
            if let Some(effect) = effect {
                effect.queue(step.world, UnitHandle::from_u64(unit));
                if step.world.has_outputs() {
                    return Continue(AnimationStage::Impact(None));
                }
            }
            Shot::impact_physics(step, class);
            return Continue(AnimationStage::Animation);
        }
        let w = step.world;
        let Some(key) = step.key else { return Break(Flight::default()) };
        match animation {
            ShotAnimation::Impact(_) => {
                let Some(u) = w.units_mut().get_mut(key) else { return Break(Flight::default()) };
                u.complex.mCollisionResolutionCount = 0.;
                if let Some(list) = u.waypoints.as_deref_mut() {
                    list.clear();
                }
                Break(Flight::from_unit(w, w.units().get(key).unwrap()))
            }
            ShotAnimation::Rotting => {
                let time = w.unit_classes().by_handle(class).map_or(0, |c| c.fields.mRottingTime);
                if let Some(u) = w.units_mut().get_mut(key) {
                    u.complex.mRottingAwayTime = time;
                }
                Break(Flight::default())
            }
        }
    }
}

enum PostFire {
    Fired,
    Clear,
    Restore,
    Ignite,
    Roll(IgnitionRoll),
}

enum Resume {
    #[cfg(not(test))]
    Sight(crate::units::sight_host::PreparedSight, [u32; 2], bool),
    Notify(crate::world::ui_posts::IconRefresh, bool),
    Cast(crate::tech::calamity_record::CastAdmission),
    Done(i32),
}

impl PostFire {
    fn advance(self, step: &mut UnitStep<'_>) -> Result<Resume, crate::world::game_hooks::PendingDraw> {
        let unit = step.handle;
        let sight = match self {
            Self::Fired => {
                let sight = Shot::after_fire(step) > 0.;
                #[cfg(not(test))]
                if sight {
                    if let Some((prepared, point)) =
                        crate::units::sight_host::PreparedSight::complex(step.world, unit, None)
                    {
                        return Ok(Resume::Sight(prepared, point, false));
                    }
                }
                sight
            }
            Self::Clear | Self::Restore => true,
            Self::Ignite => false,
            Self::Roll(roll) => {
                let goal = Flight::read(step.world, UnitHandle::from_u64(unit)).goal;
                return Ok(Shot::try_fire(step, roll).map_or(Resume::Done(goal), Resume::Cast));
            }
        };
        let w = &mut *step.world;
        if matches!(self, Self::Fired | Self::Clear) {
            if let Some(notice) = crate::units::eu_body::set_points_in(w, unit, 0) {
                return Ok(Resume::Notify(notice, sight));
            }
        }
        #[cfg(not(test))]
        if sight {
            if let Some((prepared, point)) = crate::units::sight_host::PreparedSight::complex(w, unit, None) {
                return Ok(Resume::Sight(prepared, point, true));
            }
        }
        let flight = Flight::read(w, UnitHandle::from_u64(unit));
        if flight.unit_type == super::shots::TYPE_FLAMING_ARROW && Shot::can_ignite(w, UnitHandle::from_u64(unit)) {
            let draw = w.try_gameplay_draw()?;
            return Self::Roll(IgnitionRoll::from_draw(draw)).advance(step);
        }
        Ok(Resume::Done(flight.goal))
    }
}

impl Shot<'_> {
    pub(super) fn source(&self) -> UnitQueries {
        UnitQueries { unit: UnitHandle::opt_u64(self.unit), class: self.class }
    }
    pub(super) fn flight(&self, sim_world: &crate::World) -> Flight {
        crate::units::rec::with_world_unit_in(self.owner, self.unit, |w, _, u| Flight::from_unit(w, u), sim_world)
            .unwrap_or_default()
    }
    pub(super) fn impact(source: &Target<'_>) -> Impact {
        let w = source.world;
        let u = source.view();
        let links = source.dispatch_class().map(|c| &c.links);
        Impact {
            tile_height: u.as_ref().and_then(|u| u.tile_in(w)).map_or(0., |tile| tile.height()),
            position: u.filter(|u| u.is_complex()).map_or([0.; 3], |u| u.location_in(w)),
            splash: links.map_or(0, |l| l.mSplashEffect.raw() as u64),
            death: links.map_or(0, |l| l.mDeathEffect.raw() as u64),
        }
    }
    /// Finish position and physics together unless the effect queues a
    /// callback. SetAnimation can replace the shot, so reset the live path
    /// and read the next fire/unload decision only after it returns.
    pub(super) fn animate(&self, animation: ShotAnimation, sim_world: &mut crate::World) -> Flight {
        use std::ops::ControlFlow::{Break, Continue};
        let mut stage = match animation {
            ShotAnimation::Impact(effect) => AnimationStage::Impact(effect),
            ShotAnimation::Rotting => AnimationStage::Animation,
        };
        loop {
            if let AnimationStage::Animation = stage {
                #[cfg(not(test))]
                cu_body::set_animation(
                    &mut cu_body::game::Game::for_owner(self.owner),
                    UnitHandle::opt_u64(self.unit),
                    i64::from(animation.index()),
                    -1,
                    false,
                    sim_world,
                );
                stage = AnimationStage::Resume;
            }
            let next = stage.advance(UnitStep::for_tick(sim_world, self.unit), self.class, animation);
            self.owner.flush_outputs_in(sim_world);
            #[cfg(test)]
            self.owner.observe_phase(sim_world);
            match next {
                Break(flight) => return flight,
                Continue(resume) => stage = resume,
            }
        }
    }

    fn impact_physics(step: UnitStep<'_>, class: Option<UnitClassHandle>) {
        let world = &mut *step.world;
        let sound = step
            .key
            .and_then(|id| UnitView::from_world_id(world, id))
            .and_then(|view| stats_in(world, &view))
            .map_or(0, |stats| stats.links().mDeathSound.raw() as u64);
        if sound != 0 {
            let at = crate::units::uck_dispatch::SpatialSound::read(
                world,
                step.handle,
                crate::units::unit_queries::DispatchClass::Given(class),
            )
            .parameters(world, sound);
            audio::Cue::new(world, sound).queue(world, Playback::Spatial(at));
        }
        if let Some(u) = step.combat_unit() {
            u.complex.mCurrentPhysicsAction = 2;
        }
    }
    /// Firing can retarget or replace the projectile. Resolve its current attack
    /// and sight together, before changing visibility or hit points.
    fn after_fire(step: &mut UnitStep<'_>) -> f32 {
        let Some(key) = step.key else { return 0. };
        let w = &mut *step.world;
        let flight = Flight::read(w, UnitHandle::from_u64(step.handle));
        if flight.untints_target() {
            let goal = UnitView::from_world_id(w, key).and_then(|u| u.goal_id());
            let target = attack_target(w, goal);
            if UnitView::from_world_handle(w, target).is_some_and(|u| u.is_complex()) {
                UnitEdit::Tinted(false).apply_in(w, target);
            }
        }
        let Some(u) = UnitView::from_world_id(w, key) else { return 0. };
        stats_in(w, &u).map_or(0., |stats| stats.upgrade().fields.mLineOfSight + u.sight())
    }
    fn can_ignite(w: &crate::World, unit: Option<UnitHandle>) -> bool {
        let set = w
            .calamity_classes
            .class(crate::tech::calamity_class::ClassKey::Index(0x17))
            .map_or(0, |c| c.unit_set as usize);
        let Some(cx) = UnitView::from_world_handle(w, unit).and_then(|v| v.complex_unit_in(w)) else { return false };
        let Some(goal) = cx.goal_id().and_then(|id| w.goals().get(id)) else { return false };
        if i32::from(goal.kind) != super::shots::GOAL_ATTACK_UNIT {
            return false;
        }
        let target = attack_target(w, cx.goal_id());
        let target_type = UnitView::from_world_handle(w, target)
            .and_then(|t| t.class_in(w))
            .map_or(0, |class| class.unit_type() as u32);
        crate::app::unit_sets::contains_in(w, set, target_type)
    }
    fn try_fire(step: &mut UnitStep<'_>, roll: IgnitionRoll) -> Option<crate::tech::calamity_record::CastAdmission> {
        use crate::tech::calamity_record::{CastOrder, CastTarget};

        let w = &mut *step.world;
        if !w.calamity_classes.loaded() {
            return None;
        }
        let power = crate::tech_consts::EECivPowerID::kCivPowerFlamingArrows as i32;
        let chance = w.tech().civ.power(power).map_or(0., |p| p.mChance as f32);
        if !roll.succeeds(chance) {
            return None;
        }
        let source = step.key.and_then(|id| w.units().get(id));
        let player = source.and_then(|s| s.rts.mPlayer).and_then(|id| w.player(id)).map_or(0, |p| p.raw_id());
        let goal = source
            .and_then(|u| u.unit.mComplexUnit)
            .and_then(|id| w.units().get(id))
            .and_then(|cx| cx.complex.mGoalState);
        let target = attack_target(w, goal);
        let tid = crate::units::rec::unit_in(w, UnitHandle::opt_u64(target)).map_or(0, |t| t.rts.mUnitID);
        Some(CastOrder { class: 0x18, caster: u32::MAX, player, target: CastTarget::Unit(tid) }.issue(w))
    }

    /// Run local edits together up to the next sight, UI, RNG or cast callback.
    /// Each callback may replace the shot or its goal before we continue.
    pub(super) fn settle_projectile(&self, sim_world: &mut crate::World) -> i32 {
        use crate::world::game_hooks::DrawStep::{Done, Wait};
        let mut phase = PostFire::Fired;
        loop {
            let mut initial = Some(phase);
            let next = self.owner.draw_phase(
                |world, resumed| {
                    let phase = match resumed {
                        Some(((), draw)) => PostFire::Roll(IgnitionRoll::from_draw(draw)),
                        None => initial.take().expect("one projectile phase"),
                    };
                    match phase.advance(&mut UnitStep::for_tick(world, self.unit)) {
                        Err(wait) => Wait((), wait),
                        Ok(next) => Done(Some(next)),
                    }
                },
                sim_world,
            );
            let Some(next) = next else { return -1 };
            phase = match next {
                #[cfg(not(test))]
                Resume::Sight(prepared, point, on) => {
                    prepared.run(self.owner, point, on, sim_world);
                    if on {
                        PostFire::Ignite
                    } else {
                        PostFire::Clear
                    }
                }
                Resume::Notify(notice, sight) => {
                    notice.deliver(sim_world);
                    if sight {
                        PostFire::Restore
                    } else {
                        PostFire::Ignite
                    }
                }
                Resume::Cast(admission) => {
                    let _ = admission.finish(self.owner, sim_world);
                    return self.flight(sim_world).goal;
                }
                Resume::Done(goal) => return goal,
            };
        }
    }
    fn remains(&self) -> crate::units::uc_create::RemainsSource {
        crate::units::uc_create::RemainsSource::Projectile(self.source())
    }
    pub(super) fn target(source: &Target<'_>) -> AttackTarget {
        let w = source.world;
        let goal = source.view().and_then(|u| u.goal_id());
        let target = UnitView::from_world_handle(w, attack_target(w, goal));
        let health = target.as_ref().map_or(0, |u| u.hit_points() as i32);
        let mut out = AttackTarget { goal, health, ..Default::default() };
        if health < 1 {
            let (x, y) = target.map_or((0, 0), |u| u.tile_xy());
            let z = w.map().and_then(|m| m.tile(x, y)).map_or(0., |t| t.height());
            out.tile = [x as f32, y as f32, z];
        } else {
            out.container = target
                .and_then(|u| u.complex_unit_in(w))
                .and_then(|u| u.container_id())
                .and_then(|id| w.units().key_of(id));
        }
        out
    }
    /// Capture the state just written before releasing the final edit.
    /// A torpedo transform or pending output requires a later live sample.
    pub(super) fn finish(&self, end: ShotEnd, capture: bool, sim_world: &mut crate::World) -> ShotResult {
        if matches!(end, ShotEnd::Action) {
            return ShotResult::default();
        }
        let committed = end.commit(UnitStep::for_tick(sim_world, self.unit), capture);
        #[cfg(not(test))]
        if let Some(dot) = committed.dot {
            dot.apply(crate::app::minimap::live::Movement::Hide, sim_world);
        }
        committed.result
    }
}

struct CommittedShot {
    result: ShotResult,
    #[cfg(not(test))]
    dot: Option<crate::app::minimap::live::UnitDot>,
}

impl ShotEnd {
    fn commit(self, mut step: UnitStep<'_>, capture: bool) -> CommittedShot {
        #[cfg(not(test))]
        let mut dot = None;
        let water = match self {
            ShotEnd::Retire => {
                step.retire_missile();
                #[cfg(not(test))]
                {
                    dot = step
                        .key
                        .and_then(|id| step.world.units().get(id))
                        .and_then(|record| crate::app::minimap::live::UnitDot::read(step.world, record));
                }
                None
            }
            ShotEnd::Motion(timer) => step.finish_motion(timer),
            ShotEnd::Action => unreachable!(),
        };
        let facts = if capture && water.is_none() && !step.world.has_outputs() {
            step.key
                .and_then(|id| UnitView::from_world_id(step.world, id))
                .map(|u| super::capture_units::facts::facts_in(step.world, &u))
        } else {
            None
        };
        CommittedShot {
            result: ShotResult { water, facts },
            #[cfg(not(test))]
            dot,
        }
    }
}

#[derive(Default)]
pub(super) struct ShotResult {
    pub water: Option<[[f32; 4]; 4]>,
    pub facts: Option<super::capture_units::UnitFacts>,
}

impl UnitStep<'_> {
    fn retire_missile(&mut self) {
        let w = &mut *self.world;
        let Some(u) = self.key.and_then(|id| w.units().get(id)) else { return };
        let cost = u.unit.mUnitClass.and_then(|id| w.class(id)).map_or(0, |c| c.fields.mWeight);
        if cost > 0 {
            let owner = u.rts.mPlayer;
            if let Some(pl) = owner.and_then(|player| w.player_mut(player)) {
                pl.saved.mPopulationCount -= cost;
            }
        }
    }

    /// Rotting, opacity and both flight clocks are record-only work.
    fn finish_motion(&mut self, timer: FlightTimer) -> Option<[[f32; 4]; 4]> {
        let w = &mut *self.world;
        let id = self.key?;
        let flight = Flight::read(w, UnitHandle::from_u64(self.handle));
        #[cfg(not(test))]
        if flight.command == super::shots::A_UNIT_ROTTING {
            crate::units::ucp_people::game::rotting_time(w, self.handle);
        }
        if let Some(opacity) = timer.fade(flight.command, || {
            let u = UnitView::from_world_id(w, id).expect("a live unit");
            if u.is_complex() {
                u.location_in(w)[2]
            } else {
                u.tile_in(w).map_or(0., |t| t.height())
            }
        }) {
            crate::units::player_rest::CloakChange::Opacity(opacity).apply_in(w.units_mut(), self.handle);
        }
        let clock = w.unit_clock();
        let elapsed = clock.map_or(1, |p| if p.mTickTimeMs == 0 { 1 } else { p.mTickTimeMs });
        let (time, cloak) = timer.changes(flight, elapsed);
        let unit = w.units_mut().get_mut(id)?;
        if let Some(time) = time {
            unit.complex.mFlightTime = time;
        }
        if let Some(cloak) = cloak {
            unit.complex.mCloaked = cloak as u32;
        }
        if matches!(timer, FlightTimer::Torpedo) && flight.location[2] > 0. {
            let mut m = UnitView::from_world_id(w, id).map_or([[0.; 4]; 4], |u| u.transform_in(w));
            m[2][3] = 0.;
            return Some(m);
        }
        None
    }
}

#[cfg(not(test))]
impl Shot<'_> {
    pub(super) fn unload(&self, x: i32, y: i32, sim_world: &mut crate::World) {
        crate::units::cu_cargo::unload_cargo_at_tile(
            &mut cu_body::game::Game::for_owner(self.owner),
            UnitHandle::opt_u64(self.unit),
            i64::from(x),
            i64::from(y),
            false,
            sim_world,
        );
    }
    pub(super) fn kill_cargo(&self, sim_world: &mut crate::World) {
        crate::units::cu_cargo::kill_cargo(
            &mut cu_body::game::Game::for_owner(self.owner),
            UnitHandle::opt_u64(self.unit),
            sim_world,
        );
    }
    pub(super) fn fire(&self, sim_world: &mut crate::World) {
        crate::units::ucn_noted::fire_shot(
            self.owner,
            crate::units::unit_queries::UnitQueries { class: self.class, unit: UnitHandle::opt_u64(self.unit) },
            sim_world,
        );
    }
    pub(super) fn announce_hit(&self, sim_world: &mut crate::World) {
        sim_world.announce_unit(ee_data::mod_events::SimEvent::ProjectileHit, self.unit, &[]);
    }
    pub(super) fn start_action(&self, action: i32, sim_world: &mut crate::World) {
        cu_body::start_action(
            &mut cu_body::game::Game::for_owner(self.owner),
            UnitHandle::opt_u64(self.unit),
            i64::from(action),
            sim_world,
        );
    }
    pub(super) fn action_changed(&self, sim_world: &mut crate::World) {
        crate::units::uck_kinds::game::action_in_scope_in(
            self.owner,
            self.capture,
            self.class,
            UnitHandle::opt_u64(self.unit),
            sim_world,
        );
    }
    pub(super) fn create_remains(&self, sim_world: &mut crate::World) {
        self.remains().spawn(self.owner, sim_world);
    }
    pub(super) fn retarget(&self, goal: Option<GoalId>, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::goal_obj::invoke_in(
            self.owner,
            goal,
            GoalAction::SetTarget,
            (UnitHandle::opt_u64(target), 0),
            sim_world,
        );
    }
    pub(super) fn switch_to_ground(&self, previous: Option<GoalId>, sim_world: &mut crate::World) {
        let mut point = [0.; 3];
        crate::units::goal_calls::goal_point_in(
            self.owner,
            GoalAction::Location,
            previous,
            0,
            &mut point,
            true,
            sim_world,
        );
        crate::units::goals::CombatOrder::SwitchToGround { point, previous }.assign(
            self.owner,
            UnitHandle::opt_u64(self.unit),
            sim_world,
        );
    }
    pub(super) fn attack_ground(&self, point: [f32; 3], sim_world: &mut crate::World) {
        crate::units::goals::CombatOrder::Ground { point, flag: false }.assign(
            self.owner,
            UnitHandle::opt_u64(self.unit),
            sim_world,
        );
    }
    pub(super) fn base_action(&self, sim_world: &mut crate::World) {
        self.action.expect("shot action").run(
            self.owner,
            self.class,
            crate::units::actions::ActionSequence::Base,
            sim_world,
        );
    }
    pub(super) fn step_physics(&self, sim_world: &mut crate::World) {
        crate::units::pm::step_of_class_in(self.owner, self.class, self.unit, sim_world);
    }
    pub(super) fn orbitals(&self, sim_world: &mut crate::World) {
        crate::units::uc_rest::update_orbitals(&mut uc_body::game::Game::for_owner(self.owner), self.unit, sim_world);
    }
    pub(super) fn effects(&self, sim_world: &mut crate::World) {
        crate::units::uck_kinds::game::update_effects(self.owner, self.class, self.unit, sim_world);
    }
    pub(super) fn refresh_sound(&self, sim_world: &mut crate::World) {
        uc_body::refresh_sound(&mut uc_body::game::Game::for_owner(self.owner), self.class, self.unit, sim_world);
    }
    pub(super) fn water_plane(&self, m: [[f32; 4]; 4], sim_world: &mut crate::World) {
        crate::combat::cg_view::cg_set_transformation(
            self.owner,
            self.unit,
            &ee_base::math::types::GeTransformation { m },
            sim_world,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::cg_query::CaptureScope;
    use crate::combat::goal_attack::EeCombatAttackGoal;
    use crate::combat::regions::{regions_order_in, regions_restore_in, EeCombatUnitRegions};
    use crate::ids::{ClassId, GoalId, PlayerId, StatsHandle, UnitId};
    use crate::world::{Player, Unit, UnitClass, UnitClassUpgrade};
    use std::sync::Mutex;

    struct TestOwner(Mutex<crate::World>);

    impl GameWorld for TestOwner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            f(&self.0.try_lock().expect("non-reentrant World read"));
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            f(&mut self.0.try_lock().expect("non-reentrant World write"));
        }
    }

    struct SessionIds {
        shot_id: UnitId,
        target_id: UnitId,
        container_id: UnitId,
        shot_handle: Option<UnitHandle>,
        target_handle: Option<UnitHandle>,
        container_handle: Option<UnitHandle>,
        class_handle: UnitClassHandle,
        goal_id: GoalId,
    }

    fn build_world(seed_offset: i32, has_cargo: bool) -> (TestOwner, SessionIds) {
        let owner = TestOwner(Mutex::new(crate::World::new()));
        let owner_dyn: &dyn GameWorld = &owner;
        let ids = owner_dyn.update(|w| {
            let class_id = ClassId::new(0);
            let remains_id = ClassId::new(1);
            w.unit_classes_mut().assign_slots(2);
            let class_handle = w.unit_classes_mut().alloc_pending();
            let remains_handle = w.unit_classes_mut().alloc_pending();
            w.unit_classes_mut().set_slot(class_id, Some(class_handle));
            w.unit_classes_mut().set_slot(remains_id, Some(remains_handle));
            {
                let mut cls = UnitClass::new();
                cls.fields.mUnitType = 0x2d5;
                cls.fields.mIsProjectile = true;
                cls.fields.mRottingTime = 40 + seed_offset;
                cls.fields.mWeight = 3 + seed_offset;
                cls.links.mSplashEffect =
                    crate::world::unit_class_fields::GraphicEffectHandle::from_raw((100 + seed_offset) as usize);
                cls.links.mDeathEffect =
                    crate::world::unit_class_fields::GraphicEffectHandle::from_raw((200 + seed_offset) as usize);
                cls.links.mRemainsClass = Some(remains_id);
                let slot = w.unit_classes_mut().by_handle_mut(class_handle).unwrap();
                slot.fields = cls.fields;
                slot.links = cls.links;
            }

            let mut stats = UnitClassUpgrade::new(None);
            stats.fields.mLineOfSight = 10.0 + seed_offset as f32;
            let stats_handle = StatsHandle::from_u64(w.register_upgrade(stats));

            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = 1;
            player.saved.mPopulationCount = 50 + seed_offset;
            w.set_player(PlayerId::new(1).unwrap(), player);

            let (shot_id, handle) = w.units_mut().insert(Box::new(Unit::new(true)), true);
            let shot_handle = UnitHandle::from_u64(handle);
            let (target_id, handle) = w.units_mut().insert(Box::new(Unit::new(true)), true);
            let target_handle = UnitHandle::from_u64(handle);
            let (container_id, handle) = w.units_mut().insert(Box::new(Unit::new(true)), true);
            let container_handle = UnitHandle::from_u64(handle);
            let (cargo_id, _) = w.units_mut().insert(Box::new(Unit::new(true)), true);

            let goal_id = w.goals_mut().alloc(super::super::shots::GOAL_ATTACK_UNIT as u8, false, 0);
            w.goals_mut().get_mut(goal_id).unwrap().state =
                GoalKind::AttackUnit(EeCombatAttackGoal { target: target_handle, ..Default::default() });

            {
                let target = w.units_mut().get_mut(target_id).unwrap();
                target.rts.mObjectKind.mValue = 2;
                target.rts.mUnitID = 0x0100_0002;
                target.rts.mIsValid = true;
                target.unit.mHitPoints = 25 + seed_offset;
                target.unit.mComplexUnit = Some(target_id);
                target.complex.mIsTinted = true;
                target.complex.mContainer = Some(container_id);
            }
            {
                let container = w.units_mut().get_mut(container_id).unwrap();
                container.rts.mObjectKind.mValue = 2;
                container.rts.mUnitID = 0x0100_0003;
                container.rts.mIsValid = true;
                container.unit.mComplexUnit = Some(container_id);
            }
            {
                let shot = w.units_mut().get_mut(shot_id).unwrap();
                shot.rts.mObjectKind.mValue = 2;
                shot.rts.mUnitID = 0x0100_0001;
                shot.rts.mIsValid = true;
                shot.rts.mPlayer = PlayerId::new(1);
                shot.rts.mTileX = 4 + seed_offset;
                shot.rts.mTileY = 5;
                shot.unit.mHitPoints = 10 + seed_offset;
                shot.unit.mUnitClass = Some(class_id);
                shot.unit.mStats = stats_handle;
                shot.unit.mComplexUnit = Some(shot_id);
                shot.complex.mGoalState = Some(goal_id);
                shot.complex.mSight = 2.5;
                shot.complex.mFlightTime = 15 + seed_offset;
                shot.complex.mCloaked = 7;
                if has_cargo {
                    shot.complex.mCargo = vec![Some(cargo_id)];
                }
                shot.physical_model.location.m[0][3] = 1.0 + seed_offset as f32;
                shot.physical_model.location.m[1][3] = 2.0 + seed_offset as f32;
                shot.physical_model.location.m[2][3] = 9.0 + seed_offset as f32;
            }

            SessionIds {
                shot_id,
                target_id,
                container_id,
                shot_handle,
                target_handle,
                container_handle,
                class_handle,
                goal_id,
            }
        });
        (owner, ids)
    }

    #[test]
    fn death_effect_observes_the_new_position_before_impact_physics() {
        use crate::world::outputs::Output;
        struct Observe {
            session: TestOwner,
            id: UnitId,
            physics: Mutex<Vec<u32>>,
        }
        impl GameWorld for Observe {
            fn write(&self, _: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
                let mut world = self.session.0.try_lock().unwrap();
                edit(&mut world);
            }
            fn observe_phase(&self, world: &mut crate::World) {
                let u = world.units().get(self.id).unwrap();
                assert_eq!(u.physical_model.location.m[2][3], 5.5);
                let mut physics = self.physics.lock().unwrap();
                physics.push(u.complex.mCurrentPhysicsAction);
                if physics.len() == 1 {
                    let events = world.take_outputs().unwrap();
                    assert!(matches!(
                        events.as_slice(),
                        [Output::Effect { request: EffectRequest { graphic_effect: 200, .. }, reserved: None }]
                    ));
                    world.units_mut().get_mut(self.id).unwrap().unit.mStats = None;
                }
            }
        }
        let (session, ids) = build_world(0, false);
        session.0.lock().unwrap().units_mut().get_mut(ids.shot_id).unwrap().complex.mCurrentPhysicsAction = 1;
        let owner = Observe { session, id: ids.shot_id, physics: Mutex::default() };
        let shot = Shot {
            owner: &owner,
            capture: CaptureScope::default(),
            unit: ids.shot_handle,
            class: Some(ids.class_handle),
        };
        shot.owner.update(|sim_world| {
            shot.animate(
                ShotAnimation::Impact(Some(ImpactEffect::Death { graphic: 200, at: [3., 4., 5.5], project: false })),
                sim_world,
            )
        });
        assert_eq!(*owner.physics.lock().unwrap(), [1, 2, 2]);
    }

    #[test]
    fn remains_use_the_class_and_position_after_the_action_callback() {
        let (world, ids) = build_world(0, false);
        let owner: &dyn GameWorld = &world;
        let shot =
            Shot { owner, capture: CaptureScope::default(), unit: ids.shot_handle, class: Some(ids.class_handle) };
        let remains = shot.remains();
        assert_eq!(owner.inspect(|w| remains.placement(w)).unwrap().1.m[2][3], 9.);
        let ordinary = crate::units::uc_create::RemainsSource::Dying(UnitHandle::opt_u64(ids.shot_handle));
        assert!(owner.inspect(|w| ordinary.placement(w)).is_none());
        owner.update(|w| {
            w.unit_classes_mut().by_handle_mut(ids.class_handle).unwrap().fields.mIsProjectile = false;
            w.units_mut().get_mut(ids.shot_id).unwrap().physical_model.location.m[2][3] = 17.;
        });
        assert!(owner.inspect(|w| remains.placement(w)).is_none());
        let (request, transform) = owner.inspect(|w| ordinary.placement(w)).unwrap();
        assert_eq!((request.target, transform.m[2][3]), (UnitHandle::opt_u64(ids.shot_handle), 17.));
        owner.update(|w| w.unit_classes_mut().by_handle_mut(ids.class_handle).unwrap().fields.mIsProjectile = true);
        assert_eq!(owner.inspect(|w| remains.placement(w)).unwrap().1.m[2][3], 17.);
    }

    #[test]
    fn missing_sound_stats_do_not_skip_impact_physics() {
        let (world, ids) = build_world(0, false);
        let owner: &dyn GameWorld = &world;
        let shot =
            Shot { owner, capture: CaptureScope::default(), unit: ids.shot_handle, class: Some(ids.class_handle) };
        owner.update(|w| w.units_mut().get_mut(ids.shot_id).unwrap().unit.mStats = None);
        shot.owner.update(|sim_world| shot.animate(ShotAnimation::Impact(None), sim_world));
        owner.inspect(|w| assert_eq!(w.units().get(ids.shot_id).unwrap().complex.mCurrentPhysicsAction, 2));
    }

    #[test]
    fn projectile_and_missile_timers_use_only_a_published_or_standalone_clock() {
        let (world, ids) = build_world(0, false);
        let owner: &dyn GameWorld = &world;
        let shot =
            Shot { owner, capture: CaptureScope::default(), unit: ids.shot_handle, class: Some(ids.class_handle) };
        owner.update(|w| w.set_physics_rate(16, 1.));
        // Live load has a clock but has not published an RTS header.
        assert!(shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Projectile), false, sim_world))
            .water
            .is_none());
        assert_eq!(shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time, 16);
        owner.update(|w| w.set_standalone_rate(20, 1.));
        assert!(shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Projectile), false, sim_world))
            .water
            .is_none());
        assert_eq!(shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time, 66);
        assert!(shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Missile), false, sim_world))
            .water
            .is_none());
        assert_eq!(
            (
                shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time,
                shot.owner.update(|sim_world| shot.flight(sim_world)).cloak
            ),
            (16, 0)
        );
        assert!(shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Torpedo), false, sim_world))
            .water
            .is_some());
        assert_eq!(shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time, 0);
    }

    #[test]
    fn a_staged_header_does_not_borrow_the_standalone_shot_clock() {
        let header = crate::world::view_tests::FakeWorld::default();
        let (world, ids) = build_world(0, false);
        let owner: &dyn GameWorld = &world;
        let shot =
            Shot { owner, capture: CaptureScope::default(), unit: ids.shot_handle, class: Some(ids.class_handle) };
        let mut live = crate::World::new();
        let records = crate::world::WorldView::fixture(&header).fixture_records().records;
        let published = crate::world::view::PublishedWorld::new(records, &live.shared);
        owner.update(|w| {
            w.set_standalone_rate(20, 1.);
            crate::world::game_hooks::GameSession::publish(w, published);
        });
        assert!(shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Projectile), false, sim_world))
            .water
            .is_none());
        assert_eq!(shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time, 16);
        live.set_physics_rate(10, 1.);
        live.publish_clock();
        assert!(shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Projectile), false, sim_world))
            .water
            .is_none());
        assert_eq!(shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time, 116);
        live.retire_clock();
        assert!(shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Projectile), false, sim_world))
            .water
            .is_none());
        assert_eq!(shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time, 117);
    }

    #[test]
    fn final_capture_uses_committed_timers_and_population_but_waits_for_water_placement() {
        let (world, ids) = build_world(0, false);
        let shot = Shot {
            owner: &world,
            capture: CaptureScope::default(),
            unit: ids.shot_handle,
            class: Some(ids.class_handle),
        };
        let motion = shot.owner.update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Missile), true, sim_world));
        let facts = motion.facts.unwrap();
        assert_eq!((facts.flight_time, facts.cloaked, facts.population), (14, 6, 50));
        let retired = shot.owner.update(|sim_world| shot.finish(ShotEnd::Retire, true, sim_world));
        assert_eq!(retired.facts.unwrap().population, 47);
        let torpedo =
            shot.owner.update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Torpedo), true, sim_world));
        assert!(torpedo.water.is_some());
        assert!(torpedo.facts.is_none());
        assert_eq!(shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time, 13);
    }

    #[test]
    fn torpedo_finishes_both_timers_before_the_water_plane_callback() {
        let (world, ids) = build_world(0, false);
        let owner: &dyn GameWorld = &world;
        let shot =
            Shot { owner, capture: CaptureScope::default(), unit: ids.shot_handle, class: Some(ids.class_handle) };
        let m = shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Torpedo), false, sim_world))
            .water
            .unwrap();
        assert_eq!([m[0][3], m[1][3], m[2][3]], [1., 2., 0.]);
        let flight = shot.owner.update(|sim_world| shot.flight(sim_world));
        assert_eq!((flight.flight_time, flight.cloak), (14, 6));
        assert_eq!(flight.location[2], 9.);
        owner.update(|w| w.units_mut().get_mut(ids.shot_id).unwrap().physical_model.location.m[2][3] = -1.);
        assert!(shot
            .owner
            .update(|sim_world| shot.finish(ShotEnd::Motion(FlightTimer::Torpedo), false, sim_world))
            .water
            .is_none());
        assert_eq!(shot.owner.update(|sim_world| shot.flight(sim_world)).flight_time, 13);
    }

    #[test]
    fn ignition_draw_releases_the_shot_and_rechecks_the_live_goal() {
        use crate::app::unit_sets::{load_record_in, DbUnitSet};
        use crate::world::game_hooks::WorldStore;
        for installed in [false, true] {
            let (cell, ids) = build_world(0, false);
            let owner: Box<dyn GameWorld> =
                if installed { Box::new(WorldStore::new(cell.0.into_inner().unwrap())) } else { Box::new(cell) };
            let world: &dyn GameWorld = owner.as_ref();
            let key = ids.shot_id;
            world.update(|w| {
                // Slot zero is the fallback fire set. Empty sets match every target.
                let mut row = [0; std::mem::size_of::<DbUnitSet>()];
                row[std::mem::offset_of!(DbUnitSet, mID)] = 1;
                load_record_in(w, &row);
                assert!(Shot::can_ignite(w, ids.shot_handle));
                w.restore_gameplay_seed(27);
                w.observe_draws(move |_, w| w.units_mut().get_mut(key).unwrap().complex.mGoalState = None);
            });
            let shot = Shot {
                owner: world,
                capture: CaptureScope::default(),
                unit: ids.shot_handle,
                class: Some(ids.class_handle),
            };
            let result = shot.owner.update(|sim_world| shot.settle_projectile(sim_world));
            assert_eq!(result, -1);
            assert_eq!(world.inspect(|w| w.gameplay_seed()), ee_base::random::URandom::new(27).next_in_series());
        }
    }

    #[test]
    fn each_callback_resumes_at_the_live_projectile_and_goal() {
        let (world, ids) = build_world(0, false);
        let owner: &dyn GameWorld = &world;
        let shot =
            Shot { owner, capture: CaptureScope::default(), unit: ids.shot_handle, class: Some(ids.class_handle) };
        owner.update(|w| w.units_mut().get_mut(ids.shot_id).unwrap().complex.mCollisionResolutionCount = 3.);
        assert_eq!(shot.owner.update(|sim_world| shot.animate(ShotAnimation::Impact(None), sim_world)).health, 10);
        owner.update(|w| {
            assert_eq!(w.units().get(ids.shot_id).unwrap().complex.mCollisionResolutionCount, 0.);
            // Sight removal has just returned. No UI or ignition work is pending.
            let end = PostFire::Clear.advance(&mut UnitStep::retained(w, ids.shot_id));
            assert!(matches!(end, Ok(Resume::Done(super::super::shots::GOAL_ATTACK_UNIT))));
            let u = w.units_mut().get_mut(ids.shot_id).unwrap();
            assert_eq!(u.unit.mHitPoints, 0);
            // A traced draw can remove the goal even if no cast is admitted.
            u.complex.mGoalState = None;
            let end = PostFire::Roll(IgnitionRoll::from_draw(0.99)).advance(&mut UnitStep::retained(w, ids.shot_id));
            assert!(matches!(end, Ok(Resume::Done(-1))));
        });
    }

    #[test]
    fn post_fire_uses_the_live_target_and_handles_a_retired_projectile() {
        let (world, ids) = build_world(0, false);
        let owner: &dyn GameWorld = &world;
        let shot =
            Shot { owner, capture: CaptureScope::default(), unit: ids.shot_handle, class: Some(ids.class_handle) };
        owner.update(|w| {
            w.unit_classes_mut().by_handle_mut(ids.class_handle).unwrap().fields.mUnitType =
                super::super::shots::TYPE_BOMB_FOR_SAS as u32;
            w.units_mut().get_mut(ids.container_id).unwrap().complex.mIsTinted = true;
            w.goals_mut().get_mut(ids.goal_id).unwrap().state =
                GoalKind::AttackUnit(EeCombatAttackGoal { target: ids.container_handle, ..Default::default() });
        });
        assert_eq!(
            shot.owner.update(|sim_world| shot.settle_projectile(sim_world)),
            super::super::shots::GOAL_ATTACK_UNIT
        );
        owner.update(|w| {
            assert_eq!(w.units().get(ids.shot_id).unwrap().unit.mHitPoints, 0);
            assert!(w.units().get(ids.target_id).unwrap().complex.mIsTinted);
            assert!(!w.units().get(ids.container_id).unwrap().complex.mIsTinted);
            w.units_mut().remove(ids.shot_id);
        });
        assert_eq!(shot.owner.update(|sim_world| shot.settle_projectile(sim_world)), Flight::default().goal);
    }

    #[test]
    fn two_independent_worlds_isolate_shots_and_regions_with_identical_ids() {
        let (world_a, a) = build_world(0, true);
        let (world_b, b) = build_world(20, false);

        // Both standalone worlds allocate the exact same generational UnitIds and GoalIds.
        assert_eq!(a.shot_id, b.shot_id);
        assert_eq!(a.target_id, b.target_id);
        assert_eq!(a.container_id, b.container_id);
        assert_eq!(a.goal_id, b.goal_id);

        let owner_a: &dyn GameWorld = &world_a;
        let owner_b: &dyn GameWorld = &world_b;

        let shot_a =
            Shot { owner: owner_a, capture: CaptureScope::default(), unit: a.shot_handle, class: Some(a.class_handle) };
        let shot_b =
            Shot { owner: owner_b, capture: CaptureScope::default(), unit: b.shot_handle, class: Some(b.class_handle) };

        assert_eq!(shot_a.owner.update(|sim_world| shot_a.flight(sim_world)).flight_time, 15);
        assert_eq!(shot_b.owner.update(|sim_world| shot_b.flight(sim_world)).flight_time, 35);
        assert_eq!(shot_a.owner.update(|sim_world| shot_a.flight(sim_world)).location[2], 9.0);
        assert_eq!(shot_b.owner.update(|sim_world| shot_b.flight(sim_world)).location[2], 29.0);
        assert_eq!(
            shot_a
                .owner
                .update(|sim_world| shot_a.source().inspect_target_for(
                    shot_a.owner,
                    |source| Shot::impact(&source),
                    sim_world
                ))
                .splash,
            100
        );
        assert_eq!(
            shot_b
                .owner
                .update(|sim_world| shot_b.source().inspect_target_for(
                    shot_b.owner,
                    |source| Shot::impact(&source),
                    sim_world
                ))
                .splash,
            120
        );
        assert_eq!(owner_a.inspect(|w| w.units().get(a.shot_id).unwrap().complex.mCargo.len()), 1);
        assert_eq!(owner_b.inspect(|w| w.units().get(b.shot_id).unwrap().complex.mCargo.len()), 0);
        assert_eq!(owner_a.update(|w| Shot::after_fire(&mut UnitStep::retained(w, a.shot_id))), 12.5);
        assert_eq!(owner_b.update(|w| Shot::after_fire(&mut UnitStep::retained(w, b.shot_id))), 32.5);
        let (p, _) = owner_a.inspect(|w| shot_a.remains().placement(w)).unwrap();
        assert_eq!([p.x, p.y], [4, 5]);
        let (p, _) = owner_b.inspect(|w| shot_b.remains().placement(w)).unwrap();
        assert_eq!([p.x, p.y], [24, 5]);
        assert_eq!(
            shot_a.owner.update(|sim_world| shot_a.settle_projectile(sim_world)),
            super::super::shots::GOAL_ATTACK_UNIT
        );

        assert_eq!(
            shot_a
                .owner
                .update(|sim_world| shot_a.source().inspect_target_for(
                    shot_a.owner,
                    |source| Shot::target(&source),
                    sim_world
                ))
                .container,
            a.container_handle
        );
        assert_eq!(
            shot_b
                .owner
                .update(|sim_world| shot_b.source().inspect_target_for(
                    shot_b.owner,
                    |source| Shot::target(&source),
                    sim_world
                ))
                .container,
            b.container_handle
        );

        // Mutating shot_a must never bleed into world_b (or touch any global fallback world).
        assert!(shot_a
            .owner
            .update(|sim_world| shot_a.finish(ShotEnd::Motion(FlightTimer::Missile), false, sim_world))
            .water
            .is_none());
        shot_a.owner.update(|sim_world| {
            shot_a.animate(
                ShotAnimation::Impact(Some(ImpactEffect::Death { graphic: 200, at: [3., 4., 5.5], project: false })),
                sim_world,
            )
        });
        shot_a.owner.update(|sim_world| shot_a.animate(ShotAnimation::Rotting, sim_world));
        owner_a.update(|w| {
            let class = w.units().get(a.shot_id).unwrap().unit.mUnitClass.unwrap();
            w.unit_classes_mut().get_mut(class).unwrap().fields.mUnitType =
                super::super::shots::TYPE_BOMB_FOR_SAS as u32;
        });
        assert_eq!(
            shot_a.owner.update(|sim_world| shot_a.settle_projectile(sim_world)),
            super::super::shots::GOAL_ATTACK_UNIT
        );
        shot_a.owner.update(|sim_world| shot_a.finish(ShotEnd::Retire, false, sim_world));

        assert_eq!(shot_a.owner.update(|sim_world| shot_a.flight(sim_world)).flight_time, 14);
        assert_eq!(shot_b.owner.update(|sim_world| shot_b.flight(sim_world)).flight_time, 35);
        assert_eq!(shot_a.owner.update(|sim_world| shot_a.flight(sim_world)).cloak, 6);
        assert_eq!(shot_b.owner.update(|sim_world| shot_b.flight(sim_world)).cloak, 7);
        assert_eq!(shot_a.owner.update(|sim_world| shot_a.flight(sim_world)).location[2], 5.5);
        assert_eq!(shot_b.owner.update(|sim_world| shot_b.flight(sim_world)).location[2], 29.0);

        owner_a.inspect(|w| {
            let u = w.units().get(a.shot_id).unwrap();
            assert_eq!(u.complex.mCurrentPhysicsAction, 2);
            assert_eq!(u.complex.mRottingAwayTime, 40);
            assert!(!w.units().get(a.target_id).unwrap().complex.mIsTinted);
            assert_eq!(w.player(PlayerId::new(1).unwrap()).unwrap().saved.mPopulationCount, 47);
        });
        owner_b.inspect(|w| {
            let u = w.units().get(b.shot_id).unwrap();
            assert_eq!(u.complex.mCurrentPhysicsAction, 0);
            assert_eq!(u.complex.mRottingAwayTime, 0);
            assert!(w.units().get(b.target_id).unwrap().complex.mIsTinted);
            assert_eq!(w.player(PlayerId::new(1).unwrap()).unwrap().saved.mPopulationCount, 70);
        });

        // Region save/restore resolves unit IDs against the explicit World passed to `*_in`.
        let mut reg_a = EeCombatUnitRegions::new(1, 4);
        reg_a.add(0, 0, a.shot_handle);
        reg_a.add(0, 0, a.target_handle);
        let mut reg_b = EeCombatUnitRegions::new(1, 4);
        reg_b.add(0, 0, b.target_handle);
        reg_b.add(0, 0, b.shot_handle);
        assert_eq!(owner_a.inspect(|w| regions_order_in(w, Some(&reg_a))), [1, 0, 2, 0x0100_0001, 0x0100_0002]);
        assert_eq!(owner_b.inspect(|w| regions_order_in(w, Some(&reg_b))), [1, 0, 2, 0x0100_0002, 0x0100_0001]);
        assert_eq!(owner_a.inspect(|w| regions_restore_in(w, Some(&mut reg_a), 0, &[0x0100_0002, 0x0100_0001])), 1);
        assert_eq!(reg_a.region(0, 0).unwrap(), &[a.target_handle, a.shot_handle]);
        assert_eq!(reg_b.region(0, 0).unwrap(), &[b.target_handle, b.shot_handle]);

        // Nested non-default CaptureScope shots also preserve explicit world ownership.
        let (outer_scope, outer) = CaptureScope::default().shot(true);
        assert!(outer);
        let (nested_scope, nested_outer) = outer_scope.shot(true);
        assert!(!nested_outer);
        assert!(nested_scope != CaptureScope::default());
        let nested_a = Shot { owner: owner_a, capture: nested_scope, unit: a.shot_handle, class: Some(a.class_handle) };
        let nested_b = Shot { owner: owner_b, capture: nested_scope, unit: b.shot_handle, class: Some(b.class_handle) };
        assert!(nested_a
            .owner
            .update(|sim_world| nested_a.finish(ShotEnd::Motion(FlightTimer::Projectile), false, sim_world))
            .water
            .is_none());
        assert_eq!(nested_a.owner.update(|sim_world| nested_a.flight(sim_world)).flight_time, 15);
        assert_eq!(nested_b.owner.update(|sim_world| nested_b.flight(sim_world)).flight_time, 35);
    }
}
