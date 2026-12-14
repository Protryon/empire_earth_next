//! `EECivilizationManager.cpp`'s C++ logic in Rust over one-statement shims (UI lane round 11): the simulation's
//! host whole (the old `EECivHostCall`: the unit sets, the player's class upgrades read and written, the units'
//! sight, the player's fields, the powers' research, media, sight pulse, camouflage and tech nodes, for
//! `ee_sim::tech::civ_apply`), and `FillCivilizationList` (the premade civilizations' list, one header per era).

use ee_sim::tech::civ_apply::*;
use ee_sim::world::player_fields::{EeUnitsPlayerFields, EeUnitsPlayerSaved};
use ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use ee_sim::world::unit_class_fields::EeUnitsUnitClassFields;

use crate::screens::civ_whole::CbHost;
use crate::screens::game_cpp::Cpp;

/// The records are borrowed only for arithmetic and field copies. Host calls
/// must happen before or after the operation, never under a world borrow.
trait Records {
    fn class(&mut self, handle: usize, read: impl FnOnce(&EeUnitsUnitClassUpgradeFields, &EeUnitsUnitClassFields));
    fn upgrade(&mut self, handle: usize, write: impl FnOnce(&mut EeUnitsUnitClassUpgradeFields));
    fn player(&mut self, handle: usize, visit: impl FnOnce(&mut EeUnitsPlayerSaved, &mut EeUnitsPlayerFields));
}

pub(super) struct WorldRecords;

impl Records for WorldRecords {
    fn class(&mut self, handle: usize, read: impl FnOnce(&EeUnitsUnitClassUpgradeFields, &EeUnitsUnitClassFields)) {
        ee_sim::world::unit_class_upgrade::with_upgrade_class(handle as u64, |upgrade, class| {
            if let Some(class) = class {
                read(&upgrade.fields, &class.fields);
            }
        });
    }

    fn upgrade(&mut self, handle: usize, write: impl FnOnce(&mut EeUnitsUnitClassUpgradeFields)) {
        ee_sim::world::unit_class_upgrade::with_upgrade_mut(handle as u64, |u| write(&mut u.fields));
    }

    fn player(&mut self, handle: usize, visit: impl FnOnce(&mut EeUnitsPlayerSaved, &mut EeUnitsPlayerFields)) {
        ee_sim::world::player_fields::with_player_fields_mut(handle as u64, visit);
    }
}

