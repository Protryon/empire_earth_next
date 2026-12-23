//! Unit research and upgrade queries over the current player’s technology tree.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![cfg_attr(test, allow(dead_code))] // the hooks are the game hosts' (not(test))

#[cfg(test)]
use super::cu_records::Trace;
use super::cu_records::{Query, RecordQuery};
use crate::ids::{PlayerHandle, TechNodeId, TechTreeId, UnitClassHandle, UnitId};
use crate::tech::nodes::BoundTree;
use crate::tech::tree_objects as to;
use crate::tech_tree_ids::EETechTreeTechID as T;
use crate::units::player::PlayerQuery;
use crate::units::player_units::Roster;
use crate::units::rec;
use crate::world::game_hooks::GameWorld;

/// The node a host statement names by its handle (None for 0).
pub(super) fn nd(handle: u64) -> Option<TechNodeId> {
    to::from_handle(handle as i64)
}

pub(super) fn node_class(world: &crate::World, node: u64) -> i32 {
    nd(node).and_then(|id| world.tech().node_data(id)).map_or(0, |d| d.fields.mUnitClass)
}

pub(crate) fn technology_available(world: &crate::World, player: u64, technology: i32) -> bool {
    PlayerTechAvailable(technology).query_in(world, player)
}

struct PlayerTechAvailable(i32);

impl PlayerQuery for PlayerTechAvailable {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> bool {
        crate::tech::nodes::PlayerTechnology(self.0).read(world, player).is_some_and(|n| world.tech_available(n))
    }
}

struct ResearchOwner {
    unit: UnitId,
    player: u64,
    tree: Option<TechTreeId>,
}

impl ResearchOwner {
    fn read(world: &crate::World, handle: u64) -> Option<Self> {
        let unit = rec::unit_id_in(world, handle)?;
        let player = rec::player_handle_in(world, world.units().get(unit)?.rts.mPlayer);
        if player == 0 {
            return None;
        }
        let tree = crate::tech::nodes::active_tree(world, player);
        Some(Self { unit, player, tree })
    }

    fn technology(&self, world: &crate::World, technology: i32) -> Option<TechNodeId> {
        world.tech().tree_get(self.tree?, technology)
    }

    fn current(&self, world: &crate::World) -> Option<(i32, Option<TechNodeId>)> {
        let technology = world.units().get(self.unit)?.complex.mCurrentResearch;
        Some((technology, self.technology(world, technology)))
    }

    fn bind(&self, world: &crate::World) -> Option<BoundTree> {
        BoundTree::resolve(world, self.tree?)
    }
}

/// Read the queued task, including its output slot and any civilization
/// prerequisite, before research completion may mutate the tree.
struct Research {
    owner: ResearchOwner,
    technology: i32,
    node: Option<TechNodeId>,
    product: Option<Option<UnitClassHandle>>,
    bundeswehr: bool,
}

impl Research {
    fn read(world: &crate::World, handle: u64) -> Option<Self> {
        let owner = ResearchOwner::read(world, handle)?;
        let (technology, node) = owner.current(world)?;
        let fields = node.and_then(|n| world.tech().node_data(n)).map(|d| &d.fields);
        let product = fields.filter(|f| f.mMakesUnit).map(|f| class_slot(world, f.mUnitClass).flatten());
        let id = crate::tech_consts::EECivPowerID::kCivPowerBundeswehr as i32;
        let bundeswehr = fields.is_some_and(|f| {
            !f.mMakesUnit
                && f.mKind == 3
                && world.tech().civ.power(id).is_some_and(|p| p.mTechnology as i32 == f.mPrerequisite1)
        });
        Some(Self { owner, technology, node, product, bundeswehr })
    }
}

pub(super) fn due_research(world: &crate::World, unit: u64) -> Option<(i64, bool)> {
    let r = Research::read(world, unit)?;
    r.node?;
    r.product.is_none().then_some((i64::from(r.technology), r.bundeswehr))
}

pub(crate) enum Completion {
    Explicit(i32),
    Queued,
    Building(u64),
}

struct PendingResearch {
    tree: BoundTree,
    technology: i32,
    researcher: Option<UnitId>,
}

#[derive(Default)]
pub(crate) struct CompletionPlan {
    pub(crate) player: u64,
    pub(super) product: Option<Option<UnitClassHandle>>,
    research: Option<PendingResearch>,
}

impl Completion {
    /// Resolve the producing unit, product and tree before research callbacks
    /// can replace an actor or transfer a building. A completed building uses
    /// the worker's player but never passes the worker as a researcher.
    pub(crate) fn plan(self, world: &crate::World, unit: u64) -> Option<CompletionPlan> {
        let (actor, technology, product, researcher) = match self {
            Self::Explicit(id) => {
                let actor = ResearchOwner::read(world, unit)?;
                let key = actor.unit;
                (actor, Some(id), None, Some(key))
            }
            Self::Queued => {
                let task = Research::read(world, unit)?;
                let key = task.owner.unit;
                (task.owner, Some(task.technology), task.product, Some(key))
            }
            Self::Building(building) => {
                let worker = ResearchOwner::read(world, unit)?;
                let technology = rec::unit_in(world, building)
                    .and_then(|u| world.class(u.unit.mUnitClass?))
                    .map(|c| world.technology_of(world.player_by_handle(worker.player), c));
                (worker, technology, None, None)
            }
        };
        let research = technology
            .filter(|_| product.is_none())
            .and_then(|technology| Some(PendingResearch { tree: actor.bind(world)?, technology, researcher }));
        Some(CompletionPlan { player: actor.player, product, research })
    }
}

