//! Typed record operations. Only plain reads and stores run under the world borrow.
mod changes;
mod queries;

use crate::game_ids::TerrainType;
#[cfg(test)]
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{PatrolGroupId, PlayerHandle, SoundInstanceHandle, UnitHandle, UnitSetHandle};
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::rec;
use crate::world::unit_fields::EeUnitsProductionEntry;
use crate::world::Player;
use crate::World;
use ee_data::known;

pub(super) use changes::passenger;
pub use changes::{Change, Field, Link};
pub(super) use queries::{AffectingGraphic, DeathSwap, LastAttack, ShootsOverWalls, SlotPlayer};
pub use queries::{LinkedUnit, Query};

/// A final release needs the virtual destructor after dropping the arena
/// borrow. Only surviving units can be inspected immediately.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) enum Release<R> {
    Retained(R),
    Complex(super::cu_life::PendingModelRelease),
    Simple,
}

/// Decrement during the edit which found the link. Only the last holder
/// needs a callback, and the link remains observable until that callback ends.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct FinalRelease {
    pub(super) unit: Option<UnitHandle>,
    pub(super) release: Release<()>,
}

impl FinalRelease {
    pub(crate) fn take(world: &mut World, unit: Option<UnitHandle>) -> Option<Self> {
        Self::from_step(super::step::UnitStep::for_tick(world, unit))
    }

    pub(crate) fn from_step(step: super::step::UnitStep<'_>) -> Option<Self> {
        let unit = step.handle;
        match step.release(|_, _| ())? {
            Release::Retained(()) => None,
            release => Some(Self { unit, release }),
        }
    }

    #[cfg(not(test))]
    pub(crate) fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        super::cu_fwd_view::finish_release(owner, self.unit, self.release, sim_world);
    }
}

impl super::step::UnitStep<'_> {
    /// Consecutive stores use the same resolved generation. Reacquire a
    /// step after any operation that invokes the host or releases a unit.
    pub(super) fn change(&mut self, change: Change) -> bool {
        let key = self.key.filter(|id| self.world.units().get(*id).is_some());
        change.apply_to(self.world, self.handle, key)
    }

    pub(crate) fn retain(&mut self) -> Option<crate::ids::UnitId> {
        let id = self.key?;
        self.world.units_mut().add_holder(id)?;
        Some(id)
    }

    /// Prepare the first FreeNode immediately on the final complex release.
    /// The model and its callbacks are handled after leaving this step.
    pub(super) fn release<R>(
        self,
        inspect: impl FnOnce(&crate::world::unit::Units, &crate::world::unit::Unit) -> R,
    ) -> Option<Release<R>> {
        let id = self.key?;
        let units = self.world.units_mut();
        let holders = units.release_holder(id)?;
        let unit = units.get(id)?;
        Some(if holders != 0 {
            Release::Retained(inspect(units, unit))
        } else if unit.rts.object_kind.is_complex() {
            Release::Complex(super::cu_life::PendingModelRelease::free_parts(self))
        } else {
            Release::Simple
        })
    }
}

pub(super) fn production_entry(technology: TechnologyId, flag: i64) -> EeUnitsProductionEntry {
    EeUnitsProductionEntry { technology, flag: i32::from(flag != 0) }
}

