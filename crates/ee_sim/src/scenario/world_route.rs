//! Scenario world operations and their owners. Trace numbers are for
//! replay assertions only. Dispatch does not depend on declaration order.

use crate::ids::ScenarioMessageId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerChange {
    ResetTimer,
    SetOn(bool),
    SetFired(bool),
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskTarget {
    Unit(u32),
    Tile(i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadKind {
    Garrison,
    Transport,
}

/// A class change as supplied by a scenario, before resolving the upgrade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassChange {
    pub attribute: u32,
    pub percent: bool,
    pub amount: i32,
    pub mode: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WorldOp {
    /// A unit's value (`a` the unit id, `b` the requested property); the unit must exist except for `EXISTS`.
    Unit(u32, crate::scenario::effect::EffectUnitField),
    /// `gWorld.mCurrentPlayer`.
    CurrentPlayer,
    /// `gInCinematic` (the free camera's cinematic flag).
    InCinematic,
    /// `GetPlayer(a)->mObserverMode`.
    PlayerObserver(i32),
    /// `GetPlayer(a)->IsHuman()`.
    PlayerIsHuman(i32),
    /// `GetArea(a)`: -1 for none, else bit 0 `IsUnset()`, bit 1 `IsOffMap()`.
    AreaState(u32),
    /// `GetArea(a)->GetCenterTile()`, packed (x low, y high).
    AreaCenter(u32),
    /// `GetScenarioObject(a) != NULL ? Evaluate(false) : -1`.
    ObjectEvaluate(u32),
    /// `!mIsShowingDialog && GetNumMessages() == 0` (the manager's).
    DialogIdle,
    /// Unit class `a`'s tests for the favourite units (`EE_SCENARIO_CLASS_*` bits; 0 for no class).
    Class(i32),
    /// `GetScenarioObject(a)->PickUnitType()`.
    ObjectPick(u32),
    /// The map tile (a, b): -1 for none, else its height's bits.
    TileHeight(i32, i32),
    /// `CreateUnits()` (create.rs over its own host).
    CreateUnits,
    /// Unit a: `Kill(b, false, false)`, then off the map `GetPlayer()->KillUnit(unit, false)`.
    Kill(u32, bool),
    /// Unit a: `ClearGoals(b)`.
    ClearGoals(u32, u32),
    /// Unit a: `ClearGoalQueue(b)`.
    ClearQueue(u32, u32),
    /// Unit a: `StartAction(b)`, then its class's `ActionChanged(unit)`.
    Action(u32, i32),
    /// Unit a: `SetIsDeletable(b)`.
    SetDeletable(u32, bool),
    /// Unit a: `SetDisabled(b, 0)`.
    SetDisabled(u32, bool),
    /// Unit a: `SetIsCommandable(b)`.
    SetCommandable(u32, bool),
    /// `EEConvertUnit(unit a, b, 0)`.
    Convert(u32, i32),
    /// Whether the requested yaw differs from the unit heading by at least one degree.
    FaceTest(u32, f32),
    /// Unit a: turned to yaw `b` at once (transformation, ground).
    FaceSet(u32, f32),
    /// Unit a: a turn goal to yaw `b`.
    FaceGoal(u32, f32),
    /// Unit a's stats take the effect's new name.
    RenameUnit(u32),
    /// Player a's upgrade of class b's unit type takes the effect's new name.
    RenameClass(i32, u32),
    /// The main game form's group panel refreshed.
    RefreshPanel,
    /// Unit a: explores (a new active group).
    StanceExplore(u32),
    /// Unit a (and a gate's second and fourth parts): locked (b 1) or unlocked.
    Lock(u32, bool),
    /// Unit a: patrols its nearest town.
    StanceTownPatrol(u32),
    /// Unit a: `mBehavior = EEUnitBehavior::sTable[b]`.
    Behavior(u32, usize),
    /// Change a unit by optional id, attribute, percentage flag, amount and mode.
    ChangeUnit(Option<u32>, u32, bool, i32, i32),
    /// Player a: `SetGameResult(b ? 1 : 2)`, `RemovePlayerFromGame(b, a)`.
    PlayerResult(i32, bool),
    /// Player a's `mComputerPlayer->SetActive(b)`.
    ComputerSetActive(i32, bool),
    /// `SetDiplomaticStance(a, b, c)`.
    SetStance(i32, i32, u32),
    /// Player a: `NoticeTargetPlayer(GetPlayer(b), false)`.
    NoticeTarget(i32, i32),
    /// Player a: the effect's technology added (made available; past the epochs researched, with its media).
    TechAdd(i32),
    /// Player a: the effect's technology made obsolete (its unit class's queued production replaced).
    TechRemove(i32),
    /// `AddV134Effect(*this)` (a pending effect).
    AddPending,
    /// Player a: `mSeesAll = b`, the mini map redrawn for the current player.
    SeesAll(i32, bool),
    /// Player a: b civilization points, the builder button blinking, the trumpets.
    CivPoints(i32, u32),
    /// Unit a's tile, or its container's: packed, -1 when the tile is NULL.
    FlareUnitTile(u32),
    /// Player a: a mini map flare at tile (b, c).
    Flare(i32, i32, i32),
    /// Change one field of the indexed trigger.
    TriggerSet(u32, TriggerChange),
    /// The effect's sound file played once.
    PlaySound,
    /// The media text a (hints, instructions, history) cleared (b 1) or extended by the description; trumpets, blinking.
    ChangeText(u32, bool),
    /// The effect's message with its tags expanded, kept for the dialogue or chat.
    ExpandMessage,
    /// The current player's dialogue message (a the cinematic flag) queued.
    Dialogue(bool),
    /// `DisplayMessage` of the run's empty media text (another player's dialogue).
    DisplayEmpty,
    /// The chat log's entry for the expanded message over the effect's duration.
    ChatLog,
    /// A message box with the expanded message.
    ChatBox,
    /// `SetTimeOfDay(a's f32)`.
    SetTimeOfDay(f32),
    /// `gPhysics->mTimeOfDayRuns = a`.
    TimeOfDayRuns(bool),
    /// Calamity class `a` kept for the run: whether there is one.
    CalClass(u32),
    /// `GetCalamityType(a, type)`: the type, -1 when it answers false.
    CalType(u32),
    /// The kept class's `CanCastAt(NULL, the run's point, a, b, true, unit c or NULL for -1) == 0`.
    CalCanCast(i32, i32, Option<u32>),
    /// `CreateGlobalCalamity(a, 0, 0)`.
    CalGlobal(u32),
    /// `CreateLocationCalamity(a, -1, b, c, 0)`.
    CalLocation(u32, i32, i32),
    /// `CreateUnitCalamity(a, -1, b, 0)`.
    CalUnit(u32, u32),
    /// Try casting calamity a on unit handle b, returning whether the attempt was allowed.
    CalTryUnit(u32, u64),
    /// `EEGraphicEffect::Get(a)` kept and loaded: -1 for none, else `EE_SCENARIO_GFX_*` bits of its kind.
    GfxBegin(u32),
    /// The kept effect placed at tile (a, b) (its height; 0 on water).
    GfxPlaced(i32, i32),
    /// The kept effect between units a and b.
    GfxBetween(u32, u32),
    /// The kept effect on unit a.
    GfxUnit(u32),
    /// The kept effect unloaded.
    GfxEnd,
    /// `StartCinematic()`.
    StartCinematic,
    /// `SetGameSpeed(a's f32)`.
    SetGameSpeed(f32),
    /// `EndCinematic()`.
    EndCinematic,
    /// `SetTimedEffectHasRun(this, false)`.
    TimedNotRun,
    /// The environment manager's `SetEnabled(a)` (when there is one).
    Weather(bool),
    /// Computer player a's toggle b (`kSMAIToggle*`) set to c.
    AiToggle(i32, AiToggle, bool),
    /// Computer player, preferred domain and unit type.
    AiFavorite(i32, Favorite, u32),
    /// Apply one Set AI Variable write for a computer player.
    AiStore(i32, crate::scenario::aivar::EeScenarioAiWrite),
    /// A copy of the effect for player value a as a pending effect.
    AddPendingPlayer(u32),
    /// `ResetPath()`.
    CameraReset,
    /// `mTurnYaw = 0`.
    CameraTurnReset,
    /// Set camera mode 3 and apply the zoom level.
    CameraZoom(f32),
    /// A path key at unit a over b ms.
    CameraKey(u32, i32),
    /// `StartPath()`.
    CameraStart,
    /// Stage a camera point. The flag selects the start point when true, the end point otherwise.
    CameraPoint(bool, f32, f32, f32),
    /// `SetMode(3)`.
    CameraMode,
    /// Optional end and start unit ids, tracking flags in the same
    /// order, duration and zoom level.
    CameraMove(Option<u32>, Option<u32>, [bool; 2], i32, f32),
    /// Unit a: detached from its player's AI, enabled, commandable, deletable as its class.
    TaskPrepare(u32),
    /// A new active group of player a, in its pending groups: the run's group.
    GroupNew(u32),
    /// Unit a joins the group (an idle aircraft refuelled and rearmed first).
    GroupAddTasked(u32),
    /// Unit a's complex unit joins the group.
    GroupAdd(u32),
    /// The group's unit count.
    GroupCount,
    /// The group's unit a's id.
    GroupUnit(i32),
    /// The group's first unit's id, -1 for none.
    GroupFirst,
    /// The group's `KeepMobileUnits()`.
    GroupKeepMobile,
    /// Whether the group's citizen or fishing boat can gather from unit a.
    GroupCanGather(u32),
    /// The group gathers from unit a.
    GroupGather(u32),
    /// The group attacks unit a.
    GroupAttack(u32),
    /// `EECanHeal(unit a, unit b)`.
    CanHeal(u32, u32),
    /// Unit a heals unit b.
    Heal(u32, u32),
    /// The load list cleared.
    LoadClear,
    /// Unit a appended to the load list.
    LoadPush(u32),
    /// The load list's count.
    LoadCount,
    /// The load list's entry a's id.
    LoadAt(usize),
    /// The run's goal: unit b's load goal of kind a given the load list (1), or a new one
    /// (0: its current goal was one, the list added to it).
    LoadGoal(LoadKind, u32),
    /// The run's goal's `IsLoadGarrisonValid()`.
    GoalValid,
    /// Unit a: `ClearGoals(0)`, the run's goal set, `StartAction(b)`, `ActionChanged`.
    SetGoal(u32, i32),
    /// Unit a: `ClearGoals(0)`, a clone of the run's goal set, `StartAction(b)`, `ActionChanged`.
    SetGoalClone(u32, i32),
    /// The run's goal deleted.
    GoalDelete,
    /// The load list = the group's units but transport a, filtered by the transport (the refused into the rejected).
    LoadFilter(u32),
    /// The run's goal's `GetLoadUnitTile()`, packed.
    GoalLoadTile,
    /// The rejected units' count.
    RejectedCount,
    /// The group finished, the rejected units its members, moving to tile (a, b).
    RejectedMove(i32, i32),
    /// The group's `SpreadAroundTile(a, b)`.
    GroupSpread(i32, i32),
    /// Unit a repairs unit b (`OrderRepair`, idle).
    Repair(u32, u32),
    /// The group drops its resources off at unit a.
    GroupDropoff(u32),
    /// Player a's acknowledgement of the group's first unit, played for the local player.
    Acknowledge(u32),
    /// The group patrols path point a's patrol group.
    GroupPatrolPoint(u32),
    /// The group patrols between its first unit's tile and (b, c) for player a (d: only when that tile is on the
    /// map).
    GroupPatrolTo(u32, f32, f32, bool),
    /// Aircraft a in a container: both goal queues cleared, a move to (b, c) queued in each (d: normal).
    AirQueue(u32, f32, f32, bool),
    /// Unit a: a move to (b, c) (d: normal) set, taking off (e 1: only outside a container).
    LocationGoal(u32, f32, f32, bool, bool),
    /// The group moves to (a, b) (c: normal).
    GroupMove(f32, f32, bool),
    /// Player a's available technologies of calamity b, kept for the run (the node ids appended to the run's list).
    CalNodes(u32, u32),
    /// Calamity class a kept for the run: its target kind, -1 for no class.
    CalTargetKind(u32),
    /// The kept class as a unit calamity: `IsValidTarget(unit a, unit b)` (0 when it is none).
    CalValidTarget(u32, u32),
    /// The kept class as a location calamity: `IsValidLocation(unit a, b, c)` (0 when it is none).
    CalValidLocation(u32, i32, i32),
    /// The caster uses the first matching technology of its player on a unit or tile.
    Cast(u32, u32, TaskTarget),
    /// Unit a taken off the map (the Task-Area effect with an unset area).
    AreaTakeOffMap(u32),
    /// Off-map unit a placed in the task area (the object's area check pointed at it for the placement).
    AreaPlace(u32),
    /// Unit a unloads at tile (b, c) when it is a loaded transport that can, else moves there.
    Unload(u32, f32, f32),
    /// `gWorld.UpdateActiveUnits()`.
    UpdateActive,
    /// The placement's location = (a, b)'s f32s.
    AreaLocation(f32, f32),
    /// Apply one scenario attribute change. Returns whether the player's upgrade exists.
    CaModify(i32, u32, u32, bool, i32, i32),
    /// `AddV134Effect` of the Unit-Attribute effect for player a's upgrade of type b: attribute c, percent d, amount e,
    /// mode f.
    CaPending(i32, u32, u32, bool, i32, i32),
    /// SMCU inputs. A missing upgrade is recorded as unit type -1.
    CaCapture(i32, Option<u32>, ClassChange, u32),
    /// `SMEUnit(a)->GetPlayer()->DetachUnitFromAI(SMEUnit(a)->GetComplexUnit())`.
    Detach(u32),
    /// `inRun->mGroup = new EEActiveGroup(SMEPlayer(a))`.
    GroupCreate(u32),
    /// `SMEPlayer(a)->mPendingGroups.push_back(inRun->mGroup)`.
    GroupPend(u32),
    /// `SMEComplex(a)->GetComplexUnit() != NULL`.
    HasComplex(u32),
    /// `SMEComplex(a)->GetComplexUnit()->SetFlightTime(SMEComplex(a)->GetStats()->mFlightTime)`.
    ApplyRefuel(u32),
    /// `SMEComplex(a)->GetComplexUnit()->SetAmmunition(SMEComplex(a)->GetUnitClass()->mAmmunition)`.
    ApplyRearm(u32),
    /// `inRun->mFound[0] = theGroup->FindUnitWithFlags(kUnitKindCitizen)`, `[1]` the naval citizen's; `inRun->mFound[a]
    /// != NULL`; `inRun->mFound[a]->CanGather(SMEUnit(b), SMEUnit(b)->GetTileX(), SMEUnit(b)->GetTileY(), true, false)`.
    GroupFind,
    FoundCanGather(usize, u32),
    /// `theGroup->SpreadAroundTile(SMEUnit(a)->GetTileX(), SMEUnit(a)->GetTileY())`.
    GroupSpreadAtUnit(u32),
    /// `theGroup->SpreadAroundUnit(SMEUnit(a), SMEUnit(a)->GetTileX(), SMEUnit(a)->GetTileY())`.
    GroupSpreadAround(u32),
    /// `theGroup->ClearGoal()`.
    GroupClearGoal,
    /// The group's goal (`inRun->mGroupGoal`): `NewGather(SMEUnit(a), NULL, true)`, `NewAttackUnit(theGroup->GetFirstUnit(),
    /// SMEUnit(a), true, false)`, `NewGather(NULL, SMEUnit(a)->GetComplexUnit(), true)`, `NewLocation(GE2DPoint((float)(long)a,
    /// (float)(long)b), true, true, false, 0, false, 0)`, `NewPatrol(SMEUnit(a)->GetComplexUnit()->mPatrolGroup,
    /// SMEUnit(a)->GetComplexUnit(), true)`, `NewPatrol(true)`, `NewLocation(GE2DPoint(f(a), f(b)), true, c != 0, false, 0,
    /// false, 0)`, `NewExplore(true)`, `NewPatrol(inRun->mPatrol, inRun->mPatrolTarget, true)`.
    GoalGather(u32),
    GoalAttack(u32),
    GoalDropoff(u32),
    GoalTile(i32, i32),
    GoalPatrolPoint(u32),
    GoalPatrolNew,
    GoalMove(f32, f32, bool),
    GoalExplore,
    GoalTownPatrol,
    /// `theGroup->SetGoal(inRun->mGroupGoal, false)`, `theGroup->mAction = a`, `theGroup->Plan()` (`SMEGroupGoal`).
    GroupSetGoal,
    GroupAction(i32),
    GroupPlan,
    /// A unit's goal (`inRun->mUnitGoal`): `NewHealUnit(SMEComplex(a), true)`, `NewLocation(GE2DPoint(f(a), f(b)), true,
    /// c != 0, false, 0, false, 0)`, `NewCastCalamity(SMEComplex(a), SMEUnitOrNull(b), c, d, inRun->mCalamities[e],
    /// true)`, `NewUnloadTransport(SMEComplex(a), (long)f(b), (long)f(c), true)`, `NewLocation(f(a), f(b), 0, true, true,
    /// false, 0, false, 0)`, `NewLocation(&GE3DPoint(SMEComplex(a)'s location), true, true, true, f(b), false, false)`.
    UgoalHeal(u32),
    UgoalLocation(f32, f32, bool),
    UgoalCast(u32, TaskTarget, usize),
    UgoalUnload(u32, f32, f32),
    UgoalPoint(f32, f32),
    UgoalFace(u32, f32),
    /// `SMEComplex(a)->SetGoal(inRun->mUnitGoal, 0, 0)`; `inRun->mUnitGoal->CanUnloadAtDestination()`; `delete
    /// inRun->mUnitGoal`.
    UnitSetGoal(u32),
    UgoalCanUnload,
    UgoalDelete,
    /// `SMEComplex(a)->GetGoal()->mKind`.
    GoalKind(u32),
    /// `inRun->mGoal = EELoadGarrisonGoalCast(SMEComplex(a)->GetGoal())`, the transport's, `inRun->mGoal->AddLoadUnits(
    /// inRun->mLoad)`, `inRun->mGoal = EEUGRust::NewLoad(a, SMEComplex(b), inRun->mLoad, true)`.
    GoalCastGarrison(u32),
    GoalCastTransport(u32),
    GoalAddLoad,
    GoalNewLoad(u8, u32),
    /// `SMEComplex(a)->SetGoal(inRun->mGoal, 0, 0)` and with `inRun->mGoal->Clone()`.
    SetRunGoal(u32),
    SetRunGoalClone(u32),
    /// `theGroup->GetUnit(a) != SMEUnit(b)`; `inRun->mLoad.push_back(theGroup->GetUnit(a))`; the target's class's
    /// `FilterLoadable(&inRun->mLoad, SMEUnit(a)->GetComplexUnit(), &inRun->mRejected)`.
    GroupUnitIsNot(i32, u32),
    LoadPushGroupUnit(i32),
    FilterLoadable(u32),
    /// `theGroup->Finish()`, `theGroup->AddMember(inRun->mRejected[a], true)`.
    GroupFinish,
    GroupAddRejected(usize),
    /// `SMEComplex(a)->OrderRepair(SMEUnit(b))`.
    OrderRepair(u32, u32),
    /// `EEPlayForLocalPlayer(SMEPlayer(a), theGroup->GetFirstUnit()->GetStats()->GetAcknowledgeSound(-1))`.
    ApplyAcknowledge(u32),
    /// The group's first unit's `GetTileX()`, `GetTileY()`; `ee_units_pg_add_point` of the group goal's patrol group at
    /// the first unit's tile (`a` the kind) and at `f(b)`, `f(c)`; the first unit's player's `AddPatrolGroup` of it.
    FirstTileX,
    FirstTileY,
    PatrolAddFirst(u32),
    PatrolAdd(u32, f32, f32),
    FirstAddPatrol,
    /// `SMEComplex(a)->QueueGoal(EEUGRust::NewLocation(GE2DPoint(f(b), f(c)), true, d != 0, false, 0, false, 0), e)`;
    /// `SMEComplex(a)->mGoalQueues[b].AddTime(c)`.
    QueueLocation(u32, f32, f32, bool, u32),
    QueueAddTime(u32, usize, i32),
    /// The calamity nodes: `inRun->mCalamities.clear()`, `SMEPlayer(a)->GetTechTree()->GetNodeIDs(inRun->mNodeIDs)`,
    /// `inRun->mNodeIDs.size()`, node `b`'s `mData->mCalamity`, its `GetIsAvailable()`, `inRun->mCalamities.push_back(
    /// inRun->mNodeIDs[a])`, `inRun->mCalamities.size()`, whether `SMEPlayer(b)->GetTechTree()->Get(mCalamities[c])`
    /// contains `SMEComplex(a)`'s class's type.
    CalClear,
    NodeIds(u32),
    NodeCount,
    NodeCalamity(u32, usize),
    ApplyNodeAvailable(u32, usize),
    CalPush(usize),
    CalCount,
    CalContains(u32, u32, usize),
    /// `inRun->mCalamity != NULL`, its `GetTargetKind()`, `IsValidTarget(SMEComplex(a), SMEUnit(b))`,
    /// `IsValidLocation(SMEComplex(a), b, c)`.
    CalHas,
    CalKind,
    CalIsValidTarget(u32, u32),
    CalIsValidLocation(u32, i32, i32),
    /// `inRun->mPlace = GE2DPoint(f(a), f(b))`.
    PlaceSet(f32, f32),
    /// An area's `GetArea(a) != NULL`, `IsUnset()`, `IsOffMap()`; an object's `!= NULL`, `Evaluate(false)`.
    AreaExists(u32),
    AreaUnset(u32),
    AreaOffMap(u32),
    ObjectExists(u32),
    ApplyObjectEvaluate(u32),
    /// The map tile (a, b): `!= NULL`, `mHeight`'s bits.
    TileExists(i32, i32),
    ApplyTileHeight(i32, i32),
    /// `inRun->mHeld = SMEUnit(a)`; its `Kill(a != 0, false, false)`, `mTileNode != NULL`, `GetPlayer()->KillUnit(it,
    /// false)`.
    Hold(u32),
    HeldKill(bool),
    HeldOnNode,
    HeldPlayerKill,
    /// `SMEComplex(a)`'s location's element (b, c), bits.
    LocationAt(u32, usize, usize),
    /// `inRun->mFace = SMEComplex(a)->mPhysicalModel.GetLocation()`, `inRun->mFace.SetOrientationYPR(f(a), f(b), f(c))`,
    /// `SMEComplex(a)->SetTransformation(inRun->mFace, true)`, `inRun->mFacePoint = GE3DPoint(mFace's x, y, z)`,
    /// `SMEComplex(a)->PlaceOnGround(inRun->mFacePoint)`.
    FaceFromUnit(u32),
    FaceOrient(f32, f32, f32),
    FaceApply(u32),
    FacePoint,
    ApplyPlaceOnGround(u32),
    /// `gUIManager->GetMainGameForm() != NULL`; its `mRefreshGroup = true`.
    MainForm,
    RefreshGroup,
    /// `inRun->mGroup = new EEActiveGroup(SMEComplex(a)->mPlayer)`, `SMEComplex(a)->mPlayer->mPendingGroups.push_back(
    /// inRun->mGroup)` (a stance's group).
    UnitGroupCreate(u32),
    UnitGroupPend(u32),
    /// `theGroup->AddMember(SMEComplex(a), true)`.
    GroupAddComplex(u32),
    /// `SMEComplex(a)->mIsLocked`, `= b != 0`; the gate's second and fourth parts (the `EEComplexUnit*`), a part's
    /// `mIsLocked` (a the part), `= b != 0` (world_views.rs answers the part's two).
    Locked(u32),
    SetLocked(u32, bool),
    GateSecond(u32),
    GateFourth(u32),
    PartLocked(u64),
    PartSetLocked(u64, bool),
    /// `(inRun->mTown = SMEComplex(a)->FindNearestTown()) != NULL`, `(inRun->mPatrol = inRun->mTown->mPatrolGroup) !=
    /// NULL`, `(inRun->mPatrolTarget = ee_units_pg_nearest(inRun->mPatrol, SMEComplex(a)'s tile)) != NULL`.
    TownFind(u32),
    TownPatrol,
    PatrolNearest(u32),
    /// `SMEComplex(a)->mBehavior == EEUnitBehavior::sTable[b]`; `= sTable[b]`.
    BehaviorIs(u32, usize),
    SetBehavior(u32, usize),
    /// `SMEPlayer(a)->SetGameResult(b)`; `gWorld.RemovePlayerFromGame(a != 0, b)`.
    SetGameResult(i32, i32),
    RemovePlayer(bool, i32),
    /// `gGraphics->PostFadeIn(3000)`, `PostFadeOut(3000)`.
    FadeIn,
    FadeOut,
    /// Player `a`'s node of the effect's technology: `mData->mMakesUnit`, `gUnitClassTable[mData->mUnitClass] != NULL`,
    /// `EEReplaceQueuedTechnology(player, that class, 100000)`, `GetTechTree()->MakeObsolete(mTechnology)`.
    TechMakesUnit(i32),
    TechClassExists(i32),
    TechReplaceQueued(i32),
    TechObsolete(i32),
    /// `SMEPlayer(a)->mSeesAll = b != 0`; `SMEPlayer(a) == gWorld.GetPlayer(gWorld.mCurrentPlayer)`;
    /// `gMiniMap->Redraw()`.
    SetSeesAll(i32, bool),
    PlayerIsCurrent(i32),
    MinimapRedraw,
    /// `SMEPlayer(a)->mCivilization.AddPoints(b)`; `EESetCivBuilderButtonBlinking(true)`; the trumpets' sound object
    /// `!= NULL`, its `Play()`.
    CivAdd(i32, u32),
    CivBlink,
    Trumpets,
    TrumpetsPlay,
    /// A unit's raw tile (`mTile != NULL`, `mTileX`, `mTileY`) and its container's.
    UnitOnTile(u32),
    UnitTileX(u32),
    UnitTileY(u32),
    UnitHasComplex(u32),
    UnitInContainer(u32),
    ContainerOnTile(u32),
    ContainerTileX(u32),
    ContainerTileY(u32),
    /// `GetTrigger(a)->mConditionStartTime = b`, `mIsOn = b != 0`, `mHasFired = b != 0`.
    TriggerStart(u32, u32),
    ApplyTriggerOn(u32, bool),
    ApplyTriggerFired(u32, bool),
    /// `inRun->mGraphic = EEGraphicEffect::Get(a)` (its record, `EeDataGraphicEffectFields*`, or null), its
    /// `Load(false)`, its record's `mKind` (a the record: world_views.rs answers it).
    GfxGet(u32),
    GfxLoad,
    GfxKind(u64),
    /// The weather's tiles: `inRun->mTiles.clear()`, `.push_back(U2DPoint<long>(a, b))`,
    /// `gEffectManager->CreateWeatherEffect(inRun->mTiles, inRun->mGraphic, NULL)`.
    TilesClear,
    TilesPush(i32, i32),
    WeatherCreate,
    /// The map tile (a, b)'s `GetHeight()` bits, whether its terrain is deep or shallow water; `inRun->mPoint =
    /// GE3DPoint(f(a), f(b), f(c))`; `gEffectManager->CreatePlacedEffect(inRun->mPoint, inRun->mGraphic, NULL)`.
    TileGetHeight(i32, i32),
    TileWater(i32, i32),
    PointSet(f32, f32, f32),
    PlacedCreate,
    /// `gWorld.mEnvironmentManager != NULL`, its `SetEnabled(a != 0)`.
    EnvExists,
    EnvSet(bool),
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
    StartAction(u32, i32),
    ActionChanged(u32),
    GroupFindNaval,
    Found(usize),
    /// Task-Area's placement (`SMETakeOffMap`, `SMEPlaceInArea`) on unit `a` (`SMEUnit(a)->GetComplexUnit()` its complex
    /// unit) and the run's transformation `mT` (`inRun->mTransformation`): the complex class's `IsLandBuilding()`;
    /// `mT = location`; `Set2DPosition(U2DPoint<float>(mT.GetX(), mT.GetY()))`; the unit class's air traffic type and
    /// the complex class's `IsAirBase()`; `ee_units_atc_remove_airport` / `_add_airport` of the player's air traffic;
    /// the local player's selection holds it; `gUserInterface->PostMessage424Once()`; `TakeOffMap()`; the player's
    /// off-map info `!= NULL`, its `mReason = 2`; `mLastMapPosition = GE3DPoint(mT)`.
    LandBuilding(u32),
    TFromUnit(u32),
    Set2DFromT(u32),
    Airport(u32),
    AirportRemove(u32),
    AirportAdd(u32),
    SelectedLocally(u32),
    Post424,
    TakeOffMap(u32),
    OffMapInfo(u32),
    OffMapReason(u32),
    LastMapPosition(u32),
    /// The effect's object's `mInAreaCheck`, `mArea`, `mNearCheck` (`_SET_*`: `= a`); the effect's `mTaskArea`, the task
    /// area's `IsOffMap()`; the object's `FindPlacement(SMEUnit(a)'s class's type, inRun->mPlace, true)`; `mT.SetX(a)`,
    /// `SetY`, `mMatrix[2][3] = a`, `mT.GetX()`, `GetY()`; the complex unit's `mU0DC` x and y; `inRun->mPlace`'s x and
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
    ObjSetInAreaCheck(u32),
    ObjSetArea(u32),
    ObjSetNearCheck(u32),
    TaskAreaOffMap,
    TaskFindPlacement(u32),
    TSetX(f32),
    TSetY(f32),
    TSetZ(f32),
    TX,
    U0DcX(u32),
    U0DcY(u32),
    PlaceX,
    PlaceY,
    UnitAir(u32),
    UnitZ(u32),
    Cruise(u32),
    GroundIdentity,
    GroundPosition,
    Pitches(u32),
    Rolls(u32),
    TerrainPitch,
    TerrainRoll,
    TOrientHeading(u32),
    ContainerNull(u32),
    ApplyTApply(u32),
    UnloadCargo(u32),
    TileSize(u32),
    TSetLocation(u32),
    Category(u32),
    FlightTime(u32),
    HomeBase(u32),
    /// Modify Tech Tree's add (`SMETechAdd`) for player `a` and the effect's technology `t`: `t`, `EEEpochCount()`, the
    /// tree's `mEndEpoch`, `ResetEpochRange(mStartEpoch, t)`, node `t`'s `MakeAvailable()`, `mEpoch = 0`, `mObsoleteEpoch
    /// = EEEpochCount()`, `SetScenEditorObsoleted(false, false)`, `SetObsolete(false, false)`, `NeedsUnitMedia() == true
    /// && !mIsUnitMediaLoaded`, the player's `SetUnitClassMedia(its class, 0x7f)`, `mIsUnitMediaLoaded = true`,
    /// `mData->mKind`, the tree's `mEpochsBeforeWonders = 0`, `Research(t, NULL)`.
    EffectTech,
    EpochCount,
    TreeEndEpoch(i32),
    TreeResetRange(i32),
    TechMakeAvailable(i32),
    TechEpochZero(i32),
    TechObsoleteEpoch(i32),
    TechScenObsoleted(i32),
    TechSetObsolete(i32),
    TechNeedsMedia(i32),
    TechLoadMedia(i32),
    TechMediaLoaded(i32),
    ApplyTechKind(i32),
    TreeWondersZero(i32),
    TechResearch(i32),
    /// Set Favorite Units' class tests (`SMEClassValue`, class `a`): `EEUnitClassCount()`, `gUnitClassTable[a] !=
    /// NULL`, its air and sea domains, `GetIsProjectile()`, `IsLandBuilding()`, `GetAttack() > 0`, `GetMaxVelocity() >
    /// 0`, `FliesOver()`, `GetCategory()`.
    ClassCount,
    ClassExists(i32),
    ClassAir(i32),
    ClassSea(i32),
    ClassProjectile(i32),
    ClassLandBuilding(i32),
    ClassAttacks(i32),
    ClassMoves(i32),
    ClassFliesOver(i32),
    ClassCategory(i32),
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
    CreationClass(i32),
    ObjectUnitClass(u32),
    FindPlacement(i32),
    CreationTechNode(i32, u64),
    CreationTechKind(i32, u64),
    LocationX,
    LocationY,
    LocationSet(f32, f32),
    PlanWall(u64, i32),
    PiecesFirst,
    PiecesClear,
    IsLandBuilding(u64),
    Create(u64, i32),
    OnNode(u64),
    SetBuilt(u64),
    Air(u64),
    CreationRefuel(u64),
    CreationRearm(u64),
    MapSize,
    TFrom(u64),
    TOrient(f32),
    CreationTApply(u64),
    ComplexPower(u64),
    SetPower(u64),
    Pending(i32),
    Flush,
    CreationPlaceOnGround(u64),
    AttributeCheck,
    CreationChangeUnit(u64),
    PushCreated(u64),
    Sound(u64),
    SoundLocal(u64),
    CreationSoundPlay(u64),
    /// Resolve player slots and unit types to stable handles.
    Player(i32),
    Upgrade(u64, u32),
    AttributeClass(u64),
    PlayerId(u64),
    /// Seven SMCU fields, player and upgrade handles, and the initial seed.
    Capture([i32; 7], u64, u64, u32),
    EffectNew,
    EffectAdd(u64),
    EffectFree(u64),
    /// Upgrade a0's `SetRange(float a1)`, `SetMaxVelocity(float a1)`.
    SetRange(u64, f32),
    SetVelocity(u64, f32),
    /// Player a0's `mFirstUnit`; unit a0's `mNext`, `mComplexUnit != NULL`, `mUnitClass`, `mComplexUnit->SightOffHere()`,
    /// `SightOnHere()`.
    AttributeFirstUnit(u64),
    AttributeNextUnit(u64),
    AttributeUnitComplex(u64),
    UnitClass(u64),
    SightOff(u64),
    SightOn(u64),
    /// Update a computer player's next attack time to the current game time.
    AiNextAttackNow(i32),
    /// Player a0's tech node a1 (`GetTechTree()->Get(a1)`); node a0's `mData->mMakesUnit`, `mIsResearched`,
    /// `mIsResearched = a1 != 0`, `GetIsAvailable()`.
    ReadTechNode(i32, i32),
    NodeMakesUnit(u64),
    NodeResearched(u64),
    NodeSetResearched(u64, bool),
    ReadNodeAvailable(u64),
    /// The manager's `GetScenarioObject(a0)`, `FindObjectByID(a0)`; object a0's `Evaluate(0)`, `mHasAttributeCheck`,
    /// `mUnits.size()`, `GetUnitAt(a1)`, `GetAttribute()`, `GetIsAttributePercent()`, `GetUnitAttribute(a1, a2 != 0,
    /// unit a3, 0, 0)`.
    Object(i32),
    FindObject(i32),
    ReadObjectEvaluate(u64),
    ObjectHasAttributeCheck(u64),
    ObjectUnitCount(u64),
    ObjectUnitAt(u64, usize),
    ObjectAttribute(u64),
    ObjectAttributePercent(u64),
    ObjectUnitAttribute(u32, bool, u64),
    /// First unit id as an unsigned value, or -1 for an empty object.
    ObjectFirstUnit(u64),
    /// `gWorld.GetUnit(a0)`; unit a0's `mUnitClass->GetUnitType()`.
    ReadUnit(u32),
    UnitType(u64),
    /// The manager's `GetTrigger(a0)`; trigger a0's `mHasFired`, `mIsOn`.
    Trigger(i32),
    ReadTriggerFired(u64),
    ReadTriggerOn(u64),
    /// The manager's `GetCondition(a0)`, `FindConditionByID(a0)`; condition a0's `Evaluate()`, `mType`, `mPlayer`,
    /// `mAttribute`.
    Condition(i32),
    FindCondition(i32),
    ConditionEvaluate(u64),
    ConditionType(u64),
    ConditionPlayer(u64),
    ConditionAttribute(u64),
    /// Effect a0's `Copy(*the context's effect)`.
    EffectCopy(u64),
    /// The context's effect as its `EeScenarioEffectFields*`.
    TextEffectFields,
    /// Player a0's `mEvents.AddEvent(U2DPoint<long>(a1, a2), 3, a0, -1, true)`.
    TextFlare(u64, i32, i32),
    /// `EELoadSound("Sounds\\" + SMESoundPath() + the effect's mFileName, 0x31, *a0, *a1, 0)` (a0, a1 `unsigned
    /// long*`), `gSoundManager->RegisterOneShotSound(a0, a1)`.
    SoundLoad,
    SoundRegister(u32, u32),
    /// `EEUISCIFormManager::Get()`; the media strings' section a0 emptied, or appended `"\n"` and the effect's
    /// `mDescription`; `EESoundObject::Get(a0)`, its `Play()`; form a0's `SetBlinking(true)`.
    SciForm,
    SectionClear(usize),
    SectionAppend(usize),
    SoundObject(u32),
    SoundPlay(usize),
    FormBlink(usize),
    /// `new EESMDialogMessage`; message a0's `mText += the run's mText`, `mDuration`, `mIsCinematic`, `mUnitType`,
    /// `mScrollSpeed`, `mUnitID` = a1, `mSound = SMESoundPath() + the effect's mFileName`; the manager's
    /// `AddMessage(*a0)`; `delete` a0; unit a0's `mUnitID`.
    MsgNew,
    MsgText(ScenarioMessageId),
    MsgDuration(ScenarioMessageId, u32),
    MsgCinematic(ScenarioMessageId, bool),
    MsgUnitType(ScenarioMessageId, u32),
    MsgScroll(ScenarioMessageId, i32),
    MsgUnitId(ScenarioMessageId, u32),
    MsgSound(ScenarioMessageId),
    MsgAdd(ScenarioMessageId),
    MsgFree(ScenarioMessageId),
    UnitId(u64),
    /// `gUserInterface->AddChatLogEntry(GEColor(), UWideString(), the run's mText, a0, 1)`; the chat text (a copy of
    /// the run's `mText`); `gUIManager->DisplayMessage(it, 1, NULL, NULL, true)`.
    TextChatLog(u32),
    ChatText,
    TextChatBox,
    /// The run's `mCalamity = GetCalamityClass(a0)` (`!= NULL`); `GetCalamityType(a0, *a1)` (a1 a `long*`); the run's
    /// `mCalamity->GetTargetKind()`.
    TextCalClass(u32),
    TextCalType(u32),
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
    /// `gWorld.GetUnit((uint32_t)a0)`; unit a0's `GetHitPoints()`, `mUnitClass->mIsTree`, `mComplexUnit != NULL`,
    /// `mComplexUnit->mPreviousPart != NULL`.
    ObjectUnit(u32),
    UnitHitPoints(u64),
    UnitIsTree(u64),
    ObjectUnitComplex(u64),
    UnitCarried(u64),
    /// `gWorld.mPlayers[a0]`; player a0's `mActiveGroup->Contains(unit a1's mComplexUnit)`, `mViewedUnit == unit a1`,
    /// `mFirstUnit`; unit a0's `mNext`.
    PlayerSlot(i32),
    GroupContains(u64, u64),
    ViewedUnit(u64, u64),
    FirstPlayerUnit(u64),
    ObjectNextUnit(u64),
    /// The context's `mCursor`, its `mCursor = a0`, `SMChainUnit(a0)`.
    Cursor,
    SetCursor(u64),
    ChainUnit(u64),
    /// The manager's `GetArea(a0)`; area a0's `ContainsUnit(unit a1)`.
    Area(i32),
    AreaContainsUnit(u64, u64),
    /// `gWorld.mMap->GetTile(a0, a1)`; tile a0's `mTerrainType`.
    Tile(i32, i32),
    TileTerrain(u64),
    /// The bits of `EEGetFootprintDistance(unit a0 as complex, a1, a2, the longs at a3, a4)`; unit a0's
    /// `GetNearestFootprintTile(unit a1, the longs at a2, a3)`.
    FootprintDistance(u64, i32, i32),
    NearestTile(u64, u64),
    /// Previous position of the context's complex unit.
    PreviousX,
    PreviousY,
    /// The context unit's complex unit's `mUnitVariables[a0]`; the bits of its `mPhysicalModel.GetScale()`.
    UnitVariable(u32),
    UnitScale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EeScenarioWorldRoute {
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
        | CaModify(..)
        | CaPending(..)
        | CaCapture(..) => R::Run,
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
        | AttributeClass(..)
        | PlayerId(..)
        | Capture(..)
        | EffectNew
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
        | KeyChanged(..) | KeyRate(..) | KeyAdd(..) | KeyFree(..) => R::Text,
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
        assert_eq!(route(WorldOp::CameraMove(None, None, [false; 2], 0, 0.0)), R::Run);
        assert_eq!(route(WorldOp::Player(0)), R::Class);
        assert_eq!(route(WorldOp::AiNextAttackNow(0)), R::Class);
        assert_eq!(route(WorldOp::ReadTechNode(0, 0)), R::Read);
        assert_eq!(route(WorldOp::EffectCopy(0)), R::Read);
        assert_eq!(route(WorldOp::TextEffectFields), R::Text);
        assert_eq!(route(WorldOp::ObjectUnit(0)), R::Object);
        assert_eq!(route(WorldOp::UnitScale), R::Object);
        assert_eq!(route(WorldOp::CreationClass(0)), R::Create);
        assert_eq!(route(WorldOp::CreationSoundPlay(0)), R::Create);
        assert_eq!(route(WorldOp::Detach(0)), R::Atom);
    }

    #[test]
    fn effect_trace_distinguishes_absent_and_high_bit_targets() {
        assert_eq!(WorldOp::CalCanCast(-2, 7, None).trace().1, [-2, 7, -1, 0, 0, 0]);
        assert_eq!(WorldOp::CalCanCast(-2, 7, Some(0xffff_fffe)).trace().1, [-2, 7, 0xffff_fffe, 0, 0, 0]);
        let message = ScenarioMessageId::from_parts(12, 4);
        assert_eq!(WorldOp::MsgScroll(message, -3).trace().1, [0x4_0000_000c, -3, 0, 0, 0, 0]);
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
    impl TraceValue for super::LoadKind {
        fn trace_value(self) -> i64 {
            match self {
                Self::Garrison => 0,
                Self::Transport => 1,
            }
        }
    }
    impl TraceValue for u8 {
        fn trace_value(self) -> i64 {
            self.into()
        }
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
    impl TraceValue for Option<u32> {
        fn trace_value(self) -> i64 {
            self.map_or(-1, i64::from)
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

    impl TraceValue for crate::ids::ScenarioMessageId {
        fn trace_value(self) -> i64 {
            self.to_raw() as i64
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
    impl super::TaskTarget {
        // The capture has separate slots for the unit and both tile coordinates.
        fn trace_args(self) -> (i64, i64, i64) {
            match self {
                Self::Unit(id) => (id.into(), -10000, -10000),
                Self::Tile(x, y) => (-1, x.into(), y.into()),
            }
        }
    }
    macro_rules! trace_ids {
        ( $( $name:ident $(($($value:ident),+))? = $id:literal, )+ ) => {
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub(crate) enum Trace { AiFields, AiStore, CaCapture, Capture, TriggerSet, Cast, UgoalCast, $($name,)+ }
            impl std::fmt::Display for Trace {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    let id = match self {
                        Self::CaCapture => 198,
                        Self::Capture => 746,
                        Self::AiFields => 764,
                        Self::AiStore => 84,
                        Self::TriggerSet => 54, Self::Cast => 179, Self::UgoalCast => 425,
                        $(Self::$name => $id,)+
                    };
                    write!(f, "{id}")
                }
            }
            impl WorldOp {
                pub(crate) fn trace(self) -> (Trace, [i64; 6]) {
                    match self {
                        Self::TriggerSet(trigger, change) => {
                            use super::TriggerChange::*;
                            let (field, value) = match change {
                                ResetTimer => (0, 0),
                                SetOn(on) => (1, i64::from(on)),
                                SetFired(fired) => (2, i64::from(fired)),
                            };
                            (Trace::TriggerSet, [i64::from(trigger), field, value, 0, 0, 0])
                        }
                        Self::Cast(caster, player, target) => {
                            let (id, x, y) = target.trace_args();
                            (Trace::Cast, [caster.into(), id, x, player.into(), y, 0])
                        }
                        Self::UgoalCast(caster, target, index) => {
                            let (id, x, y) = target.trace_args();
                            (Trace::UgoalCast, [caster.into(), id, x, y, index as i64, 0])
                        }
                        Self::CaCapture(slot, ty, change, seed) => (Trace::CaCapture, [
                            i64::from(slot), ty.trace_value(),
                            i64::from(change.attribute) | (i64::from(change.percent) << 32),
                            i64::from(change.amount), i64::from(change.mode), i64::from(seed),
                        ]),
                        Self::Capture(args, player, upgrade, seed) => {
                            // Preserve the historical test trace without packing the live request.
                            let pair = |lo: i32, hi: i32| i64::from(lo as u32) | (i64::from(hi) << 32);
                            (Trace::Capture, [
                                pair(args[0], args[1]), pair(args[2], args[3]), pair(args[4], args[5]),
                                player as i64, upgrade as i64, i64::from(seed),
                            ])
                        }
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
        TechAdd(v0) = 47,
        TechRemove(v0) = 48,
        AddPending = 49,
        SeesAll(v0,v1) = 50,
        CivPoints(v0,v1) = 51,
        FlareUnitTile(v0) = 52,
        Flare(v0,v1,v2) = 53,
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
        AreaTakeOffMap(v0) = 180,
        AreaPlace(v0) = 181,
        Unload(v0,v1,v2) = 182,
        UpdateActive = 183,
        AreaLocation(v0,v1) = 184,
        CaModify(v0,v1,v2,v3,v4,v5) = 193,
        CaPending(v0,v1,v2,v3,v4,v5) = 197,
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
        AttributeClass(v0) = 743,
        PlayerId(v0) = 745,
        EffectNew = 747,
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
        ObjectUnitAttribute(v0,v1,v2) = 783,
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
