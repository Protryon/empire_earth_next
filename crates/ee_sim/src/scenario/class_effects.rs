//! Scenario class changes update a player's upgrade. Sight and herd changes
//! must run after releasing the borrow of the upgrade and its class.
use super::class_attribute::Adjustment;
use super::effect_types::AttributeChange;
use super::kinds::{AmountMode, ClassAttribute, EffectAction, ObjectAction, UnitAttribute};
use crate::ids::PlayerId;
use crate::ids::{ClassId, HerdHandle, PlayerHandle, StatsHandle, UnitClassHandle, UnitHandle};
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields as Upgrade;
use crate::world::unit_class_fields::EeUnitsUnitClassFields as Class;

pub trait ClassEffects {
    fn change_class(
        &mut self,
        slot: Option<PlayerId>,
        ty: Option<ClassId>,
        change: AttributeChange,
        seed: Option<u32>,
        sim_world: &mut crate::World,
    );
}

#[cfg(test)]
impl<T: super::host::Host> ClassEffects for T {
    fn change_class(
        &mut self,
        slot: Option<PlayerId>,
        ty: Option<ClassId>,
        c: AttributeChange,
        seed: Option<u32>,
        _sim_world: &mut crate::World,
    ) {
        use super::effect_trace::Trace;
        let ty = ty.filter(|&ty| {
            let args = [
                slot.map_or(-1, |slot| slot.raw().into()),
                i64::from(ty.raw()),
                i64::from(c.attribute),
                i64::from(c.percent),
                i64::from(c.amount),
                i64::from(c.mode),
            ];
            if self.record(Trace::CaModify, &args) == 0 {
                return false;
            }
            self.record(Trace::CaPending, &args);
            true
        });
        if let Some(seed) = seed {
            self.record(
                Trace::CaCapture,
                &[
                    slot.map_or(-1, |slot| slot.raw().into()),
                    ty.map_or(-1, |ty| i64::from(ty.raw())),
                    i64::from(c.attribute) | (i64::from(c.percent) << 32),
                    i64::from(c.amount),
                    i64::from(c.mode),
                    i64::from(seed),
                ],
            );
        }
    }
}

/// Resolve the same upgrade slot as ClassTarget before committing to a
/// selection. A stand-in from a partial restore cannot supply base values.
#[cfg(not(test))]
pub(super) fn installed_upgrade(
    world: &crate::World,
    player: &crate::world::Player,
    ty: ClassId,
    attribute: u32,
) -> bool {
    let Some(&handle) = player.objects.upgrades.get(ty.index()) else { return false };
    let Some(upgrade) = world.upgrade(handle) else { return false };
    let (Some(base), projectile) = upgrade.linked_classes(world.unit_classes()) else { return false };
    let Some(UnitAttribute::Bonus(attribute)) = UnitAttribute::from_number(attribute) else { return true };
    match attribute {
        ClassAttribute::Range => base.links.projectile_class.is_none() || projectile.is_some(),
        ClassAttribute::LineOfSight => world.map().is_some(),
        ClassAttribute::AnimalAiActive => {
            player.lists.is_some() && world.data.find_animal_id(i32::from(base.fields.unit_type.raw())).is_some()
        }
        _ => true,
    }
}

fn set_herd_activity(world: &mut crate::World, herds: &[HerdHandle], active: bool) {
    let areas = world.areas_mut();
    for &herd in herds.iter().rev() {
        if let Some(fields) = areas.herd_fields_mut(herd) {
            fields.is_active = active;
        }
    }
}

fn changes(change: AttributeChange, attribute: ClassAttribute) -> bool {
    UnitAttribute::from_number(change.attribute) == Some(UnitAttribute::Bonus(attribute))
}

fn adjustment(change: AttributeChange) -> Adjustment {
    Adjustment {
        percent: change.percent,
        amount: change.amount,
        add: AmountMode::of_unit(change.mode) == AmountMode::Increase,
    }
}

