//! Direct Rust host implementations for the in-process UI fixture and EE-SIM drivers (TEST ONLY).
//!
//! Answers operations that read Rust-owned records or call Rust FFI directly.

use ee_base::math::types::Ge2DPoint;

use crate::gamecpp as gc;
use crate::sim_driver::sed_host::EeSimDriverSed;
use ee_sim::ids::{PlayerHandle, TileHandle, UnitHandle};

/// Seat a test's players, the first in slot 0, as the start of a game does.
#[cfg(not(test))]
pub fn seat_players(
    owner: &crate::sim_world::WorldCell,
    players: impl IntoIterator<Item = Box<ee_sim::world::Player>>,
    sim_world: &mut ee_sim::World,
) {
    use crate::rts::world::ffi::{set_num_players_direct, set_player_direct};
    use ee_sim::units::player_body::TreeBinding;
    let mut count = 0;
    for (slot, player) in players.into_iter().enumerate() {
        let player = sim_world.register_unplaced_player(player);
        set_player_direct(owner, slot, Some(player), TreeBinding::Keep, sim_world);
        count += 1;
    }
    set_num_players_direct(owner, count, sim_world);
}

/// Where a test's right click goes.
#[cfg(not(test))]
#[derive(Clone, Copy, Debug)]
pub enum OrderAt {
    /// The map, with this unit under the pointer.
    Map(Option<UnitHandle>),
    MiniMap,
}

/// The order in the message a right click at a map point gives the simulation, read as the simulation reads it.
/// Everything between the click and the message is the game's own.
#[cfg(not(test))]
pub fn right_click(
    owner: &'static crate::sim_world::WorldCell,
    to: OrderAt,
    point: Ge2DPoint,
    modifiers: u32,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::netmsg::bodies::Order> {
    use crate::commands::game_actions::{ActionKind, Click, Ga};
    use crate::commands::game_actions_ffi::{CommandContext, GivenOrder};
    use ee_sim::netmsg::bodies::{decode_order, Record};
    let mut given = GivenOrder { tile: [point.x as i32, point.y as i32], ..Default::default() };
    if let OrderAt::Map(unit) = to {
        given.under_pointer = unit;
    }
    let mut host = CommandContext::with_given(owner, &mut given);
    match to {
        OrderAt::Map(_) => {
            let mut action = gc::game_actions_cpp_host::GameAction::new(ActionKind::MouseClick);
            let click = Click { at: [point.x, point.y], moves: true, modifiers, ..Default::default() };
            Ga::new(&mut action, &mut host).click_execute(click, sim_world);
        }
        OrderAt::MiniMap => {
            let order = crate::commands::queue::MinimapAction::Order { point, modifiers };
            Ga::hud_minimap(&mut host, order, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0], sim_world);
        }
    }
    assert!(given.messages.len() <= 1, "one click, one order");
    let message = given.messages.pop()?;
    let kind = crate::lle::nemsg::message_type(&message);
    let mut fields = gc::mrecord::fixed_fields(&message);
    let order = decode_order(&Record::new(kind, &mut fields), kind);
    Some(order.expect("a right click gives an order to units"))
}

pub(super) fn ally(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: PlayerHandle,
    other: PlayerHandle,
    sim_world: &mut ee_sim::World,
) {
    let Some(refs) = ee_sim::units::player::refs_of(owner, Some(player)) else { return };
    let has_map = sim_world.rts_record.map.is_some();
    ee_sim::units::player_diplomacy::set_stance(
        owner,
        &refs,
        other,
        0,
        has_map,
        gc::minimap::minimap_redraw,
        sim_world,
    );
}
pub(super) fn class_step(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    class: ee_sim::ids::UnitClassHandle,
    unit: UnitHandle,
    sim_world: &mut ee_sim::World,
) {
    let kind = gc::records::with_class(class, |rec| rec.links.physics_model, sim_world);
    if let Some((kind, unit)) = kind.zip(sim_world.units().id_of_handle(unit)) {
        ee_sim::units::pm::missile_step0(owner, kind, unit, sim_world);
    }
}

