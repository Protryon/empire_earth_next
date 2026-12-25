//! What is asked of a player's record.

use super::*;
use crate::units::player_stats::Statistic;

pub(in crate::units) struct CurrentPlayer;

impl PlayerQuery for CurrentPlayer {
    type Output = Option<PlayerHandle>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        with_player_view(world, player, |view| view?.current_player_key()).flatten()
    }
}

/// Production eligibility, building selection and final queue admission
/// all use the same scenario exception to the hero limit. A published
/// false value wins even when a previous standalone session was a scenario.
pub(in crate::units) struct Scenario;

impl Scenario {
    pub(in crate::units) fn enabled(world: &crate::World, published: Option<crate::world::WorldView<'_>>) -> bool {
        match published {
            Some(view) => view.game_options().get().is_scenario_game,
            None => {
                super::super::rec::standalone_orders(world)
                    && world.standalone_options.is_some_and(|options| options.is_scenario_game)
            }
        }
    }
}

impl PlayerQuery for Scenario {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> bool {
        with_player_view(world, player, |view| Self::enabled(world, view)).unwrap_or(false)
    }
}

/// A query copies its result from a borrowed simulation world. A result
/// cannot borrow the world across subsequent operations or callbacks.
pub(crate) trait PlayerQuery: Sized {
    type Output;
    fn read(self, w: &crate::World, player: Option<PlayerHandle>) -> Self::Output;
    fn query_in(self, w: &crate::World, player: impl Into<super::super::player_units::Roster>) -> Self::Output {
        let source = player.into();
        self.read(w, source.resolve_key(w))
    }
}

/// Resolve the published player, including a staged player during load,
/// together with the class and its corresponding upgrade.
pub fn current_upgrade_name(world: &crate::World, key: super::super::rec::ClassRef) -> Option<Vec<u8>> {
    let handle = super::super::player_units::Roster::Current.resolve_key(world);
    let player = world.player_by_handle(handle)?;
    let class = key.resolve(world)?;
    let upgrade = *player.objects.upgrades.get(class.fields.unit_type.index())?;
    Some(world.upgrade(upgrade)?.name().bytes_vec())
}

/// Like PlayerQuery, an edit returns owned data. This lets the next phase
/// invoke the game or resume a roster walk without retaining a world guard.
pub(crate) trait PlayerMutation: Sized {
    type Output;
    fn apply_in(self, world: &mut crate::World) -> Self::Output;
}

#[cfg_attr(test, derive(Debug, PartialEq))]
pub(in crate::units) enum UnitGrant {
    Begin,
    Enabled { tech: TechnologyId, restore: bool },
    Restore(TechnologyId),
    Done,
}

pub(in crate::units) enum GrantAction {
    Enable(TechnologyId),
    Research(TechnologyId),
    Disable(TechnologyId),
}

impl UnitGrant {
    /// Preserve the original technology and its availability. The unit and
    /// tree themselves may be replaced by either external operation.
    pub(in crate::units) fn next(
        &mut self,
        source: super::super::unit_queries::Target<'_>,
        player: PlayerHandle,
    ) -> Option<(BoundTree, GrantAction)> {
        let world = source.world;
        let id = world.player_by_handle(player)?.objects.technologies?;
        let tree = BoundTree::resolve(world, id)?;
        let action = match *self {
            Self::Begin => {
                let class = source.unit().and_then(|u| world.class(u.unit.unit_class?));
                let tech = class.map_or(Some(TechnologyId::of_epoch(0)), |class| {
                    world.technology_of(world.player_by_handle(player), class)
                });
                // A class that no technology makes has nothing to grant.
                let Some(tech) = tech else {
                    *self = Self::Done;
                    return None;
                };
                let restore =
                    world.tech().tree_get(id, tech).is_some_and(|node| !world.tech().fields(node).is_available);
                *self = Self::Enabled { tech, restore };
                GrantAction::Enable(tech)
            }
            Self::Enabled { tech, restore } => {
                let built = source.view().and_then(|u| u.complex_unit_in(world)).is_some_and(|u| u.is_built());
                if built && super::super::player_views::Players.read(world, Some(player)) != 0 {
                    *self = if restore { Self::Restore(tech) } else { Self::Done };
                    GrantAction::Research(tech)
                } else if restore {
                    *self = Self::Done;
                    GrantAction::Disable(tech)
                } else {
                    return None;
                }
            }
            Self::Restore(tech) => {
                *self = Self::Done;
                GrantAction::Disable(tech)
            }
            Self::Done => return None,
        };
        Some((tree, action))
    }
}

