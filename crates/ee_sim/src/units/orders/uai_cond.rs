//! Unit AI conditions for target searches, owner state, obstacle waits, build queues and launches.
//! Read candidate data after the target search and resolve the observer again after the goal callback.
//!
//! Determinism: the obstacle wait's `UMFloatToLong` is `lrintf` over the original's `float` products; the random
//! draw is the host's one `GetRandom(0.75f, 1.25f)`.

use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::cls_condition::{Member, Owner};
use ee_base::math::um::{floor, lrintf};

impl super::step::UnitStep<'_> {
    /// NoticeForeignUnit is one ownership check followed by the observer's combat-state change.
    /// Re-resolve both unit owners after the search and leave existing combat states alone.
    pub(super) fn notice_foreign(&mut self, target: UnitHandle) {
        let player_for = |handle: Option<UnitHandle>| {
            super::rec::player_key_in(self.world, super::rec::unit_in(self.world, handle).and_then(|u| u.rts.player))
        };
        let observer = player_for(self.handle);
        let other = player_for(Some(target));
        if self.world.player_by_handle(other).is_some_and(|p| p.raw_id() != 0) {
            super::player::with_player_mut_in(self.world, super::player::PlayerLookup::SlotOf(observer), |player| {
                if player.saved.combat_state == 0 {
                    player.saved.combat_state = 1;
                }
            });
        }
    }
}

impl super::step::UnitStep<'_> {
    pub(super) fn finish_search(mut self, attacked: Option<UnitHandle>) {
        if let Some(target) = attacked {
            self.notice_foreign(target);
        }
        self.change(super::cu_records::Change::RestartSearch);
    }
}

const UNIT_AI_WAIT_SCALE: i32 = 4000;

/// `kUnitAINoHeading`
const NO_HEADING: f32 = -10000.0;
/// `kUnitAIShortWaitFactor`, `kUnitAILongWaitFactor`
const SHORT_WAIT: f32 = 0.5;
const LONG_WAIT: f32 = 1.5;

/// Current motion sampled after the wait draw, before any collision count reset.
#[derive(Default, Clone, Copy)]
pub struct Motion {
    pub melee: bool,
    pub category: Option<EEUnitCategory>,
    pub velocity: f32,
    pub collisions: f32,
}

/// The player flags and response range belong to the same owner. A computer
/// handle without a loaded brain has range zero, not the default AI range.
#[derive(Default, Clone, Copy)]
pub struct OwnerState {
    pub flags: Owner,
    pub range: f32,
}

impl OwnerState {
    pub(super) fn read(world: &crate::World, source: Option<&crate::world::Unit>) -> Self {
        let Some(id) = source.and_then(|u| u.rts.player) else {
            return Self::default();
        };
        let Some(player) = world.player_by_handle(world.player_key(id)) else { return Self::default() };
        let flags =
            Owner { computer: player.objects.computer_player.is_some(), human: player.objects.human_player.is_some() };
        Self { flags, range: player.computer().map_or(0., |c| c.fields.max_attack_response_range) }
    }
    pub(super) fn response(self, default: impl FnOnce() -> f32) -> f32 {
        if self.flags.computer {
            self.range
        } else {
            default()
        }
    }
}

/// This decision precedes the target search, which may change the unit or its
/// class. The search timer is reset separately, after the callbacks.
#[derive(Debug, PartialEq)]
pub struct NearbySearch {
    kind: Option<EEUnitGoalKind>,
    contact: Option<[f32; 3]>,
}

impl NearbySearch {
    fn contact_tile(&self) -> Option<[i32; 2]> {
        self.contact.map(|[x, y, _]| [floor(x), floor(y)])
    }

    #[cfg(not(test))]
    pub(super) fn prepare(
        self,
        step: super::step::UnitStep<'_>,
    ) -> (Option<EEUnitGoalKind>, Option<super::uu_search::game::PreparedSearch>) {
        use super::uu_body::game::Search;
        let search = self.contact_tile().map_or(Search::Nearby, |tile| Search::Near(tile, 1.));
        (self.kind, search.prepare(step))
    }
}

