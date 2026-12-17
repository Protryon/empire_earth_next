//! Ordered goal effects. Resolve records together and release them before
//! actions which can change the building, its class, or its player.
#![cfg(not(test))]

use super::{audio::Cue, cu_records::RecordQuery, rec, step::UnitStep};
use crate::world::game_hooks::GameWorld;

pub(super) use super::goal_split::RESOURCE_ANY;
const UNIT_TYPE_WALL_SPACE: i64 = 0x2fe;
const TECH_WALL_SPACE: i32 = 15013;
const SOUND_WONDER_CLOCK: i64 = 0x3be;

pub(super) fn play_unit_sound(owner: &dyn GameWorld, unit: u64, id: i64) {
    UnitStep::for_owner(owner, unit, |step| {
        let world = step.world;
        let sound = world.shared.sounds.handle(id as u32) as u64;
        if sound != 0 {
            let params = super::uck_dispatch::SoundClass(None, sound).resolve(world, unit);
            Cue::new(world, sound).queue_once(world, params);
        }
    });
}

pub(super) fn complete_building(owner: &dyn GameWorld, (player, building): (u64, u64), target_type: i32) {
    super::cu_body::game::complete_researched(owner, (player, building), target_type);
    // Wall creation can change the player and class. Audio can run the
    // output sink, so refresh only after playback has returned.
    #[derive(Clone, Copy)]
    enum Phase {
        Start,
        AfterWall,
        AfterAudio,
    }
    let mut phase = Phase::Start;
    while let Some(next) = UnitStep::for_owner(owner, building, |step| {
        let world = step.world;
        if matches!(phase, Phase::Start)
            && crate::world::UnitView::from_world_handle(world, building)
                .and_then(|u| u.class_in(world))
                .is_some_and(|c| c.unit_type() as i64 == UNIT_TYPE_WALL_SPACE)
            && super::tech_cases::technology_available(world, player, TECH_WALL_SPACE)
        {
            return Some(Phase::AfterWall);
        }
        if !matches!(phase, Phase::AfterAudio) {
            let current = crate::world::WorldView::from_world(world)
                .and_then(|view| view.current_player())
                .map_or(0, |p| p.handle());
            if player == current {
                let cue = super::audio::UnitCue::Creation.resolve(world, building);
                if cue.handle != 0 {
                    cue.queue(world, super::audio::Playback::DefaultVolume);
                    return Some(Phase::AfterAudio);
                }
            }
        }
        world.refresh_group();
        None
    }) {
        if matches!(next, Phase::AfterWall) {
            super::uu_body::space_energy_wall(&mut super::uu_body::game::Game::for_owner(owner), building, false);
        }
        phase = next;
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
    // A TCST trace runs outside the edit. Apply that credit to the
    // then-live owner before preparing the next resource's price.
    let node = crate::tech::tree_objects::from_handle(node as i64).expect("a live tech node");
    let mut resources = 2..7;
    let mut credit = None;
    while let Some((resource, (pricing, computer))) = UnitStep::for_owner(owner, worker, |step| {
        let world = step.world;
        if let Some((index, amount)) = credit {
            let player = rec::player_handle_in(world, rec::unit_in(world, worker).and_then(|u| u.rts.mPlayer));
            super::player_kind::add_resource_in(world, player, index, amount);
        }
        resources.next().map(|index| (index, GoalCost(node).resolve(world, worker)))
    }) {
        let cost = pricing.resource(resource, 1.0);
        credit = Some((resource, computer.map_or(cost, |scale| scale.apply(cost))));
    }
}

fn announce_wonder(world: &mut crate::World, outer: u64, target: u64, node: u64) -> bool {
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
    let clock = world.shared.sounds.handle(SOUND_WONDER_CLOCK as u32) as u64;
    if clock != 0 {
        Cue::new(world, clock).queue_once(world, [1., 0., 1.]);
    }
    player != current || clock != 0
}

/// Only the outer part starts the foundation. Hit-point callbacks may
/// have changed its technology. Yield before checking media if a wonder
/// announcement or its clock needs to reach the output sink first.
fn load_media(owner: &dyn GameWorld, unit: u64, target: u64, mut foundation: Option<u64>) {
    let child = foundation.is_none();
    loop {
        let ready = UnitStep::for_owner(owner, unit, |step| {
            let world = step.world;
            if foundation.take().is_some_and(|node| announce_wonder(world, unit, target, node)) {
                return false;
            }
            let kind =
                rec::unit_and_class_in(world, target).and_then(|(_, c)| c).map_or(0, |c| c.fields.mUnitType as i32);
            let player = rec::player_handle_in(world, rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer));
            super::player_rest::media_check(world, player, kind, false);
            true
        });
        if ready {
            break;
        }
    }
    super::unit_calls::game::load_media(owner, unit, false);
    // Model callbacks may have replaced the class. The preload only posts
    // a message, so a child can prepare its sight from this same record.
    let source = super::unit_queries::UnitQueries { unit, class: 0 };
    let (unload, sight) = source.inspect_target_for(owner, |t| {
        let sight = if child { super::sight_host::PreparedSight::complex(t.world, unit, None) } else { None };
        (super::tech_cases::UnitPreload::class(t.world, unit, false), sight)
    });
    unload.post();
    if let Some((prepared, point)) = sight {
        prepared.run(owner, point, true);
    }
}

pub(super) fn foundation_started(owner: &dyn GameWorld, (outer, target): (u64, u64), node: u64) {
    load_media(owner, outer, target, Some(node));
    let mut part = outer;
    let mut game = super::cu_body::game::Game::for_owner(owner);
    while let Some(next) =
        rec::with_world_unit_in(owner, part, |world, _, u| world.units().handle_of_opt(u.complex.mNextPart))
            .filter(|&h| h != 0)
    {
        super::eu_body::game::set_hit_points_in(owner, next, 2);
        load_media(owner, next, next, None);
        super::cu_small::show_finished_part(&mut game, next);
        part = next;
    }
    super::cu_small::part_finished(&mut game, outer);
}