/// Runs one of the scripted editor's calls ([`EeSimDriverSed`]); `None` for one that is not here.
pub fn sed_direct(
    owner: &'static crate::sim_world::WorldCell,
    op: EeSimDriverSed,
    p: usize,
    a: &[i64; 6],
    f: &[f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    use gc::records as rec;
    use EeSimDriverSed as O;

    let r = match op {
        O::TriggerStoring => i64::from(!owner.ui.showing_trigger.load(std::sync::atomic::Ordering::Acquire)),
        O::MouseSetPosition => {
            if crate::rts::mouse::present() {
                crate::rts::mouse::with(|m| m.restore_position(Ge2DPoint { x: f[0], y: f[1] }));
            }
            0
        }
        O::MapGetTile => TileHandle::opt_u64(gc::map::map_tile(
            gc::map::map_in(sim_world),
            a[0] as i32 as i64,
            a[1] as i32 as i64,
            sim_world,
        )) as i64,
        O::OptionsPlayerColor | O::OptionsPlayerB36 => {
            let slot = usize::try_from(a[0]).ok().and_then(|slot| sim_world.game_options.players.get(slot));
            slot.map_or(0, |slot| {
                if op == O::OptionsPlayerColor {
                    slot.fields.color as i64
                } else {
                    i64::from(slot.fields.b36)
                }
            })
        }
        O::PlayerResourceCap => {
            if p == 0 || a[0] < 0 || (a[0] as usize) >= 7 {
                0
            } else {
                rec::player_saved(PlayerHandle::from_raw(p), sim_world).resource_caps[a[0] as usize] as i64
            }
        }
        O::PlayerEnemy => {
            if p == 0 || a[0] < 0 || (a[0] as usize) >= 17 {
                0
            } else {
                rec::player_saved(PlayerHandle::from_raw(p), sim_world).enemies[a[0] as usize] as i32 as i64
            }
        }
        O::TerrainColorType => {
            gc::db_media::editor_terrain(a[0] as i32).map_or(0, |terrain| i64::from(terrain.color_type))
        }
        _ => return None,
    };
    Some(r)
}

/// Runs one of the scripted editor's calls that take a text; `None` for one that is not here.
pub fn sed_direct_text(
    op: EeSimDriverSed,
    p: usize,
    a: i64,
    s: Option<&str>,
    sim_world: &ee_sim::World,
) -> Option<Vec<u8>> {
    use EeSimDriverSed as O;

    Some(match op {
        O::SaveTextName => {
            let text = s.unwrap_or("").as_bytes();
            let bytes = ee_base::ustring::until_nul(text);
            gc::persist_text::save_text_name(bytes, text.len() as u32, a != 0)
        }
        O::EditorSaveName => gc::persist_text::quick_save_name(crate::sim_driver::sim_host::extension(1).as_bytes()),
        O::PlayerName => crate::civilization::profile::Text::Name.read(PlayerHandle::from_raw(p), sim_world),
        O::PlayerCivilizationFile => {
            crate::civilization::profile::Text::File.read(PlayerHandle::from_raw(p), sim_world)
        }
        O::SmMediaSection => ee_sim::ids::ScenarioManagerId::from_raw(p as u64)
            .and_then(|mid| {
                sim_world.scenario().manager(mid).map(|mgr| mgr.media_strings.section_ref(a as usize).bytes_vec())
            })
            .unwrap_or_default(),
        O::StartupPath => {
            let (vol, dir) = (ee_base::ustring::startup_path(false), ee_base::ustring::startup_path(true));
            [vol.bytes(), dir.bytes()].concat()
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_save_names_keep_the_scenario_extension_and_c_string_boundary() {
        let sim_world = &mut ee_sim::World::new();
        use EeSimDriverSed::{EditorSaveName, SaveTextName};
        assert_eq!(sed_direct_text(EditorSaveName, 0, 0, None, sim_world).unwrap(), b"EEQuickSave.scn");
        let name = |keep, text| sed_direct_text(SaveTextName, 0, keep, Some(text), sim_world).unwrap();
        assert_eq!(name(0, "a.scn"), b"a.txt");
        assert_eq!(name(0, "ab\0long"), b"abtxt");
        assert_eq!(name(1, "ab\0long"), b"ab");
    }

    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(ee_sim::unit_ids::EEUnitActionID::kActionGetNextPatrolPoint as u32, 8020);
    }

    #[test]
    fn scripted_placements_share_the_live_tools_of_their_own_tab() {
        use crate::input::mouse_modes::UnitTools;
        let active = UnitTools::new();
        assert!(active.wall.get(|w| w.editor) && active.gate.get(|g| g.editor));
        let call = active.clone();
        active.wall.set(|w| w.start.x = 17.5);
        call.gate.set(|g| g.direction = 3);
        assert_eq!(active.gate.snapshot().direction, 3);
        assert!(call.wall.is(&active.wall) && call.gate.is(&active.gate));
        // the tab is replaced while the call goes on
        drop(active);
        let next = UnitTools::new();
        assert_eq!(call.wall.snapshot().start.x, 17.5);
        assert!(!call.wall.is(&next.wall) && !call.gate.is(&next.gate));
        assert_eq!(next.wall.snapshot().start.x, -99.0);
    }

    #[test]
    fn null_handles_return_defaults_without_panicking() {
        let sim_world = &mut ee_sim::World::new();
        let zeros = [0i64; 6];
        let fzeros = [0.0f32; 4];
        for op in [EeSimDriverSed::OptionsPlayerColor, EeSimDriverSed::PlayerResourceCap, EeSimDriverSed::PlayerEnemy] {
            assert_eq!(
                sed_direct(crate::sim_world::cell(), op, 0, &zeros, &fzeros, sim_world),
                Some(0),
                "sed_direct({op:?})"
            );
        }
        for op in [EeSimDriverSed::PlayerName, EeSimDriverSed::PlayerCivilizationFile, EeSimDriverSed::SmMediaSection] {
            assert_eq!(sed_direct_text(op, 0, 0, None, sim_world), Some(Vec::new()), "sed_direct_text({op:?})");
        }
    }
}
