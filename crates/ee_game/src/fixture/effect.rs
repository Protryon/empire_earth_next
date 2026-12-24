//! One graphic effect made at a chosen place (TEST ONLY; the effects' reference scenes, tools/harness/
//! render_scenes.py). "<seq> effect <form> <row> <site> <x> <y> [<kind>]": row `row` of dbgfxeffects.csv at the point
//! x, y (in hundredths of a tile), made at once by the game's effect manager as the simulation's request for it would
//! be. An entry makes only its own kinds (`ee_sim::world::effect_store`). Sites:
//!   0 placed         at the point, on the ground;
//!   1 unit           on the local player's unit nearest the point;
//!   2 unit to point  from that unit to the point;
//!   3 between units  from that unit to the other players' unit nearest the point;
//!   4 weather        over the 9 x 9 tiles around the point;
//!   5 between points from the point to one three tiles east;
//!   6 line           along that line.
//! `kind` makes an effect of another kind from the row, for the kinds that no row has (as the headless sweep does,
//! `ee_render::gfx::effect_sweep`). It prints "TEST UI effect <row> site <site> handle <h>", handle 0 when none was
//! made.
//!
//! "<seq> unit <form> <object> <x> <y> [<player> [<percent>]]" gives the local player (or the one of that number, 0: the
//! local one) a finished unit of dbobjects.csv's row `object` on that tile, for the effects that need one (a weapon, a
//! farm, a gate), or a building of which that much is built: "TEST UI unit <object> id <id>", id 0 when none was made.
//!
//! "<seq> remove <form> <x> <y>" takes the local player's unit nearest that point out of the game, so that what only
//! it saw is remembered.

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeVector};
use ee_render::gfx::sim_effects::args_of;
use ee_sim::ids::{PlayerId, UnitHandle};
use ee_sim::world::effects::{EffectPlace, EffectRequest};
use ee_sim::world::graphic_effects::GraphicKind;
use ee_sim::world::{World, WorldView};

use super::cast::nearest;
use super::{host, text};
use crate::gamecpp::fx_world;
use crate::sim_driver::unit_sweep;

/// The tiles on each side of a weather's middle.
const WEATHER_REACH: i32 = 4;
/// The length of a line or of the way between two points, in tiles.
const REACH: f32 = 3.0;

