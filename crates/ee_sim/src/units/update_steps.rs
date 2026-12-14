//! The simulation operations that run during each class update.
#![cfg(not(test))]
use crate::units::cu_life::*;
use crate::units::eu_body::*;
use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_rest::*;

use crate::units::ucb_release::*;
use crate::units::ucg_ground::*;
use crate::units::ucg_sea::*;
use crate::units::uck_kinds::*;
use crate::units::ucp_people::*;

use super::update::UpdateSteps;
use super::update_views::{UnitStore, ViewUpdateHost};
use crate::units::notes;
use crate::units::uc_create::game::call as uc;
use crate::units::ucb_release::game::ee_units_ucb_call as ucb;
use crate::units::ucp_people::game::ee_units_ucp_call as ucp;
use std::ffi::c_void;
use std::ptr::null_mut;

impl UpdateSteps for ViewUpdateHost<'_> {
    fn animal_on_map(&self) -> bool {
        self.queries.inspect(|_, _, _, _| Some(())).is_some()
            && crate::cp::herd_world::game::ee_cp_is_animal_on_map(self.unit)
    }
    fn physics_model(&self) -> bool {
        self.queries.inspect_link(|w, _| {
            w.unit_classes().by_handle(self.host.class).is_some_and(|c| !c.links.mPhysicsModel.is_null())
        })
    }
    fn medic(&self) -> bool {
        self.queries.inspect(|_, _, _, host| Some(host?.unit_class().fields.mIsMedic)).unwrap_or_default()
    }
    fn regenerates(&self) -> bool {
        self.queries.inspect(|_, u, _, _| Some(u.stats()?.upgrade().fields.mRegeneration > 0)).unwrap_or_default()
    }
    fn herd(&self) -> bool {
        self.queries.herd()
    }
    fn owner(&self) -> i64 {
        self.queries.inspect(|w, u, _, _| Some(i64::from(u.player_in(w)?.id()))).unwrap_or_default()
    }
    fn tile_x(&self) -> i64 {
        self.queries.inspect(|_, u, _, _| Some(u.tile_xy().0)).unwrap_or_default()
    }
    fn command(&self) -> i64 {
        self.queries.command()
    }
    fn goal_kind(&self) -> i64 {
        self.queries.goal_kind()
    }
    fn unit_type(&self) -> i64 {
        self.queries.unit_type()
    }
    fn hit_points(&self) -> i64 {
        self.queries.inspect(|_, u, _, _| Some(u.hit_points())).unwrap_or_default()
    }
    fn family(&self) -> i64 {
        self.queries.inspect(|_, _, class, _| Some(class.family() as i64)).unwrap_or_default()
    }
    fn built(&self) -> bool {
        self.queries.inspect(|_, u, _, _| Some(u.is_built())).unwrap_or_default()
    }
    fn flight_time(&self) -> i64 {
        self.queries.flight_time()
    }
    fn conversion_start(&self) -> i64 {
        self.queries.conversion_start()
    }
    fn cinematic(&self) -> bool {
        self.queries
            .inspect(|w, _, _, _| Some(crate::world::WorldView::from_world(w)?.in_cinematic()))
            .unwrap_or_default()
    }
    fn tick_ms(&self) -> i64 {
        self.queries.inspect(|w, _, _, _| Some(crate::world::WorldView::from_world(w)?.tick_ms())).unwrap_or_default()
    }
    fn physics_order(&self) -> i64 {
        self.queries.inspect(|_, u, _, _| Some(u.complex_fields().mCurrentPhysicsOrder as i64)).unwrap_or_default()
    }
    fn physics_action(&self) -> i64 {
        self.queries.inspect(|_, u, _, _| Some(u.complex_fields().mCurrentPhysicsAction as i64)).unwrap_or_default()
    }
    fn position_z(&self) -> f32 {
        self.queries.inspect(|_, u, _, _| Some(crate::units::unit_geom::position(&u)[2])).unwrap_or_default()
    }
    fn calamity_camouflage(&self) -> bool {
        crate::world::game_hooks::environment().is_some_and(|env| env.calamities.is_active(0x17))
    }
    fn class_unarmed(&self) -> bool {
        self.queries.inspect(|_, _, _, host| Some(host?.unit_class().fields.mAttack == 0)).unwrap_or_default()
    }
    fn is_priest(&self) -> bool {
        crate::units::uc_is::ee_units_uc_is(self.host.class, crate::units::uc_is::EE_UNITS_UC_IS_PRIEST)
    }
    fn stats_power(&self) -> i64 {
        self.queries.inspect(|_, u, _, _| Some(u.stats()?.upgrade().fields.mPower as i64)).unwrap_or_default()
    }
    fn game_time(&self) -> i64 {
        self.queries.game_time()
    }
    fn graze_time(&self) -> i64 {
        self.queries.inspect(|_, u, _, _| Some(u.complex_fields().mGrazeTime as i64)).unwrap_or_default()
    }
    fn gather_time_2(&self) -> i64 {
        self.queries.gather_time_2()
    }
    fn gather_time_6(&self) -> i64 {
        self.queries.inspect(|_, u, _, _| Some(u.stats()?.upgrade().fields.mGatherTimes[6] as i64)).unwrap_or_default()
    }
    fn work_time_factor(&self) -> f32 {
        crate::units::host_fwd::game_variant_fields().mWorkTimeFactor
    }
    fn work_timer(&self) -> i64 {
        self.queries.inspect(|_, u, _, _| Some(u.complex_fields().mWorkTimer as i64)).unwrap_or_default()
    }
    fn mine(&self) -> bool {
        self.queries.inspect_link(|_, u| u.is_some_and(|u| u.complex.mMine.is_some()))
    }
    fn mine_resource_type(&self) -> i64 {
        self.queries.inspect_link(|w, u| {
            u.and_then(|u| w.units().get(u.complex.mMine?)).map_or(0, |mine| i64::from(mine.unit.mResourceType))
        })
    }
    fn first_part(&self) -> bool {
        self.queries
            .inspect(|w, u, _, _| Some(w.units().handle_of_opt(u.complex_fields().mPreviousPart) == 0))
            .unwrap_or_default()
    }
    fn has_next_part(&self) -> bool {
        self.queries.has_next_part()
    }
    fn open_fraction(&self) -> f32 {
        self.queries.inspect(|_, u, _, _| Some(u.complex_fields().mOpenFraction)).unwrap_or_default()
    }

    fn combat_timers(&mut self) {
        notes::update(26, 0, 0);
        notes::update(27, 0, 0);
        crate::units::ucp_people::game::combat_timers(self.unit);
    }
    fn clear_conversion_start(&mut self) {
        UnitStore::ConversionStart(0).commit_update(self.unit, 44, 0);
    }

    fn set_work_timer(&mut self, time: i32) {
        UnitStore::WorkTimer(time).commit_update(self.unit, 59, i64::from(time));
    }

    fn set_graze_time(&mut self, time: u32) {
        UnitStore::GrazeTime(time).commit_update(self.unit, 57, i64::from(time));
    }

    fn set_flight_time(&mut self, time: i32) {
        UnitStore::FlightTime(time).commit_update(self.unit, 48, i64::from(time));
    }

    fn set_physics_order(&mut self, order: u32) {
        UnitStore::PhysicsOrder(order).commit_update(self.unit, 50, i64::from(order));
    }

    fn set_parts_rotting(&mut self, time: i32) {
        UnitStore::PartsRotting(time).commit_update(self.unit, 61, i64::from(time));
    }

    fn last_hit_points(&mut self) {
        UnitStore::LastHitPoints.commit_update(self.unit, 20, 0);
    }

    fn saved_groups_reset(&mut self) {
        notes::update(56, 0, 0);
        let player = crate::units::rec::unit_player_handle(self.unit);
        crate::units::player_stats::player_record(player, 1, 7, 1);
    }

    fn opacity_chain(&mut self, opacity: f32) {
        notes::update(52, i64::from(opacity.to_bits()), 0);
        crate::units::uca_air::game::run_uca(
            crate::units::uca_air::EE_UNITS_UCA_DO_OPACITY_CHAIN,
            (0, self.unit),
            &mut [opacity, 0.0, 0.0],
        );
    }

    fn goal_queues(&mut self) {
        notes::update(51, 0, 0);
        crate::units::goals::ee_units_goal_queues_tick(self.unit);
    }

    fn hide_conversion_effects(&mut self) {
        notes::update(46, 0, 0);
        ucp(
            EE_UNITS_UCP_DO_HIDE_CONVERSION,
            self.host.class as usize as *mut c_void,
            self.unit as usize as *mut c_void,
            0,
            0,
        );
    }

    fn release_conversion_effect(&mut self) {
        notes::update(45, 0, 0);
        crate::units::cu_body::game::run_body(
            crate::units::cu_world::EE_UNITS_CU_DO_RELEASE_CONVERSION_EFFECT,
            self.unit,
            (0, 0, 0),
        );
    }

    fn continue_production(&mut self) {
        notes::update(41, 0, 0);
        let should_start = crate::units::rec::with_unit(self.unit, |u| {
            u.complex.mProductionTime == 0 && !u.complex.mBuildQueue.is_empty()
        })
        .unwrap_or(false);
        if should_start {
            crate::units::cu_body::game::run_body(
                crate::units::cu_body::EE_UNITS_CU_DO_START_PRODUCTION,
                self.unit,
                (0, 0, 0),
            );
        }
    }

    fn done(&mut self) {
        notes::update(38, 0, 0);
    }

    fn goal_work(&mut self) {
        notes::update(36, 0, 0);
        crate::units::uai_fwd_view::goal_state_call(self.unit, crate::units::rust_goal::EE_UNITS_GOAL_WORK);
    }

    fn rotting(&mut self) -> i32 {
        notes::update(34, 0, 0);
        ucp(EE_UNITS_UCP_DO_ROTTING_TIME, null_mut(), self.unit as usize as *mut c_void, 0, 0) as i32
    }

    fn regenerate_power(&mut self) {
        notes::update(31, 0, 0);
        crate::units::cls_status_host::ee_units_st_power(self.host.class, self.unit);
    }

    fn refresh_sound(&mut self) {
        notes::update(30, 0, 0);
        crate::units::uc_body::game::ee_units_uc_body(
            EE_UNITS_UC_DO_REFRESH_SOUND,
            self.host.class as usize as *mut c_void,
            self.unit as usize as *mut c_void,
        );
    }

    fn turrets(&mut self) {
        notes::update(22, 0, 0);
        if crate::units::pm_host::model_parts(self.unit) != 0 {
            uc(
                EE_UNITS_UC_DO_TURN_TURRETS,
                [crate::units::uai_fwd_view::class_of(self.unit), self.unit, 0],
                [0, 0],
                None,
                None,
            );
        }
    }

    fn physics_step(&mut self) {
        notes::update(21, 0, 0);
        crate::units::pm::step_of_class(self.host.class, self.unit);
    }

    fn wheels(&mut self) {
        notes::update(23, 0, 0);
        crate::units::ucg_sea::game::call(
            EE_UNITS_UCG_DO_UPDATE_WHEELS,
            [0, self.unit, 0],
            [0, 0],
            crate::units::ucg_sea::SeaArg::None,
        );
    }
    fn orbitals(&mut self) {
        notes::update(24, 0, 0);
        crate::units::uc_rest::game::call(EE_UNITS_UC_DO_R_UPDATE_ORBITALS, (0, self.unit), (0, 0, 0));
    }
    fn effects(&mut self) {
        notes::update(25, 0, 0);
        crate::units::uck_kinds::game::ee_units_uck_call(
            EE_UNITS_UCK_DO_UPDATE_EFFECTS,
            self.host.class as usize as *mut c_void,
            self.unit as usize as *mut c_void,
            0,
            0,
            0,
            0.0,
        );
    }
    fn heal_search_timer(&mut self) {
        notes::update(35, 0, 0);
        ucp(EE_UNITS_UCP_DO_HEAL_SEARCH_TIMER, null_mut(), self.unit as usize as *mut c_void, 0, 0);
    }
    fn resources_rotting(&mut self) {
        notes::update(47, 0, 0);
        ucp(EE_UNITS_UCP_DO_RESOURCES_ROTTING, null_mut(), self.unit as usize as *mut c_void, 0, 0);
    }
    fn update_citizen(&mut self) {
        notes::update(42, 0, 0);
        ucp(
            EE_UNITS_UCP_DO_UPDATE_CITIZEN,
            self.host.class as usize as *mut c_void,
            self.unit as usize as *mut c_void,
            0,
            0,
        );
    }
    fn update_conversion(&mut self) {
        notes::update(43, 0, 0);
        let mut context = self.host.ctx.get();
        context.conversion_due = true;
        self.host.ctx.set(context);
    }
    fn camouflage_timer(&mut self) {
        notes::update(28, 0, 0);
        crate::units::cls_status_host::ee_units_st_camouflage(self.host.class, self.unit);
    }
    fn animate(&mut self) -> i32 {
        notes::update(29, 0, 0);
        uc(EE_UNITS_UC_DO_ANIMATE, [self.host.class, self.unit, 0], [0, 0], None, None) as i32
    }
    fn fanaticism_color(&mut self) {
        notes::update(32, 0, 0);
        crate::units::cu_body::game::ee_units_cu_body(
            EE_UNITS_CU_DO_UPDATE_FANATICISM_COLOR,
            self.unit as usize as *mut c_void,
            0,
            0,
            0,
        );
    }
    fn fire_on_attack_frame(&mut self, attack: i32, frame: u32) {
        notes::update(33, i64::from(attack), i64::from(frame));
        uc(
            EE_UNITS_UC_DO_FIRE_ON_ATTACK_FRAME,
            [self.host.class, self.unit, 0],
            [i64::from(attack), i64::from(frame as i32)],
            None,
            None,
        );
    }
    fn regenerate(&mut self) {
        notes::update(37, 0, 0);
        uc(EE_UNITS_UC_DO_REGENERATE, [self.host.class, self.unit, 0], [0, 0], None, None);
    }
    fn animal(&mut self) {
        notes::update(39, 0, 0);
        crate::units::uc_body::game::ee_units_uc_body(
            EE_UNITS_UC_DO_UPDATE_ANIMAL,
            self.host.class as usize as *mut c_void,
            self.unit as usize as *mut c_void,
        );
    }
    fn update_building(&mut self) {
        notes::update(53, 0, 0);
        crate::units::uc_body::game::ee_units_uc_body(
            EE_UNITS_UC_DO_UPDATE_BUILDING,
            self.host.class as usize as *mut c_void,
            self.unit as usize as *mut c_void,
        );
    }
    fn resource_unit(&mut self) {
        notes::update(40, 0, 0);
        crate::units::ucg_ground::game::ee_units_ucg_call(
            EE_UNITS_UCG_DO_UPDATE_RESOURCE_UNIT,
            self.host.class as usize as *mut c_void,
            self.unit as usize as *mut c_void,
            0,
            0.0,
        );
    }
    fn next_flight_state(&mut self) -> u32 {
        notes::update(49, 0, 0);
        crate::units::ucn_noted::ee_units_ucn_next_flight_state(self.host.class, self.unit) as u32
    }
    fn update_armed(&mut self) {
        notes::update(54, 0, 0);
        ucb(EE_UNITS_UCB_DO_UPDATE_ARMED, [self.host.class, self.unit, 0], [0, 0], None);
    }
    fn deplete_mine(&mut self) {
        notes::update(60, 0, 0);
        let mine = crate::units::rec::with_units(|units| {
            units.get_by_handle(self.unit).map_or(0, |u| units.handle_of_opt(u.complex.mMine))
        });
        crate::units::eu_body::game::ee_units_eu_body(
            EE_UNITS_EU_DO_DEPLETE_RESOURCE,
            std::ptr::with_exposed_provenance_mut(mine as usize),
            1,
            0,
            0,
        );
    }
    fn add_resource(&mut self, resource: i32, amount: i32) {
        notes::update(55, i64::from(resource), i64::from(amount));
        let owner = crate::units::cu_fwd_view::owner(self.unit) as usize as *mut c_void;
        crate::units::player_kind::ee_units_player_add_resource(owner, resource, amount);
    }
    fn set_open_fraction(&mut self, fraction: f32) {
        notes::update(58, i64::from(fraction.to_bits()), 0);
        super::update::open_gate(fraction, |part, value| {
            use super::update::GatePart;
            let unit = self.unit;
            let target = match part {
                GatePart::Gate => unit,
                GatePart::Carrier | GatePart::Linked => {
                    let linked = crate::units::uc_rest::game::call(
                        EE_UNITS_UC_DO_R_LAST_LINKED,
                        (self.host.class, 0),
                        (unit, 0, 0),
                    ) as u64;
                    if linked == 0 {
                        return;
                    }
                    if matches!(part, GatePart::Carrier) {
                        crate::units::rec::with_units_mut(|units| {
                            let carrier = units.get_by_handle(linked).and_then(|u| u.complex.mPreviousPart);
                            if let Some(u) = carrier.and_then(|id| units.get_mut(id)) {
                                if u.complex.mOpenFraction != value {
                                    u.complex.mOpenFraction = value;
                                }
                            }
                        });
                        return;
                    }
                    linked
                }
            };
            crate::units::rec::with_unit_mut(target, |u| {
                if u.complex.mOpenFraction != value {
                    u.complex.mOpenFraction = value;
                }
            });
        });
    }
}
