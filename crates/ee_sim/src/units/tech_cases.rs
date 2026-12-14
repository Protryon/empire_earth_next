//! The units hosts' tech tree statements answered in Rust (player/tech lane, round 4): the trees and nodes are Rust
//! records (ee_sim tech tree_objects.rs), so the lookups, reads, availability walks and research the class, complex
//! unit, people, building, air, doppelganger, ghost, unit and goal hosts made in C++ (EEUnitClass.cpp,
//! EEComplexUnit.cpp, EEUnitClassPeople.cpp, EEUnitClassBuildings.cpp, EEUnitClassAir.cpp, EEComplexDoppelganger.cpp,
//! EEGhostUnit.cpp, EEUnitHost.cpp, EEUGRust.cpp) are made here before the C++ is asked. None: the C++ answers.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![cfg_attr(test, allow(dead_code))] // the hooks are the game hosts' (not(test))

use crate::ids::TechNodeId;
use crate::tech::nodes::{EeTechNodeDataFields, EeTechNodeOp, EeTechTreeOp};
use crate::tech::tree_objects as to;
use crate::tech_tree_ids::EETechTreeTechID as T;
use crate::units::rec::with_unit;

/// The node a host statement names by its handle (None for 0).
fn nd(handle: u64) -> Option<TechNodeId> {
    to::from_handle(handle as i64)
}

/// A node's handle for the statement's answer (0: none).
fn h(n: Option<TechNodeId>) -> i64 {
    to::handle(n)
}

/// `node->GetBuildTime()`.
fn build_time(n: Option<TechNodeId>) -> i64 {
    #[cfg(not(test))]
    return to::build_time(n.expect("a live tech node")) as i64;
    #[cfg(test)]
    {
        let _ = n;
        0
    }
}

/// Changes a node's record (the statements pass a live node).
fn update<R>(n: Option<TechNodeId>, f: impl FnOnce(&mut crate::tech::nodes::EeTechNodeFields) -> R) -> R {
    to::with_node_mut(n.expect("a live tech node"), f)
}

/// A node's record (a copy; the statements pass a live node).
fn fields(n: Option<TechNodeId>) -> crate::tech::nodes::EeTechNodeFields {
    to::with_node(n.expect("a live tech node"), |f| *f)
}

/// `node->Contains(unit_type)` (false without node or data).
fn contains(n: Option<TechNodeId>, unit_type: i64) -> bool {
    n.and_then(|n| to::with_node_data(n, |d| d.contains_class(unit_type as i32))).unwrap_or(false)
}

/// A unit's `mPlayer`.
fn unit_player(u: u64) -> Option<usize> {
    let p = crate::units::rec::unit_player_handle(u) as usize;
    (p != 0).then_some(p)
}

/// A unit's `mUnitClass`.
fn unit_class(u: u64) -> Option<usize> {
    let c = crate::units::rec::unit_class_handle(u) as usize;
    (c != 0).then_some(c)
}

/// A class's `mTechnology`.
fn class_technology(c: usize) -> Option<i64> {
    crate::units::rec::with_class(c as u64, |k| k.unit_class().fields.mTechnology as i64)
}

/// A class's `GetUnitType()`.
fn class_unit_type(c: usize) -> Option<i64> {
    crate::units::rec::with_class(c as u64, |k| k.unit_class().fields.mUnitType as i64)
}

/// A class's `mAIKind`.
fn class_ai_kind(c: usize) -> Option<u64> {
    crate::units::rec::with_class(c as u64, |k| k.unit_class().fields.mAIKind as u64)
}

/// A complex unit's `mCurrentResearch`.
fn current_research(u: u64) -> Option<i64> {
    with_unit(u, |unit| unit.complex.mCurrentResearch as i64)
}

/// `player->mTechnologies`.
fn tree(player: usize) -> usize {
    // SAFETY: a live player
    to::player_tree(player)
}

/// `player->mTechnologies->Get(id)`.
fn node_of(player: usize, id: i64) -> Option<TechNodeId> {
    to::tree_get(tree(player), id as i32)
}

/// `node->mData` (zeroed without node or data).
fn data(n: Option<TechNodeId>) -> EeTechNodeDataFields {
    n.and_then(crate::tech::store::data_fields).unwrap_or_default()
}

