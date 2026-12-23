//! The Units tab's wall and gate tools: what a class of the list places, and the tiles a wall covers.

use ee_base::math::types::Ge2DPoint;
use ee_sim::ids::PlayerId;
use ee_sim::world::UnitClass;

/// The shell's build tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildTool {
    Wall,
    Gate,
}

/// What is being placed: a unit, a wall (its tech node is a wall's), a gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placing {
    Unit,
    Wall,
    Gate,
}

/// A class of the list for a player: whether the player may place it, and as what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceChoice {
    /// None for a slot without a player.
    pub player: Option<PlayerId>,
    pub placeable: bool,
    pub kind: Placing,
}

pub(crate) fn is_gate(class: &UnitClass) -> bool {
    class.fields.mCategory == ee_sim::unit_ids::EEUnitCategory::kUnitCategoryGate as u32
}

pub(crate) fn place_choice(player: Option<PlayerId>, class: Option<&UnitClass>, wall: bool) -> PlaceChoice {
    let placeable = class.is_some_and(|class| match player.map(PlayerId::index) {
        None => false,
        Some(0) => class.fields.mIsGaiaPlaceable,
        Some(_) => class.fields.mIsPlayerPlaceable,
    });
    let kind = if wall {
        Placing::Wall
    } else if class.is_some_and(is_gate) {
        Placing::Gate
    } else {
        Placing::Unit
    };
    PlaceChoice { player, placeable, kind }
}

/// The tiles of the wall's preview: the one under the mouse, or all from the wall's start to it.
pub(crate) fn wall_tiles(start: Option<Ge2DPoint>, [x, y]: [i32; 2]) -> Vec<[i32; 2]> {
    let mouse = Ge2DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5 };
    let mut tiles = Vec::new();
    match start {
        None => tiles.push([mouse.x as i32, mouse.y as i32]),
        Some(start) => start.interpolate_to(mouse, 1.0, |at| tiles.push([at.x as i32, at.y as i32])),
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wall_preview_walks_from_the_start_to_the_mouse() {
        let start = Ge2DPoint { x: 3.0, y: 4.0 };
        let tiles = wall_tiles(Some(start), [6, 4]);
        let mut want = Vec::new();
        start.interpolate_to(Ge2DPoint { x: 6.5, y: 4.5 }, 1.0, |q| want.push([q.x as i32, q.y as i32]));
        assert_eq!(tiles, want);
        assert_eq!(tiles.last(), Some(&[6, 4]));
        assert_eq!(wall_tiles(None, [2, 9]), [[2, 9]]);
    }

    #[test]
    fn gate_category_and_placement_permissions_are_independent() {
        let mut class = UnitClass::new();
        class.fields.mCategory = ee_sim::unit_ids::EEUnitCategory::kUnitCategoryGate as u32;
        class.fields.mIsGaiaPlaceable = false;
        class.fields.mIsPlayerPlaceable = true;
        let choice = |player, placeable, kind| PlaceChoice { player, placeable, kind };
        let (gaia, player) = (PlayerId::new(0), PlayerId::new(2));
        assert_eq!(place_choice(player, Some(&class), false), choice(player, true, Placing::Gate));
        assert_eq!(place_choice(gaia, Some(&class), false), choice(gaia, false, Placing::Gate));
        assert_eq!(place_choice(None, Some(&class), false), choice(None, false, Placing::Gate));
        // The tech node makes a wall whatever the class is.
        assert_eq!(place_choice(player, Some(&class), true), choice(player, true, Placing::Wall));
        class.fields.mCategory = ee_sim::unit_ids::EEUnitCategory::kUnitCategoryResource as u32;
        class.fields.mIsGaiaPlaceable = true;
        class.fields.mIsPlayerPlaceable = false;
        assert_eq!(place_choice(gaia, Some(&class), false), choice(gaia, true, Placing::Unit));
        assert_eq!(place_choice(player, Some(&class), false), choice(player, false, Placing::Unit));
        assert_eq!(place_choice(player, None, false), choice(player, false, Placing::Unit));
    }
}
