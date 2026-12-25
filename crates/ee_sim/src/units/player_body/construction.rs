//! A player made, set up and taken away.

use super::*;

/// The two controller types supported by player construction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NewKind {
    Human,
    Computer,
}

pub(super) fn prepare_controller(pl: &mut crate::world::Player, kind: NewKind) {
    pl.objects.computer_player = None;
    pl.objects.human_player = None;
    if kind == NewKind::Human {
        pl.kind.kind = super::super::player_kind::EeUnitsPlayerKindTag::Human;
        pl.names.human_name.assign_str("");
        pl.objects.human_player = pl.key();
    }
}

/// The viewed-unit fields, list containers and group queues belong to the
/// allocation before it becomes visible, including during reset callbacks.
pub(super) struct RegisterPlayer(pub(super) Box<crate::world::Player>);

impl RegisterPlayer {
    pub(super) fn install(self, w: &mut crate::World) -> PlayerHandle {
        let mut player = self.0;
        player.events = super::super::player_events::EeUnitsPlayerEventList::new(w);
        player.objects.viewed_unit = None;
        player.objects.selected_viewed_unit = None;
        reset_queues(&mut player);
        player.lists = Some(Box::default());
        player.group_lists = Some(go::EeUnitsPlayerGroups::default());
        w.register_unplaced_player(player)
    }
}

/// Initial game options. Loaded players retain the values read from their save instead.
pub struct StartingResources {
    pub citizens: i32,
    pub civ_points: Option<u32>,
    pub caps: [i32; 5],
}

/// Stage a game-state player without replacing a still-installed player in the same slot.
pub struct StagePlayer {
    pub index: usize,
    pub handle: PlayerHandle,
    pub initial: Option<StartingResources>,
}

impl StagePlayer {
    pub fn stage(self, world: &mut crate::World) {
        // A previous game may still occupy this slot. Always initialize the
        // exact new allocation, independently of which player is visible.
        if let Some(initial) = self.initial {
            let player = world.player_by_handle_mut(self.handle).expect("new player registered before staging");
            if let Some(points) = initial.civ_points {
                player.civilization.max_points = points;
                player.civilization.available_points = points;
            }
            player.fields.max_starting_citizens = initial.citizens;
            player.saved.resource_caps[2..].copy_from_slice(&initial.caps);
        }
        if let Some(id) = crate::ids::PlayerId::from_index(self.index) {
            world.stage_player(id, self.handle);
        }
    }
}

/// Normal game and replacement players rebind their tree. Editor-created
/// players instead retain the binding from their named constructor.
#[derive(Clone, Copy)]
pub enum TreeBinding {
    Keep,
    Bind,
}

/// Publish a new RTS slot or rebind an unchanged player to its technology tree.
pub struct InstallPlayer {
    pub slot: Option<crate::ids::PlayerId>,
    pub handle: Option<PlayerHandle>,
    pub binding: TreeBinding,
}

impl InstallPlayer {
    /// Keep the returned allocation alive until the caller has released the world borrow.
    pub fn install(
        self,
        world: &mut crate::World,
    ) -> (Option<Box<crate::world::Player>>, Option<crate::ids::TechTreeId>) {
        // None rebinds an unchanged RTS slot without replacing its owner.
        let old = self.slot.and_then(|slot| match self.handle {
            None => world.take_player(slot),
            Some(player) => world.install_player_from_handle(slot, player),
        });
        if matches!(self.binding, TreeBinding::Keep) {
            return (old, None);
        }
        let slot = world.player_id_of_addr(self.handle).expect("installed technology owner");
        let player = world.player(slot).expect("technology owner occupies a slot");
        let tree = TreeOwner::of(player).bind(world);
        (old, Some(tree))
    }
}

struct TreeOwner {
    tree: crate::ids::TechTreeId,
    player: Option<PlayerHandle>,
    index: i32,
}

