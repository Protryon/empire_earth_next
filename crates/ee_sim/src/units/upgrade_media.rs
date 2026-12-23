//! A player's unit class copy's media links (`EEUnitClassUpgrade`, EEUnitClassUpgrade.cpp): the named slots, and the
//! turns its two selection and its two acknowledgement sounds take.

use crate::ids::{GroupId, HandleKey, PlayerHandle, StatsHandle, UnitHandle};
use crate::world::unit_class_fields::{ButtonHandle, GraphicObjectHandle};

impl ButtonHandle {
    /// Missing button numbers in object records and commands are negative.
    pub fn from_index(data: &ee_data::tables::SimulationData, index: i32) -> Self {
        usize::try_from(index).map_or(Self::NONE, |i| Self::from_raw(data.button_handle(i)))
    }
}

impl GraphicObjectHandle {
    pub fn from_media_index(data: &ee_data::tables::SimulationData, index: u32) -> Self {
        Self::from_raw(data.media_handle(index as usize))
    }
}

/// Named fields of the upgrade. The declaration order follows the original media layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaSlot {
    Button,
    Model,
    Creation,
    Death,
    AcknowledgeFirst,
    AcknowledgeSecond,
    SelectionFirst,
    SelectionSecond,
}

impl MediaSlot {
    const ACKNOWLEDGE: [Self; 2] = [Self::AcknowledgeFirst, Self::AcknowledgeSecond];
    const SELECTION: [Self; 2] = [Self::SelectionFirst, Self::SelectionSecond];

    pub(crate) fn sound(selection: bool, index: usize) -> Option<Self> {
        let pair = if selection { Self::SELECTION } else { Self::ACKNOWLEDGE };
        pair.get(index).copied()
    }
}

/// One turn per sound kind shared by all classes for this world's media lifetime.
#[derive(Debug, Default)]
pub(crate) struct SoundTurns {
    selection: usize,
    acknowledge: usize,
}

impl SoundTurns {
    pub(crate) fn next(&mut self, selection: bool) -> MediaSlot {
        let (turn, pair) = if selection {
            (&mut self.selection, MediaSlot::SELECTION)
        } else {
            (&mut self.acknowledge, MediaSlot::ACKNOWLEDGE)
        };
        let sound = pair[*turn];
        *turn ^= 1;
        sound
    }
    fn slot(&mut self, selection: bool, index: i32) -> Option<MediaSlot> {
        if index == -1 {
            Some(self.next(selection))
        } else {
            MediaSlot::sound(selection, index as usize)
        }
    }
}

impl crate::World {
    /// Resolve the sound while the upgrade is live, before invoking the audio host.
    pub fn upgrade_sound(&mut self, handle: impl HandleKey<StatsHandle>, selection: bool, index: i32) -> u64 {
        let Some(links) = self.upgrade(handle).map(|u| u.links) else {
            return 0;
        };
        self.sound_turns.slot(selection, index).map_or(0, |slot| links.media_slot(slot))
    }
}

/// The source determines when a turn is consumed, including a silent or remote command.
pub enum GroupCue {
    Command { unit: Option<UnitHandle>, cue: super::selection::Sound },
    SavedSelection(Option<UnitHandle>),
    ScenarioOrder(GroupId),
}

impl GroupCue {
    /// Resolve and queue the sound in one edit. The audio sink runs after release.
    fn resolve(self, world: &mut crate::World) -> Option<u64> {
        use super::selection::Sound;
        let (unit, selection) = match self {
            Self::Command { unit, cue } => {
                let selection = cue == Sound::Selection;
                if selection && !world.executing_local_selection {
                    return None;
                }
                // A command consumes its turn even for remote players or missing media.
                let slot = world.sound_turns.next(selection);
                let unit = world.units().get_by_handle(unit)?;
                let sound = world.upgrade(unit.unit.mStats)?.links.media_slot(slot);
                return Some(sound);
            }
            Self::SavedSelection(unit) => {
                if !world.executing_local_selection {
                    return None;
                }
                (unit, true)
            }
            Self::ScenarioOrder(group) => (Some(*world.groups().get(group)?.units.first()?), false),
        };
        // Missing upgrades in saved groups and scenario orders do not consume a turn.
        let stats = world.units().get_by_handle(unit)?.unit.mStats;
        Some(world.upgrade_sound(stats, selection, -1))
    }
}

struct LocalCue {
    source: GroupCue,
    player: super::player_units::Roster,
}

