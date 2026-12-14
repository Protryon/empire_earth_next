//! Game services used by scenario effects. The game supplies a concrete implementation at the
//! scenario entry point. No registration or shared transient state is needed.

use crate::ids::TechNodeId;
use ee_base::math::types::Ge3DPoint;

/// Presentation and game services for effects. The caller supplies the game
/// type, leaving the scenario run and its mutable state in the simulation.
pub trait ScenarioServices {
    fn remove_player(won: bool, player: u32);
    fn update_active_units();
    fn set_time_of_day(hour: f32);
    fn set_game_speed(speed: f32);
    fn redraw_minimap();
    fn enable_environment(enabled: bool);
    fn start_camera_path();
    fn move_camera(units: [usize; 2], points: [Ge3DPoint; 2], tracking: [bool; 2], duration: f32, zoom: f32);
    fn camera_offset() -> Ge3DPoint;
    fn unit_focus(unit: usize) -> Ge3DPoint;
    fn unit_turn(unit: usize) -> ee_base::math::types::GeTransformation;
    fn append_camera_key(key: crate::scenario::store::ScenarioCameraKey);
    fn has_main_form() -> bool;
    fn refresh_group();
    fn add_civilization_points(player: u32, points: i32);
    fn blink_civilization();
    fn blink_scenario();
    fn scenario_form() -> usize;
    fn fade_screen(visible: bool);
    fn register_sound(sample: u32, instance: u32);
}

pub trait EffectBindings {
    /// Submit grants and farm replants synchronously, before the effect continues.
    fn unit_action(action: crate::units::uu_body::UnitAction);
    fn acknowledge(player: u64, sound: u64);
    fn play_creation_sound(sound: u64);
    fn scenario_sound(index: u32) -> usize;
    fn play_scenario_sound(sound: usize);
    fn sound_path() -> Vec<u8>;
    fn load_sound(path: &[u8]) -> (u32, u32);
    fn chat_log(text: &[u8], color: u32);
    fn display(text: &[u8]);
    fn graphic(index: u32) -> usize;
    fn load_graphic(graphic: usize);
    fn unload_graphic(graphic: usize);
    fn weather(tiles: &[[i32; 2]], graphic: usize);
    fn placed(point: &Ge3DPoint, graphic: usize);
    fn between(units: [u64; 2], graphic: usize);
    fn on_unit(unit: u64, graphic: usize);
    fn needs_media(node: TechNodeId) -> bool;
}

use crate::ids::ScenarioElementId;
#[cfg(not(test))]
use crate::ids::{ScenarioMessageId, StatsHandle};
fn effect_technology(id: Option<ScenarioElementId>) -> Option<i32> {
    crate::scenario::store::with_effect(id?, |e| e.mFields.mTechnology)
}