/// `node->mData->mPrerequisite1` (of a host statement's node handle).
pub(crate) fn node_prerequisite1(n: u64) -> i32 {
    data(nd(n)).mPrerequisite1
}

/// `node->GetIsAvailable()` (the statements pass a live node).
fn available(n: Option<TechNodeId>) -> bool {
    to::walk_node(n.expect("a live tech node"), EeTechNodeOp::IsAvailable, 0, false, 0) != 0
}

/// `node->mData->mUnitClass`.
fn node_class(n: Option<TechNodeId>) -> i64 {
    data(n).mUnitClass as i64
}

/// Unit class handle at table index `i` (0 if empty or out of bounds).
fn class_table(i: i64) -> Option<usize> {
    let idx = usize::try_from(i).ok()?;
    Some(crate::world::unit_class::class_handle_at(idx).unwrap_or(0) as usize)
}

/// `tree->Research(id, unit)`.
fn research(t: usize, id: i64, unit: usize) {
    // SAFETY: a live tree
    to::walk_tree(t, EeTechTreeOp::Research, id as i32, 0, unit);
}

pub trait ResearchHost {
    fn research_node(&mut self, unit: u64, technology: i64) -> u64;
    fn class_tech_node(&mut self, unit: u64, player: u64) -> u64;
    fn current_node(&mut self, unit: u64) -> u64;
    fn unload_research_media(&mut self, unit: u64);
    fn citizen_tech_has_type(&mut self, unit: u64) -> bool;
    fn node_available(&mut self, unit: u64, node: u64) -> bool;
    fn node_makes_unit(&mut self, unit: u64, node: u64) -> bool;
    fn node_unit_class(&mut self, unit: u64, node: u64) -> i64;
    fn node_build_time(&mut self, unit: u64, node: u64) -> i32;
    fn set_node_allowed(&mut self, unit: u64, node: u64, allowed: bool);
    fn node_allowed(&mut self, unit: u64, node: u64) -> bool;
    fn node_kind(&mut self, unit: u64, node: u64) -> i64;
    fn unit_upgrade(&mut self, unit: u64, target: u64) -> u64;
    fn build_time_scale(&mut self, unit: u64, kind: i64) -> f32;
    fn upgrade_area_template(&mut self, unit: u64, player: u64, index: usize) -> i64;
}

#[cfg(not(test))]
impl ResearchHost for crate::units::cu_body::game::Game {
    fn research_node(&mut self, unit: u64, technology: i64) -> u64 {
        unit_player(unit).and_then(|player| node_of(player, technology)).map_or(0, TechNodeId::to_raw)
    }
    fn class_tech_node(&mut self, unit: u64, player: u64) -> u64 {
        unit_class(unit)
            .and_then(class_technology)
            .and_then(|tech| node_of(player as usize, tech))
            .map_or(0, TechNodeId::to_raw)
    }
    fn current_node(&mut self, unit: u64) -> u64 {
        unit_player(unit).and_then(|player| node_of(player, current_research(unit)?)).map_or(0, TechNodeId::to_raw)
    }
    fn unload_research_media(&mut self, unit: u64) {
        let Some(player) = unit_player(unit) else { return };
        let Some(tech) = current_research(unit) else { return };
        to::unload_media(node_of(player, tech).expect("a live tech node"), player);
    }
    fn citizen_tech_has_type(&mut self, unit: u64) -> bool {
        let Some(player) = unit_player(unit) else { return false };
        let node = node_of(player, T::kTechCitizen as i64);
        unit_class(unit).and_then(class_unit_type).is_some_and(|ty| contains(node, ty))
    }
    fn node_available(&mut self, _unit: u64, node: u64) -> bool {
        available(nd(node))
    }
    fn node_makes_unit(&mut self, _unit: u64, node: u64) -> bool {
        data(nd(node)).mMakesUnit
    }
    fn node_unit_class(&mut self, _unit: u64, node: u64) -> i64 {
        node_class(nd(node))
    }
    fn node_build_time(&mut self, _unit: u64, node: u64) -> i32 {
        build_time(nd(node)) as i32
    }
    fn set_node_allowed(&mut self, _unit: u64, node: u64, allowed: bool) {
        update(nd(node), |f| f.mIsAllowed = allowed);
    }
    fn node_allowed(&mut self, _unit: u64, node: u64) -> bool {
        fields(nd(node)).mIsAllowed
    }
    fn node_kind(&mut self, _unit: u64, node: u64) -> i64 {
        data(nd(node)).mKind as i64
    }
    fn unit_upgrade(&mut self, _unit: u64, target: u64) -> u64 {
        let Some(ty) = unit_class(target).and_then(class_unit_type) else { return 0 };
        unit_player(target)
            .map_or(0, |player| crate::units::player_upgrades::at(player as u64, ty as i32 as usize) as u64)
    }
    fn build_time_scale(&mut self, unit: u64, kind: i64) -> f32 {
        let Some(player) = unit_player(unit) else { return 0.0 };
        let upgrade = crate::units::player_upgrades::at(player as u64, kind as i32 as usize);
        crate::units::rec::with_stats(upgrade, |s| s.upgrade().fields.mBuildTimeScale).unwrap_or(0.0)
    }
    fn upgrade_area_template(&mut self, unit: u64, player: u64, index: usize) -> i64 {
        let Some(ty) = unit_class(unit).and_then(class_unit_type) else { return 0 };
        let upgrade = crate::units::player_upgrades::at(player, ty as i32 as usize);
        crate::units::rec::with_stats(upgrade, |s| s.upgrade().fields.mAreaEffectTemplates[index] as i64).unwrap_or(0)
    }
}

