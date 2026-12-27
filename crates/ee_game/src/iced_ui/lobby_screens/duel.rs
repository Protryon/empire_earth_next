//! Shared desktop and browser setup for a two-human random map. The
//! service carries the ordinary lobby fields, never the generated map.
use super::super::{
    lobby_staging::{self as ws, Action},
    random_map::{
        self as setup,
        selection::{Defaults, Guest, NewGame},
    },
};
use crate::lobby::setup::{Choice, Flag};
use ee_lobby_api::{GameMode, Id, Identity, Launch, SlotKind, Staging};
use ee_match_api::catalog::Catalog;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub identity: Identity,
    form: setup::Snapshot,
    pub colors: [[u8; 3]; 16],
}

impl Profile {
    pub fn new(catalog: Catalog) -> Result<Arc<Self>, String> {
        let identity = crate::identity::multiplayer(catalog.data_id(), 0);
        let setup: Defaults = serde_json::from_value(catalog.setup).map_err(|e| e.to_string())?;
        if !setup.validate() {
            return Err("Invalid random map settings".into());
        }
        Ok(Arc::new(Self { identity, form: setup.snapshot, colors: setup.colors }))
    }

    pub fn maps(&self) -> Vec<String> {
        self.form.option(Choice::MapType).expect("validated game options").options.clone()
    }

    fn selection(&self, room: &Staging) -> Option<NewGame> {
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

        let color = |i: usize| u32::from(room.slots[i].color.unwrap_or(room.slots[i].index));
        if color(0) == color(1) || [0, 1].iter().any(|&i| color(i) as usize >= self.colors.len()) {
            return None;
        }
        let mut selection = form.selection(color(0));
        selection.name.clone_from(&room.slots[0].user.as_ref()?.name);
        for (i, slot) in room.slots.iter().take(2).enumerate() {
            let player = &mut selection.players[i];
            player.team = u32::from(slot.team);
            player.citizens = u32::from(slot.starting_citizens.unwrap_or(ws::PlayerSlot::open(slot.index).citizens));
        }
        let guest = Guest { name: room.slots[1].user.as_ref()?.name.clone(), color: color(1) };
        let seed = ee_match_api::duel::seed(room.game.id.as_str());
        Some(NewGame { selection, seed, guest: Some(guest) })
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
        if seat > 1
            || me.is_none()
            || staging.game.id != launch.game_id
            || staging.game.max_players != 2
            || staging.game.identity.as_ref() != Some(&self.identity)
            || staging.slots.iter().filter(|s| s.user.is_some()).count() != 2
            || staging
                .slots
                .iter()
                .take(2)
                .enumerate()
                .any(|(i, s)| s.kind != SlotKind::Human || usize::from(s.index) != i)
            || staging.slots.first().and_then(|s| s.user.as_ref()).map(|p| &p.id) != Some(&staging.game.host.id)
            || staging.slots.get(seat).and_then(|s| s.user.as_ref()).map(|p| &p.id) != me
            || settings.file.is_some()
            || settings.file_name.is_some()
            || settings.mode != Some(GameMode::RandomMap)
            || staging.slots.iter().skip(2).any(|s| s.kind == SlotKind::Computer)
        {
            return Err("Incompatible game seats or rules");
        }
        let opponent = staging.slots.get(1 - seat).and_then(|s| s.user.as_ref()).ok_or("Missing other player")?;
        let start = self.selection(staging).ok_or("Invalid random map settings")?;
        Ok((start, &opponent.name))
    }
}

pub fn is_duel(id: &Identity) -> bool {
    id.data.split_once(':').is_some_and(|(rules, _)| rules == ee_match_api::duel::RULES)
}

/// Games run the normal random-map rules with one human in each seat.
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
            | Action::SetSlotTeam { slot: 0..=1, .. }
            | Action::SetSlotColor { slot: 0..=1, .. }
            | Action::SetSlotCitizens { slot: 0..=1, .. }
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
