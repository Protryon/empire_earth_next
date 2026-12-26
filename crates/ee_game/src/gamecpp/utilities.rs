//! The game's helpers (game core lane, round 10, lane D; was EEGameUtilities.cpp's bodies): the local player's sound,
//! the load or sync failure's report (with the game state's checksum), the display devices' list, a graphic object's
//! frame sound, the camera-space point, the click confirmation effect, the ground or tile under a screen point, the
//! first selected unit and leaving the game.
//!
//! None of it is simulation code: the sounds, the report, the devices, the camera point and the effects run on the
//! UI and graphics threads (only a live game reaches them: the tour).

use crate::commands::game_actions_host::PointedTile;
use std::ffi::CStr;

use ee_audio::sound::managerobj::Node;
use ee_base::error::checksum::ErrorChecksum;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint};
use ee_render::camera::GameCamera;

use ee_net::net::server::GameState;
use ee_sim::game_ids::EEGraphicEffectID;
use ee_sim::ids::{NetSlot, PlayerId, UnitHandleKey};
use ee_sim::netmsg::session::Leaver;

/// The renderer's name and the display's in the settings' lists: there is one of each.
pub const RENDERER_NAME: &str = "Direct3D Hardware TnL";
pub const DISPLAY_NAME: &str = "wgpu display";

#[cfg(test)]
fn c_string(bytes: &[u8]) -> std::ffi::CString {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::ffi::CString::new(&bytes[..end]).unwrap_or_default()
}

/// Adds `gWorld.Checksum` and the UI's random seed to `checksum`.
pub(crate) fn world_checksum(checksum: &mut ErrorChecksum, sim_world: &ee_sim::World) {
    #[cfg(not(test))]
    {
        crate::rts::world::ffi::checksum_direct(checksum, sim_world);
        let seed = super::records::user_interface().seed();
        checksum.add(b"EEWorld", seed);
    }
    #[cfg(test)]
    let _ = checksum;
}

/// The text a report appends after the checksum: `ok`, else whether the errors are listed (verbose) or not.
pub fn checksum_verdict(ok: bool, verbose: bool) -> &'static [u8] {
    if ok {
        b" (checksum OK)"
    } else if verbose {
        b" (wrong checksum, see error log)"
    } else {
        b" (wrong checksum, game saved in release so extended info not available)"
    }
}

/// `EEReportLoadFailure`: the message in the main game form; with a checksum, the game state's checksum and whether it matches `expected`, its differences logged in verbose mode.
pub fn report_load_failure(message: &CStr, expected: Option<&ErrorChecksum>, sim_world: &ee_sim::World) {
    let mut text = message.to_bytes().to_vec();
    if let Some(expected) = expected {
        let verbose = expected.verbose;
        let mut state = ErrorChecksum::new(verbose);
        world_checksum(&mut state, sim_world);
        let total = state.total();
        text.extend_from_slice(format!(" Game state checksum: {total} ").as_bytes());
        let (ok, errors) = expected.compare(&state);
        text.extend_from_slice(checksum_verdict(ok, verbose));
        if !ok {
            let mut debug = text.clone();
            if verbose {
                debug.extend_from_slice(b" (wrong checksum, see following errors)\r\n");
            }
            debug_out(&debug);
            if verbose {
                for err in &errors {
                    debug_out(err);
                }
                debug_out(b"End checksum errors");
            }
        }
    }
    if crate::ui_runtime::ui_objects::ready_manager().is_some() {
        #[cfg(not(test))]
        {
            let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
            // The diagnostic list is hidden. Only the load-failure line (0x1c) ever receives text.
            crate::iced_ui::hud_model::record_label(crate::iced_ui::hud::Control::ErrorLog, &text[..end]);
        }
    }
}

fn debug_out(text: &[u8]) {
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    ee_base::error::debug_out(&text[..end]);
}

/// The volume, pan and pitch of a sound at a location (falloff 4).
fn parameters(sound: ee_sim::ids::SoundObjectHandle, location: &Ge3DPoint, sim_world: &ee_sim::World) -> [f32; 3] {
    let volume = crate::gamecpp::gameops_direct::so_volume(sound);
    super::compute_sound(volume, [location.x, location.y, location.z], sim_world)
}

