//! What the simulation tells the minimap. The map itself belongs to the game (`ee_game::rts::minimap`): its
//! simulation thread takes these [`Changes`] out of the World after each tick and draws them.

#![allow(clippy::excessive_precision)]

use ee_data::pixel::PixelFormatId::A4R4G4B4;

/// "Not on the map" (`MoveUnit`'s -10000).
pub const OFF_MAP: i32 = -10000;

/// What the C++ says of a doppelganger or unit: its dot (colour packed, flag), its class's tile size, a wall's
/// facing, and whether it gets a dot at all (a class with a mini map colour; for a unit also not another player's
/// foundation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAppMiniMapItem {
    pub player: u16,
    pub color: u16,
    pub flag: i32,
    pub tile_size: i32,
    pub facing: i32,
    pub shown: bool,
    /// a wall: three more segments along its facing (`AddDoppelganger`'s `inIsWall`)
    pub wall: bool,
    /// a unit (`MoveUnit`) rather than a building's image
    pub unit: bool,
    /// the item's tile
    pub x: i32,
    pub y: i32,
}

// the constants (static_assert'd in EEMiniMap.cpp)
/// A class without a mini map colour.
const MM_NO_COLOR: i32 = 0x44;
/// `kUnitCategoryResource`, `kUnitTypeResForageBush`, `kUnitTypeAirport`.
const MM_CATEGORY_RESOURCE: u32 = 1;
const MM_TYPE_FORAGE_BUSH: u32 = ee_data::known::unit::RES_FORAGE_BUSH as u32;
const MM_TYPE_AIRPORT: u32 = ee_data::known::unit::B_AIRPORT as u32;
/// `kResourceStone`, `kResourceGold`, `kResourceIron`.
const MM_RESOURCE_STONE: i32 = 4;
const MM_RESOURCE_GOLD: i32 = 5;
const MM_RESOURCE_IRON: i32 = 6;

pub fn pack_a4r4g4b4(c: ee_base::math::types::GeColor) -> u16 {
    ee_data::pixel::pack_float(A4R4G4B4, c.red, c.green, c.blue, 1.0) as u16
}

/// A resource whose dot hides the units' dots after it: a forage bush, iron, gold or stone.
fn hides_units([category, unit_type]: [u32; 2], resource: i32) -> bool {
    category == MM_CATEGORY_RESOURCE
        && (unit_type == MM_TYPE_FORAGE_BUSH
            || resource == MM_RESOURCE_IRON
            || resource == MM_RESOURCE_GOLD
            || resource == MM_RESOURCE_STONE)
}

/// A building added directly supplies its wall flag. Redrawing from a tile
/// instead uses the airport class rule. Unit dots use live resource data.
#[derive(Clone, Copy)]
pub enum Dot {
    Building(Option<bool>),
    Unit,
}

impl EeAppMiniMapItem {
    /// Snapshot all dot inputs, including the neutral palette, from the same world.
    pub fn read(world: &crate::World, unit: &crate::world::Unit, dot: Dot) -> Option<Self> {
        Self::from_class(world, unit, world.class(unit.unit.mUnitClass?)?, dot)
    }