impl CompletionPlan {
    pub(crate) fn finish(mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Self {
        if let Some(pending) = self.research.take() {
            pending.tree.walk_in(owner).research(pending.technology, pending.researcher, sim_world);
        }
        self
    }
}

/// Negative indices request the gate fallback. An empty or out-of-range
/// positive slot is instead a successful lookup of a null class.
fn class_slot(world: &crate::World, index: i32) -> Option<Option<UnitClassHandle>> {
    Some(world.unit_classes().handle_at(usize::try_from(index).ok()?))
}

struct TechnologyClass(i32);

struct Product {
    #[cfg(not(test))]
    player: Option<crate::ids::PlayerHandle>,
    node: Option<TechNodeId>,
    class: Option<Option<UnitClassHandle>>,
}

impl PlayerQuery for TechnologyClass {
    type Output = Product;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let node = crate::tech::nodes::PlayerTechnology(self.0).read(world, player);
        let index = node.and_then(|n| world.tech().node_data(n)).map_or(0, |d| d.fields.mUnitClass);
        Product {
            #[cfg(not(test))]
            player,
            node,
            class: class_slot(world, index),
        }
    }
}

/// Read the built flag and the first queue entry together. A refund can
/// change the queue, so the next entry is always resolved after it returns.
#[derive(Clone, Copy)]
pub(super) enum ProductionFront {
    Start,
    AfterRefund,
}

pub(super) struct Front {
    pub tech: i64,
    pub flags: i64,
    pub node: u64,
    pub available: bool,
}

impl RecordQuery for ProductionFront {
    type Value = Option<Front>;
    fn resolve(self, world: &crate::World, unit: Option<crate::ids::UnitHandle>) -> Self::Value {
        match self {
            Self::Start if Query::Built.get(world, unit) == 0 => return None,
            Self::AfterRefund if Query::QueueEmpty.get(world, unit) != 0 => return None,
            _ => {}
        }
        let tech = Query::Technology(0).get(world, unit);
        let flags = if matches!(self, Self::Start) { Query::FrontFlag.get(world, unit) } else { 0 };
        let node = crate::tech::nodes::PlayerTechnology(tech as i32)
            .query_in(world, Roster::OwnerOf(crate::ids::UnitHandle::opt_u64(unit)))
            .expect("live node");
        Some(Front { tech, flags, node: node.to_raw(), available: world.tech_available(node) })
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Self::Value {
        match self {
            Self::Start if Query::Built.recorded(peer, &mut read) == 0 => return None,
            Self::AfterRefund if Query::QueueEmpty.recorded(peer, &mut read) != 0 => return None,
            _ => {}
        }
        let tech = Query::Technology(0).recorded(peer, &mut read);
        let flags = if matches!(self, Self::Start) { Query::FrontFlag.recorded(peer, &mut read) } else { 0 };
        let node = read(Trace::ResearchNode, 0, tech) as u64;
        Some(Front { tech, flags, node, available: read(Trace::NodeAvailable, node, 0) != 0 })
    }
}

/// The affordability check may have changed the producing player's stats.
#[derive(Clone, Copy)]
pub(super) struct ProductStats(pub u64);

impl RecordQuery for ProductStats {
    type Value = Option<(i32, Option<UnitClassHandle>, f32)>;
    fn resolve(self, world: &crate::World, unit: Option<crate::ids::UnitHandle>) -> Self::Value {
        let fields = &world.tech().node_data(nd(self.0)?)?.fields;
        if !fields.mMakesUnit {
            return None;
        }
        let kind = fields.mUnitClass;
        let class = usize::try_from(kind).ok().and_then(|index| world.unit_classes().handle_at(index));
        let target = super::unit_queries::UnitQueries { unit, class: None }.resolve(world);
        let scale = target
            .owner()
            .and_then(|p| p.objects.upgrades.get(kind as usize))
            .and_then(|&handle| world.upgrade(handle))
            .map_or(0.0, |u| u.fields.mBuildTimeScale);
        Some((kind, class, scale))
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Self::Value {
        if read(Trace::NodeMakesUnit, self.0, 0) == 0 {
            return None;
        }
        let kind = read(Trace::NodeUnitClass, self.0, 0) as i32;
        let class = UnitClassHandle::from_u64(Query::LookupClass(kind).recorded(peer, &mut read) as u64);
        let scale = f32::from_bits(read(Trace::BuildTimeScale, 0, i64::from(kind)) as u32);
        Some((kind, class, scale))
    }
}

#[derive(Clone, Copy)]
pub(super) struct ProductionTime {
    pub node: u64,
    pub flags: i64,
    pub scale: f32,
}

impl RecordQuery for ProductionTime {
    type Value = i32;
    fn resolve(self, world: &crate::World, unit: Option<crate::ids::UnitHandle>) -> i32 {
        if Query::InstantBuild.get(world, unit) != 0 {
            return 1;
        }
        let node = nd(self.node).expect("live node");
        if self.flags & 1 != 0 && world.tech().node_data(node).is_some_and(|d| d.fields.mMakesUnit) {
            return 2;
        }
        ee_base::math::um::lrintf(to::build_time(world, node) as f32 * self.scale)
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> i32 {
        if Query::InstantBuild.recorded(peer, &mut read) != 0 {
            return 1;
        }
        if self.flags & 1 != 0 && read(Trace::NodeMakesUnit, self.node, 0) != 0 {
            return 2;
        }
        ee_base::math::um::lrintf(read(Trace::NodeBuildTime, self.node, 0) as i32 as f32 * self.scale)
    }
}

pub(super) fn queued_node(world: &crate::World, unit: u64, technology: i32) -> u64 {
    crate::tech::nodes::PlayerTechnology(technology)
        .query_in(world, Roster::OwnerOf(unit))
        .map_or(0, TechNodeId::to_raw)
}

pub(super) struct CurrentResearch {
    player: u64,
    node: Option<TechNodeId>,
}

impl CurrentResearch {
    pub(super) fn read(world: &crate::World, unit: u64) -> Option<Self> {
        let researcher = ResearchOwner::read(world, unit)?;
        Some(Self { player: researcher.player, node: researcher.current(world)?.1 })
    }