trait SearchInput {
    fn kind(&mut self) -> Option<EEUnitGoalKind>;
    fn forced_move(&mut self) -> bool;
    fn timer(&mut self) -> i32;
    fn heading(&mut self) -> f32;
    fn returns_to_contact(&mut self) -> bool;
    fn suppress_contact(&mut self) -> bool;
    fn location(&mut self) -> [f32; 3];

    fn plan(&mut self) -> Option<NearbySearch> {
        let kind = self.kind();
        let attack_move = kind == Some(EEUnitGoalKind::kGoalLocation) && !self.forced_move();
        if self.timer() > 0 && !attack_move {
            return None;
        }
        let contact = (self.heading() != NO_HEADING && self.returns_to_contact() && !self.suppress_contact())
            .then(|| self.location());
        Some(NearbySearch { kind, contact })
    }
}

struct LiveSearch<'a> {
    world: &'a crate::World,
    unit: Option<&'a crate::world::Unit>,
    goal: Option<&'a crate::world::goal::Goal>,
}

impl SearchInput for LiveSearch<'_> {
    fn kind(&mut self) -> Option<EEUnitGoalKind> {
        self.goal.map(|g| g.kind)
    }
    fn forced_move(&mut self) -> bool {
        matches!(self.goal.map(|g| &g.state), Some(crate::world::goal::GoalKind::Location(l)) if l.forced_move)
    }
    fn timer(&mut self) -> i32 {
        self.unit.map_or(0, |u| u.complex.target_search_timer)
    }
    fn heading(&mut self) -> f32 {
        self.unit.map_or(0., |u| u.complex.initial_contact_heading)
    }
    fn returns_to_contact(&mut self) -> bool {
        crate::world::unit_fields::behavior_fields(self.world, self.unit.and_then(|u| u.complex.behavior))
            .is_some_and(|b| b.returns_to_initial_contact_location)
    }
    fn suppress_contact(&mut self) -> bool {
        self.goal.is_some_and(|g| g.b1c)
    }
    fn location(&mut self) -> [f32; 3] {
        let p = self.unit.map(|u| u.complex.initial_contact_location).unwrap_or_default();
        [p.x, p.y, p.z]
    }
}

impl super::cls_condition::NearbyRequest {
    /// Resolve behavior, queue and search state for one arena generation.
    /// Spotted enemies skip the targeting check even when no behavior exists.
    pub(super) fn plan(self, world: &crate::World, unit: Option<&crate::world::Unit>) -> Option<NearbySearch> {
        if self.check_targeting && !super::cls_condition::OrderRule::Target.read(world, unit) {
            return None;
        }
        LiveSearch { world, unit, goal: world.goals().get(self.goal) }.plan()
    }
}

/// Re-read both actors after the search, before conversion can call back.
pub enum TargetDecision {
    Ignore,
    Attack(GoalId),
    Convert(UnitHandle),
}

trait TargetInput {
    /// Current goal kind and forced flag after the target search.
    fn current_goal(&mut self, unit: UnitHandle) -> Option<(EEUnitGoalKind, bool)>;
    fn is_land_building(&mut self, target: UnitHandle) -> bool;
    fn attack_of(&mut self, target: UnitHandle) -> f32;
    fn category(&mut self, unit: UnitHandle) -> Option<EEUnitCategory>;
    fn as_complex(&mut self, target: UnitHandle) -> Option<UnitHandle>;

    fn allocate_attack(&mut self, unit: UnitHandle, target: UnitHandle) -> GoalId;
    fn decide(&mut self, unit: UnitHandle, target: UnitHandle) -> TargetDecision {
        if self.current_goal(unit) == Some((EEUnitGoalKind::kGoalAttackUnit, false))
            && self.is_land_building(target)
            && self.attack_of(target) == 0.0
        {
            return TargetDecision::Ignore;
        }
        if self.category(unit) == Some(EEUnitCategory::kUnitCategoryBuildingPriest) {
            if let Some(other) = self.as_complex(target) {
                return TargetDecision::Convert(other);
            }
        }
        TargetDecision::Attack(self.allocate_attack(unit, target))
    }
}

