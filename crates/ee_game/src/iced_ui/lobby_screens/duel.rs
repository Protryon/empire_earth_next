//! The two-human starts served with the game. Both front ends use the same
//! lobby settings and check the same seats before opening the game's relay.
use super::super::lobby_staging::Action;
use ee_lobby_api::{GameMode, GameSettings, Id, Identity, Launch, SlotKind, Staging};
use ee_web_api::catalog::{Catalog, Opening};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub identity: Identity,
    pub catalog: Catalog,
    pub maps: Vec<String>,
}

impl Profile {
    pub fn new(catalog: Catalog) -> Arc<Self> {
        Arc::new(Self {
            maps: catalog.map_names(),
            identity: crate::identity::multiplayer(catalog.data_id(), 0),
            catalog,
        })
    }

    /// A different build, content pack or mod configuration must never
    /// silently fall back to the desktop game protocol.
    pub fn seat<'a>(
        &'a self,
        staging: &'a Staging,
        launch: &Launch,
        me: Option<&Id>,
    ) -> Result<(&'a Opening, &'a str), &'static str> {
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
            || settings.end_epoch != Some(14)
        {
            return Err("Incompatible game seats or rules");
        }
        let opponent = staging.slots.get(1 - seat).and_then(|s| s.user.as_ref()).ok_or("Missing other player")?;
        let start = self
            .catalog
            .opening(
                usize::from(settings.map_type.ok_or("Missing map")?),
                usize::from(settings.start_epoch.ok_or("Missing epoch")?),
            )
            .ok_or("Unknown opening")?;
        Ok((start, &opponent.name))
    }
}

pub fn is_duel(id: &Identity) -> bool {
    id.data.split_once(':').is_some_and(|(rules, _)| rules == ee_web_api::duel::RULES)
}

pub fn settings() -> GameSettings {
    GameSettings {
        mode: Some(GameMode::RandomMap),
        map_type: Some(0),
        map_size: Some(0),
        start_epoch: Some(0),
        end_epoch: Some(14),
        speed: Some(2),
        unit_limit: Some(0),
        ..Default::default()
    }
}

/// All other options are already fixed by the selected opening.
pub fn allowed(action: &Action) -> bool {
    matches!(
        action,
        Action::LaunchGame
            | Action::SetReady(_)
            | Action::SetMapType(_)
            | Action::SetEpochRange { end: 14, .. }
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
