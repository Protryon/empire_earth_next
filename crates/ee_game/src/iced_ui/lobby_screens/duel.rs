//! Shared desktop and browser setup for a multiplayer random map. The
//! service carries the ordinary lobby fields, never the generated map.
use super::super::{
    lobby_staging::{self as ws, Action},
    random_map::{
        self as setup,
        selection::{Defaults, Guest, NewGame},
    },
};
use crate::lobby::setup::{Choice, Flag};
use ee_lobby_api::{GameMode, Id, Identity, Launch, Slot, SlotKind, Staging};
use ee_match_api::catalog::Catalog;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub identity: Identity,
    form: setup::Snapshot,
    pub network_ais: Vec<(u32, ws::ComputerAi)>,
    pub colors: [[u8; 3]; 16],
}

impl Profile {
    pub fn new(catalog: Catalog) -> Result<Arc<Self>, String> {
        let identity = crate::identity::multiplayer(catalog.data_id(), 0);
        let setup: Defaults = serde_json::from_value(catalog.setup).map_err(|e| e.to_string())?;
        if !setup.validate() {
            return Err("Invalid random map settings".into());
        }
        Ok(Arc::new(Self { identity, form: setup.snapshot, colors: setup.colors, network_ais: setup.network_ais }))
    }

    pub fn maps(&self) -> Vec<String> {
        self.form.option(Choice::MapType).expect("validated game options").options.clone()
    }

    fn selection(&self, room: &Staging, humans: &[&Slot]) -> Option<NewGame> {
        let options = super::protocol::room_settings(room, None);
        let mut form = self.form.clone();
        let start = options.starting_epoch_idx;
        let epochs = form.option(Choice::EpochStart)?.options.len().checked_sub(1)?;
        // The room uses absolute epochs. The setup menu lists only valid endings.
        let first = crate::lobby::setup::first_end_epoch(start as u32, epochs as u32) as usize;
        let limit = ws::unit_limit_index(options.unit_limit);
        if ws::unit_limit_from_index(limit) != options.unit_limit {
            return None;
        }
        for (choice, index) in [
            (Choice::MapType, options.map_type_idx),
            (Choice::MapSize, options.map_size_idx),
            (Choice::EpochStart, start),
            (Choice::EpochEnd, options.ending_epoch_idx.checked_sub(first)?),
            (Choice::UnitLimit, limit),
            (Choice::Variant, options.variant_idx),
            (Choice::Resources, options.resources_idx),
            (Choice::Difficulty, options.difficulty_idx),
            (Choice::Wonders, options.wonders_idx),
            (Choice::Speed, options.game_speed_idx),
        ] {
            form.select_line(choice, index as u32)?;
        }
        for (spec, check) in setup::OPTION_CHECKS.iter().zip(&mut form.checks) {
            check.checked = match spec.flag {
                Flag::RevealMap => options.reveal_map,
                Flag::CustomCivs => options.custom_civs_allowed,
                Flag::LockTeams => options.lock_teams,
                Flag::LockSpeed => options.lock_speed,
                Flag::CheatCodes => false,
            };
        }

        // Match the server's relay order, then append computers. Open and
        // closed room slots never create extra players when the form is applied.
        let mut selection = form.selection(0);
        for player in &mut selection.players[1..] {
            player.line = 2;
        }
        let mut guests = Vec::new();
        let mut used = [false; ws::MAX_PLAYER_SLOTS];
        let mut computer_difficulties = vec![None; ws::MAX_PLAYER_SLOTS];
        let mut computer_colors = vec![None; ws::MAX_PLAYER_SLOTS];
        let computers = room.slots.iter().filter(|s| s.kind == SlotKind::Computer);
        for (i, slot) in humans.iter().copied().chain(computers).enumerate() {
            let player = selection.players.get_mut(i)?;
            if i > 0 {
                player.line = 1;
            }
            player.team = u32::from(slot.team);
            player.citizens = u32::from(slot.starting_citizens.unwrap_or(ws::PlayerSlot::open(slot.index).citizens));
            if slot.kind == SlotKind::Computer {
                let number = u32::from(slot.computer_engine.unwrap_or(0));
                player.engine = match self.network_ais.iter().find(|(_, ai)| ai.engine.number() == number) {
                    Some((index, ai)) if slot.computer_difficulty.is_none_or(|d| ai.difficulties.contains(&d)) => {
                        *index
                    }
                    None if number == 0 && slot.computer_difficulty.is_none() => 0,
                    _ => return None,
                };
                computer_difficulties[i] = slot.computer_difficulty;
                computer_colors[i] = Some(slot.color.unwrap_or(slot.index));
            } else {
                let color = u32::from(slot.color.unwrap_or(slot.index));
                if std::mem::replace(used.get_mut(color as usize)?, true) {
                    return None;
                }
                let name = slot.user.as_ref()?.name.clone();
                if i == 0 {
                    selection.name = name;
                    selection.color = color;
                } else {
                    guests.push(Guest { name, color });
                }
            }
        }
        let seed = ee_match_api::duel::seed(room.game.id.as_str());
        Some(NewGame { selection, seed, guests, computer_difficulties, computer_colors })
    }

