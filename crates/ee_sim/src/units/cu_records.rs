//! Typed record operations. Only plain reads and stores run under the world borrow.
use crate::ids::{PatrolGroupId, PlayerHandle, SoundInstanceHandle, UnitHandle, UnitSetHandle};
use crate::units::rec;
use crate::world::unit_fields::EeUnitsProductionEntry;
use crate::world::Player;
use crate::World;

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
        } else if unit.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
            Release::Complex(super::cu_life::PendingModelRelease::free_parts(self))
        } else {
            Release::Simple
        })
    }
}

pub(super) fn production_entry(technology: i64, flag: i64) -> EeUnitsProductionEntry {
    EeUnitsProductionEntry { mTechnology: technology as i32, mFlag: i32::from(flag != 0) }
}

const CU_VIEW_CATEGORY_SUBMERGED_NAVAL: u32 = 10;
const CU_VIEW_CATEGORY_SEA_ANIMAL: u32 = 27;

/// Fields shared between lookups by unit, class handle and class table slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ClassField {
    Inactive,
    UnitType,
    UnsignedType,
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
            Self::Inactive => i64::from(cls.fields.mIsInactive),
            Self::UnitType => i64::from(cls.fields.mUnitType as i32),
            Self::UnsignedType => i64::from(cls.fields.mUnitType),
            Self::Category => i64::from(cls.fields.mCategory),
            Self::Circles => i64::from(cls.fields.has_role(ee_data::unit_roles::Role::Airplane)),
            Self::UnloadsAnywhere => i64::from(cls.fields.has_role(ee_data::unit_roles::Role::UnloadsAnywhere)),
            Self::TravelsBetweenPlanets => {
                i64::from(cls.fields.has_role(ee_data::unit_roles::Role::TravelsBetweenPlanets))
            }
            Self::AirTrafficType => i64::from(cls.fields.mAirTrafficType),
            Self::HasDeathSpawn => i64::from(cls.links.mDeathSpawnClass.is_some()),
            Self::HasRemains => i64::from(cls.links.mRemainsClass.is_some()),
            Self::IsProjectile => i64::from(cls.fields.mIsProjectile),
            Self::GarrisonCapacity => i64::from(cls.fields.mGarrisonCapacity),
            Self::TileSize => i64::from(cls.fields.mTileSize),
            Self::Domains => i64::from(cls.fields.mDomains),
            Self::IsWall => i64::from(cls.fields.mIsWall),
            Self::ShootsHigh => i64::from(cls.fields.mShootsHigh),
            #[cfg(test)]
            Self::IsMelee => i64::from(cls.fields.mIsMelee),
            Self::Family => i64::from(cls.fields.mFamily),
            Self::Pitches => i64::from(cls.fields.mPitchesWithTerrain),
            Self::Rolls => i64::from(cls.fields.mRollsWithTerrain),
            Self::Weight => i64::from(cls.fields.mWeight),
            #[cfg(test)]
            Self::Technology => i64::from(cls.fields.mTechnology),
            #[cfg(test)]
            Self::AiKind => i64::from(cls.fields.mAIKind),
            Self::AirCategory => i64::from(matches!(
                cls.fields.mCategory,
                CU_VIEW_CATEGORY_SUBMERGED_NAVAL | CU_VIEW_CATEGORY_SEA_ANIMAL
            )),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Query {
    WorldClearing,
    UnitSet(u32),
    SetHasType(u64),
    InUnitSet(u32),
    NumPlayers,
    PlayerAt(u16),
    ComplexCommand,
    ComplexLocation(usize),
    #[cfg(test)]
    ProjectileClass,
    BuildQueueIndex(Option<UnitHandle>),
    Class(ClassField),
    SelectedClass(Option<crate::ids::UnitClassHandle>, ClassField),
    #[cfg(test)]
    LookupClass(i32),
    AtcCargoRoom(Option<crate::ids::UnitClassHandle>),
    Stance(Option<UnitHandle>),
    EnemyState(Option<PlayerHandle>),
    StanceToward(Option<PlayerHandle>),
    Hostile(Option<UnitHandle>),
    Friend(Option<PlayerHandle>),
    HasComputer,
    InSpace,
    ComplexDisabled,
    ComplexProtected,
    IsHuman,
    Selected,
    #[cfg(test)]
    TownCount,
    #[cfg(test)]
    TownAt(usize),
    SamePlayer(Option<UnitHandle>),
    SameType(Option<UnitHandle>),
    SameTileSize(Option<UnitHandle>),
    VitalBuildings,
    Capitols,
    #[cfg(test)]
    HeroesInProduction,
    #[cfg(test)]
    HeroLimit,
    JitManufacturing,
    InstantBuild,
    PlayerId,
    #[cfg(test)]
    WeaponTag,
    #[cfg(test)]
    HasSound,
    #[cfg(test)]
    NoHealEffect,
    #[cfg(test)]
    NoConversion,
    #[cfg(test)]
    FireEffect,
    HitPoints,
    Built,
    Research,
    Sound,
    #[cfg(test)]
    PatrolGroup,
    #[cfg(test)]
    Foundation,
    #[cfg(test)]
    HasCommand,
    #[cfg(test)]
    Animation,
    QueueSize,
    QueueEmpty,
    FrontFlag,
    #[cfg(test)]
    BackTech,
    CargoRoom,
    GarrisonCount,
    GarrisonPopulation,
    CargoCount,
    TileX,
    TileY,
    IdleOffMap,
    Disabled,
    HasCloakTime,
    #[cfg(test)]
    CloakTime,
    Cloakable,
    Cloaked,
    #[cfg(test)]
    GatheredValid,
    #[cfg(test)]
    HasClass,
    #[cfg(test)]
    Collidable,
    Deletable,
    #[cfg(test)]
    HeldCount,
    #[cfg(test)]
    TargetCount,
    UnitId,
    TimesUpdated,
    HasActiveGroup,
    Height,
    #[cfg(test)]
    Valid,
    Planet,
    Technology(usize),
    PassengerIndex(i64),
    #[cfg(test)]
    HeldByUnit(usize),
    ContactMissing(Option<UnitHandle>),
    FindHeld(Option<UnitHandle>),
    FiresOverWalls,
    MaxHitPoints,
}

/// A unit that another unit links to. A link that is empty or whose unit is gone names no unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum LinkedUnit {
    PreviousPart,
    NextPart,
    /// The part after the previous one: this unit, while both ends of the link agree.
    PreviousNext,
    LastAttacker,
    Owner,
    Holder,
    Container,
    HomeBase,
    Mine,
    Gathered,
    Blocking,
    LastResource,
    Cargo(usize),
    /// The first passenger with a saved ID.
    Passenger(i64),
    #[cfg(test)]
    BuildTarget(usize),
}

impl LinkedUnit {
    pub(super) fn get(self, world: &World, unit: impl Into<rec::UnitRef>) -> Option<UnitHandle> {
        let units = world.units();
        let source = unit.into().get_in(units)?;
        let cx = &source.complex;
        let link = match self {
            Self::PreviousPart => cx.mPreviousPart,
            Self::NextPart => cx.mNextPart,
            Self::PreviousNext => units.get(cx.mPreviousPart?)?.complex.mNextPart,
            Self::LastAttacker => cx.mLastAttacker,
            Self::Owner => cx.mOwner,
            Self::Holder => cx.mHolder,
            Self::Container => cx.mContainer,
            Self::HomeBase => cx.mHomeBase,
            Self::Mine => cx.mMine,
            Self::Gathered => cx.mGatheredResource,
            Self::Blocking => cx.mBlockingUnit,
            Self::LastResource => cx.mLastResource,
            Self::Cargo(index) => cx.mCargo[index],
            Self::Passenger(saved) => return passenger(units, source, saved)?.1,
            #[cfg(test)]
            Self::BuildTarget(index) => cx.mCitizenBuildQueue[index],
        };
        units.key_of(link?)
    }
}

