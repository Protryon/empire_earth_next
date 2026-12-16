//! Game-only player profile operations. Capture upgrade order before running
//! effects and resolve the player afresh when committing their results.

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
    Defer(Vec<u32>),
    ClearDeferred,
    #[cfg(not(test))]
    ClearPurchased,
    #[cfg(not(test))]
    Refund,
    #[cfg(not(test))]
    SetBudget(u32),
    #[cfg(not(test))]
    Exhaust,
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
                Self::Defer(items) => {
                    for item in items {
                        civ.mDeferredUpgrades.push(item);
                    }
                }
                Self::ClearDeferred => civ.mDeferredUpgrades.clear(),
                #[cfg(not(test))]
                Self::ClearPurchased => civ.mPurchasedUpgrades.clear(),
                #[cfg(not(test))]
                Self::Refund => civ.mAvailablePoints = civ.mMaxPoints,
                #[cfg(not(test))]
                Self::SetBudget(points) => {
                    civ.mMaxPoints = points;
                    civ.mAvailablePoints = points;
                }
                #[cfg(not(test))]
                Self::Exhaust => civ.mAvailablePoints = 0,
            }
        })
    }
}

pub(super) enum Upgrades {
    Purchased,
    Deferred,
}

impl Upgrades {
    pub(super) fn snapshot(self, owner: &dyn GameWorld, player: u64) -> Option<(i32, Vec<u32>)> {
        owner.inspect(|world| {
            let p = world.player_by_handle(player)?;
            let items = match self {
                Self::Purchased => &p.civilization.mPurchasedUpgrades,
                Self::Deferred => &p.civilization.mDeferredUpgrades,
            };
            Some((p.rts.mPlayerID as i32, items.as_slice().to_vec()))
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
    fn a_removed_player_keeps_the_snapshot_but_ignores_edits() {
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
        let snapshot = Upgrades::Purchased.snapshot(owner, handle).unwrap();
        let player = owner.update(|world| world.take_player_by_addr(handle as usize)).unwrap();
        Change::File(b"").apply(owner, handle);
        Change::Name(b"absent").apply(owner, handle);
        assert!(Upgrades::Purchased.snapshot(owner, handle).is_none());
        for text in [Text::Name, Text::File, Text::Human, Text::Civilization] {
            assert!(text.read(owner, handle).is_empty());
        }
        assert_eq!(snapshot.1, [12]);
        assert_eq!(player.civilization.mPurchasedUpgrades.as_slice(), [12]);
    }
}
