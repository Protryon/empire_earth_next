//! Scenario world operations and their owners. Trace numbers are for
//! replay assertions only. Dispatch does not depend on declaration order.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiToggle {
    Active,
    Cheating,
    Attack,
    Defense,
    Building,
    Exploration,
    IgnoreOthers,
    Gathering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Favorite {
    Air,
    Land,
    Sea,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WorldOp {
    /// A unit's value (`a` the unit id, `b` the requested property); the unit must exist except for `EXISTS`.
    Unit(i64, crate::scenario::effect::EffectUnitField),
    /// `gWorld.mCurrentPlayer`.
    CurrentPlayer,
    /// `gInCinematic` (the free camera's cinematic flag).
    InCinematic,
    /// `GetPlayer(a)->mObserverMode`.
    PlayerObserver(i64),
    /// `GetPlayer(a)->IsHuman()`.
    PlayerIsHuman(i64),
    /// `dynamic_cast<EEComputerPlayer*>(GetPlayer(a)) != NULL`.
    PlayerIsComputer(i64),
    /// `GetArea(a)`: -1 for none, else bit 0 `IsUnset()`, bit 1 `IsOffMap()`.
    AreaState(i64),
    /// `GetArea(a)->GetCenterTile()`, packed (x low, y high).
    AreaCenter(i64),
    /// `GetScenarioObject(a) != NULL ? Evaluate(false) : -1`.
    ObjectEvaluate(i64),
    /// `!mIsShowingDialog && GetNumMessages() == 0` (the manager's).
    DialogIdle,
    /// Unit class `a`'s tests for the favourite units (`EE_SCENARIO_CLASS_*` bits; 0 for no class).
    Class(i64),
    /// `GetScenarioObject(a)->PickUnitType()`.
    ObjectPick(i64),
    /// The map tile (a, b): -1 for none, else its height's bits.
    TileHeight(i64, i64),
    /// `CreateUnits()` (create.rs over its own host).
    CreateUnits,
    /// Unit a: `Kill(b, false, false)`, then off the map `GetPlayer()->KillUnit(unit, false)`.
    Kill(i64, i64),
    /// Unit a: `ClearGoals(b)`.
    ClearGoals(i64, i64),
    /// Unit a: `ClearGoalQueue(b)`.
    ClearQueue(i64, i64),
    /// Unit a: `StartAction(b)`, then its class's `ActionChanged(unit)`.
    Action(i64, i64),
    /// Unit a: `SetIsDeletable(b)`.
    SetDeletable(i64, i64),
    /// Unit a: `SetDisabled(b, 0)`.
    SetDisabled(i64, i64),
    /// Unit a: `SetIsCommandable(b)`.
    SetCommandable(i64, i64),
    /// `EEConvertUnit(unit a, b, 0)`.
    Convert(i64, i64),
    /// Unit a: whether its yaw is at least a degree from `b` (an `f32`'s bits).
    FaceTest(i64, i64),
    /// Unit a: turned to yaw `b` at once (transformation, ground).
    FaceSet(i64, i64),
    /// Unit a: a turn goal to yaw `b`.
    FaceGoal(i64, i64),
    /// Unit a's stats take the effect's new name.
    RenameUnit(i64),
    /// Player a's upgrade of class b's unit type takes the effect's new name.
    RenameClass(i64, i64),
    /// The main game form's group panel refreshed.
    RefreshPanel,
    /// Unit a: explores (a new active group).
    StanceExplore(i64),
    /// Unit a (and a gate's second and fourth parts): locked (b 1) or unlocked.
    Lock(i64, i64),
    /// Unit a: patrols its nearest town.
    StanceTownPatrol(i64),
    /// Unit a: `mBehavior = EEUnitBehavior::sTable[b]`.
    Behavior(i64, i64),
    /// `EEChangeUnit(c, d, unit a (none for -1), e, 0, false, f)`: c the attribute, d the percent flag, e the amount,
    /// f the mode.
    ChangeUnit(i64, i64, i64, i64, i64),
    /// Player a: `SetGameResult(b ? 1 : 2)`, `RemovePlayerFromGame(b, a)`.
    PlayerResult(i64, i64),
    /// Player a's `mComputerPlayer->SetActive(b)`.
    ComputerSetActive(i64, i64),
    /// `SetDiplomaticStance(a, b, c)`.
    SetStance(i64, i64, i64),
    /// Player a: `NoticeTargetPlayer(GetPlayer(b), false)`.
    NoticeTarget(i64, i64),
    /// `PostFadeIn(3000)` (a 1) or `PostFadeOut(3000)`.
    Fade(i64),
    /// Player a: the effect's technology added (made available; past the epochs researched, with its media).
    TechAdd(i64),
    /// Player a: the effect's technology made obsolete (its unit class's queued production replaced).
    TechRemove(i64),
    /// `AddV134Effect(*this)` (a pending effect).
    AddPending,
    /// Player a: `mSeesAll = b`, the mini map redrawn for the current player.
    SeesAll(i64, i64),
    /// Player a: b civilization points, the builder button blinking, the trumpets.
    CivPoints(i64, i64),
    /// Unit a's tile, or its container's: packed, -1 when the tile is NULL.
    FlareUnitTile(i64),
    /// Player a: a mini map flare at tile (b, c).
    Flare(i64, i64, i64),
    /// Trigger a: b 0 `mConditionStartTime`, 1 `mIsOn`, 2 `mHasFired` = c.
    TriggerSet(i64, i64, i64),
    /// The effect's sound file played once.
    PlaySound,
    /// The media text a (hints, instructions, history) cleared (b 1) or extended by the description; trumpets, blinking.
    ChangeText(i64, i64),
    /// The effect's message with its tags expanded, kept for the dialogue or chat.
    ExpandMessage,
    /// The current player's dialogue message (a the cinematic flag) queued.
    Dialogue(i64),
    /// `DisplayMessage` of the run's empty media text (another player's dialogue).
    DisplayEmpty,
    /// The chat log's entry for the expanded message over the effect's duration.
    ChatLog,
    /// A message box with the expanded message.
    ChatBox,
    /// `SetTimeOfDay(a's f32)`.
    SetTimeOfDay(i64),
    /// `gPhysics->mTimeOfDayRuns = a`.
    TimeOfDayRuns(i64),
    /// Calamity class `a` kept for the run: whether there is one.
    CalClass(i64),
    /// `GetCalamityType(a, type)`: the type, -1 when it answers false.
    CalType(i64),
    /// The kept class's `CanCastAt(NULL, the run's point, a, b, true, unit c or NULL for -1) == 0`.
    CalCanCast(i64, i64, i64),
    /// `CreateGlobalCalamity(a, 0, 0)`.
    CalGlobal(i64),
    /// `CreateLocationCalamity(a, -1, b, c, 0)`.
    CalLocation(i64, i64, i64),
    /// `CreateUnitCalamity(a, -1, b, 0)`.
    CalUnit(i64, i64),
    /// Try casting calamity a on unit handle b, returning whether the attempt was allowed.
    CalTryUnit(i64, i64),
    /// `EEGraphicEffect::Get(a)` kept and loaded: -1 for none, else `EE_SCENARIO_GFX_*` bits of its kind.
    GfxBegin(i64),
    /// The kept effect as weather over tiles (a: a pointer to x, y `i32` pairs, b their count).
    GfxWeather(i64, i64, i64),
    /// The kept effect placed at tile (a, b) (its height; 0 on water).
    GfxPlaced(i64, i64),
    /// The kept effect between units a and b.
    GfxBetween(i64, i64),
    /// The kept effect on unit a.
    GfxUnit(i64),
    /// The kept effect unloaded.
    GfxEnd,
    /// `StartCinematic()`.
    StartCinematic,
    /// `SetGameSpeed(a's f32)`.
    SetGameSpeed(i64),
    /// `EndCinematic()`.
    EndCinematic,
    /// `SetTimedEffectHasRun(this, false)`.
    TimedNotRun,
    /// The environment manager's `SetEnabled(a)` (when there is one).
    Weather(i64),
    /// Computer player a's toggle b (`kSMAIToggle*`) set to c.
    AiToggle(i32, AiToggle, bool),
    /// Computer player, preferred domain and unit type.
    AiFavorite(i32, Favorite, u32),
    /// Apply one Set AI Variable write for a computer player.
    AiStore(i32, crate::scenario::aivar::EeScenarioAiWrite),
    /// A copy of the effect for player value a as a pending effect.
    AddPendingPlayer(i64),
    /// `ResetPath()`.
    CameraReset,
    /// `mTurnYaw = 0`.
    CameraTurnReset,
    /// Set camera mode 3 and apply the zoom level.
    CameraZoom(f32),
    /// A path key at unit a over b ms.
    CameraKey(i64, i32),
    /// `StartPath()`.
    CameraStart,
    /// Stage a camera point. The flag selects the start point when true, the end point otherwise.
    CameraPoint(bool, f32, f32, f32),
    /// `SetMode(3)`.
    CameraMode,
    /// End and start unit ids (-1 for absent), tracking flags in the same
    /// order, duration and zoom level.
    CameraMove(i64, i64, [bool; 2], i32, f32),
    /// Unit a: detached from its player's AI, enabled, commandable, deletable as its class.
    TaskPrepare(i64),
    /// A new active group of player a, in its pending groups: the run's group.
    GroupNew(i64),
    /// Unit a joins the group (an idle aircraft refuelled and rearmed first).
    GroupAddTasked(i64),
    /// Unit a's complex unit joins the group.
    GroupAdd(i64),
    /// The group's unit count.
    GroupCount,
    /// The group's unit a's id.
    GroupUnit(i64),
    /// The group's first unit's id, -1 for none.
    GroupFirst,
    /// The group's `KeepMobileUnits()`.
    GroupKeepMobile,
    /// Whether the group's citizen or fishing boat can gather from unit a.
    GroupCanGather(i64),
    /// The group gathers from unit a.
    GroupGather(i64),
    /// The group attacks unit a.
    GroupAttack(i64),
    /// `EECanHeal(unit a, unit b)`.
    CanHeal(i64, i64),
    /// Unit a heals unit b.
    Heal(i64, i64),
    /// The load list cleared.
    LoadClear,
    /// Unit a appended to the load list.
    LoadPush(i64),
    /// The load list's count.
    LoadCount,
    /// The load list's entry a's id.
    LoadAt(i64),
    /// The run's goal: unit b's load goal of kind a (0 garrison, 1 transport) given the load list (1), or a new one
    /// (0: its current goal was one, the list added to it).
    LoadGoal(i64, i64),
    /// The run's goal's `IsLoadGarrisonValid()`.
    GoalValid,
    /// Unit a: `ClearGoals(0)`, the run's goal set, `StartAction(b)`, `ActionChanged`.
    SetGoal(i64, i64),
    /// Unit a: `ClearGoals(0)`, a clone of the run's goal set, `StartAction(b)`, `ActionChanged`.
    SetGoalClone(i64, i64),
    /// The run's goal deleted.
    GoalDelete,
    /// The load list = the group's units but transport a, filtered by the transport (the refused into the rejected).
    LoadFilter(i64),
    /// The run's goal's `GetLoadUnitTile()`, packed.
    GoalLoadTile,
    /// The rejected units' count.
    RejectedCount,
    /// The group finished, the rejected units its members, moving to tile (a, b).
    RejectedMove(i64, i64),
    /// The group's `SpreadAroundTile(a, b)`.
    GroupSpread(i64, i64),
    /// Unit a repairs unit b (`OrderRepair`, idle).
    Repair(i64, i64),
    /// The group drops its resources off at unit a.
    GroupDropoff(i64),
    /// Player a's acknowledgement of the group's first unit, played for the local player.
    Acknowledge(i64),
    /// The group patrols path point a's patrol group.
    GroupPatrolPoint(i64),
    /// The group patrols between its first unit's tile and (b, c)'s f32s for player a (d: only when that tile is on the
    /// map).
    GroupPatrolTo(i64, i64, i64, i64),
    /// Aircraft a in a container: both goal queues cleared, a move to (b, c)'s f32s queued in each (d: normal).
    AirQueue(i64, i64, i64, i64),
    /// Unit a: a move to (b, c)'s f32s (d: normal) set, taking off (e 1: only outside a container).
    LocationGoal(i64, i64, i64, i64, i64),
    /// The group moves to (a, b)'s f32s (c: normal).
    GroupMove(i64, i64, i64),
    /// Player a's available technologies of calamity b, kept for the run (the node ids appended to the run's list).
    CalNodes(i64, i64),
    /// Calamity class a kept for the run: its target kind, -1 for no class.
    CalTargetKind(i64),
    /// The kept class as a unit calamity: `IsValidTarget(unit a, unit b)` (0 when it is none).
    CalValidTarget(i64, i64),
    /// The kept class as a location calamity: `IsValidLocation(unit a, b, c)` (0 when it is none).
    CalValidLocation(i64, i64, i64),
    /// Unit a casts the first kept technology of player d's whose node holds its type at unit b (-1: none) or tile
    /// (c, e).
    Cast(i64, i64, i64, i64, i64),
    /// Unit a taken off the map (the Task-Area effect with an unset area).
    AreaTakeOffMap(i64),
    /// Off-map unit a placed in the task area (the object's area check pointed at it for the placement).
    AreaPlace(i64),
    /// Unit a unloads at tile (b, c)'s f32s when it is a loaded transport that can, else moves there.
    Unload(i64, i64, i64),
    /// `gWorld.UpdateActiveUnits()`.
    UpdateActive,
    /// The placement's location = (a, b)'s f32s.
    AreaLocation(i64, i64),
    /// `gPhysics->GetRandom(a, b)` (both inclusive; the physics stream).
    CuRandom(i64, i64),
    /// The context unit's value `a` (`EE_SCENARIO_CU_*`; floats as their bits).
    CuValue(i64),
    /// The context unit's value `a` set to `b` (`EE_SCENARIO_CU_*`, the writable ones; the C++ statement of each).
    CuSet(i64, i64),
    /// Whether player a has an upgrade of unit type b (`GetUpgrade(b) != NULL`; 1/0).
    CaUpgrade(i64, i64),
    /// Player a's upgrade of type b: attribute c's current value (a `long`, a `float`'s bits, the animal AI flag).
    CaValue(i64, i64, i64),
    /// Player a's upgrade of type b: attribute c's class base as the percent reads it (a `float`'s bits).
    CaBase(i64, i64, i64),
    /// Player a's upgrade of type b: attribute c set to d (a `long` or a `float`'s bits; the range and velocity through
    /// their setters, the line of sight between its units' sight off and on, the animal AI flag into the herds too).
    CaSet(i64, i64, i64, i64),
    /// `AddV134Effect` of the Unit-Attribute effect for player a's upgrade of type b: attribute c, percent d, amount e,
    /// mode f.
    CaPending(i64, i64, i64, i64, i64, i64),
    /// TEST ONLY: the SMCU record (kind 1) for player a (-1 none), type b (-1 no upgrade), attribute c (the percent flag
    /// in bit 32), amount d, mode e, the seed before f.
    CaCapture(i64, i64, i64, i64, i64, i64),
    /// `SMEUnit(a)->GetPlayer()->DetachUnitFromAI(SMEUnit(a)->GetComplexUnit())`.
    Detach(i64),
    /// `inRun->mGroup = new EEActiveGroup(SMEPlayer(a))`.
    GroupCreate(i64),
    /// `SMEPlayer(a)->mPendingGroups.push_back(inRun->mGroup)`.
    GroupPend(i64),
    /// `SMEComplex(a)->GetComplexUnit() != NULL`.
    HasComplex(i64),
    /// `SMEComplex(a)->GetComplexUnit()->SetFlightTime(SMEComplex(a)->GetStats()->mFlightTime)`.
    ApplyRefuel(i64),
    /// `SMEComplex(a)->GetComplexUnit()->SetAmmunition(SMEComplex(a)->GetUnitClass()->mAmmunition)`.
    ApplyRearm(i64),
    /// `inRun->mFound[0] = theGroup->FindUnitWithFlags(kUnitKindCitizen)`, `[1]` the naval citizen's; `inRun->mFound[a]
    /// != NULL`; `inRun->mFound[a]->CanGather(SMEUnit(b), SMEUnit(b)->GetTileX(), SMEUnit(b)->GetTileY(), true, false)`.
    GroupFind,
    FoundCanGather(i64, i64),
    /// `theGroup->SpreadAroundTile(SMEUnit(a)->GetTileX(), SMEUnit(a)->GetTileY())`.
    GroupSpreadAtUnit(i64),
    /// `theGroup->SpreadAroundUnit(SMEUnit(a), SMEUnit(a)->GetTileX(), SMEUnit(a)->GetTileY())`.
    GroupSpreadAround(i64),
    /// `theGroup->ClearGoal()`.
    GroupClearGoal,
    /// The group's goal (`inRun->mGroupGoal`): `NewGather(SMEUnit(a), NULL, true)`, `NewAttackUnit(theGroup->GetFirstUnit(),
    /// SMEUnit(a), true, false)`, `NewGather(NULL, SMEUnit(a)->GetComplexUnit(), true)`, `NewLocation(GE2DPoint((float)(long)a,
    /// (float)(long)b), true, true, false, 0, false, 0)`, `NewPatrol(SMEUnit(a)->GetComplexUnit()->mPatrolGroup,
    /// SMEUnit(a)->GetComplexUnit(), true)`, `NewPatrol(true)`, `NewLocation(GE2DPoint(f(a), f(b)), true, c != 0, false, 0,
    /// false, 0)`, `NewExplore(true)`, `NewPatrol(inRun->mPatrol, inRun->mPatrolTarget, true)`.
    GoalGather(i64),
    GoalAttack(i64),
    GoalDropoff(i64),
    GoalTile(i64, i64),
    GoalPatrolPoint(i64),
    GoalPatrolNew,
    GoalMove(i64, i64, i64),
    GoalExplore,
    GoalTownPatrol,
    /// `theGroup->SetGoal(inRun->mGroupGoal, false)`, `theGroup->mAction = a`, `theGroup->Plan()` (`SMEGroupGoal`).
    GroupSetGoal,
    GroupAction(i64),
    GroupPlan,
    /// A unit's goal (`inRun->mUnitGoal`): `NewHealUnit(SMEComplex(a), true)`, `NewLocation(GE2DPoint(f(a), f(b)), true,
    /// c != 0, false, 0, false, 0)`, `NewCastCalamity(SMEComplex(a), SMEUnitOrNull(b), c, d, inRun->mCalamities[e],
    /// true)`, `NewUnloadTransport(SMEComplex(a), (long)f(b), (long)f(c), true)`, `NewLocation(f(a), f(b), 0, true, true,
    /// false, 0, false, 0)`, `NewLocation(&GE3DPoint(SMEComplex(a)'s location), true, true, true, f(b), false, false)`.
    UgoalHeal(i64),
    UgoalLocation(i64, i64, i64),
    UgoalCast(i64, i64, i64, i64, i64),
    UgoalUnload(i64, i64, i64),
    UgoalPoint(i64, i64),
    UgoalFace(i64, i64),
    /// `SMEComplex(a)->SetGoal(inRun->mUnitGoal, 0, 0)`; `inRun->mUnitGoal->CanUnloadAtDestination()`; `delete
    /// inRun->mUnitGoal`.
    UnitSetGoal(i64),
    UgoalCanUnload,
    UgoalDelete,
    /// `SMEComplex(a)->GetGoal()->mKind`.
    GoalKind(i64),
    /// `inRun->mGoal = EELoadGarrisonGoalCast(SMEComplex(a)->GetGoal())`, the transport's, `inRun->mGoal->AddLoadUnits(
    /// inRun->mLoad)`, `inRun->mGoal = EEUGRust::NewLoad(a, SMEComplex(b), inRun->mLoad, true)`.
    GoalCastGarrison(i64),
    GoalCastTransport(i64),
    GoalAddLoad,
    GoalNewLoad(i64, i64),
    /// `SMEComplex(a)->SetGoal(inRun->mGoal, 0, 0)` and with `inRun->mGoal->Clone()`.
    SetRunGoal(i64),
    SetRunGoalClone(i64),
    /// `theGroup->GetUnit(a) != SMEUnit(b)`; `inRun->mLoad.push_back(theGroup->GetUnit(a))`; the target's class's
    /// `FilterLoadable(&inRun->mLoad, SMEUnit(a)->GetComplexUnit(), &inRun->mRejected)`.
    GroupUnitIsNot(i64, i64),
    LoadPushGroupUnit(i64),
    FilterLoadable(i64),
    /// `theGroup->Finish()`, `theGroup->AddMember(inRun->mRejected[a], true)`.
    GroupFinish,
    GroupAddRejected(i64),
    /// `SMEComplex(a)->OrderRepair(SMEUnit(b))`.
    OrderRepair(i64, i64),
    /// `EEPlayForLocalPlayer(SMEPlayer(a), theGroup->GetFirstUnit()->GetStats()->GetAcknowledgeSound(-1))`.
    ApplyAcknowledge(i64),
    /// The group's first unit's `GetTileX()`, `GetTileY()`; `ee_units_pg_add_point` of the group goal's patrol group at
    /// the first unit's tile (`a` the kind) and at `f(b)`, `f(c)`; the first unit's player's `AddPatrolGroup` of it.
    FirstTileX,
    FirstTileY,
    PatrolAddFirst(i64),
    PatrolAdd(i64, i64, i64),
    FirstAddPatrol,
    /// `SMEComplex(a)->QueueGoal(EEUGRust::NewLocation(GE2DPoint(f(b), f(c)), true, d != 0, false, 0, false, 0), e)`;
    /// `SMEComplex(a)->mGoalQueues[b].AddTime(c)`.
    QueueLocation(i64, i64, i64, i64, i64),
    QueueAddTime(i64, i64, i64),
    /// The calamity nodes: `inRun->mCalamities.clear()`, `SMEPlayer(a)->GetTechTree()->GetNodeIDs(inRun->mNodeIDs)`,
    /// `inRun->mNodeIDs.size()`, node `b`'s `mData->mCalamity`, its `GetIsAvailable()`, `inRun->mCalamities.push_back(
    /// inRun->mNodeIDs[a])`, `inRun->mCalamities.size()`, whether `SMEPlayer(b)->GetTechTree()->Get(mCalamities[c])`
    /// contains `SMEComplex(a)`'s class's type.
    CalClear,
    NodeIds(i64),
    NodeCount,
    NodeCalamity(i64, i64),
    ApplyNodeAvailable(i64, i64),
    CalPush(i64),
    CalCount,
    CalContains(i64, i64, i64),
    /// `inRun->mCalamity != NULL`, its `GetTargetKind()`, `IsValidTarget(SMEComplex(a), SMEUnit(b))`,
    /// `IsValidLocation(SMEComplex(a), b, c)`.
    CalHas,
    CalKind,
    CalIsValidTarget(i64, i64),
    CalIsValidLocation(i64, i64, i64),
    /// `inRun->mPlace = GE2DPoint(f(a), f(b))`.
    PlaceSet(i64, i64),
    /// An area's `GetArea(a) != NULL`, `IsUnset()`, `IsOffMap()`; an object's `!= NULL`, `Evaluate(false)`.
    AreaExists(i64),
    AreaUnset(i64),
    AreaOffMap(i64),
    ObjectExists(i64),
    ApplyObjectEvaluate(i64),
    /// The map tile (a, b): `!= NULL`, `mHeight`'s bits.
    TileExists(i64, i64),
    ApplyTileHeight(i64, i64),
    /// `inRun->mHeld = SMEUnit(a)`; its `Kill(a != 0, false, false)`, `mTileNode != NULL`, `GetPlayer()->KillUnit(it,
    /// false)`.
    Hold(i64),
    HeldKill(i64),
    HeldOnNode,
    HeldPlayerKill,
    /// `SMEComplex(a)`'s location's element (b, c), bits.
    LocationAt(i64, i64, i64),
    /// `inRun->mFace = SMEComplex(a)->mPhysicalModel.GetLocation()`, `inRun->mFace.SetOrientationYPR(f(a), f(b), f(c))`,
    /// `SMEComplex(a)->SetTransformation(inRun->mFace, true)`, `inRun->mFacePoint = GE3DPoint(mFace's x, y, z)`,
    /// `SMEComplex(a)->PlaceOnGround(inRun->mFacePoint)`.
    FaceFromUnit(i64),
    FaceOrient(i64, i64, i64),
    FaceApply(i64),
    FacePoint,
    ApplyPlaceOnGround(i64),
    /// `gUIManager->GetMainGameForm() != NULL`; its `mRefreshGroup = true`.
    MainForm,
    RefreshGroup,
    /// `inRun->mGroup = new EEActiveGroup(SMEComplex(a)->mPlayer)`, `SMEComplex(a)->mPlayer->mPendingGroups.push_back(
    /// inRun->mGroup)` (a stance's group).
    UnitGroupCreate(i64),
    UnitGroupPend(i64),
    /// `theGroup->AddMember(SMEComplex(a), true)`.
    GroupAddComplex(i64),
    /// `SMEComplex(a)->mIsLocked`, `= b != 0`; the gate's second and fourth parts (the `EEComplexUnit*`), a part's
    /// `mIsLocked` (a the part), `= b != 0` (world_views.rs answers the part's two).
    Locked(i64),
    SetLocked(i64, i64),
    GateSecond(i64),
    GateFourth(i64),
    PartLocked(i64),
    PartSetLocked(i64, i64),
    /// `(inRun->mTown = SMEComplex(a)->FindNearestTown()) != NULL`, `(inRun->mPatrol = inRun->mTown->mPatrolGroup) !=
    /// NULL`, `(inRun->mPatrolTarget = ee_units_pg_nearest(inRun->mPatrol, SMEComplex(a)'s tile)) != NULL`.
    TownFind(i64),
    TownPatrol,
    PatrolNearest(i64),
    /// `SMEComplex(a)->mBehavior == EEUnitBehavior::sTable[b]`; `= sTable[b]`.
    BehaviorIs(i64, i64),
    SetBehavior(i64, i64),
    /// `SMEPlayer(a)->SetGameResult(b)`; `gWorld.RemovePlayerFromGame(a != 0, b)`.
    SetGameResult(i64, i64),
    RemovePlayer(i64, i64),
    /// `gGraphics->PostFadeIn(3000)`, `PostFadeOut(3000)`.
    FadeIn,
    FadeOut,
    /// Player `a`'s node of the effect's technology: `mData->mMakesUnit`, `gUnitClassTable[mData->mUnitClass] != NULL`,
    /// `EEReplaceQueuedTechnology(player, that class, 100000)`, `GetTechTree()->MakeObsolete(mTechnology)`.
    TechMakesUnit(i64),
    TechClassExists(i64),
    TechReplaceQueued(i64),
    TechObsolete(i64),
    /// `SMEPlayer(a)->mSeesAll = b != 0`; `SMEPlayer(a) == gWorld.GetPlayer(gWorld.mCurrentPlayer)`;
    /// `gMiniMap->Redraw()`.
    SetSeesAll(i64, i64),
    PlayerIsCurrent(i64),
    MinimapRedraw,
    /// `SMEPlayer(a)->mCivilization.AddPoints(b)`; `EESetCivBuilderButtonBlinking(true)`; the trumpets' sound object
    /// `!= NULL`, its `Play()`.
    CivAdd(i64, i64),
    CivBlink,
    Trumpets,
    TrumpetsPlay,
    /// A unit's raw tile (`mTile != NULL`, `mTileX`, `mTileY`) and its container's.
    UnitOnTile(i64),
    UnitTileX(i64),
    UnitTileY(i64),
    UnitHasComplex(i64),
    UnitInContainer(i64),
    ContainerOnTile(i64),
    ContainerTileX(i64),
    ContainerTileY(i64),
    /// `GetTrigger(a)->mConditionStartTime = b`, `mIsOn = b != 0`, `mHasFired = b != 0`.
    TriggerStart(i64, i64),
    ApplyTriggerOn(i64, i64),
    ApplyTriggerFired(i64, i64),
    /// `inRun->mGraphic = EEGraphicEffect::Get(a)` (its record, `EeDataGraphicEffectFields*`, or null), its
    /// `Load(false)`, its record's `mKind` (a the record: world_views.rs answers it).
    GfxGet(i64),
    GfxLoad,
    GfxKind(i64),
    /// The weather's tiles: `inRun->mTiles.clear()`, `.push_back(U2DPoint<long>(a, b))`,
    /// `gEffectManager->CreateWeatherEffect(inRun->mTiles, inRun->mGraphic, NULL)`.
    TilesClear,
    TilesPush(i64, i64),
    WeatherCreate,
    /// The map tile (a, b)'s `GetHeight()` bits, whether its terrain is deep or shallow water; `inRun->mPoint =
    /// GE3DPoint(f(a), f(b), f(c))`; `gEffectManager->CreatePlacedEffect(inRun->mPoint, inRun->mGraphic, NULL)`.
    TileGetHeight(i64, i64),
    TileWater(i64, i64),
    PointSet(i64, i64, i64),
    PlacedCreate,
    /// `gWorld.mEnvironmentManager != NULL`, its `SetEnabled(a != 0)`.
    EnvExists,
    EnvSet(i64),
    /// Computer player `a`'s toggles `SetActive` .. `SetCanGather` (`n`, n 0..7: active,
    /// cheating, attack, defend, build, explore, ignore others, gather) with `b != 0`.
    AiSetActive(i32, bool),
    AiSetCheating(i32, bool),
    AiSetAttack(i32, bool),
    AiSetDefense(i32, bool),
    AiSetBuilding(i32, bool),
    AiSetExploration(i32, bool),
    AiIgnoreOthers(i32, bool),
    AiSetGathering(i32, bool),
    /// Computer player `a`'s `SetFavoriteAirType(b)`, `SetFavoriteLandType(b)`, `SetFavoriteSeaType(b)`.
    AiFavoriteAir(i32, u32),
    AiFavoriteLand(i32, u32),
    AiFavoriteSea(i32, u32),
    /// `theCamera.SetZoom(f(a))`.
    CameraSetZoom(f32),
    /// `SMEComplex(a)->StartAction(b)`; `SMEComplex(a)->GetUnitClass()->ActionChanged(SMEComplex(a))` (`SMEAction`).
    StartAction(i64, i64),
    ActionChanged(i64),
    GroupFindNaval,
    Found(i64),
    /// Task-Area's placement (`SMETakeOffMap`, `SMEPlaceInArea`) on unit `a` (`SMEUnit(a)->GetComplexUnit()` its complex
    /// unit) and the run's transformation `mT` (`inRun->mTransformation`): the complex class's `IsLandBuilding()`;
    /// `mT = location`; `Set2DPosition(U2DPoint<float>(mT.GetX(), mT.GetY()))`; the unit class's air traffic type and
    /// the complex class's `IsAirBase()`; `ee_units_atc_remove_airport` / `_add_airport` of the player's air traffic;
    /// the local player's selection holds it; `gUserInterface->PostMessage424Once()`; `TakeOffMap()`; the player's
    /// off-map info `!= NULL`, its `mReason = 2`; `mLastMapPosition = GE3DPoint(mT)`.
    LandBuilding(i64),
    TFromUnit(i64),
    Set2DFromT(i64),
    Airport(i64),
    AirportRemove(i64),
    AirportAdd(i64),
    SelectedLocally(i64),
    Post424,
    TakeOffMap(i64),
    OffMapInfo(i64),
    OffMapReason(i64),
    LastMapPosition(i64),
    /// The effect's object's `mInAreaCheck`, `mArea`, `mNearCheck` (`_SET_*`: `= a`); the effect's `mTaskArea`, the task
    /// area's `IsOffMap()`; the object's `FindPlacement(SMEUnit(a)'s class's type, inRun->mPlace, true)`; `mT.SetX(f(a))`,
    /// `SetY`, `mMatrix[2][3] = f(a)`, `mT.GetX()`, `GetY()`; the complex unit's `mU0DC` x and y; `inRun->mPlace`'s x and
    /// y; `GetTile((long)mPlace.x, (long)mPlace.y) != NULL`, its `GetHeight()`; the unit class's air
    /// domain, the complex unit's location's z, the class's `GetCruiseAltitude()`; the ground transformation
    /// `inRun->mGround`'s `MakeIdentity()` and `SetPosition(GE3DPoint(mT))`; the class's `mPitchesWithTerrain` /
    /// `mRollsWithTerrain`, `inRun->mPitch = gWorld.mMap->GetTerrainPitch(inRun->mGround)` / `mRoll = GetTerrainRoll`;
    /// `mT.SetOrientationYPR(UMArcTan2(location (1, 0), (0, 0)), inRun->mPitch, inRun->mRoll)`; `mContainer == NULL`,
    /// `SetTransformation(mT, true)`, `mContainer->UnloadCargoByID(mUnitID, mT)`; the class's `GetTileSize()`;
    /// `mPhysicalModel.SetLocation(mT)`; the class's category, the complex unit's `mFlightTime` and `mHomeBase != NULL`.
    ObjInAreaCheck,
    ObjArea,
    ObjNearCheck,
    ObjSetInAreaCheck(i64),
    ObjSetArea(i64),
    ObjSetNearCheck(i64),
    TaskAreaOffMap,
    TaskFindPlacement(i64),
    TSetX(i64),
    TSetY(i64),
    TSetZ(i64),
    TX,
    U0DcX(i64),
    U0DcY(i64),
    PlaceX,
    PlaceY,
    UnitAir(i64),
    UnitZ(i64),
    Cruise(i64),
    GroundIdentity,
    GroundPosition,
    Pitches(i64),
    Rolls(i64),
    TerrainPitch,
    TerrainRoll,
    TOrientHeading(i64),
    ContainerNull(i64),
    ApplyTApply(i64),
    UnloadCargo(i64),
    TileSize(i64),
    TSetLocation(i64),
    Category(i64),
    FlightTime(i64),
    HomeBase(i64),
    /// Modify Tech Tree's add (`SMETechAdd`) for player `a` and the effect's technology `t`: `t`, `EEEpochCount()`, the
    /// tree's `mEndEpoch`, `ResetEpochRange(mStartEpoch, t)`, node `t`'s `MakeAvailable()`, `mEpoch = 0`, `mObsoleteEpoch
    /// = EEEpochCount()`, `SetScenEditorObsoleted(false, false)`, `SetObsolete(false, false)`, `NeedsUnitMedia() == true
    /// && !mIsUnitMediaLoaded`, the player's `SetUnitClassMedia(its class, 0x7f)`, `mIsUnitMediaLoaded = true`,
    /// `mData->mKind`, the tree's `mEpochsBeforeWonders = 0`, `Research(t, NULL)`.
    EffectTech,
    EpochCount,
    TreeEndEpoch(i64),
    TreeResetRange(i64),
    TechMakeAvailable(i64),
    TechEpochZero(i64),
    TechObsoleteEpoch(i64),
    TechScenObsoleted(i64),
    TechSetObsolete(i64),
    TechNeedsMedia(i64),
    TechLoadMedia(i64),
    TechMediaLoaded(i64),
    ApplyTechKind(i64),
    TreeWondersZero(i64),
    TechResearch(i64),
    /// Set Favorite Units' class tests (`SMEClassValue`, class `a`): `EEUnitClassCount()`, `gUnitClassTable[a] !=
    /// NULL`, its air and sea domains, `GetIsProjectile()`, `IsLandBuilding()`, `GetAttack() > 0`, `GetMaxVelocity() >
    /// 0`, `FliesOver()`, `GetCategory()`.
    ClassCount,
    ClassExists(i64),
    ClassAir(i64),
    ClassSea(i64),
    ClassProjectile(i64),
    ClassLandBuilding(i64),
    ClassAttacks(i64),
    ClassMoves(i64),
    ClassFliesOver(i64),
    ClassCategory(i64),
    TY,
    EffectTaskArea,
    /// Create Units' unit (`EESMCreateUnit`; the context a plain `EESMHostContext`, `L` its `*mLocation`; a class `c` and
    /// a unit `u` are handles the earlier statements answered): `gUnitClassTable[a]`, the class of the object's unit
    /// `a`, the object's `FindPlacement(a, L, true)`, the player's node of the class's technology `!= NULL`, its
    /// `mData->mKind`, `L`'s x and y (bits), `L = GE2DPoint(f(a), f(b))`, `ee_units_uu_plan_wall` at `L` into the
    /// context's wall pieces, the first piece, their `clear()`, the class's `IsLandBuilding()`, `CreateUnit((long)L.x,
    /// (long)L.y, player, false, NULL)`; the unit's `mTileNode != NULL`, `SetBuilt(1, 0, 1)`, its class's air domain,
    /// the refuel and rearm, `gWorld.mMap->mSize`, the context's transformation from the unit's location, its
    /// `SetOrientationYPR(f(a), 0, 0)`, `SetTransformation(it, true)`, the stats' power, `SetPower`, the player's
    /// `AddPendingUnits(false, true)`, `gWorld.FlushQueuedPlacements()`, `PlaceUnitOnGround(u)`, the object's
    /// `mHasAttributeCheck`, `EEChangeUnit(the object's attribute, ..., u, ...)`, `mCreated->push_back(its id)`, the
    /// creation sound `!= NULL`, the unit's player is the local one, the sound's `Play`.
    CreationClass(i64),
    ObjectUnitClass(i64),
    FindPlacement(i64),
    CreationTechNode(i64, i64),
    CreationTechKind(i64, i64),
    LocationX,
    LocationY,
    LocationSet(i64, i64),
    PlanWall(i64, i64),
    PiecesFirst,
    PiecesClear,
    IsLandBuilding(i64),
    Create(i64, i64),
    OnNode(i64),
    SetBuilt(i64),
    Air(i64),
    CreationRefuel(i64),
    CreationRearm(i64),
    MapSize,
    TFrom(i64),
    TOrient(i64),
    CreationTApply(i64),
    ComplexPower(i64),
    SetPower(i64),
    Pending(i64),
    Flush,
    CreationPlaceOnGround(i64),
    AttributeCheck,
    CreationChangeUnit(i64),
    PushCreated(i64),
    Sound(i64),
    SoundLocal(i64),
    CreationSoundPlay(i64),
    /// `SMEPlayer(a0)`; player a0's `GetUpgrade(a1)`; upgrade a0 as its `EeUnitsUnitClassUpgradeFields*`; its
    /// `mUnitClass`; class a0 as its `EeUnitsUnitClassFields*`; player a0's `mPlayerID`.
    Player(i64),
    Upgrade(i64, i64),
    UpgradeFields(i64),
    AttributeClass(i64),
    ClassFields(i64),
    PlayerId(i64),
    /// TEST ONLY: `EESMCaptureUnitChange(1, the 7 longs at a0, NULL, player a1, upgrade a2, (unsigned int)a3)`.
    Capture(i64, i64, i64, i64, i64, i64),
    /// `new EESMEffect`, effect a0 as its `EeScenarioEffectFields*`, `gWorld.mScenarioManager->AddV134Effect(*a0)`,
    /// `delete` a0.
    EffectNew,
    AttributeEffectFields(i64),
    EffectAdd(i64),
    EffectFree(i64),
    /// Upgrade a0's `SetRange(float a1)`, `SetMaxVelocity(float a1)`.
    SetRange(i64, i64),
    SetVelocity(i64, i64),
    /// Player a0's `mFirstUnit`; unit a0's `mNext`, `mComplexUnit != NULL`, `mUnitClass`, `mComplexUnit->SightOffHere()`,
    /// `SightOnHere()`.
    AttributeFirstUnit(i64),
    AttributeNextUnit(i64),
    AttributeUnitComplex(i64),
    UnitClass(i64),
    SightOff(i64),
    SightOn(i64),
    /// Update a computer player's next attack time to the current game time.
    AiNextAttackNow(i32),
    /// Player a0's tech node a1 (`GetTechTree()->Get(a1)`); node a0's `mData->mMakesUnit`, `mIsResearched`,
    /// `mIsResearched = a1 != 0`, `GetIsAvailable()`.
    ReadTechNode(i64, i64),
    NodeMakesUnit(i64),
    NodeResearched(i64),
    NodeSetResearched(i64, i64),
    ReadNodeAvailable(i64),
    /// The manager's `GetScenarioObject(a0)`, `FindObjectByID(a0)`; object a0's `Evaluate(0)`, `mHasAttributeCheck`,
    /// `mUnits.size()`, `GetUnitAt(a1)`, `GetAttribute()`, `GetIsAttributePercent()`, `GetUnitAttribute(a1, a2 != 0,
    /// unit a3, 0, 0)`.
    Object(i64),
    FindObject(i64),
    ReadObjectEvaluate(i64),
    ObjectHasAttributeCheck(i64),
    ObjectUnitCount(i64),
    ObjectUnitAt(i64, i64),
    ObjectAttribute(i64),
    ObjectAttributePercent(i64),
    ObjectUnitAttribute(i64, i64, i64, i64),
    /// First unit id as an unsigned value, or -1 for an empty object.
    ObjectFirstUnit(i64),
    /// `gWorld.GetUnit(a0)`; unit a0's `mUnitClass->GetUnitType()`.
    ReadUnit(i64),
    UnitType(i64),
    /// The manager's `GetTrigger(a0)`; trigger a0's `mHasFired`, `mIsOn`.
    Trigger(i64),
    ReadTriggerFired(i64),
    ReadTriggerOn(i64),
    /// The manager's `GetCondition(a0)`, `FindConditionByID(a0)`; condition a0's `Evaluate()`, `mType`, `mPlayer`,
    /// `mAttribute`.
    Condition(i64),
    FindCondition(i64),
    ConditionEvaluate(i64),
    ConditionType(i64),
    ConditionPlayer(i64),
    ConditionAttribute(i64),
    /// Effect a0's `Copy(*the context's effect)`.
    EffectCopy(i64),
    /// The context's effect as its `EeScenarioEffectFields*`.
    TextEffectFields,
    /// Player a0's `mEvents.AddEvent(U2DPoint<long>(a1, a2), 3, a0, -1, true)`.
    TextFlare(i64, i64, i64),
    /// `EELoadSound("Sounds\\" + SMESoundPath() + the effect's mFileName, 0x31, *a0, *a1, 0)` (a0, a1 `unsigned
    /// long*`), `gSoundManager->RegisterOneShotSound(a0, a1)`.
    SoundLoad,
    SoundRegister(i64, i64),
    /// `EEUISCIFormManager::Get()`; the media strings' section a0 emptied, or appended `"\n"` and the effect's
    /// `mDescription`; `EESoundObject::Get(a0)`, its `Play()`; form a0's `SetBlinking(true)`.
    SciForm,
    SectionClear(i64),
    SectionAppend(i64),
    SoundObject(i64),
    SoundPlay(i64),
    FormBlink(i64),
    /// `new EESMDialogMessage`; message a0's `mText += the run's mText`, `mDuration`, `mIsCinematic`, `mUnitType`,
    /// `mScrollSpeed`, `mUnitID` = a1, `mSound = SMESoundPath() + the effect's mFileName`; the manager's
    /// `AddMessage(*a0)`; `delete` a0; unit a0's `mUnitID`.
    MsgNew,
    MsgText(i64),
    MsgDuration(i64, i64),
    MsgCinematic(i64, i64),
    MsgUnitType(i64, i64),
    MsgScroll(i64, i64),
    MsgUnitId(i64, i64),
    MsgSound(i64),
    MsgAdd(i64),
    MsgFree(i64),
    UnitId(i64),
    /// `gUserInterface->AddChatLogEntry(GEColor(), UWideString(), the run's mText, a0, 1)`; the chat text (a copy of
    /// the run's `mText`); `gUIManager->DisplayMessage(it, 1, NULL, NULL, true)`.
    TextChatLog(i64),
    ChatText,
    TextChatBox,
    /// The run's `mCalamity = GetCalamityClass(a0)` (`!= NULL`); `GetCalamityType(a0, *a1)` (a1 a `long*`); the run's
    /// `mCalamity->GetTargetKind()`.
    TextCalClass(i64),
    TextCalType(i64),
    TextCalTargetKind,
    /// Stage a key on this run. The following edits use the returned slot
    /// until the completed key is copied into the camera path and released.
    KeyNew,
    KeyOffset(usize),
    KeyFocus(usize, usize),
    KeyTurn(usize, usize),
    KeyWait(usize, f32),
    KeyChanged(usize, bool),
    KeyRate(usize, f32),
    KeyAdd(usize),
    KeyFree(usize),
    /// Change Unit's, on the context's unit: the empty unit list (the C++'s local) cleared; `QueueGoal(EEUGRust::
    /// NewLoad(kGoalLoadGarrison, it, the list, false), 0)`; `StartAction(a0)`; its class's `ActionChanged(it)`;
    /// `Kill(0, 0, 0)`; `SetResourceAmount(0)`; its player's `UnitTaken(it, false)`, `KillUnit(it, false)`.
    CuUnitsClear,
    CuQueueGarrison,
    CuStartAction(i64),
    CuActionChanged,
    CuKill,
    CuResourceZero,
    CuTaken,
    CuKillUnit,
    /// `gWorld.GetUnit((uint32_t)a0)`; unit a0's `GetHitPoints()`, `mUnitClass->mIsTree`, `mComplexUnit != NULL`,
    /// `mComplexUnit->mPreviousPart != NULL`.
    ObjectUnit(i64),
    UnitHitPoints(i64),
    UnitIsTree(i64),
    ObjectUnitComplex(i64),
    UnitCarried(i64),
    /// `gWorld.mPlayers[a0]`; player a0's `mActiveGroup->Contains(unit a1's mComplexUnit)`, `mViewedUnit == unit a1`,
    /// `mFirstUnit`; unit a0's `mNext`.
    PlayerSlot(i64),
    GroupContains(i64, i64),
    ViewedUnit(i64, i64),
    FirstPlayerUnit(i64),
    ObjectNextUnit(i64),
    /// The context's `mCursor`, its `mCursor = a0`, `SMChainUnit(a0)`.
    Cursor,
    SetCursor(i64),
    ChainUnit(i64),
    /// The manager's `GetArea(a0)`; area a0's `ContainsUnit(unit a1)`.
    Area(i64),
    AreaContainsUnit(i64, i64),
    /// `gWorld.mMap->GetTile(a0, a1)`; tile a0's `mTerrainType`.
    Tile(i64, i64),
    TileTerrain(i64),
    /// The bits of `EEGetFootprintDistance(unit a0 as complex, a1, a2, the longs at a3, a4)`; unit a0's
    /// `GetNearestFootprintTile(unit a1, the longs at a2, a3)`.
    FootprintDistance(i64, i64, i64),
    NearestTile(i64, i64),
    /// Previous position of the context's complex unit.
    PreviousX,
    PreviousY,
    /// The context unit's complex unit's `mUnitVariables[a0]`; the bits of its `mPhysicalModel.GetScale()`.
    UnitVariable(i64),
    UnitScale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EeScenarioWorldRoute {
    ChangeUnit,
    Class,
    Read,
    Text,
    Object,
    Create,
    Atom,
    Run,
}

pub(crate) fn route(op: WorldOp) -> EeScenarioWorldRoute {
    use EeScenarioWorldRoute as R;
    use WorldOp::*;
    match op {
        Unit(..)
        | CurrentPlayer
        | InCinematic
        | PlayerObserver(..)
        | PlayerIsHuman(..)
        | PlayerIsComputer(..)
        | AreaState(..)
        | AreaCenter(..)
        | ObjectEvaluate(..)
        | DialogIdle
        | Class(..)
        | ObjectPick(..)
        | TileHeight(..)
        | CreateUnits
        | Kill(..)
        | ClearGoals(..)
        | ClearQueue(..)
        | Action(..)
        | SetDeletable(..)
        | SetDisabled(..)
        | SetCommandable(..)
        | Convert(..)
        | FaceTest(..)
        | FaceSet(..)
        | FaceGoal(..)
        | RenameUnit(..)
        | RenameClass(..)
        | RefreshPanel
        | StanceExplore(..)
        | Lock(..)
        | StanceTownPatrol(..)
        | Behavior(..)
        | ChangeUnit(..)
        | PlayerResult(..)
        | ComputerSetActive(..)
        | SetStance(..)
        | NoticeTarget(..)
        | Fade(..)
        | TechAdd(..)
        | TechRemove(..)
        | AddPending
        | SeesAll(..)
        | CivPoints(..)
        | FlareUnitTile(..)
        | Flare(..)
        | TriggerSet(..)
        | PlaySound
        | ChangeText(..)
        | ExpandMessage
        | Dialogue(..)
        | DisplayEmpty
        | ChatLog
        | ChatBox
        | SetTimeOfDay(..)
        | TimeOfDayRuns(..)
        | CalClass(..)
        | CalType(..)
        | CalCanCast(..)
        | CalGlobal(..)
        | CalLocation(..)
        | CalUnit(..)
        | CalTryUnit(..)
        | GfxBegin(..)
        | GfxWeather(..)
        | GfxPlaced(..)
        | GfxBetween(..)
        | GfxUnit(..)
        | GfxEnd
        | StartCinematic
        | SetGameSpeed(..)
        | EndCinematic
        | TimedNotRun
        | Weather(..)
        | AiToggle(..)
        | AiFavorite(..)
        | AiStore(..)
        | AddPendingPlayer(..)
        | CameraReset
        | CameraTurnReset
        | CameraZoom(..)
        | CameraKey(..)
        | CameraStart
        | CameraPoint(..)
        | CameraMode
        | CameraMove(..)
        | TaskPrepare(..)
        | GroupNew(..)
        | GroupAddTasked(..)
        | GroupAdd(..)
        | GroupCount
        | GroupUnit(..)
        | GroupFirst
        | GroupKeepMobile
        | GroupCanGather(..)
        | GroupGather(..)
        | GroupAttack(..)
        | CanHeal(..)
        | Heal(..)
        | LoadClear
        | LoadPush(..)
        | LoadCount
        | LoadAt(..)
        | LoadGoal(..)
        | GoalValid
        | SetGoal(..)
        | SetGoalClone(..)
        | GoalDelete
        | LoadFilter(..)
        | GoalLoadTile
        | RejectedCount
        | RejectedMove(..)
        | GroupSpread(..)
        | Repair(..)
        | GroupDropoff(..)
        | Acknowledge(..)
        | GroupPatrolPoint(..)
        | GroupPatrolTo(..)
        | AirQueue(..)
        | LocationGoal(..)
        | GroupMove(..)
        | CalNodes(..)
        | CalTargetKind(..)
        | CalValidTarget(..)
        | CalValidLocation(..)
        | Cast(..)
        | AreaTakeOffMap(..)
        | AreaPlace(..)
        | Unload(..)
        | UpdateActive
        | AreaLocation(..)
        | CaUpgrade(..)
        | CaValue(..)
        | CaBase(..)
        | CaSet(..)
        | CaPending(..)
        | CaCapture(..) => R::Run,
        CuRandom(..) | CuValue(..) | CuSet(..) => R::ChangeUnit,
        Detach(..)
        | GroupCreate(..)
        | GroupPend(..)
        | HasComplex(..)
        | ApplyRefuel(..)
        | ApplyRearm(..)
        | GroupFind
        | FoundCanGather(..)
        | GroupSpreadAtUnit(..)
        | GroupSpreadAround(..)
        | GroupClearGoal
        | GoalGather(..)
        | GoalAttack(..)
        | GoalDropoff(..)
        | GoalTile(..)
        | GoalPatrolPoint(..)
        | GoalPatrolNew
        | GoalMove(..)
        | GoalExplore
        | GoalTownPatrol
        | GroupSetGoal
        | GroupAction(..)
        | GroupPlan
        | UgoalHeal(..)
        | UgoalLocation(..)
        | UgoalCast(..)
        | UgoalUnload(..)
        | UgoalPoint(..)
        | UgoalFace(..)
        | UnitSetGoal(..)
        | UgoalCanUnload
        | UgoalDelete
        | GoalKind(..)
        | GoalCastGarrison(..)
        | GoalCastTransport(..)
        | GoalAddLoad
        | GoalNewLoad(..)
        | SetRunGoal(..)
        | SetRunGoalClone(..)
        | GroupUnitIsNot(..)
        | LoadPushGroupUnit(..)
        | FilterLoadable(..)
        | GroupFinish
        | GroupAddRejected(..)
        | OrderRepair(..)
        | ApplyAcknowledge(..)
        | FirstTileX
        | FirstTileY
        | PatrolAddFirst(..)
        | PatrolAdd(..)
        | FirstAddPatrol
        | QueueLocation(..)
        | QueueAddTime(..)
        | CalClear
        | NodeIds(..)
        | NodeCount
        | NodeCalamity(..)
        | ApplyNodeAvailable(..)
        | CalPush(..)
        | CalCount
        | CalContains(..)
        | CalHas
        | CalKind
        | CalIsValidTarget(..)
        | CalIsValidLocation(..)
        | PlaceSet(..)
        | AreaExists(..)
        | AreaUnset(..)
        | AreaOffMap(..)
        | ObjectExists(..)
        | ApplyObjectEvaluate(..)
        | TileExists(..)
        | ApplyTileHeight(..)
        | Hold(..)
        | HeldKill(..)
        | HeldOnNode
        | HeldPlayerKill
        | LocationAt(..)
        | FaceFromUnit(..)
        | FaceOrient(..)
        | FaceApply(..)
        | FacePoint
        | ApplyPlaceOnGround(..)
        | MainForm
        | RefreshGroup
        | UnitGroupCreate(..)
        | UnitGroupPend(..)
        | GroupAddComplex(..)
        | Locked(..)
        | SetLocked(..)
        | GateSecond(..)
        | GateFourth(..)
        | PartLocked(..)
        | PartSetLocked(..)
        | TownFind(..)
        | TownPatrol
        | PatrolNearest(..)
        | BehaviorIs(..)
        | SetBehavior(..)
        | SetGameResult(..)
        | RemovePlayer(..)
        | FadeIn
        | FadeOut
        | TechMakesUnit(..)
        | TechClassExists(..)
        | TechReplaceQueued(..)
        | TechObsolete(..)
        | SetSeesAll(..)
        | PlayerIsCurrent(..)
        | MinimapRedraw
        | CivAdd(..)
        | CivBlink
        | Trumpets
        | TrumpetsPlay
        | UnitOnTile(..)
        | UnitTileX(..)
        | UnitTileY(..)
        | UnitHasComplex(..)
        | UnitInContainer(..)
        | ContainerOnTile(..)
        | ContainerTileX(..)
        | ContainerTileY(..)
        | TriggerStart(..)
        | ApplyTriggerOn(..)
        | ApplyTriggerFired(..)
        | GfxGet(..)
        | GfxLoad
        | GfxKind(..)
        | TilesClear
        | TilesPush(..)
        | WeatherCreate
        | TileGetHeight(..)
        | TileWater(..)
        | PointSet(..)
        | PlacedCreate
        | EnvExists
        | EnvSet(..)
        | AiSetActive(..)
        | AiSetCheating(..)
        | AiSetAttack(..)
        | AiSetDefense(..)
        | AiSetBuilding(..)
        | AiSetExploration(..)
        | AiIgnoreOthers(..)
        | AiSetGathering(..)
        | AiFavoriteAir(..)
        | AiFavoriteLand(..)
        | AiFavoriteSea(..)
        | CameraSetZoom(..)
        | StartAction(..)
        | ActionChanged(..)
        | GroupFindNaval
        | Found(..)
        | LandBuilding(..)
        | TFromUnit(..)
        | Set2DFromT(..)
        | Airport(..)
        | AirportRemove(..)
        | AirportAdd(..)
        | SelectedLocally(..)
        | Post424
        | TakeOffMap(..)
        | OffMapInfo(..)
        | OffMapReason(..)
        | LastMapPosition(..)
        | ObjInAreaCheck
        | ObjArea
        | ObjNearCheck
        | ObjSetInAreaCheck(..)
        | ObjSetArea(..)
        | ObjSetNearCheck(..)
        | TaskAreaOffMap
        | TaskFindPlacement(..)
        | TSetX(..)
        | TSetY(..)
        | TSetZ(..)
        | TX
        | U0DcX(..)
        | U0DcY(..)
        | PlaceX
        | PlaceY
        | UnitAir(..)
        | UnitZ(..)
        | Cruise(..)
        | GroundIdentity
        | GroundPosition
        | Pitches(..)
        | Rolls(..)
        | TerrainPitch
        | TerrainRoll
        | TOrientHeading(..)
        | ContainerNull(..)
        | ApplyTApply(..)
        | UnloadCargo(..)
        | TileSize(..)
        | TSetLocation(..)
        | Category(..)
        | FlightTime(..)
        | HomeBase(..)
        | EffectTech
        | EpochCount
        | TreeEndEpoch(..)
        | TreeResetRange(..)
        | TechMakeAvailable(..)
        | TechEpochZero(..)
        | TechObsoleteEpoch(..)
        | TechScenObsoleted(..)
        | TechSetObsolete(..)
        | TechNeedsMedia(..)
        | TechLoadMedia(..)
        | TechMediaLoaded(..)
        | ApplyTechKind(..)
        | TreeWondersZero(..)
        | TechResearch(..)
        | ClassCount
        | ClassExists(..)
        | ClassAir(..)
        | ClassSea(..)
        | ClassProjectile(..)
        | ClassLandBuilding(..)
        | ClassAttacks(..)
        | ClassMoves(..)
        | ClassFliesOver(..)
        | ClassCategory(..)
        | TY
        | EffectTaskArea => R::Atom,
        CreationClass(..)
        | ObjectUnitClass(..)
        | FindPlacement(..)
        | CreationTechNode(..)
        | CreationTechKind(..)
        | LocationX
        | LocationY
        | LocationSet(..)
        | PlanWall(..)
        | PiecesFirst
        | PiecesClear
        | IsLandBuilding(..)
        | Create(..)
        | OnNode(..)
        | SetBuilt(..)
        | Air(..)
        | CreationRefuel(..)
        | CreationRearm(..)
        | MapSize
        | TFrom(..)
        | TOrient(..)
        | CreationTApply(..)
        | ComplexPower(..)
        | SetPower(..)
        | Pending(..)
        | Flush
        | CreationPlaceOnGround(..)
        | AttributeCheck
        | CreationChangeUnit(..)
        | PushCreated(..)
        | Sound(..)
        | SoundLocal(..)
        | CreationSoundPlay(..) => R::Create,
        Player(..)
        | Upgrade(..)
        | UpgradeFields(..)
        | AttributeClass(..)
        | ClassFields(..)
        | PlayerId(..)
        | Capture(..)
        | EffectNew
        | AttributeEffectFields(..)
        | EffectAdd(..)
        | EffectFree(..)
        | SetRange(..)
        | SetVelocity(..)
        | AttributeFirstUnit(..)
        | AttributeNextUnit(..)
        | AttributeUnitComplex(..)
        | UnitClass(..)
        | SightOff(..)
        | SightOn(..)
        | AiNextAttackNow(..) => R::Class,
        ReadTechNode(..)
        | NodeMakesUnit(..)
        | NodeResearched(..)
        | NodeSetResearched(..)
        | ReadNodeAvailable(..)
        | Object(..)
        | FindObject(..)
        | ReadObjectEvaluate(..)
        | ObjectHasAttributeCheck(..)
        | ObjectUnitCount(..)
        | ObjectUnitAt(..)
        | ObjectAttribute(..)
        | ObjectAttributePercent(..)
        | ObjectUnitAttribute(..)
        | ObjectFirstUnit(..)
        | ReadUnit(..)
        | UnitType(..)
        | Trigger(..)
        | ReadTriggerFired(..)
        | ReadTriggerOn(..)
        | Condition(..)
        | FindCondition(..)
        | ConditionEvaluate(..)
        | ConditionType(..)
        | ConditionPlayer(..)
        | ConditionAttribute(..)
        | EffectCopy(..) => R::Read,
        TextEffectFields | TextFlare(..) | SoundLoad | SoundRegister(..) | SciForm | SectionClear(..)
        | SectionAppend(..) | SoundObject(..) | SoundPlay(..) | FormBlink(..) | MsgNew | MsgText(..)
        | MsgDuration(..) | MsgCinematic(..) | MsgUnitType(..) | MsgScroll(..) | MsgUnitId(..) | MsgSound(..)
        | MsgAdd(..) | MsgFree(..) | UnitId(..) | TextChatLog(..) | ChatText | TextChatBox | TextCalClass(..)
        | TextCalType(..) | TextCalTargetKind | KeyNew | KeyOffset(..) | KeyFocus(..) | KeyTurn(..) | KeyWait(..)
        | KeyChanged(..) | KeyRate(..) | KeyAdd(..) | KeyFree(..) | CuUnitsClear | CuQueueGarrison
        | CuStartAction(..) | CuActionChanged | CuKill | CuResourceZero | CuTaken | CuKillUnit => R::Text,
        ObjectUnit(..)
        | UnitHitPoints(..)
        | UnitIsTree(..)
        | ObjectUnitComplex(..)
        | UnitCarried(..)
        | PlayerSlot(..)
        | GroupContains(..)
        | ViewedUnit(..)
        | FirstPlayerUnit(..)
        | ObjectNextUnit(..)
        | Cursor
        | SetCursor(..)
        | ChainUnit(..)
        | Area(..)
        | AreaContainsUnit(..)
        | Tile(..)
        | TileTerrain(..)
        | FootprintDistance(..)
        | NearestTile(..)
        | PreviousX
        | PreviousY
        | UnitVariable(..)
        | UnitScale => R::Object,
    }
}

/// A float's bits as the scenario channels carry them (the low 32 bits).
pub fn ee_scenario_f32_bits(value: f32) -> i64 {
    value.to_bits() as i64
}

/// The float whose bits are the low 32 bits of `bits`.
pub fn ee_scenario_bits_f32(bits: i64) -> f32 {
    f32::from_bits(bits as u32)
}

/// Two longs as one value: `x` in the low 32 bits, `y` in the high (the reads' points; area.rs unpack).
pub fn ee_scenario_pack_xy(x: i32, y: i32) -> i64 {
    (x as u32 as i64) | (((y as u32) as u64) << 32) as i64
}

#[cfg(test)]
mod tests {
    use super::EeScenarioWorldRoute as R;
    use super::*;

    #[test]
    fn routes_preserve_the_original_channel_boundaries() {
        assert_eq!(route(WorldOp::CreateUnits), R::Run);
        assert_eq!(route(WorldOp::CameraMove(0, 0, [false; 2], 0, 0.0)), R::Run);
        assert_eq!(route(WorldOp::CuRandom(0, 0)), R::ChangeUnit);
        assert_eq!(route(WorldOp::CuSet(0, 0)), R::ChangeUnit);
        assert_eq!(route(WorldOp::Player(0)), R::Class);
        assert_eq!(route(WorldOp::AiNextAttackNow(0)), R::Class);
        assert_eq!(route(WorldOp::ReadTechNode(0, 0)), R::Read);
        assert_eq!(route(WorldOp::EffectCopy(0)), R::Read);
        assert_eq!(route(WorldOp::TextEffectFields), R::Text);
        assert_eq!(route(WorldOp::CuKillUnit), R::Text);
        assert_eq!(route(WorldOp::ObjectUnit(0)), R::Object);
        assert_eq!(route(WorldOp::UnitScale), R::Object);
        assert_eq!(route(WorldOp::CreationClass(0)), R::Create);
        assert_eq!(route(WorldOp::CreationSoundPlay(0)), R::Create);
        assert_eq!(route(WorldOp::Detach(0)), R::Atom);
    }

    #[test]
    fn float_bits_round_trip() {
        assert_eq!(ee_scenario_f32_bits(1.0), 0x3f80_0000);
        assert_eq!(ee_scenario_f32_bits(-0.0), 0x8000_0000);
        assert_eq!(ee_scenario_bits_f32(0x3f80_0000), 1.0);
        // the high bits are ignored, as the C++'s (uint32_t) casts did
        assert_eq!(ee_scenario_bits_f32(0x1234_5678_4000_0000), 2.0);
        assert!(ee_scenario_bits_f32(ee_scenario_f32_bits(f32::NAN)).is_nan());
    }

    #[test]
    fn pack_puts_x_low_and_y_high() {
        assert_eq!(ee_scenario_pack_xy(3, 4), 0x4_0000_0003);
        assert_eq!(ee_scenario_pack_xy(-1, 0), 0xffff_ffff);
        assert_eq!(ee_scenario_pack_xy(0, -1), 0xffff_ffff_0000_0000u64 as i64);
    }
}

/// Reconstruct the original call log only for replay comparisons. Gameplay
/// works directly with the operation above and never encodes its arguments.
#[cfg(test)]
mod trace {
    use super::WorldOp;
    /// Encoding in the original trace. The live path never packs a float or
    /// player handle into a generic slot.
    pub(super) trait TraceValue {
        fn trace_value(self) -> i64;
    }
    impl TraceValue for i64 {
        fn trace_value(self) -> i64 {
            self
        }
    }
    impl TraceValue for u64 {
        fn trace_value(self) -> i64 {
            self as i64
        }
    }
    impl TraceValue for usize {
        fn trace_value(self) -> i64 {
            self as i64
        }
    }
    impl TraceValue for i32 {
        fn trace_value(self) -> i64 {
            i64::from(self)
        }
    }
    impl TraceValue for u32 {
        fn trace_value(self) -> i64 {
            i64::from(self)
        }
    }
    impl TraceValue for bool {
        fn trace_value(self) -> i64 {
            i64::from(self)
        }
    }
    impl TraceValue for f32 {
        fn trace_value(self) -> i64 {
            i64::from(self.to_bits())
        }
    }

    impl TraceValue for crate::scenario::effect::EffectUnitField {
        fn trace_value(self) -> i64 {
            match self {
                Self::Exists => 0,
                Self::Complex => 1,
                Self::HitPoints => 2,
                Self::Damaged => 3,
                Self::TileX => 4,
                Self::TileY => 5,
                Self::OnTile => 6,
                Self::Player => 7,
                Self::PlayerIndex => 8,
                Self::Type => 9,
                Self::Category => 10,
                Self::Command => 11,
                Self::Disabled => 12,
                Self::Commandable => 13,
                Self::ClassDeletable => 14,
                Self::Wall => 15,
                Self::HasGoal => 16,
                Self::Turns => 17,
                Self::Tree => 18,
                Self::Id => 19,
                Self::Container => 20,
                Self::ContainerType => 21,
                Self::Air => 22,
                Self::LandBuilding => 23,
                Self::Transport => 24,
                Self::DropSite => 25,
                Self::Garrison => 26,
                Self::Detached => 27,
                Self::Cargo => 28,
            }
        }
    }
    impl TraceValue for super::AiToggle {
        fn trace_value(self) -> i64 {
            match self {
                Self::Active => 0,
                Self::Cheating => 1,
                Self::Attack => 2,
                Self::Defense => 3,
                Self::Building => 4,
                Self::Exploration => 5,
                Self::IgnoreOthers => 6,
                Self::Gathering => 7,
            }
        }
    }
    impl TraceValue for super::Favorite {
        fn trace_value(self) -> i64 {
            match self {
                Self::Air => 0,
                Self::Land => 1,
                Self::Sea => 2,
            }
        }
    }
    impl TraceValue for [bool; 2] {
        fn trace_value(self) -> i64 {
            i64::from(self[0]) | (i64::from(self[1]) << 1)
        }
    }
    macro_rules! trace_ids {
        ( $( $name:ident $(($($value:ident),+))? = $id:literal, )+ ) => {
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub(crate) enum Trace { AiFields, AiStore, $($name,)+ }
            impl std::fmt::Display for Trace {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    let id = match self { Self::AiFields => 764, Self::AiStore => 84, $(Self::$name => $id,)+ };
                    write!(f, "{id}")
                }
            }
            impl WorldOp {
                pub(crate) fn trace(self) -> (Trace, [i64; 6]) {
                    match self {
                        Self::AiStore(player, write) => (Trace::AiStore, [
                            player.trace_value(), write.kind.trace_value(), write.field.trace_value(),
                            write.long_value.trace_value(), write.float_value.trace_value(), 0,
                        ]),
                        $(Self::$name $(($($value),+))? => {
                            let mut args = [0; 6];
                            let used: &[i64] = &[$($($value.trace_value()),+)?];
                            args[..used.len()].copy_from_slice(used);
                            (Trace::$name, args)
                        },)+
                    }
                }
            }
        };
    }
    trace_ids! {
        Unit(v0,v1) = 0,
        CurrentPlayer = 1,
        InCinematic = 2,
        PlayerObserver(v0) = 3,
        PlayerIsHuman(v0) = 4,
        PlayerIsComputer(v0) = 5,
        AreaState(v0) = 6,
        AreaCenter(v0) = 7,
        ObjectEvaluate(v0) = 8,
        DialogIdle = 9,
        Class(v0) = 10,
        ObjectPick(v0) = 11,
        TileHeight(v0,v1) = 12,
        CreateUnits = 20,
        Kill(v0,v1) = 21,
        ClearGoals(v0,v1) = 22,
        ClearQueue(v0,v1) = 23,
        Action(v0,v1) = 24,
        SetDeletable(v0,v1) = 25,
        SetDisabled(v0,v1) = 26,
        SetCommandable(v0,v1) = 27,
        Convert(v0,v1) = 28,
        FaceTest(v0,v1) = 29,
        FaceSet(v0,v1) = 30,
        FaceGoal(v0,v1) = 31,
        RenameUnit(v0) = 32,
        RenameClass(v0,v1) = 33,
        RefreshPanel = 34,
        StanceExplore(v0) = 35,
        Lock(v0,v1) = 36,
        StanceTownPatrol(v0) = 37,
        Behavior(v0,v1) = 38,
        ChangeUnit(v0,v1,v2,v3,v4) = 39,
        PlayerResult(v0,v1) = 42,
        ComputerSetActive(v0,v1) = 43,
        SetStance(v0,v1,v2) = 44,
        NoticeTarget(v0,v1) = 45,
        Fade(v0) = 46,
        TechAdd(v0) = 47,
        TechRemove(v0) = 48,
        AddPending = 49,
        SeesAll(v0,v1) = 50,
        CivPoints(v0,v1) = 51,
        FlareUnitTile(v0) = 52,
        Flare(v0,v1,v2) = 53,
        TriggerSet(v0,v1,v2) = 54,
        PlaySound = 55,
        ChangeText(v0,v1) = 56,
        ExpandMessage = 57,
        Dialogue(v0) = 58,
        DisplayEmpty = 59,
        ChatLog = 60,
        ChatBox = 61,
        SetTimeOfDay(v0) = 62,
        TimeOfDayRuns(v0) = 63,
        CalClass(v0) = 64,
        CalType(v0) = 65,
        CalCanCast(v0,v1,v2) = 66,
        CalGlobal(v0) = 67,
        CalLocation(v0,v1,v2) = 68,
        CalUnit(v0,v1) = 69,
        CalTryUnit(v0,v1) = 70,
        GfxBegin(v0) = 71,
        GfxWeather(v0,v1,v2) = 72,
        GfxPlaced(v0,v1) = 73,
        GfxBetween(v0,v1) = 74,
        GfxUnit(v0) = 75,
        GfxEnd = 76,
        StartCinematic = 77,
        SetGameSpeed(v0) = 78,
        EndCinematic = 79,
        TimedNotRun = 80,
        Weather(v0) = 81,
        AiToggle(v0,v1,v2) = 82,
        AiFavorite(v0,v1,v2) = 83,
        AddPendingPlayer(v0) = 85,
        CameraReset = 86,
        CameraTurnReset = 87,
        CameraZoom(v0) = 88,
        CameraKey(v0,v1) = 89,
        CameraStart = 90,
        CameraPoint(v0,v1,v2,v3) = 91,
        CameraMode = 92,
        CameraMove(v0,v1,v2,v3,v4) = 93,
        TaskPrepare(v0) = 140,
        GroupNew(v0) = 141,
        GroupAddTasked(v0) = 142,
        GroupAdd(v0) = 143,
        GroupCount = 144,
        GroupUnit(v0) = 145,
        GroupFirst = 146,
        GroupKeepMobile = 147,
        GroupCanGather(v0) = 148,
        GroupGather(v0) = 149,
        GroupAttack(v0) = 150,
        CanHeal(v0,v1) = 151,
        Heal(v0,v1) = 152,
        LoadClear = 153,
        LoadPush(v0) = 154,
        LoadCount = 155,
        LoadAt(v0) = 156,
        LoadGoal(v0,v1) = 157,
        GoalValid = 158,
        SetGoal(v0,v1) = 159,
        SetGoalClone(v0,v1) = 160,
        GoalDelete = 161,
        LoadFilter(v0) = 162,
        GoalLoadTile = 163,
        RejectedCount = 164,
        RejectedMove(v0,v1) = 165,
        GroupSpread(v0,v1) = 166,
        Repair(v0,v1) = 167,
        GroupDropoff(v0) = 168,
        Acknowledge(v0) = 169,
        GroupPatrolPoint(v0) = 170,
        GroupPatrolTo(v0,v1,v2,v3) = 171,
        AirQueue(v0,v1,v2,v3) = 172,
        LocationGoal(v0,v1,v2,v3,v4) = 173,
        GroupMove(v0,v1,v2) = 174,
        CalNodes(v0,v1) = 175,
        CalTargetKind(v0) = 176,
        CalValidTarget(v0,v1) = 177,
        CalValidLocation(v0,v1,v2) = 178,
        Cast(v0,v1,v2,v3,v4) = 179,
        AreaTakeOffMap(v0) = 180,
        AreaPlace(v0) = 181,
        Unload(v0,v1,v2) = 182,
        UpdateActive = 183,
        AreaLocation(v0,v1) = 184,
        CuRandom(v0,v1) = 190,
        CuValue(v0) = 191,
        CuSet(v0,v1) = 192,
        CaUpgrade(v0,v1) = 193,
        CaValue(v0,v1,v2) = 194,
        CaBase(v0,v1,v2) = 195,
        CaSet(v0,v1,v2,v3) = 196,
        CaPending(v0,v1,v2,v3,v4,v5) = 197,
        CaCapture(v0,v1,v2,v3,v4,v5) = 198,
        Detach(v0) = 400,
        GroupCreate(v0) = 401,
        GroupPend(v0) = 402,
        HasComplex(v0) = 403,
        ApplyRefuel(v0) = 404,
        ApplyRearm(v0) = 405,
        GroupFind = 406,
        FoundCanGather(v0,v1) = 407,
        GroupSpreadAtUnit(v0) = 408,
        GroupSpreadAround(v0) = 409,
        GroupClearGoal = 410,
        GoalGather(v0) = 411,
        GoalAttack(v0) = 412,
        GoalDropoff(v0) = 413,
        GoalTile(v0,v1) = 414,
        GoalPatrolPoint(v0) = 415,
        GoalPatrolNew = 416,
        GoalMove(v0,v1,v2) = 417,
        GoalExplore = 418,
        GoalTownPatrol = 419,
        GroupSetGoal = 420,
        GroupAction(v0) = 421,
        GroupPlan = 422,
        UgoalHeal(v0) = 423,
        UgoalLocation(v0,v1,v2) = 424,
        UgoalCast(v0,v1,v2,v3,v4) = 425,
        UgoalUnload(v0,v1,v2) = 426,
        UgoalPoint(v0,v1) = 427,
        UgoalFace(v0,v1) = 428,
        UnitSetGoal(v0) = 429,
        UgoalCanUnload = 430,
        UgoalDelete = 431,
        GoalKind(v0) = 432,
        GoalCastGarrison(v0) = 433,
        GoalCastTransport(v0) = 434,
        GoalAddLoad = 435,
        GoalNewLoad(v0,v1) = 436,
        SetRunGoal(v0) = 437,
        SetRunGoalClone(v0) = 438,
        GroupUnitIsNot(v0,v1) = 439,
        LoadPushGroupUnit(v0) = 440,
        FilterLoadable(v0) = 441,
        GroupFinish = 442,
        GroupAddRejected(v0) = 443,
        OrderRepair(v0,v1) = 444,
        ApplyAcknowledge(v0) = 445,
        FirstTileX = 446,
        FirstTileY = 447,
        PatrolAddFirst(v0) = 448,
        PatrolAdd(v0,v1,v2) = 449,
        FirstAddPatrol = 450,
        QueueLocation(v0,v1,v2,v3,v4) = 451,
        QueueAddTime(v0,v1,v2) = 452,
        CalClear = 453,
        NodeIds(v0) = 454,
        NodeCount = 455,
        NodeCalamity(v0,v1) = 456,
        ApplyNodeAvailable(v0,v1) = 457,
        CalPush(v0) = 458,
        CalCount = 459,
        CalContains(v0,v1,v2) = 460,
        CalHas = 461,
        CalKind = 462,
        CalIsValidTarget(v0,v1) = 463,
        CalIsValidLocation(v0,v1,v2) = 464,
        PlaceSet(v0,v1) = 465,
        AreaExists(v0) = 466,
        AreaUnset(v0) = 467,
        AreaOffMap(v0) = 468,
        ObjectExists(v0) = 469,
        ApplyObjectEvaluate(v0) = 470,
        TileExists(v0,v1) = 471,
        ApplyTileHeight(v0,v1) = 472,
        Hold(v0) = 473,
        HeldKill(v0) = 474,
        HeldOnNode = 475,
        HeldPlayerKill = 476,
        LocationAt(v0,v1,v2) = 477,
        FaceFromUnit(v0) = 479,
        FaceOrient(v0,v1,v2) = 480,
        FaceApply(v0) = 481,
        FacePoint = 482,
        ApplyPlaceOnGround(v0) = 483,
        MainForm = 484,
        RefreshGroup = 485,
        UnitGroupCreate(v0) = 486,
        UnitGroupPend(v0) = 487,
        GroupAddComplex(v0) = 488,
        Locked(v0) = 489,
        SetLocked(v0,v1) = 490,
        GateSecond(v0) = 491,
        GateFourth(v0) = 492,
        PartLocked(v0) = 493,
        PartSetLocked(v0,v1) = 494,
        TownFind(v0) = 495,
        TownPatrol = 496,
        PatrolNearest(v0) = 497,
        BehaviorIs(v0,v1) = 498,
        SetBehavior(v0,v1) = 499,
        SetGameResult(v0,v1) = 500,
        RemovePlayer(v0,v1) = 501,
        FadeIn = 502,
        FadeOut = 503,
        TechMakesUnit(v0) = 504,
        TechClassExists(v0) = 505,
        TechReplaceQueued(v0) = 506,
        TechObsolete(v0) = 507,
        SetSeesAll(v0,v1) = 508,
        PlayerIsCurrent(v0) = 509,
        MinimapRedraw = 510,
        CivAdd(v0,v1) = 511,
        CivBlink = 512,
        Trumpets = 513,
        TrumpetsPlay = 514,
        UnitOnTile(v0) = 515,
        UnitTileX(v0) = 516,
        UnitTileY(v0) = 517,
        UnitHasComplex(v0) = 518,
        UnitInContainer(v0) = 519,
        ContainerOnTile(v0) = 520,
        ContainerTileX(v0) = 521,
        ContainerTileY(v0) = 522,
        TriggerStart(v0,v1) = 523,
        ApplyTriggerOn(v0,v1) = 524,
        ApplyTriggerFired(v0,v1) = 525,
        GfxGet(v0) = 534,
        GfxLoad = 535,
        GfxKind(v0) = 536,
        TilesClear = 537,
        TilesPush(v0,v1) = 538,
        WeatherCreate = 539,
        TileGetHeight(v0,v1) = 540,
        TileWater(v0,v1) = 541,
        PointSet(v0,v1,v2) = 542,
        PlacedCreate = 543,
        EnvExists = 544,
        EnvSet(v0) = 545,
        AiSetActive(v0,v1) = 546,
        AiSetCheating(v0,v1) = 547,
        AiSetAttack(v0,v1) = 548,
        AiSetDefense(v0,v1) = 549,
        AiSetBuilding(v0,v1) = 550,
        AiSetExploration(v0,v1) = 551,
        AiIgnoreOthers(v0,v1) = 552,
        AiSetGathering(v0,v1) = 553,
        AiFavoriteAir(v0,v1) = 554,
        AiFavoriteLand(v0,v1) = 555,
        AiFavoriteSea(v0,v1) = 556,
        CameraSetZoom(v0) = 557,
        StartAction(v0,v1) = 558,
        ActionChanged(v0) = 559,
        GroupFindNaval = 560,
        Found(v0) = 561,
        LandBuilding(v0) = 562,
        TFromUnit(v0) = 563,
        Set2DFromT(v0) = 564,
        Airport(v0) = 565,
        AirportRemove(v0) = 566,
        AirportAdd(v0) = 567,
        SelectedLocally(v0) = 568,
        Post424 = 569,
        TakeOffMap(v0) = 570,
        OffMapInfo(v0) = 571,
        OffMapReason(v0) = 572,
        LastMapPosition(v0) = 573,
        ObjInAreaCheck = 574,
        ObjArea = 575,
        ObjNearCheck = 576,
        ObjSetInAreaCheck(v0) = 577,
        ObjSetArea(v0) = 578,
        ObjSetNearCheck(v0) = 579,
        TaskAreaOffMap = 580,
        TaskFindPlacement(v0) = 581,
        TSetX(v0) = 582,
        TSetY(v0) = 583,
        TSetZ(v0) = 584,
        TX = 585,
        U0DcX(v0) = 586,
        U0DcY(v0) = 587,
        PlaceX = 588,
        PlaceY = 589,
        UnitAir(v0) = 592,
        UnitZ(v0) = 593,
        Cruise(v0) = 594,
        GroundIdentity = 595,
        GroundPosition = 596,
        Pitches(v0) = 597,
        Rolls(v0) = 598,
        TerrainPitch = 599,
        TerrainRoll = 600,
        TOrientHeading(v0) = 601,
        ContainerNull(v0) = 602,
        ApplyTApply(v0) = 603,
        UnloadCargo(v0) = 604,
        TileSize(v0) = 605,
        TSetLocation(v0) = 606,
        Category(v0) = 607,
        FlightTime(v0) = 608,
        HomeBase(v0) = 609,
        EffectTech = 610,
        EpochCount = 611,
        TreeEndEpoch(v0) = 612,
        TreeResetRange(v0) = 613,
        TechMakeAvailable(v0) = 614,
        TechEpochZero(v0) = 615,
        TechObsoleteEpoch(v0) = 616,
        TechScenObsoleted(v0) = 617,
        TechSetObsolete(v0) = 618,
        TechNeedsMedia(v0) = 619,
        TechLoadMedia(v0) = 620,
        TechMediaLoaded(v0) = 621,
        ApplyTechKind(v0) = 622,
        TreeWondersZero(v0) = 623,
        TechResearch(v0) = 624,
        ClassCount = 625,
        ClassExists(v0) = 626,
        ClassAir(v0) = 627,
        ClassSea(v0) = 628,
        ClassProjectile(v0) = 629,
        ClassLandBuilding(v0) = 630,
        ClassAttacks(v0) = 631,
        ClassMoves(v0) = 632,
        ClassFliesOver(v0) = 633,
        ClassCategory(v0) = 634,
        TY = 635,
        EffectTaskArea = 636,
        CreationClass(v0) = 700,
        ObjectUnitClass(v0) = 701,
        FindPlacement(v0) = 702,
        CreationTechNode(v0,v1) = 703,
        CreationTechKind(v0,v1) = 704,
        LocationX = 705,
        LocationY = 706,
        LocationSet(v0,v1) = 707,
        PlanWall(v0,v1) = 708,
        PiecesFirst = 709,
        PiecesClear = 710,
        IsLandBuilding(v0) = 711,
        Create(v0,v1) = 712,
        OnNode(v0) = 713,
        SetBuilt(v0) = 714,
        Air(v0) = 715,
        CreationRefuel(v0) = 716,
        CreationRearm(v0) = 717,
        MapSize = 718,
        TFrom(v0) = 719,
        TOrient(v0) = 720,
        CreationTApply(v0) = 721,
        ComplexPower(v0) = 722,
        SetPower(v0) = 723,
        Pending(v0) = 724,
        Flush = 725,
        CreationPlaceOnGround(v0) = 726,
        AttributeCheck = 727,
        CreationChangeUnit(v0) = 728,
        PushCreated(v0) = 729,
        Sound(v0) = 730,
        SoundLocal(v0) = 731,
        CreationSoundPlay(v0) = 732,
        Player(v0) = 740,
        Upgrade(v0,v1) = 741,
        UpgradeFields(v0) = 742,
        AttributeClass(v0) = 743,
        ClassFields(v0) = 744,
        PlayerId(v0) = 745,
        Capture(v0,v1,v2,v3,v4,v5) = 746,
        EffectNew = 747,
        AttributeEffectFields(v0) = 748,
        EffectAdd(v0) = 749,
        EffectFree(v0) = 750,
        SetRange(v0,v1) = 751,
        SetVelocity(v0,v1) = 752,
        AttributeFirstUnit(v0) = 753,
        AttributeNextUnit(v0) = 754,
        AttributeUnitComplex(v0) = 755,
        UnitClass(v0) = 756,
        SightOff(v0) = 757,
        SightOn(v0) = 758,
        AiNextAttackNow(v0) = 765,
        ReadTechNode(v0,v1) = 770,
        NodeMakesUnit(v0) = 771,
        NodeResearched(v0) = 772,
        NodeSetResearched(v0,v1) = 773,
        ReadNodeAvailable(v0) = 774,
        Object(v0) = 775,
        FindObject(v0) = 776,
        ReadObjectEvaluate(v0) = 777,
        ObjectHasAttributeCheck(v0) = 778,
        ObjectUnitCount(v0) = 779,
        ObjectUnitAt(v0,v1) = 780,
        ObjectAttribute(v0) = 781,
        ObjectAttributePercent(v0) = 782,
        ObjectUnitAttribute(v0,v1,v2,v3) = 783,
        ObjectFirstUnit(v0) = 784,
        ReadUnit(v0) = 788,
        UnitType(v0) = 789,
        Trigger(v0) = 790,
        ReadTriggerFired(v0) = 791,
        ReadTriggerOn(v0) = 792,
        Condition(v0) = 795,
        FindCondition(v0) = 796,
        ConditionEvaluate(v0) = 797,
        ConditionType(v0) = 798,
        ConditionPlayer(v0) = 799,
        ConditionAttribute(v0) = 800,
        EffectCopy(v0) = 801,
        TextEffectFields = 810,
        TextFlare(v0,v1,v2) = 811,
        SoundLoad = 812,
        SoundRegister(v0,v1) = 813,
        SciForm = 814,
        SectionClear(v0) = 815,
        SectionAppend(v0) = 816,
        SoundObject(v0) = 817,
        SoundPlay(v0) = 818,
        FormBlink(v0) = 819,
        MsgNew = 820,
        MsgText(v0) = 821,
        MsgDuration(v0,v1) = 822,
        MsgCinematic(v0,v1) = 823,
        MsgUnitType(v0,v1) = 824,
        MsgScroll(v0,v1) = 825,
        MsgUnitId(v0,v1) = 826,
        MsgSound(v0) = 827,
        MsgAdd(v0) = 828,
        MsgFree(v0) = 829,
        UnitId(v0) = 830,
        TextChatLog(v0) = 831,
        ChatText = 832,
        TextChatBox = 833,
        TextCalClass(v0) = 834,
        TextCalType(v0) = 835,
        TextCalTargetKind = 836,
        KeyNew = 837,
        KeyOffset(v0) = 838,
        KeyFocus(v0,v1) = 839,
        KeyTurn(v0,v1) = 840,
        KeyWait(v0,v1) = 841,
        KeyChanged(v0,v1) = 842,
        KeyRate(v0,v1) = 843,
        KeyAdd(v0) = 844,
        KeyFree(v0) = 845,
        CuUnitsClear = 846,
        CuQueueGarrison = 847,
        CuStartAction(v0) = 848,
        CuActionChanged = 849,
        CuKill = 850,
        CuResourceZero = 851,
        CuTaken = 852,
        CuKillUnit = 853,
        ObjectUnit(v0) = 900,
        UnitHitPoints(v0) = 901,
        UnitIsTree(v0) = 902,
        ObjectUnitComplex(v0) = 903,
        UnitCarried(v0) = 904,
        PlayerSlot(v0) = 905,
        GroupContains(v0,v1) = 906,
        ViewedUnit(v0,v1) = 907,
        FirstPlayerUnit(v0) = 908,
        ObjectNextUnit(v0) = 909,
        Cursor = 910,
        SetCursor(v0) = 911,
        ChainUnit(v0) = 912,
        Area(v0) = 913,
        AreaContainsUnit(v0,v1) = 914,
        Tile(v0,v1) = 915,
        TileTerrain(v0) = 916,
        FootprintDistance(v0,v1,v2) = 917,
        NearestTile(v0,v1) = 918,
        PreviousX = 927,
        PreviousY = 928,
        UnitVariable(v0) = 929,
        UnitScale = 930,

    }
}
#[cfg(test)]
pub(crate) use trace::Trace;
