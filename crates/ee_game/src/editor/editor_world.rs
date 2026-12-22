//! The scenario editor tab hosts' plain world reads (object storage lane S), answered over the world's views
//! (`ee_sim::world`) instead of their C++ cases in `Scenario Editor/EESERBUnitTypes.cpp` (`ee_screenscpp_sepl`) and
//! `EESEUnit.cpp` (`ee_screenscpp_seun`): the player count, a player's presence, computer player, enemy table and
//! id, and the unit class table's count and placement flags. The other ops (writes, the toolkit, the tech tree, the
//! computer player's flags, the editor's selection) stay the C++ host's.
//!
//! Threads (docs/progress/obj-lane-s.md "Threads"): these reads run on the UI thread under the world's write lock
//! (an action, the tab switch), under its read lock (`UpdateUI`), or on the editor's construction thread with none;
//! the token takes no lock, so it is right in all three.

use crate::editor::editor_unit::*;

/// `kAIKindHero`, `kUnitCategoryLandMilitaryHero` (ee/EEUnitClassIDs.h).
const AI_KIND_HERO: u32 = 0x1b;
const CATEGORY_LAND_MILITARY_HERO: u32 = 0x17;
/// `kMovementAir`, `kMovementLand`, `kMovementSea`, `kMovementSpace`.
const MOVEMENT_AIR: u8 = 1;
const MOVEMENT_LAND: u8 = 2;
const MOVEMENT_SEA: u8 = 4;
const MOVEMENT_SPACE: u8 = 8;

/// The editor can be constructed without a live world. Never retain a manager
/// across a callback that may replace it.
#[cfg(not(test))]
pub(super) fn current_manager(sim_world: &ee_sim::World) -> Option<ee_sim::ids::ScenarioManagerId> {
    let view = ee_sim::world::WorldView::from_world(sim_world)?;
    ee_sim::ids::ScenarioManagerId::from_raw(view.fields().get().mScenarioManager as u64)
}

/// The editor asks about one enemy at a time. Borrow the table only for that op.
pub(crate) struct PlayerFacts<'a> {
    id: u32,
    computer: bool,
    enemies: &'a [u32; 17],
}

/// The world's reads an editor op needs.
pub(crate) trait EditorWorld {
    /// `gWorld.GetNumPlayers()`.
    fn num_players(&self) -> u64;
    /// `gWorld.mPlayers[i]`: (its `mPlayerID`, its computer player is set, `mEnemies`), None for an empty slot.
    fn player(&self, i: usize) -> Option<PlayerFacts<'_>>;

    fn is_computer(&self, player: usize) -> bool {
        self.player(player).is_some_and(|p| p.computer)
    }
    fn player_id(&self, player: usize) -> u32 {
        self.player(player).map_or(0, |p| p.id)
    }
    /// `player`'s entry for `other` in its enemy table, 0 for either missing.
    fn enemy(&self, player: usize, other: usize) -> u32 {
        self.player(player).and_then(|p| p.enemies.get(other)).copied().unwrap_or(0)
    }
}

pub(crate) fn class_at(world: &ee_sim::World, index: i32) -> Option<&ee_sim::world::UnitClass> {
    world.class(ee_sim::ids::ClassId::new(u16::try_from(index).ok()?))
}

/// Resolve the unit type and its editor filters from the same catalog slot.
pub(super) fn class_filters(world: &ee_sim::World, index: i32) -> Option<(i32, i32)> {
    let c = &class_at(world, index)?.fields;
    let mut flags = 0;
    let mut set = |on: bool, flag: i32| {
        if on {
            flags |= flag;
        }
    };
    set(c.mIsScenarioSelectable, EE_SCREENS_SEUN_CLASS_SELECTABLE);
    set(c.mIsGaiaPlaceable, EE_SCREENS_SEUN_CLASS_GAIA);
    set(c.mIsPlayerPlaceable, EE_SCREENS_SEUN_CLASS_PLAYER);
    set(c.mAIKind == AI_KIND_HERO || c.mCategory == CATEGORY_LAND_MILITARY_HERO, EE_SCREENS_SEUN_CLASS_HERO);
    set(c.mDomains & MOVEMENT_AIR != 0, EE_SCREENS_SEUN_CLASS_AIR);
    set(c.mIsLandBuildingClass, EE_SCREENS_SEUN_CLASS_BUILDING);
    set(c.mDomains & MOVEMENT_LAND != 0, EE_SCREENS_SEUN_CLASS_LAND);
    set(c.mDomains & MOVEMENT_SEA != 0, EE_SCREENS_SEUN_CLASS_SEA);
    set(c.mDomains & MOVEMENT_SPACE != 0, EE_SCREENS_SEUN_CLASS_SPACE);
    Some((c.mUnitType as i32, flags))
}

impl EditorWorld for ee_sim::world::view::ArenaView<'_> {
    fn num_players(&self) -> u64 {
        self.header().num_players()
    }
    fn player(&self, i: usize) -> Option<PlayerFacts<'_>> {
        let player = ee_sim::world::view::ArenaView::player(self, i)?;
        Some(PlayerFacts {
            id: player.id(),
            computer: player.has_computer_player(),
            enemies: &player.player().saved.mEnemies,
        })
    }
}

