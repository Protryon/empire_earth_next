//! Shared by match checkpoints and game saves. EENU holds remembered enemies
//! and the next scan time. Save the current layers too, since enemies can
//! move or change upgrades between a scan and the next strategy step.

use super::{installed_danger_size, CpHandle, DANGER_CELL};
use crate::{ids::PlayerId, World};

const MAGIC: &[u8] = b"EADG\x01";

fn dimensions((w, h): (i32, i32)) -> (i32, i32) {
    ((w + DANGER_CELL - 1) / DANGER_CELL, (h + DANGER_CELL - 1) / DANGER_CELL)
}

// The regular game samples the square tile grid. While restoring players,
// the path manager may still be missing or refer to the previous match.
// Mesh width and height describe the playable diamond inside that grid.
fn game_dimensions(world: &World) -> (i32, i32) {
    let side = world.map().map_or(0, |map| map.rts.mSize);
    dimensions(super::checked_danger_size(world, (side, side)))
}

/// Empty layers retain the ordinary EENU encoding, including no-map matches.
pub fn save(world: &World, slot: PlayerId) -> Option<Vec<u8>> {
    let player = world.player(slot).filter(|p| p.raw_id() == u32::from(slot.raw()))?;
    let state = player.computer()?.objects.units_state(world)?;
    with_layers(dimensions(installed_danger_size(world)), state, state.save())
}

/// A game can save a computer with no Lua state. Keep its block empty.
pub fn save_player(owner: &dyn crate::world::game_hooks::GameWorld, world: &World, me: CpHandle) -> Option<Vec<u8>> {
    let mut units = Vec::new();
    super::units_save(owner, me, &mut units, world);
    if units.is_empty() {
        return Some(units);
    }
    with_layers(game_dimensions(world), me.units_in(world)?, units)
}

fn with_layers((width, height): (i32, i32), state: &super::UnitsState, units: Vec<u8>) -> Option<Vec<u8>> {
    if state.danger_w == 0 && state.danger_h == 0 {
        return Some(units);
    }
    if (state.danger_w, state.danger_h) != (width, height) {
        return None;
    }
    let mut bytes = MAGIC.to_vec();
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    for layer in [&state.threat, &state.lost, &state.influence] {
        if layer.len() != (width as usize).checked_mul(height as usize)? {
            return None;
        }
        for value in layer {
            bytes.extend(value.to_le_bytes());
        }
    }
    bytes.extend(units);
    Some(bytes)
}

/// Validate the entire terrain-dependent prefix and legacy block before
/// changing the seat. Never import handles from the original arena.
pub fn restore(world: &mut World, slot: PlayerId, bytes: &[u8]) -> bool {
    let Some(player) = world.player(slot).filter(|p| p.raw_id() == u32::from(slot.raw()) && p.computer().is_some())
    else {
        return false;
    };
    restore_layers(world, CpHandle::from(player.as_handle()), bytes, dimensions(installed_danger_size(world)))
}

/// The game restores computer players before assigning their slots.
/// Older saves and unsampled seats have just the EENU block.
pub fn restore_player(world: &mut World, me: CpHandle, bytes: &[u8]) -> bool {
    if world.player_by_handle(me.player_handle()).and_then(|p| p.computer()).is_none() {
        return false;
    }
    restore_layers(world, me, bytes, game_dimensions(world))
}

fn restore_layers(world: &mut World, me: CpHandle, bytes: &[u8], (w, h): (i32, i32)) -> bool {
    let Some(payload) = bytes.strip_prefix(MAGIC) else {
        return !bytes.is_empty() && super::units_load(world, me, bytes);
    };
    if w <= 0 || h <= 0 {
        return false;
    }
    let Some(payload) = payload.strip_prefix(&w.to_le_bytes()).and_then(|p| p.strip_prefix(&h.to_le_bytes())) else {
        return false;
    };
    let Some(length) = (w as usize).checked_mul(h as usize).and_then(|n| n.checked_mul(4)) else { return false };
    let Some((threat, payload)) = payload.split_at_checked(length) else { return false };
    let Some((lost, payload)) = payload.split_at_checked(length) else { return false };
    let Some((influence, units)) = payload.split_at_checked(length) else { return false };
    fn words(layer: &[u8]) -> impl Iterator<Item = i32> + '_ {
        layer.as_chunks::<4>().0.iter().copied().map(i32::from_le_bytes)
    }
    if !words(threat).all(|v| (0..=30000).contains(&v))
        || !words(lost).all(|v| (0..=30000).contains(&v))
        || !words(influence).all(|v| (-1_000_000_000..=1_000_000_000).contains(&v))
        || units.is_empty()
        || !super::units_load(world, me, units)
    {
        return false;
    }
    let key = me.units_key(world).expect("loaded units");
    let state = world.ai_units_states_mut().get_mut(key).expect("loaded state");
    state.danger_w = w;
    state.danger_h = h;
    state.threat.extend(words(threat));
    state.lost.extend(words(lost));
    state.influence.extend(words(influence));
    true
}