    pub(super) fn handle(&self) -> u64 {
        self.node.map_or(0, TechNodeId::to_raw)
    }
}

use crate::world::preload::{MediaPost, PreloadPost};

impl PreloadPost {
    pub fn class(world: &crate::World, unit: u64, load: bool) -> Self {
        let class = world.units().get_by_handle(unit).and_then(|u| u.unit.mUnitClass).and_then(|id| world.class(id));
        Self::read(world, unit, MediaPost::class(load), class.map_or(0, |c| c.fields.mUnitType as i32))
    }

    pub(super) fn read(world: &crate::World, unit: u64, kind: MediaPost, value: i32) -> Self {
        let player = world
            .units()
            .get_by_handle(unit)
            .and_then(|u| u.rts.mPlayer)
            .and_then(|id| crate::world::PlayerView::from_slot_in(world, id))
            .map_or(0, |p| p.player().raw_id() as i32);
        Self { kind, player, value }
    }
}

enum ResearchUnload {
    Deferred(PreloadPost),
    Immediate(to::MediaUnload, Option<crate::ids::PlayerHandle>),
}

/// Production completion clears the effect before resetting the timer.
/// A citizen can then research an explicit technology. Building research
/// has already run by the time its effect is stopped.
#[derive(Clone, Copy)]
pub(super) enum ResearchChange {
    Play(i32),
    Cancel,
    Replace { technology: i32, new: i32 },
    FinishProduction { technology: Option<i32> },
}

#[derive(Clone, Copy)]
enum ResearchStage {
    Start,
    Released,
    Loaded,
}

#[derive(Default)]
struct ResearchCommit {
    non_wall: bool,
    load: Option<PreloadPost>,
    /// The producer's goal once production ended; `Some(None)` when it had none.
    goal: Option<Option<crate::ids::GoalId>>,
    completion: Option<CompletionPlan>,
}

impl ResearchChange {
    #[cfg(not(test))]
    pub(super) fn run(
        self,
        owner: &dyn GameWorld,
        unit: u64,
        sim_world: &mut crate::World,
    ) -> Option<Option<crate::ids::GoalId>> {
        self.drive(owner, unit, sim_world).goal
    }

    /// Cancellation clears the effect and production timer together. Class
    /// replacement in an unload callback must precede the wall decision.
    #[cfg(not(test))]
    pub(super) fn finish_production(owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) -> bool {
        Self::Cancel.drive(owner, unit, sim_world).non_wall
    }

    #[cfg(not(test))]
    fn drive(self, owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) -> ResearchCommit {
        use std::ops::ControlFlow::*;
        let mut stage = ResearchStage::Start;
        loop {
            let next =
                owner.update_in(sim_world, |world| self.advance(super::step::UnitStep::for_tick(world, unit), stage));
            stage = ResearchStage::Released;
            match next {
                Continue(ResearchUnload::Deferred(post)) => post.post(sim_world),
                Continue(ResearchUnload::Immediate(media, player)) => media.apply(owner, player, sim_world),
                Break(mut commit) => {
                    if let Some(load) = commit.load.take() {
                        load.post(sim_world);
                        if matches!(self, Self::Replace { .. }) {
                            stage = ResearchStage::Loaded;
                            continue;
                        }
                    }
                    if let Some(plan) = commit.completion.take() {
                        plan.finish(owner, sim_world);
                    }
                    return commit;
                }
            }
        }
    }

