//! Collision scheduling and ordered physics updates. The player sweep runs
//! before unit steps. The count freezes at the first step and each slot is
//! resolved in reverse order after the preceding step returns.

use crate::World;

/// `lrintf` as the x86-64 build computes it: round half to even, the conversion's "indefinite" value for NaN or out
/// of range.
fn lrintf(value: f32) -> i32 {
    let rounded = value.round_ties_even();
    if (-2_147_483_648.0..2_147_483_648.0).contains(&rounded) {
        rounded as i32
    } else {
        i32::MIN
    }
}

/// `UMCeilUnsigned((float)count / unit)`, at least 1: the collision period. The Windows build's 32-bit unsigned longs.
pub fn collision_period(count: u32, unit: u32) -> u32 {
    let value = count as f32 / unit as f32;
    let mut period = lrintf(value) as u32;
    if (period as f32) < value {
        period = period.wrapping_add(1);
    }
    if period == 0 {
        1
    } else {
        period
    }
}

/// Start the tick and capture the count used for collision scheduling before player updates.
pub(super) fn begin_unit_tick(world: &mut World, detection_unit: u32) {
    world.note_tick();
    world.collision_period = collision_period(world.update_order.len() as u32, detection_unit);
}

pub(super) enum UnitTurn {
    Ai,
    Class(Option<super::uck_kinds::ClassUpdate>),
}

#[cfg(not(test))]
impl UnitTurn {
    pub(super) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
        let update = match self {
            Self::Ai => super::ai::game::prepare_update(owner, unit),
            Self::Class(update) => update,
        };
        if let Some(update) = update {
            super::uck_kinds::game::run_update(owner, update);
        }
    }
}

#[test]
fn disabled_units_skip_ai_but_still_receive_their_class_update() {
    let mut world = World::new();
    let class = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let mut record = Box::new(crate::world::Unit::new(true));
    record.unit.mUnitClass = Some(class);
    let (key, unit) = world.units_mut().insert(record, false);
    let id = 0xf1000001;
    world.unit_ids.register(id, unit as usize);
    world.update_order.reset(&[id]);
    assert!(matches!(step_target(&world, 0).2, UnitTurn::Ai));
    world.units_mut().get_mut(key).unwrap().complex.mIsDisabled = true;
    assert!(matches!(step_target(&world, 0).2, UnitTurn::Class(Some(_))));
}

/// Resolve one slot and its current registration together. Callbacks can replace the
/// registration of a later unit, so only the current step may use this address.
fn step_target(world: &World, index: usize) -> (u32, usize, UnitTurn) {
    let id = world.update_order.ids().get(index).copied().unwrap_or(u32::MAX);
    let address = world.unit_ids.resolve(id, crate::units::ffi::UnitLookup::Live);
    let turn = match world.units().get_by_handle(address as u64) {
        Some(unit) if !unit.complex.mIsDisabled => UnitTurn::Ai,
        Some(unit) => UnitTurn::Class(super::uck_kinds::ClassUpdate::for_unit(world, unit)),
        None => UnitTurn::Class(None),
    };
    (id, address, turn)
}

/// Run the player and unit callbacks without retaining a borrow across either.
pub(super) fn run_ordered_units<T>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    players: impl IntoIterator<Item = T>,
    mut update_player: impl FnMut(T),
    mut step: impl FnMut(u32, usize, bool),
) {
    for player in players {
        update_player(player);
    }
    // Freeze the count with the first target after the player callbacks.
    // Later steps re-resolve the current contents of each original slot.
    let mut remaining = None;
    loop {
        let target = owner.inspect(|world| {
            let count = remaining.unwrap_or_else(|| world.update_order.len());
            count.checked_sub(1).map(|index| (index, step_target(world, index)))
        });
        let Some((index, (id, address, run_ai))) = target else { break };
        step(id, address, run_ai);
        if index == 0 {
            break;
        }
        remaining = Some(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduled_units_resolve_after_player_updates_and_each_step() {
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(World::new()));
        let (a, b, replacement) = (1usize, 2usize, 3usize);
        let first = 0xf1000001;
        let second = 0xf1000002;
        {
            let mut world = owner.0.lock().unwrap();
            world.unit_ids.register(first, a);
            world.unit_ids.register(second, b);
            world.update_order.reset(&[first]);
            begin_unit_tick(&mut world, 1);
        }
        let mut seen = Vec::new();
        let next_player = std::cell::Cell::new(10);
        let mut players_seen = Vec::new();
        run_ordered_units(
            &owner,
            (0..2).map(|_| next_player.get()),
            |player| {
                players_seen.push(player);
                next_player.set(11);
                owner.0.try_lock().unwrap().update_order.reset(&[first, second]);
            },
            |id, address, _| {
                seen.push((id, address));
                if id == second {
                    owner.0.try_lock().unwrap().unit_ids.register(first, replacement);
                }
            },
        );
        let mut world = owner.0.into_inner().unwrap();
        assert_eq!(world.collision_period, 1);
        begin_unit_tick(&mut world, 1);
        assert_eq!(world.collision_period, 2);
        assert_eq!(players_seen, [10, 11]);
        assert_eq!(seen, [(second, b), (first, replacement)]);
    }

    #[test]
    fn the_period_is_the_ceiling_at_least_one() {
        assert_eq!(collision_period(0, 2000), 1);
        assert_eq!(collision_period(1, 2000), 1);
        assert_eq!(collision_period(2000, 2000), 1);
        assert_eq!(collision_period(2001, 2000), 2);
        assert_eq!(collision_period(3000, 2000), 2);
        assert_eq!(collision_period(5000, 2000), 3);
        assert_eq!(collision_period(10, 4), 3);
        // a unit of 0 (the toggle's off): an infinite quotient, the conversion's indefinite value, then 0 + 1
        assert_eq!(collision_period(10, 0), 0x8000_0001);
    }

    #[test]
    fn players_then_the_units_last_first() {
        let mut w = World::new();
        w.update_order.reset(&[11, 12, 13]);
        begin_unit_tick(&mut w, 2000);
        assert_eq!(w.tick_count(), 1);
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(w));
        let log = std::cell::RefCell::new(Vec::new());
        run_ordered_units(
            &owner,
            0..2,
            |index| log.borrow_mut().push(format!("player {index}")),
            |id, _, _| log.borrow_mut().push(format!("step {id}")),
        );
        assert_eq!(log.into_inner(), ["player 0", "player 1", "step 13", "step 12", "step 11"]);
    }
}
