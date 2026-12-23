//! Native player areas are decoded before the continent serial table. The
//! player buckets used to repair herd members become available later.
use super::{super::NativeRoster, NativePlayerState, NativePlayers};
use crate::{
    cp::herd_world,
    ids::HerdHandle,
    units::{player_lists::PlayerList, town_split},
    World,
};

pub(super) fn stage_areas(
    world: &mut World,
    pending: &NativePlayers,
    roster: &NativeRoster,
) -> Result<(), &'static str> {
    let towns = &roster.towns;
    if !towns.areas || towns.counter < 0 || towns.players.keys().any(|&id| id as usize >= pending.players.len()) {
        return Err("invalid native town roster");
    }
    for (state, _) in &pending.players {
        let id = state.staged.player.player;
        let handle = world.player_key(id).ok_or("missing native area player")?;
        let lists = world.player(id).and_then(|p| p.lists.as_deref()).ok_or("missing native area lists")?;
        if !lists[PlayerList::Towns].is_empty() || !lists[PlayerList::Herds].is_empty() {
            return Err("occupied native area lists");
        }
        if let Some(rows) = towns.players.get(&u32::from(id.raw())) {
            town_split::stage_native(world, handle, rows)?;
        }
        for herd in &state.herds {
            if herd.mPlayer != u64::from(id.raw()) {
                return Err("invalid native herd owner");
            }
            let area = herd_world::stage_native(world, herd)?;
            world.player_mut(id).unwrap().lists.as_mut().unwrap()[PlayerList::Herds].push(area.raw_u64());
        }
    }
    // EEApplySavedTowns restores the more specific town counter after
    // the world settings. The herd counter stays as read from settings.
    world.area_ids.town = towns.counter;
    Ok(())
}

impl NativePlayerState {
    fn staged_herds(&self, world: &World) -> Result<Vec<HerdHandle>, &'static str> {
        let id = self.staged.player.player;
        let player = world.player(id).ok_or("missing native herd owner")?;
        let handles = &player.lists.as_deref().ok_or("missing native herd list")?[PlayerList::Herds];
        // A players-only candidate has no terrain or area serials yet.
        if !handles.is_empty() && handles.len() != self.herds.len() {
            return Err("incomplete native herd list");
        }
        handles.iter().map(|&herd| HerdHandle::from_u64(herd).ok_or("missing native herd")).collect()
    }

    pub(super) fn link_herds(&self, world: &mut World) -> Result<(), &'static str> {
        for handle in self.staged_herds(world)?.into_iter().rev() {
            herd_world::link_native(world, handle)?;
        }
        Ok(())
    }
}

impl super::NativeSetup {
    pub(super) fn elect_herd_leaders(&mut self) -> Result<(), &'static str> {
        for (state, _) in &self.pending.players {
            for handle in state.staged_herds(&self.world)?.into_iter().rev() {
                herd_world::elect_native_leader(&mut self.world, handle)?;
            }
        }
        Ok(())
    }
}