impl TargetInput for crate::World {
    fn allocate_attack(&mut self, unit: UnitHandle, target: UnitHandle) -> GoalId {
        super::goal_obj::GoalSeed::Attack { attacker: Some(unit), target: Some(target), convert: false }
            .insert_in(self, false)
            .expect("attack goals accept a missing target")
    }
    fn current_goal(&mut self, unit: UnitHandle) -> Option<(EEUnitGoalKind, bool)> {
        let id = crate::units::rec::unit_in(self, unit)?.complex.goal_state?;
        let goal = self.goals().get(id)?;
        Some((goal.kind, goal.b1c))
    }
    fn is_land_building(&mut self, target: UnitHandle) -> bool {
        crate::units::rec::unit_and_class_in(self, target)
            .and_then(|(_, c)| c)
            .is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.category))
    }
    fn attack_of(&mut self, target: UnitHandle) -> f32 {
        use crate::units::cu_records::RecordQuery;
        crate::units::cu_records::FloatField::Attack.resolve(self, Some(target))
    }
    fn category(&mut self, unit: UnitHandle) -> Option<EEUnitCategory> {
        crate::units::rec::unit_and_class_in(self, unit).and_then(|(_, c)| c).map(|c| c.fields.category)
    }
    fn as_complex(&mut self, target: UnitHandle) -> Option<UnitHandle> {
        super::rec::unit_in(self, target).is_some_and(|u| u.rts.object_kind.is_complex()).then_some(target)
    }
}

pub(super) struct NearbyTarget {
    pub unit: UnitHandle,
    pub target: UnitHandle,
}
impl super::goal_obj::GoalMutation for NearbyTarget {
    type Pending = TargetDecision;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let decision = world.decide(self.unit, self.target);
        // An ignored target cannot run a goal callback. Finish the timer now.
        if matches!(decision, TargetDecision::Ignore) {
            SearchComplete { unit: self.unit, attacked: None }.prepare_in(world);
        }
        decision
    }
}

/// After goal installation, re-read both owners before restarting the timer.
pub(super) struct SearchComplete {
    pub unit: UnitHandle,
    pub attacked: Option<UnitHandle>,
}

impl super::goal_obj::GoalMutation for SearchComplete {
    type Pending = ();
    fn prepare_in(self, world: &mut crate::World) {
        super::step::UnitStep::for_tick(world, self.unit).finish_search(self.attacked);
    }
}

