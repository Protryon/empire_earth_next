//! The player's units: who is counted, and what a change brings about.

use super::*;

/// Each step starts after a callback, so it must read the current unit.
/// Steps that need no callback run through to the next decision in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Removal {
    Population { swapped: bool },
    Vital,
    Town,
    Herd,
    Counts,
    AreaEffects,
    Wall,
    Forest,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum RosterCall {
    Admit {
        complex: Option<UnitHandle>,
        foundation: bool,
    },
    Wonder(UnitHandle),
    Camouflage,
    Town(UnitHandle),
    Herd(UnitHandle),
    Account {
        site: Option<UnitHandle>,
    },
    #[cfg(test)]
    Recompute,
    Wall,
    Forest,
}

pub(super) struct RemovalFacts {
    pub(super) unit: EeUnitsPlayerUnit,
    pub(super) wonder: bool,
    pub(super) hero: bool,
    pub(super) clearing: bool,
    pub(super) update_forest: bool,
}

impl Removal {
    #[cfg(test)]
    pub(super) fn advance(
        self,
        world: &mut crate::World,
        player: PlayerHandle,
        unit: UnitHandle,
    ) -> Option<RosterCall> {
        let u = super::super::player_views::unit_info(world, unit);
        self.prepare(world, Some(player), unit, u)
    }

    fn prepare(
        self,
        world: &mut crate::World,
        player: Option<PlayerHandle>,
        unit: UnitHandle,
        u: EeUnitsPlayerUnit,
    ) -> Option<RosterCall> {
        use super::super::player::PlayerQuery;
        if matches!(self, Self::Population { swapped: false }) {
            world.shared.log.unit_lost(world, player, unit);
        }
        let state = crate::world::WorldView::from_world(world);
        let info = RemovalFacts {
            unit: u,
            wonder: matches!(self, Self::Population { .. })
                && u.complex.is_some()
                && super::super::player::RemovedWonder(unit).read(world, player),
            hero: self == Self::Counts
                && u.complex.is_some()
                && super::super::player_views::unit_info(world, u.complex).ai_kind == AiKind::HERO,
            clearing: state.as_ref().is_some_and(|v| v.clearing()),
            update_forest: state.map_or_else(
                || {
                    u.tree
                        && super::super::rec::standalone_orders(world)
                        && super::super::rec::order_terrain(world).is_some()
                },
                |v| v.game_screen_active(),
            ),
        };
        let step = if self == Self::AreaEffects {
            if u.unit_type == known::unit::B_HOUSE {
                super::super::uu_body::mark_generated(world, player);
            }
            Self::Wall
        } else {
            self
        };
        let pl = world.player_by_handle_mut(player)?;
        let call = step.decide(info, &mut pl.saved, &mut pl.fields);
        #[cfg(not(test))]
        if call == Some(RosterCall::Forest) {
            // The wall callback can replace the tree. Clear its stock before
            // checking for another source of wood on the same tile.
            if let Some(tree) = super::super::rec::unit_mut_in(world, unit) {
                tree.unit.resource_amount = 0;
            }
            crate::astar::cm_passes::remove_player_forest_tile(world, Some(unit));
            return None;
        }
        call
    }

