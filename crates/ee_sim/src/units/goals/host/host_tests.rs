use super::*;
use crate::unit_ids::EEUnitCategory;
use std::collections::BTreeMap;

/// A host call as the mock saw it (goals by kind)
#[derive(Debug, PartialEq)]
pub(crate) enum Call {
    NewGroup(Option<PlayerHandle>, GroupRef),
    Fill(GroupRef, GroupRef, i32, i32),
    Release(GroupRef),
    Pending(Option<PlayerHandle>, GroupRef),
    KeepMobile(GroupRef),
    ClearGoal(GroupRef),
    GoalNew(u32, u8),
    SetGoal(GroupRef, u8, bool),
    SetAction(GroupRef, EEUnitActionID),
    Plan(GroupRef),
    Random(i32, i32),
    Acknowledge(Option<PlayerHandle>, GroupRef, i32),
    MapHeight(u32, u32),
    KeepGround(GroupRef),
    Send(GroupRef, u32, Option<PlayerHandle>, CommandMarker, i32),
    AcknowledgeUnit(Option<PlayerHandle>, u32),
    TownPoint(u32),
    AddUnitTile(u32, u32, Option<PlayerHandle>),
    Route(u32),
    ObjectType(u32),
    Queued(GroupRef, bool),
    SpreadResource(GroupRef, u32),
    SpreadTile(GroupRef, i64, i64),
    AddBuildTarget(u32, u32),
    OrderRepair(u32, u32),
    AddMember(GroupRef, u32),
    KeepNonCitizens(GroupRef),
    LonePatrol(Option<PlayerHandle>, u32, u32),
    InsertPoint(u32, u32, u32, Option<PlayerHandle>),
    GoalRoute(u32),
    AddPoint(Option<PatrolGroupId>, u32, u32, Option<PlayerHandle>),
    GoalAddPoint(u8, u32, u32, Option<PlayerHandle>),
    SpreadUnit(GroupRef, u32, i64, i64),
    ComplexOf(u32),
    PathPoint(u32, u32, u32),
    ResetPaths(GroupRef),
    KeepCitizens(GroupRef),
    /// player, technology, the points' bits
    WallPlan(Option<PlayerHandle>, i32, [u32; 4]),
    WallBuild(GroupRef, Vec<Option<UnitHandle>>),
    SpreadUnload(GroupRef, i64, i64),
    CanUnload(u32),
    SetTransport(u8, u32),
    CanUnloadThere(u8),
    UnloadWarning(Option<PlayerHandle>, i64, i64),
    /// a location goal's facing and group movement flag
    Location(u32, u8, u8),
    TechClass(i32),
    Capitols,
    CanProduce(i32),
    CanPlace(ClassId, i64, i64),
    MakeBuilding(ClassId, i64, i64),
    FreeFarms(u32),
    SortFarms(Vec<u32>, i64, i64, bool),
    AddFarm(u32, u32),
    OrderBuild(u32, u32),
    StartAction(u32, EEUnitActionID),
    LoadFarm(u32),
    DropSites(u32),
    CanTake(u32, u32),
    DropGathered(u32),
    WorkFarm(u32, u32, bool),
    UnitSetGoal(u32, u8),
    Finish(GroupRef),
    CalamityOf(i32),
    CanCast(u32, i32, i32, u32),
    Contains(Option<ClassId>),
    Power(u32),
    Cost,
    UnitPlayer(u32),
    Split(GroupRef, i32, u32),
    Clone(u8),
    RemoveUnit(GroupRef, u32),
    ClearGoals(u32),
    ObjectHitPoints(u32),
    /// a cast goal's integers
    Ints([i64; 3]),
    /// a goal's arguments: (constructor, unit a, unit b, the point's bits, flag a, object)
    Spec(u32, u32, u32, [u32; 3], u8, usize),
    PlayerSelection(Option<PlayerHandle>),
    SeenBy(u32, Option<PlayerHandle>),
    GhostSeen(u32),
    Attackable(u32, i64),
    Targetable(u32),
    CanAttackClass(u32, u32),
    MaxHitPoints(u32),
    GarrisonCapacity(u32),
    TileNode(u32),
    SharesRally(u32, Option<ClassId>),
    NumQueues(u32),
    ClearQueue(u32, i64),
    ClearAllQueues(u32),
    /// unit, the goal's kind, the queue
    QueueGoal(u32, u8, i64),
    QueueTimer(u32, i64, i64),
    GoalStateClone(u32),
    GarrisonLoad(u32),
    ObjectRecord(u32),
    QueueClear(u32, i64),
    ClearAirTraffic(u32),
    RefreshGoals(u32),
    ClearBuildTargets(u32),
    ActionChanged(u32),
    Halt(u32),
    /// the load orders' calls (goals by address)
    LoadGoal(u32, EEUnitGoalKind),
    AddLoadUnits(usize, Vec<u32>),
    NewLoad(EEUnitGoalKind, u32, Vec<u32>, bool),
    TakeLoadGoal(u32, usize),
    Event(Option<PlayerHandle>, i64, i64, i32),
    AddUnit(GroupRef, u32),
    Filter(u32, Vec<u32>),
    QueueResearch(u32, i32, bool),
    /// the cheat's unit (type, the point's bits, player id) and building (type, corner, player id)
    HackUnit(u16, u32, u32, i64),
    HackBuilding(u16, i64, i64, i64),
}

