//! Game-side player profile text and point adjustments.

use ee_sim::world::game_hooks::GameWorld;

pub(crate) enum Text {
    Name,
    Human,
    Civilization,
    File,
}

impl Text {
    pub(crate) fn read(self, owner: &dyn GameWorld, player: u64) -> Vec<u8> {
        owner.inspect(|world| {
            let Some(p) = world.player_by_handle(player) else { return Vec::new() };
            match self {
                Self::Name => p.names.mName.bytes_vec(),
                Self::Human => p.names.mHumanName.bytes_vec(),
                Self::Civilization => p.civilization.mName.bytes_vec(),
                Self::File => p.names.mCivilizationFile.bytes_vec(),
            }
        })
    }
}

pub(crate) enum Change<'a> {
    Name(&'a [u8]),
    File(&'a [u8]),
    Civilization(&'a [u8]),
    AddPoints(u32),
}

impl Change<'_> {
    pub(crate) fn apply(self, owner: &dyn GameWorld, player: u64) {
        owner.update(|world| {
            let Some(p) = world.player_by_handle_mut(player) else { return };
            let civ = &mut p.civilization;
            match self {
                Self::Name(name) => p.names.mName.assign_bytes(name),
                Self::File(file) => ee_sim::units::player_objects::assign_civ_file(p, file),
                Self::Civilization(name) => {
                    civ.mName.assign_bytes(name);
                    civ.mUnchanged = false;
                }
                Self::AddPoints(amount) => {
                    civ.mAvailablePoints = civ.mAvailablePoints.wrapping_add(amount);
                    civ.mMaxPoints = civ.mMaxPoints.wrapping_add(amount);
                    civ.mNoPointsAdded = false;
                }
            }
        })
    }
}

#[cfg(not(test))]
pub(crate) fn points(owner: &dyn GameWorld, player: u64) -> (u32, u32) {
    owner.inspect(|world| {
        world
            .player_by_handle(player)
            .map(|p| (p.civilization.mAvailablePoints, p.civilization.mMaxPoints))
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_removed_player_ignores_profile_edits() {
        let cell = crate::sim_world::WorldCell::isolated();
        let owner: &dyn GameWorld = &cell;
        let mut player = Box::<ee_sim::world::Player>::default();
        player.names.mName = ee_sim::wide_text::WideText::new();
        player.names.mCivilizationFile = ee_sim::units::player_objects::CivilizationFile::allocated();
        player.civilization.mName = ee_sim::wide_text::WideText::new();
        player.civilization.mPurchasedUpgrades.push(12);
        let handle = owner.update(|world| world.register_unplaced_player(player));
        Change::Name(b"player").apply(owner, handle);
        Change::File(b"player.civ").apply(owner, handle);
        Change::Civilization(b"civilization").apply(owner, handle);
        assert_eq!(Text::Name.read(owner, handle), b"player");
        assert_eq!(Text::File.read(owner, handle), b"player.civ");
        assert_eq!(Text::Civilization.read(owner, handle), b"civilization");
        let player = owner.update(|world| world.take_player_by_addr(handle as usize)).unwrap();
        Change::File(b"").apply(owner, handle);
        Change::Name(b"absent").apply(owner, handle);
        for text in [Text::Name, Text::File, Text::Human, Text::Civilization] {
            assert!(text.read(owner, handle).is_empty());
        }
        assert_eq!(player.civilization.mPurchasedUpgrades.as_slice(), [12]);
    }
}