#[cfg(test)]
use crate::units::cu_records::Trace;
#[cfg(test)]
impl<H: crate::units::cu_body::CuHost + ?Sized> ResearchHost for H {
    fn research_node(&mut self, unit: u64, technology: i64) -> u64 {
        self.record(Trace::ResearchNode, unit, 0, technology, 0, &mut [0.0; 4]) as u64
    }
    fn class_tech_node(&mut self, unit: u64, player: u64) -> u64 {
        self.record(Trace::ClassTechNode, unit, player, 0, 0, &mut [0.0; 4]) as u64
    }
    fn current_node(&mut self, unit: u64) -> u64 {
        self.record(Trace::CurrentNode, unit, 0, 0, 0, &mut [0.0; 4]) as u64
    }
    fn unload_research_media(&mut self, unit: u64) {
        self.record(Trace::UnloadResearchMedia, unit, 0, 0, 0, &mut [0.0; 4]);
    }
    fn citizen_tech_has_type(&mut self, unit: u64) -> bool {
        self.record(Trace::CitizenTechHasType, unit, 0, 0, 0, &mut [0.0; 4]) != 0
    }
    fn node_available(&mut self, unit: u64, node: u64) -> bool {
        self.record(Trace::NodeAvailable, unit, node, 0, 0, &mut [0.0; 4]) != 0
    }
    fn node_makes_unit(&mut self, unit: u64, node: u64) -> bool {
        self.record(Trace::NodeMakesUnit, unit, node, 0, 0, &mut [0.0; 4]) != 0
    }
    fn node_unit_class(&mut self, unit: u64, node: u64) -> i64 {
        self.record(Trace::NodeUnitClass, unit, node, 0, 0, &mut [0.0; 4])
    }
    fn node_build_time(&mut self, unit: u64, node: u64) -> i32 {
        self.record(Trace::NodeBuildTime, unit, node, 0, 0, &mut [0.0; 4]) as i32
    }
    fn set_node_allowed(&mut self, unit: u64, node: u64, allowed: bool) {
        self.record(Trace::SetNodeAllowed, unit, node, i64::from(allowed), 0, &mut [0.0; 4]);
    }
    fn node_allowed(&mut self, unit: u64, node: u64) -> bool {
        self.record(Trace::NodeAllowed, unit, node, 0, 0, &mut [0.0; 4]) != 0
    }
    fn node_kind(&mut self, unit: u64, node: u64) -> i64 {
        self.record(Trace::NodeKind, unit, node, 0, 0, &mut [0.0; 4])
    }
    fn unit_upgrade(&mut self, unit: u64, target: u64) -> u64 {
        self.record(Trace::UnitUpgrade, unit, target, 0, 0, &mut [0.0; 4]) as u64
    }
    fn build_time_scale(&mut self, unit: u64, kind: i64) -> f32 {
        f32::from_bits(self.record(Trace::BuildTimeScale, unit, 0, kind, 0, &mut [0.0; 4]) as u32)
    }
    fn upgrade_area_template(&mut self, unit: u64, player: u64, index: usize) -> i64 {
        self.record(Trace::UpgradeAreaTemplate, unit, player, index as i64, 0, &mut [0.0; 4])
    }
}

