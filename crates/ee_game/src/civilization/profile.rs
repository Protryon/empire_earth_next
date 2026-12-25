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
                Self::Name => p.names.name.bytes_vec(),
                Self::Human => p.names.human_name.bytes_vec(),
                Self::Civilization => p.civilization.name.bytes_vec(),
                Self::File => p.names.civilization_file.bytes_vec(),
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
                Self::Name(name) => {
                    p.names.name.assign_bytes(name);
                    if let Some(cp) = p.computer_mut() {
                        cp.objects.default_name = false;
                    }
                }
                Self::File(file) => ee_sim::units::player_objects::assign_civ_file(p, file),
                Self::Civilization(name) => {
                    civ.name.assign_bytes(name);
                    civ.unchanged = false;
                }
                Self::AddPoints(amount) => {
                    civ.available_points = civ.available_points.wrapping_add(amount);
                    civ.max_points = civ.max_points.wrapping_add(amount);
                    civ.no_points_added = false;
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
            .map(|p| (p.civilization.available_points, p.civilization.max_points))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::ids::CivUpgrade;

    /// A scenario's author may choose the very name that the game gives.
    #[test]
    fn a_name_given_to_a_computer_is_its_own() {
        let sim_world = &mut ee_sim::World::new();
        let mut player = Box::new(ee_sim::world::Player::new_computer());
        player.names.name = ee_sim::wide_text::WideText::from_bytes(b"Computer");
        player.computer_mut().unwrap().objects.default_name = true;
        let handle = sim_world.register_unplaced_player(player);
        Change::Name(b"Computer").apply(handle, sim_world);
        let player = sim_world.player_by_handle(handle).unwrap();
        assert!(!player.computer().unwrap().objects.default_name);
        assert_eq!(sim_world.shared.shown_name(player), b"Computer");
    }

    #[test]
    fn a_removed_player_ignores_profile_edits() {
        let sim_world = &mut ee_sim::World::new();

        let mut player = Box::<ee_sim::world::Player>::default();
        player.names.name = ee_sim::wide_text::WideText::new();
        player.names.civilization_file = ee_sim::units::player_objects::CivilizationFile::allocated();
        player.civilization.name = ee_sim::wide_text::WideText::new();
        player.civilization.purchased_upgrades.push(CivUpgrade::new(0, 12));
        let handle = sim_world.register_unplaced_player(player);
        Change::Name(b"player").apply(handle, sim_world);
        Change::File(b"player.civ").apply(handle, sim_world);
        Change::Civilization(b"civilization").apply(handle, sim_world);
        assert_eq!(Text::Name.read(handle, sim_world), b"player");
        assert_eq!(Text::File.read(handle, sim_world), b"player.civ");
        assert_eq!(Text::Civilization.read(handle, sim_world), b"civilization");
        let player = sim_world.take_player_by_addr(handle).unwrap();
        Change::File(b"").apply(handle, sim_world);
        Change::Name(b"absent").apply(handle, sim_world);
        for text in [Text::Name, Text::File, Text::Human, Text::Civilization] {
            assert!(text.read(handle, sim_world).is_empty());
        }
        assert_eq!(player.civilization.purchased_upgrades.as_slice(), [CivUpgrade::new(0, 12)]);
    }
}
