//! Live trigger editor actions, scenario records, sorting and navigation.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::editor::editor_records::{Edit, Fields, RecordText};
use crate::editor::editor_world::current_manager;

use crate::editor::editor_trigx::{self as trgx, *};
use crate::hud::hud_direct::resource_string;

/// Look up trigger metadata from the handles produced by this editor request.
fn record(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    p: [usize; 3],
    sim_world: &ee_sim::World,
) -> Option<i32> {
    use crate::editor::editor_trigger::*;
    use ee_sim::ids::{ScenarioCondEntryId, ScenarioEffEntryId, ScenarioElementId};
    const ON: u32 = EE_SCREENS_SETRX_GET + EE_SCREENS_SETR_V_ON as u32;
    const DURATION: u32 = EE_SCREENS_SETRX_GET + EE_SCREENS_SETR_V_DURATION as u32;
    const LOOPING: u32 = EE_SCREENS_SETRX_GET + EE_SCREENS_SETR_V_LOOPING as u32;
    const CINEMATIC: u32 = EE_SCREENS_SETRX_GET + EE_SCREENS_SETR_V_CINEMATIC as u32;
    let trigger = |sim_world: &ee_sim::World| {
        ScenarioElementId::from_raw(p[0] as u64)
            .and_then(|id| Fields::read(owner, id, sim_world)?.trigger())
            .unwrap_or_default()
    };
    let calamity = || {
        crate::ui_runtime::ui_objects::ui().and_then(|ui| {
            crate::gamecpp::calamity_objects::calamity_class_fields(&ui.session.environment.calamities, p[0] as u64)
        })
    };
    Some(match op {
        EE_SCREENS_SETRX_CONDITION_NOT | EE_SCREENS_SETRX_CONDITION_VALUE | EE_SCREENS_SETRX_CONDITION_OPERATOR => {
            ScenarioCondEntryId::from_raw(p[0] as u64)
                .and_then(|id| {
                    let world = &*sim_world;
                    world.scenario().cond_entry(id).copied()
                })
                .map_or(0, |c| match op {
                    EE_SCREENS_SETRX_CONDITION_NOT => c.mIsNot as i32,
                    EE_SCREENS_SETRX_CONDITION_VALUE => c.mValue as i32,
                    _ => c.mOperator,
                })
        }
        EE_SCREENS_SETRX_EFFECT_DELAY | EE_SCREENS_SETRX_EFFECT_INDEX | EE_SCREENS_SETRX_EFFECT_OPERATOR => {
            ScenarioEffEntryId::from_raw(p[0] as u64)
                .and_then(|id| {
                    let world = &*sim_world;
                    world.scenario().eff_entry(id).copied()
                })
                .map_or(0, |e| match op {
                    EE_SCREENS_SETRX_EFFECT_DELAY => e.mDelay as i32,
                    EE_SCREENS_SETRX_EFFECT_INDEX => e.mEffectIndex as i32,
                    _ => e.mOperator,
                })
        }
        ON => trigger(sim_world).mIsOn as i32,
        DURATION => trigger(sim_world).mConditionDuration as i32,
        LOOPING => trigger(sim_world).mIsLooping as i32,
        CINEMATIC => trigger(sim_world).mIsInCinematic as i32,
        // a calamity class's and a graphic effect's records (their casts)
        EE_SCREENS_SEETX_CALAMITY_ID => calamity().map_or(0, |c| c.mID),
        EE_SCREENS_SEETX_CALAMITY_NAME => calamity().map_or(0, |c| c.mNameID),
        _ => return None,
    })
}

/// Keep raw name bytes for the selector models.
pub(crate) fn scenario_names(
    _owner: &crate::sim_world::WorldCell,
    kind: ee_sim::scenario::lists::NameList,
    sim_world: &mut ee_sim::World,
) -> Vec<Vec<u8>> {
    use ee_sim::scenario::lists::names_in;
    let manager = current_manager(sim_world).expect("live manager");
    {
        let world = &mut *sim_world;
        names_in(world.scenario_mut(), manager, kind)
    }
}

