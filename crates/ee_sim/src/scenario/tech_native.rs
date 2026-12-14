//! The scenario hosts' tech tree statements answered in Rust (player/tech lane, round 3): the trees, epochs and
//! nodes are Rust records (ee_sim tech tree_objects.rs), so the reads and writes of their members, the lookups and the
//! walks the event, read and effect-run hosts made in C++ (EEEvent.cpp, EEScenarioHost.cpp, EESMEffect.cpp) are made
//! here before the C++ is asked. None: the C++ answers.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::scenario::event::{
    EE_SCENARIO_EV_IS_LATEST, EE_SCENARIO_EV_NODE_DELAY, EE_SCENARIO_EV_NODE_KIND, EE_SCENARIO_EV_NODE_UNIT_CLASS,
    EE_SCENARIO_EV_RESEARCH_NODE, EE_SCENARIO_EV_TREE_NODE, EE_SCENARIO_EV_TREE_SET_MEDIA, EE_SCENARIO_EV_UPGRADE,
};
use crate::scenario::world_route::WorldOp;
use crate::tech::nodes::{EeTechNodeOp, EeTechTreeOp};
use crate::tech::tree_objects as to;

/// The event host's statement `op` (EEEvent.cpp; `a` its arguments).
pub fn event(op: u32, a: &[i64; 4]) -> Option<i64> {
    let p = a[0] as usize;
    // a node statement's node (the event passes a live one)
    let node = || to::from_handle(a[0]).expect("a live tech node");
    let data_of = |n| to::with_node_data(n, |d| d.fields).expect("live node data");
    Some(match op {
        EE_SCENARIO_EV_TREE_NODE => to::handle(to::tree_get(to::player_tree(p), a[1] as i32)),
        EE_SCENARIO_EV_UPGRADE => crate::units::player_upgrades::at(p as u64, a[1] as usize) as i64,
        crate::scenario::event::EE_SCENARIO_EV_GET_UPGRADE => {
            crate::units::player_upgrades::at(p as u64, a[1] as i32 as usize) as i64
        }
        EE_SCENARIO_EV_NODE_UNIT_CLASS => data_of(node()).mUnitClass as i64,
        EE_SCENARIO_EV_NODE_KIND => data_of(node()).mKind as i64,
        EE_SCENARIO_EV_NODE_DELAY => to::with_node_mut(node(), |n| {
            let v = n.mResearchDelay;
            n.mResearchDelay = v.wrapping_add(1);
            v as i64
        }),
        EE_SCENARIO_EV_RESEARCH_NODE => to::walk_node(node(), EeTechNodeOp::Research, 0, false, 0) as i64,
        EE_SCENARIO_EV_TREE_SET_MEDIA => to::with_tree_mut(to::player_tree(p), |t| {
            t.mMediaID = a[1] as i32;
            t.mMediaID as i64
        }),
        EE_SCENARIO_EV_IS_LATEST => {
            let t = to::player_tree(p);
            let tid = crate::ids::TechTreeId::from_raw(t as u64)?;
            let host = crate::world::game_hooks::tech_host()?;
            i64::from(crate::tech::nodes::ee_tech_is_latest_effect(
                crate::tech::nodes::TechCtx(t),
                host,
                tid,
                a[1] as i32,
                a[2] as i32,
                a[3] as i32,
            ))
        }
        _ => return None,
    })
}

