//! Unit research and upgrade queries over the current player’s technology tree.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64
#![cfg_attr(test, allow(dead_code))] // the hooks are the game hosts' (not(test))

#[cfg(test)]
use super::cu_records::Trace;
use super::cu_records::{Query, RecordQuery};
use crate::ids::CalamityId;
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{PlayerHandle, PlayerId, TechNodeId, TechTreeId, UnitClassHandle, UnitHandle, UnitId};
use crate::tech::nodes::BoundTree;
use crate::tech::tree_objects as to;
use crate::tech_tree_ids::EETechKind;
use crate::units::player::PlayerQuery;
use crate::units::player_units::Roster;
use crate::units::rec;
use crate::world::game_hooks::GameWorld;
use ee_data::known;

pub(super) fn node_class(world: &crate::World, node: Option<TechNodeId>) -> Option<ClassId> {
    // the number 0 names no unit type
    world.tech().node_data(node?)?.fields.unit_class.filter(|&class| class != ClassId::default())
}

pub(crate) fn technology_available(
    world: &crate::World,
    player: Option<PlayerHandle>,
    technology: TechnologyId,
) -> bool {
    PlayerTechAvailable(technology).read(world, player)
}

struct PlayerTechAvailable(TechnologyId);

impl PlayerQuery for PlayerTechAvailable {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> bool {
        crate::tech::nodes::PlayerTechnology(self.0).read(world, player).is_some_and(|n| world.tech_available(n))
    }
}

struct ResearchOwner {
    unit: UnitId,
    player: PlayerHandle,
    tree: Option<TechTreeId>,
}

impl ResearchOwner {
    fn read(world: &crate::World, handle: UnitHandle) -> Option<Self> {
        let unit = rec::unit_id_in(world, handle)?;
        let player = world.player_key(world.units().get(unit)?.rts.player?)?;
        let tree = crate::tech::nodes::active_tree(world, player);
        Some(Self { unit, player, tree })
    }

    fn technology(&self, world: &crate::World, technology: TechnologyId) -> Option<TechNodeId> {
        world.tech().tree_get(self.tree?, technology)
    }

    fn current(&self, world: &crate::World) -> Option<(Option<TechnologyId>, Option<TechNodeId>)> {
        let technology = world.units().get(self.unit)?.complex.current_research;
        Some((technology, technology.and_then(|id| self.technology(world, id))))
    }

    fn bind(&self, world: &crate::World) -> Option<BoundTree> {
        BoundTree::resolve(world, self.tree?)
    }
}

/// Read the queued task, including its output slot and any civilization
/// prerequisite, before research completion may mutate the tree.
struct Research {
    owner: ResearchOwner,
    technology: Option<TechnologyId>,
    node: Option<TechNodeId>,
    product: Option<Option<UnitClassHandle>>,
    bundeswehr: bool,
}

impl Research {
    fn read(world: &crate::World, handle: UnitHandle) -> Option<Self> {
        let owner = ResearchOwner::read(world, handle)?;
        let (technology, node) = owner.current(world)?;
        let fields = node.and_then(|n| world.tech().node_data(n)).map(|d| &d.fields);
        let product = fields.filter(|f| f.makes_unit).map(|f| class_slot(world, f.unit_class).flatten());
        let id = known::civ_power::BUNDESWEHR;
        let bundeswehr = fields.is_some_and(|f| {
            !f.makes_unit
                && f.kind() == Some(EETechKind::kTechKindRepeatable)
                && world.tech().civ.power(id).is_some_and(|p| p.technology == f.prerequisites[0].raw())
        });
        Some(Self { owner, technology, node, product, bundeswehr })
    }
}

pub(super) fn due_research(world: &crate::World, unit: UnitHandle) -> Option<(TechnologyId, bool)> {
    let r = Research::read(world, unit)?;
    r.node?;
    r.product.is_none().then_some((r.technology?, r.bundeswehr))
}

pub(crate) enum Completion {
    Explicit(TechnologyId),
    Queued,
    Building(UnitHandle),
}