/// Fields shared between lookups by unit, class handle and class table slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ClassField {
    Inactive,
    UnitType,
    Category,
    Circles,
    UnloadsAnywhere,
    TravelsBetweenPlanets,
    AirTrafficType,
    HasDeathSpawn,
    HasRemains,
    IsProjectile,
    GarrisonCapacity,
    TileSize,
    Domains,
    IsWall,
    ShootsHigh,
    #[cfg(test)]
    IsMelee,
    Family,
    Pitches,
    Rolls,
    Weight,
    #[cfg(test)]
    Technology,
    #[cfg(test)]
    AiKind,
    AirCategory,
}
impl ClassField {
    fn get(self, cls: &crate::world::UnitClass) -> i64 {
        match self {
            Self::Inactive => i64::from(cls.fields.is_inactive),
            Self::UnitType => cls.fields.unit_type.raw().into(),
            Self::Category => cls.fields.category as i64,
            Self::Circles => i64::from(cls.fields.has_role(ee_data::unit_roles::Role::Airplane)),
            Self::UnloadsAnywhere => i64::from(cls.fields.has_role(ee_data::unit_roles::Role::UnloadsAnywhere)),
            Self::TravelsBetweenPlanets => {
                i64::from(cls.fields.has_role(ee_data::unit_roles::Role::TravelsBetweenPlanets))
            }
            Self::AirTrafficType => i64::from(cls.fields.air_traffic_type),
            Self::HasDeathSpawn => i64::from(cls.links.death_spawn_class.is_some()),
            Self::HasRemains => i64::from(cls.links.remains_class.is_some()),
            Self::IsProjectile => i64::from(cls.fields.is_projectile),
            Self::GarrisonCapacity => i64::from(cls.fields.garrison_capacity),
            Self::TileSize => i64::from(cls.fields.tile_size),
            Self::Domains => i64::from(cls.fields.domains.bits()),
            Self::IsWall => i64::from(cls.fields.is_wall),
            Self::ShootsHigh => i64::from(cls.fields.shoots_high),
            #[cfg(test)]
            Self::IsMelee => i64::from(cls.fields.is_melee),
            Self::Family => cls.fields.family.raw().into(),
            Self::Pitches => i64::from(cls.fields.pitches_with_terrain),
            Self::Rolls => i64::from(cls.fields.rolls_with_terrain),
            Self::Weight => i64::from(cls.fields.weight),
            #[cfg(test)]
            Self::Technology => i64::from(TechnologyId::to_record(cls.fields.technology)),
            #[cfg(test)]
            Self::AiKind => cls.fields.ai_kind.number().into(),
            Self::AirCategory => i64::from(matches!(
                cls.fields.category,
                EEUnitCategory::kUnitCategorySubmergedNaval | EEUnitCategory::kUnitCategorySeaAnimal
            )),
        }
    }
}

// The enemies table is directional and indexed by the target's saved ID.
// Only placed players can participate in this lookup.
fn stance(from: Option<&Player>, to: Option<&Player>) -> i64 {
    match (from, to) {
        (Some(a), Some(b)) => i64::from(a.saved.enemies[b.player_id().index()]),
        _ => 0,
    }
}

/// Read exactly one record under the World borrow. Numeric fields retain their
/// native representation until the out-of-sync checksum or mock recorder.
pub trait RecordQuery: Copy {
    type Value;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> Self::Value;
    fn live_in(
        self,
        _owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Self::Value {
        self.resolve(sim_world, unit)
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, read: impl FnMut(Trace, u64, i64) -> i64) -> Self::Value;
}

/// Only a direct attack still needs the reentrant reach and line tests.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Threat {
    None,
    Direct(UnitHandle),
    Ground(UnitHandle),
    Forget,
}

