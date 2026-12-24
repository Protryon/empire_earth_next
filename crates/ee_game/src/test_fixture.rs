//! Direct Rust host implementations for the in-process UI fixture and EE-SIM drivers (TEST ONLY).
//!
//! Answers operations that read Rust-owned records or call Rust FFI directly, reducing the C++ host
//! switches in `src/Empire Earth/Empire Earth/EETestFixture.cpp` to only the minimal C++ glue that
//! still touches C++-only objects or layouts.

use ee_base::math::types::{Ge2DPoint, Ge3DPoint};

use crate::fixture::host::{EeFixtureCall, EeFixtureOp};
use crate::gamecpp as gc;
use crate::sim_driver::sed_host::EeSimDriverSed;
use ee_sim::ids::{GoalId, PlayerHandle, TileHandle, UnitHandle};

/// `kActionGetNextPatrolPoint` (unit_ids.h).
const K_ACTION_GET_NEXT_PATROL_POINT: i32 = 8020;
/// `kModifierShift` (lle_enums.h).
const K_MODIFIER_SHIFT: i64 = 1;

/// cbindgen:ignore
mod sys {

    pub(crate) use ee_sim::combat::goal_objects::ground_target_point_for;
    pub(crate) use ee_sim::units::pm::ee_units_pm_step0;
}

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
        set_player_direct(owner, 0, slot, Some(player), TreeBinding::Keep, sim_world);
        count += 1;
    }
    set_num_players_direct(owner, 0, count, sim_world);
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