struct PendingResearch {
    tree: BoundTree,
    technology: TechnologyId,
    researcher: Option<UnitId>,
}

#[derive(Default)]
pub(crate) struct CompletionPlan {
    pub(crate) player: Option<PlayerHandle>,
    pub(super) product: Option<Option<UnitClassHandle>>,
    research: Option<PendingResearch>,
}

impl Completion {
    /// Resolve the producing unit, product and tree before research callbacks
    /// can replace an actor or transfer a building. A completed building uses
    /// the worker's player but never passes the worker as a researcher.
    pub(crate) fn plan(self, world: &crate::World, unit: UnitHandle) -> Option<CompletionPlan> {
        let (actor, technology, product, researcher) = match self {
            Self::Explicit(id) => {
                let actor = ResearchOwner::read(world, unit)?;
                let key = actor.unit;
                (actor, Some(id), None, Some(key))
            }
            Self::Queued => {
                let task = Research::read(world, unit)?;
                let key = task.owner.unit;
                (task.owner, task.technology, task.product, Some(key))
            }
            Self::Building(building) => {
                let worker = ResearchOwner::read(world, unit)?;
                let technology = rec::unit_in(world, building)
                    .and_then(|u| world.class(u.unit.unit_class?))
                    .and_then(|c| world.technology_of(world.player_by_handle(worker.player), c));
                (worker, technology, None, None)
            }
        };
        let research = technology
            .filter(|_| product.is_none())
            .and_then(|technology| Some(PendingResearch { tree: actor.bind(world)?, technology, researcher }));
        Some(CompletionPlan { player: Some(actor.player), product, research })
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

/// No unit type requests the gate fallback. A unit type without a class is
/// instead a successful lookup of a null class.
fn class_slot(world: &crate::World, class: Option<ClassId>) -> Option<Option<UnitClassHandle>> {
    Some(world.unit_classes().handle_at(class?.index()))
}

struct TechnologyClass(TechnologyId);

struct Product {
    #[cfg(not(test))]
    player: Option<PlayerHandle>,
    node: Option<TechNodeId>,
    class: Option<Option<UnitClassHandle>>,
}

impl PlayerQuery for TechnologyClass {
    type Output = Product;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let node = crate::tech::nodes::PlayerTechnology(self.0).read(world, player);
        // without the data the class is looked up and missing, as with a number that has no row
        let made =
            node.and_then(|n| world.tech().node_data(n)).map_or(Some(ClassId::default()), |d| d.fields.unit_class);
        Product {
            #[cfg(not(test))]
            player,
            node,
            class: class_slot(world, made),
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
    pub tech: TechnologyId,
    pub flags: i64,
    pub node: TechNodeId,
    pub available: bool,
}

impl RecordQuery for ProductionFront {
    type Value = Option<Front>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        match self {
            Self::Start if Query::Built.get(world, unit) == 0 => return None,
            Self::AfterRefund if Query::QueueEmpty.get(world, unit) != 0 => return None,
            _ => {}
        }
        let tech = TechnologyId::new(Query::Technology(0).get(world, unit) as i32);
        let flags = if matches!(self, Self::Start) { Query::FrontFlag.get(world, unit) } else { 0 };
        let node =
            crate::tech::nodes::PlayerTechnology(tech).query_in(world, Roster::OwnerOf(unit)).expect("live node");
        Some(Front { tech, flags, node, available: world.tech_available(node) })
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Self::Value {
        match self {
            Self::Start if Query::Built.recorded(peer, &mut read) == 0 => return None,
            Self::AfterRefund if Query::QueueEmpty.recorded(peer, &mut read) != 0 => return None,
            _ => {}
        }
        let tech = TechnologyId::new(Query::Technology(0).recorded(peer, &mut read) as i32);
        let flags = if matches!(self, Self::Start) { Query::FrontFlag.recorded(peer, &mut read) } else { 0 };
        let node = read(Trace::ResearchNode, 0, i64::from(tech.raw())) as u64;
        let available = read(Trace::NodeAvailable, node, 0) != 0;
        Some(Front { tech, flags, node: TechNodeId::fixture(node as u32), available })
    }
}

/// The affordability check may have changed the producing player's stats.
#[derive(Clone, Copy)]
pub(super) struct ProductStats(pub TechNodeId);

impl RecordQuery for ProductStats {
    type Value = Option<(Option<ClassId>, Option<UnitClassHandle>, f32)>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let fields = &world.tech().node_data(self.0)?.fields;
        if !fields.makes_unit {
            return None;
        }
        let kind = fields.unit_class;
        let class = class_slot(world, kind).flatten();
        let target = super::unit_queries::UnitQueries { unit, class: None }.resolve(world);
        let scale = target
            .owner()
            .and_then(|p| p.objects.upgrades.get(kind?.index()))
            .and_then(|&handle| world.upgrade(handle))
            .map_or(0.0, |u| u.fields.build_time_scale);
        Some((kind, class, scale))
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Self::Value {
        if read(Trace::NodeMakesUnit, TechNodeId::tag(self.0), 0) == 0 {
            return None;
        }
        let kind = ClassId::from_record(read(Trace::NodeUnitClass, TechNodeId::tag(self.0), 0) as i32);
        let class = UnitClassHandle::from_u64(Query::LookupClass(kind).recorded(peer, &mut read) as u64);
        let scale = f32::from_bits(read(Trace::BuildTimeScale, 0, i64::from(ClassId::to_record(kind))) as u32);
        Some((kind, class, scale))
    }
}

#[derive(Clone, Copy)]
pub(super) struct ProductionTime {
    pub node: TechNodeId,
    pub flags: i64,
    pub scale: f32,
}

impl RecordQuery for ProductionTime {
    type Value = i32;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> i32 {
        if Query::InstantBuild.get(world, unit) != 0 {
            return 1;
        }
        let node = self.node;
        if self.flags & 1 != 0 && world.tech().node_data(node).is_some_and(|d| d.fields.makes_unit) {
            return 2;
        }
        ee_base::math::um::lrintf(to::build_time(world, node) as f32 * self.scale)
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> i32 {
        if Query::InstantBuild.recorded(peer, &mut read) != 0 {
            return 1;
        }
        if self.flags & 1 != 0 && read(Trace::NodeMakesUnit, TechNodeId::tag(self.node), 0) != 0 {
            return 2;
        }
        ee_base::math::um::lrintf(read(Trace::NodeBuildTime, TechNodeId::tag(self.node), 0) as i32 as f32 * self.scale)
    }
}

pub(super) fn queued_node(
    world: &crate::World,
    unit: Option<UnitHandle>,
    technology: TechnologyId,
) -> Option<TechNodeId> {
    crate::tech::nodes::PlayerTechnology(technology).query_in(world, Roster::OwnerOf(unit))
}

pub(super) struct CurrentResearch(Option<TechNodeId>);

impl CurrentResearch {
    pub(super) fn read(world: &crate::World, unit: UnitHandle) -> Option<Self> {
        let researcher = ResearchOwner::read(world, unit)?;
        Some(Self(researcher.current(world)?.1))
    }

    pub(super) fn node(&self) -> Option<TechNodeId> {
        self.0
    }
}

use crate::world::preload::PreloadPost;

impl PreloadPost {
    pub(super) fn read(world: &crate::World, unit: Option<UnitHandle>, technology: TechnologyId) -> Self {
        let player = rec::unit_in(world, unit)
            .and_then(|u| u.rts.player)
            .and_then(|id| crate::world::PlayerView::from_slot_in(world, id))
            .map_or(PlayerId::GAIA, |p| p.player().rts.player_id);
        Self { player, technology }
    }
}

/// Production completion clears the effect before resetting the timer.
/// A citizen can then research an explicit technology. Building research
/// has already run by the time its effect is stopped.
#[derive(Clone, Copy)]
pub(super) enum ResearchChange {
    Play(Option<TechnologyId>),
    Cancel,
    Replace { technology: TechnologyId, new: Option<TechnologyId> },
    FinishProduction { technology: Option<TechnologyId> },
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
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<Option<crate::ids::GoalId>> {
        self.drive(owner, unit, sim_world).goal
    }

    /// Cancellation clears the effect and production timer together.
    #[cfg(not(test))]
    pub(super) fn finish_production(owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        Self::Cancel.drive(owner, unit, sim_world).non_wall
    }

    #[cfg(not(test))]
    fn drive(self, owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) -> ResearchCommit {
        let mut commit = self.apply(super::step::UnitStep::for_tick(sim_world, unit));
        if let Some(load) = commit.load.take() {
            load.post(sim_world);
        }
        if let Some(plan) = commit.completion.take() {
            plan.finish(owner, sim_world);
        }
        commit
    }

    fn apply(self, mut step: super::step::UnitStep<'_>) -> ResearchCommit {
        use super::cu_records::{Change, Field};
        let unit = step.handle;
        let previous = TechnologyId::from_record(Query::Research.get(step.world, unit) as i32);
        if let Self::Replace { technology, new } = self {
            if previous != Some(technology) {
                step.replace_orders(technology, new);
                return ResearchCommit::default();
            }
        }
        if previous.is_some() {
            step.release_current_hero();
        }
        let next = match self {
            Self::Play(technology) | Self::Replace { new: technology, .. } => technology,
            Self::FinishProduction { .. } | Self::Cancel => None,
        };
        step.change(Change::Field(Field::Research(next)));
        let mut commit = ResearchCommit::default();
        if let (Self::Play(_) | Self::Replace { .. }, Some(next)) = (self, next) {
            commit.load = Some(PreloadPost::read(step.world, unit, next));
        }
        match self {
            Self::FinishProduction { technology } => {
                if let Some(producer) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                    producer.complex.production_time = 0;
                    commit.goal = Some(producer.complex.goal_state);
                }
                commit.completion =
                    technology.zip(unit).and_then(|(tech, unit)| Completion::Explicit(tech).plan(step.world, unit));
            }
            Self::Cancel => {
                use super::uu_body::SiteData;
                step.change(Change::Field(Field::ProductionTime(0)));
                commit.non_wall = !step.world.unit_class(unit).wall;
            }
            Self::Replace { technology, new } => step.finish_replacement(technology, new),
            Self::Play(_) => {}
        }
        commit
    }
}

/// Price and eligibility use the same producer, technology and player.
/// Retain the offer across the payment callback.
#[derive(Clone, Copy)]
pub(super) struct ResearchOffer(pub TechnologyId);

pub(super) struct Offer {
    pub node: Option<TechNodeId>,
    pub player: Option<PlayerHandle>,
    /// What would make it.
    pub kind: Option<ClassId>,
}

impl RecordQuery for ResearchOffer {
    type Value = Offer;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Offer {
        let (player, kind) = rec::unit_and_class_in(world, unit)
            .map(|(u, class)| (u.rts.player.and_then(|id| world.player_key(id)), class.map(|c| c.fields.unit_type)))
            .unwrap_or_default();
        let node = crate::tech::nodes::PlayerTechnology(self.0).read(world, player);
        Offer { node, player, kind }
    }
    #[cfg(test)]
    fn recorded(self, _peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Offer {
        Offer {
            node: TechNodeId::tagged(read(Trace::ResearchNode, 0, i64::from(self.0.raw())) as u64),
            player: None,
            kind: None,
        }
    }
}

pub(super) fn citizen_tech_has_type(world: &crate::World, handle: UnitHandle) -> bool {
    let Some(owner) = ResearchOwner::read(world, handle) else { return false };
    let Some(node) = owner.technology(world, known::tech::CITIZEN) else { return false };
    let Some((_, Some(class))) = rec::unit_and_class_in(world, handle) else { return false };
    world.tech().node_data(node).is_some_and(|data| data.contains_class(class.fields.unit_type))
}

#[cfg(not(test))]
pub(crate) fn gate_plan(
    world: &crate::World,
    player: Option<crate::ids::PlayerId>,
    technology: crate::ids::TechnologyId,
) -> super::ucb_gate::GatePlan {
    let owner = player.and_then(|player| super::rec::order_player(world, player)).map(|p| p.key());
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
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        if matches!(self, Self::BeforePlacement)
            && world.editor.active
            && !crate::world::WorldView::from_world(world).is_some_and(|w| w.game_screen_active())
        {
            return None;
        }
        let owner = world.player_id_of_addr(player).and_then(|id| world.player(id));
        let tree = owner.and_then(|pl| pl.objects.technologies);
        Some(tree.and_then(|t| world.tech().tree_get(t, known::tech::B_GATE_SPACE)))
    }
}

#[cfg(not(test))]
pub(crate) fn space_gates(world: &crate::World, node: Option<TechNodeId>, class: Option<UnitClassHandle>) -> bool {
    node.is_some_and(|node| world.tech_available(node))
        && world.unit_classes().by_handle(class).is_some_and(|c| c.fields.unit_type != known::unit::B_GATE_PALISADES)
}

/// The fighters of the air host (EEUnitClassAir.cpp `kUcaFighters`).
const UCA_FIGHTERS: [TechnologyId; 3] =
    [known::tech::INF15_WATCHMAN, known::tech::INF14_GUARDIAN, known::tech::INF13_SENTINEL];

/// Select a carrier fighter only if the player's technology is both available and allowed.
pub(super) fn carrier_fighter(world: &crate::World, player: PlayerId) -> Option<ClassId> {
    let player = Roster::Slot(player).resolve_key(world);
    let tree = crate::tech::nodes::active_tree(world, player)?;
    let tech = world.tech();
    UCA_FIGHTERS.into_iter().find_map(|technology| {
        let node = tech.tree_get(tree, technology)?;
        (world.tech_available(node) && tech.fields(node).is_allowed)
            .then(|| tech.node_data(node).and_then(|d| d.fields.unit_class).unwrap_or_default())
    })
}

/// A missing technology drops the order. A missing class only disallows the node.
pub(super) fn repair_technology(
    world: &mut crate::World,
    player: PlayerHandle,
    tech: TechnologyId,
    check_class: bool,
) -> bool {
    let Product { node: Some(node), class, .. } = TechnologyClass(tech).read(world, Some(player)) else {
        return false;
    };
    if check_class && class.flatten().is_none() {
        world.tech_mut().fields_mut(node).is_allowed = false;
    }
    true
}

/// The calamity that a technology casts, also one without a class. A missing node leaves the caller's output untouched.
pub(super) struct TechnologyCalamity(pub TechnologyId);

impl PlayerQuery for TechnologyCalamity {
    type Output = Option<(Option<CalamityId>, Option<crate::tech::calamity_class::ClassSnapshot>)>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let node = crate::tech::nodes::PlayerTechnology(self.0).read(world, player)?;
        let calamity = world.tech().node_data(node).and_then(|data| data.fields.calamity);
        let key = crate::tech::calamity_class::ClassKey::Index;
        Some((calamity, calamity.and_then(|id| world.calamity_classes.class(key(id)))))
    }
}

pub(super) fn wall_class_in(
    world: &crate::World,
    player: Option<PlayerHandle>,
    tech: TechnologyId,
) -> Option<UnitClassHandle> {
    TechnologyClass(tech).read(world, player).class.flatten()
}

/// Both technologies belong to the garrison owner. A missing replacement
/// class still reports the upgrade, but cannot authorize replacement.
pub(crate) fn garrison_upgrade(
    world: &crate::World,
    unit: UnitHandle,
    technology: TechnologyId,
) -> Option<(Option<ClassId>, bool)> {
    let owner = ResearchOwner::read(world, unit)?;
    let node = owner.technology(world, technology)?;
    let effect = world.tech().research_step(node, Some(0), None).1.and_then(|step| step.effect);
    // An installed tree can contain an epoch without a replacement event.
    let effect = if super::rec::standalone_orders(world) { effect? } else { effect.expect("researched event effect") };
    let upgrade = effect.new_unit_class;
    let available = class_slot(world, upgrade)
        .flatten()
        .and_then(|handle| crate::world::ClassView::from_world_handle(world, handle))
        .and_then(|class| world.technology_of(world.player_by_handle(owner.player), class.unit_class()))
        .and_then(|technology| owner.technology(world, technology))
        .is_some_and(|id| world.tech_available(id));
    Some((upgrade, available))
}

pub(crate) fn node_info(world: &crate::World, node: TechNodeId) -> (TechnologyId, i32, i32) {
    let data = &world.tech().node_data(node).expect("a loaded tech node").fields;
    (data.id, data.kind, to::build_time(world, node))
}

/// Both the command's range and the goal's class come from the caster's
/// current player. A missing technology has no snapshot. A missing slot
/// leaves the technology's index intact but requires reaching the target.
pub(super) struct Caster {
    pub origin: [f32; 3],
    pub calamity: Option<CalamityId>,
    pub class: Option<crate::tech::calamity_class::ClassSnapshot>,
}

impl Caster {
    pub(crate) fn read_in(world: &crate::World, handle: UnitHandle, technology: TechnologyId) -> Option<Self> {
        let source = rec::unit_in(world, handle)?;
        let owner = world.player_key(source.rts.player?)?;
        let (calamity, class) = TechnologyCalamity(technology).read(world, Some(owner))?;
        Some(Self { origin: super::uu_cases::unit_position_in(world, source), calamity, class })
    }
}

pub(super) fn space_wall_available(world: &crate::World, player: Option<PlayerHandle>) -> bool {
    technology_available(world, player, known::tech::B_WALL_SPACE)
}

#[cfg(test)]
mod slot_tests {
    use super::*;
    #[test]
    fn new_research_is_announced_with_its_player_and_ended_research_is_not() {
        use crate::units::step::UnitStep;
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.player_id = PlayerId::new(7).unwrap();
        world.set_player(player, owner);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.player = Some(player);
        unit.complex.current_research = Some(TechnologyId::new(42));
        let (key, unit) = world.units_mut().insert(unit, true);
        let started = ResearchChange::Play(Some(TechnologyId::new(43))).apply(UnitStep::for_tick(&mut world, unit));
        assert_eq!(
            started.load,
            Some(PreloadPost { player: PlayerId::new(7).unwrap(), technology: TechnologyId::new(43) })
        );
        assert_eq!(world.units().get(key).unwrap().complex.current_research, Some(TechnologyId::new(43)));
        world.units_mut().get_mut(key).unwrap().complex.production_time = 27;
        let clear = ResearchChange::FinishProduction { technology: Some(TechnologyId::new(43)) };
        let done = clear.apply(UnitStep::for_tick(&mut world, unit));
        assert_eq!(done.goal, Some(None));
        assert!(done.load.is_none());
        assert_eq!(done.completion.unwrap().player, world.player_key(player));
        assert_eq!(world.units().get(key).unwrap().complex.production_time, 0);
        assert_eq!(world.units().get(key).unwrap().complex.current_research, None);
        assert!(ResearchChange::Play(Some(TechnologyId::new(44)))
            .apply(UnitStep::for_tick(&mut world, unit))
            .load
            .is_some());
    }

    #[test]
    fn replacement_renames_every_queued_order() {
        use super::super::{cu_records::production_entry, step::UnitStep};
        let mut world = crate::World::new();
        let mut producer = Box::new(crate::world::Unit::new(true));
        producer.complex.current_research = Some(TechnologyId::new(17));
        producer.complex.production_time = 51;
        producer
            .complex
            .build_queue
            .extend([production_entry(TechnologyId::new(17), 0), production_entry(TechnologyId::new(17), 1)]);
        let (key, unit) = world.units_mut().insert(producer, true);
        let change = ResearchChange::Replace { technology: TechnologyId::new(17), new: Some(TechnologyId::new(23)) };
        assert!(change.apply(UnitStep::for_tick(&mut world, unit)).load.is_some());
        let producer = &world.units().get(key).unwrap().complex;
        assert_eq!(producer.current_research, Some(TechnologyId::new(23)));
        assert_eq!(
            producer.build_queue.iter().map(|e| (e.technology.raw(), e.flag)).collect::<Vec<_>>(),
            [(23, 0), (23, 1)]
        );
        // Another technology's research goes on while the queue changes.
        world.units_mut().get_mut(key).unwrap().complex.current_research = Some(TechnologyId::new(42));
        let remove = ResearchChange::Replace { technology: TechnologyId::new(23), new: None };
        assert!(remove.apply(UnitStep::for_tick(&mut world, unit)).load.is_none());
        let producer = &world.units().get(key).unwrap().complex;
        assert!(producer.build_queue.is_empty());
        assert_eq!((producer.production_time, producer.current_research), (51, Some(TechnologyId::new(42))));
        assert!(ResearchChange::Cancel.apply(UnitStep::for_tick(&mut world, unit)).non_wall);
        let producer = &world.units().get(key).unwrap().complex;
        assert_eq!((producer.production_time, producer.current_research), (0, None));
    }

    #[test]
    fn product_stats_and_duration_use_the_current_upgrade_and_node() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.build_time_scale = 1.5;
        let stats = world.register_upgrade(stats);
        owner.objects.upgrades = vec![None, None, Some(stats)];
        world.set_player(player, owner);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.player = Some(player);
        let (_, handle) = world.units_mut().insert(unit, true);
        let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), crate::world::UnitClass::new());
        let store = world.tech_mut();
        let data = store.new_data();
        let node = store.new_node(false);
        store.fields_mut(node).data = Some(data);
        let fields = &mut store.data_mut(data).unwrap().fields;
        fields.makes_unit = true;
        fields.unit_class = Some(ClassId::new(2));
        fields.build_time = 8;
        let product = ProductStats(node);
        assert_eq!(product.resolve(&world, Some(handle)), Some((Some(ClassId::new(2)), Some(class), 1.5)));
        world.upgrade_mut(stats).unwrap().fields.build_time_scale = 2.0;
        assert_eq!(product.resolve(&world, Some(handle)), Some((Some(ClassId::new(2)), Some(class), 2.0)));
        let duration = ProductionTime { node, flags: 1, scale: 1.5 };
        assert_eq!(duration.resolve(&world, Some(handle)), 2);
        world.tech_mut().data_mut(data).unwrap().fields.makes_unit = false;
        assert!(product.resolve(&world, Some(handle)).is_none());
        assert_eq!(duration.resolve(&world, Some(handle)), 12);
    }

    #[test]
    fn queued_research_keeps_the_original_unit_generation() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.player = Some(player);
        unit.complex.current_research = Some(TechnologyId::new(42));
        let (id, handle) = world.units_mut().insert(unit, true);
        assert!(Research::read(&world, handle).is_none());
        world.set_player(player, Box::new(crate::world::Player::new()));
        let task = Research::read(&world, handle).unwrap();
        assert_eq!(task.technology, Some(TechnologyId::new(42)));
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
        unit.rts.player = Some(slot);
        unit.complex.current_research = Some(TechnologyId::new(0));
        let (_, handle) = world.units_mut().insert(unit, true);
        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.new_node(true);
        let data = store.new_data();
        store.data_mut(data).unwrap().fields.id = TechnologyId::new(0);
        store.fields_mut(epoch).data = Some(data);
        store.tree_fields_mut(tree).epochs_mut().push(epoch);
        let mut owner = Box::new(crate::world::Player::new());
        owner.objects.technologies = Some(tree);
        let player = world.register_unplaced_player(owner);
        world.stage_player(slot, player);
        let staged = ResearchOwner::read(&world, handle).unwrap();
        assert_eq!(staged.player, player);
        assert_eq!(staged.current(&world), Some((Some(TechnologyId::new(0)), None)));
        world.install_player_from_handle(slot, player);
        let installed = ResearchOwner::read(&world, handle).unwrap();
        assert_eq!(installed.current(&world), Some((Some(TechnologyId::new(0)), Some(epoch))));
        world.player_mut(slot).unwrap().objects.technologies = None;
        assert_eq!(
            ResearchOwner::read(&world, handle).unwrap().current(&world),
            Some((Some(TechnologyId::new(0)), None))
        );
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
        tech.node_data_mut(node).unwrap().fields.id = TechnologyId::new(18);
        tech.index_database_node(epoch, 0, node);
        tech.finish_database(tree, 1);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.technologies = Some(tree);
        world.set_player(pid, player);
        let class_id = crate::ids::ClassId::new(2);
        let mut class = crate::world::UnitClass::new();
        class.fields.unit_type = ClassId::new(11);
        class.fields.technology = Some(TechnologyId::new(18));
        world.unit_classes_mut().insert(class_id, class);
        let mut producer = Box::new(crate::world::Unit::new(true));
        producer.rts.player = Some(pid);
        producer.unit.unit_class = Some(class_id);
        producer.complex.current_research = Some(TechnologyId::new(18));
        let (id, unit) = world.units_mut().insert(producer, false);
        let mut building = Box::new(crate::world::Unit::new(true));
        building.unit.unit_class = Some(class_id);
        let (_, building) = world.units_mut().insert(building, false);
        let offer = ResearchOffer(TechnologyId::new(18)).resolve(&world, Some(unit));
        assert_eq!((offer.node, offer.player, offer.kind), (Some(node), world.player_key(pid), Some(ClassId::new(11))));
        for completion in [Completion::Explicit(TechnologyId::new(18)), Completion::Queued] {
            let plan = completion.plan(&world, unit).unwrap();
            let pending = plan.research.unwrap();
            assert_eq!((pending.technology, pending.researcher), (TechnologyId::new(18), Some(id)));
        }
        let plan = Completion::Building(building).plan(&world, unit).unwrap();
        assert_eq!(plan.player, offer.player);
        let pending = plan.research.unwrap();
        assert_eq!((pending.technology, pending.researcher), (TechnologyId::new(18), None));
        world.player_mut(pid).unwrap().objects.technologies = None;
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
            data.id = id;
            data.unit_class = Some(ClassId::new(id.raw() as u16));
            let f = tech.fields_mut(node);
            f.is_available = true;
            f.is_allowed = true;
            f.obsolete_epoch = 5;
            tech.index_database_node(epoch, 0, node);
            node
        });
        tech.finish_database(tree, 1);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.technologies = Some(tree);
        let pid = crate::ids::PlayerId::new(1).unwrap();
        world.set_player(pid, player);
        header.rts.players[3] = Some(world.player(pid).unwrap().handle());
        let records = crate::world::WorldView::fixture(&header).fixture_records();
        crate::world::game_hooks::GameSession::publish(&mut world, records);
        assert_eq!(carrier_fighter(&world, PlayerId::new(1).unwrap()), None);
        for (i, node) in nodes.into_iter().enumerate() {
            assert_eq!(
                carrier_fighter(&world, PlayerId::new(3).unwrap()),
                Some(ClassId::new(UCA_FIGHTERS[i].raw() as u16))
            );
            if i == 0 {
                world.tech_mut().fields_mut(node).is_allowed = false;
            } else {
                world.tech_mut().fields_mut(node).is_available = false;
            }
        }
        assert_eq!(carrier_fighter(&world, PlayerId::new(3).unwrap()), None);
    }

    #[test]
    fn missing_slots_do_not_trigger_the_negative_gate_fallback() {
        let mut w = crate::World::new();
        let class = w.unit_classes_mut().insert(crate::ids::ClassId::new(2), crate::world::UnitClass::new());
        assert_eq!(class_slot(&w, None), None);
        assert_eq!(class_slot(&w, Some(ClassId::new(1))), Some(None));
        assert_eq!(class_slot(&w, Some(ClassId::new(u16::MAX))), Some(None));
        assert_eq!(class_slot(&w, Some(ClassId::new(2))), Some(Some(class)));
    }
}
