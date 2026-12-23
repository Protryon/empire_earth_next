//! Game-side player profile text and point adjustments.

use ee_sim::ids::PlayerKey;

pub(crate) enum Text {
    Name,
    Human,
    Civilization,
    File,
}

impl Text {
    pub(crate) fn read(self, player: impl PlayerKey, sim_world: &ee_sim::World) -> Vec<u8> {
        (|world: &ee_sim::World| {
            let Some(p) = world.player_by_handle(player) else { return Vec::new() };
            match self {
                Self::Name => p.names.mName.bytes_vec(),
                Self::Human => p.names.mHumanName.bytes_vec(),
                Self::Civilization => p.civilization.mName.bytes_vec(),
                Self::File => p.names.mCivilizationFile.bytes_vec(),
            }
        })(sim_world)
    }
}

pub(crate) enum Change<'a> {
    Name(&'a [u8]),
    File(&'a [u8]),
    Civilization(&'a [u8]),
    AddPoints(u32),
}

impl Change<'_> {
    pub(crate) fn apply(self, player: impl PlayerKey, sim_world: &mut ee_sim::World) {
        (|world: &mut ee_sim::World| {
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
        })(sim_world)
    }
}

#[cfg(not(test))]
pub(crate) fn points(player: impl PlayerKey, sim_world: &ee_sim::World) -> (u32, u32) {
    {
        let world = sim_world;
        world
            .player_by_handle(player)
            .map(|p| (p.civilization.mAvailablePoints, p.civilization.mMaxPoints))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_removed_player_ignores_profile_edits() {
        let sim_world = &mut ee_sim::World::new();

        let mut player = Box::<ee_sim::world::Player>::default();
        player.names.mName = ee_sim::wide_text::WideText::new();
        player.names.mCivilizationFile = ee_sim::units::player_objects::CivilizationFile::allocated();
        player.civilization.mName = ee_sim::wide_text::WideText::new();
        player.civilization.mPurchasedUpgrades.push(12);
        let handle = sim_world.register_unplaced_player(player);
        Change::Name(b"player").apply(handle.raw_u64(), sim_world);
        Change::File(b"player.civ").apply(handle.raw_u64(), sim_world);
        Change::Civilization(b"civilization").apply(handle.raw_u64(), sim_world);
        assert_eq!(Text::Name.read(handle.raw_u64(), sim_world), b"player");
        assert_eq!(Text::File.read(handle.raw_u64(), sim_world), b"player.civ");
        assert_eq!(Text::Civilization.read(handle.raw_u64(), sim_world), b"civilization");
        let player = sim_world.take_player_by_addr(handle.raw()).unwrap();
        Change::File(b"").apply(handle.raw_u64(), sim_world);
        Change::Name(b"absent").apply(handle.raw_u64(), sim_world);
        for text in [Text::Name, Text::File, Text::Human, Text::Civilization] {
            assert!(text.read(handle.raw_u64(), sim_world).is_empty());
        }
        assert_eq!(player.civilization.mPurchasedUpgrades.as_slice(), [12]);
    }
}