    pub(super) fn decide(
        mut self,
        facts: RemovalFacts,
        saved: &mut EeUnitsPlayerSaved,
        fields: &mut EeUnitsPlayerFields,
    ) -> Option<RosterCall> {
        let u = facts.unit;
        loop {
            self = match self {
                Self::Population { .. } => {
                    saved.population_count = saved.population_count.wrapping_sub(u.population);
                    if u.land_building && u.complex.is_some() && !u.built {
                        // Unfinished buildings have no wonder or vital count.
                        Self::Town
                    } else {
                        if u.vital && (u.complex.is_none() || u.first_part) {
                            saved.end_of_game_count = saved.end_of_game_count.wrapping_sub(1);
                        }
                        if let Some(complex) = u.complex.filter(|_| facts.wonder) {
                            return Some(RosterCall::Wonder(complex));
                        }
                        Self::Vital
                    }
                }
                Self::Vital => {
                    if u.land_building && u.vital {
                        saved.num_vital_buildings = saved.num_vital_buildings.wrapping_sub(1);
                        if saved.num_vital_buildings == 0 {
                            return Some(RosterCall::Camouflage);
                        }
                    }
                    Self::Town
                }
                Self::Town => {
                    if let Some(complex) = u.complex.filter(|_| !facts.clearing) {
                        return Some(RosterCall::Town(complex));
                    }
                    Self::Herd
                }
                Self::Herd => {
                    if let Some(complex) = u.complex {
                        return Some(RosterCall::Herd(complex));
                    }
                    Self::Counts
                }
                Self::Counts => {
                    // Complex units always cross the herd boundary before this step.
                    if facts.hero && fields.num_heroes > 0 {
                        fields.num_heroes -= 1;
                    }
                    if u.unit_type == known::unit::B_TELEPORTER {
                        fields.num_teleporters = fields.num_teleporters.wrapping_sub(1);
                    }
                    let site = u.complex.filter(|_| u.wall && u.on_tile && !u.built);
                    return Some(RosterCall::Account { site });
                }
                Self::AreaEffects => {
                    #[cfg(test)]
                    if u.unit_type == known::unit::B_HOUSE {
                        return Some(RosterCall::Recompute);
                    }
                    Self::Wall
                }
                Self::Wall => {
                    return (!facts.clearing
                        && (u.blocks_tile || u.category == Some(EEUnitCategory::kUnitCategoryGate)))
                    .then_some(RosterCall::Wall)
                }
                Self::Forest => return (u.tree && facts.update_forest).then_some(RosterCall::Forest),
            };
        }
    }
}

#[derive(Debug, Default, PartialEq)]
struct HeroCounts {
    living: i32,
    in_production: i32,
    teleporters: i32,
}

impl HeroCounts {
    pub(super) fn add(&mut self, unit_type: ClassId, ai_kind: AiKind, orders: impl Iterator<Item = bool>) {
        self.living = self.living.wrapping_add(i32::from(ai_kind == AiKind::HERO));
        self.teleporters = self.teleporters.wrapping_add(i32::from(unit_type == known::unit::B_TELEPORTER));
        for hero in orders {
            self.in_production = self.in_production.wrapping_add(i32::from(hero));
        }
    }
}

pub(in crate::units) struct HeroTotal {
    pub(in crate::units) living: bool,
    pub(in crate::units) orders: bool,
}

impl HeroTotal {
    pub(super) fn count(self, f: &EeUnitsPlayerFields) -> i32 {
        let mut count = if self.living { f.num_heroes } else { 0 };
        if self.orders {
            count = count.wrapping_add(f.num_heroes_in_production);
        }
        count
    }
}

impl super::super::player::PlayerQuery for HeroTotal {
    type Output = i32;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> i32 {
        self.count(&world.player_by_handle(player).expect("hero owner").fields)
    }
}

pub(in crate::units) struct RecountHeroes(pub(in crate::units) PlayerHandle);

impl PlayerMutation for RecountHeroes {
    type Output = ();
    fn apply_in(self, w: &mut crate::World) {
        let counts = HeroCounts::scan(w, self.0);
        counts.save(&mut w.player_by_handle_mut(self.0).expect("roster player").fields);
    }
}

impl HeroCounts {
    pub(super) fn save(self, f: &mut EeUnitsPlayerFields) {
        f.num_heroes = self.living;
        f.num_heroes_in_production = self.in_production;
        f.num_teleporters = self.teleporters;
    }

    pub(super) fn scan(w: &crate::World, player: PlayerHandle) -> Self {
        use super::super::player::PlayerQuery;
        let mut counts = HeroCounts::default();
        let Some(owner) = w.player_by_handle(player) else {
            return counts;
        };
        let tree = owner.objects.technologies;
        let store = w.tech();
        let makes_hero = |tech: TechnologyId| {
            let Some(node) = tree.and_then(|id| store.tree_get(id, tech)).and_then(|id| store.node_data(id)) else {
                return false;
            };
            node.fields
                .unit_class
                .filter(|&class| class != ClassId::new(0))
                .and_then(|class| super::super::player_upgrades::ClassAt(class).read(w, Some(player)))
                .is_some_and(|c| c.hero)
        };
        for source in crate::world::PlayerView::from_player(owner).units_in(w) {
            let Some(unit) = source.complex_unit_in(w) else {
                continue;
            };
            if unit.hit_points() <= 0 {
                continue;
            }
            let fields = unit.complex_fields();
            let orders = fields
                .current_research
                .into_iter()
                .chain(fields.build_queue.iter().rev().map(|entry| entry.technology));
            counts.add(
                source.class_in(w).map(|c| c.unit_type()).unwrap_or_default(),
                unit.class_in(w).map_or(AiKind::NONE, |c| c.ai_kind()),
                orders.map(makes_hero),
            );
        }
        counts
    }
}

