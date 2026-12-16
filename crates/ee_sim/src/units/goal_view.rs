//! Ordered goal effects. Resolve records together and release them before
//! actions which can change the building, its class, or its player.
#![cfg(not(test))]

use super::{audio::Cue, cu_records::RecordQuery, rec, step::UnitStep};
use crate::world::game_hooks::GameWorld;

pub(super) use super::goal_split::RESOURCE_ANY;
const UNIT_TYPE_WALL_SPACE: i64 = 0x2fe;
const TECH_WALL_SPACE: i32 = 15013;
const SOUND_WONDER_CLOCK: i64 = 0x3be;

#[derive(Clone, Copy)]
enum GoalSound {
    Spatial(i64),
    Clock,
}

impl RecordQuery for GoalSound {
    type Value = (Cue, u64);
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        let id = match self {
            Self::Spatial(id) => id,
            Self::Clock => SOUND_WONDER_CLOCK,
        };
        let class = world
            .units()
            .get_by_handle(unit)
            .and_then(|u| u.unit.mUnitClass)
            .and_then(|id| world.class(id))
            .map_or(0, |c| c.as_handle());
        (Cue::new(world, world.shared.sounds.handle(id as u32) as u64), class)
    }
}

pub(super) fn play_unit_sound(owner: &dyn GameWorld, unit: u64, id: i64) {
    let (cue, class) = GoalSound::Spatial(id).live_in(owner, unit);
    if cue.handle == 0 {
        return;
    }
    let mut params = [0.; 3];
    let [volume, pan, pitch] = &mut params;
    super::uck_dispatch::game::sound_params(
        owner,
        [class, unit, cue.handle],
        &mut super::uc_rest::SoundOuts { volume, pan, pitch },
    );
    cue.one_shot(owner, params);
}

pub(super) fn complete_building(owner: &dyn GameWorld, (worker, building): (u64, u64), target_type: i32) {
    let player = super::tech_cases::research_building(owner, worker, building);
    owner.update(|world| super::player_rest::media_check(world, player, target_type, true));
    super::cu_body::game::complete_building(owner, building, true, true);
    // A wall callback can change the current player or building. Re-read
    // both after it returns. Otherwise plan the sound in the same pass.
    enum Next {
        SpaceWall,
        Play(Cue),
        Done,
    }
    let mut check_wall = true;
    loop {
        let next = UnitStep::for_owner(owner, building, |step| {
            let world = step.world;
            if check_wall
                && crate::world::UnitView::from_world_handle(world, building)
                    .and_then(|u| u.class_in(world))
                    .is_some_and(|c| c.unit_type() as i64 == UNIT_TYPE_WALL_SPACE)
                && super::tech_cases::technology_available(world, player, TECH_WALL_SPACE)
            {
                return Next::SpaceWall;
            }
            let current = crate::world::WorldView::from_world(world)
                .and_then(|view| view.current_player())
                .map_or(0, |p| p.handle());
            if player == current {
                let cue = super::audio::UnitCue::Creation.resolve(world, building);
                if cue.handle != 0 {
                    return Next::Play(cue);
                }
            }
            world.refresh_group();
            Next::Done
        });
        match next {
            Next::SpaceWall => {
                super::uu_body::space_energy_wall(&mut super::uu_body::game::Game::for_owner(owner), building, false);
                check_wall = false;
            }
            Next::Play(cue) => {
                cue.play(owner, super::audio::Playback::DefaultVolume);
                owner.update(|world| world.refresh_group());
                return;
            }
            Next::Done => return,
        }
    }
}

/// Keep pricing and the owner's optional computer modifier from the same
/// world. Emit the cost trace outside the borrow, before applying the modifier.
#[derive(Clone, Copy)]
struct GoalCost(crate::ids::TechNodeId);

impl RecordQuery for GoalCost {
    type Value = (crate::tech::pricing::PreparedCost, Option<crate::cp::player::CostScale>);
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        let cost = crate::tech::pricing::PreparedCost::in_world(world, self.0, 0x20);
        let scale = rec::unit_in(world, unit)
            .and_then(|u| world.player_by_handle(rec::player_handle_in(world, u.rts.mPlayer)))
            .and_then(|p| p.computer.as_deref())
            .map(|cp| cp.fields.cost_scale());
        (cost, scale)
    }
}

pub(super) fn cancel_foundation(owner: &dyn GameWorld, (outer, worker): (u64, u64), node: u64) {
    super::cu_body::kill(&mut super::cu_body::game::Game::for_owner(owner), outer, false, false, false);
    // Keep one price trace per resource. The previous credit is visible to
    // the next calculation, and the owner is looked up after each trace.
    for resource in 2..7 {
        let node = crate::tech::tree_objects::from_handle(node as i64).expect("a live tech node");
        let (pricing, computer) = GoalCost(node).live_in(owner, worker);
        let cost = pricing.resource(resource, 1.0);
        let amount = computer.map_or(cost, |scale| scale.apply(cost));
        UnitStep::for_owner(owner, worker, |step| {
            let player =
                rec::player_handle_in(step.world, rec::unit_in(step.world, worker).and_then(|u| u.rts.mPlayer));
            super::player_kind::add_resource_in(step.world, player, resource, amount);
        });
    }
}

fn load_media(owner: &dyn GameWorld, unit: u64, target: u64) {
    UnitStep::for_owner(owner, unit, |step| {
        let world = step.world;
        let kind = rec::unit_and_class_in(world, target).and_then(|(_, c)| c).map_or(0, |c| c.fields.mUnitType as i32);
        let player = rec::player_handle_in(world, rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer));
        super::player_rest::media_check(world, player, kind, false);
    });
    super::unit_calls::game::load_media(owner, unit, false);
    super::host_fwd::unit_media(owner, unit, false, true);
}

pub(super) fn foundation_started(owner: &dyn GameWorld, (outer, target): (u64, u64), node: u64) {
    // Hit-point changes can alter the active technology before this phase.
    let wonder = owner.update(|world| {
        let wonder =
            crate::ids::TechNodeId::from_raw(node).is_some_and(|id| super::tech_cases::node_info(world, id).1 == 4);
        if !wonder {
            return false;
        }

        let current =
            crate::world::WorldView::from_world(world).and_then(|view| view.current_player()).map_or(0, |p| p.handle());
        let player = crate::world::UnitView::from_world_handle(world, outer)
            .and_then(|u| u.player_in(world))
            .map_or(0, |p| p.handle());
        if player != current {
            world.announce_wonder(outer, target);
        }
        true
    });
    if wonder {
        let (cue, _) = GoalSound::Clock.live_in(owner, outer);
        if cue.handle != 0 {
            cue.one_shot(owner, [1., 0., 1.]);
        }
    }
    load_media(owner, outer, target);
    let mut part = outer;
    let mut game = super::cu_body::game::Game::for_owner(owner);
    while let Some(next) =
        rec::with_world_unit_in(owner, part, |world, _, u| world.units().handle_of_opt(u.complex.mNextPart))
            .filter(|&h| h != 0)
    {
        super::eu_body::game::set_hit_points_in(owner, next, 2);
        load_media(owner, next, next);
        super::cu_small::part_finished(&mut game, next);
        part = next;
    }
    super::cu_small::part_finished(&mut game, outer);
}