/// The class host's statement `op` (EEUnitClass.cpp `ee_units_uc_host`; every class kind's host passes these on to
/// it, so every class host's Rust caller asks here first).
pub(crate) fn uc(op: i32, unit: u64, a: u64) -> Option<i64> {
    use crate::units::uc_body::{EE_UNITS_UC_RESEARCH, EE_UNITS_UC_RESEARCH_CLASS, EE_UNITS_UC_RESEARCH_MAKES_UNIT};
    use crate::units::uc_class::EE_UNITS_UC_NODE_EPOCH;
    use crate::units::uc_media::{EE_UNITS_UC_NODE_CALAMITY, EE_UNITS_UC_NODE_KIND, EE_UNITS_UC_TECH_TREE};
    Some(match op {
        EE_UNITS_UC_RESEARCH_MAKES_UNIT => {
            i64::from(data(node_of(unit_player(unit)?, current_research(unit)?)).mMakesUnit)
        }
        EE_UNITS_UC_RESEARCH_CLASS => {
            class_table(node_class(node_of(unit_player(unit)?, current_research(unit)?)))? as i64
        }
        EE_UNITS_UC_RESEARCH => {
            research(tree(unit_player(unit)?), current_research(unit)?, unit as usize);
            0
        }
        EE_UNITS_UC_TECH_TREE => tree(a as usize) as i64,
        EE_UNITS_UC_NODE_EPOCH => fields(nd(a)).mEpoch as i64,
        EE_UNITS_UC_NODE_KIND => data(nd(a)).mKind as i64,
        EE_UNITS_UC_NODE_CALAMITY => data(nd(a)).mCalamity as i64,
        _ => return None,
    })
}

/// The people's host's statement `op` (EEUnitClassPeople.cpp `ee_units_ucp_host`), then the class host's.
pub(crate) fn ucp(op: i32, unit: u64, a: u64, b: i64) -> Option<i64> {
    use crate::units::ucp_people::{
        EE_UNITS_UCP_AREA_CONVERSION, EE_UNITS_UCP_NODE_KIND, EE_UNITS_UCP_NODE_MAKES_UNIT, EE_UNITS_UCP_RESEARCH,
        EE_UNITS_UCP_RESEARCH_NODE,
    };
    Some(match op {
        // the unit's player's mAreaConversion (its record read in place)
        EE_UNITS_UCP_AREA_CONVERSION => crate::units::rec::with_read(|t| {
            crate::units::rec::unit_view(t, unit)?.player().map(|p| i64::from(p.player().fields.mAreaConversion))
        })?,
        EE_UNITS_UCP_RESEARCH => {
            research(tree(unit_player(unit)?), b, unit as usize);
            0
        }
        EE_UNITS_UCP_RESEARCH_NODE => h(node_of(unit_player(unit)?, current_research(unit)?)),
        EE_UNITS_UCP_NODE_MAKES_UNIT => i64::from(data(nd(a)).mMakesUnit),
        EE_UNITS_UCP_NODE_KIND => data(nd(a)).mKind as i64,
        _ => return uc(op, unit, a),
    })
}

/// The buildings' host's statement `op` (EEUnitClassBuildings.cpp `ee_units_ucb_host`), then the class host's.
pub(crate) fn ucb(op: i32, unit: u64, a: u64, b: i64) -> Option<i64> {
    use crate::units::ucb_gate::{EE_UNITS_UCB_SPACE_GATES, EE_UNITS_UCB_TECH_CLASS};
    Some(match op {
        EE_UNITS_UCB_TECH_CLASS => class_table(node_class(node_of(a as usize, b)))? as i64,
        EE_UNITS_UCB_SPACE_GATES => i64::from(
            available(node_of(a as usize, T::kTechGateSpace as i64))
                && class_unit_type(b as usize)? != crate::unit_ids::EEUnitTypeID::kUnitTypeGatePalisades as i64,
        ),
        _ => return uc(op, unit, a),
    })
}

