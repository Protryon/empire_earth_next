//! Exercise the real action binding and picker retention with a geometric hit seam.
use crate::commands::game_actions::*;
use crate::sim_world::WorldCell;
use ee_sim::ids::UnitId;
use std::panic::Location;

struct Host {
    owner: &'static WorldCell,
    hit: usize,
    id: UnitId,
    preference: i32,
}
impl Host {
    fn count(&self, w: &ee_sim::World) -> u32 {
        w.units().holders(self.id).unwrap()
    }
}
impl GaHost for Host {
    fn change_view(&mut self, _: ViewCommand, _: &mut ee_sim::World) {
        unreachable!()
    }
    fn camera_zoom(&mut self, _: &mut ee_sim::World) -> f32 {
        unreachable!()
    }
    fn minimap_point(&mut self, _: &mut EeScreensGaFields, _: &mut ee_sim::World) -> (f32, f32) {
        unreachable!()
    }
    fn select_units(
        &mut self,
        _: &mut EeScreensGaFields,
        _: ee_base::math::types::GeRectangle,
        _: i32,
        _: u8,
        _: &mut ee_sim::World,
    ) -> usize {
        unreachable!()
    }
    fn record(&mut self, _: u32, _: &[EeScreensGaValue]) -> usize {
        1
    }
    fn op(
        &mut self,
        op: u32,
        r: &mut EeScreensGaFields,
        p: usize,
        i: &mut [i64; 8],
        f: &mut [f32; 8],
        w: &mut ee_sim::World,
    ) -> i64 {
        match op {
            EE_SCREENS_GA_OP_PICK => {
                let before = self.count(w);
                super::super::picker::TEST_HIT.set(Some((self.hit, self.preference)));
                let picked = super::ga(Some(self.owner), op, r, p, i, f, w);
                super::super::picker::TEST_HIT.set(None);
                // Assert before release so the unfixed build fails without aborting the test process.
                assert_eq!(self.count(w), before + 1, "pick must own exactly one temporary holder");
                picked
            }
            EE_SCREENS_GA_OP_UNIT_RELEASE => {
                crate::gamecpp::unit_dereference(self.owner, p, w);
                0
            }
            EE_SCREENS_GA_OP_UNIT => {
                assert_eq!(i[0], EE_SCREENS_GA_U_ID);
                w.units().get(self.id).unwrap().rts.mUnitID as i64
            }
            EE_SCREENS_GA_OP_POST | EE_SCREENS_GA_OP_MOUSE => 0,
            _ => panic!("unexpected action op {op}"),
        }
    }
}

fn host(state: usize, female: bool) -> Host {
    let owner: &'static WorldCell = Box::leak(Box::new(WorldCell::isolated()));
    let (id, hit) = owner.update(Location::caller(), |w| {
        let mut unit = Box::new(ee_sim::world::Unit::new(true));
        unit.rts.mIsValid = true;
        unit.rts.mObjectKind.mValue = 2;
        unit.rts.mUnitID = if female { 16777238 } else { 16777239 };
        unit.unit.mHitPoints = if state == 5 { 0 } else { 50 };
        let (id, h) = w.units_mut().insert(unit, false);
        let target = w.units_mut().insert(Box::new(ee_sim::world::Unit::new(true)), false).0;
        let goal = ee_sim::units::goal_obj::goal_new_in(
            w,
            match state {
                1 => 3,
                2 => 4,
                3 => 5,
                _ => 0,
            },
            false,
            0,
        );
        let u = w.units_mut().get_mut(id).unwrap();
        u.unit.mComplexUnit = Some(id);
        u.complex.mGoalState = ee_sim::ids::GoalId::from_raw(goal);
        if matches!(state, 2..=4) {
            u.complex.mCitizenBuildQueue.push(Some(target));
        }
        if state == 4 {
            w.units_mut().remove(target);
        }
        // Include the minimal one-world-holder case and dead held records.
        if state == 5 {
            w.units_mut().mark_dying(id);
        }
        (id, h as usize)
    });
    Host { owner, hit, id, preference: 0 }
}

#[test]
fn selection_balances_holders_in_every_citizen_state() {
    for female in [false, true] {
        for state in 0..6 {
            // trained, gathering, building, repairing, target gone, dead
            let mut h = host(state, female);
            h.owner.update(Location::caller(), |w| {
                for mode in [0, 1, 2, 4] {
                    let before = h.count(w);
                    let mut action = EeScreensGaFields::zeroed(ActionKind::MouseClick);
                    Ga::new(&mut action, &mut h).select_at_mouse(mode, w);
                    assert_eq!(h.count(w), before, "state {state}, female {female}, mode {mode}");
                }
            });
        }
    }
}

#[test]
fn random_selection_soak_preserves_holders() {
    let mut citizens: Vec<_> = (0..12).map(|i| host(i % 6, i % 2 == 0)).collect();
    let mut seed = 0x1234_5678u32;
    for _ in 0..100_000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let h = &mut citizens[(seed as usize >> 8) % 12];
        h.owner.update(Location::caller(), |w| {
            let before = h.count(w);
            let mut action = EeScreensGaFields::zeroed(ActionKind::MouseClick);
            Ga::new(&mut action, h).select_at_mouse(seed & 7, w);
            assert_eq!(h.count(w), before);
        });
    }
}

#[test]
fn command_pick_preferences_always_take_one_holder() {
    for preference in [0, 1] {
        let mut h = host(0, false);
        h.preference = preference;
        h.owner.update(Location::caller(), |w| {
            let before = h.count(w);
            let mut action = EeScreensGaFields::zeroed(ActionKind::MouseClick);
            let mut i = [preference as i64, 0, 0, 0, 0, 0, 0, 0];
            let picked = h.op(EE_SCREENS_GA_OP_PICK, &mut action, 0, &mut i, &mut [0.; 8], w);
            crate::gamecpp::unit_dereference(h.owner, picked as usize, w);
            assert_eq!(h.count(w), before);
        });
    }
}

#[test]
fn editor_pick_takes_one_holder_for_its_matching_release() {
    use crate::editor::{editor_actions::*, editor_seax::*};
    let h = host(0, false);
    h.owner.update(Location::caller(), |w| {
        let before = h.count(w);
        super::super::picker::TEST_HIT.set(Some((h.hit, 0)));
        let picked = super::super::editor_actions_host::seax(
            Some(h.owner),
            EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_PICK_AT_MOUSE,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            None,
            &[],
            &[],
            w,
        );
        super::super::picker::TEST_HIT.set(None);
        assert_eq!(picked as usize, h.hit);
        assert_eq!(h.count(w), before + 1);
        super::super::editor_actions_host::seax(
            Some(h.owner),
            EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_UNIT_RELEASE,
            picked as *mut _,
            std::ptr::null_mut(),
            None,
            &[],
            &[],
            w,
        );
        assert_eq!(h.count(w), before);
    });
}