/// `PlayAnimationSound`: an animation frame's sound at a location started, restarted or updated; the referenced
/// instance now playing (the given one when nothing changes).
pub fn play_animation_sound(
    loc: &Ge3DPoint,
    go: Option<ee_sim::ids::GraphicObjectHandle>,
    animation: i32,
    node: Option<Node>,
    frame: u32,
    start: bool,
    sim_world: &ee_sim::World,
) -> Option<Node> {
    let mut result = node;
    if let Some(node) = node {
        node.reference();
    }
    let anim = animation as usize;
    // the manager and the node (`None` without either: the C++ answered the defaults)
    let playing = ee_audio::sound::managerobj::current().zip(node);
    let node_sample = || playing.and_then(|(m, n)| m.node_sample_id(n));
    let node_looping = || playing.and_then(|(m, n)| m.node_is_looping(n)).unwrap_or(false);
    let set_parameters = |[v, pan, pitch]: [f32; 3]| {
        if let Some((m, n)) = playing {
            let _ = m.node_set_parameters(n, v, pan, pitch);
        }
    };
    let graphic = crate::preload_media::graphic(go, sim_world);
    let Some(graphic) = graphic.filter(|graphic| anim < graphic.sounds[0].len()) else { return result };
    let sound = |index: usize| graphic.sounds[index][anim];
    let (first, first_frame) = (sound(0), graphic.fields.sound1_frames[anim]);
    let (second, second_frame) = (sound(1), graphic.fields.sound2_frames[anim]);
    if start {
        let sound = if frame == first_frame {
            first
        } else if frame != second_frame {
            return result;
        } else {
            second
        };
        let Some(sound) = sound else { return result };
        if super::app_direct::sound_sample(sound) == node_sample() {
            let [v, pan, pitch] = parameters(sound, loc, sim_world);
            if node_looping() {
                set_parameters([v, pan, pitch]);
                return result;
            }
            if let Some(node) = node {
                node.dereference();
            }
            result = crate::gamecpp::gameops_direct::so_play_node(sound, [v, pan, pitch]);
        } else {
            let finish = !node_looping();
            if let Some((m, n)) = playing {
                m.stop_node(n, finish);
            }
            // the reference taken above dropped, as the same-sample branch does
            if let Some(node) = node {
                node.dereference();
            }
            let [v, pan, pitch] = parameters(sound, loc, sim_world);
            result = crate::gamecpp::gameops_direct::so_play_node(sound, [v, pan, pitch]);
        }
    } else if node.is_some() {
        let sample = node_sample();
        let playing_one = |sound: &ee_sim::ids::SoundObjectHandle| sample == super::app_direct::sound_sample(*sound);
        if let Some(sound) = first.filter(playing_one).or(second.filter(playing_one)) {
            set_parameters(parameters(sound, loc, sim_world));
        }
    }
    result
}

/// `EEOrderAtCursor`: the click confirmation at the ground point under the cursor.
pub fn order_at_cursor(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    screen: &Ge2DPoint,
    unit: impl UnitHandleKey,
    sim_world: &mut ee_sim::World,
) {
    let point = point_unit_or_tile(&owner.camera, *screen, true, sim_world).position;
    make_click_effect(owner, session, &point, unit, sim_world);
}