/// Simulation queries and commands used by unit AI conditions, in decision order.
pub trait UaiHost {
    /// Conversion result and shield status, if checked, for this target only.
    fn conversion(
        &mut self,
        priest: UnitHandle,
        target: UnitHandle,
        sim_world: &mut crate::World,
    ) -> (bool, Option<bool>);
    fn target_decision(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World)
        -> TargetDecision;
    fn new_attack(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) -> GoalId;
    fn set_goal(&mut self, unit: UnitHandle, goal: GoalId, keep: bool, sim_world: &mut crate::World);
    fn finish_search(&mut self, unit: UnitHandle, attacked: Option<UnitHandle>, sim_world: &mut crate::World);
    fn find_drop(&mut self, unit: UnitHandle, point: &mut [f32; 3], sim_world: &mut crate::World)
        -> Option<UnitHandle>;
    fn pop_build_target(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> Option<UnitHandle>;
    fn new_build_repair(&mut self, unit: UnitHandle, site: UnitHandle, sim_world: &mut crate::World) -> GoalId;
    fn start_action(&mut self, unit: UnitHandle, action: EEUnitActionID, sim_world: &mut crate::World);
    fn select_to_release(
        &mut self,
        unit: UnitHandle,
        class: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
    fn erupt_volcano(&mut self, unit: UnitHandle, class: Option<UnitClassHandle>, sim_world: &mut crate::World)
        -> bool;
    fn has_sunk(&mut self, unit: UnitHandle, class: Option<UnitClassHandle>, sim_world: &crate::World) -> bool;
}

/// `EEUnitClass::AttackNearby(unit, goal)`: when the search timer ran out or the unit attack-moves, a target near
/// the initial contact or seen, an attack goal on it (ahead of a move, patrol or explore goal); the search timer
/// restarted. Returns whether it gave the goal.
pub(super) fn attack_nearby<H: UaiHost + ?Sized>(
    h: &mut H,
    unit: UnitHandle,
    goal: Option<GoalId>,
    search: Option<(Option<EEUnitGoalKind>, Option<UnitHandle>)>,
    sim_world: &mut crate::World,
) -> bool {
    let mut result = false;
    if let Some((kind, target)) = search {
        if let Some(target) = target {
            let attack = match h.target_decision(unit, target, sim_world) {
                TargetDecision::Ignore => return false,
                TargetDecision::Attack(goal) => Some(goal),
                TargetDecision::Convert(other) => {
                    // Conversion may reenter. Allocate only after it succeeds.
                    let (allowed, shielded) = h.conversion(unit, other, sim_world);
                    (allowed && shielded != Some(true)).then(|| h.new_attack(unit, target, sim_world))
                }
            };
            if let Some(new_goal) = attack {
                let keep = goal.is_some()
                    && matches!(
                        kind,
                        Some(
                            EEUnitGoalKind::kGoalLocation | EEUnitGoalKind::kGoalPatrol | EEUnitGoalKind::kGoalExplore
                        )
                    );
                h.set_goal(unit, new_goal, keep, sim_world);
                result = true;
            }
        }
        h.finish_search(unit, target.filter(|_| result), sim_world);
    }
    result
}

/// A blocking unit short-circuits the draw. Keep the original goal identity,
/// but reread its kind and the current motion after the observer returns.
pub(super) fn obstacle(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) -> bool {
    use super::step::UnitStep;
    use crate::world::game_hooks::DrawStep::{Done, Probe, Read};
    let query = super::unit_queries::UnitQueries { unit: Some(unit), class: None };
    owner.draw_phase(
        |world, resumed| {
            let (goal, draw) = match resumed {
                Some(pair) => pair,
                None => {
                    let record = query.resolve(world).unit();
                    if record.is_some_and(|u| u.complex.blocking_unit.is_some()) {
                        return Read(true);
                    }
                    let goal = record.and_then(|u| u.complex.active_goal);
                    match world.try_gameplay_draw() {
                        Ok(draw) => (goal, draw),
                        Err(wait) => return Probe(goal, wait),
                    }
                }
            };
            Done(UnitStep::for_tick(world, unit).finish_obstacle_wait(goal, draw * (1.25 - 0.75) + 0.75))
        },
        sim_world,
    )
}

impl super::step::UnitStep<'_> {
    fn finish_obstacle_wait(self, goal: Option<GoalId>, random: f32) -> bool {
        let Some(key) = self.key else { return false };
        let Some(u) = self.world.units().get(key) else { return false };
        let cls = u.unit.unit_class.and_then(|id| self.world.class(id));
        let motion = Motion {
            melee: cls.is_some_and(|c| c.fields.is_melee),
            category: cls.map(|c| c.fields.category),
            velocity: u.complex.velocity,
            collisions: u.complex.collision_resolution_count,
        };
        let kind = goal.and_then(|g| self.world.goals().get(g)).map(|g| g.kind);
        // A blocked detour has already paid the normal obstacle wait.
        // Retry sooner if it failed to carry the mover off the same tile.
        let retry = kind == Some(EEUnitGoalKind::kGoalLocation)
            && u.complex.collision_state == 1
            && u.rts.tile_or_far() == [u.complex.collision_tile.x, u.complex.collision_tile.y];
        if !motion.wait_expired(kind, if retry { random * SHORT_WAIT } else { random }) {
            return false;
        }
        self.world.units_mut().get_mut(key).unwrap().complex.collision_resolution_count = 0.;
        true
    }
}

impl Motion {
    pub(super) fn wait_expired(self, kind: Option<EEUnitGoalKind>, random: f32) -> bool {
        let scale = UNIT_AI_WAIT_SCALE;
        let mut wait = lrintf(random * scale as f32) as u32;
        if self.melee && self.velocity > 0.0 && kind == Some(EEUnitGoalKind::kGoalAttackUnit) {
            wait = lrintf(wait as f32 * SHORT_WAIT) as u32;
        } else if matches!(
            self.category,
            Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
        ) && self.velocity > 0.0
            && kind == Some(EEUnitGoalKind::kGoalBuildRepair)
        {
            wait = lrintf(wait as f32 * LONG_WAIT) as u32;
        }

        // The original only waits while the counter is <= the threshold.
        self.collisions.partial_cmp(&(wait as f32)).is_none_or(|order| order.is_gt())
    }
}

/// Resolve the queue, exiting passenger and traffic controller from the same
/// airport. Removing a stale plane can release holders and must run afterwards.
#[derive(Debug, PartialEq)]
pub(super) enum Departure {
    Ready(bool),
    Remove { controller: crate::ids::AtcId, plane: UnitHandle },
}

impl super::step::UnitStep<'_> {
    pub(super) fn departure(self, clearance: bool) -> Departure {
        use super::{atc, cu_records::passenger, eu_more::record::UnitEdit, player_units::UnitQuery, rec};
        let world = self.world;
        let unit = self.handle;
        let Some((airport, class)) = rec::unit_and_class_in(world, unit) else {
            return Departure::Ready(!clearance);
        };
        let exiting = airport.complex.exiting_unit_id;
        if !clearance {
            let queued = class
                .and_then(|c| atc::ControllerSlot::from_type(c.fields.air_traffic_type)?.for_unit(world, airport))
                .zip(world.units().id_of_handle(unit))
                .is_some_and(|(id, airport)| world.atcs().get(id).expect("live AtcId").queue_length(airport) != 0);
            return Departure::Ready(!queued || exiting == -1);
        }
        if exiting == -1 {
            return Departure::Ready(false);
        }
        let id = exiting as u32;
        let cargo = passenger(world.units(), airport, i64::from(id)).and_then(|(_, handle)| handle);
        if cargo.is_some() {
            return Departure::Ready(rec::unit_in(world, cargo).is_some_and(|u| u.complex.is_clearance_granted));
        }
        UnitEdit::ExitingUnit(-1).apply_in(world, unit);
        let target = UnitQuery::WorldId(id).resolve(world);
        if let Some(plane) = rec::complex_of(world, target) {
            if let Some((airport, Some(class))) = rec::unit_and_class_in(world, unit) {
                if let Some(controller) = atc::ControllerSlot::from_type(class.fields.air_traffic_type)
                    .and_then(|slot| slot.for_unit(world, airport))
                {
                    return Departure::Remove { controller, plane };
                }
            }
        }
        Departure::Ready(false)
    }
}