/// The limit has already been published. Population reads no host data
/// and calls no player methods, so the whole roster can be recounted in
/// slot order without releasing the world between a scan and its writes.
pub(in crate::units) struct RecountRoster<'a>(pub(in crate::units) &'a [PlayerHandle]);

impl PlayerMutation for RecountRoster<'_> {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        for &handle in self.0 {
            let count = Population::scan(world, handle);
            let player = world.player_by_handle_mut(handle).expect("roster player");
            count.save(&mut player.saved);
        }
    }
}

impl Population {
    pub(super) fn scan(w: &crate::World, player: PlayerHandle) -> Self {
        let mut result = Population::default();
        let Some(p) = w.player_by_handle(player) else {
            return result;
        };
        if p.objects.last_unit.is_none() {
            return result;
        }
        let units = w.units();
        let mut link = units.id_of_handle(p.objects.first_unit);
        // As in NextComplexUnit, skip non-complex units and continue from
        // the resolved complex unit, which can differ from the source.
        while let Some(unit) = link.and_then(|id| units.get(id)) {
            let Some(complex) = unit.unit.complex_unit.and_then(|id| units.get(id)) else {
                link = unit.rts.next;
                continue;
            };
            link = complex.rts.next;
            let info = crate::units::player_views::unit_info(w, complex.key());
            let fortress = units
                .get_by_handle(info.container)
                .and_then(|u| w.class(u.unit.unit_class?))
                .is_some_and(|class| class.fields.category == EEUnitCategory::kUnitCategoryFortress);
            result.count(&info, fortress);
        }
        result
    }
}

/// The producer may change the roster. Walk the current chain only until
/// the next draw, then resume from the attempted producer after its callback.
#[derive(Clone, Copy)]
pub(super) struct NextProducer {
    pub previous: Option<UnitHandle>,
    pub producer: ClassId,
}

impl super::super::player::PlayerQuery for NextProducer {
    type Output = Option<UnitHandle>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let mut next = next_unit_in(world, player?, self.previous)?;
        while let Some(unit) = world.units().get_by_handle(next) {
            if unit
                .unit
                .unit_class
                .and_then(|id| world.class(id))
                .is_some_and(|class| class.fields.unit_type == self.producer)
            {
                return Some(next);
            }
            next = world.units().key_of(unit.rts.next?)?;
        }
        None
    }
}

pub(in crate::units) struct ImprovedUnits(pub ClassId);

impl super::super::player::PlayerQuery for ImprovedUnits {
    type Output = Vec<(UnitHandle, EeUnitsPlayerUnit)>;
    fn read(self, w: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let Some(p) = w.player_by_handle(player) else { return Vec::new() };
        crate::world::PlayerView::from_player(p)
            .units_in(w)
            .map(|u| (u.key(), crate::units::player_views::unit_info(w, u.key())))
            .filter(|(_, info)| info.unit_type == self.0)
            .collect()
    }
}

impl EeUnitsPlayerWonders {
    /// How many of the player's wonder types give this power.
    pub fn count(&self, power: WonderPower) -> usize {
        self.powers.iter().filter(|&&p| p == power).count()
    }