/// `EEMakeCalamityEffect`: the local-only click confirmation on a unit or on the ground.
pub fn make_click_effect(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    location: &Ge3DPoint,
    unit: impl UnitHandleKey,
    sim_world: &mut ee_sim::World,
) {
    let unit = unit.key();
    let mut at = *location;
    let graphic = if unit.is_none() {
        let graphic =
            session.graphic_effects.id(EEGraphicEffectID::kGraphicEffectCommandConfirmationMouseClickNoUnit as u32);
        at.z = super::map::terrain_in(sim_world).mesh_z(at.x, at.y);
        graphic
    } else {
        let graphic =
            session.graphic_effects.id(EEGraphicEffectID::kGraphicEffectCommandConfirmationMouseClickUnit as u32);
        let target = if crate::gamecpp::gameops_direct::has_tile_node(unit, sim_world) {
            crate::gamecpp::records::complex_unit(unit, sim_world)
        } else {
            unit
        };
        at = crate::gamecpp::gameops_direct::unit_position(target, sim_world);
        graphic
    };
    let made = super::fx_world::create(
        owner,
        graphic,
        super::fx_world::EffectSite::UnitToPoint { unit, at, goal_index: 0 },
        sim_world,
    );
    let local = crate::gamecpp::map::local(sim_world);
    if let Some(handle) = made {
        let player = super::records::player_id(local, sim_world);
        super::fx_world::set_local(owner, handle, player, sim_world);
    }
}

/// `EEGetFirstSelectedUnit`: the local player's first selected unit; None when nothing is selected.
pub fn first_selected_unit(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::UnitHandle> {
    let player = crate::gamecpp::map::local(sim_world);
    super::message::with_selected_members(player, |members| members.first().copied(), sim_world)
}

/// A miss still has a position and may have a closest tile. Only a direct
/// intersection with a playable tile counts as a hit.
pub(crate) struct GroundPick<'w, T> {
    pub hit: bool,
    pub position: T,
    pub tile: Option<&'w ee_sim::world::Tile>,
}

impl From<GroundPick<'_, [i32; 2]>> for PointedTile {
    fn from(pick: GroundPick<'_, [i32; 2]>) -> Self {
        Self { hit: pick.hit, tile: pick.tile.and_then(|t| t.key()), at: pick.position }
    }
}

fn resolve_ground_pick<T>(
    world: &ee_sim::World,
    (key, position): (Option<ee_sim::ids::TileHandle>, Option<T>),
    closest: impl FnOnce() -> (Option<ee_sim::ids::TileHandle>, T),
) -> GroundPick<'_, T> {
    if let Some((position, tile)) = position.zip(world.tile_by_handle(key)) {
        return GroundPick { hit: true, position, tile: Some(tile) };
    }
    let (key, position) = closest();
    GroundPick { hit: false, position, tile: world.tile_by_handle(key) }
}

pub(crate) fn point_tile_xy<'a>(
    camera: &GameCamera,
    screen: Ge2DPoint,
    water: bool,
    world: &'a ee_sim::World,
) -> GroundPick<'a, [i32; 2]> {
    point_tile_xy_on(camera, super::map::map_in(world), screen, water, world)
}

pub(super) fn point_tile_xy_on<'a>(
    camera: &GameCamera,
    map: Option<ee_sim::ids::MapHandle>,
    screen: Ge2DPoint,
    water: bool,
    world: &'a ee_sim::World,
) -> GroundPick<'a, [i32; 2]> {
    let (key, position) = super::map_more::pick_tile(camera, map, screen, water, world);
    resolve_ground_pick(world, (key, position.map(|(x, y)| [x, y])), || {
        let (tile, x, y) = super::map::closest_tile(camera, map, screen, world);
        (tile, [x, y])
    })
}

/// On a miss use the centre of the closest tile at terrain height.
pub(crate) fn point_unit_or_tile<'a>(
    camera: &GameCamera,
    screen: Ge2DPoint,
    water: bool,
    world: &'a ee_sim::World,
) -> GroundPick<'a, Ge3DPoint> {
    point_unit_or_tile_on(camera, super::map::map_in(world), screen, water, world)
}

pub(super) fn point_unit_or_tile_on<'a>(
    camera: &GameCamera,
    map: Option<ee_sim::ids::MapHandle>,
    screen: Ge2DPoint,
    water: bool,
    world: &'a ee_sim::World,
) -> GroundPick<'a, Ge3DPoint> {
    resolve_ground_pick(world, super::map_more::location_at(camera, map, screen, water, world), || {
        let (tile, x, y) = super::map::closest_tile(camera, map, screen, world);
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let pz = crate::rts::map::read_terrain(map, |t| t.mesh_z(px, py), world);
        (tile, Ge3DPoint::new(px, py, pz))
    })
}