pub(in crate::units) struct CompletedWonder(pub Option<UnitHandle>);

impl PlayerQuery for CompletedWonder {
    /// The player to give the wonder to.
    type Output = Option<PlayerHandle>;
    fn read(self, w: &crate::World, p: Option<PlayerHandle>) -> Self::Output {
        use super::super::player_units::Roster;
        let tech = super::super::player_views::unit_info(w, self.0).technology?;
        let node = PlayerNode(tech).read(w, p).and_then(|id| NodeInfo(id).read(w, p));
        if node.is_some_and(|n| n.kind == Some(EETechKind::kTechKindWonder)) {
            Roster::OwnerOf(self.0).resolve_key(w)
        } else {
            None
        }
    }
}

pub(super) struct PlayerNode(pub(super) TechnologyId);

impl PlayerQuery for PlayerNode {
    type Output = Option<TechNodeId>;
    fn read(self, w: &crate::World, p: Option<PlayerHandle>) -> Self::Output {
        w.tech().tree_get(w.player_by_handle(p)?.objects.technologies?, self.0)
    }
}

/// Repair uses the damaged unit's technology but the other unit's
/// class price. Return both class codes for the trace with the decision.
pub(in crate::units) struct RepairCost {
    pub unit: Option<UnitHandle>,
    pub other: UnitHandle,
    pub amount: u32,
}

impl PlayerQuery for RepairCost {
    type Output = (Option<ClassId>, Option<ClassId>, bool);
    fn read(self, w: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let damaged = super::super::rec::unit_in(w, self.unit);
        let maximum = damaged.and_then(|u| w.upgrade(u.unit.stats)).map_or(0, |s| s.fields.max_hit_points as u32);
        let class = damaged.and_then(|u| w.class(u.unit.unit_class?));
        // A site that is gone is priced as the first epoch, not refused.
        let tech = class.map_or(Some(TechnologyId::of_epoch(0)), |c| c.fields.technology);
        let unit_type = class.map(|c| c.fields.unit_type);
        let other_type = super::super::rec::unit_in(w, self.other)
            .and_then(|u| w.class(u.unit.unit_class?))
            .map(|c| c.fields.unit_type);
        let affordable = tech.and_then(|id| PlayerNode(id).read(w, player)).is_some_and(|node| {
            let scale = self.amount as f32 / maximum as f32;
            let price = Price { node: Some(node), unit_class: other_type };
            Afford::Scaled(scale).test(&mut Account::new(w, player, price), 1)
        });
        (unit_type, other_type, affordable)
    }
}

/// A transferred unit may have a different technology owner from the
/// player whose inventory is being debited.
pub(in crate::units) struct RemovedWonder(pub UnitHandle);

impl PlayerQuery for RemovedWonder {
    type Output = bool;
    fn read(self, w: &crate::World, p: Option<PlayerHandle>) -> bool {
        super::super::player_upgrades::UnitTechnology(self.0)
            .read(w, p)
            .and_then(|(tree, technology)| w.tech().tree_get(tree?, technology?))
            .and_then(|node| w.tech().node_data(node))
            .is_some_and(|data| data.fields.kind() == Some(EETechKind::kTechKindWonder))
    }
}

pub(super) struct NodeInfo(pub(super) TechNodeId);