/// Direct Rust answers for [`EeFixtureOp`] cases that previously bounced through `EETestFixture.cpp`'s
/// `EEFixtureHost`. Returns `None` for operations still handled by C++.
pub fn fixture_direct(
    owner: &crate::sim_world::WorldCell,
    c: &mut EeFixtureCall,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    use gc::records as rec;
    use EeFixtureOp as Op;

    let i = c.i;
    let r = match c.op {
        Op::CanGetTo => {
            if c.h == 0 {
                return Some(0);
            }
            {
                let world: &mut ee_sim::World = sim_world;
                i64::from(ee_sim::astar::cm_unit::can_get_to_unit(
                    world,
                    ee_sim::ids::UnitHandle::from_u64(c.h),
                    i[0] as i32,
                    i[1] as i32,
                ))
            }
        }
        Op::FxMouseX => {
            c.f[0] = crate::rts::mouse::position().x;
            0
        }
        Op::FxMouseY => {
            c.f[0] = crate::rts::mouse::position().y;
            0
        }
        Op::FxModifierState => (ee_base::input::system::keyboard_modifiers() & (1 | 2)) as i64,
        Op::FxTileSeenByLocal => {
            if c.h == 0 {
                return Some(0);
            }
            i64::from(gc::map::Sight::capture(gc::map::local(sim_world), sim_world).seen(c.h, sim_world))
        }
        Op::CanDelete => {
            if c.h == 0 {
                return Some(0);
            }
            {
                let world: &ee_sim::World = sim_world;
                i64::from(ee_sim::units::cu_world::can_delete(world, ee_sim::ids::UnitHandle::from_u64(c.h)))
            }
        }
        Op::Distance => {
            if c.h == 0 {
                c.f[0] = 0.0;
                return Some(0);
            }
            c.f[0] = ee_sim::units::uc_rest::game::distance_3d(
                owner,
                ee_sim::ids::UnitHandle::from_u64(c.h),
                [c.f[0], c.f[1], c.f[2]],
                sim_world,
            );
            0
        }
        Op::PatrolAction => rec::read_unit_in(
            rec::UnitKey::of(UnitHandle::from_u64(c.h)),
            |world, unit| {
                let class = world.class(unit.unit.unit_class?)?;
                Some(i64::from(
                    ee_sim::units::script::class_action(world, class, K_ACTION_GET_NEXT_PATROL_POINT).is_some(),
                ))
            },
            sim_world,
        )
        .unwrap_or(0),
        Op::FxShiftModifier => K_MODIFIER_SHIFT,
        Op::FxMapSize => {
            if sim_world.rts_record.map.is_none() {
                0
            } else {
                rec::world_map_rts(sim_world).size as i64
            }
        }
        Op::FxActiveGroup => (|world: &ee_sim::World| {
            let Some(player) = ee_sim::world::WorldView::from_world(world).and_then(|v| v.current_player()) else {
                return 0;
            };
            ee_sim::units::player_lists::active_group(world, player.key()).map_or(0, |group| group.to_raw() as i64)
        })(sim_world),
        Op::FxGroupUnitCount => ee_sim::ids::GroupId::from_raw(c.h)
            .map_or(0, |group| ee_sim::units::group_obj::members(sim_world, group).len() as i64),
        Op::FxGroupUnit => ee_sim::ids::GroupId::from_raw(c.h)
            .and_then(|group| ee_sim::units::group_obj::members(sim_world, group).get(i[0] as i32 as usize))
            .map_or(0, |&unit| unit.raw_u64() as i64),
        Op::FxNearestTown => {
            if c.h == 0 {
                0
            } else {
                ee_sim::ids::TownHandle::opt_u64(ee_sim::units::cu_world::find_nearest_town(
                    &mut ee_sim::units::cu_body::game::Game::for_owner(owner),
                    ee_sim::ids::UnitHandle::from_u64(c.h),
                    sim_world,
                )) as i64
            }
        }
        Op::FxGoalAttackTarget => {
            if c.h == 0 {
                return Some(0);
            }
            let attack = ee_sim::combat::goal_attack::attack_of_for(owner, GoalId::from_raw(c.h), sim_world);
            ee_sim::ids::UnitHandle::opt_raw(attack.target) as i64
        }
        Op::Chat => {
            gc::wstr::add_chat_text(b"TEST chat line: the chat display (EEUICChatLine)");
            1
        }
        #[cfg(not(test))]
        Op::PlayerUnit => {
            let world: &ee_sim::World = sim_world;
            PlayerHandle::from_u64(c.h)
                .and_then(|player| ee_sim::units::player_units::player_unit_in(world, player, i[0] as u32))
                .map_or(0, |record| record.as_handle() as i64)
        }
        #[cfg(test)]
        Op::PlayerUnit => 0,
        Op::LastQueued => {
            if c.h == 0 {
                return Some(0);
            }
            rec::try_with_unit_in(
                UnitHandle::from_u64(c.h),
                |u| u.owned_goal_queue(0).and_then(|q| *q.goals.last()?).map_or(0, GoalId::to_raw) as i64,
                sim_world,
            )
            .unwrap_or(0)
        }
        Op::Window => {
            let Some((width, height)) = gc::published_window_size() else { return Some(0) };
            c.i[0] = i64::from(width);
            c.i[1] = i64::from(height);
            1
        }
        Op::FxViewSide => {
            let r = owner.camera.viewport().view_rectangle;
            c.f[0] = match i[0] {
                0 => r.left,
                1 => r.top,
                2 => r.right,
                _ => r.bottom,
            };
            0
        }
        #[cfg(not(test))]
        Op::FxCenterCameraAt => {
            let kind = crate::commands::game_actions::ActionKind::CenterCamera;
            let mut camera = gc::game_actions_cpp_host::GameAction::new(kind);
            crate::commands::game_actions_ffi::set_location(&mut camera, i[0] as i32, i[1] as i32, sim_world);
            0
        }
        #[cfg(test)]
        Op::FxCenterCameraAt => 0,
        Op::FxPickUnit => gc::picker::pick_default_at(owner, [c.f[0], c.f[1]], i[0] as i32, false, sim_world)
            .map_or(0, |unit| unit.raw() as i64),
        Op::FxPointUnitOrTile => {
            let screen = Ge2DPoint { x: c.f[0], y: c.f[1] };
            let pick = gc::utilities::point_unit_or_tile(&owner.camera, screen, true, sim_world);
            c.h2 = TileHandle::opt_u64(pick.tile.and_then(|tile| tile.key()));
            c.f[2] = pick.position.x;
            c.f[3] = pick.position.y;
            c.f[4] = pick.position.z;
            i64::from(pick.hit)
        }
        Op::FxGoalKind => {
            GoalId::from_raw(c.h).and_then(|goal| gc::goal_kind(goal, sim_world)).map_or(0, |kind| kind as i64)
        }
        Op::FxGoalGatherResource | Op::FxGoalPatrolTarget | Op::FxGoalPatrolGroup if c.h == 0 => 0,
        Op::FxGoalGatherResource => {
            UnitHandle::opt_u64(ee_sim::units::gather::gather_units_in(sim_world, GoalId::from_raw(c.h)).0) as i64
        }
        Op::FxGoalPatrolTarget => {
            UnitHandle::opt_u64(ee_sim::units::patrol::route_in(sim_world, GoalId::from_raw(c.h)).1) as i64
        }
        Op::FxGoalPatrolGroup => {
            ee_sim::units::patrol::route_in(sim_world, GoalId::from_raw(c.h)).0.map_or(0, |group| group.to_raw() as i64)
        }
        Op::FxGoalLocationAt => {
            if c.h == 0 {
                c.f[0] = 0.0;
                return Some(0);
            }
            let pt: Ge3DPoint = ee_sim::units::goal_calls::location_goal_point_in(sim_world, GoalId::from_raw(c.h));
            c.f[0] = if i[0] == 0 { pt.x } else { pt.y };
            0
        }
        Op::FxGoalGroundAt => {
            if c.h == 0 {
                c.f[0] = 0.0;
                return Some(0);
            }
            let pt: Ge3DPoint = sys::ground_target_point_for(owner, GoalId::from_raw(c.h), sim_world);
            c.f[0] = if i[0] == 0 { pt.x } else { pt.y };
            0
        }
        Op::FxBuildQueueSize => {
            if c.h == 0 {
                0
            } else {
                crate::gamecpp::records::with_unit(
                    UnitHandle::from_u64(c.h),
                    |rec| rec.complex.citizen_build_queue.len(),
                    sim_world,
                ) as i64
            }
        }
        Op::FxBuildQueueAt => {
            if c.h == 0 || i[0] < 0 {
                return Some(0);
            }
            let index = i[0] as usize;
            rec::with_unit(
                UnitHandle::from_u64(c.h),
                |u| u.complex.citizen_build_queue.get(index).copied().flatten(),
                sim_world,
            )
            .map_or(0, |id| UnitHandle::opt_raw(sim_world.units().key_of(id)) as i64)
        }

        Op::FxLobbyOpen => i64::from(crate::lobby::shell::is_open()),
        _ => return None,
    };
    Some(r)
}

