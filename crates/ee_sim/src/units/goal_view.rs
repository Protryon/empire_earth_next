//! Ordered goal effects. Resolve records together and release them before
//! actions which can change the building, its class, or its player.
#![cfg(not(test))]

use super::{audio::Cue, cu_records::RecordQuery, rec};
use crate::ids::{PlayerHandle, TechNodeId, UnitHandle};
use crate::world::game_hooks::GameWorld;

pub(super) use super::goal_split::RESOURCE_ANY;
const UNIT_TYPE_WALL_SPACE: i64 = ee_data::known::unit::B_WALL_SPACE as i64;
const TECH_WALL_SPACE: i32 = ee_data::known::tech::B_WALL_SPACE;
const SOUND_WONDER_CLOCK: i64 = 0x3be;

pub(super) fn play_unit_sound(world: &mut crate::World, unit: UnitHandle, id: i64) {
    let sound = world.shared.sounds.handle(id as u32) as u64;
    if sound != 0 {
        let params =
            super::uck_dispatch::SoundClass(super::unit_queries::DispatchClass::Own, sound).resolve(world, Some(unit));
        Cue::new(world, sound).queue_once(world, params);
    }
}

/// The original building remains the sound source after the last part
/// has been paid. Wall creation and audio delivery can change the world.
#[derive(Clone, Copy)]
pub(super) enum SitePhase {
    Start,
    AfterWall,
    AfterAudio,
}

impl SitePhase {
    pub(super) fn advance(self, world: &mut crate::World, (player, building): (u64, u64)) -> Option<Self> {
        if matches!(self, Self::Start)
            && crate::world::UnitView::from_world_handle(world, building)
                .and_then(|u| u.class_in(world))
                .is_some_and(|c| c.unit_type() as i64 == UNIT_TYPE_WALL_SPACE)
            && super::tech_cases::technology_available(world, PlayerHandle::from_u64(player), TECH_WALL_SPACE)
        {
            return Some(Self::AfterWall);
        }
        if !matches!(self, Self::AfterAudio) {
            let current = crate::world::WorldView::from_world(world)
                .and_then(|view| view.current_player())
                .map_or(0, |p| p.handle());
            if player == current {
                let cue = super::audio::UnitCue::Creation.resolve(world, crate::ids::UnitHandle::from_u64(building));
                if cue.handle != 0 {
                    cue.queue(world, super::audio::Playback::DefaultVolume);
                    return Some(Self::AfterAudio);
                }
            }
        }
        world.refresh_group();
        None
    }
}

fn announce_wonder(
    world: &mut crate::World,
    outer: Option<UnitHandle>,
    target: UnitHandle,
    node: Option<TechNodeId>,
) -> bool {
    let wonder = node.is_some_and(|id| super::tech_cases::node_info(world, id).1 == 4);
    if !wonder {
        return false;
    }
    let current =
        crate::world::WorldView::from_world(world).and_then(|view| view.current_player()).map_or(0, |p| p.handle());
    let player = crate::world::UnitView::from_world_handle(world, outer)
        .and_then(|u| u.player_in(world))
        .map_or(0, |p| p.handle());
    if player != current {
        world.announce_wonder(UnitHandle::opt_u64(outer), target.raw_u64());
    }
    let clock = world.shared.sounds.handle(SOUND_WONDER_CLOCK as u32) as u64;
    if clock != 0 {
        Cue::new(world, clock).queue_once(world, [1., 0., 1.]);
    }
    player != current || clock != 0
}

/// Resolve the next link only after the preceding model and sight callbacks.
/// Wonder output and selection posts resume on the same part but reread its
/// class and player. No edit of the owner is needed here: the first part
/// starts in the same borrow that raised the foundation's hit points.
pub(super) enum FoundationEffect {
    Wonder,
    Selected(UnitHandle, crate::world::ui_posts::IconRefresh),
    Part { unit: UnitHandle, child: bool },
    Finished,
}

impl super::build::Foundation {
    pub(super) fn prepare(
        self,
        world: &mut crate::World,
        outer: Option<UnitHandle>,
        node: Option<TechNodeId>,
    ) -> FoundationEffect {
        let (unit, child) = match self {
            Self::Start(target) => {
                if announce_wonder(world, outer, target, node) {
                    return FoundationEffect::Wonder;
                }
                (outer, false)
            }
            Self::Next(part) => {
                let next =
                    rec::unit_in(world, part).and_then(|u| u.complex.mNextPart).and_then(|id| world.units().key_of(id));
                let Some(unit) = next else { return FoundationEffect::Finished };
                if let Some(ui) = super::eu_body::set_points_in(world, unit.raw_u64(), 2) {
                    return FoundationEffect::Selected(unit, ui);
                }
                (Some(unit), true)
            }
            Self::AfterWonder => (outer, false),
            Self::AfterSelection(unit) => (Some(unit), true),
        };
        FoundationEffect::Part { unit: unit.expect("a foundation's unit"), child }
    }
}

impl FoundationEffect {
    pub(super) fn run(
        self,
        owner: &dyn GameWorld,
        outer: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<super::build::Foundation> {
        use super::build::Foundation;
        match self {
            Self::Wonder => Some(Foundation::AfterWonder),
            Self::Selected(unit, ui) => {
                ui.deliver(sim_world);
                Some(Foundation::AfterSelection(unit))
            }
            Self::Part { unit, child } => {
                super::unit_calls::game::install_model(owner, unit, false, sim_world);
                if child {
                    show_sight(owner, unit, sim_world);
                    super::cu_small::show_finished_part(
                        &mut super::cu_body::game::Game::for_owner(owner),
                        Some(unit),
                        sim_world,
                    );
                }
                Some(Foundation::Next(unit))
            }
            Self::Finished => {
                super::cu_small::part_finished(&mut super::cu_body::game::Game::for_owner(owner), outer, sim_world);
                None
            }
        }
    }
}

fn show_sight(owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
    let source = super::unit_queries::UnitQueries { unit: Some(unit), class: None };
    let sight = source.inspect_target_for(
        owner,
        |t| super::sight_host::PreparedSight::complex(t.world, unit.raw_u64(), None),
        sim_world,
    );
    if let Some((prepared, point)) = sight {
        prepared.run(owner, point, true, sim_world);
    }
}
