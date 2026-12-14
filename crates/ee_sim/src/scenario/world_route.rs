//! Scenario world operations and their owners. Trace numbers are for
//! replay assertions only. Dispatch does not depend on declaration order.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorldOp {
    /// A unit's value (`a` the unit id, `b` an `EE_SCENARIO_UV_*`); the unit must exist except for `EXISTS`.
    Unit,
    /// `gWorld.mCurrentPlayer`.
    CurrentPlayer,
    /// `gInCinematic` (the free camera's cinematic flag).
    InCinematic,
    /// `GetPlayer(a)->mObserverMode`.
    PlayerObserver,
    /// `GetPlayer(a)->IsHuman()`.
    PlayerIsHuman,
    /// `dynamic_cast<EEComputerPlayer*>(GetPlayer(a)) != NULL`.
    PlayerIsComputer,
    /// `GetArea(a)`: -1 for none, else bit 0 `IsUnset()`, bit 1 `IsOffMap()`.
    AreaState,
    /// `GetArea(a)->GetCenterTile()`, packed (x low, y high).
    AreaCenter,
    /// `GetScenarioObject(a) != NULL ? Evaluate(false) : -1`.
    ObjectEvaluate,
    /// `!mIsShowingDialog && GetNumMessages() == 0` (the manager's).
    DialogIdle,
    /// Unit class `a`'s tests for the favourite units (`EE_SCENARIO_CLASS_*` bits; 0 for no class).
    Class,
    /// `GetScenarioObject(a)->PickUnitType()`.
    ObjectPick,
    /// The map tile (a, b): -1 for none, else its height's bits.
    TileHeight,
    /// `CreateUnits()` (create.rs over its own host).
    CreateUnits,
    /// Unit a: `Kill(b, false, false)`, then off the map `GetPlayer()->KillUnit(unit, false)`.
    Kill,
    /// Unit a: `ClearGoals(b)`.
    ClearGoals,
    /// Unit a: `ClearGoalQueue(b)`.
    ClearQueue,
    /// Unit a: `StartAction(b)`, then its class's `ActionChanged(unit)`.
    Action,
    /// Unit a: `SetIsDeletable(b)`.
    SetDeletable,
    /// Unit a: `SetDisabled(b, 0)`.
    SetDisabled,
    /// Unit a: `SetIsCommandable(b)`.
    SetCommandable,
    /// `EEConvertUnit(unit a, b, 0)`.
    Convert,
    /// Unit a: whether its yaw is at least a degree from `b` (an `f32`'s bits).
    FaceTest,
    /// Unit a: turned to yaw `b` at once (transformation, ground).
    FaceSet,
    /// Unit a: a turn goal to yaw `b`.
    FaceGoal,
    /// Unit a's stats take the effect's new name.
    RenameUnit,
    /// Player a's upgrade of class b's unit type takes the effect's new name.
    RenameClass,
    /// The main game form's group panel refreshed.
    RefreshPanel,
    /// Unit a: explores (a new active group).
    StanceExplore,
    /// Unit a (and a gate's second and fourth parts): locked (b 1) or unlocked.
    Lock,
    /// Unit a: patrols its nearest town.
    StanceTownPatrol,
    /// Unit a: `mBehavior = EEUnitBehavior::sTable[b]`.
    Behavior,
    /// `EEChangeUnit(c, d, unit a (none for -1), e, 0, false, f)`: c the attribute, d the percent flag, e the amount,
    /// f the mode.
    ChangeUnit,
    /// Player a: `SetGameResult(b ? 1 : 2)`, `RemovePlayerFromGame(b, a)`.
    PlayerResult,
    /// Player a's `mComputerPlayer->SetActive(b)`.
    ComputerSetActive,
    /// `SetDiplomaticStance(a, b, c)`.
    SetStance,
    /// Player a: `NoticeTargetPlayer(GetPlayer(b), false)`.
    NoticeTarget,
    /// `PostFadeIn(3000)` (a 1) or `PostFadeOut(3000)`.
    Fade,
    /// Player a: the effect's technology added (made available; past the epochs researched, with its media).
    TechAdd,
    /// Player a: the effect's technology made obsolete (its unit class's queued production replaced).
    TechRemove,
    /// `AddV134Effect(*this)` (a pending effect).
    AddPending,
    /// Player a: `mSeesAll = b`, the mini map redrawn for the current player.
    SeesAll,
    /// Player a: b civilization points, the builder button blinking, the trumpets.
    CivPoints,
    /// Unit a's tile, or its container's: packed, -1 when the tile is NULL.
    FlareUnitTile,
    /// Player a: a mini map flare at tile (b, c).
    Flare,
    /// Trigger a: b 0 `mConditionStartTime`, 1 `mIsOn`, 2 `mHasFired` = c.
    TriggerSet,
    /// The effect's sound file played once.
    PlaySound,
    /// The media text a (hints, instructions, history) cleared (b 1) or extended by the description; trumpets, blinking.
    ChangeText,
    /// The effect's message with its tags expanded, kept for the dialogue or chat.
    ExpandMessage,
    /// The current player's dialogue message (a the cinematic flag) queued.
    Dialogue,
    /// `DisplayMessage` of the run's empty media text (another player's dialogue).
    DisplayEmpty,
    /// The chat log's entry for the expanded message over the effect's duration.
    ChatLog,
    /// A message box with the expanded message.
    ChatBox,
    /// `SetTimeOfDay(a's f32)`.
    SetTimeOfDay,
    /// `gPhysics->mTimeOfDayRuns = a`.
    TimeOfDayRuns,
    /// Calamity class `a` kept for the run: whether there is one.
    CalClass,
    /// `GetCalamityType(a, type)`: the type, -1 when it answers false.
    CalType,
    /// The kept class's `CanCastAt(NULL, the run's point, a, b, true, unit c or NULL for -1) == 0`.
    CalCanCast,
    /// `CreateGlobalCalamity(a, 0, 0)`.
    CalGlobal,
    /// `CreateLocationCalamity(a, -1, b, c, 0)`.
    CalLocation,
    /// `CreateUnitCalamity(a, -1, b, 0)`.
    CalUnit,
    /// Try casting calamity a on unit handle b, returning whether the attempt was allowed.
    CalTryUnit,
    /// `EEGraphicEffect::Get(a)` kept and loaded: -1 for none, else `EE_SCENARIO_GFX_*` bits of its kind.
    GfxBegin,
    /// The kept effect as weather over tiles (a: a pointer to x, y `i32` pairs, b their count).
    GfxWeather,
    /// The kept effect placed at tile (a, b) (its height; 0 on water).
    GfxPlaced,
    /// The kept effect between units a and b.
    GfxBetween,
    /// The kept effect on unit a.
    GfxUnit,
    /// The kept effect unloaded.
    GfxEnd,
    /// `StartCinematic()`.
    StartCinematic,
    /// `SetGameSpeed(a's f32)`.
    SetGameSpeed,
    /// `EndCinematic()`.
    EndCinematic,
    /// `SetTimedEffectHasRun(this, false)`.
    TimedNotRun,
    /// The environment manager's `SetEnabled(a)` (when there is one).
    Weather,
    /// Computer player a's toggle b (`kSMAIToggle*`) set to c.
    AiToggle,
    /// Computer player a's favourite air (b 0), land (1) or sea (2) unit type c.
    AiFavorite,
    /// Computer player a: one Set AI Variable store (b: a pointer to an `EeScenarioAiWrite`).
    AiStore,
    /// A copy of the effect for player value a as a pending effect.
    AddPendingPlayer,
    /// `ResetPath()`.
    CameraReset,
    /// `mTurnYaw = 0`.
    CameraTurnReset,
    /// `SetMode(3)`, `SetZoom(a's f32)`.
    CameraZoom,
    /// A path key at unit a over b ms.
    CameraKey,
    /// `StartPath()`.
    CameraStart,
    /// The move's end (a 0) or start (1) point = (b, c, d)'s f32s.
    CameraPoint,
    /// `SetMode(3)`.
    CameraMode,
    /// `MoveTo(end unit a, the end point, c & 1, (float)d, start unit b, the start point, c & 2, e's f32, 0, 0)` (no
    /// unit for -1).
    CameraMove,
    /// Unit a: detached from its player's AI, enabled, commandable, deletable as its class.
    TaskPrepare,
    /// A new active group of player a, in its pending groups: the run's group.
    GroupNew,
    /// Unit a joins the group (an idle aircraft refuelled and rearmed first).
    GroupAddTasked,
    /// Unit a's complex unit joins the group.
    GroupAdd,
    /// The group's unit count.
    GroupCount,
    /// The group's unit a's id.
    GroupUnit,
    /// The group's first unit's id, -1 for none.
    GroupFirst,
    /// The group's `KeepMobileUnits()`.
    GroupKeepMobile,
    /// Whether the group's citizen or fishing boat can gather from unit a.
    GroupCanGather,
    /// The group gathers from unit a.
    GroupGather,
    /// The group attacks unit a.
    GroupAttack,
    /// `EECanHeal(unit a, unit b)`.
    CanHeal,
    /// Unit a heals unit b.
    Heal,
    /// The load list cleared.
    LoadClear,
    /// Unit a appended to the load list.
    LoadPush,
    /// The load list's count.
    LoadCount,
    /// The load list's entry a's id.
    LoadAt,
    /// The run's goal: unit b's load goal of kind a (0 garrison, 1 transport) given the load list (1), or a new one
    /// (0: its current goal was one, the list added to it).
    LoadGoal,
    /// The run's goal's `IsLoadGarrisonValid()`.
    GoalValid,
    /// Unit a: `ClearGoals(0)`, the run's goal set, `StartAction(b)`, `ActionChanged`.
    SetGoal,
    /// Unit a: `ClearGoals(0)`, a clone of the run's goal set, `StartAction(b)`, `ActionChanged`.
    SetGoalClone,
    /// The run's goal deleted.
    GoalDelete,
    /// The load list = the group's units but transport a, filtered by the transport (the refused into the rejected).
    LoadFilter,
    /// The run's goal's `GetLoadUnitTile()`, packed.
    GoalLoadTile,
    /// The rejected units' count.
    RejectedCount,
    /// The group finished, the rejected units its members, moving to tile (a, b).
    RejectedMove,
    /// The group's `SpreadAroundTile(a, b)`.
    GroupSpread,
    /// Unit a repairs unit b (`OrderRepair`, idle).
    Repair,
    /// The group drops its resources off at unit a.
    GroupDropoff,
    /// Player a's acknowledgement of the group's first unit, played for the local player.
    Acknowledge,
    /// The group patrols path point a's patrol group.
    GroupPatrolPoint,
    /// The group patrols between its first unit's tile and (b, c)'s f32s for player a (d: only when that tile is on the
    /// map).
    GroupPatrolTo,
    /// Aircraft a in a container: both goal queues cleared, a move to (b, c)'s f32s queued in each (d: normal).
    AirQueue,
    /// Unit a: a move to (b, c)'s f32s (d: normal) set, taking off (e 1: only outside a container).
    LocationGoal,
    /// The group moves to (a, b)'s f32s (c: normal).
    GroupMove,
    /// Player a's available technologies of calamity b, kept for the run (the node ids appended to the run's list).
    CalNodes,
    /// Calamity class a kept for the run: its target kind, -1 for no class.
    CalTargetKind,
    /// The kept class as a unit calamity: `IsValidTarget(unit a, unit b)` (0 when it is none).
    CalValidTarget,
    /// The kept class as a location calamity: `IsValidLocation(unit a, b, c)` (0 when it is none).
    CalValidLocation,
    /// Unit a casts the first kept technology of player d's whose node holds its type at unit b (-1: none) or tile
    /// (c, e).
    Cast,
    /// Unit a taken off the map (the Task-Area effect with an unset area).
    AreaTakeOffMap,
    /// Off-map unit a placed in the task area (the object's area check pointed at it for the placement).
    AreaPlace,
    /// Unit a unloads at tile (b, c)'s f32s when it is a loaded transport that can, else moves there.
    Unload,
    /// `gWorld.UpdateActiveUnits()`.
    UpdateActive,
    /// The placement's location = (a, b)'s f32s.
    AreaLocation,
    /// `gPhysics->GetRandom(a, b)` (both inclusive; the physics stream).
    CuRandom,
    /// The context unit's value `a` (`EE_SCENARIO_CU_*`; floats as their bits).
    CuValue,
    /// The context unit's value `a` set to `b` (`EE_SCENARIO_CU_*`, the writable ones; the C++ statement of each).
    CuSet,
    /// Whether player a has an upgrade of unit type b (`GetUpgrade(b) != NULL`; 1/0).
    CaUpgrade,
    /// Player a's upgrade of type b: attribute c's current value (a `long`, a `float`'s bits, the animal AI flag).
    CaValue,
    /// Player a's upgrade of type b: attribute c's class base as the percent reads it (a `float`'s bits).
    CaBase,
    /// Player a's upgrade of type b: attribute c set to d (a `long` or a `float`'s bits; the range and velocity through
    /// their setters, the line of sight between its units' sight off and on, the animal AI flag into the herds too).
    CaSet,
    /// `AddV134Effect` of the Unit-Attribute effect for player a's upgrade of type b: attribute c, percent d, amount e,
    /// mode f.
    CaPending,
    /// TEST ONLY: the SMCU record (kind 1) for player a (-1 none), type b (-1 no upgrade), attribute c (the percent flag
    /// in bit 32), amount d, mode e, the seed before f.
    CaCapture,
    /// `SMEUnit(a)->GetPlayer()->DetachUnitFromAI(SMEUnit(a)->GetComplexUnit())`.
    Detach,
    /// `inRun->mGroup = new EEActiveGroup(SMEPlayer(a))`.
    GroupCreate,
    /// `SMEPlayer(a)->mPendingGroups.push_back(inRun->mGroup)`.
    GroupPend,
    /// `SMEComplex(a)->GetComplexUnit() != NULL`.
    HasComplex,
    /// `SMEComplex(a)->GetComplexUnit()->SetFlightTime(SMEComplex(a)->GetStats()->mFlightTime)`.
    ApplyRefuel,
    /// `SMEComplex(a)->GetComplexUnit()->SetAmmunition(SMEComplex(a)->GetUnitClass()->mAmmunition)`.
    ApplyRearm,
    /// `inRun->mFound[0] = theGroup->FindUnitWithFlags(kUnitKindCitizen)`, `[1]` the naval citizen's; `inRun->mFound[a]
    /// != NULL`; `inRun->mFound[a]->CanGather(SMEUnit(b), SMEUnit(b)->GetTileX(), SMEUnit(b)->GetTileY(), true, false)`.
    GroupFind,
    FoundCanGather,
    /// `theGroup->SpreadAroundTile(SMEUnit(a)->GetTileX(), SMEUnit(a)->GetTileY())`.
    GroupSpreadAtUnit,
    /// `theGroup->SpreadAroundUnit(SMEUnit(a), SMEUnit(a)->GetTileX(), SMEUnit(a)->GetTileY())`.
    GroupSpreadAround,
    /// `theGroup->ClearGoal()`.
    GroupClearGoal,
    /// The group's goal (`inRun->mGroupGoal`): `NewGather(SMEUnit(a), NULL, true)`, `NewAttackUnit(theGroup->GetFirstUnit(),
    /// SMEUnit(a), true, false)`, `NewGather(NULL, SMEUnit(a)->GetComplexUnit(), true)`, `NewLocation(GE2DPoint((float)(long)a,
    /// (float)(long)b), true, true, false, 0, false, 0)`, `NewPatrol(SMEUnit(a)->GetComplexUnit()->mPatrolGroup,
    /// SMEUnit(a)->GetComplexUnit(), true)`, `NewPatrol(true)`, `NewLocation(GE2DPoint(f(a), f(b)), true, c != 0, false, 0,
    /// false, 0)`, `NewExplore(true)`, `NewPatrol(inRun->mPatrol, inRun->mPatrolTarget, true)`.
    GoalGather,
    GoalAttack,
    GoalDropoff,
    GoalTile,
    GoalPatrolPoint,
    GoalPatrolNew,
    GoalMove,
    GoalExplore,
    GoalTownPatrol,
    /// `theGroup->SetGoal(inRun->mGroupGoal, false)`, `theGroup->mAction = a`, `theGroup->Plan()` (`SMEGroupGoal`).
    GroupSetGoal,
    GroupAction,
    GroupPlan,
    /// A unit's goal (`inRun->mUnitGoal`): `NewHealUnit(SMEComplex(a), true)`, `NewLocation(GE2DPoint(f(a), f(b)), true,
    /// c != 0, false, 0, false, 0)`, `NewCastCalamity(SMEComplex(a), SMEUnitOrNull(b), c, d, inRun->mCalamities[e],
    /// true)`, `NewUnloadTransport(SMEComplex(a), (long)f(b), (long)f(c), true)`, `NewLocation(f(a), f(b), 0, true, true,
    /// false, 0, false, 0)`, `NewLocation(&GE3DPoint(SMEComplex(a)'s location), true, true, true, f(b), false, false)`.
    UgoalHeal,
    UgoalLocation,
    UgoalCast,
    UgoalUnload,
    UgoalPoint,
    UgoalFace,
    /// `SMEComplex(a)->SetGoal(inRun->mUnitGoal, 0, 0)`; `inRun->mUnitGoal->CanUnloadAtDestination()`; `delete
    /// inRun->mUnitGoal`.
    UnitSetGoal,
    UgoalCanUnload,
    UgoalDelete,
    /// `SMEComplex(a)->GetGoal()->mKind`.
    GoalKind,
    /// `inRun->mGoal = EELoadGarrisonGoalCast(SMEComplex(a)->GetGoal())`, the transport's, `inRun->mGoal->AddLoadUnits(
    /// inRun->mLoad)`, `inRun->mGoal = EEUGRust::NewLoad(a, SMEComplex(b), inRun->mLoad, true)`.
    GoalCastGarrison,
    GoalCastTransport,
    GoalAddLoad,
    GoalNewLoad,
    /// `SMEComplex(a)->SetGoal(inRun->mGoal, 0, 0)` and with `inRun->mGoal->Clone()`.
    SetRunGoal,
    SetRunGoalClone,
    /// `theGroup->GetUnit(a) != SMEUnit(b)`; `inRun->mLoad.push_back(theGroup->GetUnit(a))`; the target's class's
    /// `FilterLoadable(&inRun->mLoad, SMEUnit(a)->GetComplexUnit(), &inRun->mRejected)`.
    GroupUnitIsNot,
    LoadPushGroupUnit,
    FilterLoadable,
    /// `theGroup->Finish()`, `theGroup->AddMember(inRun->mRejected[a], true)`.
    GroupFinish,
    GroupAddRejected,
    /// `SMEComplex(a)->OrderRepair(SMEUnit(b))`.
    OrderRepair,
    /// `EEPlayForLocalPlayer(SMEPlayer(a), theGroup->GetFirstUnit()->GetStats()->GetAcknowledgeSound(-1))`.
    ApplyAcknowledge,
    /// The group's first unit's `GetTileX()`, `GetTileY()`; `ee_units_pg_add_point` of the group goal's patrol group at
    /// the first unit's tile (`a` the kind) and at `f(b)`, `f(c)`; the first unit's player's `AddPatrolGroup` of it.
    FirstTileX,
    FirstTileY,
    PatrolAddFirst,
    PatrolAdd,
    FirstAddPatrol,
    /// `SMEComplex(a)->QueueGoal(EEUGRust::NewLocation(GE2DPoint(f(b), f(c)), true, d != 0, false, 0, false, 0), e)`;
    /// `SMEComplex(a)->mGoalQueues[b].AddTime(c)`.
    QueueLocation,
    QueueAddTime,
    /// The calamity nodes: `inRun->mCalamities.clear()`, `SMEPlayer(a)->GetTechTree()->GetNodeIDs(inRun->mNodeIDs)`,
    /// `inRun->mNodeIDs.size()`, node `b`'s `mData->mCalamity`, its `GetIsAvailable()`, `inRun->mCalamities.push_back(
    /// inRun->mNodeIDs[a])`, `inRun->mCalamities.size()`, whether `SMEPlayer(b)->GetTechTree()->Get(mCalamities[c])`
    /// contains `SMEComplex(a)`'s class's type.
    CalClear,
    NodeIds,
    NodeCount,
    NodeCalamity,
    ApplyNodeAvailable,
    CalPush,
    CalCount,
    CalContains,
    /// `inRun->mCalamity != NULL`, its `GetTargetKind()`, `IsValidTarget(SMEComplex(a), SMEUnit(b))`,
    /// `IsValidLocation(SMEComplex(a), b, c)`.
    CalHas,
    CalKind,
    CalIsValidTarget,
    CalIsValidLocation,
    /// `inRun->mPlace = GE2DPoint(f(a), f(b))`.
    PlaceSet,
    /// An area's `GetArea(a) != NULL`, `IsUnset()`, `IsOffMap()`; an object's `!= NULL`, `Evaluate(false)`.
    AreaExists,
    AreaUnset,
    AreaOffMap,
    ObjectExists,
    ApplyObjectEvaluate,
    /// The map tile (a, b): `!= NULL`, `mHeight`'s bits.
    TileExists,
    ApplyTileHeight,
    /// `inRun->mHeld = SMEUnit(a)`; its `Kill(a != 0, false, false)`, `mTileNode != NULL`, `GetPlayer()->KillUnit(it,
    /// false)`.
    Hold,
    HeldKill,
    HeldOnNode,
    HeldPlayerKill,
    /// `SMEComplex(a)`'s location's element (b, c), bits.
    LocationAt,
    /// `inRun->mFace = SMEComplex(a)->mPhysicalModel.GetLocation()`, `inRun->mFace.SetOrientationYPR(f(a), f(b), f(c))`,
    /// `SMEComplex(a)->SetTransformation(inRun->mFace, true)`, `inRun->mFacePoint = GE3DPoint(mFace's x, y, z)`,
    /// `SMEComplex(a)->PlaceOnGround(inRun->mFacePoint)`.
    FaceFromUnit,
    FaceOrient,
    FaceApply,
    FacePoint,
    ApplyPlaceOnGround,
    /// `gUIManager->GetMainGameForm() != NULL`; its `mRefreshGroup = true`.
    MainForm,
    RefreshGroup,
    /// `inRun->mGroup = new EEActiveGroup(SMEComplex(a)->mPlayer)`, `SMEComplex(a)->mPlayer->mPendingGroups.push_back(
    /// inRun->mGroup)` (a stance's group).
    UnitGroupCreate,
    UnitGroupPend,
    /// `theGroup->AddMember(SMEComplex(a), true)`.
    GroupAddComplex,
    /// `SMEComplex(a)->mIsLocked`, `= b != 0`; the gate's second and fourth parts (the `EEComplexUnit*`), a part's
    /// `mIsLocked` (a the part), `= b != 0` (world_views.rs answers the part's two).
    Locked,
    SetLocked,
    GateSecond,
    GateFourth,
    PartLocked,
    PartSetLocked,
    /// `(inRun->mTown = SMEComplex(a)->FindNearestTown()) != NULL`, `(inRun->mPatrol = inRun->mTown->mPatrolGroup) !=
    /// NULL`, `(inRun->mPatrolTarget = ee_units_pg_nearest(inRun->mPatrol, SMEComplex(a)'s tile)) != NULL`.
    TownFind,
    TownPatrol,
    PatrolNearest,
    /// `SMEComplex(a)->mBehavior == EEUnitBehavior::sTable[b]`; `= sTable[b]`.
    BehaviorIs,
    SetBehavior,
    /// `SMEPlayer(a)->SetGameResult(b)`; `gWorld.RemovePlayerFromGame(a != 0, b)`.
    SetGameResult,
    RemovePlayer,
    /// `gGraphics->PostFadeIn(3000)`, `PostFadeOut(3000)`.
    FadeIn,
    FadeOut,
    /// Player `a`'s node of the effect's technology: `mData->mMakesUnit`, `gUnitClassTable[mData->mUnitClass] != NULL`,
    /// `EEReplaceQueuedTechnology(player, that class, 100000)`, `GetTechTree()->MakeObsolete(mTechnology)`.
    TechMakesUnit,
    TechClassExists,
    TechReplaceQueued,
    TechObsolete,
    /// `SMEPlayer(a)->mSeesAll = b != 0`; `SMEPlayer(a) == gWorld.GetPlayer(gWorld.mCurrentPlayer)`;
    /// `gMiniMap->Redraw()`.
    SetSeesAll,
    PlayerIsCurrent,
    MinimapRedraw,
    /// `SMEPlayer(a)->mCivilization.AddPoints(b)`; `EESetCivBuilderButtonBlinking(true)`; the trumpets' sound object
    /// `!= NULL`, its `Play()`.
    CivAdd,
    CivBlink,
    Trumpets,
    TrumpetsPlay,
    /// A unit's raw tile (`mTile != NULL`, `mTileX`, `mTileY`) and its container's.
    UnitOnTile,
    UnitTileX,
    UnitTileY,
    UnitHasComplex,
    UnitInContainer,
    ContainerOnTile,
    ContainerTileX,
    ContainerTileY,
    /// `GetTrigger(a)->mConditionStartTime = b`, `mIsOn = b != 0`, `mHasFired = b != 0`.
    TriggerStart,
    ApplyTriggerOn,
    ApplyTriggerFired,
    /// `inRun->mGraphic = EEGraphicEffect::Get(a)` (its record, `EeDataGraphicEffectFields*`, or null), its
    /// `Load(false)`, its record's `mKind` (a the record: world_views.rs answers it).
    GfxGet,
    GfxLoad,
    GfxKind,
    /// The weather's tiles: `inRun->mTiles.clear()`, `.push_back(U2DPoint<long>(a, b))`,
    /// `gEffectManager->CreateWeatherEffect(inRun->mTiles, inRun->mGraphic, NULL)`.
    TilesClear,
    TilesPush,
    WeatherCreate,
    /// The map tile (a, b)'s `GetHeight()` bits, whether its terrain is deep or shallow water; `inRun->mPoint =
    /// GE3DPoint(f(a), f(b), f(c))`; `gEffectManager->CreatePlacedEffect(inRun->mPoint, inRun->mGraphic, NULL)`.
    TileGetHeight,
    TileWater,
    PointSet,
    PlacedCreate,
    /// `gWorld.mEnvironmentManager != NULL`, its `SetEnabled(a != 0)`.
    EnvExists,
    EnvSet,
    /// Computer player `a`'s toggles `SetActive` .. `SetCanGather` (`n`, n 0..7: active,
    /// cheating, attack, defend, build, explore, ignore others, gather) with `b != 0`.
    AiSetActive,
    AiSetCheating,
    AiSetAttack,
    AiSetDefense,
    AiSetBuilding,
    AiSetExploration,
    AiIgnoreOthers,
    AiSetGathering,
    /// Computer player `a`'s `SetFavoriteAirType(b)`, `SetFavoriteLandType(b)`, `SetFavoriteSeaType(b)`.
    AiFavoriteAir,
    AiFavoriteLand,
    AiFavoriteSea,
    /// `theCamera.SetZoom(f(a))`.
    CameraSetZoom,
    /// `SMEComplex(a)->StartAction(b)`; `SMEComplex(a)->GetUnitClass()->ActionChanged(SMEComplex(a))` (`SMEAction`).
    StartAction,
    ActionChanged,
    GroupFindNaval,
    Found,
    /// Task-Area's placement (`SMETakeOffMap`, `SMEPlaceInArea`) on unit `a` (`SMEUnit(a)->GetComplexUnit()` its complex
    /// unit) and the run's transformation `mT` (`inRun->mTransformation`): the complex class's `IsLandBuilding()`;
    /// `mT = location`; `Set2DPosition(U2DPoint<float>(mT.GetX(), mT.GetY()))`; the unit class's air traffic type and
    /// the complex class's `IsAirBase()`; `ee_units_atc_remove_airport` / `_add_airport` of the player's air traffic;
    /// the local player's selection holds it; `gUserInterface->PostMessage424Once()`; `TakeOffMap()`; the player's
    /// off-map info `!= NULL`, its `mReason = 2`; `mLastMapPosition = GE3DPoint(mT)`.
    LandBuilding,
    TFromUnit,
    Set2DFromT,
    Airport,
    AirportRemove,
    AirportAdd,
    SelectedLocally,
    Post424,
    TakeOffMap,
    OffMapInfo,
    OffMapReason,
    LastMapPosition,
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
    ObjSetInAreaCheck,
    ObjSetArea,
    ObjSetNearCheck,
    TaskAreaOffMap,
    TaskFindPlacement,
    TSetX,
    TSetY,
    TSetZ,
    TX,
    U0DcX,
    U0DcY,
    PlaceX,
    PlaceY,
    UnitAir,
    UnitZ,
    Cruise,
    GroundIdentity,
    GroundPosition,
    Pitches,
    Rolls,
    TerrainPitch,
    TerrainRoll,
    TOrientHeading,
    ContainerNull,
    ApplyTApply,
    UnloadCargo,
    TileSize,
    TSetLocation,
    Category,
    FlightTime,
    HomeBase,
    /// Modify Tech Tree's add (`SMETechAdd`) for player `a` and the effect's technology `t`: `t`, `EEEpochCount()`, the
    /// tree's `mEndEpoch`, `ResetEpochRange(mStartEpoch, t)`, node `t`'s `MakeAvailable()`, `mEpoch = 0`, `mObsoleteEpoch
    /// = EEEpochCount()`, `SetScenEditorObsoleted(false, false)`, `SetObsolete(false, false)`, `NeedsUnitMedia() == true
    /// && !mIsUnitMediaLoaded`, the player's `SetUnitClassMedia(its class, 0x7f)`, `mIsUnitMediaLoaded = true`,
    /// `mData->mKind`, the tree's `mEpochsBeforeWonders = 0`, `Research(t, NULL)`.
    EffectTech,
    EpochCount,
    TreeEndEpoch,
    TreeResetRange,
    TechMakeAvailable,
    TechEpochZero,
    TechObsoleteEpoch,
    TechScenObsoleted,
    TechSetObsolete,
    TechNeedsMedia,
    TechLoadMedia,
    TechMediaLoaded,
    ApplyTechKind,
    TreeWondersZero,
    TechResearch,
    /// Set Favorite Units' class tests (`SMEClassValue`, class `a`): `EEUnitClassCount()`, `gUnitClassTable[a] !=
    /// NULL`, its air and sea domains, `GetIsProjectile()`, `IsLandBuilding()`, `GetAttack() > 0`, `GetMaxVelocity() >
    /// 0`, `FliesOver()`, `GetCategory()`.
    ClassCount,
    ClassExists,
    ClassAir,
    ClassSea,
    ClassProjectile,
    ClassLandBuilding,
    ClassAttacks,
    ClassMoves,
    ClassFliesOver,
    ClassCategory,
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
    CreationClass,
    ObjectUnitClass,
    FindPlacement,
    CreationTechNode,
    CreationTechKind,
    LocationX,
    LocationY,
    LocationSet,
    PlanWall,
    PiecesFirst,
    PiecesClear,
    IsLandBuilding,
    Create,
    OnNode,
    SetBuilt,
    Air,
    CreationRefuel,
    CreationRearm,
    MapSize,
    TFrom,
    TOrient,
    CreationTApply,
    ComplexPower,
    SetPower,
    Pending,
    Flush,
    CreationPlaceOnGround,
    AttributeCheck,
    CreationChangeUnit,
    PushCreated,
    Sound,
    SoundLocal,
    CreationSoundPlay,
    /// `SMEPlayer(a0)`; player a0's `GetUpgrade(a1)`; upgrade a0 as its `EeUnitsUnitClassUpgradeFields*`; its
    /// `mUnitClass`; class a0 as its `EeUnitsUnitClassFields*`; player a0's `mPlayerID`.
    Player,
    Upgrade,
    UpgradeFields,
    AttributeClass,
    ClassFields,
    PlayerId,
    /// TEST ONLY: `EESMCaptureUnitChange(1, the 7 longs at a0, NULL, player a1, upgrade a2, (unsigned int)a3)`.
    Capture,
    /// `new EESMEffect`, effect a0 as its `EeScenarioEffectFields*`, `gWorld.mScenarioManager->AddV134Effect(*a0)`,
    /// `delete` a0.
    EffectNew,
    AttributeEffectFields,
    EffectAdd,
    EffectFree,
    /// Upgrade a0's `SetRange(float a1)`, `SetMaxVelocity(float a1)`.
    SetRange,
    SetVelocity,
    /// Player a0's `mFirstUnit`; unit a0's `mNext`, `mComplexUnit != NULL`, `mUnitClass`, `mComplexUnit->SightOffHere()`,
    /// `SightOnHere()`.
    AttributeFirstUnit,
    AttributeNextUnit,
    AttributeUnitComplex,
    UnitClass,
    SightOff,
    SightOn,
    /// Player a0 (`SMEPlayer`, as the original's unchecked `EEComputerPlayer*`) as its `EeCpFields*`; its
    /// `SetNextAttackTime(gPhysics->mGameTime)`.
    AiFields,
    AiNextAttackNow,
    /// Player a0's tech node a1 (`GetTechTree()->Get(a1)`); node a0's `mData->mMakesUnit`, `mIsResearched`,
    /// `mIsResearched = a1 != 0`, `GetIsAvailable()`.
    ReadTechNode,
    NodeMakesUnit,
    NodeResearched,
    NodeSetResearched,
    ReadNodeAvailable,
    /// The manager's `GetScenarioObject(a0)`, `FindObjectByID(a0)`; object a0's `Evaluate(0)`, `mHasAttributeCheck`,
    /// `mUnits.size()`, `GetUnitAt(a1)`, `GetAttribute()`, `GetIsAttributePercent()`, `GetUnitAttribute(a1, a2 != 0,
    /// unit a3, 0, 0)`.
    Object,
    FindObject,
    ReadObjectEvaluate,
    ObjectHasAttributeCheck,
    ObjectUnitCount,
    ObjectUnitAt,
    ObjectAttribute,
    ObjectAttributePercent,
    ObjectUnitAttribute,
    /// First unit id as an unsigned value, or -1 for an empty object.
    ObjectFirstUnit,
    /// `gWorld.GetUnit(a0)`; unit a0's `mUnitClass->GetUnitType()`.
    ReadUnit,
    UnitType,
    /// The manager's `GetTrigger(a0)`; trigger a0's `mHasFired`, `mIsOn`.
    Trigger,
    ReadTriggerFired,
    ReadTriggerOn,
    /// The manager's `GetCondition(a0)`, `FindConditionByID(a0)`; condition a0's `Evaluate()`, `mType`, `mPlayer`,
    /// `mAttribute`.
    Condition,
    FindCondition,
    ConditionEvaluate,
    ConditionType,
    ConditionPlayer,
    ConditionAttribute,
    /// Effect a0's `Copy(*the context's effect)`.
    EffectCopy,
    /// The context's effect as its `EeScenarioEffectFields*`.
    TextEffectFields,
    /// Player a0's `mEvents.AddEvent(U2DPoint<long>(a1, a2), 3, a0, -1, true)`.
    TextFlare,
    /// `EELoadSound("Sounds\\" + SMESoundPath() + the effect's mFileName, 0x31, *a0, *a1, 0)` (a0, a1 `unsigned
    /// long*`), `gSoundManager->RegisterOneShotSound(a0, a1)`.
    SoundLoad,
    SoundRegister,
    /// `EEUISCIFormManager::Get()`; the media strings' section a0 emptied, or appended `"\n"` and the effect's
    /// `mDescription`; `EESoundObject::Get(a0)`, its `Play()`; form a0's `SetBlinking(true)`.
    SciForm,
    SectionClear,
    SectionAppend,
    SoundObject,
    SoundPlay,
    FormBlink,
    /// `new EESMDialogMessage`; message a0's `mText += the run's mText`, `mDuration`, `mIsCinematic`, `mUnitType`,
    /// `mScrollSpeed`, `mUnitID` = a1, `mSound = SMESoundPath() + the effect's mFileName`; the manager's
    /// `AddMessage(*a0)`; `delete` a0; unit a0's `mUnitID`.
    MsgNew,
    MsgText,
    MsgDuration,
    MsgCinematic,
    MsgUnitType,
    MsgScroll,
    MsgUnitId,
    MsgSound,
    MsgAdd,
    MsgFree,
    UnitId,
    /// `gUserInterface->AddChatLogEntry(GEColor(), UWideString(), the run's mText, a0, 1)`; the chat text (a copy of
    /// the run's `mText`); `gUIManager->DisplayMessage(it, 1, NULL, NULL, true)`.
    TextChatLog,
    ChatText,
    TextChatBox,
    /// The run's `mCalamity = GetCalamityClass(a0)` (`!= NULL`); `GetCalamityType(a0, *a1)` (a1 a `long*`); the run's
    /// `mCalamity->GetTargetKind()`.
    TextCalClass,
    TextCalType,
    TextCalTargetKind,
    /// `new EECameraKey`; key a0's `mOffset = the camera's GetEndOffset()`, `GetUnitPoint(unit a1, mFocus)`,
    /// `GetUnitTurn(unit a1, mT40)`, `mWait` (float bits a1), `mChanged = a1 != 0`, `mRate` (float bits a1); the
    /// camera's `AddKey(*a0)`; `delete` a0.
    KeyNew,
    KeyOffset,
    KeyFocus,
    KeyTurn,
    KeyWait,
    KeyChanged,
    KeyRate,
    KeyAdd,
    KeyFree,
    /// Change Unit's, on the context's unit: the empty unit list (the C++'s local) cleared; `QueueGoal(EEUGRust::
    /// NewLoad(kGoalLoadGarrison, it, the list, false), 0)`; `StartAction(a0)`; its class's `ActionChanged(it)`;
    /// `Kill(0, 0, 0)`; `SetResourceAmount(0)`; its player's `UnitTaken(it, false)`, `KillUnit(it, false)`.
    CuUnitsClear,
    CuQueueGarrison,
    CuStartAction,
    CuActionChanged,
    CuKill,
    CuResourceZero,
    CuTaken,
    CuKillUnit,
    /// `gWorld.GetUnit((uint32_t)a0)`; unit a0's `GetHitPoints()`, `mUnitClass->mIsTree`, `mComplexUnit != NULL`,
    /// `mComplexUnit->mPreviousPart != NULL`.
    ObjectUnit,
    UnitHitPoints,
    UnitIsTree,
    ObjectUnitComplex,
    UnitCarried,
    /// `gWorld.mPlayers[a0]`; player a0's `mActiveGroup->Contains(unit a1's mComplexUnit)`, `mViewedUnit == unit a1`,
    /// `mFirstUnit`; unit a0's `mNext`.
    PlayerSlot,
    GroupContains,
    ViewedUnit,
    FirstPlayerUnit,
    ObjectNextUnit,
    /// The context's `mCursor`, its `mCursor = a0`, `SMChainUnit(a0)`.
    Cursor,
    SetCursor,
    ChainUnit,
    /// The manager's `GetArea(a0)`; area a0's `ContainsUnit(unit a1)`.
    Area,
    AreaContainsUnit,
    /// `gWorld.mMap->GetTile(a0, a1)`; tile a0's `mTerrainType`.
    Tile,
    TileTerrain,
    /// The bits of `EEGetFootprintDistance(unit a0 as complex, a1, a2, the longs at a3, a4)`; unit a0's
    /// `GetNearestFootprintTile(unit a1, the longs at a2, a3)`.
    FootprintDistance,
    NearestTile,
    /// Previous position of the context's complex unit.
    PreviousX,
    PreviousY,
    /// The context unit's complex unit's `mUnitVariables[a0]`; the bits of its `mPhysicalModel.GetScale()`.
    UnitVariable,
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
        Unit | CurrentPlayer | InCinematic | PlayerObserver | PlayerIsHuman | PlayerIsComputer | AreaState
        | AreaCenter | ObjectEvaluate | DialogIdle | Class | ObjectPick | TileHeight | CreateUnits | Kill
        | ClearGoals | ClearQueue | Action | SetDeletable | SetDisabled | SetCommandable | Convert | FaceTest
        | FaceSet | FaceGoal | RenameUnit | RenameClass | RefreshPanel | StanceExplore | Lock | StanceTownPatrol
        | Behavior | ChangeUnit | PlayerResult | ComputerSetActive | SetStance | NoticeTarget | Fade | TechAdd
        | TechRemove | AddPending | SeesAll | CivPoints | FlareUnitTile | Flare | TriggerSet | PlaySound
        | ChangeText | ExpandMessage | Dialogue | DisplayEmpty | ChatLog | ChatBox | SetTimeOfDay | TimeOfDayRuns
        | CalClass | CalType | CalCanCast | CalGlobal | CalLocation | CalUnit | CalTryUnit | GfxBegin | GfxWeather
        | GfxPlaced | GfxBetween | GfxUnit | GfxEnd | StartCinematic | SetGameSpeed | EndCinematic | TimedNotRun
        | Weather | AiToggle | AiFavorite | AiStore | AddPendingPlayer | CameraReset | CameraTurnReset | CameraZoom
        | CameraKey | CameraStart | CameraPoint | CameraMode | CameraMove | TaskPrepare | GroupNew | GroupAddTasked
        | GroupAdd | GroupCount | GroupUnit | GroupFirst | GroupKeepMobile | GroupCanGather | GroupGather
        | GroupAttack | CanHeal | Heal | LoadClear | LoadPush | LoadCount | LoadAt | LoadGoal | GoalValid | SetGoal
        | SetGoalClone | GoalDelete | LoadFilter | GoalLoadTile | RejectedCount | RejectedMove | GroupSpread
        | Repair | GroupDropoff | Acknowledge | GroupPatrolPoint | GroupPatrolTo | AirQueue | LocationGoal
        | GroupMove | CalNodes | CalTargetKind | CalValidTarget | CalValidLocation | Cast | AreaTakeOffMap
        | AreaPlace | Unload | UpdateActive | AreaLocation | CaUpgrade | CaValue | CaBase | CaSet | CaPending
        | CaCapture => R::Run,
        CuRandom | CuValue | CuSet => R::ChangeUnit,
        Detach | GroupCreate | GroupPend | HasComplex | ApplyRefuel | ApplyRearm | GroupFind | FoundCanGather
        | GroupSpreadAtUnit | GroupSpreadAround | GroupClearGoal | GoalGather | GoalAttack | GoalDropoff | GoalTile
        | GoalPatrolPoint | GoalPatrolNew | GoalMove | GoalExplore | GoalTownPatrol | GroupSetGoal | GroupAction
        | GroupPlan | UgoalHeal | UgoalLocation | UgoalCast | UgoalUnload | UgoalPoint | UgoalFace | UnitSetGoal
        | UgoalCanUnload | UgoalDelete | GoalKind | GoalCastGarrison | GoalCastTransport | GoalAddLoad
        | GoalNewLoad | SetRunGoal | SetRunGoalClone | GroupUnitIsNot | LoadPushGroupUnit | FilterLoadable
        | GroupFinish | GroupAddRejected | OrderRepair | ApplyAcknowledge | FirstTileX | FirstTileY
        | PatrolAddFirst | PatrolAdd | FirstAddPatrol | QueueLocation | QueueAddTime | CalClear | NodeIds
        | NodeCount | NodeCalamity | ApplyNodeAvailable | CalPush | CalCount | CalContains | CalHas | CalKind
        | CalIsValidTarget | CalIsValidLocation | PlaceSet | AreaExists | AreaUnset | AreaOffMap | ObjectExists
        | ApplyObjectEvaluate | TileExists | ApplyTileHeight | Hold | HeldKill | HeldOnNode | HeldPlayerKill
        | LocationAt | FaceFromUnit | FaceOrient | FaceApply | FacePoint | ApplyPlaceOnGround | MainForm
        | RefreshGroup | UnitGroupCreate | UnitGroupPend | GroupAddComplex | Locked | SetLocked | GateSecond
        | GateFourth | PartLocked | PartSetLocked | TownFind | TownPatrol | PatrolNearest | BehaviorIs
        | SetBehavior | SetGameResult | RemovePlayer | FadeIn | FadeOut | TechMakesUnit | TechClassExists
        | TechReplaceQueued | TechObsolete | SetSeesAll | PlayerIsCurrent | MinimapRedraw | CivAdd | CivBlink
        | Trumpets | TrumpetsPlay | UnitOnTile | UnitTileX | UnitTileY | UnitHasComplex | UnitInContainer
        | ContainerOnTile | ContainerTileX | ContainerTileY | TriggerStart | ApplyTriggerOn | ApplyTriggerFired
        | GfxGet | GfxLoad | GfxKind | TilesClear | TilesPush | WeatherCreate | TileGetHeight | TileWater
        | PointSet | PlacedCreate | EnvExists | EnvSet | AiSetActive | AiSetCheating | AiSetAttack | AiSetDefense
        | AiSetBuilding | AiSetExploration | AiIgnoreOthers | AiSetGathering | AiFavoriteAir | AiFavoriteLand
        | AiFavoriteSea | CameraSetZoom | StartAction | ActionChanged | GroupFindNaval | Found | LandBuilding
        | TFromUnit | Set2DFromT | Airport | AirportRemove | AirportAdd | SelectedLocally | Post424 | TakeOffMap
        | OffMapInfo | OffMapReason | LastMapPosition | ObjInAreaCheck | ObjArea | ObjNearCheck | ObjSetInAreaCheck
        | ObjSetArea | ObjSetNearCheck | TaskAreaOffMap | TaskFindPlacement | TSetX | TSetY | TSetZ | TX | U0DcX
        | U0DcY | PlaceX | PlaceY | UnitAir | UnitZ | Cruise | GroundIdentity | GroundPosition | Pitches | Rolls
        | TerrainPitch | TerrainRoll | TOrientHeading | ContainerNull | ApplyTApply | UnloadCargo | TileSize
        | TSetLocation | Category | FlightTime | HomeBase | EffectTech | EpochCount | TreeEndEpoch | TreeResetRange
        | TechMakeAvailable | TechEpochZero | TechObsoleteEpoch | TechScenObsoleted | TechSetObsolete
        | TechNeedsMedia | TechLoadMedia | TechMediaLoaded | ApplyTechKind | TreeWondersZero | TechResearch
        | ClassCount | ClassExists | ClassAir | ClassSea | ClassProjectile | ClassLandBuilding | ClassAttacks
        | ClassMoves | ClassFliesOver | ClassCategory | TY | EffectTaskArea => R::Atom,
        CreationClass
        | ObjectUnitClass
        | FindPlacement
        | CreationTechNode
        | CreationTechKind
        | LocationX
        | LocationY
        | LocationSet
        | PlanWall
        | PiecesFirst
        | PiecesClear
        | IsLandBuilding
        | Create
        | OnNode
        | SetBuilt
        | Air
        | CreationRefuel
        | CreationRearm
        | MapSize
        | TFrom
        | TOrient
        | CreationTApply
        | ComplexPower
        | SetPower
        | Pending
        | Flush
        | CreationPlaceOnGround
        | AttributeCheck
        | CreationChangeUnit
        | PushCreated
        | Sound
        | SoundLocal
        | CreationSoundPlay => R::Create,
        Player
        | Upgrade
        | UpgradeFields
        | AttributeClass
        | ClassFields
        | PlayerId
        | Capture
        | EffectNew
        | AttributeEffectFields
        | EffectAdd
        | EffectFree
        | SetRange
        | SetVelocity
        | AttributeFirstUnit
        | AttributeNextUnit
        | AttributeUnitComplex
        | UnitClass
        | SightOff
        | SightOn
        | AiFields
        | AiNextAttackNow => R::Class,
        ReadTechNode
        | NodeMakesUnit
        | NodeResearched
        | NodeSetResearched
        | ReadNodeAvailable
        | Object
        | FindObject
        | ReadObjectEvaluate
        | ObjectHasAttributeCheck
        | ObjectUnitCount
        | ObjectUnitAt
        | ObjectAttribute
        | ObjectAttributePercent
        | ObjectUnitAttribute
        | ObjectFirstUnit
        | ReadUnit
        | UnitType
        | Trigger
        | ReadTriggerFired
        | ReadTriggerOn
        | Condition
        | FindCondition
        | ConditionEvaluate
        | ConditionType
        | ConditionPlayer
        | ConditionAttribute
        | EffectCopy => R::Read,
        TextEffectFields | TextFlare | SoundLoad | SoundRegister | SciForm | SectionClear | SectionAppend
        | SoundObject | SoundPlay | FormBlink | MsgNew | MsgText | MsgDuration | MsgCinematic | MsgUnitType
        | MsgScroll | MsgUnitId | MsgSound | MsgAdd | MsgFree | UnitId | TextChatLog | ChatText | TextChatBox
        | TextCalClass | TextCalType | TextCalTargetKind | KeyNew | KeyOffset | KeyFocus | KeyTurn | KeyWait
        | KeyChanged | KeyRate | KeyAdd | KeyFree | CuUnitsClear | CuQueueGarrison | CuStartAction
        | CuActionChanged | CuKill | CuResourceZero | CuTaken | CuKillUnit => R::Text,
        ObjectUnit | UnitHitPoints | UnitIsTree | ObjectUnitComplex | UnitCarried | PlayerSlot | GroupContains
        | ViewedUnit | FirstPlayerUnit | ObjectNextUnit | Cursor | SetCursor | ChainUnit | Area | AreaContainsUnit
        | Tile | TileTerrain | FootprintDistance | NearestTile | PreviousX | PreviousY | UnitVariable | UnitScale => {
            R::Object
        }
    }
}