pub(super) struct Host<'a, C: Cpp + ?Sized, R = WorldRecords> {
    c: &'a mut C,
    records: R,
}
impl<'a, C: Cpp + ?Sized> Host<'a, C> {
    pub(super) fn new(c: &'a mut C) -> Self {
        Self { c, records: WorldRecords }
    }
}
impl<C: Cpp + ?Sized, R: Records> CivHost for Host<'_, C, R> {
    fn set_exists(&mut self, set: i64) -> bool {
        self.c.civh_set_exists(set)
    }
    fn class_count(&mut self) -> i64 {
        self.c.civh_class_count()
    }
    fn set_contains(&mut self, set: i64, unit: i64) -> bool {
        self.c.civh_set_contains(set, unit)
    }
    fn class_stats(&mut self, player: i32, unit: i64) -> Option<EeTechCivStats> {
        if !self.c.civh_class_listed(unit) {
            return None;
        }
        let u = self.c.civh_upgrade(player, unit);
        if u == 0 {
            return None;
        }
        let mut result = None;
        self.records.class(u, |up, cl| {
            let s = result.insert(EeTechCivStats::default());
            s.up_attack = up.mAttack;
            s.up_reload_time = up.mReloadTime as i64;
            s.up_range = up.mRange;
            s.up_line_of_sight = up.mLineOfSight;
            s.up_max_velocity = up.mMaxVelocity;
            s.up_flight_time = up.mFlightTime as i64;
            s.up_area_effect = up.mAreaEffect;
            s.up_build_time_scale = up.mBuildTimeScale;
            s.up_repair_rate = up.mRepairRate as i64;
            s.up_area_effect_scale = up.mAreaEffectScale;
            s.up_cost_scale = up.mCostScale;
            s.class_attack = cl.mAttack as i64;
            s.class_reload_time = cl.mReloadTime as i64;
            s.class_range = cl.mRange;
            s.class_line_of_sight = cl.mLineOfSight;
            s.class_max_velocity = cl.mMaxVelocity;
            s.class_flight_time = cl.mFlightTime as i64;
            s.class_area_effect = cl.mAreaEffect;
            s.class_repair_rate = cl.mRepairRate as i64;
            s.class_area_effect_scale = cl.mAreaEffectScale;
            s.class_category = cl.mCategory as i32 as i64;
            for i in 0..6 {
                s.up_armor[i] = up.mArmor[i];
                s.class_armor[i] = cl.mArmor[i] as i64;
            }
            for i in 0..7 {
                s.up_gather_times[i] = up.mGatherTimes[i] as i64;
                s.class_gather_times[i] = cl.mGatherTimes[i] as i64;
            }
        });
        result
    }
    fn write_stat(&mut self, player: i32, unit: i64, stat: UpgradeChange) {
        let u = self.c.civh_upgrade(player, unit);
        match stat {
            UpgradeChange::Range(v) => self.c.civh_put_range(u, v),
            UpgradeChange::Speed(v) => self.c.civh_put_max_velocity(u, v),
            change => self.records.upgrade(u, |up| match change {
                UpgradeChange::Attack(v) => up.mAttack = v,
                UpgradeChange::ReloadTime(v) => up.mReloadTime = v as i32,
                UpgradeChange::Armor(v) => up.mArmor = v,
                UpgradeChange::LineOfSight(v) => up.mLineOfSight = v,
                UpgradeChange::FlightTime(v) => up.mFlightTime = v as i32,
                UpgradeChange::AreaEffect(v) => up.mAreaEffect = v,
                UpgradeChange::GatherTimes(v) => up.mGatherTimes = v.map(|x| x as i32),
                UpgradeChange::BuildTime(v) => up.mBuildTimeScale = v,
                UpgradeChange::RepairRate(v) => up.mRepairRate = v as i32,
                UpgradeChange::AreaEffectScale(v) => up.mAreaEffectScale = v,
                UpgradeChange::Cost(v) => up.mCostScale = v,
                UpgradeChange::Range(_) | UpgradeChange::Speed(_) => unreachable!(),
            }),
        }
    }
    fn variant_factor(&mut self, unit: i64) -> f32 {
        self.c.civh_variant_factor(unit)
    }
    fn hit_points(&mut self, player: i32, unit: i64, value: f32) {
        self.c.civh_hit_points(player, unit, value)
    }
    fn sight(&mut self, player: i32, unit: i64, enabled: bool) {
        let ty = unit as u32 as u64;
        let mut current = self.c.civh_first_unit(player);
        while current != 0 {
            if self.c.civh_unit_type(current) == ty {
                if enabled {
                    self.c.civh_sight_on(current);
                } else {
                    self.c.civh_sight_off(current);
                }
            }
            current = self.c.civh_next_unit(current);
        }
    }
    fn conversion(&mut self, player: i32) -> f32 {
        let mut value = 0.;
        self.records.player(self.c.civc_player(i64::from(player)), |_, fields| value = fields.mConversionFactor);
        value
    }
    fn set_conversion(&mut self, player: i32, value: f32) {
        self.records.player(self.c.civc_player(i64::from(player)), |_, fields| fields.mConversionFactor = value);
    }
    fn high_ground(&mut self, player: i32) -> f32 {
        let mut value = 0.;
        self.records.player(self.c.civc_player(i64::from(player)), |saved, _| value = saved.mHighGroundBonus);
        value
    }
    fn set_high_ground(&mut self, player: i32, value: f32) {
        self.records.player(self.c.civc_player(i64::from(player)), |saved, _| saved.mHighGroundBonus = value);
    }
    fn share_bonus(&mut self, player: i32) -> i32 {
        let mut value = 0;
        self.records.player(self.c.civc_player(i64::from(player)), |_, fields| value = fields.mShareBonus);
        value
    }
    fn set_share_bonus(&mut self, player: i32, value: i32) {
        self.records.player(self.c.civc_player(i64::from(player)), |_, fields| fields.mShareBonus = value);
    }
    fn population_limit(&mut self, player: i32) -> i32 {
        self.c.civh_population_limit(player) as i32
    }
    fn area_effects(&mut self, player: i32) {
        self.c.civh_recompute_area_effects(player);
        self.c.civh_show_selection_areas(player);
    }
    fn research(&mut self, player: i32, tech: i64) {
        self.c.civh_research(player, tech);
    }
    fn researched(&mut self, player: i32, tech: i64) -> Option<bool> {
        let node = self.c.civh_node(player, tech);
        (node != 0).then(|| self.c.civh_node_researched(node))
    }
    fn research_node(&mut self, player: i32, tech: i64) {
        let node = self.c.civh_node(player, tech);
        if node != 0 {
            self.c.civh_node_research(node);
        }
    }
    fn load_sound(&mut self, player: i32, id: i64) {
        let sound = self.c.civh_sound(id);
        if sound != 0 {
            self.c.civh_sound_load(sound);
            self.c.civh_add_sound(player, sound);
        }
    }
    fn load_effect(&mut self, player: i32, id: i64) {
        let effect = self.c.civh_effect(id);
        if effect != 0 {
            self.c.civh_effect_load(effect);
            self.c.civh_add_effect(player, effect);
        }
    }
    fn pulse_sight(&mut self, player: i32, unit: i64, radius: f32) {
        self.c.civh_pulse_sight(player, radius, unit);
    }
    fn mining_limit(&mut self, player: i32, value: i32) {
        self.records.player(self.c.civc_player(i64::from(player)), |_, fields| fields.mMiningLimit = value);
    }
    fn camouflage(&mut self, player: i32) {
        self.c.civh_camouflage(player);
    }
    fn allow_tech(&mut self, player: i32, tech: i64, allow: bool) {
        let node = self.c.civh_node(player, tech);
        if node != 0 {
            self.c.civh_node_set_allowed(node, allow);
            if !allow {
                self.c.civh_node_set_obsolete(node);
            }
        }
    }
}