    fn from_class(
        world: &crate::World,
        unit: &crate::world::Unit,
        class: &crate::world::UnitClass,
        dot: Dot,
    ) -> Option<Self> {
        let class = &class.fields;
        let complex = unit.unit.mComplexUnit.and_then(|id| world.units().get(id));
        let mut item = EeAppMiniMapItem {
            shown: class.mMiniMapColor != MM_NO_COLOR,
            tile_size: class.mTileSize,
            ..Default::default()
        };
        let resource = match dot {
            Dot::Building(wall) => {
                item.wall = wall.unwrap_or(class.mUnitType == MM_TYPE_AIRPORT);
                if item.wall {
                    item.facing = complex?.complex.mFacing as i32;
                }
                class.mResourceType
            }
            Dot::Unit => {
                item.unit = true;
                item.x = unit.rts.mTileX;
                item.y = unit.rts.mTileY;
                if item.shown && complex.is_some_and(|c| c.complex.mIsFoundation) {
                    let current = crate::world::WorldView::from_world(world)
                        .and_then(|w| w.current_player())
                        .map_or(0, |p| p.handle());
                    item.shown = unit.rts.mPlayer.is_some_and(|id| world.player_handle(id) == current);
                }
                unit.unit.mResourceType as i32
            }
        };
        if item.shown {
            let id = unit.rts.mPlayer?;
            // A loading map can refer to a staged owner before its slot is installed.
            let player = world.player(id).or_else(|| world.player_by_handle(world.player_handle(id)))?;
            item.player = player.rts.mPlayerID as u16;
            item.flag = i32::from(hides_units([class.mCategory, class.mUnitType], resource));
            item.color = if item.player == 0 {
                let [r, g, b] = world.data.minimap_color(class.mMiniMapColor as u32 as usize, item.unit);
                ee_data::pixel::pack_float(A4R4G4B4, r, g, b, 1.0) as u16
            } else {
                pack_a4r4g4b4(if item.unit { player.objects.mColor } else { player.objects.mShadeColor })
            };
        }
        Some(item)
    }
}

#[cfg(test)]
mod resource_tests {
    use super::*;
    #[test]
    fn neutral_dots_use_the_world_palette_and_distinct_unit_and_building_shades() {
        let mut world = crate::World::new();
        let neutral = crate::ids::PlayerId::new(0).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.rts.mPlayerID = 0;
        world.set_player(neutral, player);

        let mut data = ee_data::tables::SimulationData::default();
        data.colors.push(Some(ee_data::tables::EeDataPlayerColors {
            colors: [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0; 3]],
        }));
        world.install_data(std::sync::Arc::new(data));
        let mut unit = crate::world::Unit::new(false);
        unit.rts.mPlayer = Some(neutral);
        let mut class = crate::world::UnitClass::new();
        class.fields.mMiniMapColor = 0;
        let dot = |kind| EeAppMiniMapItem::from_class(&world, &unit, &class, kind).unwrap().color;
        assert_eq!(dot(Dot::Unit), 0xff00);
        assert_eq!(dot(Dot::Building(Some(false))), 0xf0f0);
        class.fields.mMiniMapColor = -1;
        let missing = EeAppMiniMapItem::from_class(&world, &unit, &class, Dot::Unit).unwrap();
        assert_eq!(missing.color, 0xffff);
    }

    #[test]
    fn the_resources_that_hide_the_units() {
        assert!(hides_units([1, 0x37], 0));
        assert!(hides_units([1, 0], 6));
        assert!(hides_units([1, 0], 4));
        assert!(!hides_units([1, 0], 2));
        assert!(!hides_units([2, 0x37], 6));
    }
}

/// Every player's current colours, for the dots drawn before a change of colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerColors {
    pub units: [u16; 17],
    pub buildings: [u16; 17],
}

/// One change to the map. The game applies them in the order they were made.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The world's map: the game computes the map's transformations from its extent.
    Extent { height: i32, width: i32, size: i32 },
    /// `CountCellOn` / `CountCellOff`: one sight source more or less on a tile.
    Sight { tile: [i32; 2], on: bool },
    /// `MoveUnit`: a unit's dot between tiles, [`OFF_MAP`] for none.
    Unit { item: EeAppMiniMapItem, from: [i32; 2], to: [i32; 2] },
    /// `AddDoppelganger` / `RemoveDoppelganger`: a building image's dot.
    Building { item: EeAppMiniMapItem, at: [i32; 2], add: bool },
    /// `Recolor`: the dots take the players' new colours.
    Colors(Box<PlayerColors>),
    /// `RedrawRect`: the terrain under the tiles `[left, right, bottom, top]`; all of it for None.
    Terrain(Option<[i32; 4]>),
    /// `RTSMiniMap::Ping`: a fresh battle at a map point.
    Battle([f32; 2]),
    /// The flare another player sent, at a tile, or its end.
    Flare(Option<[f32; 2]>),
}

