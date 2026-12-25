//! The civilization being edited in the builder whole: the original `EECBEditableCivilization` (a player's
//! civilization: points left, the upgrades picked here, a name, sent as `EEMCivUpgradesRequested` when applied) and its
//! subclass `EECBCivilizationCreator` (a civilization made in the editor: applied by nothing, always changeable;
//! unlimited with the free camera, its points then counting up as spent). The civilization it edits is the caller's:
//! its costs, purchases, points and name come from the host ([`CivCatalog`], [`CivGame`]).

use std::sync::{Mutex, MutexGuard};

use ee_sim::ids::{CivUpgrade, PlayerId};
use ee_sim::tech::civ::civ_count_in_category;

use crate::civilization::civ_whole::{CivCatalog, CivGame};
use crate::civilization::CivSource;
use crate::ui_runtime::world_form::FormKey;
use ee_base::string_ids::IDS_DEFAULT_CIVILIZATION;

/// Picks and their balance change together. Never hold the lock across host
/// calls, which may ask the builder to format another upgrade.
#[derive(Debug, Default)]
pub(super) struct Choices {
    pub upgrades: Vec<CivUpgrade>,
    pub points: i32,
    name: Vec<u8>,
}

#[derive(Debug)]
pub struct Editable {
    /// Whose civilization is edited (none without a current player: it counts as empty).
    civ: Option<CivSource>,
    /// The player the request names. The creator's is Gaia.
    pub player: PlayerId,
    /// `Some(unlimited)` for the creator.
    pub creator: Option<bool>,
    editor: Option<crate::ui_runtime::world_form::EditorCiv>,
    choices: Mutex<Choices>,
}

impl Editable {
    /// The ctor (`EECBEditableCivilization(civ, player)`: back to the start, then the civilization's name); the
    /// creator's (`EECBCivilizationCreator(civ, unlimited)`: no player of the game, no points when unlimited).
    pub fn new<H: CivGame>(
        h: &mut H,
        civ: Option<CivSource>,
        player: PlayerId,
        creator: Option<bool>,
        sim_world: &ee_sim::World,
    ) -> Self {
        let e = Self {
            civ,
            player,
            creator,
            editor: match civ {
                Some(CivSource::Editor(form)) => crate::ui_runtime::world_form::editor_civ(form),
                _ => None,
            },
            choices: Mutex::default(),
        };
        e.reset_to_start(h, sim_world);
        let name = e.read(|civ| h.civilization_name(civ, sim_world));
        e.choices().name = name;
        if creator == Some(true) {
            e.choices().points = 0;
        }
        e
    }

    /// The current player's civilization, to be edited.
    pub fn of_player<H: CivGame>(h: &mut H, sim_world: &ee_sim::World) -> Self {
        let civ = h.player_civilization(sim_world);
        let player = h.player_id(sim_world);
        Self::new(h, civ, player, None, sim_world)
    }

    /// Whether it is one of the scenario editor's, whose players read their files again after a save.
    pub(super) fn is_of_scenario_editor(&self) -> bool {
        matches!(self.civ, Some(CivSource::Editor(_)))
    }

    /// `f` of the civilization being edited.
    fn read<R: Default>(&self, f: impl FnOnce(CivSource) -> R) -> R {
        self.civ.map(f).unwrap_or_default()
    }

    pub(super) fn retained_editor(&self, form: FormKey) -> Option<crate::ui_runtime::world_form::EditorCiv> {
        if self.civ == Some(CivSource::Editor(form)) {
            self.editor.clone()
        } else {
            None
        }
    }