#[cfg(not(test))]
impl Departure {
    pub(super) fn finish(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        match self {
            Departure::Ready(ready) => ready,
            Departure::Remove { controller, plane } => {
                let units = sim_world.units();
                if let (Some(airport), Some(plane)) = (units.id_of_handle(unit), units.id_of_handle(plane)) {
                    super::atc::host_remove_plane(owner, controller, airport, plane, sim_world);
                }
                false
            }
        }
    }
}

pub(super) fn drop_location<H: UaiHost + ?Sized>(
    h: &mut H,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) -> (Option<UnitHandle>, [f32; 3]) {
    let mut point = [0.0; 3];
    let target = h.find_drop(unit, &mut point, sim_world);
    (target, point)
}

pub(super) fn start_next_build<H: UaiHost + ?Sized>(h: &mut H, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
    let Some(site) = h.pop_build_target(unit, sim_world) else { return false };
    let goal = h.new_build_repair(unit, site, sim_world);
    h.set_goal(unit, goal, false, sim_world);
    h.start_action(unit, EEUnitActionID::kActionMoveToRepairSite, sim_world);
    true
}

pub(super) fn member<H: UaiHost + ?Sized>(
    h: &mut H,
    unit: UnitHandle,
    class: Option<UnitClassHandle>,
    member: Member,
    sim_world: &mut crate::World,
) -> bool {
    match member {
        Member::SelectRelease => h.select_to_release(unit, class, sim_world),
        Member::EruptVolcano => h.erupt_volcano(unit, class, sim_world),
        Member::HasSunk => h.has_sunk(unit, class, sim_world),
    }
}

#[cfg(test)]
#[path = "uai_cond_tests.rs"]
mod tests;
