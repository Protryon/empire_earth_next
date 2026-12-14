//! Game services used by scenario effects. The game supplies a concrete implementation at the
//! scenario entry point. No registration or shared transient state is needed.

use crate::ids::TechNodeId;
use ee_base::math::types::Ge3DPoint;

pub trait EffectBindings {
    /// Submit grants and farm replants synchronously, before the effect continues.
    fn unit_action(action: crate::units::uu_body::UnitAction);
    fn acknowledge(player: u64, sound: u64);
    fn play_creation_sound(sound: u64);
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
        op: u32,
        a: &[i64; 6],
        manager: impl FnOnce() -> Option<crate::ids::ScenarioManagerId>,
    ) -> i64 {
        use crate::scenario::effect_text::*;
        match op {
            EE_SCENARIO_WY_FLARE => {
                let pl = a[0] as u64;
                crate::units::player_events::player_add(pl, (a[1] as i32, a[2] as i32), 3, pl, -1, true);
                return 0;
            }
            EE_SCENARIO_WY_CU_QUEUE_GARRISON => {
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
            EE_SCENARIO_WY_SOUND_LOAD => {
                let file_name = file_name();
                let mut path = b"Sounds\\".to_vec();
                path.extend_from_slice(&G::sound_path());
                path.extend_from_slice(&file_name);
                let (sample, instance) = G::load_sound(&path);
                return ((sample as u64) | ((instance as u64) << 32)) as i64;
            }
            EE_SCENARIO_WY_SECTION_APPEND => {
                let desc = effect_id(head)
                    .and_then(|id| store::with_effect(id, |e| e.mDescription.bytes_vec()))
                    .unwrap_or_default();
                if let Some(mid) = manager() {
                    store::with_manager_mut(mid, |mgr| {
                        let sec = mgr.media_strings.section(a[0] as usize);
                        let mut text = sec.bytes_vec();
                        text.push(b'\n');
                        text.extend_from_slice(&desc);
                        sec.assign_bytes(&text);
                    });
                }
            }
            EE_SCENARIO_WY_MSG_TEXT => {
                if let Some(mid) = ScenarioMessageId::from_raw(a[0] as u64) {
                    let head_text = head.text.bytes_vec();
                    store::with_message_mut(mid, |msg| {
                        let mut text = msg.mText.bytes_vec();
                        text.extend_from_slice(&head_text);
                        msg.mText.assign_bytes(&text);
                    });
                }
            }
            EE_SCENARIO_WY_MSG_SOUND => {
                if let Some(mid) = ScenarioMessageId::from_raw(a[0] as u64) {
                    let file_name = file_name();
                    let mut text = G::sound_path();
                    text.extend_from_slice(&file_name);
                    store::with_message_mut(mid, |msg| msg.mSound.assign_bytes(&text));
                }
            }
            EE_SCENARIO_WY_CHAT_LOG => G::chat_log(&head.text.bytes_vec(), a[0] as u32),
            EE_SCENARIO_WY_CHAT_BOX => G::display(&head.text.bytes_vec()),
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

    pub(crate) fn apply<G: EffectBindings>(head: &mut EeScenarioRun, op: u32, a: &[i64; 6]) -> i64 {
        use crate::scenario::effect::*;
        use crate::scenario::world_compose::*;
        use crate::tech::{store as tech, tree_objects};
        let cx_of = |id| rec::complex_handle(resolve_unit(id));
        let effect_tech = || effect_technology(effect_id(head)).expect("the running effect");
        match op {
            EE_SCENARIO_WC_PLAN_WALL => {
                let loc = head.state.mCreateLocation;
                crate::units::uu_ffi::plan_wall(
                    loc.x,
                    loc.y,
                    loc.x,
                    loc.y,
                    a[0] as u64,
                    player(a[1]),
                    crate::units::uu_world::WallPlacement::Complete(&mut |unit| {
                        crate::units::cu_body::game::set_built_with_input(unit, true, false, true, |unit_id| {
                            G::unit_action(crate::units::uu_body::UnitAction::Replant { unit_id });
                        });
                    }),
                    true,
                    &mut head.wall_pieces,
                );
            }
            EE_SCENARIO_WC_PIECES_FIRST => return head.wall_pieces[0] as i64,
            EE_SCENARIO_WC_PIECES_CLEAR => head.wall_pieces.clear(),
            EE_SCENARIO_WC_PENDING => {
                crate::units::player_units::add_pending_units(player(a[0]), false, true);
            }
            EE_SCENARIO_WC_SOUND | EE_SCENARIO_WC_SOUND_PLAY => {
                let sound = rec::with_unit_upgrade(a[0] as u64, |u| u.links.mCreationSound.raw()).unwrap_or(0);
                if op == EE_SCENARIO_WC_SOUND {
                    return i64::from(sound != 0);
                }
                if sound != 0 {
                    G::play_creation_sound(sound as u64);
                }
            }
            EE_SCENARIO_WORLD_CONVERT => {
                crate::units::uu_body::game::convert(resolve_unit(a[0]), a[1], false, G::unit_action);
            }
            EE_SCENARIO_WORLD_GFX_BETWEEN => {
                G::between([resolve_unit(a[0]), resolve_unit(a[1])], head.state.lists().graphic)
            }
            EE_SCENARIO_WORLD_GFX_UNIT => G::on_unit(resolve_unit(a[0]), head.state.lists().graphic),
            EE_SCENARIO_WORLD_GFX_END => G::unload_graphic(head.state.lists().graphic),
            EE_SCENARIO_WORLD_RENAME_UNIT | EE_SCENARIO_WORLD_RENAME_CLASS => {
                let Some(eid) = effect_id(head) else { return 0 };
                let Some(name) = store::with_effect(eid, |eff| eff.mNewName.clone()) else {
                    return 0;
                };
                let rename_unit = op == EE_SCENARIO_WORLD_RENAME_UNIT;
                let target = if rename_unit { resolve_unit(a[0]) } else { player(a[0]) };
                crate::scenario::world_views::write_world(|world| {
                    let stats = if rename_unit {
                        rec::unit_in(world, target).map(|u| StatsHandle::opt_u64(u.unit.mStats))
                    } else {
                        u16::try_from(a[1]).ok().map(crate::ids::ClassId::new).and_then(|id| world.class(id)).and_then(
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
            EE_SCENARIO_WORLD_DISPLAY_EMPTY => G::display(&[]),
            EE_SCENARIO_WX_FOUND_CAN_GATHER => {
                let u = resolve_unit(a[1]);
                let Some((x, y)) = rec::with_unit(u, |u| (u.rts.mTileX, u.rts.mTileY)) else { return 0 };
                return i64::from(crate::units::eu_body::game::run_can_gather(
                    (head.state.mFound[a[0] as usize] as u64, u),
                    (x as i64, y as i64),
                    (true, false),
                ));
            }
            EE_SCENARIO_WX_UGOAL_CAST => {
                let cal = head.state.lists().calamities[a[4] as usize];
                let goal = crate::units::goal_calls::ee_units_goal_new_call(
                    11,
                    true,
                    crate::units::rust_goal::EE_UNITS_GOAL_NEW_CALAMITY,
                    cx_of(a[0]),
                    if a[1] < 0 { 0 } else { resolve_unit(a[1]) },
                    a[2] as i32 as i64,
                    a[3] as i32 as i64,
                    cal as i64,
                );
                head.state.mUnitGoal = goal;
                return goal as i64;
            }
            EE_SCENARIO_WX_UGOAL_FACE => {
                let Some(loc) = rec::with_unit(cx_of(a[0]), |u| u.physical_model.location) else { return 0 };
                let goal = crate::units::goal_calls::ee_units_goal_new_location(
                    true,
                    loc.m[0][3],
                    loc.m[1][3],
                    loc.m[2][3],
                    true,
                    true,
                    crate::scenario::world_route::ee_scenario_bits_f32(a[1]),
                    false,
                    0,
                );
                head.state.mUnitGoal = goal;
                return goal as i64;
            }
            EE_SCENARIO_WX_ACKNOWLEDGE => {
                let u = crate::units::group_host::ee_units_group_unit(head.state.mGroup, 0) as u64;
                let Some(stats) = rec::with_unit(u, |u| StatsHandle::opt_u64(u.unit.mStats)) else {
                    return 0;
                };
                let sound = crate::units::upgrade_media::game::sound(stats, false, -1);
                G::acknowledge(player(a[0]), sound);
            }
            EE_SCENARIO_WX_QUEUE_ADD_TIME => {
                let cx = cx_of(a[0]);
                let now = crate::units::goal_obj::game_time();
                crate::units::goals::with_queue(cx, a[1] as usize, |queue| queue.add_time(a[2] as i32, now));
            }
            EE_SCENARIO_WX_CAL_CLEAR => head.state.lists().calamities.clear(),
            EE_SCENARIO_WX_NODE_IDS => {
                let Some(tid) = crate::ids::TechTreeId::from_raw(tree(a[0]) as u64) else { return 0 };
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
            EE_SCENARIO_WX_NODE_COUNT => return head.state.lists().node_ids.len() as i64,
            EE_SCENARIO_WX_NODE_CALAMITY | EE_SCENARIO_WX_NODE_AVAILABLE => {
                let id = head.state.lists().node_ids[a[1] as usize];
                let n = node(a[0], id);
                if op == EE_SCENARIO_WX_NODE_CALAMITY {
                    return tech::data_fields(n).expect("a loaded tech node").mCalamity as i64;
                }
                return i64::from(
                    tree_objects::walk_node(n, crate::tech::nodes::EeTechNodeOp::IsAvailable, 0, false, 0) != 0,
                );
            }
            EE_SCENARIO_WX_CAL_PUSH => {
                let lists = head.state.lists();
                lists.calamities.push(lists.node_ids[a[0] as usize]);
            }
            EE_SCENARIO_WX_CAL_COUNT => return head.state.lists().calamities.len() as i64,
            EE_SCENARIO_WX_CAL_CONTAINS => {
                let id = head.state.lists().calamities[a[2] as usize];
                let n = node(a[1], id);
                let Some(ut) = rec::with_unit_class(cx_of(a[0]), |_, k| k.fields.mUnitType as i32) else {
                    return 0;
                };
                return i64::from(
                    tree_objects::with_node_data(n, |d| d.contains_class(ut)).expect("a loaded tech node's data"),
                );
            }
            EE_SCENARIO_WX_BEHAVIOR_IS | EE_SCENARIO_WX_SET_BEHAVIOR => {
                let b = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, a[1] as usize);
                if op == EE_SCENARIO_WX_BEHAVIOR_IS {
                    return i64::from(
                        rec::with_unit(cx_of(a[0]), |u| {
                            crate::world::unit_fields::behavior_ptr(u.complex.mBehavior).cast::<c_void>()
                                == b.cast_const()
                        })
                        .unwrap_or(false),
                    );
                }
                mutate_complex(resolve_unit(a[0]), |u| {
                    u.complex.mBehavior = crate::world::unit_fields::behavior_id_from_index(a[1] as usize)
                });
                return b as usize as i64;
            }
            EE_SCENARIO_WX_SET_GAME_RESULT => {
                crate::units::player_rest::game::run_rest(
                    player(a[0]),
                    crate::units::player_rest::EE_UNITS_PLAYER_REST_SET_GAME_RESULT,
                    (0, a[1], 0),
                );
            }
            EE_SCENARIO_WX_TECH_REPLACE_QUEUED | EE_SCENARIO_WX_TECH_NEEDS_MEDIA | EE_SCENARIO_WX_TECH_LOAD_MEDIA => {
                let n = node(a[0], effect_tech());
                if op == EE_SCENARIO_WX_TECH_NEEDS_MEDIA {
                    return i64::from(G::needs_media(n) && !tech::fields(n).mIsUnitMediaLoaded);
                }
                let class = tech::data_fields(n).expect("a loaded tech node").mUnitClass;
                if op == EE_SCENARIO_WX_TECH_REPLACE_QUEUED {
                    let cls = crate::scenario::world_views::read_world(|world| {
                        world.unit_classes().handle_at(class as usize)
                    })
                    .unwrap_or(0);
                    crate::units::uu_body::game::ee_units_ub_body(
                        crate::units::uu_body::EE_UNITS_UB_DO_REPLACE_QUEUED_TECHNOLOGY,
                        player(a[0]),
                        cls,
                        100000,
                        0,
                        0,
                    );
                } else {
                    crate::units::host_fwd::player_class_media(
                        player(a[0]),
                        class,
                        crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                    );
                }
            }
            EE_SCENARIO_WX_GFX_GET => {
                let eff = G::graphic(a[0] as u32);
                head.state.lists().graphic = eff;
                return eff as i64;
            }
            EE_SCENARIO_WX_GFX_LOAD => G::load_graphic(head.state.lists().graphic),
            EE_SCENARIO_WX_TILES_CLEAR => head.state.lists().tiles.clear(),
            EE_SCENARIO_WX_TILES_PUSH => head.state.lists().tiles.push([a[0] as i32, a[1] as i32]),
            EE_SCENARIO_WX_WEATHER_CREATE => {
                let lists = head.state.lists();
                G::weather(&lists.tiles, lists.graphic);
            }
            EE_SCENARIO_WX_PLACED_CREATE => {
                let graphic = head.state.lists().graphic;
                G::placed(&head.state.mPoint, graphic);
            }
            EE_SCENARIO_WX_SET_2D_FROM_T => {
                let nx = head.state.mTransformation.m[0][3];
                let ny = head.state.mTransformation.m[1][3];
                mutate_complex(resolve_unit(a[0]), |u| {
                    let p = &mut u.complex.mU0DC;
                    if p.x != nx || p.y != ny {
                        p.x = nx;
                        p.y = ny;
                    }
                });
            }
            EE_SCENARIO_WX_SELECTED_LOCALLY => {
                let cx = cx_of(a[0]);
                let pl = rec::unit_player_handle(cx);
                if Some(pl) == crate::units::cu_view::current_player() {
                    let grp = crate::units::player_lists::active_group(pl);
                    return i64::from(crate::units::group_obj::contains(grp.cast(), cx));
                }
            }
            EE_SCENARIO_WX_T_ORIENT_HEADING => {
                let Some(loc) = rec::with_unit(cx_of(a[0]), |u| u.physical_model.location) else { return 0 };
                let yaw = ee_base::math::ffi::ee_ge_um_arctan2(loc.m[1][0], loc.m[0][0]);
                head.state.mTransformation.set_orientation(
                    ee_base::math::transform::RotationOrder::Ypr,
                    yaw,
                    head.state.mPitch,
                    head.state.mRoll,
                );
            }
            EE_SCENARIO_WX_T_SET_LOCATION => {
                mutate_complex(resolve_unit(a[0]), |u| u.physical_model.location = head.state.mTransformation)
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
