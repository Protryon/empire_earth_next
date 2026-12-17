//! The game save block captures remembered enemies and the next scan time,
//! but the AI can act between scans. Save the sampled layers themselves:
//! enemies can move or change upgrades before the next sample.

use super::{installed_danger_size, CpHandle, DANGER_CELL};
use crate::{ids::PlayerId, World};

const MAGIC: &[u8] = b"EADG\x01";

fn dimensions(world: &World) -> (i32, i32) {
    let (w, h) = installed_danger_size(world);
    ((w + DANGER_CELL - 1) / DANGER_CELL, (h + DANGER_CELL - 1) / DANGER_CELL)
}

/// Empty layers retain the ordinary EENU encoding, including no-map matches.
pub fn save(world: &World, slot: PlayerId) -> Option<Vec<u8>> {
    let player = world.player(slot).filter(|p| p.raw_id() == u32::from(slot.raw()))?;
    let state = player.computer()?.objects.units_state(world)?;
    let units = state.save();
    if state.danger_w == 0 && state.danger_h == 0 {
        return Some(units);
    }
    let (width, height) = dimensions(world);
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
    let me = CpHandle::from(player.as_handle());
    let Some(payload) = bytes.strip_prefix(MAGIC) else {
        return !bytes.is_empty() && super::units_load(world, me, bytes);
    };
    let (w, h) = dimensions(world);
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
        layer.chunks_exact(4).map(|word| i32::from_le_bytes(word.try_into().unwrap()))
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