#[cfg(test)]
impl std::fmt::Display for WorldOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let id = match self {
            WorldOp::Unit => 0,
            WorldOp::CurrentPlayer => 1,
            WorldOp::InCinematic => 2,
            WorldOp::PlayerObserver => 3,
            WorldOp::PlayerIsHuman => 4,
            WorldOp::PlayerIsComputer => 5,
            WorldOp::AreaState => 6,
            WorldOp::AreaCenter => 7,
            WorldOp::ObjectEvaluate => 8,
            WorldOp::DialogIdle => 9,
            WorldOp::Class => 10,
            WorldOp::ObjectPick => 11,
            WorldOp::TileHeight => 12,
            WorldOp::CreateUnits => 20,
            WorldOp::Kill => 21,
            WorldOp::ClearGoals => 22,
            WorldOp::ClearQueue => 23,
            WorldOp::Action => 24,
            WorldOp::SetDeletable => 25,
            WorldOp::SetDisabled => 26,
            WorldOp::SetCommandable => 27,
            WorldOp::Convert => 28,
            WorldOp::FaceTest => 29,
            WorldOp::FaceSet => 30,
            WorldOp::FaceGoal => 31,
            WorldOp::RenameUnit => 32,
            WorldOp::RenameClass => 33,
            WorldOp::RefreshPanel => 34,
            WorldOp::StanceExplore => 35,
            WorldOp::Lock => 36,
            WorldOp::StanceTownPatrol => 37,
            WorldOp::Behavior => 38,
            WorldOp::ChangeUnit => 39,
            WorldOp::PlayerResult => 42,
            WorldOp::ComputerSetActive => 43,
            WorldOp::SetStance => 44,
            WorldOp::NoticeTarget => 45,
            WorldOp::Fade => 46,
            WorldOp::TechAdd => 47,
            WorldOp::TechRemove => 48,
            WorldOp::AddPending => 49,
            WorldOp::SeesAll => 50,
            WorldOp::CivPoints => 51,
            WorldOp::FlareUnitTile => 52,
            WorldOp::Flare => 53,
            WorldOp::TriggerSet => 54,
            WorldOp::PlaySound => 55,
            WorldOp::ChangeText => 56,
            WorldOp::ExpandMessage => 57,
            WorldOp::Dialogue => 58,
            WorldOp::DisplayEmpty => 59,
            WorldOp::ChatLog => 60,
            WorldOp::ChatBox => 61,
            WorldOp::SetTimeOfDay => 62,
            WorldOp::TimeOfDayRuns => 63,
            WorldOp::CalClass => 64,
            WorldOp::CalType => 65,
            WorldOp::CalCanCast => 66,
            WorldOp::CalGlobal => 67,
            WorldOp::CalLocation => 68,
            WorldOp::CalUnit => 69,
            WorldOp::CalTryUnit => 70,
            WorldOp::GfxBegin => 71,
            WorldOp::GfxWeather => 72,
            WorldOp::GfxPlaced => 73,
            WorldOp::GfxBetween => 74,
            WorldOp::GfxUnit => 75,
            WorldOp::GfxEnd => 76,
            WorldOp::StartCinematic => 77,
            WorldOp::SetGameSpeed => 78,
            WorldOp::EndCinematic => 79,
            WorldOp::TimedNotRun => 80,
            WorldOp::Weather => 81,
            WorldOp::AiToggle => 82,
            WorldOp::AiFavorite => 83,
            WorldOp::AiStore => 84,
            WorldOp::AddPendingPlayer => 85,
            WorldOp::CameraReset => 86,
            WorldOp::CameraTurnReset => 87,
            WorldOp::CameraZoom => 88,
            WorldOp::CameraKey => 89,
            WorldOp::CameraStart => 90,
            WorldOp::CameraPoint => 91,
            WorldOp::CameraMode => 92,
            WorldOp::CameraMove => 93,
            WorldOp::TaskPrepare => 140,
            WorldOp::GroupNew => 141,
            WorldOp::GroupAddTasked => 142,
            WorldOp::GroupAdd => 143,
            WorldOp::GroupCount => 144,
            WorldOp::GroupUnit => 145,
            WorldOp::GroupFirst => 146,
            WorldOp::GroupKeepMobile => 147,
            WorldOp::GroupCanGather => 148,
            WorldOp::GroupGather => 149,
            WorldOp::GroupAttack => 150,
            WorldOp::CanHeal => 151,
            WorldOp::Heal => 152,
            WorldOp::LoadClear => 153,
            WorldOp::LoadPush => 154,
            WorldOp::LoadCount => 155,
            WorldOp::LoadAt => 156,
            WorldOp::LoadGoal => 157,
            WorldOp::GoalValid => 158,
            WorldOp::SetGoal => 159,
            WorldOp::SetGoalClone => 160,
            WorldOp::GoalDelete => 161,
            WorldOp::LoadFilter => 162,
            WorldOp::GoalLoadTile => 163,
            WorldOp::RejectedCount => 164,
            WorldOp::RejectedMove => 165,
            WorldOp::GroupSpread => 166,
            WorldOp::Repair => 167,
            WorldOp::GroupDropoff => 168,
            WorldOp::Acknowledge => 169,
            WorldOp::GroupPatrolPoint => 170,
            WorldOp::GroupPatrolTo => 171,
            WorldOp::AirQueue => 172,
            WorldOp::LocationGoal => 173,
            WorldOp::GroupMove => 174,
            WorldOp::CalNodes => 175,
            WorldOp::CalTargetKind => 176,
            WorldOp::CalValidTarget => 177,
            WorldOp::CalValidLocation => 178,
            WorldOp::Cast => 179,
            WorldOp::AreaTakeOffMap => 180,
            WorldOp::AreaPlace => 181,
            WorldOp::Unload => 182,
            WorldOp::UpdateActive => 183,
            WorldOp::AreaLocation => 184,
            WorldOp::CuRandom => 190,
            WorldOp::CuValue => 191,
            WorldOp::CuSet => 192,
            WorldOp::CaUpgrade => 193,
            WorldOp::CaValue => 194,
            WorldOp::CaBase => 195,
            WorldOp::CaSet => 196,
            WorldOp::CaPending => 197,
            WorldOp::CaCapture => 198,
            WorldOp::Detach => 400,
            WorldOp::GroupCreate => 401,
            WorldOp::GroupPend => 402,
            WorldOp::HasComplex => 403,
            WorldOp::ApplyRefuel => 404,
            WorldOp::ApplyRearm => 405,
            WorldOp::GroupFind => 406,
            WorldOp::FoundCanGather => 407,
            WorldOp::GroupSpreadAtUnit => 408,
            WorldOp::GroupSpreadAround => 409,
            WorldOp::GroupClearGoal => 410,
            WorldOp::GoalGather => 411,
            WorldOp::GoalAttack => 412,
            WorldOp::GoalDropoff => 413,
            WorldOp::GoalTile => 414,
            WorldOp::GoalPatrolPoint => 415,
            WorldOp::GoalPatrolNew => 416,
            WorldOp::GoalMove => 417,
            WorldOp::GoalExplore => 418,
            WorldOp::GoalTownPatrol => 419,
            WorldOp::GroupSetGoal => 420,
            WorldOp::GroupAction => 421,
            WorldOp::GroupPlan => 422,
            WorldOp::UgoalHeal => 423,
            WorldOp::UgoalLocation => 424,
            WorldOp::UgoalCast => 425,
            WorldOp::UgoalUnload => 426,
            WorldOp::UgoalPoint => 427,
            WorldOp::UgoalFace => 428,
            WorldOp::UnitSetGoal => 429,
            WorldOp::UgoalCanUnload => 430,
            WorldOp::UgoalDelete => 431,
            WorldOp::GoalKind => 432,
            WorldOp::GoalCastGarrison => 433,
            WorldOp::GoalCastTransport => 434,
            WorldOp::GoalAddLoad => 435,
            WorldOp::GoalNewLoad => 436,
            WorldOp::SetRunGoal => 437,
            WorldOp::SetRunGoalClone => 438,
            WorldOp::GroupUnitIsNot => 439,
            WorldOp::LoadPushGroupUnit => 440,
            WorldOp::FilterLoadable => 441,
            WorldOp::GroupFinish => 442,
            WorldOp::GroupAddRejected => 443,
            WorldOp::OrderRepair => 444,
            WorldOp::ApplyAcknowledge => 445,
            WorldOp::FirstTileX => 446,
            WorldOp::FirstTileY => 447,
            WorldOp::PatrolAddFirst => 448,
            WorldOp::PatrolAdd => 449,
            WorldOp::FirstAddPatrol => 450,
            WorldOp::QueueLocation => 451,
            WorldOp::QueueAddTime => 452,
            WorldOp::CalClear => 453,
            WorldOp::NodeIds => 454,
            WorldOp::NodeCount => 455,
            WorldOp::NodeCalamity => 456,
            WorldOp::ApplyNodeAvailable => 457,
            WorldOp::CalPush => 458,
            WorldOp::CalCount => 459,
            WorldOp::CalContains => 460,
            WorldOp::CalHas => 461,
            WorldOp::CalKind => 462,
            WorldOp::CalIsValidTarget => 463,
            WorldOp::CalIsValidLocation => 464,
            WorldOp::PlaceSet => 465,
            WorldOp::AreaExists => 466,
            WorldOp::AreaUnset => 467,
            WorldOp::AreaOffMap => 468,
            WorldOp::ObjectExists => 469,
            WorldOp::ApplyObjectEvaluate => 470,
            WorldOp::TileExists => 471,
            WorldOp::ApplyTileHeight => 472,
            WorldOp::Hold => 473,
            WorldOp::HeldKill => 474,
            WorldOp::HeldOnNode => 475,
            WorldOp::HeldPlayerKill => 476,
            WorldOp::LocationAt => 477,
            WorldOp::FaceFromUnit => 479,
            WorldOp::FaceOrient => 480,
            WorldOp::FaceApply => 481,
            WorldOp::FacePoint => 482,
            WorldOp::ApplyPlaceOnGround => 483,
            WorldOp::MainForm => 484,
            WorldOp::RefreshGroup => 485,
            WorldOp::UnitGroupCreate => 486,
            WorldOp::UnitGroupPend => 487,
            WorldOp::GroupAddComplex => 488,
            WorldOp::Locked => 489,
            WorldOp::SetLocked => 490,
            WorldOp::GateSecond => 491,
            WorldOp::GateFourth => 492,
            WorldOp::PartLocked => 493,
            WorldOp::PartSetLocked => 494,
            WorldOp::TownFind => 495,
            WorldOp::TownPatrol => 496,
            WorldOp::PatrolNearest => 497,
            WorldOp::BehaviorIs => 498,
            WorldOp::SetBehavior => 499,
            WorldOp::SetGameResult => 500,
            WorldOp::RemovePlayer => 501,
            WorldOp::FadeIn => 502,
            WorldOp::FadeOut => 503,
            WorldOp::TechMakesUnit => 504,
            WorldOp::TechClassExists => 505,
            WorldOp::TechReplaceQueued => 506,
            WorldOp::TechObsolete => 507,
            WorldOp::SetSeesAll => 508,
            WorldOp::PlayerIsCurrent => 509,
            WorldOp::MinimapRedraw => 510,
            WorldOp::CivAdd => 511,
            WorldOp::CivBlink => 512,
            WorldOp::Trumpets => 513,
            WorldOp::TrumpetsPlay => 514,
            WorldOp::UnitOnTile => 515,
            WorldOp::UnitTileX => 516,
            WorldOp::UnitTileY => 517,
            WorldOp::UnitHasComplex => 518,
            WorldOp::UnitInContainer => 519,
            WorldOp::ContainerOnTile => 520,
            WorldOp::ContainerTileX => 521,
            WorldOp::ContainerTileY => 522,
            WorldOp::TriggerStart => 523,
            WorldOp::ApplyTriggerOn => 524,
            WorldOp::ApplyTriggerFired => 525,
            WorldOp::GfxGet => 534,
            WorldOp::GfxLoad => 535,
            WorldOp::GfxKind => 536,
            WorldOp::TilesClear => 537,
            WorldOp::TilesPush => 538,
            WorldOp::WeatherCreate => 539,
            WorldOp::TileGetHeight => 540,
            WorldOp::TileWater => 541,
            WorldOp::PointSet => 542,
            WorldOp::PlacedCreate => 543,
            WorldOp::EnvExists => 544,
            WorldOp::EnvSet => 545,
            WorldOp::AiSetActive => 546,
            WorldOp::AiSetCheating => 547,
            WorldOp::AiSetAttack => 548,
            WorldOp::AiSetDefense => 549,
            WorldOp::AiSetBuilding => 550,
            WorldOp::AiSetExploration => 551,
            WorldOp::AiIgnoreOthers => 552,
            WorldOp::AiSetGathering => 553,
            WorldOp::AiFavoriteAir => 554,
            WorldOp::AiFavoriteLand => 555,
            WorldOp::AiFavoriteSea => 556,
            WorldOp::CameraSetZoom => 557,
            WorldOp::StartAction => 558,
            WorldOp::ActionChanged => 559,
            WorldOp::GroupFindNaval => 560,
            WorldOp::Found => 561,
            WorldOp::LandBuilding => 562,
            WorldOp::TFromUnit => 563,
            WorldOp::Set2DFromT => 564,
            WorldOp::Airport => 565,
            WorldOp::AirportRemove => 566,
            WorldOp::AirportAdd => 567,
            WorldOp::SelectedLocally => 568,
            WorldOp::Post424 => 569,
            WorldOp::TakeOffMap => 570,
            WorldOp::OffMapInfo => 571,
            WorldOp::OffMapReason => 572,
            WorldOp::LastMapPosition => 573,
            WorldOp::ObjInAreaCheck => 574,
            WorldOp::ObjArea => 575,
            WorldOp::ObjNearCheck => 576,
            WorldOp::ObjSetInAreaCheck => 577,
            WorldOp::ObjSetArea => 578,
            WorldOp::ObjSetNearCheck => 579,
            WorldOp::TaskAreaOffMap => 580,
            WorldOp::TaskFindPlacement => 581,
            WorldOp::TSetX => 582,
            WorldOp::TSetY => 583,
            WorldOp::TSetZ => 584,
            WorldOp::TX => 585,
            WorldOp::U0DcX => 586,
            WorldOp::U0DcY => 587,
            WorldOp::PlaceX => 588,
            WorldOp::PlaceY => 589,
            WorldOp::UnitAir => 592,
            WorldOp::UnitZ => 593,
            WorldOp::Cruise => 594,
            WorldOp::GroundIdentity => 595,
            WorldOp::GroundPosition => 596,
            WorldOp::Pitches => 597,
            WorldOp::Rolls => 598,
            WorldOp::TerrainPitch => 599,
            WorldOp::TerrainRoll => 600,
            WorldOp::TOrientHeading => 601,
            WorldOp::ContainerNull => 602,
            WorldOp::ApplyTApply => 603,
            WorldOp::UnloadCargo => 604,
            WorldOp::TileSize => 605,
            WorldOp::TSetLocation => 606,
            WorldOp::Category => 607,
            WorldOp::FlightTime => 608,
            WorldOp::HomeBase => 609,
            WorldOp::EffectTech => 610,
            WorldOp::EpochCount => 611,
            WorldOp::TreeEndEpoch => 612,
            WorldOp::TreeResetRange => 613,
            WorldOp::TechMakeAvailable => 614,
            WorldOp::TechEpochZero => 615,
            WorldOp::TechObsoleteEpoch => 616,
            WorldOp::TechScenObsoleted => 617,
            WorldOp::TechSetObsolete => 618,
            WorldOp::TechNeedsMedia => 619,
            WorldOp::TechLoadMedia => 620,
            WorldOp::TechMediaLoaded => 621,
            WorldOp::ApplyTechKind => 622,
            WorldOp::TreeWondersZero => 623,
            WorldOp::TechResearch => 624,
            WorldOp::ClassCount => 625,
            WorldOp::ClassExists => 626,
            WorldOp::ClassAir => 627,
            WorldOp::ClassSea => 628,
            WorldOp::ClassProjectile => 629,
            WorldOp::ClassLandBuilding => 630,
            WorldOp::ClassAttacks => 631,
            WorldOp::ClassMoves => 632,
            WorldOp::ClassFliesOver => 633,
            WorldOp::ClassCategory => 634,
            WorldOp::TY => 635,
            WorldOp::EffectTaskArea => 636,
            WorldOp::CreationClass => 700,
            WorldOp::ObjectUnitClass => 701,
            WorldOp::FindPlacement => 702,
            WorldOp::CreationTechNode => 703,
            WorldOp::CreationTechKind => 704,
            WorldOp::LocationX => 705,
            WorldOp::LocationY => 706,
            WorldOp::LocationSet => 707,
            WorldOp::PlanWall => 708,
            WorldOp::PiecesFirst => 709,
            WorldOp::PiecesClear => 710,
            WorldOp::IsLandBuilding => 711,
            WorldOp::Create => 712,
            WorldOp::OnNode => 713,
            WorldOp::SetBuilt => 714,
            WorldOp::Air => 715,
            WorldOp::CreationRefuel => 716,
            WorldOp::CreationRearm => 717,
            WorldOp::MapSize => 718,
            WorldOp::TFrom => 719,
            WorldOp::TOrient => 720,
            WorldOp::CreationTApply => 721,
            WorldOp::ComplexPower => 722,
            WorldOp::SetPower => 723,
            WorldOp::Pending => 724,
            WorldOp::Flush => 725,
            WorldOp::CreationPlaceOnGround => 726,
            WorldOp::AttributeCheck => 727,
            WorldOp::CreationChangeUnit => 728,
            WorldOp::PushCreated => 729,
            WorldOp::Sound => 730,
            WorldOp::SoundLocal => 731,
            WorldOp::CreationSoundPlay => 732,
            WorldOp::Player => 740,
            WorldOp::Upgrade => 741,
            WorldOp::UpgradeFields => 742,
            WorldOp::AttributeClass => 743,
            WorldOp::ClassFields => 744,
            WorldOp::PlayerId => 745,
            WorldOp::Capture => 746,
            WorldOp::EffectNew => 747,
            WorldOp::AttributeEffectFields => 748,
            WorldOp::EffectAdd => 749,
            WorldOp::EffectFree => 750,
            WorldOp::SetRange => 751,
            WorldOp::SetVelocity => 752,
            WorldOp::AttributeFirstUnit => 753,
            WorldOp::AttributeNextUnit => 754,
            WorldOp::AttributeUnitComplex => 755,
            WorldOp::UnitClass => 756,
            WorldOp::SightOff => 757,
            WorldOp::SightOn => 758,
            WorldOp::AiFields => 764,
            WorldOp::AiNextAttackNow => 765,
            WorldOp::ReadTechNode => 770,
            WorldOp::NodeMakesUnit => 771,
            WorldOp::NodeResearched => 772,
            WorldOp::NodeSetResearched => 773,
            WorldOp::ReadNodeAvailable => 774,
            WorldOp::Object => 775,
            WorldOp::FindObject => 776,
            WorldOp::ReadObjectEvaluate => 777,
            WorldOp::ObjectHasAttributeCheck => 778,
            WorldOp::ObjectUnitCount => 779,
            WorldOp::ObjectUnitAt => 780,
            WorldOp::ObjectAttribute => 781,
            WorldOp::ObjectAttributePercent => 782,
            WorldOp::ObjectUnitAttribute => 783,
            WorldOp::ObjectFirstUnit => 784,
            WorldOp::ReadUnit => 788,
            WorldOp::UnitType => 789,
            WorldOp::Trigger => 790,
            WorldOp::ReadTriggerFired => 791,
            WorldOp::ReadTriggerOn => 792,
            WorldOp::Condition => 795,
            WorldOp::FindCondition => 796,
            WorldOp::ConditionEvaluate => 797,
            WorldOp::ConditionType => 798,
            WorldOp::ConditionPlayer => 799,
            WorldOp::ConditionAttribute => 800,
            WorldOp::EffectCopy => 801,
            WorldOp::TextEffectFields => 810,
            WorldOp::TextFlare => 811,
            WorldOp::SoundLoad => 812,
            WorldOp::SoundRegister => 813,
            WorldOp::SciForm => 814,
            WorldOp::SectionClear => 815,
            WorldOp::SectionAppend => 816,
            WorldOp::SoundObject => 817,
            WorldOp::SoundPlay => 818,
            WorldOp::FormBlink => 819,
            WorldOp::MsgNew => 820,
            WorldOp::MsgText => 821,
            WorldOp::MsgDuration => 822,
            WorldOp::MsgCinematic => 823,
            WorldOp::MsgUnitType => 824,
            WorldOp::MsgScroll => 825,
            WorldOp::MsgUnitId => 826,
            WorldOp::MsgSound => 827,
            WorldOp::MsgAdd => 828,
            WorldOp::MsgFree => 829,
            WorldOp::UnitId => 830,
            WorldOp::TextChatLog => 831,
            WorldOp::ChatText => 832,
            WorldOp::TextChatBox => 833,
            WorldOp::TextCalClass => 834,
            WorldOp::TextCalType => 835,
            WorldOp::TextCalTargetKind => 836,
            WorldOp::KeyNew => 837,
            WorldOp::KeyOffset => 838,
            WorldOp::KeyFocus => 839,
            WorldOp::KeyTurn => 840,
            WorldOp::KeyWait => 841,
            WorldOp::KeyChanged => 842,
            WorldOp::KeyRate => 843,
            WorldOp::KeyAdd => 844,
            WorldOp::KeyFree => 845,
            WorldOp::CuUnitsClear => 846,
            WorldOp::CuQueueGarrison => 847,
            WorldOp::CuStartAction => 848,
            WorldOp::CuActionChanged => 849,
            WorldOp::CuKill => 850,
            WorldOp::CuResourceZero => 851,
            WorldOp::CuTaken => 852,
            WorldOp::CuKillUnit => 853,
            WorldOp::ObjectUnit => 900,
            WorldOp::UnitHitPoints => 901,
            WorldOp::UnitIsTree => 902,
            WorldOp::ObjectUnitComplex => 903,
            WorldOp::UnitCarried => 904,
            WorldOp::PlayerSlot => 905,
            WorldOp::GroupContains => 906,
            WorldOp::ViewedUnit => 907,
            WorldOp::FirstPlayerUnit => 908,
            WorldOp::ObjectNextUnit => 909,
            WorldOp::Cursor => 910,
            WorldOp::SetCursor => 911,
            WorldOp::ChainUnit => 912,
            WorldOp::Area => 913,
            WorldOp::AreaContainsUnit => 914,
            WorldOp::Tile => 915,
            WorldOp::TileTerrain => 916,
            WorldOp::FootprintDistance => 917,
            WorldOp::NearestTile => 918,
            WorldOp::PreviousX => 927,
            WorldOp::PreviousY => 928,
            WorldOp::UnitVariable => 929,
            WorldOp::UnitScale => 930,
        };
        write!(f, "{id}")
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
        assert_eq!(route(WorldOp::CameraMove), R::Run);
        assert_eq!(route(WorldOp::CuRandom), R::ChangeUnit);
        assert_eq!(route(WorldOp::CuSet), R::ChangeUnit);
        assert_eq!(route(WorldOp::Player), R::Class);
        assert_eq!(route(WorldOp::AiNextAttackNow), R::Class);
        assert_eq!(route(WorldOp::ReadTechNode), R::Read);
        assert_eq!(route(WorldOp::EffectCopy), R::Read);
        assert_eq!(route(WorldOp::TextEffectFields), R::Text);
        assert_eq!(route(WorldOp::CuKillUnit), R::Text);
        assert_eq!(route(WorldOp::ObjectUnit), R::Object);
        assert_eq!(route(WorldOp::UnitScale), R::Object);
        assert_eq!(route(WorldOp::CreationClass), R::Create);
        assert_eq!(route(WorldOp::CreationSoundPlay), R::Create);
        assert_eq!(route(WorldOp::Detach), R::Atom);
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