impl LocalCue {
    /// `local` is the published view's player. Without a view it is `None`, without a player `Some(None)`.
    fn select(self, world: &mut crate::World, local: Option<Option<PlayerHandle>>) -> Option<super::audio::Cue> {
        // Selection commands require a published local roster even to take
        // a turn. Other commands advance before checking who hears them.
        if local.is_none() && matches!(self.source, GroupCue::Command { cue: super::selection::Sound::Selection, .. }) {
            return None;
        }
        let sound = self.source.resolve(world)?;
        let local = local?;
        (sound != 0 && PlayerHandle::from_u64(self.player.resolve(world)) == local)
            .then(|| super::audio::Cue::new(world, sound))
    }
}

impl GroupCue {
    pub fn queue_in(self, world: &mut crate::World, player: impl Into<super::player_units::Roster>) {
        let local =
            crate::world::WorldView::from_world(world).map(|view| view.current_player().map(|p| p.player().handle()));
        let request = LocalCue { source: self, player: player.into() };
        if let Some(cue) = request.select(world, local) {
            cue.queue(world, super::audio::Playback::DefaultVolume);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_come_from_the_tables_they_are_asked_of() {
        use ee_data::tables::SimulationData;
        let first = SimulationData { media: vec![17], ..Default::default() };
        let second = SimulationData { media: vec![19], ..Default::default() };
        assert_eq!(GraphicObjectHandle::from_media_index(&first, 0).raw(), 17);
        assert_eq!(GraphicObjectHandle::from_media_index(&second, 0).raw(), 19);
    }

    #[test]
    fn absent_database_records_are_null_handles() {
        let world = crate::World::new();
        assert_eq!(ButtonHandle::from_index(&world.data, -1), ButtonHandle::NONE);
        assert_eq!(GraphicObjectHandle::from_media_index(&world.data, u32::MAX), GraphicObjectHandle::NONE);
    }

    #[test]
    fn group_cues_preserve_remote_and_missing_upgrade_turns() {
        use crate::world::{Group, Unit, UnitClassUpgrade};
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let group = world.groups_mut().alloc(Group { units: vec![unit], ..Default::default() });
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), Some(0));
        let upgrade = world.register_upgrade(UnitClassUpgrade::new(None));
        let links = &mut world.upgrade_mut(upgrade).unwrap().links;
        links.set_media_slot(MediaSlot::AcknowledgeFirst, 101);
        links.set_media_slot(MediaSlot::AcknowledgeSecond, 102);
        links.set_media_slot(MediaSlot::SelectionFirst, 103);
        world.units_mut().get_mut(id).unwrap().unit.mStats = Some(upgrade);
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), Some(101));
        let remote = LocalCue {
            source: GroupCue::Command { unit: Some(unit), cue: crate::units::selection::Sound::Acknowledgement },
            player: PlayerHandle::fixture(77).into(),
        };
        assert!(remote.select(&mut world, Some(Some(PlayerHandle::fixture(11)))).is_none());
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), Some(101));
        world.executing_local_selection = false;
        assert_eq!(GroupCue::SavedSelection(Some(unit)).resolve(&mut world), None);
        world.executing_local_selection = true;
        assert_eq!(GroupCue::SavedSelection(Some(unit)).resolve(&mut world), Some(103));
        let order = || LocalCue { source: GroupCue::ScenarioOrder(group), player: PlayerHandle::fixture(11).into() };
        assert!(order().select(&mut world, Some(Some(PlayerHandle::fixture(77)))).is_none());
        let cue = order().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).unwrap();
        assert!(std::sync::Arc::ptr_eq(&cue.catalog, &world.shared.sounds));
        assert_eq!(cue.handle, 101);
        let selection = || LocalCue {
            source: GroupCue::Command { unit: Some(unit), cue: crate::units::selection::Sound::Selection },
            player: PlayerHandle::fixture(11).into(),
        };
        // No published world means no selection turn. The second slot
        // is silent, but still advances the next local command to the first.
        assert!(selection().select(&mut world, None).is_none());
        assert!(selection().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).is_none());
        assert_eq!(selection().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).unwrap().handle, 103);
        world.groups_mut().remove(group);
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), None);
    }

    #[test]
    fn sounds_alternate() {
        let mut turns = SoundTurns::default();
        assert_eq!(turns.slot(false, 1), Some(MediaSlot::AcknowledgeSecond));
        assert_eq!(turns.slot(false, -1), Some(MediaSlot::AcknowledgeFirst));
        assert_eq!(turns.slot(true, -1), Some(MediaSlot::SelectionFirst));
        assert_eq!(turns.slot(true, -1), Some(MediaSlot::SelectionSecond));
        assert_eq!(turns.slot(false, -1), Some(MediaSlot::AcknowledgeSecond));
        assert_eq!(turns.slot(true, 2), None);
    }
}