/// `EEExitGame`: a client removes itself (the server lost) or tells the server; the server posts the removal of
/// every player when the game is open, running or paused.
pub fn exit_game(sim_world: &mut ee_sim::World) {
    if super::net::global().is_client() {
        if super::net::global().client.is_some_and(|client| client.is_connected()) {
            if super::session_objs::with_current_client(|t| t.is_server_lost) {
                if let Some(me) = PlayerId::from_index(sim_world.world_record.current_player as usize) {
                    super::session_objs::remove_player(Leaver::Player(me), false, false, true, sim_world);
                }
            } else {
                let val: u32 = 1;
                let msg = crate::lle::nemsg::make_fixed(
                    ee_sim::message_ids::EngineMessageKind::ClientDisconnectionNotification,
                    &[val],
                );
                super::net::global().local_input(msg, None).ok();
            }
        }
    } else {
        let state = super::net::global().game_state();
        if matches!(state, GameState::Open | GameState::Running | GameState::Paused) {
            super::post_action(super::app_direct::remove_player_action(NetSlot::Host, true));
        }
    }
}

/// This machine is in a game over the network, as its host or a client.
pub(crate) fn in_network_game() -> bool {
    let net = super::net::global();
    net.is_multiplayer()
        && if net.is_client() {
            net.client.is_some_and(|client| client.is_connected())
        } else {
            matches!(net.game_state(), GameState::Open | GameState::Running | GameState::Paused)
        }
}

/// Exit Game for a player who closes the window. Whether the removal comes back in a tick (`UiSignal::CancelGame`): a
/// host whose game has not begun turns its clients away at once.
pub(crate) fn leave_network_game(sim_world: &mut ee_sim::World) -> bool {
    if !in_network_game() {
        return false;
    }
    eprintln!("the window is closed in a network game: leaving it");
    let net = super::net::global();
    let answered = net.is_client() || net.game_state() != GameState::Open;
    exit_game(sim_world);
    answered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_pick_keeps_the_original_tile_when_a_replacement_map_is_staged() {
        let mut world = ee_sim::World::new();
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        world.name_map(&mut map);
        map.reserve_tiles(1);
        let (_, key) = map.take_next_tile(3.0).unwrap();
        world.install_map(map);
        world.install_map(Box::new(ee_sim::world::Map::new(1.0)));
        let pick = resolve_ground_pick(&world, (key, Some([2, 4])), || panic!("unexpected fallback"));
        assert!(pick.hit);
        assert_eq!(pick.position, [2, 4]);
        assert_eq!(pick.tile.unwrap().key(), key);
        let pointed = PointedTile::from(pick);
        assert_eq!(pointed.tile, key);
        assert_eq!(pointed.direct(), Some([2, 4]));
    }

    #[test]
    fn mesh_intersection_outside_the_grid_uses_the_closest_tile_but_reports_a_miss() {
        let mut world = ee_sim::World::new();
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        world.name_map(&mut map);
        map.reserve_tiles(1);
        let (_, key) = map.take_next_tile(3.0).unwrap();
        world.install_map(map);
        let pick = resolve_ground_pick(&world, (None, Some([-1, 0])), || (key, [0, 0]));
        assert!(!pick.hit);
        assert_eq!(pick.position, [0, 0]);
        assert_eq!(pick.tile.unwrap().height(), 3.0);
        let pointed = PointedTile::from(pick);
        assert_eq!(pointed.tile, key);
        assert_eq!(pointed.at, [0, 0]);
        assert_eq!(pointed.direct(), None);

        let empty = resolve_ground_pick(&world, (None, None), || (None, [3, 5]));
        assert!(!empty.hit);
        assert!(empty.tile.is_none());
        assert_eq!(empty.position, [3, 5]);
    }

    #[test]
    fn the_report() {
        assert_eq!(checksum_verdict(true, true), b" (checksum OK)");
        assert_eq!(checksum_verdict(false, true), b" (wrong checksum, see error log)");
        assert_eq!(c_string(b"a\0b").as_bytes(), b"a");
    }
}