/// The world statement `op` (`args` its arguments; `effect_tech` the run's effect's technology) of the read and the
/// effect run hosts.
pub fn world(op: WorldOp, args: &[i64], effect_tech: &mut dyn FnMut() -> i64) -> Option<i64> {
    let a0 = args.first().copied().unwrap_or(0);
    let data_of = |n| to::with_node_data(n, |d| d.fields).expect("live node data");
    // the tree's node of an id (the statements' trees have it)
    let get = |t: usize, id: i64| to::tree_get(t, id as i32).expect("the tree's tech node");
    // a node statement's node (the read passes a live one)
    let node = || to::from_handle(a0).expect("a live tech node");
    match op {
        WorldOp::ReadTechNode => {
            let p = if (0..17).contains(&(a0 as i32)) { to::world_player(a0 as i32 as i64) } else { 0 };
            return Some(to::handle(to::tree_get(to::player_tree(p), args[1] as i32)));
        }
        WorldOp::NodeMakesUnit => return Some(i64::from(data_of(node()).mMakesUnit)),
        WorldOp::NodeResearched => return Some(i64::from(to::with_node(node(), |n| n.mIsResearched))),
        WorldOp::NodeSetResearched => {
            to::with_node_mut(node(), |n| n.mIsResearched = args[1] != 0);
            return Some(i64::from(args[1] != 0));
        }
        WorldOp::ReadNodeAvailable => return Some(to::walk_node(node(), EeTechNodeOp::IsAvailable, 0, false, 0) as i64),
        WorldOp::Upgrade => {
            return Some(crate::units::player_upgrades::at(a0 as u64, args[1] as i32 as usize) as i64);
        }
        WorldOp::PlayerId => {
            return Some(crate::units::rec::with_player(a0 as u64, |pl| pl.rts().get().mPlayerID as i64).unwrap_or(0));
        }
        WorldOp::PlayerObserver => {
            let p = to::world_player(a0 as u32 as i64) as u64;
            if p == 0 {
                return Some(0);
            }
            return Some(crate::units::rec::with_player(p, |pl| i64::from(pl.rts().get().mObserverMode)).unwrap_or(0));
        }
        WorldOp::CreationTechNode | WorldOp::CreationTechKind => {
            let tech =
                crate::units::rec::with_class(args[1] as u64, |c| c.unit_class().fields.mTechnology).unwrap_or(0);
            let n = to::tree_get(to::player_tree(to::world_player(a0 as i32 as i64)), tech);
            return Some(if op == WorldOp::CreationTechNode {
                to::handle(n)
            } else {
                data_of(n.expect("the tree's tech node")).mKind as i64
            });
        }
        _ => {}
    }
    let tree_ops = [
        WorldOp::TechMakesUnit,
        WorldOp::TechObsolete,
        WorldOp::TreeEndEpoch,
        WorldOp::TreeResetRange,
        WorldOp::TechMakeAvailable,
        WorldOp::TechEpochZero,
        WorldOp::TechObsoleteEpoch,
        WorldOp::TechScenObsoleted,
        WorldOp::TechSetObsolete,
        WorldOp::TechMediaLoaded,
        WorldOp::ApplyTechKind,
        WorldOp::TreeWondersZero,
        WorldOp::TechResearch,
        WorldOp::TechClassExists,
    ];
    if !tree_ops.contains(&op) {
        return None;
    }
    let t = to::player_tree(to::world_player(a0));
    match op {
        WorldOp::TreeEndEpoch => return Some(to::with_tree_mut(t, |tr| tr.mEndEpoch as i64)),
        WorldOp::TreeWondersZero => {
            to::with_tree_mut(t, |tr| tr.mEpochsBeforeWonders = 0);
            return Some(0);
        }
        _ => {}
    }
    let tech = effect_tech() as i32;
    let n = || get(t, tech as i64);
    Some(match op {
        WorldOp::TechMakesUnit => i64::from(data_of(n()).mMakesUnit),
        WorldOp::TechObsolete => {
            to::walk_tree(t, EeTechTreeOp::MakeObsolete, tech, 0, 0);
            0
        }
        WorldOp::TreeResetRange => {
            let start = to::with_tree_mut(t, |tr| tr.mStartEpoch);
            to::walk_tree(t, EeTechTreeOp::ResetEpochRange, start, tech, 0);
            0
        }
        WorldOp::TechMakeAvailable => {
            to::walk_node(n(), EeTechNodeOp::MakeAvailable, 0, false, 0);
            0
        }
        WorldOp::TechEpochZero => {
            to::with_node_mut(n(), |nd| nd.mEpoch = 0);
            0
        }
        WorldOp::TechObsoleteEpoch => {
            let count = crate::tech::tech_ids::epoch_count() as i32;
            to::with_node_mut(n(), |nd| nd.mObsoleteEpoch = count);
            count as i64
        }
        WorldOp::TechScenObsoleted => {
            to::walk_node(n(), EeTechNodeOp::SetEditorObsoleted, 0, false, 0);
            0
        }
        WorldOp::TechSetObsolete => {
            to::walk_node(n(), EeTechNodeOp::SetObsolete, 0, false, 0);
            0
        }
        WorldOp::TechMediaLoaded => {
            to::with_node_mut(n(), |nd| nd.mIsUnitMediaLoaded = true);
            1
        }
        WorldOp::ApplyTechKind => data_of(n()).mKind as i64,
        WorldOp::TechClassExists => {
            let i = usize::try_from(data_of(n()).mUnitClass as i64).ok();
            i64::from(i.and_then(crate::world::unit_class::class_handle_at).is_some())
        }
        _ => {
            to::walk_tree(t, EeTechTreeOp::Research, tech, 0, 0);
            0
        }
    })
}
