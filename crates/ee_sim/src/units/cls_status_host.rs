//! Status effects and camouflage for live units.

#![cfg(not(test))]

use crate::units::cls_host::ClsGame;
use crate::units::cls_status::{self as st, Clock, StatusHost};
use crate::units::step::{store_step_camouflage, store_step_power, EeUnitsCamoEvent, EeUnitsPowerIn, EeUnitsPowerOut};
use crate::units::uu::UuHost;
use crate::units::uu_host::Game;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;

impl StatusHost for ClsGame {
    fn status(&mut self, obj: u64) -> st::StatusFields {
        crate::units::rec::with_unit(obj, |u| st::StatusFields::from(&u.complex)).unwrap_or_default()
    }
    fn edit_cx(&mut self, obj: u64, f: &mut dyn FnMut(&mut crate::world::unit_fields::EeUnitsComplexUnitFields)) {
        crate::units::rec::with_unit_mut(obj, |u| f(&mut u.complex));
    }
    fn unit_meta(&mut self, obj: u64) -> st::UnitMeta {
        crate::units::host_fwd::with_unit_and_class(obj, |w, u, cls| {
            let pl = u.rts.mPlayer.and_then(|id| w.player(id));
            let player = pl.map_or(0, crate::world::Player::as_handle);
            let player_id = pl.map_or(0, |p| p.raw_id() as i32);
            st::UnitMeta {
                id: u.rts.mUnitID,
                hit_points: u.unit.mHitPoints,
                unit_type: cls.map_or(0, |c| c.fields.mUnitType as u64),
                is_projectile: cls.is_some_and(|c| c.fields.mIsProjectile),
                player,
                player_id,
                concealed: u.complex.mIsCloakable && u.complex.mIsCloaked,
            }
        })
        .unwrap_or_default()
    }
    fn stats(&mut self, unit: u64) -> EeUnitsUnitClassUpgradeFields {
        crate::units::host_fwd::unit_stats_fields(unit)
    }
    fn land_building(&mut self, class: u64) -> bool {
        self.0.class(class).land_building != 0
    }
    fn class_fields(&mut self, class: u64) -> crate::units::unit_class_fields::EeUnitsUnitClassFields {
        crate::units::host_fwd::class_fields_opt(class).unwrap_or_default()
    }
    fn area_cloak_radius(&mut self, unit: u64) -> Option<i64> {
        let covered = crate::units::u12a_small::has_effect(&mut crate::units::cu_body::game::Game::default(), unit, 8);
        covered.then(|| {
            i64::from(
                crate::world::game_hooks::area_records()
                    .apply_modifiers(unit, crate::tech::area_records::Modifier::Cloak),
            )
        })
    }
    fn camouflage_timing(&mut self) -> f32 {
        f32::from_bits(crate::units::host_fwd::world_float(
            ee_data::world_constants::EEWorldConstant::kWorldCamouflageTiming as u32,
            false,
        ) as u32)
    }
    fn position(&mut self, obj: u64) -> [f32; 3] {
        self.0.position(obj)
    }
    fn units_near(&mut self, point: [f32; 3], radius: f32) -> Vec<u64> {
        crate::units::cls_building::BuildingHost::units_near(self, point, radius)
    }
    fn enemy(&mut self, player: u64, id: i32) -> bool {
        self.0.enemy(player, id)
    }
    fn max_velocity(&mut self, unit: u64) -> f32 {
        crate::units::pm_flight::unit_rate(unit, crate::units::pm_flight::EE_UNITS_PM_RATE_MAX_VELOCITY)
    }
    fn random(&mut self) -> f32 {
        crate::units::uc_view::physics_generate()
    }
    fn random_range(&mut self, min: f32, max: f32) -> f32 {
        crate::units::uu_direct::with_game(|g| g.random_float(min, max))
    }
    fn camouflage_start(&mut self, unit: u64) -> st::CamouflageStart {
        crate::units::goal_obj::with_world_read(|t| {
            crate::units::host_fwd::with_unit_and_class(unit, |w, u, cls| {
                // The player can be staged during load. Preserve player_handle's fallback.
                let handle = w.player_handle(u.rts.mPlayer.expect("a unit's player"));
                let owner = crate::world::view::PlayerView::of(t, handle).expect("a unit's player");
                st::CamouflageStart {
                    id: u.rts.mUnitID,
                    unit_type: cls.map_or(0, |c| c.fields.mUnitType as u64),
                    timer: u.complex.mCamouflageTimer,
                    second: u.complex.mU32C,
                    no_vital: owner.player().saved.mNumVitalBuildings < 1,
                }
            })
            .expect("a live unit")
        })
    }
    fn clock(&mut self) -> Clock {
        // gPhysics' mTickTimeMs, GetTickTime(), mGameTime
        crate::units::goal_obj::with_world_read(|t| {
            let w = crate::world::WorldView::global(t).expect("the world");
            let tick_time: f32 = w.physics().map_or(0.0, |p| p.get().mTickTime);
            Clock { tick_ms: w.tick_ms(), tick_time, game_time: w.game_time() }
        })
    }
    fn in_cinematic(&mut self) -> bool {
        crate::units::goal_obj::with_world_read(|t| {
            crate::world::WorldView::global(t).is_some_and(|w| w.in_cinematic())
        })
    }
    fn power_interval(&mut self) -> i64 {
        // `EEGetRules().mCombat.mPowerRegenerationInterval` (the C++ rules mirror these)
        i64::from(crate::tech::civ::rules().combat.power_regeneration_interval)
    }
    fn cloaked_enemy(&mut self, unit: u64) -> bool {
        let Some(current) = crate::units::goal_obj::with_world_read(|t| {
            let w = crate::world::WorldView::global(t)?;
            Some(w.player(w.current_player_index() as usize).map_or(0, |p| p.handle()))
        }) else {
            return false;
        };
        crate::units::uu_ffi::ee_units_uu_cloaked_enemy(unit, current) != 0
    }
    fn mini_map_move(&mut self, unit: u64, show: bool) {
        use crate::app::minimap::live::{move_unit, Movement};
        move_unit(unit, if show { Movement::Show } else { Movement::Hide });
    }
    fn set_cloakable_chain(&mut self, unit: u64, on: bool) {
        crate::units::player_rest::game::ee_units_cloak_chain(unit, 0, on);
    }
    fn set_cloaked_chain(&mut self, unit: u64, on: bool) {
        crate::units::player_rest::game::ee_units_cloak_chain(unit, 1, on);
    }
    fn set_opacity_chain(&mut self, unit: u64, opacity: f32) {
        crate::units::uca_air::opacity_chain(unit, opacity);
    }
    fn cloak_detection(&mut self, class: u64, unit: u64) {
        ee_units_st_cloak_detection(class, unit);
    }
    fn noting(&mut self) -> bool {
        crate::units::notes::noting()
    }
    fn note(&mut self, kind: u32, id: u32, words: &[u32]) {
        crate::units::notes::step(kind, id, words);
    }
    fn step_camouflage(
        &mut self,
        id: u32,
        unit: u64,
        timer: u32,
        second: u32,
        no_vital: bool,
        tick_ms: i64,
    ) -> Vec<EeUnitsCamoEvent> {
        store_step_camouflage(id, unit, timer, second, no_vital, tick_ms)
    }
    fn step_power(
        &mut self,
        id: u32,
        unit: u64,
        power: i64,
        timer: i64,
        built: bool,
        land: bool,
        inp: &EeUnitsPowerIn,
    ) -> EeUnitsPowerOut {
        store_step_power(id, unit, power, timer, built, land, inp)
    }
}

fn game() -> ClsGame {
    ClsGame(Game)
}

/// `EEUnitClass::UpdateCamouflageTimer(unit)`.
pub fn ee_units_st_camouflage(class: u64, unit: u64) {
    st::update_camouflage_timer(&mut game(), class, unit);
}

/// `EEUnitClass::RegeneratePower(unit)`.
pub fn ee_units_st_power(class: u64, unit: u64) {
    st::regenerate_power(&mut game(), class, unit);
}

/// `EEUnitClass::UpdateCloakDetection(unit)`.
pub fn ee_units_st_cloak_detection(class: u64, unit: u64) {
    st::update_cloak_detection(&mut game(), class, unit);
}

/// `EEUnitClass::UnitDamaged(unit, attacker, damage)`.
pub fn ee_units_st_unit_damaged(class: u64, unit: u64) {
    st::unit_damaged(&mut game(), class, unit);
}