/// An editor tab host op, traced (SGVW).
#[cfg(not(test))]
pub(crate) fn host<W: std::ops::Deref<Target = ee_sim::World>>(
    world: W,
    op: u32,
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    call: impl FnOnce(&mut [i32; 4], &mut [f32; 4], W) -> i32,
) -> i32 {
    crate::ui_host::sgvw::editor(op, i, f, |i, f| call(i, f, world))
}

/// How the trace writes what a read or change returned: over the line's numbers, and as its answer.
#[cfg(not(test))]
pub(crate) trait Traced {
    fn write(&self, _ints: &mut [i32; 4], _floats: &mut [f32; 4]) -> i32 {
        0
    }
}

#[cfg(not(test))]
mod traced {
    use super::Traced;

    // Texts and lists are not part of the line.
    impl Traced for () {}
    impl Traced for Vec<u8> {}
    impl Traced for String {}
    impl Traced for crate::editor::editor_players::tech::Lists {}
    impl Traced for bool {
        fn write(&self, _: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            i32::from(*self)
        }
    }
    impl Traced for i32 {
        fn write(&self, _: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            *self
        }
    }
    impl Traced for u32 {
        fn write(&self, _: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            *self as i32
        }
    }
    impl Traced for f32 {
        fn write(&self, _: &mut [i32; 4], floats: &mut [f32; 4]) -> i32 {
            floats[0] = *self;
            0
        }
    }
    impl Traced for crate::editor::editor_players::UnitLimits {
        fn write(&self, ints: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            ints[..3].copy_from_slice(&[self.min, self.max, self.default]);
            0
        }
    }
}

/// Run a tab's read or change of the world, writing it to the trace under `tag` with its arguments.
#[cfg(not(test))]
pub(crate) fn traced<W: std::ops::Deref<Target = ee_sim::World>, R: Traced>(
    world: W,
    tag: u32,
    args: [i32; 4],
    run: impl FnOnce(W) -> R,
) -> R {
    let mut result = None;
    crate::ui_host::sgvw::editor(tag, &mut { args }, &mut [0.0; 4], |i, f| {
        let r = run(world);
        let answer = r.write(i, f);
        result = Some(r);
        answer
    });
    result.expect("the traced call runs")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        players: Vec<Option<(u32, bool, [u32; 17])>>,
    }

    impl EditorWorld for Fake {
        fn num_players(&self) -> u64 {
            self.players.len() as u64
        }
        fn player(&self, i: usize) -> Option<PlayerFacts<'_>> {
            let (id, computer, enemies) = self.players.get(i)?.as_ref()?;
            Some(PlayerFacts { id: *id, computer: *computer, enemies })
        }
    }

    fn fake() -> Fake {
        let mut enemies = [0u32; 17];
        enemies[16] = u32::MAX;
        enemies[2] = 1;
        Fake { players: vec![Some((0, false, [0; 17])), None, Some((2, true, enemies))] }
    }

    #[test]
    fn players() {
        let world = fake();
        assert_eq!(world.num_players(), 3);
        assert_eq!([0, 1, 2, 3].map(|p| world.player(p).is_some()), [true, false, true, false]);
        assert_eq!([0, 1, 2, 3].map(|p| world.is_computer(p)), [false, false, true, false]);
        assert_eq!([0, 1, 2, 3].map(|p| world.player_id(p)), [0, 0, 2, 0]);
        assert_eq!([2, 3, 16, 17].map(|other| world.enemy(2, other)), [1, 0, u32::MAX, 0]);
        assert_eq!(world.enemy(1, 2), 0);
    }

    #[test]
    fn classes() {
        let mut world = ee_sim::World::new();
        let mut hero = ee_sim::world::UnitClass::new();
        hero.fields.mUnitType = 77;
        hero.fields.mAIKind = AI_KIND_HERO;
        hero.fields.mDomains = MOVEMENT_LAND;
        let mut ship = ee_sim::world::UnitClass::new();
        ship.fields.mUnitType = 5;
        ship.fields.mIsScenarioSelectable = true;
        ship.fields.mIsGaiaPlaceable = true;
        ship.fields.mIsPlayerPlaceable = true;
        ship.fields.mCategory = CATEGORY_LAND_MILITARY_HERO;
        ship.fields.mDomains = MOVEMENT_AIR | MOVEMENT_SEA | MOVEMENT_SPACE;
        ship.fields.mIsLandBuildingClass = true;
        world.unit_classes_mut().insert(ee_sim::ids::ClassId::new(0), hero);
        world.unit_classes_mut().insert(ee_sim::ids::ClassId::new(2), ship);
        assert_eq!(world.class_count(), 3);
        assert_eq!(class_filters(&world, 0), Some((77, EE_SCREENS_SEUN_CLASS_HERO | EE_SCREENS_SEUN_CLASS_LAND)));
        assert_eq!(class_filters(&world, 1), None);
        let all = EE_SCREENS_SEUN_CLASS_SELECTABLE
            | EE_SCREENS_SEUN_CLASS_GAIA
            | EE_SCREENS_SEUN_CLASS_PLAYER
            | EE_SCREENS_SEUN_CLASS_HERO
            | EE_SCREENS_SEUN_CLASS_AIR
            | EE_SCREENS_SEUN_CLASS_BUILDING
            | EE_SCREENS_SEUN_CLASS_SEA
            | EE_SCREENS_SEUN_CLASS_SPACE;
        assert_eq!(class_filters(&world, 2), Some((5, all)));
        assert_eq!(class_filters(&world, 3), None);
        assert_eq!(class_filters(&world, 65536), None);
    }
}