impl TreeOwner {
    fn of(player: &crate::world::Player) -> Self {
        Self {
            tree: player.objects.technologies.expect("player has a technology tree"),
            player: player.key(),
            index: player.raw_id() as i32,
        }
    }

    fn bind(self, world: &mut crate::World) -> crate::ids::TechTreeId {
        let record = world.tech_mut().tree_fields_mut(self.tree);
        record.player = self.player;
        record.player_index = self.index;
        self.tree
    }
}

pub(super) enum ResetTarget {
    Controller(NewKind),
    Economy,
}

/// Runs after Reset or the global tree copy returns. Neither external call
/// can retain a borrow of the player or of the old tree.
pub(super) struct FinishReset {
    pub(super) handle: PlayerHandle,
    pub(super) target: ResetTarget,
    pub(super) bind_tree: bool,
}

impl FinishReset {
    pub(super) fn finish(self, world: &mut crate::World) {
        let Some(player) = world.player_by_handle_mut(self.handle) else {
            assert!(matches!(self.target, ResetTarget::Economy), "registered player");
            return;
        };
        // SetPlayer immediately overwrote SetPlayerIndex with the actual
        // player ID. No callback observed the intermediate assignment.
        let owner = self.bind_tree.then(|| TreeOwner::of(player));
        match self.target {
            ResetTarget::Controller(kind) => prepare_controller(player, kind),
            ResetTarget::Economy => {
                player.fields.bb44 = false;
                player.fields.population_limit_bonus = 0;
                player.fields.tribute_fee = super::super::player::EE_UNITS_PLAYER_TRIBUTE_FEE;
            }
        }
        if let Some(owner) = owner {
            owner.bind(world);
        }
    }
}

/// The database copy can replace the tree. Bind the current one only
/// after that callback returns.
pub(in crate::units) fn finish_editor_reset(world: &mut crate::World, player: PlayerHandle) {
    FinishReset { handle: player, target: ResetTarget::Economy, bind_tree: true }.finish(world);
}

pub(super) enum RetireAssets {
    Tree,
    Unlink,
    Traffic(super::super::atc::RetireTraffic),
    Upgrades,
}

pub(super) enum ReleaseAsset {
    Tree(crate::ids::TechTreeId),
    Airport(super::super::atc::AirportRelease),
}

impl RetireAssets {
    /// Keep the tree linked during deletion. The last airport release ends with the class upgrades.
    pub(super) fn advance(&mut self, world: &mut crate::World, player: PlayerHandle) -> Option<ReleaseAsset> {
        loop {
            match self {
                Self::Tree => {
                    *self = Self::Unlink;
                    if let Some(tree) = world.player_by_handle(player).and_then(|p| p.objects.technologies) {
                        return Some(ReleaseAsset::Tree(tree));
                    }
                }
                Self::Unlink => {
                    if let Some(pl) = world.player_by_handle_mut(player) {
                        pl.objects.technologies = None;
                    }
                    *self = Self::Traffic(super::super::atc::RetireTraffic::new(player));
                }
                Self::Traffic(cursor) => {
                    if let Some(airport) = cursor.advance(world) {
                        return Some(ReleaseAsset::Airport(airport));
                    }
                    *self = Self::Upgrades;
                }
                Self::Upgrades => {
                    let end = world.unit_classes().len();
                    if let Some(pl) = world.player_by_handle_mut(player) {
                        for upgrade in std::mem::take(&mut pl.objects.upgrades).into_iter().take(end) {
                            drop(world.remove_upgrade(upgrade));
                        }
                    }
                    return None;
                }
            }
        }
    }
}

pub(super) struct RetirePlayer(pub(super) PlayerHandle);

impl RetirePlayer {
    pub(super) fn detach(self, w: &mut crate::World) -> Option<Box<crate::world::Player>> {
        let mut player = super::super::us_fill::detach_player(w, self.0)?;
        reset_queues(&mut player);
        player.lists = None;
        player.group_lists = None;
        player.events.shutdown(w);
        Some(player)
    }
}