    pub(super) fn remove_power(&mut self, power: WonderPower) {
        if let Some(i) = self.powers.iter().position(|&p| p == power) {
            self.powers.remove(i);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CapitolChange {
    Placed,
    Taken,
}

impl CapitolChange {
    pub(super) fn count(self, saved: &mut EeUnitsPlayerSaved) -> bool {
        let count = &mut saved.num_capitols;
        match self {
            Self::Placed => {
                *count = count.wrapping_add(1);
                *count == 1
            }
            Self::Taken => {
                *count = count.wrapping_sub(1);
                *count == 0
            }
        }
    }

    pub(super) fn permissions(self, obsolete: bool, mut allow: impl FnMut(TechnologyId, bool)) {
        match self {
            Self::Placed => {
                if !obsolete {
                    allow(known::tech::B_SETTLEMENT, true);
                }
                allow(known::tech::B_TOWN_CENTER, obsolete);
                allow(known::tech::B_CAPITOL, false);
            }
            Self::Taken => {
                allow(known::tech::B_CAPITOL, true);
                allow(if obsolete { known::tech::B_TOWN_CENTER } else { known::tech::B_SETTLEMENT }, false);
            }
        }
    }

    fn apply_permissions(self, world: &mut crate::World, player: Option<PlayerHandle>) {
        let Some(tree) = world.player_by_handle(player).and_then(|p| p.objects.technologies) else { return };
        let obsolete =
            world.tech().tree_get(tree, known::tech::B_SETTLEMENT).is_some_and(|n| world.tech().is_obsolete(n));
        self.permissions(obsolete, |id, allowed| {
            if let Some(node) = world.tech().tree_get(tree, id) {
                world.tech_mut().fields_mut(node).is_allowed = allowed;
            }
        });
    }

    fn needs_permissions(self, world: &mut crate::World, player: Option<PlayerHandle>, u: EeUnitsPlayerUnit) -> bool {
        use super::super::player::{CitizenContains, PlayerQuery};
        if self == Self::Placed && !u.land_building && u.vital && (u.complex.is_none() || u.first_part) {
            let saved = &mut world.player_by_handle_mut(player).expect("placed unit owner").saved;
            saved.end_of_game_count = saved.end_of_game_count.wrapping_add(1);
        }
        if !CitizenContains(u.unit_type).read(world, player) {
            return false;
        }
        let saved = &mut world.player_by_handle_mut(player).expect("capitol owner").saved;
        self.count(saved) && (self == Self::Taken || !world.shared.shutting_down())
    }
}

/// The last membership edit also accounts for the capitol when no site
/// needs removing. Keep its unit facts live through the area-effect check.
#[derive(Clone, Copy)]
pub(super) enum RosterEdit {
    Kill(bool),
    Place,
    #[cfg(not(test))]
    Register,
    #[cfg(not(test))]
    Clear,
    #[cfg(not(test))]
    Released,
    Remove(Removal),
    Account(CapitolChange),
}

pub(super) enum RosterResult {
    #[cfg(not(test))]
    Pulse {
        player: Option<PlayerHandle>,
        camouflage: bool,
    },
    #[cfg(not(test))]
    Move(super::super::player_rest::game::Displacement),
    #[cfg(not(test))]
    Release(super::super::cu_records::FinalRelease),
    Wonder(wonders::Pause),
    Site(super::super::cu_records::FinalRelease),
    Next(Option<RosterCall>),
}

impl super::super::step::UnitStep<'_> {
    fn roster_info(&self) -> EeUnitsPlayerUnit {
        self.key
            .and_then(|key| crate::world::UnitView::from_world_id(self.world, key))
            .map(|view| super::super::player_views::unit_info_from(self.world, view))
            .unwrap_or_default()
    }
}

pub(super) fn count_placed(f: &mut EeUnitsPlayerFields, u: EeUnitsPlayerUnit) {
    if u.ai_kind == AiKind::HERO {
        f.num_heroes = f.num_heroes.wrapping_add(1);
    }
    if u.unit_type == known::unit::B_TELEPORTER {
        f.num_teleporters = f.num_teleporters.wrapping_add(1);
    }
}

/// Foundation placement defers town membership until completion. Both
/// callbacks must admit the same running roster so that completing the
/// building updates the town hull and its patrol points in standalone play.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum PlacementWork {
    Skip,
    WallsOnly,
    Roster,
}

pub(super) fn placement_work(world: &crate::World, player: Option<PlayerHandle>) -> PlacementWork {
    use super::super::player::PlayerQuery;
    let state = super::super::player::CurrentPlay.read(world, player);
    if state.loading {
        PlacementWork::Skip
    } else if state.game_screen
        || (super::super::rec::standalone_orders(world)
            && world.player_by_handle(player).is_some_and(|p| p.lists.is_some()))
    {
        PlacementWork::Roster
    } else if crate::astar::cm_unit::installed_sectors(world) {
        PlacementWork::WallsOnly
    } else {
        PlacementWork::Skip
    }
}

pub(super) fn note_placement(
    step: super::super::step::UnitStep<'_>,
    player: Option<PlayerHandle>,
) -> Option<(Option<UnitHandle>, bool)> {
    match placement_work(step.world, player) {
        PlacementWork::Skip => return None,
        PlacementWork::WallsOnly => return Some((None, false)),
        PlacementWork::Roster => {}
    }
    let u = step.roster_info();
    let foundation = step
        .key
        .and_then(|key| step.world.units().get(key))
        .and_then(|row| step.world.units().get(row.unit.complex_unit?))
        .is_some_and(|part| part.complex.is_foundation);
    if u.complex.is_some() && (u.ai_kind == AiKind::HERO || u.unit_type == known::unit::B_TELEPORTER) {
        count_placed(&mut step.world.player_by_handle_mut(player).expect("placement owner").fields, u);
    }
    Some((u.complex, foundation))
}

/// Placement skips a foundation. Completion updates gates immediately.
/// Decide before opening a CNTQ record, on the same view as the footprint.
pub(crate) enum WallUpdate {
    Placed,
    Completed,
    Explicit(bool),
}

impl WallUpdate {
    pub(crate) fn timing(self, world: &crate::World, unit: UnitHandle) -> Option<bool> {
        if let Self::Explicit(now) = self {
            return Some(now);
        }
        let view = crate::world::UnitView::from_world_handle(world, unit)?;
        if matches!(self, Self::Placed)
            && view.complex_unit_in(world).is_some_and(|part| part.complex_fields().is_foundation)
        {
            return None;
        }
        let class = view.class_in(world)?;
        let gate = class.category() == EEUnitCategory::kUnitCategoryGate;
        (class.blocks_tile() || gate).then_some(matches!(self, Self::Completed) && gate)
    }
}

pub(super) fn completed_vital(saved: &mut EeUnitsPlayerSaved, u: EeUnitsPlayerUnit) -> bool {
    if !u.land_building || !u.vital {
        return false;
    }
    if u.first_part {
        saved.end_of_game_count = saved.end_of_game_count.wrapping_add(1);
    }
    saved.num_vital_buildings = saved.num_vital_buildings.wrapping_add(1);
    saved.num_vital_buildings == 1
}

/// Complete wonder callbacks before counting a vital building. The last
/// callback may have changed its owner or class.
pub(super) fn register_completion(
    step: &mut super::super::step::UnitStep<'_>,
    player: Option<PlayerHandle>,
    pending: Option<wonders::Pending>,
) -> std::ops::ControlFlow<(ClassId, bool), wonders::Pause> {
    use super::super::player::PlayerQuery;
    use std::ops::ControlFlow::{Break, Continue};
    let power = pending.or_else(|| {
        let recipient = super::super::player::CompletedWonder(step.handle).read(step.world, player)?;
        Some(wonders::Pending::added(recipient, step.handle?, false))
    });
    if let Some(call) = power.and_then(|power| power.advance(step.world)) {
        return Continue(call);
    }
    let u = step.roster_info();
    let first = u.land_building
        && u.vital
        && completed_vital(&mut step.world.player_by_handle_mut(player).expect("completion owner").saved, u);
    Break((u.unit_type, first))
}

/// Registration, clearance and demolition may each suspend for a callback.
/// No unit or player reference survives the callback.
struct RosterWalk {
    edit: RosterEdit,
    pending: Option<wonders::Pending>,
    #[cfg(not(test))]
    clearance: super::super::player_rest::game::BuildingClearance,
}

impl RosterWalk {
    pub(super) fn advance(&mut self, world: &mut crate::World, roster: Roster, unit: UnitHandle) -> RosterResult {
        use RosterEdit::*;
        let player = roster.resolve_key(world);
        if let Kill(force) = self.edit {
            queue_kill_in(world, player, unit, force);
            return RosterResult::Next(None);
        }
        let step = super::super::step::UnitStep::for_tick(world, unit);
        if matches!(self.edit, Place) {
            return RosterResult::Next(
                note_placement(step, player).map(|(complex, foundation)| RosterCall::Admit { complex, foundation }),
            );
        }
        #[cfg(not(test))]
        if matches!(self.edit, Register | Clear | Released) {
            return self.complete(step, player);
        }
        if let Some(call) = self.pending.take().and_then(|power| power.advance(step.world)) {
            return RosterResult::Wonder(call);
        }
        self.edit.apply(step, player)
    }