impl PlayerQuery for NodeInfo {
    type Output = Option<Node>;
    fn read(self, w: &crate::World, _: Option<PlayerHandle>) -> Self::Output {
        let store = w.tech();
        let data = store.node_data(self.0)?;
        let d = &data.fields;
        Some(Node {
            makes_unit: d.makes_unit,
            unit_class: d.unit_class,
            cost_resource: ResourceType::new(d.cost_resource as i32),
            required_statistic: Statistic::from_number(d.required_statistic),
            required_value: d.required_statistic_value as i32,
            kind: d.kind(),
            has_producer: !data.unit_classes().is_empty(),
        })
    }
}

/// Population recounts only change the computer's cap. The production
/// counts remain valid until this check returns.
pub(super) struct Production(pub(super) TechnologyId);

pub(super) struct Candidate {
    pub(super) node: Option<TechNodeId>,
    pub(super) info: Node,
    pub(super) class: Option<Class>,
    pub(super) population: i32,
    teleporters: i32,
    pub(super) hero_limit: i32,
}

impl Candidate {
    pub(super) fn new(
        node: Option<TechNodeId>,
        info: Node,
        class: Option<Class>,
        saved: &EeUnitsPlayerSaved,
        fields: &EeUnitsPlayerFields,
    ) -> Self {
        Self {
            node,
            info,
            class,
            population: saved.population_count,
            teleporters: fields.num_teleporters,
            hero_limit: fields.hero_limit,
        }
    }

    pub(super) fn check(
        self,
        policy: &mut (impl ProductionPolicy + ?Sized),
        price: Option<(Option<ClassId>, i32)>,
        wonder_mode: i32,
        reason: &mut Option<Rejection>,
    ) -> Option<Approved> {
        if let Some(class) = self.class {
            let need = class.population.wrapping_add(self.population);
            let made = self.info.unit_class.unwrap_or_default();
            // Preserve every cap check, including the original one-slot retry.
            if class.weight != 0
                && need > policy.extra(made).wrapping_add(policy.limit())
                && (self.population != policy.limit().wrapping_sub(1)
                    || need > policy.extra(made).wrapping_add(policy.limit()))
            {
                *reason = Some(Rejection::Population);
                return None;
            }
            if class.teleporter && self.teleporters >= 1 {
                *reason = Some(Rejection::MaximumBuilt);
                return None;
            }
            if class.hero
                && !policy.scenario()
                && (1..=3).contains(&wonder_mode)
                && policy.heroes(wonder_mode != 1, wonder_mode != 2) >= self.hero_limit
            {
                *reason = Some(Rejection::HeroLimit);
                return None;
            }
        }
        if price.is_some_and(|order| !policy.affordable(self.node, order)) {
            *reason = Some(if self.info.makes_unit { Rejection::Construction } else { Rejection::Research });
            return None;
        }
        self.info.has_producer.then_some(Approved { kind: self.info.kind })
    }
}

impl PlayerQuery for Production {
    type Output = Option<Candidate>;
    fn read(self, w: &crate::World, p: Option<PlayerHandle>) -> Self::Output {
        let id = PlayerNode(self.0).read(w, p)?;
        if !NodeAvailable(id).read(w, p) {
            return None;
        }
        let info = NodeInfo(id).read(w, p).unwrap_or_default();
        let class = info
            .unit_class
            .filter(|_| info.makes_unit)
            .and_then(|class| super::super::player_upgrades::ClassAt(class).read(w, p));
        let owner = w.player_by_handle(p).expect("production owner");
        Some(Candidate::new(Some(id), info, class, &owner.saved, &owner.fields))
    }
}

pub(super) trait ProductionPolicy {
    fn extra(&mut self, _: ClassId) -> i32 {
        1
    }
    fn limit(&mut self) -> i32;
    fn scenario(&self) -> bool;
    fn heroes(&mut self, living: bool, orders: bool) -> i32;
    fn affordable(&mut self, node: Option<TechNodeId>, order: (Option<ClassId>, i32)) -> bool;
}