#[cfg(not(test))]
pub(super) use live::{apply, text};

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::scenario::world_route::WorldOp;
    use crate::scenario::world_views::{mutate_complex, player_handle};
    use crate::scenario::{run_state::EeScenarioRun, store};
    use crate::units::rec;
    use std::ffi::c_void;

    fn player(index: i64) -> u64 {
        player_handle(index).unwrap_or(0)
    }

    fn resolve_unit(id: i64) -> u64 {
        crate::world::game_hooks::world_unit(id as u32)
    }

    fn effect_id(head: &EeScenarioRun) -> Option<ScenarioElementId> {
        ScenarioElementId::from_raw(head.ctx.effect as usize as u64)
    }

    /// The published text belongs to this run. Nested effects have their own buffers.
    pub(crate) fn text<G: EffectBindings>(
        ctx: &mut crate::scenario::host::ScenarioHostTarget<'_>,
        op: WorldOp,
        manager: impl FnOnce() -> Option<crate::ids::ScenarioManagerId>,
    ) -> i64 {
        match op {
            WorldOp::TextFlare(arg0, arg1, arg2) => {
                let pl = arg0 as u64;
                crate::units::player_events::player_add(pl, (arg1 as i32, arg2 as i32), 3, pl, -1, true);
                return 0;
            }
            WorldOp::CuQueueGarrison => {
                let cx = rec::complex_handle(ctx.host().unit as u64);
                let goal = crate::units::goal_calls::new_load(
                    crate::unit_ids::EEUnitGoalKind::kGoalLoadGarrison as u8,
                    false,
                    cx,
                    &[],
                );
                crate::units::goals::ee_units_unit_queue_goal(cx, goal as u64, 0);
                return 0;
            }
            _ => {}
        }
        let Some(head) = ctx.run_mut() else { return 0 };
        let file_name =
            || effect_id(head).and_then(|id| store::with_effect(id, |e| e.mFileName.bytes_vec())).unwrap_or_default();
        match op {
            WorldOp::SoundLoad => {
                let file_name = file_name();
                let mut path = b"Sounds\\".to_vec();
                path.extend_from_slice(&G::sound_path());
                path.extend_from_slice(&file_name);
                let (sample, instance) = G::load_sound(&path);
                return ((sample as u64) | ((instance as u64) << 32)) as i64;
            }
            WorldOp::SectionAppend(arg0) => {
                let desc = effect_id(head)
                    .and_then(|id| store::with_effect(id, |e| e.mDescription.bytes_vec()))
                    .unwrap_or_default();
                if let Some(mid) = manager() {
                    store::with_manager_mut(mid, |mgr| {
                        let sec = mgr.media_strings.section(arg0 as usize);
                        let mut text = sec.bytes_vec();
                        text.push(b'\n');
                        text.extend_from_slice(&desc);
                        sec.assign_bytes(&text);
                    });
                }
            }
            WorldOp::MsgText(arg0) => {
                if let Some(mid) = ScenarioMessageId::from_raw(arg0 as u64) {
                    let head_text = head.text.bytes_vec();
                    store::with_message_mut(mid, |msg| {
                        let mut text = msg.mText.bytes_vec();
                        text.extend_from_slice(&head_text);
                        msg.mText.assign_bytes(&text);
                    });
                }
            }
            WorldOp::MsgSound(arg0) => {
                if let Some(mid) = ScenarioMessageId::from_raw(arg0 as u64) {
                    let file_name = file_name();
                    let mut text = G::sound_path();
                    text.extend_from_slice(&file_name);
                    store::with_message_mut(mid, |msg| msg.mSound.assign_bytes(&text));
                }
            }
            WorldOp::TextChatLog(arg0) => G::chat_log(&head.text.bytes_vec(), arg0 as u32),
            WorldOp::TextChatBox => G::display(&head.text.bytes_vec()),
            _ => {}
        }
        0
    }

    fn tree(player_index: i64) -> usize {
        crate::tech::tree_objects::player_tree(player(player_index) as usize)
    }

    fn node(player_index: i64, id: i32) -> TechNodeId {
        crate::tech::tree_objects::tree_get(tree(player_index), id).expect("the tree's tech node")
    }

    pub(crate) fn apply<G: EffectBindings>(head: &mut EeScenarioRun, op: WorldOp) -> i64 {
        use crate::tech::{store as tech, tree_objects};
        let cx_of = |id| rec::complex_handle(resolve_unit(id));
        let effect_tech = || effect_technology(effect_id(head)).expect("the running effect");
        match op {
            WorldOp::PlanWall(arg0, arg1) => {
                let loc = head.state.mCreateLocation;
                crate::units::uu_ffi::plan_wall(
                    loc.x,
                    loc.y,
                    loc.x,
                    loc.y,
                    arg0 as u64,
                    player(arg1),
                    crate::units::uu_world::WallPlacement::Complete(&mut |unit| {
                        crate::units::cu_body::game::set_built_with_input(unit, true, false, true, |unit_id| {
                            G::unit_action(crate::units::uu_body::UnitAction::Replant { unit_id });
                        });
                    }),
                    true,
                    &mut head.wall_pieces,
                );
            }
            WorldOp::PiecesFirst => return head.wall_pieces[0] as i64,
            WorldOp::PiecesClear => head.wall_pieces.clear(),
            WorldOp::Pending(arg0) => {
                crate::units::player_units::add_pending_units(player(arg0), false, true);
            }
            WorldOp::Sound(arg0) | WorldOp::CreationSoundPlay(arg0) => {
                let sound = rec::with_unit_upgrade(arg0 as u64, |u| u.links.mCreationSound.raw()).unwrap_or(0);
                if matches!(op, WorldOp::Sound(..)) {
                    return i64::from(sound != 0);
                }
                if sound != 0 {
                    G::play_creation_sound(sound as u64);
                }
            }
            WorldOp::Convert(arg0, arg1) => {
                crate::units::uu_body::game::convert(resolve_unit(arg0), arg1, false, G::unit_action);
            }
            WorldOp::GfxBetween(arg0, arg1) => G::between(
                [crate::world::game_hooks::world_unit(arg0), crate::world::game_hooks::world_unit(arg1)],
                head.state.lists().graphic,
            ),
            WorldOp::GfxUnit(arg0) => {
                G::on_unit(crate::world::game_hooks::world_unit(arg0), head.state.lists().graphic)
            }
            WorldOp::GfxEnd => G::unload_graphic(head.state.lists().graphic),
            WorldOp::RenameUnit(arg0) | WorldOp::RenameClass(arg0, _) => {
                let Some(eid) = effect_id(head) else { return 0 };
                let Some(name) = store::with_effect(eid, |eff| eff.mNewName.clone()) else {
                    return 0;
                };
                let rename_unit = matches!(op, WorldOp::RenameUnit(..));
                let target = if rename_unit { resolve_unit(arg0) } else { player(arg0) };
                crate::scenario::world_views::write_world(|world| {
                    let stats = if rename_unit {
                        rec::unit_in(world, target).map(|u| StatsHandle::opt_u64(u.unit.mStats))
                    } else {
                        let WorldOp::RenameClass(_, arg1) = op else {
                            return;
                        };
                        u16::try_from(arg1).ok().map(crate::ids::ClassId::new).and_then(|id| world.class(id)).and_then(
                            |cls| {
                                world
                                    .player_by_handle(target)?
                                    .objects
                                    .upgrades
                                    .get(cls.fields.mUnitType as usize)
                                    .copied()
                            },
                        )
                    };
                    if let Some(upgrade) = stats.and_then(|h| world.upgrade_mut(h)) {
                        upgrade.name_mut().assign(&name);
                    }
                });
            }
            WorldOp::DisplayEmpty => G::display(&[]),
            WorldOp::FoundCanGather(arg0, arg1) => {
                let u = resolve_unit(arg1);
                let Some((x, y)) = rec::with_unit(u, |u| (u.rts.mTileX, u.rts.mTileY)) else { return 0 };
                return i64::from(crate::units::eu_body::game::run_can_gather(
                    (head.state.mFound[arg0 as usize] as u64, u),
                    (x as i64, y as i64),
                    (true, false),
                ));
            }
            WorldOp::UgoalCast(arg0, arg1, arg2, arg3, arg4) => {
                let cal = head.state.lists().calamities[arg4 as usize];
                let goal = crate::units::goal_calls::calamity(
                    true,
                    cx_of(arg0),
                    if arg1 < 0 { 0 } else { resolve_unit(arg1) },
                    [arg2 as i32, arg3 as i32],
                    (cal) as i32,
                );
                head.state.mUnitGoal = goal;
                return goal as i64;
            }
            WorldOp::UgoalFace(arg0, arg1) => {
                let Some(loc) = rec::with_unit(cx_of(arg0), |u| u.physical_model.location) else { return 0 };
                let goal = crate::units::goal_calls::ee_units_goal_new_location(
                    true,
                    loc.m[0][3],
                    loc.m[1][3],
                    loc.m[2][3],
                    true,
                    true,
                    crate::scenario::world_route::ee_scenario_bits_f32(arg1),
                    false,
                    0,
                );
                head.state.mUnitGoal = goal;
                return goal as i64;
            }
            WorldOp::ApplyAcknowledge(arg0) => {
                let u = crate::units::group_host::ee_units_group_unit(head.state.mGroup, 0) as u64;
                let Some(stats) = rec::with_unit(u, |u| StatsHandle::opt_u64(u.unit.mStats)) else {
                    return 0;
                };
                let sound = crate::units::upgrade_media::game::sound(stats, false, -1);
                G::acknowledge(player(arg0), sound);
            }
            WorldOp::QueueAddTime(arg0, arg1, arg2) => {
                let cx = cx_of(arg0);
                let now = crate::units::goal_obj::game_time();
                crate::units::goals::with_queue(cx, arg1 as usize, |queue| queue.add_time(arg2 as i32, now));
            }
            WorldOp::CalClear => head.state.lists().calamities.clear(),
            WorldOp::NodeIds(arg0) => {
                let Some(tid) = crate::ids::TechTreeId::from_raw(tree(arg0) as u64) else { return 0 };
                let ids = tech::with(|s| {
                    let mut ids = Vec::new();
                    for &epoch in s.tree_fields(tid).epochs() {
                        if let Some(lists) = s.lists(epoch) {
                            ids.extend(lists.nodes.keys().copied());
                        }
                    }
                    ids
                });
                head.state.lists().node_ids.extend(ids);
            }
            WorldOp::NodeCount => return head.state.lists().node_ids.len() as i64,
            WorldOp::NodeCalamity(arg0, arg1) | WorldOp::ApplyNodeAvailable(arg0, arg1) => {
                let id = head.state.lists().node_ids[arg1 as usize];
                let n = node(arg0, id);
                if matches!(op, WorldOp::NodeCalamity(..)) {
                    return tech::data_fields(n).expect("a loaded tech node").mCalamity as i64;
                }
                return i64::from(
                    tree_objects::walk_node(n, crate::tech::nodes::EeTechNodeOp::IsAvailable, 0, false, 0) != 0,
                );
            }
            WorldOp::CalPush(arg0) => {
                let lists = head.state.lists();
                lists.calamities.push(lists.node_ids[arg0 as usize]);
            }
            WorldOp::CalCount => return head.state.lists().calamities.len() as i64,
            WorldOp::CalContains(arg0, arg1, arg2) => {
                let id = head.state.lists().calamities[arg2 as usize];
                let n = node(arg1, id);
                let Some(ut) = rec::with_unit_class(cx_of(arg0), |_, k| k.fields.mUnitType as i32) else {
                    return 0;
                };
                return i64::from(
                    tree_objects::with_node_data(n, |d| d.contains_class(ut)).expect("a loaded tech node's data"),
                );
            }
            WorldOp::BehaviorIs(arg0, arg1) | WorldOp::SetBehavior(arg0, arg1) => {
                let b = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, arg1 as usize);
                if matches!(op, WorldOp::BehaviorIs(..)) {
                    return i64::from(
                        rec::with_unit(cx_of(arg0), |u| {
                            crate::world::unit_fields::behavior_ptr(u.complex.mBehavior).cast::<c_void>()
                                == b.cast_const()
                        })
                        .unwrap_or(false),
                    );
                }
                mutate_complex(resolve_unit(arg0), |u| {
                    u.complex.mBehavior = crate::world::unit_fields::behavior_id_from_index(arg1 as usize)
                });
                return b as usize as i64;
            }
            WorldOp::SetGameResult(arg0, arg1) => {
                crate::units::player_rest::set_game_result(
                    &mut crate::units::player_rest::game::Game,
                    player(arg0),
                    arg1 as i32,
                );
            }
            WorldOp::TechReplaceQueued(arg0) | WorldOp::TechNeedsMedia(arg0) | WorldOp::TechLoadMedia(arg0) => {
                let n = node(i64::from(arg0), effect_tech());
                if matches!(op, WorldOp::TechNeedsMedia(..)) {
                    return i64::from(G::needs_media(n) && !tech::fields(n).mIsUnitMediaLoaded);
                }
                let class = tech::data_fields(n).expect("a loaded tech node").mUnitClass;
                if matches!(op, WorldOp::TechReplaceQueued(..)) {
                    let cls = crate::scenario::world_views::read_world(|world| {
                        world.unit_classes().handle_at(class as usize)
                    })
                    .unwrap_or(0);
                    crate::units::uu_body::replace_queued_technology(
                        &mut crate::units::uu_body::game::host(),
                        player(i64::from(arg0)),
                        cls,
                        100000,
                    );
                } else {
                    crate::units::host_fwd::player_class_media(
                        player(i64::from(arg0)),
                        class,
                        crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                    );
                }
            }
            WorldOp::GfxGet(arg0) => {
                let eff = G::graphic(arg0);
                head.state.lists().graphic = eff;
                return eff as i64;
            }
            WorldOp::GfxLoad => G::load_graphic(head.state.lists().graphic),
            WorldOp::TilesClear => head.state.lists().tiles.clear(),
            WorldOp::TilesPush(arg0, arg1) => head.state.lists().tiles.push([arg0, arg1]),
            WorldOp::WeatherCreate => {
                let lists = head.state.lists();
                G::weather(&lists.tiles, lists.graphic);
            }
            WorldOp::PlacedCreate => {
                let graphic = head.state.lists().graphic;
                G::placed(&head.state.mPoint, graphic);
            }
            WorldOp::Set2DFromT(arg0) => {
                let nx = head.state.mTransformation.m[0][3];
                let ny = head.state.mTransformation.m[1][3];
                mutate_complex(resolve_unit(arg0), |u| {
                    let p = &mut u.complex.mU0DC;
                    if p.x != nx || p.y != ny {
                        p.x = nx;
                        p.y = ny;
                    }
                });
            }
            WorldOp::SelectedLocally(arg0) => {
                let cx = cx_of(arg0);
                let pl = rec::unit_player_handle(cx);
                if Some(pl) == crate::units::cu_view::current_player() {
                    let grp = crate::units::player_lists::active_group(pl);
                    return i64::from(crate::units::group_obj::contains(grp.cast(), cx));
                }
            }
            WorldOp::TOrientHeading(arg0) => {
                let Some(loc) = rec::with_unit(cx_of(arg0), |u| u.physical_model.location) else { return 0 };
                let yaw = ee_base::math::ffi::ee_ge_um_arctan2(loc.m[1][0], loc.m[0][0]);
                head.state.mTransformation.set_orientation(
                    ee_base::math::transform::RotationOrder::Ypr,
                    yaw,
                    head.state.mPitch,
                    head.state.mRoll,
                );
            }
            WorldOp::TSetLocation(arg0) => {
                mutate_complex(resolve_unit(arg0), |u| u.physical_model.location = head.state.mTransformation)
            }
            _ => {}
        }
        0
    }
}
#[cfg(test)]
mod effect_tech_tests {
    use super::*;

    /// WX_TECH_NEEDS_MEDIA / WX_TECH_LOAD_MEDIA / WX_TECH_REPLACE_QUEUED read the running effect's technology from
    /// the scenario store by its element id (the context's `effect`), as the game's runs set it.
    #[test]
    fn the_running_effect_s_technology_is_read_by_its_id() {
        use crate::scenario::{lists::EE_SCENARIO_LIST_EFFECTS, store};
        let id = store::new_element(EE_SCENARIO_LIST_EFFECTS).expect("an effect");
        store::with_effect_mut(id, |e| e.mFields.mTechnology = 37).expect("live effect");
        assert_eq!(effect_technology(Some(id)), Some(37));
        store::remove_element(id);
        assert_eq!(effect_technology(Some(id)), None);
        assert_eq!(effect_technology(None), None);
    }
}