pub(super) fn run(line: &[u8], owner: &'static crate::sim_world::WorldCell, sim_world: &mut World) -> &'static str {
    let mut s = text::Scan::new(line);
    let _ = (s.ulong(), s.word(31), s.ulong());
    let (row, site, x, y) = (s.long(), s.long(), s.long(), s.long());
    let (Some(row), Some(site), Some(x), Some(y)) = (row, site, x, y) else { return "rejected" };
    let kind = s.long().map(|kind| GraphicKind(kind as i32));
    let Ok(row) = u32::try_from(row) else { return "rejected" };
    let Some(graphic) = sim_world.shared.graphic_effects.id(row) else { return "effect-unknown" };
    let (x, y) = (x as f32 / 100.0, y as f32 / 100.0);
    let (tx, ty) = (x as i32, y as i32);
    let Some(at) = on_ground(x, y, sim_world) else { return "effect-off-map" };
    let to = on_ground(x + REACH, y, sim_world).unwrap_or(at);
    let unit = |mine: bool| {
        let view = WorldView::from_world(sim_world)?;
        let (_, handle) = nearest(owner, &view, mine, i64::from(tx), i64::from(ty), sim_world)?;
        UnitHandle::from_u64(handle)
    };
    let tiles: Vec<[i32; 2]> = (ty - WEATHER_REACH..=ty + WEATHER_REACH)
        .flat_map(|ty| (tx - WEATHER_REACH..=tx + WEATHER_REACH).map(move |tx| [tx, ty]))
        .collect();
    let place = match site {
        0 => EffectPlace::Placed { at },
        1 => EffectPlace::Unit { unit: unit(true), keeps_unit: false, tag_point: 0, goal_index: 0 },
        2 => EffectPlace::UnitToPoint { unit: unit(true), at, goal_index: 0 },
        3 => EffectPlace::BetweenUnits { from: unit(true), to: unit(false) },
        4 => EffectPlace::Weather { tiles: &tiles },
        5 => EffectPlace::Between { from: at, to },
        6 => EffectPlace::Line(Ge3DLine {
            start: at,
            direction: GeVector { x: to.x - at.x, y: to.y - at.y, z: to.z - at.z },
        }),
        _ => return "rejected",
    };
    let request = EffectRequest { graphic_effect: Some(graphic), place };
    let made = make(&request, kind, sim_world);
    host::stderr(&format!("TEST UI effect {row} site {site} handle {}\n", made.unwrap_or(0)));
    if made.is_some() {
        "effect-made"
    } else {
        "effect-refused"
    }
}

pub(super) fn run_unit(line: &[u8], owner: &crate::sim_world::WorldCell, sim_world: &mut World) -> &'static str {
    let mut s = text::Scan::new(line);
    let _ = (s.ulong(), s.word(31), s.ulong());
    let (object, x, y) = (s.long(), s.long(), s.long());
    let (Some(object), Some(x), Some(y)) = (object, x, y) else { return "rejected" };
    let Ok(row) = usize::try_from(object) else { return "rejected" };
    if on_ground(x as f32 / 100.0, y as f32 / 100.0, sim_world).is_none() {
        return "unit-off-map";
    }
    let player = match s.long().unwrap_or(0) {
        0 => WorldView::from_world(sim_world).and_then(|view| view.current_player_key()),
        number => usize::try_from(number).ok().and_then(PlayerId::from_index).and_then(|id| sim_world.player_key(id)),
    };
    let percent = s.long().unwrap_or(100) as i32;
    let class = sim_world.unit_classes().handle_at(row);
    let (Some(player), Some(class)) = (player, class) else { return "unit-unknown" };
    let tile = (x as i64 / 100, y as i64 / 100);
    let id = if percent < 100 {
        unit_sweep::create_partly_built(owner, class, player, tile, percent, sim_world)
    } else {
        unit_sweep::create_finished(owner, class, player, tile, sim_world)
    };
    host::stderr(&format!("TEST UI unit {object} id {id}\n"));
    if id != 0 {
        "unit-made"
    } else {
        "unit-refused"
    }
}

pub(super) fn remove_unit(x: u64, y: u64, owner: &crate::sim_world::WorldCell, sim_world: &mut World) -> &'static str {
    let tile = (x as i64 / 100, y as i64 / 100);
    let Some(view) = WorldView::from_world(sim_world) else { return "rejected" };
    let unit = nearest(owner, &view, true, tile.0, tile.1, sim_world).and_then(|(_, unit)| UnitHandle::from_u64(unit));
    let (Some(player), Some(unit)) = (view.current_player_key(), unit) else { return "unit-unknown" };
    ee_sim::units::player_units::kill_unit(owner, player, unit, true, sim_world);
    "unit-removed"
}

/// The map's ground at x, y; none off the map.
fn on_ground(x: f32, y: f32, sim_world: &World) -> Option<Ge3DPoint> {
    let view = WorldView::from_world(sim_world)?;
    let terrain = &view.map()?.as_map().terrain;
    terrain.is_valid_tile(x as i32 as _, y as i32 as _).then(|| Ge3DPoint { x, y, z: terrain.mesh_z(x, y) })
}

/// The request's effect on the game's manager, its row lent `kind` while it is made: the new effect's handle.
fn make(request: &EffectRequest<'_>, kind: Option<GraphicKind>, sim_world: &mut World) -> Option<u32> {
    let args = args_of(request)?;
    let manager = fx_world::current(sim_world)?;
    let effect = request.graphic_effect?;
    let lend = |kind, world: &World| world.shared.graphic_effects.lend_kind(effect, kind);
    if kind.is_some() {
        lend(kind, sim_world);
    }
    let (_, handle) = crate::sim_world::WorldScope::outputs(sim_world)
        .apply(|scope| manager.create(scope.token(), &args, None, sim_world));
    if kind.is_some() {
        lend(None, sim_world);
    }
    handle
}