impl Threat {
    fn ground(last: UnitHandle, dx: f32, dy: f32, radius: f32) -> Self {
        if dx * dx + dy * dy <= radius * radius {
            Self::Ground(last)
        } else {
            Self::Forget
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FloatField {
    Scale,
    InnerSphere,
    CruiseAltitude,
    ComplexScale,
    Growth,
    #[cfg(test)]
    Radius,
    Range,
    Attack,
    MaxVelocity,
    AreaEffect,
    LineOfSight,
    InverseMaxVelocity,
    ConversionResistance,
}

/// The type in the answer of [`ClassField::UnitType`]; a unit without a class answers 0.
pub(super) fn unit_type_in(answer: i64) -> Option<crate::ids::ClassId> {
    crate::ids::ClassId::from_record(i32::try_from(answer).ok()?)
}

#[cfg(test)]
mod recording {
    use super::*;
    /// Recorder keys are confined to the mock hosts. Indexed records log the
    /// index as a separate argument so a test can queue answers for each slot.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
    pub enum Trace {
        SetPlacedModel,
        DereferenceSound,
        ReferenceSound,
        StopSound,
        PlayFrameSound,
        ClearModel,
        AreaEffectRadius,
        DestroyHealEffect,
        DestroyFireEffect,
        DestroyConversionEffect,
        UnitStatsReset,
        UnitStatsLower,
        TakeOverLoad,
        CreateRemainsUnit,
        IgnoreTarget,
        TargetIgnored,
        CaptureIgnored,
        CanGetTo,
        TileContinentNonSpace,
        ContinentId,
        WaitingGatherer,
        QueuePushGoal,
        GoalSetQueueOwner,
        QueueGoal,
        NextWaypointPoint,
        SetGoal,
        FleeGoal,
        NewLocationGoal,
        GroundTarget,
        GoalReplace,
        ShowOnMinimap,
        SetGathering,
        SetAnimationModel,
        SetPartModel,
        ModelSound1,
        ModelSound2,
        SetFoundationModel,
        SetGraphicModel,
        AddGeneratedEffect,
        ClearAffecting,
        ClearGenerated,
        CopyLocation,
        InitializeCollision,
        ResetLocation,
        SetColor,
        SetHeightAtPoint,
        SetModelFrame,
        SetModelScale,
        SetModelXY,
        SetModelXYZ,
        SetTileScale,

        ApplyOf,
        ApplyTransformation,
        EffectTop,
        GroundPoint,
        LocationOut,
        PositionOf,
        SetLocation,
        TerrainPitch,
        TerrainRoll,
        TopPointOf,

        SetCommand,
        UnitSetPlanet,
        SetNextFrame,
        KeepMapPosition,
        LandContinent,
        ApplyCommand,
        RefundTechnology,
        SlotPlayer,
        PlayerViews,
        PlayerSelectedViews,
        PlayerUpdateSelection,
        PlayerClearSelectedViewed,
        SetOffMapReason,
        ClassIsAircraft,
        TransportDomains,
        TransportUnloadRange,
        TCaptureInReach,
        SCaptureCanReach,
        KillPart,
        KillUnit,
        UnitKill,
        UnitRemove,
        RemoveCloakEffect,
        RandomPointAhead,
        PartSetAway,
        InReachOf,
        GetPosition,
        DistanceSquaredToTile,
        UnitContainerDereference,
        HolderRelease,
        UnitInit,
        SoundParameters,
        HasSwimAnimation,
        IsSwimming,
        FanaticismPeriod,
        FanaticismParam,
        WorldCanReach,
        QueueUncaptured,
        KeepStrongest,
        ReleaseContainer,
        HeldClearHolder,
        HeldDereference,
        BuildTargetDereference,
        CitizenFrontDereference,
        CargoDereferenceAt,
        FirstQueueLen,
        QueueFrontGoal,
        QueueGoalCount,
        UnitGoalCount,
        QueueGoalAt,
        UnitGoalAt,
        GoalChanged,
        StatsAreaTemplate,
        ModelStartFrame,
        ModelLastFrame,
        ModelSound1Frame,
        ModelSound2Frame,
        GraphicStartFrame,
        GraphicFrameCount,
        GraphicLastFrame,
        RefundTotal,
        Resource,
        SetRefundTotal,
        FindContacts,
        ReplaceCargoWithThis,
        UnitStartAction,
        CargoAdded,
        CargoRemoved,
        CargoUnloaded,
        CanStandOn,
        MoveToTile,
        MoveToUpdate,
        TileDestination,
        MoveToLocation,
        CommandType,
        ScriptAction,
        UnitTile,
        GoalQueueCount,
        HoldPeer,
        CreateDeathUnit,
        StartAction,
        PlayEffect,
        ClearGoals,
        UpdateJit,
        KillCargo,
        CancelQueuedProduction,
        ReleaseFireEffect,
        ReleaseConversionEffect,
        UpdateCamouflage,
        UpdateCamouflageCommand,
        LinkPartTo,
        AddBuildTargetUnit,
        ReleaseCargo,
        TakeOffMap,
        SetAnimationState,
        UpdateWaterStateOff,
        ClearGatheredResource,
        ClearGoalQueue,
        PayInsurance,
        CopyAnimation,
        ClearHolder,
        SetOwner,
        ReleaseHealEffect,
        ReleaseSound,
        CopySound,
        SetAnimationFrame,
        CopyAnimationFrame,
        PatrolRemove,
        PatrolDereference,
        ReferenceOther,
        ClearReferences,
        ResetComplex,
        FreeNode,
        ResetRts,
        GeneratedCount,
        ResetUnit,
        ActionChanged,
        UnitActionChanged,
        UnitCopyFrom,
        HasCamouflage,
        CamouflageSet,
        AtcRemoveAirport,
        AtcRemoveCargo,
        AtcAddAirport,
        AtcClearAirportQueue,
        ApproachAttach,
        ModelFrame,
        UnitPlayer,
        HasPlayer,
        LocationX,
        LocationY,
        GoalKindOf,
        GoalIsBuild,
        RestoreBehavior,
        ResetLinks,
        InReach,
        PatrolReference,
        CloakedEnemy,
        NotCurrentPlayer,
        CurrentPlayerHandle,
        DropPath,
        DropFinishedGoals,
        IsTransport,
        IsAirBase,
        GameTime,
        UnitGoalQueueCount,
        QueuedGoal,
        RefreshGoals,
        RefreshActiveGoal,
        UnitTaken,
        UpdateFreeUnitPower,
        CanProduce,
        Pay,
        CanAfford,
        HeroCount,
        OffMapInfo,
        ActiveGroupHas,
        Deselect,
        IsLandBuilding,
        ScenarioGame,
        Random,
        TransportClass,
        TransportHasRoom,
        DisbandEffect,
        TeleportInEffect,
        ReferenceUnit,
        UnloadCargo,
        SightOnHere,
        AddDeadStatistic,
        UnitDeadStatistic,
        Dereference,
        UnitFreeNode,
        ShuttingDown,
        FloorCoordinate,
        FloatToLong,
        InsuranceSound,
        PlayAtVolume,
        Model,
        EffectDereference,
        Activate,
        ActivateUnit,
        DeactivateUnit,
        DeactivateThis,
        SwapKind,
        HasInsurance,
        HasParatroopers,
        CamouflageTiming2,
        CamouflageTiming,
        ResetStatistics,
        LowerStatistics,
        PostProductionUpdate,
        PostUnloadTechnology,
        PostLoadTechnology,
        ContinentCategory,
        ContinentById,
        ReloadRange,
        UnloadFailedText,
        CaptureIgnore,
        ContinentNonSpace,
        ContinentAt,
        MapSize,
        IsSpaceMap,
        AddEvent,
        GoalQueueClear,
        QueuePopFrontGoal,
        WaypointCount,
        CopyWaypoints,
        AttackGoalOf,
        AttackTargetIsThis,
        GroundGoalOf,
        BuildGoalTarget,
        GatherGoal,
        FindGatherSpot,
        SetUnloadTransport,
        GoalClone,
        GoalSuits,
        GoalStart,
        AbandonGoal,
        QueueAbandonFront,
        FreeCamera,
        CreateAreaEffect,
        UnitModelParts,
        GraphicNumParts,
        ScratchTilesShuffle,
        SInsuranceChatLine,
        TPmSetLocation,
        UnitSetTransformation,
        BallisticPitch,
        LineBlocked,
        UnloadCargoAt,
        UnloadCargoAtIndex,
        LineFromBlocked,
        ScratchRingCorners,
        ScratchSquareRing,
        GetInsurance,
        ResearchNode,
        ClassTechNode,
        CurrentNode,
        UnloadResearchMedia,
        NodeAvailable,
        NodeMakesUnit,
        NodeUnitClass,
        NodeBuildTime,
        SetNodeAllowed,
        NodeAllowed,
        NodeKind,
        UnitUpgrade,
        BuildTimeScale,
        UpgradeAreaTemplate,
        Read(Query),
        Linked(LinkedUnit),
        ReadFloat(FloatField),
        PeerFloat(FloatField),
        Peer(Query),
        PeerLinked(LinkedUnit),
        Link(Link),
        PeerLink(Link),
        PreviousNext,
        InitializeClass,
        MoveCoordinates,
        ReleaseExiting,
        RestartSearch,
        HeroesInProduction,
        Stop,
        SetSound,
        SetPatrolGroup,
        SetTimeWarp,
        SetClearHeal,
        SetClearConversion,
        SetClearFire,
        SetInvalidate,
        SetClearGoal,
        SetClearActiveGoal,
        SetClearAnimationTime,
        SetClearShiftQueued,
        SetClearCloakedTime,
        SetClearCloakable,
        SetClearCloaked,
        SetReplaceAffecting,
        SetResetEffectCount,
        SetCountEffect,
        SetClearGarrison,
        SetClearCollision,
        SetClearHeld,
        SetClearBuildTargets,
        SetClearIgnored,
        SetClearQueue,
        SetPopQueue,
        SetResearch,
        SetFoundation,
        SetProductionTime,
        SetAnimation,
        SetPauseAnimation,
        SetCargoRoom,
        SetGarrisonCount,
        SetGarrisonPopulation,
        SetWaterState,
        SetDisabled,
        SetDisabledReason,
        SetCamouflageTimer,
        SetU32C,
        SetGrowth,
        SetCollisionRadius,
        SetReloadTimer,
        SetTinted,
        SetBuilt,
        SetPaid,
        SetRemoveHeld,
        SetRemoveTarget,
        SetRemoveProduction,
        SetPrependProduction,
        SetAppendProduction,
        SetQueueTechnology,
        SetAddContact,
        SetRemoveContact,
    }
    impl Trace {
        /// Operations on an explicit graphic, player, peer or tile do not receive the caller's unit.
        pub(in crate::units) fn subject(self, caller: Option<UnitHandle>) -> Option<UnitHandle> {
            match self {
                Self::ContinentId
                | Self::GroundTarget
                | Self::ModelSound1
                | Self::ModelSound2
                | Self::NewLocationGoal
                | Self::TileContinentNonSpace
                | Self::UnitStatsLower
                | Self::UnitStatsReset
                | Self::ClearGenerated
                | Self::ClearAffecting
                | Self::FanaticismParam
                | Self::FanaticismPeriod
                | Self::KillPart
                | Self::KillUnit
                | Self::LandContinent
                | Self::KeepMapPosition
                | Self::PartSetAway
                | Self::PlayerClearSelectedViewed
                | Self::PlayerUpdateSelection
                | Self::SetOffMapReason
                | Self::UnitContainerDereference
                | Self::UnitSetPlanet
                | Self::UnitGoalCount
                | Self::UnitGoalAt
                | Self::ModelStartFrame
                | Self::ModelLastFrame
                | Self::ModelSound1Frame
                | Self::ModelSound2Frame
                | Self::GraphicStartFrame
                | Self::GraphicFrameCount
                | Self::GraphicLastFrame
                | Self::RefundTotal
                | Self::Resource
                | Self::SetRefundTotal
                | Self::UnitStartAction
                | Self::TileDestination => None,
                _ => caller,
            }
        }
    }
    impl Query {
        pub(in crate::units) fn trace(self, peer: Option<u64>) -> (Trace, u64, i64) {
            let mut a = peer.unwrap_or(0);
            let mut b = 0;
            let key = match self {
                Query::InUnitSet(index) => {
                    b = i64::from(index);
                    Query::InUnitSet(0)
                }
                Query::SetHasType(set) => {
                    a = UnitSetHandle::opt_u64(set);
                    Query::SetHasType(None)
                }
                Query::BuildQueueIndex(target) => {
                    a = UnitHandle::opt_u64(target);
                    Query::BuildQueueIndex(None)
                }
                Query::ComplexLocation(axis) => {
                    b = axis as i64;
                    Query::ComplexLocation(0)
                }
                Query::SelectedClass(handle, field) => {
                    a = crate::ids::UnitClassHandle::opt_u64(handle);
                    Query::SelectedClass(None, field)
                }
                Query::AtcCargoRoom(handle) => {
                    a = crate::ids::UnitClassHandle::opt_u64(handle);
                    Query::AtcCargoRoom(None)
                }
                Query::LookupClass(index) => {
                    b = i64::from(ClassId::to_record(index));
                    Query::LookupClass(None)
                }
                Query::Stance(value) => {
                    a = UnitHandle::opt_u64(value);
                    Query::Stance(None)
                }
                Query::EnemyState(value) => {
                    a = PlayerHandle::opt_u64(value);
                    Query::EnemyState(None)
                }
                Query::StanceToward(value) => {
                    a = PlayerHandle::opt_u64(value);
                    Query::StanceToward(None)
                }
                Query::Hostile(value) => {
                    a = UnitHandle::opt_u64(value);
                    Query::Hostile(None)
                }
                Query::Friend(value) => {
                    a = PlayerHandle::opt_u64(value);
                    Query::Friend(None)
                }
                Query::TownAt(value) => {
                    b = value as i64;
                    Query::TownAt(0)
                }
                Query::SamePlayer(value) => {
                    a = UnitHandle::opt_u64(value);
                    Query::SamePlayer(None)
                }
                Query::SameType(value) => {
                    a = UnitHandle::opt_u64(value);
                    Query::SameType(None)
                }
                Query::SameTileSize(value) => {
                    a = UnitHandle::opt_u64(value);
                    Query::SameTileSize(None)
                }
                Query::Technology(value) => {
                    b = value as i64;
                    Query::Technology(0)
                }
                Query::PassengerIndex(value) => {
                    b = value;
                    Query::PassengerIndex(0)
                }
                Query::HeldByUnit(value) => {
                    b = value as i64;
                    Query::HeldByUnit(0)
                }
                Query::ContactMissing(value) => {
                    a = UnitHandle::opt_u64(value);
                    Query::ContactMissing(None)
                }
                Query::FindHeld(value) => {
                    a = UnitHandle::opt_u64(value);
                    Query::FindHeld(None)
                }
                _ => self,
            };
            (if peer.is_some() { Trace::Peer(key) } else { Trace::Read(key) }, a, b)
        }
    }
    impl Change {
        pub(in crate::units) fn trace(self, peer: Option<u64>) -> (Trace, u64, i64, i64) {
            let (key, a, b, c) = match self {
                Self::UnloadCargo { cargo, index } => (Trace::UnloadCargo, UnitHandle::opt_u64(cargo), index as i64, 0),
                Self::RestoreBehavior => (Trace::RestoreBehavior, 0, 0, 0),
                Self::ResetLinks { has_class } => (Trace::ResetLinks, 0, i64::from(has_class), 0),
                Self::ReleaseExiting(plane) => (Trace::ReleaseExiting, UnitHandle::opt_u64(plane), 0, 0),
                Self::RestartSearch => (Trace::RestartSearch, 0, 0, 0),
                Self::ReloadTimer { timer, .. } => (Trace::SetReloadTimer, 0, i64::from(timer), 0),
                Self::MoveCoordinates(to) => {
                    let far = i64::from(crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP);
                    let (x, y) = to.unwrap_or((far, far));
                    (Trace::MoveCoordinates, 0, x, y)
                }
                Self::IgnoreTarget(target) => (Trace::IgnoreTarget, UnitHandle::opt_u64(target), 0, 0),
                Self::CheckIgnored { target, check_location } => {
                    (Trace::TargetIgnored, UnitHandle::opt_u64(target), i64::from(check_location), 0)
                }
                Self::InitializeClass(class) => {
                    (Trace::InitializeClass, crate::ids::UnitClassHandle::opt_u64(class), 0, 0)
                }
                Self::HeroesInProduction(x) => (Trace::HeroesInProduction, 0, i64::from(x), 0),
                Self::PreviousNext(x) => (Trace::PreviousNext, 0, i64::from(x), 0),
                Self::Stop => (Trace::Stop, 0, 0, 0),
                Self::Link(Link::CargoAt(index), value) => {
                    (Trace::Link(Link::CargoAt(0)), UnitHandle::opt_u64(value), index as i64, 0)
                }
                Self::Link(key, value) => (
                    if peer.is_some() { Trace::PeerLink(key) } else { Trace::Link(key) },
                    UnitHandle::opt_u64(value),
                    0,
                    0,
                ),
                Self::PatrolGroup(x) => (Trace::SetPatrolGroup, x.map_or(0, PatrolGroupId::to_raw), 0, 0),
                Self::Field(field) => match field {
                    Field::Sound(x) => (Trace::SetSound, SoundInstanceHandle::opt_raw(x) as u64, 0, 0),
                    Field::TimeWarp => (Trace::SetTimeWarp, 0, 0, 0),
                    Field::ClearHeal => (Trace::SetClearHeal, 0, 0, 0),
                    Field::ClearConversion => (Trace::SetClearConversion, 0, 0, 0),
                    Field::ClearFire => (Trace::SetClearFire, 0, 0, 0),
                    Field::Invalidate => (Trace::SetInvalidate, 0, 0, 0),
                    Field::ClearGoal => (Trace::SetClearGoal, 0, 0, 0),
                    Field::ClearActiveGoal => (Trace::SetClearActiveGoal, 0, 0, 0),
                    Field::ClearAnimationTime => (Trace::SetClearAnimationTime, 0, 0, 0),
                    Field::ClearShiftQueued => (Trace::SetClearShiftQueued, 0, 0, 0),
                    Field::ClearCloakedTime => (Trace::SetClearCloakedTime, 0, 0, 0),
                    Field::ClearCloakable => (Trace::SetClearCloakable, 0, 0, 0),
                    Field::ClearCloaked => (Trace::SetClearCloaked, 0, 0, 0),
                    Field::ReplaceAffecting(_) => (Trace::SetReplaceAffecting, 0, 0, 0),
                    Field::ResetEffectCount => (Trace::SetResetEffectCount, 0, 0, 0),
                    Field::CountEffect => (Trace::SetCountEffect, 0, 0, 0),
                    Field::ClearGarrison => (Trace::SetClearGarrison, 0, 0, 0),
                    Field::ClearCollision => (Trace::SetClearCollision, 0, 0, 0),
                    Field::ClearHeld => (Trace::SetClearHeld, 0, 0, 0),
                    Field::ClearBuildTargets => (Trace::SetClearBuildTargets, 0, 0, 0),
                    Field::ClearIgnored => (Trace::SetClearIgnored, 0, 0, 0),
                    Field::ClearQueue => (Trace::SetClearQueue, 0, 0, 0),
                    Field::PopQueue => (Trace::SetPopQueue, 0, 0, 0),
                    Field::Research(x) => (Trace::SetResearch, 0, i64::from(TechnologyId::to_record(x)), 0),
                    Field::Foundation(x) => (Trace::SetFoundation, 0, i64::from(x), 0),
                    Field::ProductionTime(x) => (Trace::SetProductionTime, 0, i64::from(x), 0),
                    Field::Animation(x) => (Trace::SetAnimation, 0, i64::from(x), 0),
                    Field::PauseAnimation(x) => (Trace::SetPauseAnimation, 0, i64::from(x), 0),
                    Field::CargoRoom(x) => (Trace::SetCargoRoom, 0, i64::from(x), 0),
                    Field::GarrisonCount(x) => (Trace::SetGarrisonCount, 0, i64::from(x), 0),
                    Field::GarrisonPopulation(x) => (Trace::SetGarrisonPopulation, 0, i64::from(x), 0),
                    Field::WaterState(x) => (Trace::SetWaterState, 0, i64::from(x), 0),
                    Field::Disabled(x) => (Trace::SetDisabled, 0, i64::from(x), 0),
                    Field::DisabledReason(x) => {
                        (Trace::SetDisabledReason, 0, i64::from(crate::ids::CalamityId::to_record(x)), 0)
                    }
                    Field::CamouflageTimer(x) => (Trace::SetCamouflageTimer, 0, i64::from(x), 0),
                    Field::U32C(x) => (Trace::SetU32C, 0, i64::from(x), 0),
                    Field::Growth(x) => (Trace::SetGrowth, 0, i64::from(x.to_bits()), 0),
                    Field::CollisionRadius(x) => (Trace::SetCollisionRadius, 0, i64::from(x.to_bits()), 0),
                    Field::Tinted(x) => (Trace::SetTinted, 0, i64::from(x), 0),
                    Field::Built(x) => (Trace::SetBuilt, 0, i64::from(x), 0),
                    Field::Paid => (Trace::SetPaid, 0, 0, 0),
                    Field::RemoveHeld(x) => (Trace::SetRemoveHeld, 0, x as i64, 0),
                    Field::RemoveTarget(x) => (Trace::SetRemoveTarget, 0, x as i64, 0),
                    Field::RemoveProduction(x) => (Trace::SetRemoveProduction, 0, x as i64, 0),
                    Field::PrependProduction(x) => {
                        (Trace::SetPrependProduction, 0, i64::from(x.technology.raw()), i64::from(x.flag))
                    }
                    Field::AppendProduction(x) => {
                        (Trace::SetAppendProduction, 0, i64::from(x.technology.raw()), i64::from(x.flag))
                    }
                    Field::QueueTechnology(x, y) => (Trace::SetQueueTechnology, 0, x as i64, i64::from(y.raw())),
                    Field::AddContact(x) => (Trace::SetAddContact, x.raw_u64(), 0, 0),
                    Field::RemoveContact(x) => (Trace::SetRemoveContact, x.raw_u64(), 0, 0),
                },
            };
            (key, peer.unwrap_or(a), b, c)
        }
    }
}
#[cfg(test)]
pub use recording::Trace;

#[cfg(test)]
#[path = "cu_records_tests.rs"]
mod tests;