fn apply_change(upgrade: &mut Upgrade, class: Option<&Class>, projectile: Option<&Class>, change: AttributeChange) {
    let a = adjustment(change);
    let base = |get: fn(&Class) -> f32| class.map_or(0., get);
    // An unknown attribute still queues a pending effect.
    let Some(UnitAttribute::Bonus(attribute)) = UnitAttribute::from_number(change.attribute) else { return };
    match attribute {
        ClassAttribute::Armor(kind) => {
            let i = kind.index();
            upgrade.armor[i] = a.armor(class.map_or(0., |c| c.armor[i] as f32), upgrade.armor[i]);
        }
        ClassAttribute::ReloadTime => {
            upgrade.reload_time = a.integer(base(|c| c.reload_time as f32), upgrade.reload_time)
        }
        ClassAttribute::Attack => upgrade.attack = a.scalar(base(|c| c.attack as f32), upgrade.attack),
        ClassAttribute::WorkRate => upgrade.work_rate = a.integer(base(|c| c.work_rate as f32), upgrade.work_rate),
        ClassAttribute::FlightTime => {
            upgrade.flight_time = a.flight_time(base(|c| c.flight_time as f32), upgrade.flight_time)
        }
        ClassAttribute::Leadership => upgrade.leadership = a.scalar(base(|c| c.leadership as f32), upgrade.leadership),
        ClassAttribute::MaxObjectsCarried => {
            upgrade.max_object_carry = a.integer(base(|c| c.max_object_carry as f32), upgrade.max_object_carry)
        }
        ClassAttribute::Repair => upgrade.repair_rate = a.integer(base(|c| c.repair_rate as f32), upgrade.repair_rate),
        ClassAttribute::HitPoints => {
            upgrade.max_hit_points = a.hit_points(base(|c| c.hit_points as f32), upgrade.max_hit_points)
        }
        ClassAttribute::CarryAmount => {
            upgrade.carry_amount = a.integer(base(|c| c.carry_amount as f32), upgrade.carry_amount)
        }
        ClassAttribute::Healing => {
            upgrade.healing_points = a.integer(base(|c| c.healing_points as f32), upgrade.healing_points)
        }
        ClassAttribute::Range => {
            if let Some(c) = class {
                crate::units::improve::set_range(upgrade, c, projectile, a.scalar(c.range, upgrade.range));
            }
        }
        ClassAttribute::MaxVelocity => {
            if let Some(c) = class {
                crate::units::stats::set_max_velocity(upgrade, c, a.velocity(c.max_velocity, upgrade.max_velocity));
            }
        }
        ClassAttribute::Power => upgrade.power = a.integer(base(|c| c.power as f32), upgrade.power),
        ClassAttribute::AnimalAiActive => upgrade.is_initialized = a.flag(upgrade.is_initialized),
        ClassAttribute::CameraFocus => upgrade.camera_focus = a.camera(upgrade.camera_focus),
        // Sight has its own ordering below.
        ClassAttribute::LineOfSight => {}
    }
}

fn queue_change(
    store: &mut super::store::ScenarioStore,
    manager: crate::ids::ScenarioManagerId,
    player: Option<PlayerId>,
    unit_type: ClassId,
    c: AttributeChange,
) {
    let effect = store.new_element(super::lists::ScenarioElementKind::Effects);
    let e = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().fields;
    e.attribute_unit = u32::MAX;
    e.set_action(EffectAction::Object(ObjectAction::UnitAttribute));
    e.attribute_unit_type = unit_type.raw().into();
    e.attribute_player = player.map_or(-1, |player| player.raw().into());
    e.object = 0;
    e.attribute = c.attribute;
    e.uses_percent = c.percent;
    e.attribute_amount = c.amount as u32;
    e.attribute_mode = c.mode as u32;
    store.add_pending_copy(manager, Some(effect));
    store.remove_element(effect);
}

fn capture_args(change: AttributeChange, player: Option<PlayerId>, unit_type: Option<ClassId>) -> [i32; 7] {
    [
        change.attribute as i32,
        i32::from(change.percent),
        player.map_or(-1, |player| player.raw().into()),
        unit_type.map_or(-1, |ty| ty.raw() as i32),
        change.amount,
        change.mode,
        0,
    ]
}

/// The value is computed before any removal callbacks run. Keep only the
/// list handles that need their sight reinstated after the upgrade changes.
pub(super) struct SightChange {
    upgrade: StatsHandle,
    first: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    result: f32,
    nodes: Vec<UnitHandle>,
}