impl Change {
    /// A full redraw reads all of this from the world again.
    fn redrawn(&self) -> bool {
        matches!(self, Self::Sight { .. } | Self::Unit { .. } | Self::Building { .. } | Self::Colors(_))
    }
}

/// The changes since the game last took them. They are outputs of the simulation like
/// [`World::outputs`](crate::World), kept apart because nothing waits for them and because a tick makes thousands.
/// Nothing is recorded while no map is installed.
#[derive(Debug, Default)]
pub struct Changes {
    installed: bool,
    /// The map installed last. The game starts an empty one when the number changes.
    map: u32,
    redraw: bool,
    edits: Vec<Change>,
}

/// What [`Changes::take`] found besides the edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub map: u32,
    /// Draw the sight, the units and the buildings again from the world, after the edits.
    pub redraw: bool,
}

impl Changes {
    /// A new, empty map for this world. Changes of the one before it are dropped.
    pub fn install(&mut self) {
        self.remove();
        self.installed = true;
        self.map = self.map.wrapping_add(1);
    }
    pub fn remove(&mut self) {
        self.installed = false;
        self.redraw = false;
        self.edits.clear();
    }
    pub fn installed(&self) -> bool {
        self.installed
    }
    pub fn push(&mut self, change: Change) {
        // A redraw reads the world when it runs, later than this change. Counting it as well would count it twice.
        if !self.installed || (self.redraw && change.redrawn()) {
            return;
        }
        if change == Change::Terrain(None) {
            self.edits.retain(|edit| !matches!(edit, Change::Terrain(_)));
        }
        self.edits.push(change);
    }
    pub fn redraw(&mut self) {
        if self.installed && !self.redraw {
            self.redraw = true;
            self.edits.retain(|edit| !edit.redrawn());
        }
    }
    pub fn pending(&self) -> bool {
        self.redraw || !self.edits.is_empty()
    }
    /// Move the pending changes into `edits`, which must be empty: its storage serves the next ones.
    pub fn take(&mut self, edits: &mut Vec<Change>) -> Option<Taken> {
        if !self.pending() {
            return None;
        }
        debug_assert!(edits.is_empty());
        std::mem::swap(&mut self.edits, edits);
        Some(Taken { map: self.map, redraw: std::mem::take(&mut self.redraw) })
    }

    pub(crate) fn count_cell(&mut self, tile: [i32; 2], on: bool) {
        self.push(Change::Sight { tile, on });
    }
}

#[cfg(test)]
mod change_tests {
    use super::*;

    fn sight(x: i32) -> Change {
        Change::Sight { tile: [x, 0], on: true }
    }

    #[test]
    fn only_an_installed_map_collects_changes_and_a_new_one_starts_empty() {
        let mut changes = Changes::default();
        let mut edits = Vec::new();
        changes.push(sight(1));
        changes.redraw();
        assert!(!changes.pending() && changes.take(&mut edits).is_none());
        changes.install();
        changes.push(sight(2));
        assert_eq!(changes.take(&mut edits), Some(Taken { map: 1, redraw: false }));
        assert_eq!(std::mem::take(&mut edits), [sight(2)]);
        assert!(!changes.pending());
        changes.push(sight(3));
        changes.redraw();
        changes.install();
        assert!(changes.installed() && !changes.pending());
        changes.push(sight(4));
        assert_eq!(changes.take(&mut edits), Some(Taken { map: 2, redraw: false }));
        assert_eq!(edits, [sight(4)]);
        changes.push(sight(5));
        changes.remove();
        assert!(!changes.installed() && !changes.pending());
    }

