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
use super::update_views::ViewUpdateHost;
use crate::units::notes;
use crate::units::uc_create::game::call as uc;
use crate::units::ucb_release::game::ee_units_ucb_call as ucb;
use crate::units::ucp_people::game::ee_units_ucp_call as ucp;
use std::ffi::c_void;
use std::ptr::null_mut;

impl UpdateSteps for ViewUpdateHost<'_> {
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