impl SightChange {
    /// Scan past nonmatching units in one borrow. Resume from the previous
    /// match's live next link only after the sight callback has returned.
    fn next(&self, world: &crate::World, previous: Option<UnitHandle>) -> Option<(UnitHandle, UnitHandle)> {
        use crate::world::UnitView;
        let mut unit = match previous {
            None => UnitView::from_world_handle(world, self.first)?,
            Some(handle) => UnitView::from_world_handle(world, handle)?.next_in(world)?,
        };
        loop {
            let owner = unit.complex_key_in(world);
            if let Some(owner) = owner.filter(|_| unit.class_in(world).map(|c| c.handle()) == self.class) {
                return Some((unit.key(), owner));
            }
            unit = unit.next_in(world)?;
        }
    }

    fn advance(mut self, world: &mut crate::World) -> SightAction {
        if let Some((node, owner)) = self.next(world, self.nodes.last().copied()) {
            self.nodes.push(node);
            return SightAction::Hide(owner, self);
        }
        if let Some(upgrade) = world.upgrade_mut(self.upgrade) {
            upgrade.fields.line_of_sight = self.result;
        }
        SightAction::Restore(self.nodes)
    }
}

#[derive(Default)]
struct ClassTarget {
    player: Option<PlayerHandle>,
    id: Option<PlayerId>,
    upgrade: Option<StatsHandle>,
}

impl ClassTarget {
    fn resolve(world: &crate::World, player: Option<(PlayerHandle, PlayerId)>, ty: Option<ClassId>) -> Self {
        let Some((player, id)) = player else { return Self::default() };
        let upgrade = ty.and_then(|ty| *world.player_by_handle(player)?.objects.upgrades.get(ty.index())?);
        Self { player: Some(player), id: Some(id), upgrade }
    }

    fn start(&self, world: &mut crate::World, change: AttributeChange) -> Option<SightChange> {
        if changes(change, ClassAttribute::LineOfSight) {
            let player = world.player_by_handle(self.player)?;
            let upgrade = self.upgrade?;
            let u = world.upgrade(upgrade)?;
            let class = u.class_id().and_then(|id| world.class(id));
            return Some(SightChange {
                upgrade,
                first: crate::world::PlayerView::from_player(player).first_unit_in(world).map(|u| u.key()),
                class: class.map(crate::world::UnitClass::as_handle),
                result: adjustment(change).scalar(class.map_or(0., |c| c.fields.line_of_sight), u.fields.line_of_sight),
                nodes: Vec::new(),
            });
        }
        let updated = world.upgrade_and_class_table_mut(self.upgrade).map(|(u, classes)| {
            let (class, projectile) = u.linked_classes(classes);
            apply_change(&mut u.fields, class.map(|c| &c.fields), projectile.map(|c| &c.fields), change);
            (class.map(|c| c.fields.unit_type).unwrap_or_default(), u.fields.is_initialized)
        });
        if changes(change, ClassAttribute::AnimalAiActive) {
            let (ty, active) = updated.unwrap_or_default();
            let animal = world.data.find_animal_id(ty.raw().into())?;
            let player = world.player_by_handle(self.player)?;
            let herds = crate::units::player_lists::matching_herds(world, player, animal as u32);
            set_herd_activity(world, &herds, active);
        }
        None
    }
}

#[derive(Default)]
pub(super) struct ClassRecord {
    id: Option<PlayerId>,
    unit_type: Option<ClassId>,
    fields: Option<Upgrade>,
}

pub(super) enum SightAction {
    Hide(UnitHandle, SightChange),
    Restore(Vec<UnitHandle>),
}

pub(super) enum Phase {
    Start,
    Removing(SightChange),
    Restored,
}

impl SightAction {
    fn resume(self, mut sight: impl FnMut(UnitHandle, bool)) -> Phase {
        match self {
            Self::Hide(unit, scan) => {
                sight(unit, false);
                Phase::Removing(scan)
            }
            Self::Restore(nodes) => {
                for unit in nodes {
                    sight(unit, true);
                }
                Phase::Restored
            }
        }
    }
}

