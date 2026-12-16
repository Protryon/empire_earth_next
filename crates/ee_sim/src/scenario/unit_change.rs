//! Apply a fixed, random or percentage change to a unit attribute.
//! Reads, draws and writes are ordered so later changes see earlier results.

use crate::scenario::aivar::lrintf;
use crate::scenario::class_attribute::unit_amount;
use crate::scenario::effect_types::AttributeChange;
use crate::scenario::ftol;

use crate::scenario::world_views::UnitEdit;
/// Keep the runtime ID and arena handle together when resolving a change.
/// A missing handle and an unregistered handle have different wire values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitIdentity {
    pub(super) handle: u64,
    pub(super) id: i32,
}

impl UnitIdentity {
    pub(super) const MISSING: Self = Self { handle: 0, id: -1 };
    pub(super) fn read(world: &crate::World, handle: u64) -> Self {
        if handle == 0 {
            return Self::MISSING;
        }
        let id = world.units().get_by_handle(handle).map_or(0, |unit| unit.rts.mUnitID as i32);
        Self { handle, id }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct ChangeState {
    pub complex: bool,
    pub complex_handle: u64,
    pub owner: u64,
    pub population: i64,
    pub hp: i32,
    pub max_hp: i32,
    pub resource: bool,
    pub carry: i32,
    pub amount: i32,
    pub gathering: bool,
    pub resource_type: u32,
    pub max_flight: i32,
    pub flight: i32,
    pub capacity: i32,
    pub garrison: i32,
    pub max_ammo: u32,
    pub ammo: u32,
    pub class_scale: f32,
    pub scale: f32,
    pub reload: (i32, i32),
    pub power: (i32, i32),
    pub rotting: (i32, i32),
    pub variables: [i32; 3],
}

/// Only work that may re-enter simulation escapes the borrowed edit phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FollowUp {
    HitPoints(i32),
    Kill,
    Depleted { owner: u64 },
    RandomResource,
    Garrison { change: GarrisonChange, capacity: i32 },
    Pause(bool),
    Built { complex: u64, built: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GarrisonChange {
    pub complex: u64,
    pub delta: i32,
    pub population: i64,
}

pub(super) trait ChangeHost {
    fn apply(&mut self, change: AttributeChange) -> Option<FollowUp>;
    fn random(&mut self, low: i32, high: i32) -> i32;
    fn set_resource_type(&mut self, kind: u32);
    fn hit_points(&mut self, hp: i32);
    fn kill(&mut self);
    fn resource_taken(&mut self, owner: u64);
    fn kill_resource(&mut self);
    fn add_garrison(&mut self, garrison: GarrisonChange);
    fn full_garrison(&self, capacity: i32) -> Option<u64>;
    fn queue_load(&mut self, complex: u64);
    fn wait_for_cost(&mut self);
    fn action_changed(&mut self);
    fn pause(&mut self, paused: bool);
    fn built(&mut self, complex: u64, built: bool);
}

pub(crate) const ACTION_WAIT_FOR_GARRISON_COST: i64 = 12008;
const MODE_INCREASE: i32 = 0;
const MODE_DECREASE: i32 = 1;

/// The amount `EEChangeUnit` starts from: a draw in `[minimum, maximum]` when `maximum` is set, else `minimum`;
/// `random` draws again, from `[0, minimum]`, or (a percent) from a range that skips `minimum..=maximum`.
fn amount<H: ChangeHost>(h: &mut H, percent: bool, minimum: i32, maximum: u32, random_amount: bool) -> i32 {
    let mut a = if maximum != 0 { h.random(minimum, maximum as i32) } else { minimum };
    if random_amount {
        if !percent {
            a = h.random(0, minimum);
        } else {
            let rest = (if maximum > 100 { 0 } else { 100_u32.wrapping_sub(maximum) }) as i32;
            a = h.random(0, minimum.wrapping_add(rest));
            if a >= minimum {
                // `theAmount += 1 + (inMaximum - inMinimum)` in unsigned long
                let step = 1_u32.wrapping_add(maximum.wrapping_sub(minimum as u32));
                a = (a as u32).wrapping_add(step) as i32;
            }
        }
    }
    a
}

/// Resolve all initial random draws before borrowing the target. The
/// resulting direct edits are visible to any subsequent callback.
pub(super) fn change_unit<H: ChangeHost>(h: &mut H, mut change: AttributeChange, maximum: u32, random_amount: bool) {
    change.amount = amount(h, change.percent, change.amount, maximum, random_amount);
    let Some(next) = h.apply(change) else { return };
    match next {
        FollowUp::HitPoints(hp) => h.hit_points(hp),
        FollowUp::Kill => h.kill(),
        FollowUp::Depleted { owner } => {
            h.resource_taken(owner);
            h.kill_resource();
        }
        FollowUp::RandomResource => {
            let kind = h.random(2, 6);
            h.set_resource_type(kind as u32);
        }
        FollowUp::Garrison { change, capacity } => {
            h.add_garrison(change);
            // Adding a garrison can replace the complex unit. Re-read its
            // count and handle together before queuing the load goal.
            if let Some(complex) = h.full_garrison(capacity) {
                h.queue_load(complex);
                h.wait_for_cost();
                h.action_changed();
            }
        }
        FollowUp::Pause(paused) => h.pause(paused),
        FollowUp::Built { complex, built } => h.built(complex, built),
    }
}

pub(super) fn apply_in(world: &mut crate::World, handle: u64, change: AttributeChange) -> Option<FollowUp> {
    let unit = super::world_views::change_state(world, handle)?;
    adjust(unit, change, |edit| {
        edit.apply(world, handle);
    })
}

fn adjust(unit: ChangeState, change: AttributeChange, mut write: impl FnMut(UnitEdit)) -> Option<FollowUp> {
    let AttributeChange { attribute, percent, amount: mut a, mode } = change;
    let complex = unit.complex;
    type Counter = ((i32, i32), fn(i32) -> UnitEdit);
    let mut counter: Option<Counter> = None;
    match attribute {
        0 => {
            let hp = unit.hp;
            if hp > 0 {
                let max = unit.max_hp;
                a = unit_amount(percent, mode, a, max as f32, hp, false);
                if a > 0 {
                    return Some(FollowUp::HitPoints(a));
                }
                if unit.resource {
                    write(UnitEdit::ResourceAmount(0));
                    return Some(FollowUp::Depleted { owner: unit.owner });
                }
                return Some(FollowUp::Kill);
            }
        }
        1..=6 => {
            let carry = unit.carry;
            let current = unit.amount;
            a = unit_amount(percent, mode, a, carry as f32, current, true);
            if attribute == 1 {
                // any resource: a random type unless the unit is gathering, which keeps the type it gathers
                write(UnitEdit::ResourceAmount(a));
                return (!complex || !unit.gathering).then_some(FollowUp::RandomResource);
            }
            let state: u32 = match attribute {
                2 => 4,
                3 => 5,
                4 => 3,
                5 => 2,
                _ => 6,
            };
            if complex && unit.gathering && unit.resource_type != state {
                return None;
            }
            write(UnitEdit::ResourceAmount(a));
            write(UnitEdit::ResourceType(state));
        }
        7 if complex => {
            let time = if percent {
                let stats = unit.max_flight;
                lrintf(stats as f32 * a as f32 * 0.01f32)
            } else {
                ftol(a as f32 / 0.001f32 + 0.5f32)
            };
            let current = unit.flight;
            write(UnitEdit::FlightTime(unit_amount(false, mode, time, 0.0, current, true)));
        }
        9 if complex => {
            let capacity = unit.capacity;
            if capacity > 0 {
                let count = unit.garrison;
                a = unit_amount(percent, mode, a, capacity as f32, count, true);
                let mut delta = a.wrapping_sub(count);
                if capacity < count.wrapping_add(delta) {
                    delta = capacity.wrapping_sub(count);
                }
                return Some(FollowUp::Garrison {
                    change: GarrisonChange { complex: unit.complex_handle, delta, population: unit.population },
                    capacity,
                });
            }
        }
        10 if complex => {
            // the class's ammunition as `(float)(unsigned long)`, the unit's as `(long)`
            let class = unit.max_ammo;
            let current = unit.ammo;
            a = unit_amount(percent, mode, a, class as f32, current as i32, true);
            if current != a as u32 {
                write(UnitEdit::Ammunition(a as u32));
            }
        }
        11 if complex => return Some(FollowUp::Pause(a != 0)),
        12 if complex => {
            counter = Some((unit.reload, UnitEdit::ReloadTimer));
        }
        13 if complex => {
            let mut scale = if percent { unit.class_scale * a as f32 * 0.01f32 } else { a as f32 };
            if mode == MODE_INCREASE {
                scale += unit.scale;
            } else if mode == MODE_DECREASE {
                scale = unit.scale - scale;
            }
            if scale <= 0.0 {
                scale = 0.001;
            }
            write(UnitEdit::Scale(scale));
        }
        14 if complex => {
            counter = Some((unit.power, UnitEdit::Power));
        }
        15 if complex => {
            counter = Some((unit.rotting, UnitEdit::Rotting));
        }
        16 if complex => return Some(FollowUp::Built { complex: unit.complex_handle, built: a != 0 }),
        17..=19 if complex => {
            let index = (attribute - 17) as usize;
            write(UnitEdit::Variable(index, unit_amount(false, mode, a, 0., unit.variables[index], true)));
        }
        _ => {}
    }
    if let Some(((base, current), edit)) = counter {
        a = unit_amount(percent, mode, a, base as f32, current, true);
        if current != a {
            write(edit(a));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct World {
        state: Option<ChangeState>,
        draws: Vec<i32>,
        log: Vec<String>,
    }
    impl ChangeHost for World {
        fn apply(&mut self, change: AttributeChange) -> Option<FollowUp> {
            adjust(self.state?, change, |edit| self.log.push(format!("{edit:?}")))
        }
        fn random(&mut self, low: i32, high: i32) -> i32 {
            self.log.push(format!("random {low} {high}"));
            self.draws.remove(0)
        }
        fn set_resource_type(&mut self, kind: u32) {
            let edit = UnitEdit::ResourceType(kind);
            self.log.push(format!("{edit:?}"))
        }
        fn hit_points(&mut self, hp: i32) {
            self.log.push(format!("hp {hp}"))
        }
        fn kill(&mut self) {
            self.log.push("kill".into())
        }
        fn resource_taken(&mut self, _: u64) {
            self.log.push("taken".into())
        }
        fn kill_resource(&mut self) {
            self.log.push("kill_resource".into())
        }
        fn add_garrison(&mut self, change: GarrisonChange) {
            let delta = change.delta;
            self.log.push(format!("garrison {delta}"));
            self.state.as_mut().unwrap().garrison += delta
        }
        fn full_garrison(&self, capacity: i32) -> Option<u64> {
            let unit = self.state?;
            (unit.garrison == capacity).then_some(unit.complex_handle)
        }
        fn queue_load(&mut self, _: u64) {
            self.log.push("queue".into())
        }
        fn wait_for_cost(&mut self) {
            self.log.push("wait".into())
        }
        fn action_changed(&mut self) {
            self.log.push("changed".into())
        }
        fn pause(&mut self, paused: bool) {
            self.log.push(format!("pause {paused}"))
        }
        fn built(&mut self, _: u64, built: bool) {
            self.log.push(format!("built {built}"))
        }
    }
    fn unit(state: ChangeState) -> World {
        World { state: Some(state), ..Default::default() }
    }
    fn complex() -> ChangeState {
        ChangeState { complex: true, ..Default::default() }
    }
    #[test]
    fn borrowed_changes_write_the_part_before_random_work_and_resolve_the_new_complex() {
        use crate::scenario::world_views::TestOwner;
        let owner = TestOwner::new();
        let (part, handle, original) = owner.update(|world| {
            let mut complex = Box::new(crate::world::Unit::new(true));
            complex.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let (original, _) = world.units_mut().insert(complex, false);
            let mut unit = Box::new(crate::world::Unit::new(false));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
            unit.unit.mComplexUnit = Some(original);
            let (part, handle) = world.units_mut().insert(unit, false);
            let change = AttributeChange { attribute: 1, percent: false, amount: 8, mode: 2 };
            assert_eq!(apply_in(world, handle, change), Some(FollowUp::RandomResource));
            (part, handle, original)
        });
        let replacement = owner.update(|world| {
            assert_eq!(world.units().get(part).unwrap().unit.mResourceAmount, 8);
            let mut complex = Box::new(crate::world::Unit::new(true));
            complex.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let (replacement, _) = world.units_mut().insert(complex, false);
            world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(replacement);
            replacement
        });
        owner.update(|world| {
            let before = world.units().get(original).unwrap().physical_model.scale;
            let scale = AttributeChange { attribute: 13, percent: false, amount: 3, mode: 2 };
            assert_eq!(apply_in(world, handle, scale), None);
            assert_eq!(world.units().get(original).unwrap().physical_model.scale, before);
            assert_eq!(world.units().get(replacement).unwrap().physical_model.scale, 3.);
            let built = AttributeChange { attribute: 16, ..scale };
            assert_eq!(
                apply_in(world, handle, built),
                Some(FollowUp::Built { complex: world.units().handle_of(replacement).unwrap(), built: true })
            );
        });
    }

    #[test]
    fn the_draws_come_first_and_skip_the_percent_range() {
        let mut w = unit(ChangeState { hp: 50, max_hp: 100, ..complex() });
        w.draws = vec![30, 40];
        change_unit(&mut w, AttributeChange { attribute: 0, percent: true, amount: 20, mode: 2 }, 60, true);
        // [20, 60], then [0, 20 + 40]: 40 >= 20 skips past 60 (40 + 41), 81 % of 100
        assert_eq!(w.log, ["random 20 60", "random 0 60", "hp 81"]);
        let mut w = unit(complex());
        w.state = None;
        w.draws = vec![3];
        change_unit(&mut w, AttributeChange { attribute: 0, percent: false, amount: 5, mode: 0 }, 0, true);
        assert_eq!(w.log, ["random 0 5"]);
    }

    #[test]
    fn hit_points_kill_below_one() {
        let mut w = unit(ChangeState { hp: 10, resource: true, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 0, percent: false, amount: 20, mode: 1 }, 0, false);
        assert_eq!(w.log, ["ResourceAmount(0)", "taken", "kill_resource"]);
        let mut w = unit(ChangeState { hp: 10, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 0, percent: false, amount: 20, mode: 1 }, 0, false);
        assert_eq!(w.log, ["kill"]);
        let mut w = unit(ChangeState { hp: 0, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 0, percent: false, amount: 20, mode: 0 }, 0, false);
        assert!(w.log.is_empty());
    }

    #[test]
    fn resources_keep_a_gathered_type() {
        let mut w = unit(ChangeState { amount: 10, ..complex() });
        w.draws = vec![4];
        change_unit(&mut w, AttributeChange { attribute: 1, percent: false, amount: 5, mode: 0 }, 0, false);
        assert_eq!(w.log, ["ResourceAmount(15)", "random 2 6", "ResourceType(4)"]);
        let mut w = unit(ChangeState { gathering: true, resource_type: 3, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 2, percent: false, amount: 5, mode: 2 }, 0, false);
        assert!(w.log.is_empty());
        let mut w = unit(ChangeState { gathering: true, resource_type: 4, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 2, percent: false, amount: 5, mode: 2 }, 0, false);
        assert_eq!(w.log, ["ResourceAmount(5)", "ResourceType(4)"]);
    }

    #[test]
    fn flight_time_garrison_and_ammunition() {
        let mut w = unit(ChangeState { flight: 1000, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 7, percent: false, amount: 3, mode: 0 }, 0, false);
        assert_eq!(w.log, ["FlightTime(4000)"]);
        let mut w = unit(ChangeState { capacity: 5, garrison: 2, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 9, percent: false, amount: 10, mode: 0 }, 0, false);
        assert_eq!(w.log, ["garrison 3", "queue", "wait", "changed"]);
        let mut w = unit(ChangeState { ammo: 4, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 10, percent: false, amount: 4, mode: 2 }, 0, false);
        assert!(w.log.is_empty());
    }

    #[test]
    fn scale_counters_and_variables() {
        let mut w = unit(ChangeState { scale: 1., ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 13, percent: false, amount: 3, mode: 1 }, 0, false);
        assert_eq!(w.log, ["Scale(0.001)"]);
        let mut w = unit(ChangeState { power: (200, 50), ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 14, percent: true, amount: 10, mode: 0 }, 0, false);
        assert_eq!(w.log, ["Power(70)"]);
        let mut w = unit(ChangeState { variables: [0, 0, 7], ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 19, percent: false, amount: 9, mode: 1 }, 0, false);
        assert_eq!(w.log, ["Variable(2, 0)"]);
        let mut w = unit(complex());
        w.state = Some(ChangeState::default());
        change_unit(&mut w, AttributeChange { attribute: 16, percent: false, amount: 1, mode: 2 }, 0, false);
        assert!(w.log.is_empty());
    }
}
