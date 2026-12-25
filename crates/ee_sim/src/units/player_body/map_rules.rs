//! What a map forbids to a player.

use super::*;

/// Apply technology restrictions until a local Ctrl+D binding must change.
/// The next call observes any changes made by the shortcut handler.
pub struct MapRestrictions {
    pub(super) player: PlayerHandle,
    pub(super) step: DockStep,
}

pub(super) enum DockStep {
    Clear,
    Water,
    Space,
    Done,
}

pub(in crate::units) trait MapRules {
    fn is_local(&mut self, player: PlayerHandle) -> bool;
    fn restrict_docks(&mut self, player: PlayerHandle, dock: Dock) -> bool;
}

impl MapRules for crate::World {
    fn is_local(&mut self, player: PlayerHandle) -> bool {
        let participant = self.player_by_handle(player).map(crate::world::PlayerView::from_player);
        let publication = crate::world::view::WorldPublication::for_player(participant);
        publication.view_in(self).and_then(|view| view.current_player_key()) == Some(player)
    }
    fn restrict_docks(&mut self, player: PlayerHandle, dock: Dock) -> bool {
        let forbidden = super::super::rec::order_map(self).is_some_and(|map| match dock {
            Dock::Water => map.fields().get().map_characteristics.has_any(MapCharacteristics::WATERLESS),
            Dock::Space => !map.as_map().terrain.is_space_map(),
        });
        if forbidden {
            if let Some(tree) = self.player_by_handle(player).and_then(|p| p.objects.technologies) {
                for tech in dock.technologies() {
                    // A scenario may supply a partial tree, and a mod may leave the space docks out.
                    if let Some(node) = self.tech().tree_get(tree, tech) {
                        self.tech_mut().fields_mut(node).is_allowed = false;
                    }
                }
            }
        }
        forbidden
    }
}

impl MapRestrictions {
    pub fn new(player: PlayerHandle) -> Self {
        Self { player, step: DockStep::Clear }
    }
    pub fn advance(&mut self, world: &mut crate::World) -> std::ops::ControlFlow<Option<ClassId>> {
        self.apply(world)
    }

    pub(in crate::units) fn apply(&mut self, rules: &mut impl MapRules) -> std::ops::ControlFlow<Option<ClassId>> {
        use std::ops::ControlFlow::{Break, Continue};
        loop {
            let dock = match self.step {
                DockStep::Clear => {
                    self.step = DockStep::Water;
                    if rules.is_local(self.player) {
                        return Break(None);
                    }
                    continue;
                }
                DockStep::Water => {
                    self.step = DockStep::Space;
                    Dock::Water
                }
                DockStep::Space => {
                    self.step = DockStep::Done;
                    Dock::Space
                }
                DockStep::Done => return Continue(()),
            };
            if !rules.restrict_docks(self.player, dock) && rules.is_local(self.player) {
                return Break(Some(match dock {
                    Dock::Water => known::unit::B_DOCK,
                    Dock::Space => known::unit::B_SPACE_DOCK,
                }));
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::units) enum Dock {
    Water,
    Space,
}

impl Dock {
    pub(in crate::units) fn technologies(self) -> [TechnologyId; 4] {
        match self {
            Self::Water => WATER_TECHS,
            Self::Space => SPACE_TECHS,
        }
    }
}

pub(super) fn restore_town_techs(world: &mut crate::World, player: PlayerHandle) {
    let Some(pl) = world.player_by_handle(player) else { return };
    if pl.objects.technologies.is_some() {
        repair_town_techs(world, player).expect("the tree's town tech nodes");
    }
}

/// Resolve the three nodes before changing permissions so a partial
/// standalone catalog can fail without modifying any technology.
pub(in crate::units) fn repair_town_techs(world: &mut crate::World, player: PlayerHandle) -> Option<()> {
    let pl = world.player_by_handle(player)?;
    let tree = pl.objects.technologies?;
    let capitols = pl.saved.num_capitols;
    let tech = world.tech_mut();
    let capitol = tech.tree_get(tree, known::tech::B_CAPITOL)?;
    let settlement = tech.tree_get(tree, known::tech::B_SETTLEMENT)?;
    let town = tech.tree_get(tree, known::tech::B_TOWN_CENTER)?;
    tech.fields_mut(capitol).is_allowed = capitols == 0;
    let obsolete = tech.is_obsolete(settlement);
    if !obsolete {
        tech.fields_mut(settlement).is_allowed = capitols > 0;
    }
    tech.fields_mut(town).is_allowed = obsolete && capitols > 0;
    Some(())
}