impl Phase {
    /// Apply, queue and snapshot an ordinary change in one borrow. Sight callbacks
    /// may edit the live list or replace the player's upgrade. The original upgrade
    /// receives the computed value, while the queue and capture see the restored world.
    pub(super) fn advance(
        self,
        world: &mut crate::World,
        player: Option<(PlayerHandle, PlayerId)>,
        manager: Option<crate::ids::ScenarioManagerId>,
        ty: Option<ClassId>,
        change: AttributeChange,
        record: Option<&mut ClassRecord>,
    ) -> Option<SightAction> {
        let (target, queue) = match self {
            Phase::Start => {
                let target = ClassTarget::resolve(world, player, ty);
                let queue = target.upgrade.is_some();
                if queue {
                    if let Some(scan) = target.start(world, change) {
                        return Some(scan.advance(world));
                    }
                }
                (target, queue)
            }
            Phase::Removing(scan) => return Some(scan.advance(world)),
            Phase::Restored => (ClassTarget::resolve(world, player, ty), true),
        };
        let unit_type =
            world.upgrade(target.upgrade).and_then(|u| world.class(u.class_id()?)).map(|c| c.fields.unit_type);
        if queue {
            if let Some(mid) = manager {
                queue_change(world.scenario_mut(), mid, target.id, unit_type.unwrap_or_default(), change);
            }
        }
        if let Some(record) = record {
            record.id = target.player.and(target.id);
            record.unit_type = unit_type;
            record.fields =
                target.upgrade.map(|upgrade| world.upgrade(upgrade).map_or_else(Upgrade::default, |u| u.fields));
        }
        None
    }
}