/// The fighters of the air host (EEUnitClassAir.cpp `kUcaFighters`).
const UCA_FIGHTERS: [i64; 3] =
    [T::kTechInf15Watchman as i64, T::kTechInf14Guardian as i64, T::kTechInf13Sentinel as i64];

/// The air host's statement `op` (EEUnitClassAir.cpp `ee_units_uca_host`), then the class host's.
pub(crate) fn uca(op: i32, unit: u64, a: u64, b: i64, c: i64) -> Option<i64> {
    use crate::units::uca_air::{EE_UNITS_UCA_FIGHTER_CLASS, EE_UNITS_UCA_FIGHTER_USABLE};
    Some(match op {
        EE_UNITS_UCA_FIGHTER_USABLE => {
            let n = node_of(to::world_player(b), *UCA_FIGHTERS.get(c as usize)?);
            i64::from(available(n) && fields(n).mIsAllowed)
        }
        EE_UNITS_UCA_FIGHTER_CLASS => node_class(node_of(to::world_player(b), *UCA_FIGHTERS.get(c as usize)?)),
        _ => return uc(op, unit, a),
    })
}

/// Technology operations during doppelganger repair.
pub(crate) fn dop(op: i32, unit: u64, a: u64, b: i64) -> Option<i64> {
    use crate::units::dop_repair::{
        EE_UNITS_DOP_NODE_CLASS_MISSING, EE_UNITS_DOP_NODE_DISALLOW, EE_UNITS_DOP_NODE_KIND, EE_UNITS_DOP_TECH_NODE,
    };
    Some(match op {
        EE_UNITS_DOP_TECH_NODE => h(node_of(unit_player(unit)?, b)),
        EE_UNITS_DOP_NODE_CLASS_MISSING => {
            let c = node_class(nd(a));
            i64::from(c < 0 || class_table(c)? == 0)
        }
        EE_UNITS_DOP_NODE_DISALLOW => {
            update(nd(a), |f| f.mIsAllowed = false);
            0
        }
        EE_UNITS_DOP_NODE_KIND => data(nd(a)).mKind as i64,
        _ => return None,
    })
}

/// The active group host's statement `op` (EEActiveGroup.cpp `ee_units_ag_host`).
#[cfg(not(test))]
pub(crate) fn ag(op: i32, a: u64, b: u64) -> Option<i64> {
    (op == crate::units::ag_host::EE_UNITS_AG_NODE_HAS_TYPE)
        .then(|| Some(i64::from(contains(nd(a), class_unit_type(unit_class(b)?)?))))?
}

/// Ghost technology queries.
pub(crate) fn ghost(op: i32, a: u64, b: i64) -> Option<i64> {
    (op == crate::units::ghost_make::EE_UNITS_GHOST_TECH_CLASS)
        .then(|| Some(class_table(node_class(node_of(a as usize, b)))? as i64))?
}

/// Unit helper technology operations.
pub(crate) fn uh(op: i32, a: u64, b: u64, c: i64) -> Option<i64> {
    use crate::units::uh_body::{
        EE_UNITS_UH_NODE_HERO, EE_UNITS_UH_NODE_KIND, EE_UNITS_UH_TECH_CLASS, EE_UNITS_UH_TECH_NODE,
        EE_UNITS_UH_TREE_NODE,
    };
    Some(match op {
        EE_UNITS_UH_TECH_CLASS => class_table(node_class(node_of(a as usize, c)))? as i64,
        EE_UNITS_UH_TREE_NODE => h(node_of(a as usize, c)),
        EE_UNITS_UH_TECH_NODE => h(node_of(a as usize, c as i32 as i64)),
        EE_UNITS_UH_NODE_KIND => data(nd(b)).mKind as i64,
        EE_UNITS_UH_NODE_HERO => {
            let c = node_class(nd(b));
            let hero = c > 0 && {
                let class = class_table(c)?;
                class != 0 && class_ai_kind(class)? == crate::unit_ids::EEUnitAIKind::kAIKindHero as u64
            };
            i64::from(hero)
        }
        _ => return None,
    })
}

