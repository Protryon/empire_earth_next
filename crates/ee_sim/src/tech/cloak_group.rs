//! Capitol cloaking propagates through a chain of overlapping squares.
use super::calamity_class::ClassSnapshot;
use crate::{
    ids::AreaEffectHandle,
    units::{
        commands::{EE_ACTION_CALAMITY_PRE_CAST, EE_UNIT_TYPE_CAPITOL},
        goal_calls,
        goals::{self, QueueEntry},
        kinds::EE_OBJECT_COMPLEX_UNIT,
        rust_goal::{EeUnitsGoalHost, GoalHost, OpHost, GOAL_CAST_CALAMITY},
        step::UnitStep,
    },
    world::{effects::EffectRequest, game_hooks::GameWorld, UnitView},
    World,
};

const CLOAK_TECHNOLOGY: i32 = 0x43d;

pub(super) struct Capitol {
    caster: u64,
    area: AreaEffectHandle,
    candidates: Vec<u64>,
    #[cfg(not(test))]
    search: crate::units::uu_ffi::PlayerUnits,
}

impl Capitol {
    pub(super) fn collect(world: &World, caster: u64, player: u32, area: AreaEffectHandle) -> Self {
        #[cfg(not(test))]
        {
            let mut candidates = Vec::new();
            let search =
                crate::units::uu_ffi::PlayerUnits::collect(world, EE_UNIT_TYPE_CAPITOL, player as i32, &mut candidates);
            Self { caster, area, candidates, search }
        }
        #[cfg(test)]
        {
            let candidates = crate::ids::PlayerId::from_index(player as usize)
                .and_then(|id| crate::world::PlayerView::from_world(world, id))
                .into_iter()
                .flat_map(|p| p.units_in(world))
                .filter(|u| u.class_in(world).is_some_and(|c| c.unit_type() == EE_UNIT_TYPE_CAPITOL as u64))
                .map(|u| u.handle())
                .collect();
            Self { caster, area, candidates }
        }
    }

    pub(super) fn apply(self, owner: &dyn GameWorld, class: &ClassSnapshot, visual: EffectRequest<'static>) {
        // Keep the utility capture before the area lookup and the first order.
        let Self {
            caster,
            area,
            candidates,
            #[cfg(not(test))]
            search,
        } = self;
        #[cfg(not(test))]
        search.record();
        let mut members = None;
        while let Some((member, tile)) = owner.update(|world| {
            let remaining = members.get_or_insert_with(|| {
                let range = world.shared.areas.radius_in(world, area) * 2.0;
                group(world, caster, &candidates, range).into_iter().skip(1)
            });
            // A previous order can change a member, especially on a duplicate visit.
            for member in remaining.by_ref() {
                let Some(id) = world.units().id_of_handle(member) else { continue };
                if let Some(tile) = prepare(UnitStep::retained(world, id), class.cost) {
                    return Some((member, tile));
                }
            }
            // Emit on the original caster only after the final order has returned.
            world.emit_effect(visual);
            None
        }) {
            let goal = goal_calls::calamity_in(owner, true, (member, 0), tile, CLOAK_TECHNOLOGY);
            goals::unit_set_goal_in(owner, member, QueueEntry { index: 0, goal }, false);
            let table = EeUnitsGoalHost::default();
            OpHost::with_owner(&table, owner).start_action(member, EE_ACTION_CALAMITY_PRE_CAST.into());
        }
    }
}

fn group(world: &World, caster: u64, candidates: &[u64], range: f32) -> Vec<u64> {
    let mut members = vec![caster];
    loop {
        let before = members.len();
        for &candidate in candidates {
            if members.contains(&candidate) {
                continue;
            }
            let Some(unit) = UnitView::from_world_handle(world, candidate).filter(UnitView::is_complex) else {
                continue;
            };
            let [x, y, _] = unit.location_in(world);
            // The original takes the size once per candidate and appends once
            // for every matching member, including duplicates on later passes.
            for index in 0..members.len() {
                let Some(other) = UnitView::from_world_handle(world, members[index]) else { continue };
                let [mx, my, _] = other.location_in(world);
                if (x - mx).abs() <= range && (y - my).abs() <= range {
                    members.push(candidate);
                }
            }
        }
        if before == members.len() {
            return members;
        }
    }
}

fn prepare(step: UnitStep<'_>, cost: i32) -> Option<[i32; 2]> {
    let key = step.key?;
    let unit = step.world.units().get(key)?;
    if unit.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT
        || unit.unit.mHitPoints <= 0
        || unit
            .complex
            .mGoalState
            .and_then(|id| step.world.goals().get(id))
            .is_some_and(|g| g.kind == GOAL_CAST_CALAMITY)
    {
        return None;
    }
    let unit = step.world.units_mut().get_mut(key)?;
    unit.complex.mPower = unit.complex.mPower.max(cost);
    Some([unit.rts.mTileX, unit.rts.mTileY])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn capitol(world: &mut World, [x, y]: [i32; 2]) -> u64 {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mHitPoints = 1;
        unit.rts.mTileX = x;
        unit.rts.mTileY = y;
        unit.physical_model.location.m[0][3] = x as f32;
        unit.physical_model.location.m[1][3] = y as f32;
        world.units_mut().insert(unit, false).1
    }

    #[test]
    fn revisits_earlier_candidates_and_appends_once_per_neighbor() {
        let mut world = World::new();
        let caster = capitol(&mut world, [0, 0]);
        let early = capitol(&mut world, [2, 2]);
        let bridge = capitol(&mut world, [1, 1]);
        let neighbor = capitol(&mut world, [2, 1]);
        let outlier = capitol(&mut world, [4, 4]);
        assert_eq!(
            group(&world, caster, &[early, caster, bridge, neighbor, outlier], 1.0),
            [caster, bridge, neighbor, early, early]
        );
    }

    #[test]
    fn only_living_idle_or_noncast_units_receive_a_power_floor() {
        let mut world = World::new();
        let unit = capitol(&mut world, [7, 8]);
        let id = world.units().id_of_handle(unit).unwrap();
        let cast = world.goals_mut().alloc(GOAL_CAST_CALAMITY, false, 0);
        world.units_mut().get_mut(id).unwrap().complex.mPower = 1;
        world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
        assert_eq!(prepare(UnitStep::retained(&mut world, id), 9), None);
        world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 1;
        world.units_mut().get_mut(id).unwrap().complex.mGoalState = Some(cast);
        assert_eq!(prepare(UnitStep::retained(&mut world, id), 9), None);
        assert_eq!(world.units().get(id).unwrap().complex.mPower, 1);
        world.units_mut().get_mut(id).unwrap().complex.mGoalState = None;
        assert_eq!(prepare(UnitStep::retained(&mut world, id), 9), Some([7, 8]));
        assert_eq!(prepare(UnitStep::retained(&mut world, id), 5), Some([7, 8]));
        assert_eq!(world.units().get(id).unwrap().complex.mPower, 9);
    }
}