#[cfg(not(test))]
impl ClassEffects for crate::scenario::host::EeScenarioHost<'_> {
    fn change_class(
        &mut self,
        slot: Option<PlayerId>,
        ty: Option<ClassId>,
        change: AttributeChange,
        seed: Option<u32>,
        sim_world: &mut crate::World,
    ) {
        let owner = self.scene.owner();
        let mut record = seed.map(|_| ClassRecord::default());
        let mut phase = Phase::Start;
        while let Some(action) =
            self.scene.edit(|edit| edit.change_class(slot, ty, change, phase, record.as_mut()), sim_world)
        {
            phase = action.resume(|unit, on| crate::units::unit_calls::game::sight_here_in(owner, unit, on, sim_world));
        }
        if let Some((seed, record)) = seed.zip(record) {
            let args = capture_args(change, record.id, record.unit_type);
            crate::scenario::entry::capture_class_change(
                self.scene,
                &args,
                record.id,
                record.fields.as_ref(),
                seed,
                sim_world,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ids::ArmorKind;
    use crate::scenario::lists::ScenarioElementKind::Pending;
    fn change(attribute: ClassAttribute, percent: bool, amount: i32) -> AttributeChange {
        let bonus = Some(UnitAttribute::Bonus(attribute));
        let attribute = (0..100).find(|&number| UnitAttribute::from_number(number) == bonus).unwrap();
        AttributeChange { attribute, percent, amount, mode: 0 }
    }

    #[test]
    fn class_base_and_upgrade_values_are_distinct() {
        let class = Class { reload_time: 3, armor: [1, 2, 3, 4, 5, 6], ..Class::default() };
        let mut u = Upgrade { power: -9, attack: 2.25, ..Upgrade::default() };
        u.armor[2] = 8.5;
        for c in [
            change(ClassAttribute::Power, false, 11),
            change(ClassAttribute::Attack, false, 2),
            change(ClassAttribute::Armor(ArmorKind::Pierce), true, 100),
            change(ClassAttribute::ReloadTime, true, 100),
            change(ClassAttribute::CameraFocus, false, 150),
            change(ClassAttribute::HitPoints, false, 450),
            change(ClassAttribute::Armor(ArmorKind::Shock), false, 2),
            change(ClassAttribute::Armor(ArmorKind::Missile), true, 50),
        ] {
            apply_change(&mut u, Some(&class), None, c);
        }
        assert_eq!((u.power, u.attack, u.reload_time), (2, 4.25, 3));
        assert_eq!((u.max_hit_points, u.camera_focus), (450, 1.5));
        assert_eq!((u.armor[0], u.armor[2], u.armor[5]), (2., 11.5, 6.));
    }

    #[test]
    fn range_and_speed_update_derived_motion_fields() {
        let class = Class { range: 4.5, max_velocity: 3., acceleration: 4., ..Class::default() };
        let mut u = Upgrade { launch_speed: 1., max_velocity: 3., ..Upgrade::default() };
        apply_change(&mut u, Some(&class), None, change(ClassAttribute::Range, true, 200));
        assert_eq!((u.range, u.launch_speed), (9., 0.));
        apply_change(&mut u, Some(&class), None, change(ClassAttribute::MaxVelocity, true, 100));
        assert_eq!((u.max_velocity, u.acceleration, u.inverse_acceleration), (6., 8., 0.125));
        apply_change(&mut u, None, None, change(ClassAttribute::Range, false, 3));
        assert_eq!(u.range, 9.);
    }

    #[test]
    fn sight_is_removed_from_owners_then_restored_on_matching_nodes() {
        let sim_world = &mut crate::World::new();
        let f = crate::world::view_tests::fixture(sim_world);
        let arena = crate::scenario::world_views::fixture_scene(None).owner();
        let class = crate::ids::ClassId::new(0);
        let (soldier, cargo) = arena.update(|w| {
            let soldier = w.units().key_of(f.soldier_id).unwrap();
            let cargo = w.units().key_of(f.cargo_id).unwrap();
            let u = w.units_mut().get_mut(f.cargo_id).unwrap();
            u.unit.unit_class = Some(class);
            u.unit.complex_unit = Some(f.soldier_id);
            (soldier, cargo)
        });
        let player = f.player_key;
        let (upgrade, replacement, manager) = arena.update(|world| {
            let mut upgrade = crate::world::UnitClassUpgrade::new(Some(class));
            upgrade.fields.line_of_sight = 3.;
            let upgrade = world.register_upgrade(upgrade);
            let mut replacement = crate::world::UnitClassUpgrade::new(None);
            replacement.fields.line_of_sight = 24.;
            let replacement = world.register_upgrade(replacement);
            world.player_by_handle_mut(player).unwrap().objects.upgrades = vec![Some(upgrade)];
            (upgrade, replacement, world.scenario_mut().new_manager())
        });
        let mut log = Vec::new();
        let mut record = ClassRecord::default();
        let mut phase = Phase::Start;
        while let Some(action) = arena.update(|world| {
            phase.advance(
                world,
                Some((player, PlayerId::new(1).unwrap())),
                Some(manager),
                Some(ClassId::new(0)),
                change(ClassAttribute::LineOfSight, false, 9),
                Some(&mut record),
            )
        }) {
            phase = action.resume(|unit, on| {
                arena.update(|world| {
                    log.push((unit, on, world.upgrade(upgrade).unwrap().fields.line_of_sight));
                    assert!(world.scenario().manager(manager).unwrap().lists.list(Pending).is_empty());
                    if log.len() == 1 {
                        world.units_mut().get_mut(f.soldier_id).unwrap().rts.next = Some(f.cargo_id);
                    }
                    if on {
                        world.player_by_handle_mut(player).unwrap().objects.upgrades[0] = Some(replacement);
                    }
                });
            });
        }
        assert_eq!(log, [(soldier, false, 3.), (soldier, false, 3.), (soldier, true, 12.), (cargo, true, 12.)]);
        assert_eq!(record.unit_type, None);
        assert_eq!(record.fields.unwrap().line_of_sight, 24.);
        arena.update(|world| {
            let list = world.scenario().manager(manager).unwrap().lists.list(Pending);
            assert_eq!(list.len(), 1);
            assert_eq!(world.scenario().element(list[0]).unwrap().as_effect().unwrap().fields.attribute_unit_type, 0);
            world.player_by_handle_mut(player).unwrap().objects.upgrades.clear();
            world.remove_upgrade(upgrade);
            world.remove_upgrade(replacement);
            world.scenario_mut().remove_manager(manager);
        });
    }

    #[test]
    fn ordinary_change_queues_and_captures_the_same_live_upgrade_in_one_borrow() {
        let owner = crate::scenario::world_views::TestOwner::new();
        let (player, manager) = owner.update(|world| {
            let id = crate::ids::ClassId::new(0);
            let mut class = crate::world::UnitClass::new();
            class.fields.unit_type = ClassId::new(21);
            world.unit_classes_mut().insert(id, class);
            let upgrade = world.register_upgrade(crate::world::UnitClassUpgrade::new(Some(id)));
            let mut p = Box::new(crate::world::Player::new());
            p.objects.upgrades.push(Some(upgrade));
            let player = world.name_player(&mut p);
            world.set_player(crate::ids::PlayerId::new(1).unwrap(), p);
            (player, world.scenario_mut().new_manager())
        });
        let mut record = ClassRecord::default();
        owner.update(|world| {
            let action = Phase::Start.advance(
                world,
                Some((player, PlayerId::new(1).unwrap())),
                Some(manager),
                Some(ClassId::new(0)),
                change(ClassAttribute::Power, false, 17),
                Some(&mut record),
            );
            assert!(action.is_none());
        });
        assert_eq!(
            (record.id, record.unit_type, record.fields.unwrap().power),
            (PlayerId::new(1), Some(ClassId::new(21)), 17)
        );
        owner.update(|world| {
            let list = world.scenario().manager(manager).unwrap().lists.list(Pending);
            assert_eq!(list.len(), 1);
            let e = &world.scenario().element(list[0]).unwrap().as_effect().unwrap().fields;
            assert_eq!((e.attribute_unit_type, e.attribute_amount), (21, 17));
            world.scenario_mut().remove_manager(manager);
        });
    }

    #[test]
    fn animal_activity_updates_only_listed_herds() {
        let mut u = Upgrade::default();
        apply_change(&mut u, None, None, change(ClassAttribute::AnimalAiActive, false, 1));
        assert!(u.is_initialized);
        let mut world = crate::World::default();
        let (_, first) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
        let (_, second) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
        let herds = [second, first];
        set_herd_activity(&mut world, &herds, u.is_initialized);
        assert!(world.areas().herd_fields(second).unwrap().is_active);
        set_herd_activity(&mut world, &herds[..1], false);
        assert!(world.areas().herd_fields(first).unwrap().is_active);
        assert!(!world.areas().herd_fields(second).unwrap().is_active);
    }

    #[test]
    fn pending_snapshot_and_capture_keep_resolved_type_and_signed_amount() {
        let mut store = crate::scenario::store::ScenarioStore::new();
        let manager = store.new_manager();
        let change = AttributeChange { mode: 2, ..change(ClassAttribute::Attack, true, -15) };
        queue_change(&mut store, manager, PlayerId::new(3), ClassId::new(0x2e7), change);
        let pending = store.manager(manager).unwrap().lists.list(Pending);
        assert_eq!(pending.len(), 1);
        let e = &store.element(pending[0]).unwrap().as_effect().unwrap().fields;
        assert_eq!((e.attribute_unit, e.kind, e.object_action), (u32::MAX, 1, 8));
        assert_eq!((e.attribute_unit_type, e.attribute_player, e.object), (0x2e7, 3, 0));
        assert_eq!((e.attribute, e.uses_percent, e.attribute_amount as i32, e.attribute_mode), (27, true, -15, 2));
        assert_eq!(capture_args(change, PlayerId::new(3), Some(ClassId::new(0x2e7))), [27, 1, 3, 0x2e7, -15, 2, 0]);
        assert_eq!(capture_args(change, None, None), [27, 1, -1, -1, -15, 2, 0]);
        // a change for no player is saved as player -1, not as Gaia's
        queue_change(&mut store, manager, None, ClassId::new(7), change);
        let pending = store.manager(manager).unwrap().lists.list(Pending);
        assert_eq!(store.element(pending[1]).unwrap().as_effect().unwrap().fields.attribute_player, -1);
        store.manager_mut(manager).unwrap().fields.b234 = true;
        queue_change(&mut store, manager, PlayerId::new(3), ClassId::new(7), change);
        assert_eq!(store.manager(manager).unwrap().lists.list(Pending).len(), 2);
        store.remove_manager(manager);
    }
}