pub(crate) fn display_names(
    owner: &crate::sim_world::WorldCell,
    kind: ee_sim::scenario::lists::NameList,
    sim_world: &mut ee_sim::World,
) -> Vec<String> {
    scenario_names(owner, kind, sim_world).into_iter().map(|name| String::from_utf8_lossy(&name).into_owned()).collect()
}

/// `gWorld.mScenarioManager->GetEntry(list, index)` (0 past the end).
pub(crate) fn scenario_entry(
    owner: &crate::sim_world::WorldCell,
    list: ee_sim::scenario::lists::ScenarioElementKind,
    index: u32,
    sim_world: &ee_sim::World,
) -> usize {
    scenario_element(owner, list, index, sim_world).map_or(0, |id| id.to_raw() as usize)
}

pub(crate) fn scenario_element(
    _owner: &crate::sim_world::WorldCell,
    list: ee_sim::scenario::lists::ScenarioElementKind,
    index: u32,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::ScenarioElementId> {
    {
        let world = &*sim_world;
        ee_sim::scenario::store::ScenarioLists::current(world).list(list).get(index as usize).copied()
    }
}

/// Resolve scenario elements by id and borrow the caller's text and object lists.
fn scenario(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    call: &mut Statement<'_>,
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    use crate::editor::editor_trigger::*;
    use ee_sim::ids::ScenarioElementId;
    use ee_sim::scenario::entry::object_set_parent_for;
    use ee_sim::scenario::ids::EE_SCENARIO_SM_CONDITION_OBJECT;
    use ee_sim::scenario::lists::*;
    use ee_sim::scenario::trigger_members::TriggerList;
    const GET_CONDITIONS: u32 = EE_SCREENS_SETRX_GET + EE_SCREENS_SETR_V_CONDITIONS as u32;
    const GET_EFFECTS: u32 = EE_SCREENS_SETRX_GET + EE_SCREENS_SETR_V_EFFECTS as u32;
    const SET_ON: u32 = EE_SCREENS_SETRX_SET + EE_SCREENS_SETR_V_ON as u32;
    const SET_DURATION: u32 = EE_SCREENS_SETRX_SET + EE_SCREENS_SETR_V_DURATION as u32;
    const SET_LOOPING: u32 = EE_SCREENS_SETRX_SET + EE_SCREENS_SETR_V_LOOPING as u32;
    const SET_CINEMATIC: u32 = EE_SCREENS_SETRX_SET + EE_SCREENS_SETR_V_CINEMATIC as u32;
    const EFFECT_TEXT_END: u32 = EE_SCREENS_SEETX_EFFECT_TEXT + 5;
    const SET_EFFECT_TEXT_END: u32 = EE_SCREENS_SEETX_SET_EFFECT_TEXT + 5;
    const CONDITION_TEXT_END: u32 = EE_SCREENS_SEETX_CONDITION_TEXT + 2;
    const SET_CONDITION_TEXT_END: u32 = EE_SCREENS_SEETX_SET_CONDITION_TEXT + 2;
    const RECT_END: u32 = EE_SCREENS_SEARX_RECT + 3;
    let p = call.args;
    let eid = || ScenarioElementId::from_raw(p[0] as u64).expect("live scenario element id");
    let input = call.input;
    let index = |v: i32| v as u32;
    let commit = |edit: Edit<'_>, sim_world: &mut ee_sim::World| {
        edit.commit(owner, eid(), sim_world);
        0
    };
    let text =
        |field: RecordText, sim_world: &mut ee_sim::World| field.read(owner, eid(), sim_world).unwrap_or_default();
    const EFFECT_TEXT: [RecordText; 6] = [
        RecordText::EffectNewName,
        RecordText::EffectMessage,
        RecordText::EffectFile,
        RecordText::EffectDescription,
        RecordText::EffectText,
        RecordText::EffectName,
    ];
    const CONDITION_TEXT: [RecordText; 3] =
        [RecordText::ConditionChat, RecordText::ConditionText, RecordText::ConditionName];
    fn edit_lists<R>(
        _owner: &crate::sim_world::WorldCell,
        edit: impl FnOnce(&mut LiveLists<'_>) -> R,
        sim_world: &mut ee_sim::World,
    ) -> R {
        let manager = current_manager(sim_world).expect("live manager");
        {
            let world = &mut *sim_world;
            edit(&mut LiveLists::in_world(world, manager))
        }
    }
    Some(match op {
        // ee_screenscpp_seetx: the elements and their texts
        EE_SCREENS_SEETX_OBJECT => {
            call.found(scenario_entry(owner, ScenarioElementKind::Objects, index(i[0]), sim_world))
        }
        EE_SCREENS_SEETX_OBJECT_NAME => call.write(&text(RecordText::ObjectName, sim_world)),
        EE_SCREENS_SEETX_TRIGGER => {
            call.found(scenario_entry(owner, ScenarioElementKind::Triggers, index(i[0]), sim_world))
        }
        EE_SCREENS_SEETX_TRIGGER_NAME | EE_SCREENS_SETRX_NAME => call.write(&text(RecordText::TriggerName, sim_world)),
        EE_SCREENS_SEETX_EFFECT_ENTRY => {
            call.found(scenario_entry(owner, ScenarioElementKind::Effects, index(i[0]), sim_world))
        }
        EE_SCREENS_SEETX_CONDITION_ENTRY => {
            call.found(scenario_entry(owner, ScenarioElementKind::Conditions, index(i[0]), sim_world))
        }
        EE_SCREENS_SEETX_EFFECT_TEXT..=EFFECT_TEXT_END => {
            call.write(&text(EFFECT_TEXT[(op - EE_SCREENS_SEETX_EFFECT_TEXT) as usize], sim_world))
        }
        EE_SCREENS_SEETX_SET_EFFECT_TEXT..=SET_EFFECT_TEXT_END => {
            commit(Edit::Text(EFFECT_TEXT[(op - EE_SCREENS_SEETX_SET_EFFECT_TEXT) as usize], input), sim_world)
        }
        EE_SCREENS_SEETX_CONDITION_TEXT..=CONDITION_TEXT_END => {
            call.write(&text(CONDITION_TEXT[(op - EE_SCREENS_SEETX_CONDITION_TEXT) as usize], sim_world))
        }
        EE_SCREENS_SEETX_SET_CONDITION_TEXT..=SET_CONDITION_TEXT_END => {
            commit(Edit::Text(CONDITION_TEXT[(op - EE_SCREENS_SEETX_SET_CONDITION_TEXT) as usize], input), sim_world)
        }
        EE_SCREENS_SEETX_SET_OBJECTS => commit(Edit::Objects(call.ids), sim_world),
        // the manager's lists
        EE_SCREENS_SEETX_SM_SORT => {
            edit_lists(owner, |lists| sort(lists, ScenarioElementKind::from_slot(i[0] as u32)), sim_world);
            0
        }
        EE_SCREENS_SEETX_SM_MOVE => {
            edit_lists(
                owner,
                |lists| move_entry(lists, ScenarioElementKind::from_slot(i[0] as u32), index(i[1]), i[2] != 0),
                sim_world,
            );
            0
        }
        EE_SCREENS_SEETX_SM_DELETE => {
            edit_lists(
                owner,
                |lists| {
                    delete(lists, ScenarioElementKind::from_slot(i[0] as u32), index(i[1]));
                },
                sim_world,
            );
            0
        }
        EE_SCREENS_SEETX_SM_DUPLICATE => {
            edit_lists(
                owner,
                |lists| {
                    duplicate(lists, ScenarioElementKind::from_slot(i[0] as u32), index(i[1]));
                },
                sim_world,
            );
            0
        }
        EE_SCREENS_SEETX_SM_NEW => {
            edit_lists(
                owner,
                |lists| {
                    new(lists, ScenarioElementKind::from_slot(i[0] as u32));
                },
                sim_world,
            );
            0
        }
        // ee_screenscpp_seobx: the object
        EE_SCREENS_SEOBX_SET_PARENT => {
            ({
                let world = &mut *sim_world;
                object_set_parent_for(world, eid(), i[1])
            });
            0
        }
        EE_SCREENS_SEOBX_SET_NAME => commit(Edit::Text(RecordText::ObjectName, input), sim_world),
        EE_SCREENS_SETRX_SET_NAME => commit(Edit::Text(RecordText::TriggerName, input), sim_world),
        EE_SCREENS_SETRX_SET_TEXT => commit(Edit::Text(RecordText::TriggerText, input), sim_world),
        SET_ON => commit(Edit::Enabled(i[0] != 0), sim_world),
        SET_DURATION => commit(Edit::Duration(i[0] as u32), sim_world),
        SET_LOOPING => commit(Edit::Looping(i[0] != 0), sim_world),
        SET_CINEMATIC => commit(Edit::Cinematic(i[0] != 0), sim_world),
        EE_SCREENS_SETRX_TEXT => call.write(&text(RecordText::TriggerText, sim_world)),
        EE_SCREENS_SETRX_CONDITION | EE_SCREENS_SETRX_EFFECT => {
            let id = (|world: &ee_sim::World| {
                let t = world.scenario().element(eid())?.as_trigger()?;
                let index = i[0] as u32 as usize;
                Some(if op == EE_SCREENS_SETRX_CONDITION {
                    t.mConditions.items.get(index)?.to_raw()
                } else {
                    t.mEffects.items.get(index)?.to_raw()
                })
            })(sim_world);
            call.found(id.unwrap_or(0) as usize)
        }
        EE_SCREENS_SETRX_SET_CONDITION_OPERATOR | EE_SCREENS_SETRX_SET_EFFECT_OPERATOR => {
            let k =
                if op == EE_SCREENS_SETRX_SET_EFFECT_OPERATOR { TriggerList::Effects } else { TriggerList::Conditions };
            commit(Edit::Operator(k, i[0] as u32 as usize, i[1]), sim_world)
        }
        EE_SCREENS_SETRX_DELETE_CONDITION | EE_SCREENS_SETRX_DELETE_EFFECT => {
            let k = if op == EE_SCREENS_SETRX_DELETE_EFFECT { TriggerList::Effects } else { TriggerList::Conditions };
            commit(Edit::Delete(k, i[0] as u32 as usize), sim_world)
        }
        EE_SCREENS_SETRX_CONDITION_IS_OBJECT | EE_SCREENS_SETRX_CONDITION_COUNT => (|world: &ee_sim::World| {
            let lists = ee_sim::scenario::store::ScenarioLists::current(world);
            if op == EE_SCREENS_SETRX_CONDITION_COUNT {
                return lists.list(ScenarioElementKind::Conditions).len() as i32;
            }
            lists
                .element(ScenarioElementKind::Conditions, index(i[0]) as usize)
                .and_then(|e| e.as_condition())
                .is_some_and(|c| c.mFields.mType == EE_SCENARIO_SM_CONDITION_OBJECT as u32) as i32
        })(sim_world),
        GET_CONDITIONS | GET_EFFECTS => (|world: &ee_sim::World| {
            let t = world.scenario().element(eid())?.as_trigger()?;
            Some(if op == GET_CONDITIONS { t.mConditions.items.len() } else { t.mEffects.items.len() })
        })(sim_world)
        .unwrap_or(0) as i32,
        EE_SCREENS_SETRX_SET_CONDITION => {
            commit(Edit::Condition { index: i[0] as u32 as usize, negate: i[1] != 0, value: i[2] as u32 }, sim_world)
        }
        EE_SCREENS_SETRX_SET_EFFECT => {
            commit(Edit::Effect { index: i[0] as u32 as usize, delay: i[1] as u32, value: i[2] as u32 }, sim_world)
        }
        // ee_screenscpp_searx: the area
        EE_SCREENS_SEARX_AREA => call.found(scenario_entry(owner, ScenarioElementKind::Areas, i[0] as u32, sim_world)),
        EE_SCREENS_SEARX_NAME => call.write(&text(RecordText::AreaName, sim_world)),
        EE_SCREENS_SEARX_TEXT => call.write(&text(RecordText::AreaText, sim_world)),
        EE_SCREENS_SEARX_RECT..=RECT_END
        | EE_SCREENS_SEARX_ANCHOR_X
        | EE_SCREENS_SEARX_ANCHOR_Y
        | EE_SCREENS_SEARX_HAS
        | EE_SCREENS_SEARX_SELECT_MODE => {
            let area = Fields::read(owner, eid(), sim_world).and_then(Fields::area);
            match op {
                EE_SCREENS_SEARX_RECT..=RECT_END => {
                    let r = area.map(|a| a.mRect).unwrap_or_default();
                    f[0] = [r.mLeft, r.mTop, r.mRight, r.mBottom][(op - EE_SCREENS_SEARX_RECT) as usize];
                    0
                }
                EE_SCREENS_SEARX_ANCHOR_X => area.map_or(0, |a| a.mAnchor.mX),
                EE_SCREENS_SEARX_ANCHOR_Y => area.map_or(0, |a| a.mAnchor.mY),
                EE_SCREENS_SEARX_HAS => area.map_or(0, |a| (a.mHasRectangle as i32) | ((a.mHasAnchor as i32) << 1)),
                _ => area.map_or(0, |a| a.mSelectMode as i32),
            }
        }
        EE_SCREENS_SEARX_SET_NAME => commit(Edit::Text(RecordText::AreaName, input), sim_world),
        EE_SCREENS_SEARX_SET_TEXT => commit(Edit::Text(RecordText::AreaText, input), sim_world),
        EE_SCREENS_SEARX_SET_SELECT_MODE => commit(Edit::SelectMode(i[0] as u32), sim_world),
        EE_SCREENS_SEARX_SET_RECT => commit(Edit::Rectangle(*f), sim_world),
        EE_SCREENS_SEARX_SET_ANCHOR => commit(Edit::Anchor([i[0], i[1]]), sim_world),
        _ => return None,
    })
}

/// One statement of the family: a toolkit call answered here, else its file's C++ statement host.
fn statement(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    call: &mut Statement<'_>,
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> i32 {
    let p = call.args;
    match op {
        EE_SCREENS_TRGX_R_SET_TRIGGER_TEXT => {
            crate::editor::editor_form_ffi::set_trigger_text(i[1] != 0, call.input);
            0
        }
        EE_SCREENS_TRGX_R_TRIGGER_NAME => {
            call.write(&crate::editor::editor_form_ffi::editor_snapshot().trigger_draft.name)
        }
        EE_SCREENS_TRGX_R_TRIGGER_DESCRIPTION => {
            call.write(&crate::editor::editor_form_ffi::editor_snapshot().trigger_draft.description)
        }
        EE_SCREENS_TRGX_R_STRING => match resource_string(i[0] as u32 as i64) {
            Some(t) => call.write(t),
            None => -1,
        },
        EE_SCREENS_TRGX_R_SETS_SUB_SELECT => {
            if let Some(tab) = crate::editor::editor_groups_ffi::trigger_tab(p[0]) {
                tab.select(i[0] as u32, i[1]);
            }
            0
        }
        EE_SCREENS_TRGX_R_SETS_CALL => {
            crate::editor::editor_calls::sets_call(p[0], i[0] as u32, i[1] as u32, sim_world);
            0
        }
        _ => {
            if let Some(r) = scenario(owner, op, call, i, f, sim_world) {
                return r;
            }
            if let Some(r) = record(owner, op, p, sim_world) {
                return r;
            }
            use crate::editor::editor_hosts as hosts;
            match op {
                0..=199 => hosts::seetx(op, call, i, sim_world),
                200..=299 => hosts::seobx(op, p, i, f, sim_world),
                300..=399 => hosts::setrx(op, call),
                400..=499 => hosts::setsx(op, f, sim_world),
                EE_SCREENS_SEARX_TILE_AT => {
                    call.found(hosts::area_tile_at(crate::gamecpp::map::map_in(sim_world), sim_world))
                }
                500..=599 => hosts::searx(crate::gamecpp::map::map_in(sim_world), op, p, i, f, sim_world),
                _ => 0,
            }
        }
    }
}

/// The live statements as the compositions take them.
fn live<'w>(
    owner: &'static crate::sim_world::WorldCell,
    sim_world: &'w mut ee_sim::World,
) -> impl FnMut(u32, &mut Statement<'_>, &mut [i32; 4], &mut [f32; 4]) -> i32 + 'w {
    move |op, call, i, f| statement(owner, op, call, i, f, sim_world)
}

// ---- the hosts' entries (after editor_direct's toolkit answers; `None`: the C++ host's)

/// The effect (`condition` false) or condition screen's generic host.
pub(crate) fn seet(
    owner: &'static crate::sim_world::WorldCell,
    condition: bool,
    op: u32,
    p: &mut Statement<'_>,
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    trgx::seet(&mut live(owner, sim_world), condition, op, p, i, f)
}

/// The object screen's host.
pub(crate) fn seob(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    p: &mut Statement<'_>,
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    trgx::seob(owner, &mut |op, p, i, f, world| statement(owner, op, p, i, f, world), op, p, i, f, sim_world)
}

/// The trigger screen's host.
pub(crate) fn setr(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    p: [usize; 3],
    i: &mut [i32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    trgx::setr(&mut live(owner, sim_world), op, p, i)
}

/// Switch between the full editor and trigger panel view.
pub(crate) fn sets_view(
    owner: &'static crate::sim_world::WorldCell,
    editor: usize,
    enter: bool,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    sim_world: &mut ee_sim::World,
) {
    trgx::sets_view(&mut live(owner, sim_world), editor, enter, camera)
}

/// The area screen's host.
pub(crate) fn sear(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    trgx::sear(&mut live(owner, sim_world), op, i, f)
}

// ---- the C ABI (the C++ that still calls these by name forwards here)

/// `EESETriggerJump(kind, selection)` ([`trigger_jump`]).
pub fn ee_screens_trgx_trigger_jump(kind: u32, selection: u32, sim_world: &mut ee_sim::World) {
    let Some(owner) = crate::editor::editor_form_ffi::editor_owner(0) else {
        return;
    };
    trgx::trigger_jump(&mut live(owner, sim_world), kind, selection);
}

#[cfg(test)]
mod record_tests {
    use super::*;
    use ee_sim::scenario::lists::ScenarioElementKind;

    #[test]
    fn record_statements_read_the_trigger_entries() {
        let owner = crate::sim_world::cell();
        let trigger = owner.update(std::panic::Location::caller(), |world| {
            let trigger = world.scenario_mut().new_element(ScenarioElementKind::Triggers);
            let mut entries = world.scenario_mut().trigger_entries(trigger);
            entries.set_condition(0, true, 0);
            entries.set_effect(0, 0xffff_fffe, 0);
            trigger
        });
        let (w, e) = owner
            .inspect(std::panic::Location::caller(), |world| {
                world
                    .scenario()
                    .element(trigger)
                    .and_then(|element| element.as_trigger())
                    .map(|t| (t.mConditions.items[0], t.mEffects.items[0]))
            })
            .unwrap();
        assert_eq!(record(owner, EE_SCREENS_SETRX_CONDITION_NOT, [w.to_raw() as usize, 0, 0]), Some(1));
        assert_eq!(
            record(owner, EE_SCREENS_SETRX_EFFECT_DELAY, [e.to_raw() as usize, 0, 0]),
            Some(-2),
            "(int32_t) of the delay"
        );
        owner.update(std::panic::Location::caller(), |world| world.scenario_mut().remove_element(trigger));
        assert_eq!(record(owner, u32::MAX, [0; 3]), None);
    }
}