    pub(super) fn choices(&self) -> MutexGuard<'_, Choices> {
        self.choices.lock().unwrap()
    }

    fn unlimited(&self) -> bool {
        self.creator == Some(true)
    }

    /// `Apply`: the picked upgrades and the name requested (to the server in multiplayer, executed otherwise) when
    /// anything was chosen; the creator applies nothing (true).
    pub fn apply<H: CivGame>(&self, h: &mut H, sim_world: &mut ee_sim::World) -> bool {
        if self.creator.is_some() {
            return true;
        }
        if !self.has_choices(h, sim_world) {
            return false;
        }
        let (name, upgrades) = {
            let picks = self.choices();
            (picks.name.clone(), picks.upgrades.clone())
        };
        h.request_upgrades(self.player, &name, &upgrades, sim_world);
        true
    }

    /// `ComputeCost`: the upgrade's base cost, and its category's extra cost for each one picked.
    fn cost_after<H: CivCatalog>(h: &mut H, upgrade: CivUpgrade, picked: u32, sim_world: &ee_sim::World) -> i32 {
        let extra = h.extra_cost(upgrade, sim_world);
        h.base_cost(upgrade, sim_world).wrapping_add(extra.wrapping_mul(picked as i32))
    }

    /// `GetCost`: the cost given how many of its category are picked.
    pub fn cost<H: CivCatalog>(&self, h: &mut H, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> i32 {
        let picked = self.picked_in_category(h, upgrade, sim_world);
        Self::cost_after(h, upgrade, picked, sim_world)
    }

    /// `GetRefund`: the cost with one fewer of its category picked.
    pub fn refund<H: CivCatalog>(&self, h: &mut H, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> i32 {
        let picked = self.picked_in_category(h, upgrade, sim_world).saturating_sub(1);
        Self::cost_after(h, upgrade, picked, sim_world)
    }

    /// `ResetToStart`: the default name, the civilization's points, nothing picked.
    pub fn reset_to_start<H: CivGame>(&self, h: &mut H, sim_world: &ee_sim::World) {
        let name = h.string(IDS_DEFAULT_CIVILIZATION).text;
        let points = self.read(|civ| h.available_points(civ, sim_world));
        *self.choices() = Choices { name, points, upgrades: Vec::new() };
    }

    /// `PickedInCategory`: the upgrades of its category picked here and owned by the civilization.
    pub fn picked_in_category<H: CivCatalog>(&self, h: &mut H, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> u32 {
        let here = civ_count_in_category(upgrade, &self.choices().upgrades) as u32;
        let owned = civ_count_in_category(upgrade, &self.purchased(h, sim_world)) as u32;
        owned.wrapping_add(here)
    }

    /// `CanChange`: the creator always; in multiplayer an unchanged civilization; else while the current player
    /// plays.
    pub fn can_change<H: CivGame>(&self, h: &mut H, sim_world: &ee_sim::World) -> bool {
        if self.creator.is_some() {
            return true;
        }
        if h.is_multiplayer() {
            self.is_unchanged(h, sim_world)
        } else {
            !h.has_game_result(sim_world)
        }
    }

    /// `GetPointsLeft` (an unsigned long): the unlimited creator's 0.
    pub fn points_left(&self) -> u32 {
        if self.unlimited() {
            0
        } else {
            self.choices().points as u32
        }
    }

    /// `GetMaxPoints`: the civilization's; the unlimited creator's points spent.
    pub fn max_points<H: CivGame>(&self, h: &mut H, sim_world: &ee_sim::World) -> i32 {
        if self.unlimited() {
            self.choices().points
        } else {
            self.read(|civ| h.max_points(civ, sim_world))
        }
    }

    /// `AddUpgrade`: picked and paid when affordable (the unlimited creator: always, its cost counted as spent). There
    /// is no level 0.
    pub fn add_upgrade<H: CivGame>(&self, h: &mut H, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> bool {
        if upgrade.level() == 0 {
            return false;
        }
        // an unsigned long cost against the unsigned points left
        let cost = self.cost(h, upgrade, sim_world);
        let mut picks = self.choices();
        if self.unlimited() {
            picks.points = picks.points.wrapping_add(cost);
        } else if cost as u32 <= picks.points as u32 {
            picks.points = picks.points.wrapping_sub(cost);
        } else {
            return false;
        }
        picks.upgrades.push(upgrade);
        true
    }

    /// `RemoveUpgrade`: a picked upgrade dropped and refunded (the unlimited creator: taken off the points spent).
    pub fn remove_upgrade<H: CivGame>(&self, h: &mut H, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> bool {
        if !self.choices().upgrades.contains(&upgrade) {
            return false;
        }
        let delta = self.refund(h, upgrade, sim_world);
        let mut picks = self.choices();
        let Some(at) = picks.upgrades.iter().position(|&u| u == upgrade) else { return false };
        picks.points =
            if self.unlimited() { picks.points.wrapping_sub(delta) } else { picks.points.wrapping_add(delta) };
        picks.upgrades.remove(at);
        true
    }

    /// `CopyUpgradeIDs`: the picked upgrades, then the civilization's purchased ones.
    pub fn copy_upgrade_ids<H: CivGame>(&self, h: &mut H, sim_world: &ee_sim::World) -> Vec<CivUpgrade> {
        let mut ids = self.choices().upgrades.clone();
        ids.extend(self.civilization_upgrades(h, sim_world));
        ids
    }

    /// `HasChoices`: an upgrade picked or the name changed.
    pub fn has_choices<H: CivGame>(&self, h: &mut H, sim_world: &ee_sim::World) -> bool {
        if !self.choices().upgrades.is_empty() {
            return true;
        }
        let civ_name = self.read(|civ| h.civilization_name(civ, sim_world));
        self.choices().name != civ_name
    }

    /// `GetIsUnchanged`: the civilization's flag.
    pub fn is_unchanged<H: CivGame>(&self, h: &mut H, sim_world: &ee_sim::World) -> bool {
        self.read(|civ| h.is_unchanged(civ, sim_world))
    }

    /// `GetName`.
    pub fn name(&self) -> Vec<u8> {
        self.choices().name.clone()
    }

    /// `SetName`.
    pub fn set_name(&self, name: &[u8]) {
        self.choices().name = name.to_vec();
    }

    /// `GetCivilizationUpgrades`: the civilization's purchased upgrades.
    pub fn civilization_upgrades<H: CivGame>(&self, h: &mut H, sim_world: &ee_sim::World) -> Vec<CivUpgrade> {
        self.purchased(h, sim_world)
    }

    fn purchased<H: CivCatalog>(&self, h: &mut H, sim_world: &ee_sim::World) -> Vec<CivUpgrade> {
        self.read(|civ| h.purchased_upgrades(civ, sim_world))
    }
}