    #[cfg(not(test))]
    fn complete(&mut self, mut step: super::super::step::UnitStep<'_>, player: Option<PlayerHandle>) -> RosterResult {
        use std::ops::ControlFlow::{Break, Continue};
        use RosterEdit::*;
        if matches!(self.edit, Register) {
            let (kind, first) = match register_completion(&mut step, player, self.pending.take()) {
                Continue(call) => return RosterResult::Wonder(call),
                Break(result) => result,
            };
            self.edit = Clear;
            if first || matches!(kind, known::unit::B_TOWN_CENTER | known::unit::B_CAPITOL) {
                return RosterResult::Pulse { player, camouflage: first };
            }
        }
        if matches!(self.edit, Clear) {
            if let Some(movement) = self.clearance.advance(&mut step) {
                return RosterResult::Move(movement);
            }
            // A movement callback may have replaced the building.
            let unit = step.roster_info();
            if unit.unit_type == known::unit::B_HOUSE {
                super::super::uu_body::mark_generated(step.world, player);
            }
            if unit.wall {
                if let Some(last) = player
                    .zip(step.handle)
                    .and_then(|(player, unit)| super::super::player_lists::remove_site(step.world, player, unit))
                {
                    self.edit = Released;
                    return RosterResult::Release(last);
                }
            }
        }
        let complex = match placement_work(step.world, player) {
            PlacementWork::Skip => return RosterResult::Next(None),
            PlacementWork::WallsOnly => None,
            PlacementWork::Roster => step.handle,
        };
        RosterResult::Next(Some(RosterCall::Admit { complex, foundation: false }))
    }
}

impl RosterEdit {
    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: impl Into<Roster>,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> Option<RosterCall> {
        let player = player.into();
        let mut walk = RosterWalk {
            edit: self,
            pending: None,
            #[cfg(not(test))]
            clearance: Default::default(),
        };
        loop {
            match owner.update_in(sim_world, |world| walk.advance(world, player, unit)) {
                #[cfg(not(test))]
                RosterResult::Pulse { player, camouflage } => {
                    let mut changes = super::super::player::refs_of(owner, player).expect("completion owner");
                    if camouflage {
                        changes.camouflage(true, sim_world);
                    }
                    changes.pulse(unit, sim_world);
                }
                #[cfg(not(test))]
                RosterResult::Move(movement) => movement.run(owner, sim_world),
                #[cfg(not(test))]
                RosterResult::Release(last) => last.finish(owner, sim_world),
                RosterResult::Next(next) => return next,
                RosterResult::Wonder(call) => {
                    walk.pending = Some(call.resume(owner, sim_world));
                    if matches!(walk.edit, Self::Remove(_)) {
                        walk.edit = Self::Remove(Removal::Vital);
                    }
                }
                RosterResult::Site(release) => {
                    #[cfg(test)]
                    panic!("site release for {:?} needs a game host", release.unit);
                    #[cfg(not(test))]
                    {
                        release.finish(owner, sim_world);
                        walk.edit = Self::Account(CapitolChange::Taken);
                    }
                }
            }
        }
    }