pub(super) fn ally(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: usize,
    other: usize,
    sim_world: &mut ee_sim::World,
) {
    let Some(other) = PlayerHandle::from_raw(other) else { return };
    let Some(refs) = ee_sim::units::player::refs_of(owner, PlayerHandle::from_u64(player as u64)) else { return };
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
        sys::ee_units_pm_step0(owner, kind, unit, sim_world);
    }
}

/// Direct Rust answers for [`EeSimDriverSed`] cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sed`.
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
            // The digest uses zero-based slots, while player_mut expects a one-based player ID.
            let Some(id) = i32::try_from(a[0]).ok().and_then(|i| i.checked_add(1)) else { return Some(0) };
            gc::global_objects::with_world_options(&sim_world.shared, |options| {
                options.player_mut(id).map_or(0, |slot| {
                    if op == O::OptionsPlayerColor {
                        slot.color as i64
                    } else {
                        i64::from(slot.b36)
                    }
                })
            })
        }
        O::PlayerResourceCap => {
            if p == 0 || a[0] < 0 || (a[0] as usize) >= 7 {
                0
            } else {
                rec::player_saved(p, sim_world).resource_caps[a[0] as usize] as i64
            }
        }
        O::PlayerEnemy => {
            if p == 0 || a[0] < 0 || (a[0] as usize) >= 17 {
                0
            } else {
                rec::player_saved(p, sim_world).enemies[a[0] as usize] as i32 as i64
            }
        }
        O::TerrainColorType => {
            gc::db_media::editor_terrain(a[0] as i32).map_or(0, |terrain| i64::from(terrain.color_type))
        }
        _ => return None,
    };
    Some(r)
}

/// Direct Rust answers for [`EeSimDriverSed`] text cases moved out of `EETestFixture.cpp`'s `ee_simcpp_sed_text`.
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
        O::PlayerName => crate::civilization::profile::Text::Name.read(p as u64, sim_world),
        O::PlayerCivilizationFile => crate::civilization::profile::Text::File.read(p as u64, sim_world),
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
        assert_eq!(K_ACTION_GET_NEXT_PATROL_POINT, 8020);
        assert_eq!(K_MODIFIER_SHIFT, 1);
    }

    #[test]
    fn shift_modifier_direct() {
        let sim_world = &mut ee_sim::World::new();
        let mut call = EeFixtureCall { op: EeFixtureOp::FxShiftModifier, h: 0, h2: 0, i: [0; 6], f: [0.0; 6] };
        assert_eq!(fixture_direct(crate::sim_world::cell(), &mut call, sim_world), Some(1));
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
        let mk = |op| EeFixtureCall { op, h: 0, h2: 0, i: [0; 6], f: [0.0; 6] };
        for op in [
            EeFixtureOp::CanGetTo,
            EeFixtureOp::FxMouseX,
            EeFixtureOp::FxMouseY,
            EeFixtureOp::FxTileSeenByLocal,
            EeFixtureOp::CanDelete,
            EeFixtureOp::Distance,
            EeFixtureOp::PatrolAction,
            EeFixtureOp::FxMapSize,
            EeFixtureOp::FxActiveGroup,
            EeFixtureOp::FxGroupUnitCount,
            EeFixtureOp::FxGroupUnit,
            EeFixtureOp::FxNearestTown,
            EeFixtureOp::FxGoalAttackTarget,
            EeFixtureOp::LastQueued,
            EeFixtureOp::Window,
            EeFixtureOp::FxGoalKind,
            EeFixtureOp::FxBuildQueueSize,
            EeFixtureOp::FxBuildQueueAt,
        ] {
            let mut c = mk(op);
            assert_eq!(fixture_direct(crate::sim_world::cell(), &mut c, sim_world), Some(0), "fixture_direct({op:?})");
        }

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