    /// A different build, content pack or mod configuration must never
    /// silently fall back to the desktop game protocol.
    pub fn seat<'a>(
        &self,
        staging: &'a Staging,
        launch: &Launch,
        me: Option<&Id>,
    ) -> Result<(NewGame, &'a str), &'static str> {
        let seat = usize::from(launch.peer);
        let settings = &staging.settings;
        let mut humans: Vec<_> = staging.slots.iter().filter(|s| s.kind == SlotKind::Human).collect();
        // The host receives peer zero, then the remaining members in slot order.
        humans.sort_by_key(|s| s.user.as_ref().is_none_or(|u| u.id != staging.game.host.id));
        if !(2..=ws::MAX_PLAYER_SLOTS).contains(&humans.len())
            || me.is_none()
            || staging.game.id != launch.game_id
            || usize::from(staging.game.max_players) > ws::MAX_PLAYER_SLOTS
            || staging.game.identity.as_ref() != Some(&self.identity)
            || staging.slots.iter().any(|s| {
                s.user.is_some() != (s.kind == SlotKind::Human)
                    || (matches!(s.kind, SlotKind::Human | SlotKind::Computer) && s.index >= staging.game.max_players)
            })
            || humans[0].user.as_ref().map(|p| &p.id) != Some(&staging.game.host.id)
            || humans.get(seat).and_then(|s| s.user.as_ref()).map(|p| &p.id) != me
            || settings.file.is_some()
            || settings.file_name.is_some()
            || settings.mode != Some(GameMode::RandomMap)
        {
            return Err("Incompatible game seats or rules");
        }
        let start = self.selection(staging, &humans).ok_or("Invalid random map settings")?;
        let title = if humans.len() == 2 {
            &humans[1 - seat].user.as_ref().ok_or("Missing other player")?.name
        } else {
            &staging.game.name
        };
        Ok((start, title))
    }
}

pub fn is_duel(id: &Identity) -> bool {
    id.data.split_once(':').is_some_and(|(rules, _)| rules == ee_match_api::duel::RULES)
}

/// Crossplay runs the shared random-map rules and AI catalog.
pub fn allowed(action: &Action) -> bool {
    matches!(
        action,
        Action::LaunchGame
            | Action::SetReady(_)
            | Action::SetMapType(_)
            | Action::SetGameMode(ws::GameMode::RandomMap)
            | Action::SetMapSize(_)
            | Action::SetEpochRange { .. }
            | Action::SetResources(_)
            | Action::SetVariant(_)
            | Action::SetDifficulty(_)
            | Action::SetGameSpeed(_)
            | Action::SetUnitLimit(_)
            | Action::SetWonders(_)
            | Action::SetFlag { name: "lock_speed" | "lock_teams" | "reveal_map" | "custom_civs_allowed", .. }
            | Action::SetSlotKind { slot: 1..=15, .. }
            | Action::SetSlotTeam { slot: 0..=15, .. }
            | Action::SetSlotColor { slot: 0..=15, .. }
            | Action::SetSlotCitizens { slot: 0..=15, .. }
            | Action::KickPlayer { .. }
            | Action::SendChat(_)
            | Action::SendTeamChat(_)
            | Action::ClearChat { .. }
            | Action::SendWhisper { .. }
            | Action::LeaveGame
            | Action::Logout
            | Action::SelectTab(_)
            | Action::Browse(_)
    )
}

pub fn choose<'a>(
    primary: Option<&'a Identity>,
    duel: Option<&'a Profile>,
    host: Option<&Identity>,
) -> Option<&'a Identity> {
    if host.is_some_and(is_duel) && primary.is_some_and(|id| id.mods.is_none()) {
        if let Some(profile) = duel {
            return Some(&profile.identity);
        }
    }
    primary
}