    pub(super) fn apply(self, step: super::super::step::UnitStep<'_>, player: Option<PlayerHandle>) -> RosterResult {
        let info = step.roster_info();
        let world = &mut *step.world;
        let unit = step.handle.expect("a roster edit names its unit");
        let change = match self {
            Self::Remove(removal) => match removal.prepare(world, player, unit, info) {
                Some(RosterCall::Wonder(complex)) => {
                    if let Some(call) =
                        player.and_then(|player| wonders::Pending::removed(player, complex).advance(world))
                    {
                        return RosterResult::Wonder(call);
                    }
                    return Self::Remove(Removal::Vital).apply(step, player);
                }
                Some(RosterCall::Account { site }) => {
                    if let Some(release) = site
                        .zip(player)
                        .and_then(|(unit, player)| super::super::player_lists::remove_site(world, player, unit))
                    {
                        return RosterResult::Site(release);
                    }
                    CapitolChange::Taken
                }
                next => return RosterResult::Next(next),
            },
            Self::Account(change) => change,
            _ => unreachable!("non-accounting roster edit"),
        };
        if change.needs_permissions(world, player, info) {
            crate::world::ui_posts::UiPost::RefreshGroup.queue(world);
            change.apply_permissions(world, player);
        }
        if change == CapitolChange::Taken {
            return RosterResult::Next(Removal::AreaEffects.prepare(world, player, unit, info));
        }
        if counts_death(world, unit) {
            let series = super::super::player_rest::death_series(world, unit);
            if series != 0 {
                super::super::player_stats::series(player, series).raise_in(world, 1);
            }
        }
        RosterResult::Next(None)
    }
}
