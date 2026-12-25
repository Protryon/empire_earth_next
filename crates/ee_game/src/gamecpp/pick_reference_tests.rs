//! Exercise the real action binding and picker retention with a geometric hit seam.
use crate::commands::game_actions::*;
use crate::commands::game_actions_host::SelectHost;
use crate::lle::nemsg::{make_fixed, NetMessage};
use crate::sim_world::WorldCell;
use ee_sim::ids::{ClassId, UnitHandle, UnitId};
use ee_sim::message_ids::GameMessageKind;
use ee_sim::unit_ids::EEUnitGoalKind;
use std::panic::Location;

struct Host {
    owner: &'static WorldCell,
    hit: UnitHandle,
    id: UnitId,
    preference: i32,
}
impl Host {
    fn count(&self, w: &ee_sim::World) -> u32 {
        w.units().holders(self.id).unwrap()
    }
}
impl SelectHost for Host {
    fn record(&mut self, _: GameMessageKind, _: &[ActionValue]) -> NetMessage {
        make_fixed(ee_sim::message_ids::EngineMessageKind::ClientRequestPause, &[])
    }
    fn select_units(
        &mut self,
        _: &mut EeScreensGaFields,
        _: ee_base::math::types::GeRectangle,
        _: Option<ClassId>,
        _: GameMessageKind,
        _: &mut ee_sim::World,
    ) -> Option<NetMessage> {
        unreachable!()
    }
    fn post(&mut self, _: super::GameAction) {}
    fn mouse(&mut self) -> [f32; 2] {
        [0.0; 2]
    }
    fn pick(&mut self, at: [f32; 2], prefer_resources: bool, w: &mut ee_sim::World) -> Option<UnitHandle> {
        let before = self.count(w);
        super::super::picker::TEST_HIT.set(Some((self.hit, self.preference)));
        let picked = super::super::picker::pick_default_at(self.owner, at, prefer_resources.into(), true, w);
        super::super::picker::TEST_HIT.set(None);
        // Assert before release so the unfixed build fails without aborting the test process.
        assert_eq!(self.count(w), before + 1, "pick must own exactly one temporary holder");
        picked
    }
    fn reference(&mut self, _: UnitHandle, _: &mut ee_sim::World) {
        unreachable!()
    }
    fn release(&mut self, unit: UnitHandle, w: &mut ee_sim::World) {
        crate::gamecpp::unit_dereference(self.owner, unit, w);
    }
    fn unit_id(&mut self, _: UnitHandle, w: &ee_sim::World) -> u32 {
        w.units().get(self.id).unwrap().rts.unit_id
    }
}

fn host(state: usize, female: bool) -> Host {
    let owner: &'static WorldCell = Box::leak(Box::new(WorldCell::isolated()));
    let (id, hit) = owner.update(Location::caller(), |w| {
        let mut unit = Box::new(ee_sim::world::Unit::new(true));
        unit.rts.is_valid = true;
        unit.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.unit_id = if female { 16777238 } else { 16777239 };
        unit.unit.hit_points = if state == 5 { 0 } else { 50 };
        let (id, h) = w.units_mut().insert(unit, false);
        let target = w.units_mut().insert(Box::new(ee_sim::world::Unit::new(true)), false).0;
        let goal = ee_sim::units::goal_obj::goal_new_in(
            w,
            match state {
                0 => EEUnitGoalKind::kGoalLocation,
                1 => EEUnitGoalKind::kGoalGather,
                _ => EEUnitGoalKind::kGoalBuildRepair,
            },
            false,
            0,
        );
        let u = w.units_mut().get_mut(id).unwrap();
        u.unit.complex_unit = Some(id);
        u.complex.goal_state = Some(goal);
        if matches!(state, 2..=4) {
            u.complex.citizen_build_queue.push(Some(target));
        }
        if state == 4 {
            w.units_mut().remove(target);
        }
        // Include the minimal one-world-holder case and dead held records.
        if state == 5 {
            w.units_mut().mark_dying(id);
        }
        (id, h)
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
            let picked = h.pick([0.0; 2], preference != 0, w).unwrap();
            h.release(picked, w);
            assert_eq!(h.count(w), before);
        });
    }
}

#[test]
fn editor_pick_takes_one_holder_for_its_matching_release() {
    let h = host(0, false);
    h.owner.update(Location::caller(), |w| {
        let before = h.count(w);
        super::super::picker::TEST_HIT.set(Some((h.hit, 0)));
        let picked = super::super::editor_actions_host::pick_at_mouse(h.owner, w);
        super::super::picker::TEST_HIT.set(None);
        assert_eq!(picked, w.units().id_of_handle(h.hit));
        assert_eq!(h.count(w), before + 1);
        super::super::unit_dereference(h.owner, h.hit, w);
        assert_eq!(h.count(w), before);
    });
}