/// A host over plain values: groups as id lists (new ones at 0x1001, 0x1002, ...), goals as boxed kinds; Fill
/// gives a group `fills[slot]`, KeepMobileUnits keeps the ids in `mobile`, the draws come from `draws` (else the
/// low bound). Every call is logged.
#[derive(Default)]
pub(crate) struct MockHost {
    pub groups: BTreeMap<usize, Vec<u32>>,
    pub live: usize,
    pub calls: Vec<Call>,
    pub fills: BTreeMap<i32, Vec<u32>>,
    pub mobile: Vec<u32>,
    pub draws: Vec<i32>,
    /// the store as the mock's body reads it
    pub units: BTreeMap<u32, EeUnitRecord>,
    /// KeepGroundAttackers keeps these; the map's height; the town's patrol point; the units' routes
    pub ground: Vec<u32>,
    pub height: f32,
    pub town_point: Option<u32>,
    pub routes: BTreeMap<u32, usize>,
    pub object_types: BTreeMap<u32, ClassId>,
    /// KeepNonCitizens keeps these; the units' patrol goals' routes
    pub non_citizens: Vec<u32>,
    pub goal_routes: BTreeMap<u32, usize>,
    /// the units' complex units (absent: the unit itself)
    pub complex_of: BTreeMap<u32, u32>,
    /// Path To's point as the host adjusts it (x, y, z; None: unchanged, height 0)
    pub path_point: Option<(f32, f32, f32)>,
    /// KeepCitizens keeps these; the wall's pieces (EEPlanWall's count)
    pub citizens: Vec<u32>,
    pub wall_pieces: Vec<Option<UnitHandle>>,
    /// the units that carry cargo; whether an unload goal can unload at its destination
    pub cargo: Vec<u32>,
    pub unload_there: bool,
    /// log the goals' arguments too (Call::Spec)
    pub specs: bool,
    pub made: usize,
    /// the technologies' unit classes; the capitols; CanProduce's and EECanPlaceOnTile's answers; the new building
    pub tech_classes: BTreeMap<i32, ClassId>,
    pub capitols: i32,
    pub produce: bool,
    pub place: bool,
    pub building: u32,
    /// the free farms; the units that leave their group when given a build target or a build order
    pub free: Vec<u32>,
    pub leave_on_order: Vec<u32>,
    /// the units' load goals' farms; the farms' drop sites (absent: none); the units the target can take from
    pub load_farms: BTreeMap<u32, u32>,
    pub drop_sites: BTreeMap<u32, Vec<u32>>,
    pub takes: Vec<u32>,
    /// the calamity (class, kind, cast by all); CanCastAt's answers by unit (absent: 1); the unit types the node
    /// contains; the units' power; the class's cost; hit points read on the objects
    pub calamity: Option<(u64, Option<EECalamityEnum>, bool)>,
    pub cast_at: BTreeMap<u32, i32>,
    pub contains: Vec<ClassId>,
    pub power: BTreeMap<u32, i32>,
    pub cost: i32,
    pub object_hp: BTreeMap<u32, i32>,
    /// the players' diplomacy tables by object; the players' selections (by object)
    pub players: BTreeMap<PlayerHandle, PlayerRecord>,
    pub selections: BTreeMap<PlayerHandle, usize>,
    /// the units seen, with a seen doppelganger, attackable (and attackable by a class), targetable classes
    pub seen: Vec<u32>,
    pub ghosts: Vec<u32>,
    pub attackable: Vec<u32>,
    pub targetable: Vec<u32>,
    /// the maximum hit points; the garrison capacities; the units without a tile node; the units that share a
    /// rally point; the goal queue counts (absent: 2); whether a garrison's load goal is valid
    pub max_hp: BTreeMap<u32, i32>,
    pub garrison_capacity: BTreeMap<u32, i32>,
    pub off_tiles: Vec<u32>,
    pub shares_rally: Vec<u32>,
    pub num_queues: BTreeMap<u32, usize>,
    pub garrison_valid: bool,
    /// the units read on the objects (absent from the store); the classes' air traffic types
    pub objects: BTreeMap<u32, EeUnitRecord>,
    pub air_traffic: BTreeMap<u32, i32>,
    /// the load orders: the units' class flags; the carriers' load goals (by address); the load goals' fields by
    /// address (new ones at 0x9001, ...: `new_load` gives their fields); the units a transport rejects
    pub load_traits: BTreeMap<u32, LoadTraits>,
    pub load_goals: BTreeMap<u32, usize>,
    pub load_fields: BTreeMap<usize, (bool, i32, i32)>,
    pub new_load: (bool, i32, i32),
    pub unloadable: Vec<u32>,
    /// the research order: the technologies' nodes; the buildings' (queue, research, disabled) (absent: (0,
    /// kTechNone, false)); the units sharing the research; a scenario game
    pub research_nodes: BTreeMap<i32, crate::units::research::ResearchNode>,
    pub research_states: BTreeMap<u32, (usize, Option<TechnologyId>, bool)>,
    pub shares_research: Vec<u32>,
    pub scenario: bool,
    /// the cheat: the class table's size, its classes (category, land building), the sender's cheat class, the
    /// classes' scale, the map's size (tiles 0..size on both axes)
    pub class_count: usize,
    pub classes: BTreeMap<i32, (EEUnitCategory, bool)>,
    pub hack_class: Option<ClassId>,
    pub scale: f32,
    pub map_size: i64,
}

impl crate::units::commands::CastChecks for MockHost {
    type Player = Option<PlayerHandle>;
    fn target_matches(&mut self, request: CastRequest) -> bool {
        let unit = request.unit;
        let [x, y] = request.tile;
        self.calls.push(Call::CanCast(unit, x, y, request.target));
        self.cast_at.get(&unit).copied().unwrap_or(1) == 0
    }
    fn eligible(
        &mut self,
        player: Option<PlayerHandle>,
        caster: crate::units::commands::Caster,
        sim_world: &crate::World,
    ) -> bool {
        self.caster(player, caster.technology, caster.unit, caster.check, sim_world)
            .is_some_and(|status| status.allowed())
    }
}