impl RecordQuery for LinkedUnit {
    type Value = Option<UnitHandle>;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> Self::Value {
        self.get(world, unit)
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Self::Value {
        let (link, index) = match self {
            Self::Cargo(index) => (Self::Cargo(0), index as i64),
            Self::Passenger(saved) => (Self::Passenger(0), saved),
            Self::BuildTarget(index) => (Self::BuildTarget(0), index as i64),
            _ => (self, 0),
        };
        let trace = if peer.is_some() { Trace::PeerLinked(link) } else { Trace::Linked(link) };
        UnitHandle::from_u64(read(trace, peer.unwrap_or(0), index) as u64)
    }
}

// The enemies table is directional and indexed by the target's saved ID.
// Only placed players can participate in this lookup.
fn stance(from: Option<&Player>, to: Option<&Player>) -> i64 {
    match (from, to) {
        (Some(a), Some(b)) => i64::from(a.saved.mEnemies[b.raw_id() as usize]),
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

/// Resolve the linked attacker and its current goal from the same generation.
#[derive(Clone, Copy)]
pub(super) struct LastAttack;

impl RecordQuery for LastAttack {
    type Value = Threat;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> Threat {
        use crate::unit_ids::EEUnitGoalKind as K;
        use crate::world::GoalKind;

        let Some(source) = rec::unit_in(world, unit) else { return Threat::None };
        let Some(attacker) = source.complex.mLastAttacker.and_then(|id| world.units().get(id)) else {
            return Threat::None;
        };
        let Some(last) = attacker.key() else { return Threat::None };
        let goal = super::goal_obj::GoalLink::read(world, attacker.complex.mGoalState);
        let Some(record) = goal.record else { return Threat::Forget };
        if goal.is_kind(K::kGoalAttackUnit) {
            return match &record.state {
                GoalKind::AttackUnit(attack) if attack.target == unit => Threat::Direct(last),
                _ => Threat::Forget,
            };
        }
        if !goal.is_kind(K::kGoalAttackGround) {
            return Threat::Forget;
        }
        // A ground goal with no installed state has the original zero point.
        let [x, y, _] = match &record.state {
            GoalKind::AttackGround(ground) => ground.target.map(f32::from_bits),
            _ => [0.; 3],
        };
        let m = &source.physical_model.location.m;
        Threat::ground(last, m[0][3] - x, m[1][3] - y, FloatField::AreaEffect.resolve(world, Some(last)))
    }

    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Threat {
        let Some(last) = LinkedUnit::LastAttacker.recorded(None, &mut read) else { return Threat::None };
        let attack = read(Trace::AttackGoalOf, last.raw_u64(), 0) as u64;
        if attack != 0 {
            return if read(Trace::AttackTargetIsThis, attack, 0) != 0 { Threat::Direct(last) } else { Threat::Forget };
        }
        let ground = read(Trace::GroundGoalOf, last.raw_u64(), 0) as u64;
        if ground == 0 {
            return Threat::Forget;
        }
        let mut delta = |location, axis| {
            f32::from_bits(read(location, 0, 0) as u32) - f32::from_bits(read(Trace::GroundTarget, ground, axis) as u32)
        };
        let dx = delta(Trace::LocationX, 0);
        let dy = delta(Trace::LocationY, 1);
        Threat::ground(last, dx, dy, FloatField::AreaEffect.recorded(Some(last.raw_u64()), read))
    }
}

#[derive(Clone, Copy)]
pub(super) struct ShootsOverWalls;

impl RecordQuery for ShootsOverWalls {
    type Value = bool;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> bool {
        Query::Class(ClassField::ShootsHigh).get(world, unit) != 0 || Query::FiresOverWalls.get(world, unit) != 0
    }
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> bool {
        Query::Class(ClassField::ShootsHigh).recorded(peer, &mut read) != 0
            || Query::FiresOverWalls.recorded(peer, read) != 0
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

#[derive(Clone, Copy)]
pub(super) struct AffectingGraphic(pub i64);

#[cfg(not(test))]
impl RecordQuery for AffectingGraphic {
    type Value = Option<usize>;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> Self::Value {
        super::cu_world::graphic_in(world, rec::unit_in(world, unit)?, self)
    }
}

impl RecordQuery for FloatField {
    type Value = f32;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> f32 {
        let Some(u) = rec::unit_in(world, unit) else { return 0.0 };
        let class = || world.class(u.unit.mUnitClass?);
        let stats = || world.upgrade(u.unit.mStats).map(|s| &s.fields);
        match self {
            Self::Scale => stats().map_or(0.0, |s| s.mScale),
            Self::InnerSphere => class().map_or(0.0, |c| c.fields.mInnerCollisionSphere),
            Self::CruiseAltitude => class().map_or(0.0, |c| c.fields.mCruiseAltitude),
            Self::ComplexScale => {
                u.unit.mComplexUnit.and_then(|id| world.units().get(id)).map_or(0.0, |c| c.physical_model.scale)
            }
            Self::Growth => u.complex.mGrowth,
            #[cfg(test)]
            Self::Radius => u.complex.mCollisionRadius,
            Self::Range => stats().map_or(0.0, |s| s.mRange),
            Self::Attack => stats().map_or(0.0, |s| s.mAttack),
            Self::MaxVelocity => stats().map_or(0.0, |s| s.mMaxVelocity),
            Self::AreaEffect => stats().map_or(0.0, |s| s.mAreaEffect),
            Self::LineOfSight => stats().map_or(0.0, |s| s.mLineOfSight),
            Self::InverseMaxVelocity => stats().map_or(0.0, |s| s.mInverseMaxVelocity),
            Self::ConversionResistance => stats().map_or(0.0, |s| s.mConversionResistance),
        }
    }

    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> f32 {
        let field = self;
        let key = peer.unwrap_or(0);
        let trace = if peer.is_some() { Trace::PeerFloat(field) } else { Trace::ReadFloat(field) };
        f32::from_bits(read(trace, key, 0) as u32)
    }
}

/// A cargo death checks the passenger's part link but classifies the
/// transport's replacement. Only the leading part can affect statistics.
#[derive(Clone, Copy)]
pub(super) struct DeathSwap(pub Option<Option<UnitHandle>>);

impl RecordQuery for DeathSwap {
    type Value = Option<i32>;

    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> Self::Value {
        if LinkedUnit::PreviousPart.get(world, self.0.unwrap_or(unit)).is_some() || world.shared.shutting_down() {
            return None;
        }
        Some(crate::app::active::swap_kind(world, UnitHandle::opt_u64(unit)))
    }

    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Self::Value {
        if LinkedUnit::PreviousPart.recorded(self.0.map(UnitHandle::opt_u64), &mut read).is_some()
            || read(Trace::ShuttingDown, 0, 0) != 0
        {
            return None;
        }
        Some(read(Trace::SwapKind, 0, 0) as i32)
    }
}

impl RecordQuery for Query {
    type Value = i64;
    #[cfg(test)]
    fn recorded(self, peer: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> i64 {
        let (key, a, b) = self.trace(peer);
        read(key, a, b)
    }
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> i64 {
        self.get(world, unit)
    }
}
impl Query {
    pub(super) fn get(self, world: &World, unit: impl Into<rec::UnitRef>) -> i64 {
        self.read(world, unit.into())
    }

    fn read(self, world: &World, unit: rec::UnitRef) -> i64 {
        let handle = unit.handle;
        // Explicit handles and table slots do not require a live source unit.
        let source = || unit.get_in(world.units());
        let selected = |other: Option<crate::ids::UnitClassHandle>| {
            if other.is_some() {
                world.unit_classes().by_handle(other)
            } else {
                world.class(source()?.unit.mUnitClass?)
            }
        };
        let player =
            |handle| rec::unit_in(world, handle).and_then(|u| u.rts.mPlayer).map_or(0, |id| world.player_handle(id));
        let units = world.units();
        match self {
            Self::WorldClearing => {
                return crate::world::WorldView::from_world(world).map_or(0, |v| i64::from(v.clearing()));
            }
            Self::UnitSet(index) => {
                return UnitSetHandle::opt_u64(crate::app::unit_sets::set_handle_in(world, index as usize)) as i64
            }
            Self::InUnitSet(index) => {
                return i64::from(crate::units::UnitMembership { unit: handle, index: index as usize }.resolve(world));
            }
            Self::SetHasType(id) => {
                let ty = units
                    .get_by_handle(handle)
                    .and_then(|u| world.class(u.unit.mUnitClass?))
                    .map_or(0, |c| c.fields.mUnitType);
                return i64::from(crate::app::unit_sets::contains_handle_in(world, UnitSetHandle::from_u64(id), ty));
            }
            Self::NumPlayers => {
                return crate::world::WorldView::from_world(world).map_or(0, |v| v.num_players() as i64);
            }
            Self::PlayerAt(slot) => {
                return crate::ids::PlayerId::from_index(usize::from(slot))
                    .filter(|_| slot < 17)
                    .and_then(|id| world.player(id))
                    .map_or(0, |p| p.as_handle() as i64);
            }
            Self::BuildQueueIndex(other) => {
                let target = units.id_of_handle(other);
                return units
                    .get_by_handle(handle)
                    .and_then(|u| u.complex.mCitizenBuildQueue.iter().position(|&t| t == target))
                    .map_or(-1, |i| i as i64);
            }
            Self::Class(field) => return selected(None).map_or(0, |cls| field.get(cls)),
            Self::SelectedClass(other, field) => return selected(other).map_or(0, |cls| field.get(cls)),
            #[cfg(test)]
            Self::LookupClass(index) => {
                return u16::try_from(index)
                    .ok()
                    .and_then(|id| world.class(crate::ids::ClassId::new(id)))
                    .map_or(0, |cls| cls.as_handle().raw_u64() as i64);
            }
            Self::InSpace => {
                let tile = |axis: f32| i64::from(ee_base::math::um::floor_unsigned(axis) as i32);
                let (x, y) = source().map_or((0, 0), |u| {
                    let m = &u.physical_model.location.m;
                    (tile(m[0][3]), tile(m[1][3]))
                });
                // The published map may differ from the active map during load.
                return i64::from(
                    rec::order_map(world).and_then(|map| map.tile(x, y)).is_some_and(|t| t.terrain_type() == 12),
                );
            }
            Self::AtcCargoRoom(other) => {
                return selected(other)
                    .and_then(|cls| {
                        let slot = usize::try_from(i64::from(cls.fields.mAirTrafficType) - 1).ok()?;
                        let owner = world.player_by_handle(rec::player_key_in(world, source()?.rts.mPlayer))?;
                        let control = owner.objects.mAirTraffic.get(slot).copied().flatten()?;
                        let atc = world.atcs().get(control)?;
                        Some(i64::from(atc.max_cargo.wrapping_sub(atc.used_cargo)))
                    })
                    .unwrap_or(0);
            }
            _ => {}
        }
        let Some(x) = source() else {
            return match self {
                Self::SamePlayer(other) => i64::from(player(other) == 0),
                Self::ContactMissing(_) | Self::Friend(_) => 1,
                Self::FindHeld(_) | Self::PassengerIndex(_) => -1,
                _ => 0,
            };
        };
        let cx = &x.complex;
        let complex = || x.unit.mComplexUnit.and_then(|id| units.get(id));
        let stats = || world.upgrade(x.unit.mStats).map(|s| &s.fields);
        let owner = || x.rts.mPlayer.and_then(|id| world.player(id));
        let other_owner = |handle| world.player(rec::unit_in(world, handle)?.rts.mPlayer?);
        let explicit = |handle: Option<PlayerHandle>| world.player(world.player_id_of_addr(handle?)?);
        // Object/list queries also accept players staged during a load.
        let registered = || owner().or_else(|| world.player_by_handle(world.player_key(x.rts.mPlayer?)));
        #[cfg(test)]
        let lists = || registered()?.lists.as_deref();
        let classes = |other| {
            let left = world.class(x.unit.mUnitClass?)?;
            let right = world.class(rec::unit_in(world, other)?.unit.mUnitClass?)?;
            Some((left, right))
        };
        match self {
            Self::ComplexCommand => x
                .unit
                .mComplexUnit
                .and_then(|id| crate::world::UnitView::from_world_id(world, id))
                .map_or(0, |x| i64::from(x.command_type())),
            Self::ComplexLocation(axis) => {
                complex().map_or(0, |x| i64::from(x.physical_model.location.m[axis.min(2)][3].to_bits()))
            }
            #[cfg(test)]
            Self::ProjectileClass => x
                .unit
                .mUnitClass
                .and_then(|id| world.class(id))
                .and_then(|class| world.class(class.links.mProjectileClass?))
                .map_or(0, |cls| cls.as_handle().raw_u64() as i64),
            Self::WorldClearing
            | Self::UnitSet(_)
            | Self::SetHasType(_)
            | Self::InUnitSet(_)
            | Self::NumPlayers
            | Self::PlayerAt(_)
            | Self::BuildQueueIndex(_)
            | Self::Class(_)
            | Self::SelectedClass(..)
            | Self::InSpace
            | Self::AtcCargoRoom(..) => unreachable!(),
            #[cfg(test)]
            Self::LookupClass(_) => unreachable!(),

            Self::Stance(other) => stance(owner(), other_owner(other)),
            Self::StanceToward(handle) => stance(owner(), explicit(handle)),
            Self::EnemyState(handle) => stance(explicit(handle), owner()),
            Self::Hostile(other) => {
                let (mine, theirs) = (owner(), other_owner(other));
                i64::from(mine.zip(theirs).is_some_and(|(a, b)| !std::ptr::eq(a, b)) && stance(mine, theirs) != 0)
            }
            Self::Friend(handle) => {
                let mine = owner();
                i64::from(mine.is_some_and(|p| p.as_handle() == PlayerHandle::opt_u64(handle)) || stance(mine, explicit(handle)) == 0)
            }
            Self::ComplexDisabled => i64::from(complex().is_some_and(|u| u.complex.mIsDisabled)),
            Self::ComplexProtected => i64::from(
                complex().is_some_and(|u| u.complex.mIsDisabled && matches!(u.complex.mDisabledReason, 0x1a | 0x1c)),
            ),
            Self::HasComputer => i64::from(registered().is_some_and(|p| !p.objects.mComputerPlayer.is_null())),
            Self::IsHuman => i64::from(registered().is_some_and(Player::is_human)),
            Self::Selected => {
                let selected = owner().and_then(|p| {
                    world.groups().get_raw(p.objects.mSelectedGroup.map_or(0, crate::ids::GroupId::to_raw))
                });
                let complex = x.unit.mComplexUnit.and_then(|id| units.key_of(id));
                i64::from(selected.zip(complex).is_some_and(|(group, complex)| group.units.contains(&complex)))
            }
            #[cfg(test)]
            Self::TownCount => lists().map_or(0, |l| {
                i64::from(l.towns.len() as u32)
            }),
            #[cfg(test)]
            Self::TownAt(index) => lists().map_or(0, |l| {
                l.towns.get(index).copied().flatten().map_or(0, |town| town.raw_u64() as i64)
            }),
            Self::SamePlayer(other) => {
                i64::from(player(other) == x.rts.mPlayer.map_or(0, |id| world.player_handle(id)))
            }
            Self::SameType(other) => {
                i64::from(classes(other).is_some_and(|(a, b)| a.fields.mUnitType == b.fields.mUnitType))
            }
            Self::SameTileSize(other) => {
                i64::from(classes(other).is_some_and(|(a, b)| a.fields.mTileSize == b.fields.mTileSize))
            }
            Self::VitalBuildings => owner().map_or(0, |p| i64::from(p.saved.mNumVitalBuildings)),
            Self::Capitols => owner().map_or(0, |p| i64::from(p.saved.mNumCapitols)),
            #[cfg(test)]
            Self::HeroesInProduction => owner().map_or(0, |p| i64::from(p.fields.mNumHeroesInProduction)),
            #[cfg(test)]
            Self::HeroLimit => owner().map_or(0, |p| i64::from(p.fields.mHeroLimit)),
            Self::JitManufacturing => owner().map_or(0, |p| i64::from(p.fields.mJITManufacturing)),
            Self::InstantBuild => owner().map_or(0, |p| i64::from(p.fields.mInstantBuild)),
            Self::PlayerId => owner().map_or(0, |p| i64::from(p.rts.mPlayerID)),
            #[cfg(test)]
            Self::WeaponTag => i64::from(cx.mWeaponTagPoint),
            #[cfg(test)]
            Self::HasSound => i64::from(cx.mSound.is_some()),
            #[cfg(test)]
            Self::NoHealEffect => i64::from(cx.mHealEffect.mValue == u32::MAX),
            #[cfg(test)]
            Self::NoConversion => i64::from(cx.mConversionEffect.mValue == u32::MAX),
            #[cfg(test)]
            Self::FireEffect => i64::from(cx.mFireEffect.mValue),
            Self::HitPoints => i64::from(x.unit.mHitPoints),
            Self::Built => i64::from(cx.mIsBuilt),
            Self::Research => i64::from(cx.mCurrentResearch),
            Self::Sound => SoundInstanceHandle::opt_raw(cx.mSound) as i64,
            #[cfg(test)]
            Self::PatrolGroup => cx.mPatrolGroup.map_or(0, PatrolGroupId::to_raw) as i64,
            #[cfg(test)]
            Self::Foundation => i64::from(cx.mIsFoundation),
            #[cfg(test)]
            Self::HasCommand => i64::from(cx.mCommand.is_some()),
            #[cfg(test)]
            Self::Animation => i64::from(cx.mAnimation),
            Self::QueueSize => cx.mBuildQueue.len() as i64,
            Self::QueueEmpty => i64::from(cx.mBuildQueue.is_empty()),
            Self::FrontFlag => i64::from(cx.mBuildQueue[0].mFlag),
            #[cfg(test)]
            Self::BackTech => i64::from(cx.mBuildQueue.last().expect("nonempty production queue").mTechnology),
            Self::CargoRoom => i64::from(cx.mCargoRoom),
            Self::GarrisonCount => i64::from(cx.mGarrisonCount),
            Self::GarrisonPopulation => i64::from(cx.mGarrisonPopulation),
            Self::CargoCount => cx.mCargo.len() as i64,
            Self::TileX => i64::from(x.rts.mTileX),
            Self::TileY => i64::from(x.rts.mTileY),
            Self::IdleOffMap => i64::from(cx.mGoalState.is_some_and(|id| {
                // A stale state still requires going idle. Only a live cast
                // of this technology continues off map.
                !world.goals().get(id).is_some_and(|g| {
                    g.kind == crate::unit_ids::EEUnitGoalKind::kGoalCastCalamity as u8
                        && matches!(&g.state,crate::world::GoalKind::Calamity(c) if c.technology() == ee_data::known::tech::TELEPORT)
                })
            })),
            Self::Disabled => i64::from(cx.mIsDisabled),
            Self::HasCloakTime => i64::from(cx.mCloaked > 0),
            #[cfg(test)]
            Self::CloakTime => i64::from(cx.mCloaked),
            Self::Cloakable => i64::from(cx.mIsCloakable),
            Self::Cloaked => i64::from(cx.mIsCloaked),
            #[cfg(test)]
            Self::GatheredValid => i64::from(
                cx.mGatheredResource.and_then(|id| units.get(id)).is_some_and(|resource| resource.rts.mIsValid),
            ),
            #[cfg(test)]
            Self::HasClass => i64::from(x.unit.mUnitClass.is_some()),
            #[cfg(test)]
            Self::Collidable => i64::from(cx.mIsCollidable != 0),
            Self::Deletable => i64::from(cx.mIsDeletable),
            #[cfg(test)]
            Self::HeldCount => cx.mHeldUnits.len() as i64,
            #[cfg(test)]
            Self::TargetCount => cx.mCitizenBuildQueue.len() as i64,
            Self::UnitId => i64::from(x.rts.mUnitID as i32),
            Self::TimesUpdated => complex().map_or(0, |u| i64::from(u.complex.mTimesUpdated)),
            Self::HasActiveGroup => i64::from(complex().is_some_and(|u| u.complex.mActiveGroup.is_some())),
            Self::Height => complex().map_or(0, |u| i64::from(u.complex.mHeight.to_bits())),
            #[cfg(test)]
            Self::Valid => i64::from(x.rts.mIsValid),
            Self::Planet => complex().map_or(0, |u| i64::from(u.complex.mPlanetID)),
            Self::Technology(index) => i64::from(cx.mBuildQueue[index].mTechnology),
            Self::PassengerIndex(saved) => passenger(units, x, saved).map_or(-1, |(index, _)| index as i64),
            #[cfg(test)]
            Self::HeldByUnit(index) => i64::from(
                cx.mHeldUnits[index]
                    .and_then(|id| units.get(id))
                    .is_some_and(|held| held.complex.mHolder == rec::unit_id_in(world, handle)),
            ),
            Self::ContactMissing(other) => i64::from(!other.is_some_and(|other| x.has_contact(other))),
            Self::FindHeld(other) => {
                let target = rec::unit_id_in(world, other);
                cx.mHeldUnits.iter().position(|&held| held == target).map_or(-1, |i| i as i64)
            }
            Self::FiresOverWalls => stats().map_or(0, |s| i64::from(s.mCanFireOverWalls)),
            Self::MaxHitPoints => stats().map_or(0, |s| i64::from(s.mMaxHitPoints)),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Link {
    Owner,
    GatheredResource,
    PreviousPart,
    NextPart,
    BlockingUnit,
    LastResource,
    Holder,
    Mine,
    HomeBase,
    LandAtHomeBase,
    LastAttacker,
    Container,
    HoldByGrowth,
    AppendCargo,
    CargoAt(usize),
    AppendTarget,
    PrependTarget,
}

pub enum Change {
    InitializeClass(Option<crate::ids::UnitClassHandle>),
    ReloadTimer {
        owner: Option<crate::ids::UnitId>,
        timer: i32,
    },
    /// Mark the new coordinates and decide whether the hidden-unit update
    /// must run before resolving the map tile.
    MoveCoordinates((i64, i64)),
    IgnoreTarget(Option<UnitHandle>),
    CheckIgnored {
        target: Option<UnitHandle>,
        check_location: bool,
    },
    ReleaseExiting(Option<UnitHandle>),
    RestartSearch,
    /// Remove the slot, credit its weight and return whether a reference
    /// besides the transport remains before notifying the selected player.
    UnloadCargo {
        cargo: Option<UnitHandle>,
        index: usize,
    },
    RestoreBehavior,
    ResetLinks {
        has_class: bool,
    },
    #[cfg(test)]
    HeroesInProduction(i32),
    Link(Link, Option<UnitHandle>),
    PreviousNext(bool),
    Stop,
    PatrolGroup(Option<PatrolGroupId>),
    Field(Field),
}

/// Local edits require only the unit, including contact and queue changes.
pub enum Field {
    Sound(Option<SoundInstanceHandle>),
    TimeWarp,
    ClearHeal,
    ClearConversion,
    ClearFire,
    #[cfg(test)]
    Invalidate,
    ClearGoal,
    ClearActiveGoal,
    ClearAnimationTime,
    ClearShiftQueued,
    ClearCloakedTime,
    ClearCloakable,
    ClearCloaked,
    ReplaceAffecting(crate::tech::area_effect::EeAreaEffectList),
    ResetEffectCount,
    CountEffect,
    ClearGarrison,
    ClearCollision,
    #[cfg(test)]
    ClearHeld,
    ClearBuildTargets,
    ClearIgnored,
    ClearQueue,
    PopQueue,
    Research(i32),
    Foundation(bool),
    ProductionTime(i32),
    Animation(u32),
    PauseAnimation(bool),
    CargoRoom(i32),
    GarrisonCount(i32),
    GarrisonPopulation(i32),
    WaterState(i32),
    Disabled(bool),
    DisabledReason(u32),
    CamouflageTimer(u32),
    U32C(u32),
    Growth(f32),
    CollisionRadius(f32),
    Tinted(bool),
    Built(bool),
    Paid,
    RemoveHeld(usize),
    RemoveTarget(usize),
    RemoveProduction(usize),
    PrependProduction(EeUnitsProductionEntry),
    AppendProduction(EeUnitsProductionEntry),
    QueueTechnology(usize, i32),
    AddContact(UnitHandle),
    RemoveContact(UnitHandle),
}

/// Match the first passenger in cargo order. A vacant or stale link has
/// the same zero ID and null handle as the individual cargo reads.
pub(super) fn passenger(
    units: &crate::world::unit::Units,
    carrier: &crate::world::Unit,
    saved: i64,
) -> Option<(usize, Option<UnitHandle>)> {
    carrier.complex.mCargo.iter().enumerate().find_map(|(i, &link)| {
        let candidate = link.and_then(|id| units.get(id)).map_or(0, |u| i64::from(u.rts.mUnitID));
        (candidate == saved).then(|| (i, link.and_then(|id| units.key_of(id))))
    })
}

impl Change {
    pub(super) fn apply(self, world: &mut World, handle: Option<UnitHandle>) -> bool {
        let id = rec::unit_id_in(world, handle);
        self.apply_to(world, handle, id)
    }

    fn apply_to(self, world: &mut World, handle: Option<UnitHandle>, id: Option<crate::ids::UnitId>) -> bool {
        // The combat capture records attempts even after a callback has
        // removed the actor. Resolve both endpoints before checking its key.
        if let Self::IgnoreTarget(target) = self {
            crate::combat::world::ignore_target(world, handle, target);
            return false;
        }
        if let Self::CheckIgnored { target, check_location } = self {
            return crate::combat::world::is_target_ignored(world, handle, target, check_location);
        }
        if let Self::PatrolGroup(route) = self {
            if let Some(unit) = id.and_then(|id| world.units_mut().get_mut(id)) {
                unit.complex.mPatrolGroup = route;
            }
            if let Some(route) = route {
                world.patrol_groups_mut().get_mut(route).expect("live patrol group handle").retain();
            }
            return false;
        }
        let retained = |cargo| {
            rec::unit_id_in(world, cargo).and_then(|id| world.units().holders(id)).is_some_and(|count| count > 1)
        };
        let Some(id) = id else {
            return matches!(self, Self::UnloadCargo { cargo, .. } if retained(cargo));
        };
        // Resolve links and stats before taking the mutable unit reference.
        // This permits self-links without aliasing and avoids a nested World read.
        match self {
            Self::ReloadTimer { owner, timer } => {
                if owner == Some(id) {
                    world.units_mut().get_mut(id).expect("resolved unit").complex.mReloadTimer = timer;
                }
            }
            Self::MoveCoordinates(to) => {
                const AIR: u8 = 1;
                let Some(unit) = world.units_mut().get_mut(id) else {
                    return false;
                };
                crate::units::eu_body::set_moved_coordinates(unit, to);
                let class = unit.unit.mUnitClass;
                return to.0 != crate::units::eu_body::OFF_MAP
                    && class.and_then(|id| world.class(id)).is_some_and(|c| {
                        let k = &c.fields;
                        k.mIsObstacle && k.mDomains & AIR == 0 && !k.mIsProjectile && k.mMaxVelocity == 0.
                    });
            }
            Self::RestartSearch => {
                let interval = world
                    .units()
                    .get(id)
                    .and_then(|u| world.class(u.unit.mUnitClass?))
                    .map_or(0, |cls| cls.fields.mTargetSearchInterval);
                let Some(u) = world.units_mut().get_mut(id) else { return false };
                u.complex.mTargetSearchTimer = interval;
            }
            Self::ReleaseExiting(plane) => {
                let units = world.units_mut();
                let Some(airport) = units.get(id) else {
                    return false;
                };
                let exiting = airport.complex.mExitingUnitID;
                if airport.rts.mObjectKind.mValue != crate::units::kinds::EE_OBJECT_COMPLEX_UNIT || exiting == -1 {
                    return false;
                }
                if passenger(units, airport, i64::from(exiting as u32)).and_then(|(_, handle)| handle) != plane {
                    return false;
                }
                units.get_mut(id).expect("live airport").complex.mExitingUnitID = -1;
                return true;
            }
            Self::UnloadCargo { cargo, index } => {
                let keep = retained(cargo);
                let weight = Query::Class(ClassField::Weight).get(world, cargo) as i32;
                if let Some(unit) = world.units_mut().get_mut(id) {
                    let cx = &mut unit.complex;
                    cx.mCargo.remove(index);
                    cx.mCargoRoom = cx.mCargoRoom.wrapping_add(weight);
                }
                return keep;
            }
            Self::RestoreBehavior | Self::ResetLinks { .. } => {
                let Some(unit) = world.units().get(id) else {
                    return false;
                };
                let class = unit.unit.mUnitClass.and_then(|id| world.class(id)).and_then(|cls| cls.links.mBehavior);
                let available = |id: &crate::ids::BehaviorId| {
                    crate::world::unit_fields::behavior_id_from_index(world, id.index()).is_some()
                };
                let behavior = if let Self::ResetLinks { has_class } = self {
                    crate::units::cu_life::reset_behavior(has_class, class, available)
                } else {
                    let human = Query::IsHuman.get(world, handle) != 0;
                    crate::units::cu_life::inherited_behavior(unit.complex.mBehavior, human, class, available)
                };
                let Some(unit) = world.units_mut().get_mut(id) else {
                    return false;
                };
                unit.complex.mBehavior = behavior;
                if matches!(self, Self::ResetLinks { .. }) {
                    crate::units::cu_life::reset_links(&mut unit.complex);
                }
            }
            Self::InitializeClass(handle) => {
                let class = if handle.is_none() {
                    world.units().get(id).and_then(|u| u.unit.mUnitClass).and_then(|id| world.class(id))
                } else {
                    world.unit_classes().by_handle(handle)
                };
                let props = class.map(crate::units::cu_life::InitialProperties::read).unwrap_or_default();
                let Some(unit) = world.units_mut().get_mut(id) else {
                    return false;
                };
                props.install(unit);
            }
            #[cfg(test)]
            Self::HeroesInProduction(value) => {
                if let Some(pid) = world.units().get(id).and_then(|x| x.rts.mPlayer) {
                    if let Some(player) = world.player_mut(pid) {
                        player.fields.mNumHeroesInProduction = value;
                    }
                }
            }
            Self::Link(field, target) => {
                let link = rec::unit_id_in(world, target);
                let Some(x) = world.units_mut().get_mut(id) else { return false };
                let cx = &mut x.complex;
                match field {
                    Link::Owner => cx.mOwner = link,
                    Link::GatheredResource => cx.mGatheredResource = link,
                    Link::PreviousPart => cx.mPreviousPart = link,
                    Link::NextPart => cx.mNextPart = link,
                    Link::BlockingUnit => cx.mBlockingUnit = link,
                    Link::LastResource => cx.mLastResource = link,
                    Link::Holder => cx.mHolder = link,
                    Link::Mine => cx.mMine = link,
                    Link::HomeBase => cx.mHomeBase = link,
                    Link::LandAtHomeBase => {
                        cx.mHomeBase = link;
                        cx.mFlightTime = 0;
                    }
                    Link::LastAttacker => cx.mLastAttacker = link,
                    Link::Container => cx.mContainer = link,
                    Link::HoldByGrowth => {
                        // A held unit can refer back to the holder. Detach the
                        // list to allow shared access to every growth value.
                        let mut held = std::mem::take(&mut cx.mHeldUnits);
                        held.push(link);
                        let growth = |item: Option<crate::ids::UnitId>| {
                            item.and_then(|i| world.units().get(i)).map_or(0.0, |u| u.complex.mGrowth)
                        };
                        crate::units::msvc_sort::sort_by(&mut held, |x, y| growth(*x) < growth(*y));
                        world.units_mut().get_mut(id).expect("holder remains live during sort").complex.mHeldUnits =
                            held;
                    }
                    Link::AppendCargo => cx.mCargo.push(link),
                    Link::CargoAt(index) => cx.mCargo[index] = link,
                    Link::AppendTarget => cx.mCitizenBuildQueue.push(link),
                    Link::PrependTarget => cx.mCitizenBuildQueue.insert(0, link),
                }
            }
            Self::PreviousNext(set) => {
                let units = world.units_mut();
                if let Some(prev) = units.get(id).and_then(|x| x.complex.mPreviousPart).and_then(|id| units.get_mut(id))
                {
                    prev.complex.mNextPart = set.then_some(id);
                }
            }
            Self::Stop => {
                let stats = world.units().get(id).and_then(|x| x.unit.mStats);
                let bc = world.upgrade(stats).map_or(0.0, |s| s.fields.mBC);
                if let Some(x) = world.units_mut().get_mut(id) {
                    crate::units::cu_inline::set_velocity(&mut x.complex, bc, 0.0);
                }
            }
            Self::PatrolGroup(_) | Self::IgnoreTarget(_) | Self::CheckIgnored { .. } => unreachable!(),
            Self::Field(field) => {
                if let Some(record) = world.units_mut().get_mut(id) {
                    return field.apply(record);
                }
            }
        }
        false
    }
}

impl Field {
    fn apply(self, record: &mut crate::world::Unit) -> bool {
        let cx = &mut record.complex;
        match self {
            Self::Sound(value) => cx.mSound = value,
            Self::TimeWarp => cx.mColor = ee_base::math::types::GeColor { red: 0.2, green: 0.2, blue: 1.0 },
            Self::ClearHeal => cx.mHealEffect.mValue = u32::MAX,
            Self::ClearConversion => cx.mConversionEffect.mValue = u32::MAX,
            Self::ClearFire => cx.mFireEffect.mValue = 0,
            #[cfg(test)]
            Self::Invalidate => record.rts.mIsValid = false,
            Self::ClearGoal => cx.mGoalState = None,
            Self::ClearActiveGoal => cx.mActiveGoal = None,
            Self::ClearAnimationTime => cx.mAnimationTime = 0,
            Self::ClearShiftQueued => cx.mHasShiftQueuedBuild = false,
            Self::ClearCloakedTime => cx.mCloaked = 0,
            Self::ClearCloakable => cx.mIsCloakable = false,
            Self::ClearCloaked => cx.mIsCloaked = false,
            Self::ReplaceAffecting(kept) => cx.mAffectingAreaEffects = kept,
            Self::ResetEffectCount => cx.mNumAreaEffects = 0,
            Self::CountEffect => cx.mNumAreaEffects = cx.mNumAreaEffects.wrapping_add(1),
            Self::ClearGarrison => crate::units::u12a_small::clear_garrison(cx),
            Self::ClearCollision => crate::units::u12a_small::clear_collision_state(cx),
            #[cfg(test)]
            Self::ClearHeld => cx.mHeldUnits.clear(),
            Self::ClearBuildTargets => cx.mCitizenBuildQueue.clear(),
            Self::ClearIgnored => cx.mIgnoredTargets.clear(),
            Self::ClearQueue => cx.mBuildQueue.clear(),
            Self::PopQueue => {
                cx.mBuildQueue.pop().expect("nonempty production queue");
            }
            Self::Research(value) => cx.mCurrentResearch = value,
            Self::Foundation(value) => cx.mIsFoundation = value,
            Self::ProductionTime(value) => cx.mProductionTime = value,
            Self::Animation(value) => cx.mAnimation = value,
            Self::PauseAnimation(value) => cx.mIsAnimationPaused = value,
            Self::CargoRoom(value) => cx.mCargoRoom = value,
            Self::GarrisonCount(value) => cx.mGarrisonCount = value,
            Self::GarrisonPopulation(value) => cx.mGarrisonPopulation = value,
            Self::WaterState(value) => cx.mWaterState = value,
            Self::Disabled(value) => cx.mIsDisabled = value,
            Self::DisabledReason(value) => cx.mDisabledReason = value,
            Self::CamouflageTimer(value) => cx.mCamouflageTimer = value,
            Self::U32C(value) => cx.mU32C = value,
            Self::Growth(value) => cx.mGrowth = value,
            Self::CollisionRadius(value) => cx.mCollisionRadius = value,
            Self::Tinted(value) => cx.mIsTinted = value,
            Self::Built(value) => cx.mIsBuilt = value,
            Self::Paid => cx.mIsPaidFor = true,
            Self::RemoveHeld(value) => {
                cx.mHeldUnits.remove(value);
            }
            Self::RemoveTarget(value) => {
                cx.mCitizenBuildQueue.remove(value);
            }
            Self::RemoveProduction(value) => {
                cx.mBuildQueue.remove(value);
            }
            Self::PrependProduction(value) => cx.mBuildQueue.insert(0, value),
            Self::AppendProduction(value) => cx.mBuildQueue.push(value),
            Self::QueueTechnology(index, tech) => cx.mBuildQueue[index].mTechnology = tech,
            Self::AddContact(value) => record.add_contact_head(value),
            Self::RemoveContact(value) => return record.remove_contact(value),
        }
        false
    }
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
                Query::UnitSet(index) => {
                    b = i64::from(index);
                    Query::UnitSet(0)
                }
                Query::InUnitSet(index) => {
                    b = i64::from(index);
                    Query::InUnitSet(0)
                }
                Query::SetHasType(handle) => {
                    a = handle;
                    Query::SetHasType(0)
                }
                Query::PlayerAt(slot) => {
                    b = i64::from(slot);
                    Query::PlayerAt(0)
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
                    b = i64::from(index);
                    Query::LookupClass(0)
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
                Self::MoveCoordinates((x, y)) => (Trace::MoveCoordinates, 0, x, y),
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
                    Field::Research(x) => (Trace::SetResearch, 0, i64::from(x), 0),
                    Field::Foundation(x) => (Trace::SetFoundation, 0, i64::from(x), 0),
                    Field::ProductionTime(x) => (Trace::SetProductionTime, 0, i64::from(x), 0),
                    Field::Animation(x) => (Trace::SetAnimation, 0, i64::from(x), 0),
                    Field::PauseAnimation(x) => (Trace::SetPauseAnimation, 0, i64::from(x), 0),
                    Field::CargoRoom(x) => (Trace::SetCargoRoom, 0, i64::from(x), 0),
                    Field::GarrisonCount(x) => (Trace::SetGarrisonCount, 0, i64::from(x), 0),
                    Field::GarrisonPopulation(x) => (Trace::SetGarrisonPopulation, 0, i64::from(x), 0),
                    Field::WaterState(x) => (Trace::SetWaterState, 0, i64::from(x), 0),
                    Field::Disabled(x) => (Trace::SetDisabled, 0, i64::from(x), 0),
                    Field::DisabledReason(x) => (Trace::SetDisabledReason, 0, i64::from(x), 0),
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
                        (Trace::SetPrependProduction, 0, i64::from(x.mTechnology), i64::from(x.mFlag))
                    }
                    Field::AppendProduction(x) => {
                        (Trace::SetAppendProduction, 0, i64::from(x.mTechnology), i64::from(x.mFlag))
                    }
                    Field::QueueTechnology(x, y) => (Trace::SetQueueTechnology, 0, x as i64, i64::from(y)),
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
mod tests {
    use super::*;
    use crate::world::{Unit, UnitClassUpgrade};

    #[test]
    fn cargo_checks_the_passenger_then_classifies_the_carrier() {
        let mut reads = Vec::new();
        let kind = DeathSwap(Some(UnitHandle::from_raw(71))).recorded(None, |key, unit, arg| {
            reads.push((key, unit, arg));
            if key == Trace::SwapKind {
                5
            } else {
                0
            }
        });
        assert_eq!(kind, Some(5));
        assert_eq!(
            reads,
            [
                (Trace::PeerLinked(LinkedUnit::PreviousPart), 71, 0),
                (Trace::ShuttingDown, 0, 0),
                (Trace::SwapKind, 0, 0),
            ]
        );
        let mut unit_reads = Vec::new();
        assert_eq!(
            DeathSwap(None).recorded(None, |key, unit, arg| {
                unit_reads.push((key, unit, arg));
                1
            }),
            None
        );
        assert_eq!(unit_reads, [(Trace::Linked(LinkedUnit::PreviousPart), 0, 0)]);
    }

    #[test]
    fn removing_a_contact_reports_only_the_first_release() {
        let mut world = World::new();
        let (_, source) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let (_, peer) = world.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        Change::Field(Field::AddContact(peer)).apply(&mut world, UnitHandle::from_u64(source));
        let remove = || Change::Field(Field::RemoveContact(peer));
        assert!(!remove().apply(&mut world, None));
        assert!(remove().apply(&mut world, UnitHandle::from_u64(source)));
        assert!(!remove().apply(&mut world, UnitHandle::from_u64(source)));
    }

    #[test]
    fn a_contact_that_names_no_unit_changes_nothing() {
        let mut world = World::new();
        let (id, unit) = world.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let (peer_id, peer) = world.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        crate::units::cu_cargo::add_contact_in(&mut world, Some(unit), Some(peer));
        let state = |world: &World| {
            let holders = [id, peer_id].map(|id| world.units().holders(id));
            (world.units().get(id).unwrap().contacts().to_vec(), holders)
        };
        let before = state(&world);
        assert_eq!(before.0, [peer]);
        crate::units::cu_cargo::add_contact_in(&mut world, Some(unit), None);
        assert_eq!(state(&world), before);
        assert!(!Change::Field(Field::RemoveContact(peer)).apply(&mut world, None));
        assert_eq!(state(&world), before);
    }

    #[test]
    fn passenger_lookup_and_clearance_use_the_first_matching_unsigned_id() {
        let mut world = World::new();
        let mut passenger = Box::new(Unit::new(true));
        passenger.rts.mUnitID = u32::MAX - 1;
        let (pid, plane) = world.units_mut().insert(passenger, true);
        let mut other = Box::new(Unit::new(true));
        other.rts.mUnitID = u32::MAX - 1;
        let (other_id, other) = world.units_mut().insert(other, true);
        let mut airport = Box::new(Unit::new(true));
        airport.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        airport.complex.mCargo = vec![None, Some(pid), Some(other_id)];
        airport.complex.mExitingUnitID = -2;
        let (id, carrier) = world.units_mut().insert(airport, true);
        assert_eq!(Query::PassengerIndex(0).get(&world, carrier), 0);
        assert_eq!(Query::PassengerIndex(-2).get(&world, carrier), -1);
        let saved = i64::from(u32::MAX - 1);
        assert_eq!(Query::PassengerIndex(saved).get(&world, carrier), 1);
        assert_eq!(LinkedUnit::Passenger(saved).get(&world, carrier), UnitHandle::from_u64(plane));
        assert!(!Change::ReleaseExiting(UnitHandle::from_u64(other)).apply(&mut world, UnitHandle::from_u64(carrier)));
        assert_eq!(world.units().get(id).unwrap().complex.mExitingUnitID, -2);
        assert!(Change::ReleaseExiting(UnitHandle::from_u64(plane)).apply(&mut world, UnitHandle::from_u64(carrier)));
        assert_eq!(world.units().get(id).unwrap().complex.mExitingUnitID, -1);
    }

    #[test]
    fn unload_credits_live_weight_and_checks_holders_before_release() {
        let mut w = World::new();
        let class = crate::ids::ClassId::new(1);
        let mut item = crate::world::UnitClass::new();
        item.fields.mWeight = 2;
        w.unit_classes_mut().insert(class, item);
        let mut cargo = Box::new(Unit::new(true));
        cargo.unit.mUnitClass = Some(class);
        let (pid, peer) = w.units_mut().insert(cargo, true);
        let mut transport = Box::new(Unit::new(true));
        transport.complex.mCargoRoom = 1;
        transport.complex.mCargo = vec![Some(pid), None, Some(pid)];
        let (id, holder) = w.units_mut().insert(transport, true);
        let unload = |index| Change::UnloadCargo { cargo: UnitHandle::from_u64(peer), index };
        w.units_mut().set_holders(pid, 2);
        assert!(unload(2).apply(&mut w, UnitHandle::from_u64(holder)));
        let cx = &w.units().get(id).unwrap().complex;
        assert_eq!(cx.mCargo, [Some(pid), None]);
        assert_eq!(cx.mCargoRoom, 3);
        w.units_mut().set_holders(pid, 1);
        w.units_mut().get_mut(id).unwrap().complex.mCargoRoom = i32::MAX;
        assert!(!unload(0).apply(&mut w, UnitHandle::from_u64(holder)));
        let cx = &w.units().get(id).unwrap().complex;
        assert_eq!(cx.mCargo, [None]);
        assert_eq!(cx.mCargoRoom, i32::MIN + 1);
    }

    #[test]
    fn hidden_check_sees_new_coordinates_without_replacing_the_old_tile() {
        let mut w = World::new();
        let class = crate::ids::ClassId::new(1);
        let mut item = crate::world::UnitClass::new();
        item.fields.mIsObstacle = true;
        item.fields.mIsProjectile = false;
        item.fields.mDomains = 0;
        item.fields.mMaxVelocity = 0.;
        w.unit_classes_mut().insert(class, item);
        let mut u = Box::new(Unit::new(true));
        u.unit.mUnitClass = Some(class);
        let old = crate::ids::TilePos::new(4, 5);
        u.rts.mTile = Some(old);
        let (id, handle) = w.units_mut().insert(u, true);
        assert!(Change::MoveCoordinates((9, 8)).apply(&mut w, UnitHandle::from_u64(handle)));
        let u = w.units().get(id).unwrap();
        assert_eq!((u.rts.mTileX, u.rts.mTileY, u.rts.mTile), (9, 8, Some(old)));
        assert!(
            !Change::MoveCoordinates((crate::units::eu_body::OFF_MAP, 0)).apply(&mut w, UnitHandle::from_u64(handle))
        );
    }

    #[test]
    fn selection_follows_the_complex_member_and_the_live_group_generation() {
        let mut w = World::new();
        let pid = crate::ids::PlayerId::new(1).unwrap();
        let mut p = Box::new(Player::new());
        let (cid, member) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let group = w.groups_mut().alloc(Default::default());
        w.groups_mut().get_mut(group).unwrap().units.push(UnitHandle::from_u64(member).unwrap());
        p.objects.mSelectedGroup = Some(group);
        w.set_player(pid, p);
        let mut source = Box::new(Unit::new(true));
        source.rts.mPlayer = Some(pid);
        source.unit.mComplexUnit = Some(cid);
        let (_, handle) = w.units_mut().insert(source, true);
        assert_eq!(Query::Selected.get(&w, handle), 1);
        w.groups_mut().remove(group);
        let replacement = w.groups_mut().alloc(Default::default());
        w.groups_mut().get_mut(replacement).unwrap().units.push(UnitHandle::from_u64(member).unwrap());
        assert_eq!(Query::Selected.get(&w, handle), 0);
    }

    #[test]
    fn holding_sorts_by_live_growth_including_self_and_missing_links() {
        let mut w = World::new();
        let (id, holder) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let (pid, peer) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        w.units_mut().get_mut(id).unwrap().complex.mGrowth = 3.;
        w.units_mut().get_mut(pid).unwrap().complex.mGrowth = 2.;
        for target in [holder, 0, peer] {
            Change::Link(Link::HoldByGrowth, UnitHandle::from_u64(target)).apply(&mut w, UnitHandle::from_u64(holder));
        }
        assert_eq!(w.units().get(id).unwrap().complex.mHeldUnits, [None, Some(pid), Some(id)]);
    }

    #[test]
    fn initializing_a_unit_uses_the_selected_class_and_falls_back_to_its_own_class() {
        let mut world = World::new();
        let id = crate::ids::ClassId::new(1);
        let mut own = crate::world::UnitClass::new();
        own.fields.mScale = 1.5;
        own.fields.mIsDeletable = true;
        world.unit_classes_mut().insert(id, own);
        let mut other = crate::world::UnitClass::new();
        other.fields.mScale = 2.0;
        other.fields.mTransportCapacity = 6;
        other.fields.mInnerCollisionSphere = 2.25;
        other.fields.mCategory = 6;
        other.fields.mIsDeletable = false;
        let selected = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), other);
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mUnitClass = Some(id);
        let (uid, source) = world.units_mut().insert(unit, true);
        Change::InitializeClass(Some(selected)).apply(&mut world, UnitHandle::from_u64(source));
        let unit = world.units().get(uid).unwrap();
        assert_eq!(unit.physical_model.scale, 2.0);
        assert!(unit.complex.mIsCitizen);
        assert!(!unit.complex.mIsDeletable);
        assert_eq!((unit.complex.mCargoRoom, unit.complex.mCollisionRadius), (6, 2.25));
        Change::InitializeClass(None).apply(&mut world, UnitHandle::from_u64(source));
        let unit = world.units().get(uid).unwrap();
        assert_eq!(unit.physical_model.scale, 1.5);
        assert!(unit.complex.mIsDeletable);
    }

    #[test]
    fn class_queries_resolve_explicit_handles_without_requiring_a_source_unit() {
        let mut world = World::new();
        let id = crate::ids::ClassId::new(2);
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = u32::MAX;
        class.fields.mWeight = -7;
        let handle = world.unit_classes_mut().insert(id, class);
        assert_eq!(Query::LookupClass(2).get(&world, 0) as u64, handle.raw_u64());
        assert_eq!(Query::LookupClass(-1).get(&world, 0), 0);
        assert_eq!(Query::SelectedClass(Some(handle), ClassField::Weight).get(&world, 0), -7);
        assert_eq!(Query::SelectedClass(None, ClassField::Weight).get(&world, 0), 0);
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mUnitClass = Some(id);
        let (_, source) = world.units_mut().insert(unit, true);
        assert_eq!(Query::SelectedClass(None, ClassField::Weight).get(&world, source), -7);
        assert_eq!(Query::Class(ClassField::UnitType).get(&world, source), -1);
        assert_eq!(Query::Class(ClassField::UnsignedType).get(&world, source), i64::from(u32::MAX));
    }

    #[test]
    fn area_effect_replacement_installs_the_retained_handles() {
        let mut unit = Unit::new(true);
        let mut list = crate::tech::area_effect::EeAreaEffectList::default();
        list.items.push(crate::ids::AreaEffectHandle::from_raw(1).unwrap());
        Field::ReplaceAffecting(list.clone()).apply(&mut unit);
        assert_eq!(unit.complex.mAffectingAreaEffects.items, list.items);
    }

    #[test]
    fn stance_uses_the_correct_side_and_skips_unplaced_players() {
        let mut world = World::new();
        let mut add = |slot: u8| {
            let id = crate::ids::PlayerId::new(slot).unwrap();
            let mut p = Box::new(Player::new());
            p.rts.mPlayerID = u32::from(slot);
            p.saved.mEnemies[2] = 7;
            world.set_player(id, p);
            let mut record = Box::new(Unit::new(true));
            record.rts.mPlayer = Some(id);
            let (_, unit) = world.units_mut().insert(record, true);
            (unit, world.player_handle(id), id)
        };
        let (a, pa, _) = add(1);
        let (b, pb, second) = add(2);
        assert_eq!(Query::Stance(UnitHandle::from_u64(b)).get(&world, a), 7);
        assert_eq!(Query::StanceToward(PlayerHandle::from_u64(pb)).get(&world, a), 7);
        assert!(!crate::units::uai_cond::OwnerState::read(&world, world.units().get_by_handle(a)).flags.human);
        assert_eq!(Query::EnemyState(PlayerHandle::from_u64(pa)).get(&world, b), 7);
        assert_eq!(Query::Hostile(UnitHandle::from_u64(b)).get(&world, a), 1);
        assert_eq!(Query::Hostile(UnitHandle::from_u64(a)).get(&world, b), 0);
        assert_eq!(Query::Hostile(UnitHandle::from_u64(b)).get(&world, b), 0);
        assert_eq!(Query::Friend(PlayerHandle::from_u64(pb)).get(&world, b), 1);
        assert_eq!(Query::Friend(PlayerHandle::from_u64(pb)).get(&world, a), 0);
        world.take_player(second);
        assert_eq!(Query::Stance(UnitHandle::from_u64(b)).get(&world, a), 0);
        assert_eq!(Query::Friend(PlayerHandle::from_u64(pb)).get(&world, a), 1);
        assert_eq!(Query::Friend(PlayerHandle::from_u64(pa)).get(&world, 0), 1);
    }

    #[test]
    fn linked_model_reads_preserve_bits_and_missing_targets() {
        let mut world = World::new();
        let mut linked = Box::new(Unit::new(true));
        linked.physical_model.scale = -0.0;
        linked.physical_model.location.m[2][3] = -22.5;
        let (id, _) = world.units_mut().insert(linked, true);
        let mut record = Box::new(Unit::new(false));
        record.unit.mComplexUnit = Some(id);
        let (_, unit) = world.units_mut().insert(record, false);
        assert_eq!(FloatField::ComplexScale.resolve(&world, UnitHandle::from_u64(unit)).to_bits(), (-0.0f32).to_bits());
        assert_eq!(Query::ComplexLocation(2).get(&world, unit), i64::from((-22.5f32).to_bits()));
        world.units_mut().remove(id);
        assert_eq!(FloatField::ComplexScale.resolve(&world, UnitHandle::from_u64(unit)), 0.0);
        assert_eq!(Query::ComplexLocation(2).get(&world, unit), 0);
        assert_eq!(Query::BuildQueueIndex(UnitHandle::from_u64(unit)).get(&world, 0), -1);
        assert_eq!(Query::PlayerAt(u16::MAX).get(&world, unit), 0);
    }

    #[test]
    fn protection_reads_the_linked_complex_unit() {
        let mut world = World::new();
        let mut linked = Box::new(Unit::new(true));
        linked.complex.mIsDisabled = true;
        linked.complex.mDisabledReason = 0x1c;
        let (id, _) = world.units_mut().insert(linked, true);
        let mut record = Box::new(Unit::new(false));
        record.unit.mComplexUnit = Some(id);
        let (_, unit) = world.units_mut().insert(record, false);
        assert_eq!(Query::ComplexDisabled.get(&world, unit), 1);
        assert_eq!(Query::ComplexProtected.get(&world, unit), 1);
        world.units_mut().get_mut(id).unwrap().complex.mDisabledReason = 0;
        assert_eq!(Query::ComplexProtected.get(&world, unit), 0);
    }

    #[test]
    fn stop_reads_the_velocity_floor_from_the_supplied_world() {
        let mut world = World::new();
        let mut upgrade = UnitClassUpgrade::new(None);
        upgrade.fields.mBC = 3.5;
        upgrade.fields.mRange = 9.25;
        upgrade.fields.mLineOfSight = 13.;
        upgrade.fields.mInverseMaxVelocity = 0.25;
        upgrade.fields.mConversionResistance = 1.;
        let stats = world.register_upgrade(upgrade);
        let mut record = Box::new(Unit::new(true));
        record.unit.mStats = Some(stats);
        record.complex.mVelocity = 8.0;
        let (id, unit) = world.units_mut().insert(record, true);
        assert_eq!(FloatField::Range.resolve(&world, UnitHandle::from_u64(unit)), 9.25);
        assert_eq!(FloatField::LineOfSight.resolve(&world, UnitHandle::from_u64(unit)), 13.);
        assert_eq!(FloatField::InverseMaxVelocity.resolve(&world, UnitHandle::from_u64(unit)), 0.25);
        assert_eq!(FloatField::ConversionResistance.resolve(&world, UnitHandle::from_u64(unit)), 1.);
        Change::Stop.apply(&mut world, UnitHandle::from_u64(unit));
        let cx = &world.units().get(id).unwrap().complex;
        assert_eq!((cx.mVelocity, cx.mF21C), (0.0, 3.5));
        world.remove_upgrade(stats);
        Change::Stop.apply(&mut world, UnitHandle::from_u64(unit));
        assert_eq!(world.units().get(id).unwrap().complex.mF21C, 0.0);
        assert_eq!(FloatField::Range.resolve(&world, UnitHandle::from_u64(unit)), 0.0);
        assert_eq!(FloatField::LineOfSight.resolve(&world, UnitHandle::from_u64(unit)), 0.);
        assert_eq!(FloatField::InverseMaxVelocity.resolve(&world, UnitHandle::from_u64(unit)), 0.);
        assert_eq!(FloatField::ConversionResistance.resolve(&world, UnitHandle::from_u64(unit)), 0.);
    }

    #[test]
    fn linked_parts_handle_self_links_and_retired_slots() {
        let mut world = World::new();
        let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let (other_id, other) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        assert_eq!(Query::SamePlayer(UnitHandle::from_u64(other)).get(&world, unit), 1);
        Change::Link(Link::PreviousPart, UnitHandle::from_u64(unit)).apply(&mut world, UnitHandle::from_u64(unit));
        Change::PreviousNext(true).apply(&mut world, UnitHandle::from_u64(unit));
        assert_eq!(LinkedUnit::PreviousNext.get(&world, unit), UnitHandle::from_u64(unit));
        Change::Link(Link::PreviousPart, UnitHandle::from_u64(other)).apply(&mut world, UnitHandle::from_u64(unit));
        Change::PreviousNext(true).apply(&mut world, UnitHandle::from_u64(unit));
        assert_eq!(LinkedUnit::NextPart.get(&world, other), UnitHandle::from_u64(unit));
        world.units_mut().remove(other_id);
        assert_eq!(LinkedUnit::PreviousPart.get(&world, unit), None);
        assert_eq!(LinkedUnit::PreviousNext.get(&world, unit), None);
    }

    #[test]
    fn queues_keep_signed_technology_and_normalize_flags() {
        let mut world = World::new();
        let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        Change::Field(Field::AppendProduction(production_entry(22, 0))).apply(&mut world, UnitHandle::from_u64(unit));
        Change::Field(Field::PrependProduction(production_entry(-77, -1)))
            .apply(&mut world, UnitHandle::from_u64(unit));
        assert_eq!(Query::Technology(0).get(&world, unit), -77);
        assert_eq!(Query::FrontFlag.get(&world, unit), 1);
        assert_eq!(Query::BackTech.get(&world, unit), 22);
        Change::Field(Field::QueueTechnology(1, 33)).apply(&mut world, UnitHandle::from_u64(unit));
        assert_eq!(Query::BackTech.get(&world, unit), 33);
        assert_eq!(Query::QueueSize.get(&world, unit), 2);
    }

    #[test]
    fn consecutive_changes_stay_with_the_original_generation() {
        use crate::units::step::UnitStep;
        let mut world = World::new();
        let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let mut step = UnitStep::new(&mut world, handle, false);
        step.change(Change::Field(Field::CargoRoom(7)));
        assert_eq!(step.world.units().get(id).unwrap().complex.mCargoRoom, 7);
        let unit = step.world.units_mut().remove(id).unwrap().unit;
        let (replacement, same_handle) = step.world.units_mut().insert(unit, true);
        assert_eq!(same_handle, handle);
        assert_ne!(replacement, id);
        step.change(Change::Field(Field::CargoRoom(11)));
        assert_eq!(step.world.units().get(replacement).unwrap().complex.mCargoRoom, 7);
    }

    #[test]
    fn retained_generation_begins_model_teardown_only_on_the_final_release() {
        use crate::units::step::UnitStep;
        let mut world = World::new();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mNumOrbitals = 1;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().add_holder(key).unwrap();
        assert!(FinalRelease::from_step(UnitStep::retained(&mut world, key)).is_none());
        assert_eq!(world.units().get(key).unwrap().complex.mNumOrbitals, 1);
        let last = FinalRelease::from_step(UnitStep::retained(&mut world, key)).unwrap();
        assert_eq!(last.unit, UnitHandle::from_u64(handle));
        assert!(matches!(last.release, Release::Complex(model) if model.key==key));
        assert_eq!(world.units().get(key).unwrap().complex.mNumOrbitals, 0);
        assert_eq!(world.units().holders(key), Some(1));
    }

    #[test]
    fn final_or_stale_release_never_projects_a_unit() {
        use crate::units::step::UnitStep;
        let mut world = World::new();
        let (id, handle) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let mut step = UnitStep::new(&mut world, handle, false);
        assert_eq!(step.retain(), Some(id));
        assert_eq!(
            step.release(|u, item| (u.holders(id), item.as_handle())),
            Some(Release::Retained((Some(1), handle)))
        );
        assert_eq!(
            UnitStep::new(&mut world, handle, false).release(|_, _| panic!("final")),
            Some(Release::<()>::Simple)
        );
        world.units_mut().remove(id);
        assert_eq!(UnitStep::new(&mut world, handle, false).release::<()>(|_, _| panic!("stale")), None);
    }
}