/// The goal host's statement `op` (EEUGRust.cpp `GoalOp`; `i0` its first integer).
pub(crate) fn goal(op: i32, a: u64, b: u64, i0: i64) -> Option<i64> {
    use crate::units::goal_split::{
        EE_UNITS_GOAL_HOST_X_NODE_AVAILABLE, EE_UNITS_GOAL_HOST_X_NODE_BUILD_TIME, EE_UNITS_GOAL_HOST_X_NODE_CALAMITY,
        EE_UNITS_GOAL_HOST_X_NODE_ID, EE_UNITS_GOAL_HOST_X_NODE_KIND, EE_UNITS_GOAL_HOST_X_PLAYER_HAS_TECH,
        EE_UNITS_GOAL_HOST_X_PLAYER_TECH, EE_UNITS_GOAL_HOST_X_PLAYER_TECH_AVAILABLE,
        EE_UNITS_GOAL_HOST_X_RESEARCH_CLASS, EE_UNITS_GOAL_HOST_X_TECH_TREE_GET,
    };
    Some(match op {
        EE_UNITS_GOAL_HOST_X_PLAYER_TECH | EE_UNITS_GOAL_HOST_X_TECH_TREE_GET => h(node_of(unit_player(a)?, i0)),
        EE_UNITS_GOAL_HOST_X_PLAYER_HAS_TECH => i64::from(tree(a as usize) != 0),
        EE_UNITS_GOAL_HOST_X_RESEARCH_CLASS => {
            research(tree(a as usize), class_technology(unit_class(b)?)?, 0);
            0
        }
        EE_UNITS_GOAL_HOST_X_PLAYER_TECH_AVAILABLE => i64::from(available(node_of(a as usize, i0))),
        EE_UNITS_GOAL_HOST_X_NODE_CALAMITY => data(nd(a)).mCalamity as i64,
        EE_UNITS_GOAL_HOST_X_NODE_AVAILABLE => i64::from(available(nd(a))),
        EE_UNITS_GOAL_HOST_X_NODE_ID => data(nd(a)).mID as i64,
        EE_UNITS_GOAL_HOST_X_NODE_KIND => data(nd(a)).mKind as i64,
        EE_UNITS_GOAL_HOST_X_NODE_BUILD_TIME => build_time(nd(a)),
        _ => return None,
    })
}

/// The search host's statement `op` (EEFOFindNewTargetNearOldTarget.cpp `ee_units_sr_host`).
pub(crate) fn sr(op: i32, unit: u64, a: u64) -> Option<i64> {
    use crate::units::uu_search::{EE_UNITS_SR_OWN_TECHNOLOGY, EE_UNITS_SR_TECH_NODE};
    let owner = match op {
        EE_UNITS_SR_TECH_NODE => a,
        EE_UNITS_SR_OWN_TECHNOLOGY => unit,
        _ => return None,
    };
    let technology = class_technology(unit_class(a)?)?;
    Some(h(node_of(unit_player(owner)?, technology)))
}

/// Technology operations used by unit bodies.
pub(crate) fn ub(op: i32, a: u64, c: i64) -> Option<i64> {
    use crate::units::uu_body::{EE_UNITS_UB_TECHNOLOGY, EE_UNITS_UB_TECH_AVAILABLE, EE_UNITS_UB_UNIT_TECHNOLOGY};
    Some(match op {
        EE_UNITS_UB_TECH_AVAILABLE => i64::from(available(node_of(a as usize, c))),
        EE_UNITS_UB_TECHNOLOGY => h(node_of(a as usize, c)),
        EE_UNITS_UB_UNIT_TECHNOLOGY => h(node_of(unit_player(a)?, c)),
        // player a's mUnitClassUpgrades[c]->mModel (player_upgrades.rs; the upgrade's links record)
        crate::units::uu_body::EE_UNITS_UB_UPGRADE_MODEL => {
            let upgrade = crate::units::player_upgrades::at(a, c as usize);
            crate::units::rec::with_stats(upgrade, |s| s.upgrade().model_handle() as i64)?
        }
        _ => return None,
    })
}

/// The unit utilities' world question 53 (`ee_units_uu_host_world`): player `b`'s space wall available.
pub(crate) fn world(which: i32, b: u64) -> Option<u64> {
    (which == 53).then(|| u64::from(available(node_of(b as usize, T::kTechWallSpace as i64))))
}
