//! Capitol cloaking propagates through a chain of overlapping squares.
use crate::ids::UnitHandle;
use crate::{
    ids::AreaEffectHandle,
    units::{
        commands::{EE_ACTION_CALAMITY_PRE_CAST, EE_UNIT_TYPE_CAPITOL},
        goals::{CombatOrder, PendingCombatOrder},
        kinds::EE_OBJECT_COMPLEX_UNIT,
        rust_goal::{EeUnitsGoalHost, GoalHost, OpHost, GOAL_CAST_CALAMITY},
        step::UnitStep,
    },
    world::{effects::EffectRequest, game_hooks::GameWorld, UnitView},
    World,
};

const CLOAK_TECHNOLOGY: i32 = ee_data::known::tech::CLOAKING_EFFECT;

/// Collect the original roster once. A utility observer can change the
/// area before the overlap scan, and each queued cast can change later
/// members (including a second visit to the same capitol).
pub(super) enum Propagation {
    Start,
    #[cfg(not(test))]
    Observed(Vec<u64>),
    Members(std::iter::Skip<std::vec::IntoIter<u64>>),
}

pub(super) enum Event {
    #[cfg(not(test))]
    Search(crate::units::uu_ffi::PlayerUnits),
    Order(u64, PendingCombatOrder),
}

impl Event {
    pub(super) fn deliver(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        match self {
            #[cfg(not(test))]
            Self::Search(search) => {
                search.record(sim_world);
            }
            Self::Order(member, order) => {
                order.finish(owner, sim_world);
                let table = EeUnitsGoalHost::default();
                OpHost::with_owner(&table, owner).start_action(
                    crate::ids::UnitHandle::from_u64(member).expect("a group's member"),
                    EE_ACTION_CALAMITY_PRE_CAST.into(),
                    sim_world,
                );
            }
        }
    }
}

impl Propagation {
    pub(super) fn advance(
        &mut self,
        step: UnitStep<'_>,
        area: AreaEffectHandle,
        cost: i32,
        visual: EffectRequest<'static>,
    ) -> Option<Event> {
        let world = step.world;
        let caster = step.handle;
        let candidates = match self {
            Self::Start => {
                let unit = world.units_mut().get_mut(step.key?)?;
                unit.complex.mCloaked = 1;
                let player = unit.rts.mPlayer;
                let class = unit.unit.mUnitClass;
                let capitol = class
                    .and_then(|id| world.class(id))
                    .is_some_and(|c| c.fields.mUnitType == crate::unit_ids::EEUnitTypeID::kUnitTypeCapitol as u32);
                let Some(player) = player.filter(|_| capitol).and_then(|id| world.player(id)).map(|p| p.raw_id())
                else {
                    world.emit_effect(visual);
                    return None;
                };
                #[cfg(not(test))]
                {
                    let mut candidates = Vec::new();
                    let search = crate::units::uu_ffi::PlayerUnits::collect(
                        world,
                        EE_UNIT_TYPE_CAPITOL,
                        player as i32,
                        &mut candidates,
                    );
                    if step.capture {
                        *self = Self::Observed(candidates);
                        return Some(Event::Search(search));
                    }
                    candidates
                }
                #[cfg(test)]
                {
                    crate::ids::PlayerId::from_index(player as usize)
                        .and_then(|id| crate::world::PlayerView::from_world(world, id))
                        .into_iter()
                        .flat_map(|p| p.units_in(world))
                        .filter(|u| u.class_in(world).is_some_and(|c| c.unit_type() == EE_UNIT_TYPE_CAPITOL as u64))
                        .map(|u| u.handle())
                        .collect::<Vec<_>>()
                }
            }
            #[cfg(not(test))]
            Self::Observed(candidates) => std::mem::take(candidates),
            Self::Members(members) => return next_order(world, members, cost, visual),
        };
        let range = world.area_effects.radius_in(world, area) * 2.;
        let mut members = group(world, crate::ids::UnitHandle::opt_u64(caster), &candidates, range).into_iter().skip(1);
        let event = next_order(world, &mut members, cost, visual);
        *self = Self::Members(members);
        event
    }
}

fn next_order(
    world: &mut World,
    members: &mut impl Iterator<Item = u64>,
    cost: i32,
    visual: EffectRequest<'static>,
) -> Option<Event> {
    for member in members {
        let Some(id) = world.units().id_of_handle(member) else { continue };
        if let Some(tile) = prepare(UnitStep::retained(world, id), cost) {
            let order = CombatOrder::Cast { target: None, tile, technology: CLOAK_TECHNOLOGY };
            return Some(Event::Order(member, order.begin(world, UnitHandle::from_u64(member))));
        }
    }
    world.emit_effect(visual);
    None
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

    #[test]
    fn propagation_rechecks_duplicate_and_dead_members_before_publishing_the_visual() {
        use crate::world::{effects::EffectPlace, game_hooks::TestOwner, outputs::Output, GoalKind};
        let mut world = World::new();
        world.goals_mut().enable_fixture_orders();
        let caster = capitol(&mut world, [0, 0]);
        let member = capitol(&mut world, [4, 7]);
        let second = capitol(&mut world, [5, 7]);
        for handle in [member, second] {
            let id = world.units().id_of_handle(handle).unwrap();
            crate::units::goals::grow_unit_goal_queues(world.units_mut().get_mut(id).unwrap(), 1);
        }
        let visual = EffectRequest {
            graphic_effect: 39,
            place: EffectPlace::Unit {
                unit: crate::ids::UnitHandle::from_u64(caster),
                keeps_unit: false,
                tag_point: 0,
                goal_index: 0,
            },
        };
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        let mut members = [member, member, second].into_iter();
        let Event::Order(issued, order) = owner.update(|world| next_order(world, &mut members, 9, visual)).unwrap();
        assert_eq!(issued, member);
        let goal = owner.update(|sim_world| order.finish(owner, sim_world));
        owner.update(|world| {
            assert!(!world.has_outputs());
            let u = world.units().get_by_handle(member).unwrap();
            assert_eq!(u.complex.mPower, 9);
            assert_eq!(u.complex.mGoalState.unwrap(), goal);
            assert!(matches!(world.goals().kind_state(goal), Some(GoalKind::Calamity(_))));
            let id = world.units().id_of_handle(second).unwrap();
            world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
            assert!(next_order(world, &mut members, 15, visual).is_none());
            assert_eq!(world.units().get_by_handle(member).unwrap().complex.mPower, 9);
            assert_eq!(world.take_outputs().unwrap(), [Output::Effect { request: visual, reserved: None }]);
        });
    }
}
