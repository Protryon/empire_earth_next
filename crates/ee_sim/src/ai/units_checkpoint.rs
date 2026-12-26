//! Shared by match checkpoints and game saves. EENU holds remembered enemies
//! and the next scan time. Save the current layers too, since enemies can
//! move or change upgrades between a scan and the next strategy step.
//! Version 2 also keeps the Lua wall planner's handle and the path manager's
//! request record. A finished path can wait several ticks for its reader.

use super::{installed_danger_size, CpHandle, DANGER_CELL};
use crate::astar::{pm, request};
use crate::{ids::PlayerId, World};

use crate::ai::units_save::checkpoint::{words, Checkpoint, MAGIC, WITH_WALL};

fn dimensions((w, h): (i32, i32)) -> (i32, i32) {
    ((w + DANGER_CELL - 1) / DANGER_CELL, (h + DANGER_CELL - 1) / DANGER_CELL)
}

// The regular game samples the square tile grid. While restoring players,
// the path manager may still be missing or refer to the previous match.
// Mesh width and height describe the playable diamond inside that grid.
fn game_dimensions(world: &World) -> (i32, i32) {
    let side = world.map().map_or(0, |map| map.rts.size);
    dimensions(super::checked_danger_size(world, (side, side)))
}

/// Seats without layers or a wall planner counter retain the ordinary EENU encoding.
pub fn save(world: &World, slot: PlayerId) -> Option<Vec<u8>> {
    let player = world.player(slot).filter(|p| p.player_id() == slot)?;
    let state = player.computer()?.objects.units_state(world)?;
    with_layers(world, dimensions(installed_danger_size(world)), state, state.save())
}

/// A game can save a computer with no Lua state. Keep its block empty.
pub fn save_player(owner: &dyn crate::world::game_hooks::GameWorld, world: &World, me: CpHandle) -> Option<Vec<u8>> {
    let mut units = Vec::new();
    super::units_save(owner, me, &mut units, world);
    if units.is_empty() {
        return Some(units);
    }
    with_layers(world, game_dimensions(world), me.units_in(world)?, units)
}

fn with_layers(world: &World, size: (i32, i32), state: &super::UnitsState, units: Vec<u8>) -> Option<Vec<u8>> {
    let (width, height) = (state.danger_w, state.danger_h);
    let empty = (width, height) == (0, 0);
    let mut bytes = if state.next_route > 0 {
        // PrepareRoute releases the previous request before starting a new one.
        // Arena handles are local to this world and must never enter the save.
        let mut bytes = WITH_WALL.to_vec();
        bytes.extend(state.next_route.to_le_bytes());
        bytes.push(u8::from(!state.routes.is_empty()));
        if !state.routes.is_empty() {
            if state.routes.len() != 1 {
                return None;
            }
            let handle = state.routes.get(&i64::from(state.next_route))?;
            let record = request::get_in(world, *handle)?.record();
            pm::land::write_native(&mut bytes, |out| record.write(out));
        }
        bytes
    } else if !state.routes.is_empty() || state.next_route < 0 {
        return None;
    } else if empty {
        return Some(units);
    } else {
        MAGIC.to_vec()
    };
    if !empty && (width, height) != size {
        return None;
    }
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
    let Some(player) = world.player(slot).filter(|p| p.player_id() == slot && p.computer().is_some()) else {
        return false;
    };
    restore_layers(world, CpHandle(player.handle()), bytes, dimensions(installed_danger_size(world)))
}

/// The game restores computer players before assigning their slots.
/// Older saves and unsampled seats have just the EENU block.
pub fn restore_player(world: &mut World, me: CpHandle, bytes: &[u8]) -> bool {
    if world.player_by_handle(me.player_handle()).and_then(|p| p.computer()).is_none() {
        return false;
    }
    restore_layers(world, me, bytes, game_dimensions(world))
}

fn restore_layers(world: &mut World, me: CpHandle, bytes: &[u8], size: (i32, i32)) -> bool {
    let Some(saved) = Checkpoint::read(bytes) else { return false };
    if (saved.size != (0, 0) && saved.size != size)
        || saved.route.as_ref().is_some_and(|r| !r.r.done && request::has_waiter(world, i64::from(r.r.id)))
        || !super::units_load(world, me, saved.units)
    {
        return false;
    }
    let key = me.units_key(world).expect("loaded units");
    let state = world.ai_units_states_mut().get_mut(key).expect("loaded state");
    (state.danger_w, state.danger_h) = saved.size;
    state.threat.extend(words(saved.threat));
    state.lost.extend(words(saved.lost));
    state.influence.extend(words(saved.influence));
    install_route(world, me, saved.next, saved.route);
    true
}

fn install_route(world: &mut World, me: CpHandle, next: i32, route: Option<pm::RequestRecord>) {
    let key = me.units_key(world).expect("loaded units");
    key.clear_routes(world);
    world.ai_units_states_mut().get_mut(key).expect("loaded state").next_route = next;
    let Some(record) = route else { return };
    let handle = i64::from(next);
    let pending = (!record.r.done).then_some(i64::from(record.r.id));
    let placeholder = request::from_record_in(world, record);
    world.ai_units_states_mut().get_mut(key).expect("loaded state").routes.insert(handle, placeholder);
    if let Some(id) = pending {
        // Match the restored graph search by its persistent request number.
        request::register(world, id, request::Attach::Wall { state: key, handle, placeholder });
    }
}
