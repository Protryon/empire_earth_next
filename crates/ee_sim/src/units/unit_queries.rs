//! Resolve a fresh unit view for each query. The dispatching class can differ
//! from the unit's class. Calls into goals and the random stream run separately.

use crate::world::{ClassView, UnitView, WorldView};
#[derive(Clone, Copy)]
pub struct UnitQueries {
    pub unit: u64,
    pub class: u64,
}

impl UnitQueries {
    pub(crate) fn inspect_link<R>(&self, f: impl FnOnce(&crate::World, Option<&crate::world::unit::Unit>) -> R) -> R {
        crate::world::game_hooks::with_world(|w| f(w, crate::units::rec::unit_in(w, self.unit)))
    }
    pub(crate) fn inspect<R>(
        &self,
        f: impl FnOnce(&crate::World, UnitView<'_>, ClassView<'_>, Option<ClassView<'_>>) -> Option<R>,
    ) -> Option<R> {
        self.inspect_link(|w, _| {
            let unit = UnitView::from_world_handle(w, self.unit)?;
            if !unit.is_complex() {
                return None;
            }
            let class = unit.class_in(w)?;
            let host = ClassView::from_world_handle(w, self.class);
            f(w, unit, class, host)
        })
    }
    pub(crate) fn animation(&self) -> i64 {
        self.inspect(|_, u, _, _| Some(u.complex_fields().mAnimation as i64)).unwrap_or_default()
    }
    pub(crate) fn attack_frame_set(&self) -> i64 {
        self.inspect(|_, u, class, _| {
            Some({
                let c = u.complex_fields();
                i64::from(crate::units::cu_wheel::attack_frame_set(
                    c.mIsSpecialAttack,
                    class.unit_type() as u32,
                    u.stats()?.upgrade().fields.mCanFireOverWalls,
                    c.mIsFiringHigh,
                ) as u32)
            })
        })
        .unwrap_or_default()
    }
    pub(crate) fn swimming(&self) -> bool {
        crate::units::pm_host::is_swimming(self.unit)
    }
    pub(crate) fn land_building(&self) -> bool {
        self.inspect(|_, _, _, host| Some(host?.land_building())).unwrap_or_default()
    }
    pub(crate) fn class_armed(&self) -> bool {
        self.inspect(|_, _, _, host| Some(host?.unit_class().fields.mAttack > 0)).unwrap_or_default()
    }
    pub(crate) fn fire_over_walls(&self) -> bool {
        self.inspect(|_, u, _, _| Some(u.stats()?.upgrade().fields.mCanFireOverWalls)).unwrap_or_default()
    }
    pub(crate) fn random(&self) -> f32 {
        crate::units::uc_view::physics_generate()
    }
    pub(crate) fn is_wall(&self) -> bool {
        self.inspect(|_, _, class, _| Some(class.wall())).unwrap_or_default()
    }
    pub(crate) fn rotting_time(&self) -> i64 {
        self.inspect(|_, _, _, host| Some(host?.unit_class().fields.mRottingTime as i64)).unwrap_or_default()
    }
    pub(crate) fn path_attempts_exceeded(&self) -> bool {
        let Some((attempts, call)) = self.inspect(|w, u, _, _| {
            let goal = u.goal_handle();
            let record = w.goals().get_raw(goal);
            let call = crate::units::goal_obj::GoalCall::from_record(
                goal,
                crate::units::rust_goal::EE_UNITS_GOAL_MAX_PATH_ATTEMPTS,
                record,
            );
            Some((record.map_or(0, |g| g.path_attempts), call))
        }) else {
            return false;
        };
        attempts as u32 > call.invoke((0, 0)) as i32 as u32
    }
    pub(crate) fn class_resource_amount(&self) -> i64 {
        self.inspect(|_, _, class, _| Some(class.unit_class().fields.mResourceAmount as i64)).unwrap_or_default()
    }
    pub(crate) fn no_heading(&self) -> bool {
        self.inspect(|_, u, _, _| Some(u.complex_fields().mInitialContactHeading == -10000.0)).unwrap_or_default()
    }
    pub(crate) fn world_clearing(&self) -> bool {
        self.inspect(|w, _, _, _| Some(WorldView::from_world(w)?.clearing())).unwrap_or_default()
    }
    pub(crate) fn queued_goals(&self) -> bool {
        crate::units::goals::queue_len(self.unit, 0).is_some_and(|n| n > 1)
    }
    pub(crate) fn death_effect(&self) -> bool {
        self.inspect_link(|w, _| {
            w.unit_classes().by_handle(self.class).is_some_and(|c| !c.links.mDeathEffect.is_null())
        })
    }
    pub(crate) fn death_sound(&self) -> bool {
        self.inspect_link(|w, u| {
            u.and_then(|u| w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)))
                .is_some_and(|s| !s.links.mDeathSound.is_null())
        })
    }
    pub(crate) fn blood_stain(&self) -> bool {
        self.inspect_link(|w, u| {
            u.and_then(|u| w.class(u.unit.mUnitClass?)).is_some_and(|c| !c.links.mBloodStainEffect.is_null())
        })
    }
    pub(crate) fn domains(&self) -> i64 {
        self.inspect(|_, _, class, _| Some(i64::from(class.unit_class().fields.mDomains))).unwrap_or_default()
    }
    pub(crate) fn category(&self) -> i64 {
        self.inspect(|_, _, class, _| Some(class.category() as i64)).unwrap_or_default()
    }
    pub(crate) fn container(&self) -> bool {
        self.inspect(|w, u, _, _| Some(w.units().handle_of_opt(u.complex_fields().mContainer) != 0)).unwrap_or_default()
    }
    pub(crate) fn resource_amount(&self) -> i64 {
        self.inspect(|_, u, _, _| Some(u.resource_amount())).unwrap_or_default()
    }
    pub(crate) fn is_human(&self) -> bool {
        self.inspect(|w, u, _, _| {
            Some(u.player_in(w)?.player().kind.mKind == crate::units::player_kind::EeUnitsPlayerKindTag::Human)
        })
        .unwrap_or_default()
    }
    pub(crate) fn build_queue_empty(&self) -> bool {
        self.inspect(|_, u, _, _| Some(u.complex_fields().mCitizenBuildQueue.is_empty())).unwrap_or_default()
    }
    pub(crate) fn aircraft_carrier(&self) -> bool {
        self.inspect(|_, _, class, _| Some(class.ai_kind() == 0xf)).unwrap_or_default()
    }
    pub(crate) fn exiting_unit(&self) -> i64 {
        self.inspect(|_, u, _, _| Some(u.complex_fields().mExitingUnitID as i64)).unwrap_or_default()
    }
    pub(crate) fn air_traffic_type(&self) -> i64 {
        self.inspect(|_, _, class, _| Some(class.unit_class().fields.mAirTrafficType as i64)).unwrap_or_default()
    }
    pub(crate) fn waypoints(&self) -> i64 {
        crate::units::waypoints::with_list(self.unit, |l| l.len()).unwrap_or(0) as i64
    }
    pub(crate) fn home_base(&self) -> bool {
        self.inspect_link(|_, u| u.is_some_and(|u| u.complex.mHomeBase.is_some()))
    }
    pub(crate) fn clearance_granted(&self) -> bool {
        self.inspect(|_, u, _, _| Some(u.complex_fields().mIsClearanceGranted)).unwrap_or_default()
    }
    pub(crate) fn bomber(&self) -> bool {
        self.inspect_link(|w, _| {
            w.unit_classes()
                .by_handle(self.class)
                .and_then(|c| w.class(c.links.mProjectileClass?))
                .is_some_and(|p| p.fields.mCategory == 11)
        })
    }
    pub(crate) fn commandable(&self) -> bool {
        self.inspect(|_, u, _, _| Some(u.commandable())).unwrap_or_default()
    }
    pub(crate) fn command(&self) -> i64 {
        self.inspect(|_, u, _, _| Some(i64::from(u.command_type()))).unwrap_or_default()
    }
    pub(crate) fn goal_kind(&self) -> i64 {
        self.inspect(|w, u, _, _| Some(u.goal_in(w).map_or(-1, |g| i64::from(g.0)))).unwrap_or_default()
    }
    pub(crate) fn unit_type(&self) -> i64 {
        self.inspect(|_, _, class, _| Some(class.unit_type() as i64)).unwrap_or_default()
    }
    pub(crate) fn herd(&self) -> bool {
        self.inspect(|_, u, _, _| Some(u.herd_handle() != 0)).unwrap_or_default()
    }
    pub(crate) fn game_time(&self) -> i64 {
        self.inspect(|w, _, _, _| Some(WorldView::from_world(w)?.game_time())).unwrap_or_default()
    }
    pub(crate) fn gather_time_2(&self) -> i64 {
        self.inspect(|_, u, _, _| Some(u.stats()?.upgrade().fields.mGatherTimes[2] as i64)).unwrap_or_default()
    }
    pub(crate) fn conversion_start(&self) -> i64 {
        self.inspect(|_, u, _, _| Some(u.complex_fields().mConversionStartTime as i64)).unwrap_or_default()
    }
    pub(crate) fn flight_time(&self) -> i64 {
        self.inspect(|_, u, _, _| Some(u.complex_fields().mFlightTime as i64)).unwrap_or_default()
    }
    pub(crate) fn has_next_part(&self) -> bool {
        self.inspect(|w, u, _, _| Some(w.units().handle_of_opt(u.complex_fields().mNextPart) != 0)).unwrap_or_default()
    }
}
