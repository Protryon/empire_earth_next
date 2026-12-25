//! A player's unit class copy's media links (`EEUnitClassUpgrade`, EEUnitClassUpgrade.cpp): the named slots, and the
//! turns its two selection and its two acknowledgement sounds take.

use crate::ids::{
    ButtonHandle, GraphicObjectHandle, GroupId, HandleKey, PlayerHandle, SoundObjectHandle, StatsHandle, UnitHandle,
    UpgradeDataHandle,
};

impl ButtonHandle {
    /// Missing button numbers in object records and commands are negative.
    pub fn from_index(data: &ee_data::tables::SimulationData, index: i32) -> Option<Self> {
        Self::from_raw(data.button_handle(usize::try_from(index).ok()?))
    }
}

impl UpgradeDataHandle {
    /// The table of this number. A class without one has a negative number or an empty row.
    pub fn from_index(data: &ee_data::tables::SimulationData, index: i32) -> Option<Self> {
        Self::from_raw(data.upgrade_handle(usize::try_from(index).ok()?))
    }

    /// The levels, factors and limits of the table.
    pub fn fields(self, data: &ee_data::tables::SimulationData) -> Option<ee_data::tables::EeDataUpgradeFields> {
        data.upgrade_by_addr(self.raw())
    }
}

impl GraphicObjectHandle {
    pub fn from_media_index(data: &ee_data::tables::SimulationData, index: u32) -> Option<Self> {
        Self::from_raw(data.media_handle(index as usize))
    }
}

/// A media link of the upgrade with its new target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaLink {
    Button(ButtonHandle),
    Model(GraphicObjectHandle),
    Sound(SoundSlot, SoundObjectHandle),
}

/// The upgrade's sounds. The declaration order follows the original media layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundSlot {
    Creation,
    Death,
    AcknowledgeFirst,
    AcknowledgeSecond,
    SelectionFirst,
    SelectionSecond,
}

impl SoundSlot {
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
    pub(crate) fn next(&mut self, selection: bool) -> SoundSlot {
        let (turn, pair) = if selection {
            (&mut self.selection, SoundSlot::SELECTION)
        } else {
            (&mut self.acknowledge, SoundSlot::ACKNOWLEDGE)
        };
        let sound = pair[*turn];
        *turn ^= 1;
        sound
    }
    fn slot(&mut self, selection: bool, index: i32) -> Option<SoundSlot> {
        if index == -1 {
            Some(self.next(selection))
        } else {
            SoundSlot::sound(selection, index as usize)
        }
    }
}

impl crate::World {
    /// Resolve the sound while the upgrade is live, before invoking the audio host.
    pub fn upgrade_sound(
        &mut self,
        handle: impl HandleKey<StatsHandle>,
        selection: bool,
        index: i32,
    ) -> Option<SoundObjectHandle> {
        let links = self.upgrade(handle)?.links;
        links.sound(self.sound_turns.slot(selection, index)?)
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
    fn resolve(self, world: &mut crate::World) -> Option<SoundObjectHandle> {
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
                return world.upgrade(unit.unit.stats)?.links.sound(slot);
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
        let stats = world.units().get_by_handle(unit)?.unit.stats;
        world.upgrade_sound(stats, selection, -1)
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
        (self.player.resolve_key(world) == local).then(|| super::audio::Cue::new(world, sound))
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
        assert_eq!(GraphicObjectHandle::from_media_index(&first, 0), Some(GraphicObjectHandle::fixture(17)));
        assert_eq!(GraphicObjectHandle::from_media_index(&second, 0), Some(GraphicObjectHandle::fixture(19)));
    }

    #[test]
    fn absent_database_records_are_null_handles() {
        let world = crate::World::new();
        assert_eq!(ButtonHandle::from_index(&world.data, -1), None);
        assert_eq!(GraphicObjectHandle::from_media_index(&world.data, u32::MAX), None);
    }

    #[test]
    fn group_cues_preserve_remote_and_missing_upgrade_turns() {
        use crate::world::{Group, Unit, UnitClassUpgrade};
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let group = world.groups_mut().alloc(Group { units: vec![unit], ..Default::default() });
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), None);
        let upgrade = world.register_upgrade(UnitClassUpgrade::new(None));
        let sound = SoundObjectHandle::fixture;
        let links = &mut world.upgrade_mut(upgrade).unwrap().links;
        links.set_media(MediaLink::Sound(SoundSlot::AcknowledgeFirst, sound(101)));
        links.set_media(MediaLink::Sound(SoundSlot::AcknowledgeSecond, sound(102)));
        links.set_media(MediaLink::Sound(SoundSlot::SelectionFirst, sound(103)));
        world.units_mut().get_mut(id).unwrap().unit.stats = Some(upgrade);
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), Some(sound(101)));
        let remote = LocalCue {
            source: GroupCue::Command { unit: Some(unit), cue: crate::units::selection::Sound::Acknowledgement },
            player: PlayerHandle::fixture(77).into(),
        };
        assert!(remote.select(&mut world, Some(Some(PlayerHandle::fixture(11)))).is_none());
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), Some(sound(101)));
        world.executing_local_selection = false;
        assert_eq!(GroupCue::SavedSelection(Some(unit)).resolve(&mut world), None);
        world.executing_local_selection = true;
        assert_eq!(GroupCue::SavedSelection(Some(unit)).resolve(&mut world), Some(sound(103)));
        let order = || LocalCue { source: GroupCue::ScenarioOrder(group), player: PlayerHandle::fixture(11).into() };
        assert!(order().select(&mut world, Some(Some(PlayerHandle::fixture(77)))).is_none());
        let cue = order().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).unwrap();
        assert!(std::sync::Arc::ptr_eq(&cue.catalog, &world.shared.sounds));
        assert_eq!(cue.handle, sound(101));
        let selection = || LocalCue {
            source: GroupCue::Command { unit: Some(unit), cue: crate::units::selection::Sound::Selection },
            player: PlayerHandle::fixture(11).into(),
        };
        // No published world means no selection turn. The second slot
        // is silent, but still advances the next local command to the first.
        assert!(selection().select(&mut world, None).is_none());
        assert!(selection().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).is_none());
        assert_eq!(selection().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).unwrap().handle, sound(103));
        world.groups_mut().remove(group);
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), None);
    }

    #[test]
    fn sounds_alternate() {
        let mut turns = SoundTurns::default();
        assert_eq!(turns.slot(false, 1), Some(SoundSlot::AcknowledgeSecond));
        assert_eq!(turns.slot(false, -1), Some(SoundSlot::AcknowledgeFirst));
        assert_eq!(turns.slot(true, -1), Some(SoundSlot::SelectionFirst));
        assert_eq!(turns.slot(true, -1), Some(SoundSlot::SelectionSecond));
        assert_eq!(turns.slot(false, -1), Some(SoundSlot::AcknowledgeSecond));
        assert_eq!(turns.slot(true, 2), None);
    }
}