impl Host for MockHost {
    fn command_unit(
        &mut self,
        id: u32,
        viewer: Option<PlayerHandle>,
        _sim_world: &crate::World,
    ) -> crate::units::group::CommandUnit {
        let record = self.units.get(&id).copied();
        let hostile = record
            .and_then(|u| u.player)
            .zip(viewer)
            .is_some_and(|(u, p)| u != p && crate::units::players::hostile_to(&self.players, u, p));
        let unit_type = record.map_or_else(|| self.object_types.get(&id).copied(), |u| u.unit_type);
        crate::units::group::CommandUnit { record, hostile, unit_type }
    }
    fn read_group(
        &mut self,
        group: GroupRef,
        out: &mut Vec<u32>,
        request: GroupRead<'_>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        out.clear();
        out.extend(self.groups.get(&(group.simulated())).into_iter().flatten());
        request.finish(self, out, |host, len, _sim_world| Some(host.random(0, len as i32 - 1) as usize), sim_world)
    }
    fn goal_new(&mut self, spec: &EeGoalSpec, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        let trace = crate::units::dry::goal_trace(*spec);
        self.calls.push(Call::GoalNew(trace.constructor as u32, trace.first as u8));
        if self.specs {
            self.calls.push(Call::Spec(
                trace.constructor as u32,
                trace.units[0],
                trace.units[1],
                trace.point.map(f32::to_bits),
                trace.first as u8,
                trace.route.map_or(0, PatrolGroupId::slot_index),
            ));
            match *spec {
                EeGoalSpec::Location { facing, rotating, group_movement, .. } => {
                    self.calls.push(Call::Location(facing.to_bits(), rotating as u8, group_movement as u8))
                }
                EeGoalSpec::Cast { tile: [x, y], technology, .. } => {
                    self.calls.push(Call::Ints([x, y, technology.raw()].map(i64::from)))
                }
                _ => {}
            }
        }
        let kind = trace.kind;
        self.live += 1;
        Some(GoalHandle::simulated(usize::from(kind)))
    }
    fn goal_release(&mut self, _goal: GoalHandle, _sim_world: &mut crate::World) {
        self.live -= 1;
    }
    fn active_group_new(&mut self, player: Option<PlayerHandle>, _sim_world: &mut crate::World) -> GroupRef {
        self.made += 1;
        let group = GroupRef::numbered(0x1000 + self.made);
        self.groups.insert(group.simulated(), Vec::new());
        self.calls.push(Call::NewGroup(player, group));
        group
    }
    fn form_group(
        &mut self,
        player: Option<PlayerHandle>,
        selection: GroupRef,
        formation: Formation,
        sim_world: &mut crate::World,
    ) -> Option<GroupRef> {
        let group = self.active_group_new(player, sim_world);
        let slot = formation.slot();
        let ids = self.fills.get(&slot).cloned().unwrap_or_default();
        let empty = ids.is_empty();
        self.groups.insert(group.simulated(), ids);
        self.calls.push(Call::Fill(group, selection, i32::from(formation.by_speed()), slot));
        if let Formation::Attack { queued, .. } = formation {
            self.calls.push(Call::Queued(group, queued));
        }
        match formation.transfer(empty) {
            GroupTransfer::Keep => (),
            GroupTransfer::Pending => self.pending_push(player, group, sim_world),
            GroupTransfer::Release => {
                self.group_release(group, sim_world);
                return None;
            }
        }
        if let Formation::Resource { target, queued } = formation {
            self.calls.push(Call::Queued(group, queued));
            if !self.mobile.is_empty() {
                if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                    ids.retain(|id| self.mobile.contains(id));
                }
            }
            self.calls.push(Call::SpreadResource(group, target));
        }
        Some(group)
    }
    fn group_release(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        self.groups.remove(&(group.simulated()));
        self.calls.push(Call::Release(group));
    }
    fn pending_push(&mut self, player: Option<PlayerHandle>, group: GroupRef, _sim_world: &mut crate::World) {
        self.calls.push(Call::Pending(player, group));
    }
    fn group_keep_mobile(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        let mobile = self.mobile.clone();
        if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
            ids.retain(|id| mobile.contains(id));
        }
        self.calls.push(Call::KeepMobile(group));
    }
    fn group_order(
        &mut self,
        group: GroupRef,
        goal: GroupGoal,
        queued: bool,
        action: EEUnitActionID,
        start: GroupStart,
        sim_world: &mut crate::World,
    ) {
        if matches!(start, GroupStart::ResetPaths) {
            self.calls.push(Call::ResetPaths(group));
        }
        if !matches!(start, GroupStart::Publish(_)) {
            self.calls.push(Call::ClearGoal(group));
        }
        let goal = goal.record(self, sim_world);
        if let Some(goal) = goal {
            let kind = self.goal_kind(&goal);
            self.goal_release(goal, sim_world);
            self.calls.push(Call::SetGoal(group, kind, queued));
        }
        self.calls.push(Call::SetAction(group, action));
        if let GroupStart::Publish(player) = start {
            self.pending_push(player, group, sim_world);
        }
        self.calls.push(Call::Plan(group));
    }
    fn acknowledge_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, _sim_world: &mut crate::World) {
        let count = self.groups.get(&(group.simulated())).map_or(0, Vec::len);
        if count != 0 {
            let index = self.random(0, count as i32 - 1);
            self.calls.push(Call::Acknowledge(player, group, index));
        }
    }
    fn map_height(&mut self, x: f32, y: f32, _sim_world: &crate::World) -> Option<f32> {
        self.calls.push(Call::MapHeight(x.to_bits(), y.to_bits()));
        Some(self.height)
    }
    fn group_keep_ground_attackers(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        let ground = self.ground.clone();
        if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
            ids.retain(|id| ground.contains(id));
        }
        self.calls.push(Call::KeepGround(group));
    }
    fn send_group_command(
        &mut self,
        group: GroupRef,
        target: u32,
        player: Option<PlayerHandle>,
        command: CommandMarker,
        queue: i32,
        _sim_world: &mut crate::World,
    ) {
        self.calls.push(Call::Send(group, target, player, command, queue));
    }
    fn acknowledge_unit(&mut self, player: Option<PlayerHandle>, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::AcknowledgeUnit(player, unit));
    }
    fn patrol_leader(
        &mut self,
        member: OrderMember,
        nearest: bool,
        _sim_world: &crate::World,
    ) -> Option<(u32, Option<u32>)> {
        let unit = member.resolve(|group, index| self.groups.get(&(group.simulated()))?.get(index).copied())?;
        let point = if nearest {
            self.calls.push(Call::TownPoint(unit));
            self.town_point
        } else {
            None
        };
        Some((unit, point))
    }
    fn patrol_add_unit_tile(
        &mut self,
        unit: u32,
        target: u32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.calls.push(Call::AddUnitTile(unit, target, player));
    }
    fn unit_patrol_group(&mut self, unit: u32, _sim_world: &crate::World) -> Option<PatrolGroupId> {
        self.calls.push(Call::Route(unit));
        self.routes.get(&unit).and_then(|&route| Numbered::numbered(route))
    }
    fn command_unit_type(&mut self, unit: u32, sim_world: &crate::World) -> Option<ClassId> {
        if let Some(record) = self.unit(unit, sim_world) {
            return record.unit_type;
        }
        self.calls.push(Call::ObjectType(unit));
        self.object_types.get(&unit).copied()
    }
    fn group_spread_around_tile(&mut self, group: GroupRef, [x, y]: [i64; 2], _sim_world: &mut crate::World) {
        self.calls.push(Call::SpreadTile(group, x, y));
    }
    fn unit_add_build_target(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::AddBuildTarget(unit, target));
        self.leave(unit);
    }
    fn unit_order_repair(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::OrderRepair(unit, target));
    }
    fn group_add_member(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::AddMember(group, unit));
    }
    fn group_keep_non_citizens(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        let keep = self.non_citizens.clone();
        if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
            ids.retain(|id| keep.contains(id));
        }
        self.calls.push(Call::KeepNonCitizens(group));
    }
    fn patrol_new_lone(&mut self, player: Option<PlayerHandle>, x: f32, y: f32, _sim_world: &mut crate::World) {
        self.calls.push(Call::LonePatrol(player, x.to_bits(), y.to_bits()));
    }
    fn patrol_target(
        &mut self,
        member: OrderMember,
        _: Option<PlayerHandle>,
        sim_world: &crate::World,
    ) -> Option<PatrolTarget> {
        let unit = member.resolve(|group, index| self.groups.get(&(group.simulated()))?.get(index).copied())?;
        if self.command_unit_type(unit, sim_world) == Some(known::unit::PATHPOINT) {
            return Some(PatrolTarget::Insert(PatrolInsert {
                unit,
                object: None,
                route: None,
                sender: PlayerId::GAIA,
            }));
        }
        self.calls.push(Call::GoalRoute(unit));
        Some(PatrolTarget::Goal(self.goal_routes.get(&unit).and_then(|&route| Numbered::numbered(route))))
    }
    fn patrol_insert_point_at(
        &mut self,
        at: PatrolInsert,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.calls.push(Call::InsertPoint(at.unit, x.to_bits(), y.to_bits(), player));
    }
    fn patrol_add_point(
        &mut self,
        route: Option<PatrolGroupId>,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.calls.push(Call::AddPoint(route, x.to_bits(), y.to_bits(), player));
    }
    fn goal_patrol_add_point(
        &mut self,
        goal: &GoalHandle,
        x: f32,
        y: f32,
        player: Option<PlayerHandle>,
        _sim_world: &mut crate::World,
    ) {
        let kind = self.goal_kind(goal);
        self.calls.push(Call::GoalAddPoint(kind, x.to_bits(), y.to_bits(), player));
    }
    fn group_spread_around_unit(
        &mut self,
        group: GroupRef,
        target: u32,
        [x, y]: [i64; 2],
        _sim_world: &mut crate::World,
    ) {
        // the spread keeps the ids in `mobile` when it is set
        if !self.mobile.is_empty() {
            let mobile = self.mobile.clone();
            if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                ids.retain(|id| mobile.contains(id));
            }
        }
        self.calls.push(Call::SpreadUnit(group, target, x, y));
    }
    fn unit_complex_id(&mut self, unit: u32, _sim_world: &crate::World) -> u32 {
        self.calls.push(Call::ComplexOf(unit));
        self.complex_of.get(&unit).copied().unwrap_or(unit)
    }
    fn path_to_point(
        &mut self,
        member: OrderMember,
        x: f32,
        y: f32,
        _sim_world: &crate::World,
    ) -> Option<(f32, f32, f32)> {
        let first = member.resolve(|group, index| self.groups.get(&(group.simulated()))?.get(index).copied())?;
        self.calls.push(Call::PathPoint(first, x.to_bits(), y.to_bits()));
        Some(self.path_point.unwrap_or((x, y, 0.0)))
    }
    fn group_keep_citizens(&mut self, group: GroupRef, _sim_world: &mut crate::World) {
        let keep = self.citizens.clone();
        if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
            ids.retain(|id| keep.contains(id));
        }
        self.calls.push(Call::KeepCitizens(group));
    }
    fn wall_plan(
        &mut self,
        player: Option<PlayerHandle>,
        technology: TechnologyId,
        start: (f32, f32),
        end: (f32, f32),
        _sim_world: &mut crate::World,
    ) -> Vec<Option<UnitHandle>> {
        let bits = [start.0.to_bits(), start.1.to_bits(), end.0.to_bits(), end.1.to_bits()];
        self.calls.push(Call::WallPlan(player, technology.raw(), bits));
        std::mem::take(&mut self.wall_pieces)
    }
    fn wall_build(&mut self, group: GroupRef, pieces: &[Option<UnitHandle>], _sim_world: &mut crate::World) {
        self.calls.push(Call::WallBuild(group, pieces.to_vec()));
    }
    fn group_spread_for_unload(&mut self, group: GroupRef, [x, y]: [i64; 2], _sim_world: &mut crate::World) {
        self.calls.push(Call::SpreadUnload(group, x, y));
    }
    fn unit_can_unload(&mut self, unit: u32, _sim_world: &mut crate::World) -> bool {
        self.calls.push(Call::CanUnload(unit));
        self.cargo.contains(&unit)
    }
    fn choose_transport(
        &mut self,
        ids: &[u32],
        goal: Option<&GoalHandle>,
        sim_world: &mut crate::World,
    ) -> Option<u32> {
        let unit = ids.iter().copied().find(|&id| self.unit_can_unload(id, sim_world))?;
        if let Some(goal) = goal {
            let kind = self.goal_kind(goal);
            self.calls.push(Call::SetTransport(kind, unit));
        }
        Some(unit)
    }
    fn goal_can_unload(&mut self, goal: &GoalHandle, _sim_world: &mut crate::World) -> bool {
        let kind = self.goal_kind(goal);
        self.calls.push(Call::CanUnloadThere(kind));
        self.unload_there
    }
    fn building_technology(
        &mut self,
        _player: Option<PlayerHandle>,
        technology: TechnologyId,
        builder: BuildingRequest,
        _sim_world: &mut crate::World,
    ) -> Option<(u32, ClassId, i32)> {
        let first = builder.first(|group| self.groups.get(&(group.simulated()))?.first().copied())?;
        self.calls.push(Call::TechClass(technology.raw()));
        let class = self.tech_classes.get(&technology.raw()).copied()?;
        if class == known::unit::B_CAPITOL {
            self.calls.push(Call::Capitols);
        }
        if matches!(builder, BuildingRequest::Group(_)) {
            if BuildingRequest::blocked(class, self.capitols) {
                return None;
            }
            self.calls.push(Call::CanProduce(technology.raw()));
            if !self.produce {
                return None;
            }
        }
        Some((first, class, self.capitols))
    }
    fn can_place_on_tile(
        &mut self,
        _player: Option<PlayerHandle>,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        _sim_world: &crate::World,
    ) -> bool {
        self.calls.push(Call::CanPlace(unit_type, x, y));
        self.place
    }
    fn free_farms(&mut self, unit: u32, out: &mut Vec<u32>, _sim_world: &mut crate::World) {
        self.calls.push(Call::FreeFarms(unit));
        out.clear();
        out.extend(&self.free);
    }
    fn sort_farms(&mut self, farms: &mut [u32], worker: u32, greater: bool, sim_world: &crate::World) -> (i64, i64) {
        let (x, y) = self.unit(worker, sim_world).map_or((0, 0), |u| (u.tile_x, u.tile_y));
        self.calls.push(Call::SortFarms(farms.to_vec(), x, y, greater));
        if greater {
            farms.sort_by(|a, b| b.cmp(a));
        } else {
            farms.sort();
        }
        (x, y)
    }
    fn unit_add_farm_target(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::AddFarm(unit, target));
    }
    fn unit_order_build(&mut self, unit: u32, target: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::OrderBuild(unit, target));
        self.leave(unit);
    }
    fn unit_start_action(&mut self, unit: u32, action: EEUnitActionID, _sim_world: &mut crate::World) {
        self.calls.push(Call::StartAction(unit, action));
    }
    fn farm_route(&mut self, unit: u32, sites: &mut Vec<u32>, _sim_world: &crate::World) -> u32 {
        self.calls.push(Call::LoadFarm(unit));
        let farm = self.load_farms.get(&unit).copied().unwrap_or(EE_UNIT_ID_NONE);
        sites.clear();
        if farm != EE_UNIT_ID_NONE {
            self.calls.push(Call::DropSites(farm));
            sites.extend(self.drop_sites.get(&farm).into_iter().flatten());
        }
        farm
    }
    fn can_take(&mut self, target: u32, unit: u32, _sim_world: &crate::World) -> bool {
        self.calls.push(Call::CanTake(target, unit));
        self.takes.contains(&unit)
    }
    fn unit_drop_gathered(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::DropGathered(unit));
    }
    fn work_farm(&mut self, farm: u32, unit: u32, queued: bool, _sim_world: &mut crate::World) {
        self.calls.push(Call::WorkFarm(farm, unit, queued));
    }
    fn unit_set_goal(&mut self, unit: u32, goal: GoalHandle, sim_world: &mut crate::World) {
        let kind = self.goal_kind(&goal);
        self.goal_release(goal, sim_world);
        self.calls.push(Call::UnitSetGoal(unit, kind));
    }
    fn finish_pending_group(&mut self, player: Option<PlayerHandle>, group: GroupRef, sim_world: &mut crate::World) {
        self.pending_push(player, group, sim_world);
        self.calls.push(Call::Finish(group));
    }
    fn calamity_of(
        &mut self,
        _player: Option<PlayerHandle>,
        technology: TechnologyId,
        _sim_world: &crate::World,
    ) -> Option<(Option<CalamityClassHandle>, Option<EECalamityEnum>, bool)> {
        self.calls.push(Call::CalamityOf(technology.raw()));
        self.calamity.map(|(class, kind, all)| (CalamityClassHandle::from_raw(class), kind, all))
    }
    fn cast_member(
        &mut self,
        player: Option<PlayerHandle>,
        request: CastRequest<OrderMember>,
        sim_world: &crate::World,
    ) -> Option<(u32, bool)> {
        let request = request.resolve(|group, index| self.groups.get(&(group.simulated()))?.get(index).copied())?;
        Some((request.unit, request.allowed(self, player, sim_world)))
    }
    fn caster(
        &mut self,
        _player: Option<PlayerHandle>,
        _technology: TechnologyId,
        unit: u32,
        check: CastCheck,
        sim_world: &crate::World,
    ) -> Option<Eligibility> {
        let kind = if matches!(check, CastCheck::Split(_)) {
            Some(ClassId::new(1))
        } else {
            let hp = self.unit(unit, sim_world).map_or_else(
                || {
                    self.calls.push(Call::ObjectHitPoints(unit));
                    i64::from(self.object_hp.get(&unit).copied().unwrap_or(0))
                },
                |u| u.hit_points,
            );
            if hp <= 0 || matches!(check, CastCheck::RejectedTarget) {
                return None;
            }
            self.command_unit_type(unit, sim_world)
        };
        self.calls.push(Call::Contains(kind));
        let contains = kind.is_some_and(|kind| self.contains.contains(&kind));
        let power = (contains && !matches!(check, CastCheck::All)).then(|| {
            self.calls.push(Call::Power(unit));
            self.calls.push(Call::Cost);
            (self.power.get(&unit).copied().unwrap_or(0), self.cost)
        });
        Some(Eligibility { kind, contains, power })
    }
    fn unit_player(&mut self, unit: u32, _sim_world: &crate::World) -> Option<PlayerHandle> {
        self.calls.push(Call::UnitPlayer(unit));
        Some(PlayerHandle::fixture(0x9000))
    }
    fn group_split_calamity_casters(
        &mut self,
        group: GroupRef,
        _class: Option<CalamityClassHandle>,
        _player: Option<PlayerHandle>,
        technology: TechnologyId,
        target: u32,
        _sim_world: &mut crate::World,
    ) {
        // the split keeps the ids in `mobile` when it is set
        if !self.mobile.is_empty() {
            let mobile = self.mobile.clone();
            if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
                ids.retain(|id| mobile.contains(id));
            }
        }
        self.calls.push(Call::Split(group, technology.raw(), target));
    }
    fn goal_clone(&mut self, goal: &GoalHandle, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        let kind = self.goal_kind(goal);
        self.calls.push(Call::Clone(kind));
        self.live += 1;
        Some(GoalHandle::simulated(usize::from(kind)))
    }
    fn group_remove_unit(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        if let Some(ids) = self.groups.get_mut(&(group.simulated())) {
            if let Some(at) = ids.iter().position(|&id| id == unit) {
                ids.remove(at);
            }
        }
        self.calls.push(Call::RemoveUnit(group, unit));
    }
    fn unit_clear_goals(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::ClearGoals(unit));
    }
    fn player_selection(&mut self, player: Option<PlayerHandle>, _sim_world: &crate::World) -> GroupRef {
        self.calls.push(Call::PlayerSelection(player));
        GroupRef::numbered(player.and_then(|key| self.selections.get(&key).copied()).unwrap_or(0))
    }
    fn airport_selection(
        &mut self,
        selection: GroupRef,
        player: Option<PlayerHandle>,
        target: Option<crate::units::rally::AirportTarget>,
        ids: &mut Vec<u32>,
        sim_world: &mut crate::World,
    ) -> Option<(EeUnitRecord, bool)> {
        ids.clear();
        if !selection.is_missing() {
            self.group_ids(selection, ids, sim_world);
        }
        let request = target?;
        let (target, hostile) = self.command_unit(request.id.raw(), player, sim_world).target(request.id.raw())?;
        let attack = hostile
            && {
                self.calls.push(Call::SeenBy(target.id, player));
                self.seen.contains(&target.id)
            }
            && {
                self.calls.push(Call::Attackable(target.id, i64::from(request.damage_index)));
                self.attackable.contains(&target.id) || request.any_visible
            };
        Some((target, attack))
    }
    fn rally_attack(
        &mut self,
        unit: u32,
        viewer: Option<PlayerHandle>,
        aircraft: Option<u32>,
        _sim_world: &crate::World,
    ) -> bool {
        self.calls.push(Call::SeenBy(unit, viewer));
        if !self.seen.contains(&unit) {
            self.calls.push(Call::GhostSeen(unit));
            if self.off_tiles.contains(&unit) || !self.ghosts.contains(&unit) {
                return false;
            }
        }
        self.calls.push(Call::Targetable(unit));
        self.targetable.contains(&unit)
            && aircraft.is_none_or(|actor| {
                self.calls.push(Call::CanAttackClass(actor, unit));
                self.attackable.contains(&unit)
            })
    }
    fn unit_max_hit_points(&mut self, unit: u32, _sim_world: &crate::World) -> i32 {
        self.calls.push(Call::MaxHitPoints(unit));
        self.max_hp.get(&unit).copied().unwrap_or(0)
    }
    fn unit_garrison_capacity(&mut self, unit: u32, _sim_world: &crate::World) -> i32 {
        self.calls.push(Call::GarrisonCapacity(unit));
        self.garrison_capacity.get(&unit).copied().unwrap_or(0)
    }
    fn unit_has_tile_node(&mut self, unit: u32, _sim_world: &crate::World) -> bool {
        self.calls.push(Call::TileNode(unit));
        !self.off_tiles.contains(&unit)
    }
    fn next_rally_member(
        &mut self,
        units: &mut std::vec::IntoIter<u32>,
        building_type: Option<ClassId>,
        sim_world: &crate::World,
    ) -> Option<(u32, bool)> {
        units.find_map(|unit| {
            let selected = self.command_unit(unit, None, sim_world);
            if selected.unit_type != building_type {
                self.calls.push(Call::SharesRally(unit, building_type));
                if !self.shares_rally.contains(&unit) {
                    return None;
                }
            }
            let airplane = selected.record.is_some_and(|u| u.is_airplane());
            if crate::units::rally::needs_rally_queue(building_type, airplane) {
                self.calls.push(Call::NumQueues(unit));
                if self.num_queues.get(&unit).copied().unwrap_or(2) < 2 {
                    return None;
                }
            }
            Some((unit, airplane))
        })
    }
    fn unit_clear_goal_queue(&mut self, unit: u32, queue: RallySlot, _sim_world: &mut crate::World) {
        self.calls.push(Call::ClearQueue(unit, i64::from(queue.record())));
    }
    fn unit_clear_all_goal_queues(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::ClearAllQueues(unit));
    }
    fn unit_queue_goal(&mut self, unit: u32, goal: GoalHandle, queue: RallySlot, sim_world: &mut crate::World) {
        let kind = self.goal_kind(&goal);
        self.goal_release(goal, sim_world);
        self.calls.push(Call::QueueGoal(unit, kind, i64::from(queue.record())));
    }
    fn unit_queue_timer(&mut self, unit: u32, queue: RallySlot, ms: i32, _sim_world: &mut crate::World) {
        self.calls.push(Call::QueueTimer(unit, i64::from(queue.record()), i64::from(ms)));
    }
    fn unit_goal_clone(&mut self, unit: u32, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        self.calls.push(Call::GoalStateClone(unit));
        let kind = self.units.get(&unit).and_then(|u| u.goal_kind).map_or(0, |kind| kind as usize);
        self.live += 1;
        Some(GoalHandle::simulated(kind))
    }
    fn garrison_rally_load(&mut self, garrison: u32, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        self.calls.push(Call::GarrisonLoad(garrison));
        if !self.garrison_valid {
            return None;
        }
        self.live += 1;
        Some(GoalHandle::simulated(12))
    }
    fn object_record(&mut self, unit: u32, _sim_world: &crate::World) -> Option<EeUnitRecord> {
        self.calls.push(Call::ObjectRecord(unit));
        self.objects.get(&unit).copied()
    }
    fn unit_air_traffic_type(&mut self, unit: u32, _sim_world: &crate::World) -> i32 {
        self.air_traffic.get(&unit).copied().unwrap_or(0)
    }
    fn unit_queue_clear(&mut self, unit: u32, queue: RallySlot, _sim_world: &mut crate::World) {
        self.calls.push(Call::QueueClear(unit, i64::from(queue.record())));
    }
    fn unit_clear_air_traffic(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::ClearAirTraffic(unit));
    }
    fn unit_refresh_goals(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::RefreshGoals(unit));
    }
    fn unit_clear_build_targets(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::ClearBuildTargets(unit));
    }
    fn unit_action_changed(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::ActionChanged(unit));
    }
    fn unit_halt(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::Halt(unit));
    }
    fn unit_load_traits(&mut self, unit: u32, _sim_world: &crate::World) -> LoadTraits {
        self.load_traits.get(&unit).copied().unwrap_or_default()
    }
    fn load_carrier(&mut self, part: u32, kind: EEUnitGoalKind, sim_world: &crate::World) -> Option<LoadCarrier> {
        let id = self.unit_complex_id(part, sim_world);
        if id == EE_UNIT_ID_NONE {
            return None;
        }
        self.calls.push(Call::LoadGoal(id, kind));
        let goal = self.load_goals.get(&id).map_or(LoadGoalRef::MISSING, |&at| LoadGoalRef::simulated(at));
        Some(LoadCarrier { id, goal, traits: self.unit_load_traits(id, sim_world) })
    }
    fn load_goal_add_units(&mut self, goal: LoadGoalRef, units: &[u32], _sim_world: &mut crate::World) {
        self.calls.push(Call::AddLoadUnits(goal.index(), units.to_vec()));
    }
    fn load_goal_new(
        &mut self,
        kind: EEUnitGoalKind,
        carrier: u32,
        units: &[u32],
        flag: bool,
        _sim_world: &mut crate::World,
    ) -> LoadGoalRef {
        self.calls.push(Call::NewLoad(kind, carrier, units.to_vec(), flag));
        let at = 0x9001 + self.load_fields.len();
        self.load_fields.insert(at, self.new_load);
        LoadGoalRef::simulated(at)
    }
    fn load_goal_fields(&mut self, goal: LoadGoalRef, _sim_world: &crate::World) -> (bool, i32, i32) {
        self.load_fields.get(&goal.index()).copied().unwrap_or((false, 0, 0))
    }
    fn load_goal_clone(&mut self, _goal: LoadGoalRef, _sim_world: &mut crate::World) -> Option<GoalHandle> {
        self.calls.push(Call::Clone(7));
        self.live += 1;
        Some(GoalHandle::simulated(7))
    }
    fn unit_take_load_goal(&mut self, unit: u32, goal: LoadGoalRef, _sim_world: &mut crate::World) {
        self.calls.push(Call::TakeLoadGoal(unit, goal.index()));
    }
    fn order_warning(
        &mut self,
        player: Option<PlayerHandle>,
        [x, y]: [i64; 2],
        warning: OrderWarning,
        _sim_world: &mut crate::World,
    ) {
        self.calls.push(match warning {
            OrderWarning::Unload => Call::UnloadWarning(player, x, y),
            OrderWarning::Garrison => Call::Event(player, x, y, warning.message()),
        });
    }
    fn group_add_unit(&mut self, group: GroupRef, unit: u32, _sim_world: &mut crate::World) {
        self.calls.push(Call::AddUnit(group, unit));
        self.groups.entry(group.simulated()).or_default().push(unit);
    }
    fn transport_filter(
        &mut self,
        transport: u32,
        units: &mut Vec<u32>,
        rejected: &mut Vec<u32>,
        _sim_world: &crate::World,
    ) {
        self.calls.push(Call::Filter(transport, units.clone()));
        let gone: Vec<u32> = units.iter().copied().filter(|u| self.unloadable.contains(u)).collect();
        units.retain(|u| !gone.contains(u));
        rejected.extend(gone);
    }
    fn unit_queue_research(&mut self, unit: u32, technology: TechnologyId, front: bool, _sim_world: &mut crate::World) {
        self.calls.push(Call::QueueResearch(unit, technology.raw(), front));
    }
    fn hack_placement(
        &mut self,
        _sender: Option<PlayerHandle>,
        request: hack::Request,
        _sim_world: &crate::World,
    ) -> (Option<ClassId>, Option<hack::Placement>) {
        let unit_type = request.unit_type.or(self.hack_class);
        let class = unit_type.filter(|class| class.index() < self.class_count);
        let Some(&(category, building)) = class.and_then(|class| self.classes.get(&class.raw().into())) else {
            return (unit_type, None);
        };
        let placement = request.placement(category, building, |_| {
            hack::building_origin(request.center, self.scale, |x, y| {
                (0..self.map_size).contains(&x) && (0..self.map_size).contains(&y)
            })
        });
        (unit_type, placement)
    }
    fn hack_create_unit(
        &mut self,
        unit_type: ClassId,
        x: f32,
        y: f32,
        player: PlayerId,
        _sim_world: &mut crate::World,
    ) {
        self.calls.push(Call::HackUnit(unit_type.raw(), x.to_bits(), y.to_bits(), player.raw().into()));
    }
}
impl crate::units::research::ResearchRead for MockHost {
    fn research_node(
        &mut self,
        _player: Option<PlayerHandle>,
        technology: TechnologyId,
    ) -> Option<crate::units::research::ResearchNode> {
        self.research_nodes
            .get(&technology.raw())
            .map(|node| crate::units::research::ResearchNode { scenario: self.scenario, ..*node })
    }
    fn research_candidate(&mut self, unit: u32, building_type: Option<ClassId>) -> crate::units::research::Candidate {
        let sim_world = &mut crate::World::new();
        let complex = self.unit_complex_id(unit, sim_world);
        let selected = crate::units::rally::selected(self, unit, sim_world);
        let shares = self.shares_research.contains(&unit);
        crate::units::research::Candidate::check(
            complex,
            selected,
            building_type,
            || shares,
            || crate::units::rally::selected(self, complex, sim_world).is_some_and(|record| record.built),
        )
    }
    fn unit_research_state(&mut self, unit: u32) -> (usize, Option<TechnologyId>, bool) {
        self.research_states.get(&unit).copied().unwrap_or_default()
    }