    fn advance(
        self,
        mut step: super::step::UnitStep<'_>,
        stage: ResearchStage,
    ) -> std::ops::ControlFlow<ResearchCommit, ResearchUnload> {
        use super::cu_records::{Change, Field};
        use std::ops::ControlFlow::*;
        const NONE: i32 = 100000;
        let unit = step.handle;
        if let (ResearchStage::Loaded, Self::Replace { technology, new }) = (stage, self) {
            step.finish_replacement(technology, new);
            return Break(ResearchCommit::default());
        }
        if matches!(stage, ResearchStage::Start) {
            let previous = Query::Research.get(step.world, unit) as i32;
            if let Self::Replace { technology, new } = self {
                if previous != technology {
                    step.replace_orders(technology, new);
                    return Break(ResearchCommit::default());
                }
            }
            if previous != NONE {
                let current = step.release_current_hero();
                if Query::WorldClearing.get(step.world, unit) == 0 {
                    return Continue(ResearchUnload::Deferred(PreloadPost::read(
                        step.world,
                        crate::ids::UnitHandle::opt_u64(unit),
                        MediaPost::UnloadTechnology,
                        previous,
                    )));
                }
                if let Some(current) = current {
                    let node = current.node.expect("a live tech node");
                    if let Some(media) = to::MediaUnload::read(step.world.tech(), node) {
                        return Continue(ResearchUnload::Immediate(
                            media,
                            crate::ids::PlayerHandle::from_u64(current.player),
                        ));
                    }
                }
            }
        }
        let next = match self {
            Self::Play(technology) | Self::Replace { new: technology, .. } => technology,
            Self::FinishProduction { .. } | Self::Cancel => NONE,
        };
        step.change(Change::Field(Field::Research(next)));
        let mut commit = ResearchCommit::default();
        match self {
            Self::FinishProduction { technology } => {
                if let Some(producer) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                    producer.complex.mProductionTime = 0;
                    commit.goal = Some(producer.complex.mGoalState);
                }
                commit.completion = technology.and_then(|tech| {
                    Completion::Explicit(tech).plan(step.world, crate::ids::UnitHandle::opt_u64(unit))
                });
            }
            Self::Play(_) | Self::Replace { .. } if next != NONE => {
                commit.load = Some(PreloadPost::read(
                    step.world,
                    crate::ids::UnitHandle::opt_u64(unit),
                    MediaPost::LoadTechnology,
                    next,
                ));
            }
            Self::Cancel => {
                use super::uu_body::SiteData;
                step.change(Change::Field(Field::ProductionTime(0)));
                commit.non_wall = !step.world.unit_class(crate::ids::UnitHandle::opt_u64(unit)).wall;
            }
            Self::Replace { technology, new } => step.finish_replacement(technology, new),
            Self::Play(_) => {}
        }
        Break(commit)
    }
}

/// Price and eligibility use the same producer, technology and player.
/// Retain the offer across the payment callback.
#[derive(Clone, Copy)]
pub(super) struct ResearchOffer(pub i64);

pub(super) struct Offer {
    pub node: u64,
    pub player: u64,
    pub kind: i32,
}

impl RecordQuery for ResearchOffer {
    type Value = Offer;
    fn resolve(self, world: &crate::World, unit: Option<crate::ids::UnitHandle>) -> Offer {
        let (player, kind) = rec::unit_and_class_in(world, unit)
            .map(|(u, class)| {
                (rec::player_handle_in(world, u.rts.mPlayer), class.map_or(0, |c| c.fields.mUnitType as i32))
            })
            .unwrap_or_default();
        let node = crate::tech::nodes::PlayerTechnology(self.0 as i32)
            .read(world, PlayerHandle::from_u64(player))
            .map_or(0, TechNodeId::to_raw);
        Offer { node, player, kind }
    }
    #[cfg(test)]
    fn recorded(self, _peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Offer {
        Offer { node: read(Trace::ResearchNode, 0, self.0) as u64, player: 0, kind: 0 }
    }
}

pub(super) fn citizen_tech_has_type(world: &crate::World, handle: u64) -> bool {
    let Some(owner) = ResearchOwner::read(world, handle) else { return false };
    let Some(node) = owner.technology(world, T::kTechCitizen as i32) else { return false };
    let Some((_, Some(class))) = rec::unit_and_class_in(world, handle) else { return false };
    world.tech().node_data(node).is_some_and(|data| data.contains_class(class.fields.mUnitType as i32))
}

#[cfg(not(test))]
pub(crate) fn gate_plan(world: &crate::World, index: i32, technology: i32) -> super::ucb_gate::GatePlan {
    let owner = super::rec::order_player(world, index as usize).map(|p| p.key());
    let Product { player, class, .. } = TechnologyClass(technology).read(world, owner);
    // The old fallback reread the same negative class index as usize.
    // It cannot name a slot in the class table.
    let class = class.flatten();
    super::ucb_gate::GatePlan { player, class }
}
#[cfg(not(test))]
pub(super) enum GateResearch {
    BeforePlacement,
    AfterPlacement,
}

#[cfg(not(test))]
impl super::player::PlayerQuery for GateResearch {
    /// None if placement must run first: it may update the tree. Else the space gates' technology (none: a mod left it
    /// out).
    type Output = Option<Option<TechNodeId>>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        if matches!(self, Self::BeforePlacement)
            && world.editor.active
            && !crate::world::WorldView::from_world(world).is_some_and(|w| w.game_screen_active())
        {
            return None;
        }
        let owner = world.player_id_of_addr(PlayerHandle::opt_raw(player)).and_then(|id| world.player(id));
        let tree = owner.and_then(|pl| pl.objects.mTechnologies);
        Some(tree.and_then(|t| world.tech().tree_get(t, T::kTechGateSpace as i32)))
    }
}

#[cfg(not(test))]
pub(crate) fn space_gates(world: &crate::World, node: Option<TechNodeId>, class: Option<UnitClassHandle>) -> bool {
    node.is_some_and(|node| world.tech_available(node))
        && world
            .unit_classes()
            .by_handle(class)
            .is_some_and(|c| c.fields.mUnitType != crate::unit_ids::EEUnitTypeID::kUnitTypeGatePalisades as u32)
}

/// The fighters of the air host (EEUnitClassAir.cpp `kUcaFighters`).
const UCA_FIGHTERS: [i32; 3] =
    [T::kTechInf15Watchman as i32, T::kTechInf14Guardian as i32, T::kTechInf13Sentinel as i32];

/// Select a carrier fighter only if the player's technology is both available and allowed.
pub(super) fn carrier_fighter(world: &crate::World, player: i32) -> Option<usize> {
    let player = Roster::Slot(player as usize).resolve(world);
    let tree = crate::tech::nodes::active_tree(world, player)?;
    let tech = world.tech();
    UCA_FIGHTERS.into_iter().find_map(|technology| {
        let node = tech.tree_get(tree, technology)?;
        (world.tech_available(node) && tech.fields(node).mIsAllowed)
            .then(|| tech.node_data(node).map_or(0, |d| d.fields.mUnitClass as usize))
    })
}

/// A missing technology drops the order. A missing class only disallows the node.
pub(super) fn repair_technology(world: &mut crate::World, player: u64, tech: i32, check_class: bool) -> bool {
    let Product { node: Some(node), class, .. } = TechnologyClass(tech).read(world, PlayerHandle::from_u64(player))
    else {
        return false;
    };
    if check_class && class.flatten().is_none() {
        world.tech_mut().fields_mut(node).mIsAllowed = false;
    }
    true
}

/// Keep the index when the technology exists but its calamity slot is empty.
/// A missing node leaves the caller's output untouched.
pub(super) struct TechnologyCalamity(pub i32);

impl PlayerQuery for TechnologyCalamity {
    type Output = Option<(u32, Option<crate::tech::calamity_class::ClassSnapshot>)>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let node = crate::tech::nodes::PlayerTechnology(self.0).read(world, player)?;
        let index = world.tech().node_data(node).map_or(0, |data| data.fields.mCalamity);
        let class = world.calamity_classes.class(crate::tech::calamity_class::ClassKey::Index(index));
        Some((index, class))
    }
}

pub(super) fn wall_class_in(world: &crate::World, player: u64, tech: i64) -> Option<UnitClassHandle> {
    TechnologyClass(tech as i32).query_in(world, player).class.flatten()
}

/// Both technologies belong to the garrison owner. A missing replacement
/// class still reports the upgrade, but cannot authorize replacement.
pub(crate) fn garrison_upgrade(world: &crate::World, unit: u64, technology: i32) -> Option<(i32, bool)> {
    let owner = ResearchOwner::read(world, unit)?;
    let node = owner.technology(world, technology)?;
    let effect = world.tech().research_step(node, Some(0), None).1.and_then(|step| step.effect);
    // An installed tree can contain an epoch without a replacement event.
    let effect = if super::rec::standalone_orders(world) { effect? } else { effect.expect("researched event effect") };
    let upgrade = effect.mNewUnitClass;
    let available = class_slot(world, upgrade)
        .flatten()
        .and_then(|handle| crate::world::ClassView::from_world_handle(world, handle))
        .map(|class| world.technology_of(world.player_by_handle(owner.player), class.unit_class()))
        .and_then(|technology| owner.technology(world, technology))
        .is_some_and(|id| world.tech_available(id));
    Some((upgrade, available))
}

pub(crate) fn node_info(world: &crate::World, node: TechNodeId) -> (i32, i32, i32) {
    let data = &world.tech().node_data(node).expect("a loaded tech node").fields;
    (data.mID, data.mKind, to::build_time(world, node))
}

/// Both the command's range and the goal's class come from the caster's
/// current player. A missing technology has no snapshot. A missing slot
/// leaves the technology's index intact but requires reaching the target.
pub(super) struct Caster {
    pub origin: [f32; 3],
    pub index: u32,
    pub class: Option<crate::tech::calamity_class::ClassSnapshot>,
}

impl Caster {
    pub(crate) fn read_in(world: &crate::World, handle: u64, technology: i32) -> Option<Self> {
        let source = rec::unit_in(world, handle)?;
        let owner = world.player_handle(source.rts.mPlayer?);
        if owner == 0 {
            return None;
        }
        let (index, class) = TechnologyCalamity(technology).read(world, PlayerHandle::from_u64(owner))?;
        Some(Self { origin: super::uu_cases::unit_position_in(world, source), index, class })
    }
}

pub(super) fn space_wall_available(world: &crate::World, player: u64) -> bool {
    technology_available(world, player, T::kTechWallSpace as i32)
}

#[cfg(test)]
mod slot_tests {
    use super::*;
    #[test]
    fn research_releases_old_media_before_rebinding_the_load_to_the_live_player() {
        use crate::units::step::UnitStep;
        use std::ops::ControlFlow::*;
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.mPlayerID = 7;
        world.set_player(player, owner);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mPlayer = Some(player);
        unit.complex.mCurrentResearch = 42;
        let (key, unit) = world.units_mut().insert(unit, true);
        let change = ResearchChange::Play(43);
        let Continue(ResearchUnload::Deferred(old)) =
            change.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Start)
        else {
            panic!("expected deferred unload")
        };
        assert!(matches!(old.kind, MediaPost::UnloadTechnology));
        assert_eq!((old.player, old.value), (7, 42));
        assert_eq!(world.units().get(key).unwrap().complex.mCurrentResearch, 42);
        world.player_mut(player).unwrap().rts.mPlayerID = 9;
        let Break(ResearchCommit { load: Some(load), .. }) =
            change.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Released)
        else {
            panic!("expected load")
        };
        assert!(matches!(load.kind, MediaPost::LoadTechnology));
        assert_eq!((load.player, load.value), (9, 43));
        assert_eq!(world.units().get(key).unwrap().complex.mCurrentResearch, 43);
        world.units_mut().get_mut(key).unwrap().complex.mProductionTime = 27;
        let clear = ResearchChange::FinishProduction { technology: Some(43) };
        assert!(matches!(
            clear.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Start),
            Continue(ResearchUnload::Deferred(_))
        ));
        assert_eq!(world.units().get(key).unwrap().complex.mProductionTime, 27);
        let Break(done) = clear.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Released) else {
            panic!("expected cleared timer")
        };
        assert_eq!(done.goal, Some(None));
        assert!(done.load.is_none());
        assert_eq!(done.completion.unwrap().player, world.player_handle(player));
        assert_eq!(world.units().get(key).unwrap().complex.mProductionTime, 0);
        assert_eq!(world.units().get(key).unwrap().complex.mCurrentResearch, 100000);
        assert!(matches!(
            ResearchChange::Play(44).advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Start),
            Break(ResearchCommit { load: Some(_), .. })
        ));
    }

    #[test]
    fn replacement_observes_queue_edits_during_load_and_does_not_replay_the_effect() {
        use super::super::{cu_records::production_entry, step::UnitStep};
        use std::ops::ControlFlow::*;
        let mut world = crate::World::new();
        let mut producer = Box::new(crate::world::Unit::new(true));
        producer.complex.mCurrentResearch = 17;
        producer.complex.mProductionTime = 51;
        producer.complex.mBuildQueue.push(production_entry(17, 0));
        let (key, unit) = world.units_mut().insert(producer, true);
        let change = ResearchChange::Replace { technology: 17, new: 23 };
        assert!(matches!(
            change.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Start),
            Continue(ResearchUnload::Deferred(_))
        ));
        assert!(matches!(
            change.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Released),
            Break(ResearchCommit { load: Some(_), .. })
        ));
        let producer = &mut world.units_mut().get_mut(key).unwrap().complex;
        assert_eq!(producer.mCurrentResearch, 23);
        assert_eq!(producer.mBuildQueue[0].mTechnology, 17);
        producer.mBuildQueue.push(production_entry(17, 1));
        producer.mCurrentResearch = 42;
        assert!(matches!(
            change.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Loaded),
            Break(ResearchCommit { load: None, .. })
        ));
        let producer = &world.units().get(key).unwrap().complex;
        assert_eq!(producer.mCurrentResearch, 42);
        assert_eq!(
            producer.mBuildQueue.iter().map(|e| (e.mTechnology, e.mFlag)).collect::<Vec<_>>(),
            [(23, 0), (23, 1)]
        );
        let remove = ResearchChange::Replace { technology: 23, new: 100000 };
        assert!(matches!(remove.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Start), Break(_)));
        let producer = &world.units().get(key).unwrap().complex;
        assert!(producer.mBuildQueue.is_empty());
        assert_eq!(producer.mProductionTime, 51);
        assert!(matches!(
            ResearchChange::Cancel.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Start),
            Continue(_)
        ));
        assert_eq!(world.units().get(key).unwrap().complex.mProductionTime, 51);
        assert!(matches!(
            ResearchChange::Cancel.advance(UnitStep::for_tick(&mut world, unit), ResearchStage::Released),
            Break(ResearchCommit { non_wall: true, .. })
        ));
        let producer = &world.units().get(key).unwrap().complex;
        assert_eq!((producer.mProductionTime, producer.mCurrentResearch), (0, 100000));
    }

    #[test]
    fn product_stats_and_duration_use_the_current_upgrade_and_node() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mBuildTimeScale = 1.5;
        let stats = world.register_upgrade(stats);
        owner.objects.upgrades = vec![0, 0, stats];
        world.set_player(player, owner);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mPlayer = Some(player);
        let (_, handle) = world.units_mut().insert(unit, true);
        let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), crate::world::UnitClass::new());
        let store = world.tech_mut();
        let data = store.new_data();
        let node = store.new_node(false);
        store.fields_mut(node).mData = Some(data);
        let fields = &mut store.data_mut(data).unwrap().fields;
        fields.mMakesUnit = true;
        fields.mUnitClass = 2;
        fields.mBuildTime = 8;
        let product = ProductStats(node.to_raw());
        assert_eq!(product.resolve(&world, crate::ids::UnitHandle::from_u64(handle)), Some((2, Some(class), 1.5)));
        world.upgrade_mut(stats).unwrap().fields.mBuildTimeScale = 2.0;
        assert_eq!(product.resolve(&world, crate::ids::UnitHandle::from_u64(handle)), Some((2, Some(class), 2.0)));
        let duration = ProductionTime { node: node.to_raw(), flags: 1, scale: 1.5 };
        assert_eq!(duration.resolve(&world, crate::ids::UnitHandle::from_u64(handle)), 2);
        world.tech_mut().data_mut(data).unwrap().fields.mMakesUnit = false;
        assert!(product.resolve(&world, crate::ids::UnitHandle::from_u64(handle)).is_none());
        assert_eq!(duration.resolve(&world, crate::ids::UnitHandle::from_u64(handle)), 12);
    }

    #[test]
    fn queued_research_keeps_the_original_unit_generation() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mPlayer = Some(player);
        unit.complex.mCurrentResearch = 42;
        let (id, handle) = world.units_mut().insert(unit, true);
        assert!(Research::read(&world, handle).is_none());
        world.set_player(player, Box::new(crate::world::Player::new()));
        let task = Research::read(&world, handle).unwrap();
        assert_eq!(task.technology, 42);
        assert_eq!(task.owner.unit, id);
        let old = world.units_mut().remove(id).unwrap();
        let (replacement, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        assert_ne!(replacement, task.owner.unit);
        assert!(world.units().get(task.owner.unit).is_none());
        assert!(ResearchOwner::read(&world, handle).is_none());
        drop(old);
    }

    #[test]
    fn queued_technology_follows_the_installed_tree_not_just_the_player_handle() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mPlayer = Some(slot);
        unit.complex.mCurrentResearch = 0;
        let (_, handle) = world.units_mut().insert(unit, true);
        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.new_node(true);
        let data = store.new_data();
        store.data_mut(data).unwrap().fields.mID = 0;
        store.fields_mut(epoch).mData = Some(data);
        store.tree_fields_mut(tree).epochs_mut().push(epoch);
        let mut owner = Box::new(crate::world::Player::new());
        owner.objects.mTechnologies = Some(tree);
        let player = world.register_unplaced_player(owner);
        world.stage_player(slot, player.raw());
        let staged = ResearchOwner::read(&world, handle).unwrap();
        assert_eq!(staged.player, player.raw_u64());
        assert_eq!(staged.current(&world), Some((0, None)));
        world.install_player_from_handle(slot, player);
        let installed = ResearchOwner::read(&world, handle).unwrap();
        assert_eq!(installed.current(&world), Some((0, Some(epoch))));
        world.player_mut(slot).unwrap().objects.mTechnologies = None;
        assert_eq!(ResearchOwner::read(&world, handle).unwrap().current(&world), Some((0, None)));
    }

    #[test]
    fn research_uses_the_producer_but_a_building_keeps_only_the_workers_player() {
        let mut world = crate::World::new();
        let pid = crate::ids::PlayerId::new(1).unwrap();
        let tech = world.tech_mut();
        tech.begin_database();
        let tree = tech.new_tree();
        let epoch = tech.prepare_epoch(tree, 0);
        let node = tech.prepare_node(epoch);
        tech.node_data_mut(node).unwrap().fields.mID = 18;
        tech.index_database_node(epoch, 0, node);
        tech.finish_database(tree, 1);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mTechnologies = Some(tree);
        world.set_player(pid, player);
        let class_id = crate::ids::ClassId::new(2);
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = 11;
        class.fields.mTechnology = 18;
        world.unit_classes_mut().insert(class_id, class);
        let mut producer = Box::new(crate::world::Unit::new(true));
        producer.rts.mPlayer = Some(pid);
        producer.unit.mUnitClass = Some(class_id);
        producer.complex.mCurrentResearch = 18;
        let (id, unit) = world.units_mut().insert(producer, false);
        let mut building = Box::new(crate::world::Unit::new(true));
        building.unit.mUnitClass = Some(class_id);
        let (_, building) = world.units_mut().insert(building, false);
        let offer = ResearchOffer(18).resolve(&world, crate::ids::UnitHandle::from_u64(unit));
        assert_eq!((offer.node, offer.player, offer.kind), (node.to_raw(), world.player_handle(pid), 11));
        for completion in [Completion::Explicit(18), Completion::Queued] {
            let plan = completion.plan(&world, unit).unwrap();
            let pending = plan.research.unwrap();
            assert_eq!((pending.technology, pending.researcher), (18, Some(id)));
        }
        let plan = Completion::Building(building).plan(&world, unit).unwrap();
        assert_eq!(plan.player, offer.player);
        let pending = plan.research.unwrap();
        assert_eq!((pending.technology, pending.researcher), (18, None));
        world.player_mut(pid).unwrap().objects.mTechnologies = None;
        let plan = Completion::Building(building).plan(&world, unit).unwrap();
        assert_eq!(plan.player, offer.player);
        assert!(plan.research.is_none());
    }

    #[test]
    fn carrier_fighters_check_priority_allowed_and_availability_in_the_published_roster() {
        let mut header = crate::world::view_tests::FakeWorld::default();
        let mut world = crate::World::new();
        let tech = world.tech_mut();
        tech.begin_database();
        let tree = tech.new_tree();
        let epoch = tech.prepare_epoch(tree, 0);
        let nodes = UCA_FIGHTERS.map(|id| {
            let node = tech.prepare_node(epoch);
            let data = &mut tech.node_data_mut(node).unwrap().fields;
            data.mID = id;
            data.mUnitClass = id;
            let f = tech.fields_mut(node);
            f.mIsAvailable = true;
            f.mIsAllowed = true;
            f.mObsoleteEpoch = 5;
            tech.index_database_node(epoch, 0, node);
            node
        });
        tech.finish_database(tree, 1);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mTechnologies = Some(tree);
        let pid = crate::ids::PlayerId::new(1).unwrap();
        world.set_player(pid, player);
        header.rts.mPlayers[3] = world.player(pid).unwrap().as_handle() as usize;
        let records = crate::world::WorldView::fixture(&header).fixture_records();
        crate::world::game_hooks::GameSession::publish(&mut world, records);
        assert_eq!(carrier_fighter(&world, 1), None);
        for (i, node) in nodes.into_iter().enumerate() {
            assert_eq!(carrier_fighter(&world, 3), Some(UCA_FIGHTERS[i] as usize));
            if i == 0 {
                world.tech_mut().fields_mut(node).mIsAllowed = false;
            } else {
                world.tech_mut().fields_mut(node).mIsAvailable = false;
            }
        }
        assert_eq!(carrier_fighter(&world, 3), None);
    }

    #[test]
    fn foundation_preload_keeps_the_class_and_player_from_admission() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let class = crate::ids::ClassId::new(2);
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.mPlayerID = 7;
        world.set_player(player, owner);
        let mut row = crate::world::UnitClass::new();
        row.fields.mUnitType = 39;
        world.unit_classes_mut().insert(class, row);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mPlayer = Some(player);
        unit.unit.mUnitClass = Some(class);
        let (_, handle) = world.units_mut().insert(unit, true);
        let unload = PreloadPost::class(&world, handle, false);
        world.player_mut(player).unwrap().rts.mPlayerID = 12;
        world.class_mut(class).unwrap().fields.mUnitType = 42;
        let load = PreloadPost::class(&world, handle, true);
        assert!(matches!(unload.kind, MediaPost::UnloadClass));
        assert!(matches!(load.kind, MediaPost::LoadClass));
        assert_eq!((unload.player, unload.value), (7, 39));
        assert_eq!((load.player, load.value), (12, 42));
        unload.post(&mut world);
        load.post(&mut world);
        use crate::world::outputs::Output;
        assert_eq!(world.take_outputs(), Some(vec![Output::Preload(unload), Output::Preload(load)]));
    }

    #[test]
    fn missing_slots_do_not_trigger_the_negative_gate_fallback() {
        let mut w = crate::World::new();
        let class = w.unit_classes_mut().insert(crate::ids::ClassId::new(2), crate::world::UnitClass::new());
        assert_eq!(class_slot(&w, -1), None);
        assert_eq!(class_slot(&w, 1), Some(None));
        assert_eq!(class_slot(&w, i32::MAX), Some(None));
        assert_eq!(class_slot(&w, 2), Some(Some(class)));
    }
}
