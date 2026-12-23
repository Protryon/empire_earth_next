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
use ee_sim::ids::ClassId;
use ee_sim::unit_ids::EEUnitAIKind::kAIKindHero;
use ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLandMilitaryHero;
use ee_sim::unit_ids::EEUnitMovementFlag::{kMovementAir, kMovementLand, kMovementSea, kMovementSpace};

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

/// Resolve the unit type and its editor filters from the same catalog slot.
pub(super) fn class_filters(world: &ee_sim::World, class: ClassId) -> Option<ClassEntry> {
    let c = &world.class(class)?.fields;
    // a flying building is an aircraft, and a class with no domain is a resource
    let palette = if c.mAIKind == kAIKindHero as u32 || c.mCategory == kUnitCategoryLandMilitaryHero as u32 {
        UnitPalette::Heroes
    } else if c.mDomains & kMovementAir as u8 != 0 {
        UnitPalette::Air
    } else if c.mIsLandBuildingClass {
        UnitPalette::Structures
    } else if c.mDomains & kMovementLand as u8 != 0 {
        UnitPalette::Land
    } else if c.mDomains & kMovementSea as u8 != 0 {
        UnitPalette::Naval
    } else if c.mDomains & kMovementSpace as u8 != 0 {
        UnitPalette::Air
    } else {
        UnitPalette::Resources
    };
    Some(ClassEntry {
        class: ClassId::new(c.mUnitType as u16),
        palette,
        listed: c.mIsScenarioSelectable,
        world: c.mIsGaiaPlaceable,
        players: c.mIsPlayerPlaceable,
    })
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
    impl Traced for usize {
        fn write(&self, _: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            *self as i32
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
    impl Traced for crate::editor::editor_unit::status::UnitStatus {}
    impl Traced for crate::editor::editor_unit::classes::ClassRow {}
    impl Traced for Option<(u32, Vec<u8>)> {}
    impl Traced for Option<crate::editor::editor_unit::Picked> {
        fn write(&self, ints: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            let Some(unit) = self else { return -1 };
            ints[1] = i32::from(unit.gate);
            unit.id.raw() as i32
        }
    }
    impl Traced for Option<crate::editor::editor_unit::ClassEntry> {
        fn write(&self, ints: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            let Some(class) = self else { return 0 };
            ints[1] = class.class.raw().into();
            ints[2] = class.palette as i32;
            i32::from(class.listed) | i32::from(class.world) << 1 | i32::from(class.players) << 2
        }
    }
    impl Traced for crate::editor::editor_unit::build::PlaceChoice {
        fn write(&self, ints: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            ints[1] = i32::from(self.placeable);
            ints[2] = self.kind as i32;
            self.player.map_or(-1, |player| player.index() as i32)
        }
    }
    impl Traced for crate::editor::editor_players::UnitLimits {
        fn write(&self, ints: &mut [i32; 4], _: &mut [f32; 4]) -> i32 {
            ints[..3].copy_from_slice(&[self.min, self.max, self.default]);
            0
        }
    }
}

/// Run a tab's read or change of the world, writing it to the trace with its arguments.
#[cfg(not(test))]
pub(crate) fn traced<W: std::ops::Deref<Target = ee_sim::World>, R: Traced>(
    world: W,
    op: crate::ui_host::sgvw::EditorOp,
    args: [i32; 4],
    run: impl FnOnce(W) -> R,
) -> R {
    traced_at(world, op, (args, [0.0; 4]), run)
}

/// [`traced`] with floats among the arguments.
#[cfg(not(test))]
pub(crate) fn traced_at<W: std::ops::Deref<Target = ee_sim::World>, R: Traced>(
    world: W,
    op: crate::ui_host::sgvw::EditorOp,
    (mut ints, mut floats): ([i32; 4], [f32; 4]),
    run: impl FnOnce(W) -> R,
) -> R {
    let mut result = None;
    crate::ui_host::sgvw::editor(op, &mut ints, &mut floats, |i, f| {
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
        hero.fields.mAIKind = kAIKindHero as u32;
        hero.fields.mDomains = kMovementLand as u8;
        let mut ship = ee_sim::world::UnitClass::new();
        ship.fields.mUnitType = 5;
        ship.fields.mIsScenarioSelectable = true;
        ship.fields.mIsGaiaPlaceable = true;
        ship.fields.mIsPlayerPlaceable = true;
        ship.fields.mCategory = kUnitCategoryLandMilitaryHero as u32;
        ship.fields.mDomains = kMovementAir as u8 | kMovementSea as u8 | kMovementSpace as u8;
        ship.fields.mIsLandBuildingClass = true;
        world.unit_classes_mut().insert(ClassId::new(0), hero);
        world.unit_classes_mut().insert(ClassId::new(2), ship);
        assert_eq!(world.class_count(), 3);
        assert_eq!(
            class_filters(&world, ClassId::new(0)),
            Some(ClassEntry {
                class: ClassId::new(77),
                palette: UnitPalette::Heroes,
                listed: false,
                world: false,
                players: false
            })
        );
        assert_eq!(class_filters(&world, ClassId::new(1)), None);
        let ship = class_filters(&world, ClassId::new(2)).unwrap();
        assert_eq!((ship.class, ship.palette), (ClassId::new(5), UnitPalette::Heroes));
        assert_eq!((ship.listed, ship.world, ship.players), (true, true, true));
        assert_eq!(class_filters(&world, ClassId::new(3)), None);
    }

    #[test]
    fn a_class_goes_to_the_first_palette_that_takes_it() {
        let palette = |hero: bool, domains: u8, building: bool| {
            let mut world = ee_sim::World::new();
            let mut class = ee_sim::world::UnitClass::new();
            class.fields.mAIKind = if hero { kAIKindHero as u32 } else { 0 };
            class.fields.mDomains = domains;
            class.fields.mIsLandBuildingClass = building;
            world.unit_classes_mut().insert(ClassId::new(0), class);
            class_filters(&world, ClassId::new(0)).unwrap().palette
        };
        assert_eq!(palette(true, kMovementAir as u8, false), UnitPalette::Heroes);
        assert_eq!(palette(false, kMovementAir as u8, true), UnitPalette::Air);
        assert_eq!(palette(false, kMovementLand as u8, true), UnitPalette::Structures);
        assert_eq!(palette(false, kMovementLand as u8 | kMovementSea as u8, false), UnitPalette::Land);
        assert_eq!(palette(false, kMovementSea as u8, false), UnitPalette::Naval);
        assert_eq!(palette(false, kMovementSpace as u8, false), UnitPalette::Air);
        assert_eq!(palette(false, 0, false), UnitPalette::Resources);
    }
}