    fn building(&mut self, id: u32) -> Option<ClassId> {
        let sim_world = &mut crate::World::new();
        crate::units::group::world_unit(self, SavedUnitId::new(id), sim_world)
            .filter(|u| u.hit_points > 0)
            .and_then(|u| u.unit_type)
    }
    fn members(&mut self, selection: GroupRef, ids: &mut Vec<u32>) {
        let sim_world = &mut crate::World::new();
        self.group_ids(selection, ids, sim_world);
    }
    fn alive(&mut self, id: u32) -> bool {
        let sim_world = &mut crate::World::new();
        crate::units::rally::selected(self, id, sim_world).is_some_and(|u| u.hit_points > 0)
    }
}

impl ConstructionHost for MockHost {
    fn make_building(
        &mut self,
        _player: Option<PlayerHandle>,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        _sim_world: &mut crate::World,
    ) -> u32 {
        self.calls.push(Call::MakeBuilding(unit_type, x, y));
        self.building
    }
    fn hack_create_building(
        &mut self,
        unit_type: ClassId,
        [x, y]: [i64; 2],
        player: PlayerId,
        _sim_world: &mut crate::World,
    ) {
        self.calls.push(Call::HackBuilding(unit_type.raw(), x, y, player.raw().into()));
    }
}

impl MockHost {
    fn random(&mut self, low: i32, high: i32) -> i32 {
        self.calls.push(Call::Random(low, high));
        if self.draws.is_empty() {
            low
        } else {
            self.draws.remove(0)
        }
    }
    fn goal_kind(&mut self, goal: &GoalHandle) -> u8 {
        goal.index() as u8
    }
    /// a unit of `leave_on_order` leaves every group (once)
    fn leave(&mut self, unit: u32) {
        if let Some(at) = self.leave_on_order.iter().position(|&id| id == unit) {
            self.leave_on_order.remove(at);
            for ids in self.groups.values_mut() {
                ids.retain(|&id| id != unit);
            }
        }
    }
}

#[test]
fn live_goals_preserve_generations_and_reject_simulated_indices() {
    let id = GoalId::from_parts(17, 4);
    let goal = GoalHandle::live(Some(id)).unwrap();
    assert_eq!(goal.0, GoalKey::Live(id));
    assert_ne!(goal, GoalHandle::simulated(17));
    assert_eq!(GoalHandle::simulated(0).index(), 0);
}

#[test]
fn goals_and_groups_through_a_host() {
    let sim_world = &mut crate::World::new();
    let mut host = MockHost::default();
    host.groups.insert(0x10, vec![0x0100_0002, 0x0100_0001]);
    let mut ids = vec![7];
    host.group_ids(GroupRef::Simulated(0x10), &mut ids, sim_world);
    assert_eq!(ids, vec![0x0100_0002, 0x0100_0001]);
    host.group_ids(GroupRef::Simulated(0x20), &mut ids, sim_world);
    assert!(ids.is_empty());
    let goal = host.goal_new(&EeGoalSpec::Explore { b1c: false }, sim_world).unwrap();
    assert_eq!(host.goal_kind(&goal), 10);
    host.goal_release(goal, sim_world);
    assert_eq!(host.live, 0);
    assert!(GoalHandle::live(None).is_none());
}