/// `FillCivilizationList` of the eras' name ids and the premade civilizations' era and name ids: the list `list`
/// emptied, then per era with a name its header line (`<era>/0/Category`) and a line per civilization of that era
/// with a name (`<era>/<name>/ / / / / `) (the list's ops through `h`: a model-backed screen's list,
/// `civ_list_state::OwnList`; its line 0 selected by the caller when it takes tabs).
pub(crate) fn fill_civilization_list_of<H: CbHost>(h: &mut H, list: usize, eras: &[i32], civilizations: &[(i32, i32)]) {
    use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_L_DELETE_ALL};
    h.v(EE_SCREENS_CBW_L_DELETE_ALL, list, 0, 0, 0);
    for &era in eras {
        let (error, category) = h.string(era as i64);
        if error != 0 {
            continue;
        }
        let mut header = category.clone();
        header.extend_from_slice(b"/0/Category");
        crate::screens::civ_list::add_line(h, list, &header);
        for &(_, name_id) in civilizations.iter().filter(|&&(e, _)| e == era) {
            let (error, name) = h.string(name_id as i64);
            if error != 0 {
                continue;
            }
            let mut line = category.clone();
            line.push(b'/');
            line.extend_from_slice(&name);
            line.extend_from_slice(b"/ / / / / ");
            crate::screens::civ_list::add_line(h, list, &line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::game_cpp::Fake;

    #[derive(Default)]
    struct TestRecords {
        up: EeUnitsUnitClassUpgradeFields,
        class: EeUnitsUnitClassFields,
        saved: EeUnitsPlayerSaved,
        fields: EeUnitsPlayerFields,
    }

    impl Records for TestRecords {
        fn class(&mut self, handle: usize, read: impl FnOnce(&EeUnitsUnitClassUpgradeFields, &EeUnitsUnitClassFields)) {
            assert_eq!(handle, 100);
            read(&self.up, &self.class);
        }
        fn upgrade(&mut self, handle: usize, write: impl FnOnce(&mut EeUnitsUnitClassUpgradeFields)) {
            assert_eq!(handle, 100);
            write(&mut self.up);
        }
        fn player(&mut self, handle: usize, visit: impl FnOnce(&mut EeUnitsPlayerSaved, &mut EeUnitsPlayerFields)) {
            assert_eq!(handle, 9);
            visit(&mut self.saved, &mut self.fields);
        }
    }

    #[test]
    fn a_class_without_an_upgrade_answers_nothing() {
        let mut fake = Fake::default();
        fake.answer("civh_class_listed", &[1]);
        assert_eq!(Host::new(&mut fake).class_stats(2, 7), None);
        assert_eq!(fake.calls(), "civh_class_listed(7)\ncivh_upgrade(2, 7)");
    }

    #[test]
    fn a_class_reads_the_upgrade_and_its_class() {
        let mut up = EeUnitsUnitClassUpgradeFields::default();
        let mut cl = EeUnitsUnitClassFields::default();
        (up.mAttack, up.mArmor[2], cl.mCategory, cl.mGatherTimes[1]) = (3.0, 4.0, 5, 9);
        let mut fake = Fake::default();
        fake.answer("civh_class_listed", &[1]).answer("civh_upgrade", &[100]);
        let records = TestRecords { up, class: cl, ..Default::default() };
        let stats = Host { c: &mut fake, records }.class_stats(2, 7).unwrap();
        assert_eq!((stats.up_attack, stats.class_category), (3.0, 5));
        assert_eq!((stats.up_armor[2], stats.class_gather_times[1]), (4.0, 9));
        assert_eq!(fake.calls(), "civh_class_listed(7)\ncivh_upgrade(2, 7)");
    }

    #[test]
    fn a_put_writes_its_stat_only() {
        let mut records = TestRecords::default();
        let mut fake = Fake::default();
        fake.answer("civh_upgrade", &[100]);
        records.up.mAttack = 7.;
        let mut h = Host { c: &mut fake, records };
        h.write_stat(2, 7, UpgradeChange::GatherTimes([0, 0, 0, 0, 0, 0, 12]));
        assert_eq!((h.records.up.mGatherTimes[6], h.records.up.mGatherTimes[5]), (12, 0));
        assert_eq!(h.records.up.mAttack, 7.);
        assert_eq!(fake.calls(), "civh_upgrade(2, 7)");
    }

    #[test]
    fn the_sight_walks_the_units_of_the_type() {
        let mut fake = Fake::default();
        fake.answer("civh_first_unit", &[10]).answer("civh_next_unit", &[11, 0]).answer("civh_unit_type", &[7, 8]);
        Host::new(&mut fake).sight(2, 7, true);
        assert_eq!(
            fake.calls(),
            "civh_first_unit(2)\ncivh_unit_type(10)\ncivh_sight_on(10)\ncivh_next_unit(10)\ncivh_unit_type(11)\n\
             civh_next_unit(11)"
        );
    }

    #[test]
    fn the_nodes_answers_and_the_allowed_tech() {
        let mut fake = Fake::default();
        assert_eq!(Host::new(&mut fake).researched(2, 7), None);
        fake.answer("civh_node", &[40]);
        Host::new(&mut fake).allow_tech(2, 7, false);
        assert!(fake
            .calls()
            .ends_with("civh_node(2, 7)\ncivh_node_set_allowed(40, false)\ncivh_node_set_obsolete(40)"));
    }

    #[test]
    fn a_missing_player_does_not_project_any_records() {
        let mut fake = Fake::default();
        assert_eq!(Host::new(&mut fake).share_bonus(2), 0);
        assert_eq!(fake.calls(), "civc_player(2)");
    }

    #[test]
    fn a_mining_limit_changes_only_the_live_player_field() {
        let mut records = TestRecords::default();
        records.saved.mHighGroundBonus = 3.5;
        let mut fake = Fake::default();
        fake.answer("civc_player", &[9]);
        let mut h = Host { c: &mut fake, records };
        h.mining_limit(2, 12);
        assert_eq!(h.records.fields.mMiningLimit, 12);
        assert_eq!(h.records.saved.mHighGroundBonus, 3.5);
        assert_eq!(fake.calls(), "civc_player(2)");
    }

    #[test]
    fn a_share_bonus_read_and_high_ground_write_are_independent() {
        let mut records = TestRecords::default();
        records.fields.mShareBonus = 3;
        let mut fake = Fake::default();
        fake.answer("civc_player", &[9, 9]);
        let mut h = Host { c: &mut fake, records };
        assert_eq!(h.share_bonus(2), 3);
        h.set_high_ground(2, 1.5);
        assert_eq!(h.records.saved.mHighGroundBonus, 1.5);
        assert_eq!(h.records.fields.mShareBonus, 3);
    }
}