    #[test]
    fn a_redraw_replaces_the_layer_changes_on_both_sides_of_it() {
        let mut changes = Changes::default();
        changes.install();
        let extent = Change::Extent { height: 1, width: 2, size: 3 };
        changes.push(extent.clone());
        changes.push(sight(1));
        changes.push(Change::Battle([1.0, 2.0]));
        changes.redraw();
        changes.push(sight(2));
        changes.push(Change::Flare(None));
        changes.redraw();
        let mut edits = Vec::new();
        assert_eq!(changes.take(&mut edits), Some(Taken { map: 1, redraw: true }));
        assert_eq!(edits, [extent, Change::Battle([1.0, 2.0]), Change::Flare(None)]);
        edits.clear();
        changes.push(sight(3));
        assert_eq!(changes.take(&mut edits), Some(Taken { map: 1, redraw: false }));
    }

    #[test]
    fn the_whole_terrain_replaces_the_pending_rectangles() {
        let mut changes = Changes::default();
        changes.install();
        for area in [None, Some([1, 2, 3, 4]), None, Some([5, 6, 7, 8])] {
            changes.push(Change::Terrain(area));
        }
        let mut edits = Vec::new();
        changes.take(&mut edits);
        assert_eq!(edits, [Change::Terrain(None), Change::Terrain(Some([5, 6, 7, 8]))]);
    }
}

/// The dots of the simulation's units and buildings.
pub mod live {
    use super::*;

    /// A unit's dot, read before the change that moves it.
    pub(crate) struct UnitDot(EeAppMiniMapItem);

    pub(crate) enum Building {
        AddAt(crate::ids::UnitHandle),
        RemoveAt([i32; 2]),
    }

    pub enum Movement {
        Show,
        Hide,
        MoveTo([i32; 2]),
    }

    pub fn move_unit(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: crate::ids::UnitHandle,
        movement: Movement,
        sim_world: &mut crate::World,
    ) {
        if !sim_world.minimap.installed() {
            return;
        }
        if let Some(dot) = crate::units::rec::with_world_unit_in(
            owner,
            unit.raw_u64(),
            |world, _, record| UnitDot::read(world, record),
            sim_world,
        )
        .flatten()
        {
            dot.apply(movement, sim_world);
        }
    }

    impl UnitDot {
        pub(crate) fn read(world: &crate::World, record: &crate::world::Unit) -> Option<Self> {
            EeAppMiniMapItem::read(world, record, Dot::Unit).map(Self)
        }

        pub(crate) fn apply(self, movement: Movement, sim_world: &mut crate::World) {
            let item = self.0;
            let current = [item.x, item.y];
            let (from, to) = match movement {
                Movement::Show => ([OFF_MAP; 2], current),
                Movement::Hide => (current, [OFF_MAP; 2]),
                Movement::MoveTo(to) => (current, to),
            };
            sim_world.minimap.push(Change::Unit { item, from, to });
        }
    }

    /// A building's image, by its class and the tile of the building it shows.
    pub(crate) fn building(
        owner: &dyn crate::world::game_hooks::GameWorld,
        handle: crate::ids::UnitHandle,
        change: Building,
        wall: bool,
        sim_world: &mut crate::World,
    ) {
        if !sim_world.minimap.installed() {
            return;
        }
        let add = matches!(change, Building::AddAt(_));
        use crate::units::rec::{with_unit_and_class_in, UnitKey};
        let Some(image) = crate::units::obj_fields::doppelganger_id(handle.raw_u64()) else {
            return;
        };
        let found = with_unit_and_class_in(
            owner,
            UnitKey::Doppelganger(image),
            |world, unit, class| {
                let at = match change {
                    Building::AddAt(source) => {
                        world.units().get_by_handle(source).map_or([0, 0], |u| [u.rts.mTileX, u.rts.mTileY])
                    }
                    Building::RemoveAt(at) => at,
                };
                Some((EeAppMiniMapItem::from_class(world, unit, class?, Dot::Building(Some(wall)))?, at))
            },
            sim_world,
        );
        if let Some((item, at)) = found.flatten() {
            sim_world.minimap.push(Change::Building { item, at, add });
        }
    }
}