#[cfg(not(test))]
impl ProductionPolicy for PlayerEdit<'_> {
    fn limit(&mut self) -> i32 {
        crate::cp::player_game::production_limit(self.world, self.player)
    }
    fn scenario(&self) -> bool {
        Scenario.read(self.world, Some(self.player))
    }
    fn heroes(&mut self, living: bool, orders: bool) -> i32 {
        super::super::player_econ::game::Heroes(super::super::player_units::HeroTotal { living, orders })
            .read(self.world, Some(self.player))
    }
    fn affordable(&mut self, node: Option<TechNodeId>, (unit_type, count): (Option<ClassId>, i32)) -> bool {
        let query = crate::cp::player_game::AffordQuery { node, unit_type, count };
        super::super::player_econ::game::Purchase { query, base: false }.read(self.world, Some(self.player))
    }
}

#[cfg(test)]
impl<H: PlayerHost + ?Sized> ProductionPolicy for H {
    fn extra(&mut self, class: ClassId) -> i32 {
        self.extra_population(class)
    }
    fn limit(&mut self) -> i32 {
        self.population_limit()
    }
    fn scenario(&self) -> bool {
        self.is_scenario_game()
    }
    fn heroes(&mut self, living: bool, orders: bool) -> i32 {
        self.hero_count(living, orders)
    }
    fn affordable(&mut self, node: Option<TechNodeId>, (unit_type, count): (Option<ClassId>, i32)) -> bool {
        self.can_afford(node, unit_type.unwrap_or_default(), count)
    }
}

pub(super) struct NodeAvailable(pub(super) TechNodeId);

impl PlayerQuery for NodeAvailable {
    type Output = bool;
    fn read(self, w: &crate::World, _: Option<PlayerHandle>) -> bool {
        w.tech_available(self.0)
    }
}

pub(in crate::units) struct CitizenContains(pub(in crate::units) ClassId);

impl PlayerQuery for CitizenContains {
    type Output = bool;
    fn read(self, w: &crate::World, p: Option<PlayerHandle>) -> bool {
        let node = PlayerNode(known::tech::CITIZEN).read(w, p);
        // Standalone resource owners can have no technology tree. There
        // are then no citizen producers whose capitol permissions change.
        if super::super::rec::standalone_orders(w) {
            return node.and_then(|id| w.tech().node_data(id)).is_some_and(|data| data.contains_class(self.0));
        }
        w.tech().node_data(node.expect("the citizen")).expect("the citizen's data").contains_class(self.0)
    }
}

impl EeUnitsPlayerRefs<'_> {
    /// The player as the world's rosters and callbacks name it.
    pub(crate) fn handle(&self) -> PlayerHandle {
        self.player
    }
    pub(crate) fn resolve(&self, other: Option<PlayerHandle>) -> PlayerHandle {
        other.unwrap_or(self.player)
    }
    #[cfg(test)]
    pub(crate) fn read<Q: PlayerQuery>(&self, q: Q) -> Q::Output {
        self.owner.inspect(|world| q.read(world, Some(self.handle())))
    }
}

impl PlayerHost for EeUnitsPlayerRefs<'_> {
    #[cfg(not(test))]
    fn changes(&mut self) -> &mut dyn super::super::player_units::UnitChanges {
        self
    }

    fn live(&self) -> &EeUnitsPlayerRefs<'_> {
        self
    }

    #[cfg(test)]
    fn counts_death(&mut self, unit: UnitHandle) -> bool {
        self.owner.inspect(|world| super::super::player_units::counts_death(world, unit))
    }

    #[cfg(test)]
    fn unit_info(&mut self, unit: UnitHandle) -> super::super::player_units::EeUnitsPlayerUnit {
        self.owner.inspect(|world| super::super::player_views::unit_info(world, unit))
    }

    #[cfg(test)]
    fn next_unit_info(
        &mut self,
        previous: Option<UnitHandle>,
    ) -> Option<(UnitHandle, super::super::player_units::EeUnitsPlayerUnit)> {
        self.owner.inspect(|world| {
            let next = super::super::player_units::next_unit_in(world, self.handle(), previous)?;
            super::super::player_units::unit_record(world, next)
        })
    }
}
