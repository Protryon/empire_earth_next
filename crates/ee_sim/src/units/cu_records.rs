//! Typed record operations. Only plain reads and stores run under the world borrow.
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
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Query {
    WorldClearing,
    SetHasType(Option<UnitSetHandle>),
    InUnitSet(u32),
    NumPlayers,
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
            Self::PreviousPart => cx.previous_part,
            Self::NextPart => cx.next_part,
            Self::PreviousNext => units.get(cx.previous_part?)?.complex.next_part,
            Self::LastAttacker => cx.last_attacker,
            Self::Owner => cx.owner,
            Self::Holder => cx.holder,
            Self::Container => cx.container,
            Self::HomeBase => cx.home_base,
            Self::Mine => cx.mine,
            Self::Gathered => cx.gathered_resource,
            Self::Blocking => cx.blocking_unit,
            Self::LastResource => cx.last_resource,
            Self::Cargo(index) => cx.cargo[index],
            Self::Passenger(saved) => return passenger(units, source, saved)?.1,
            #[cfg(test)]
            Self::BuildTarget(index) => cx.citizen_build_queue[index],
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
        (Some(a), Some(b)) => i64::from(a.saved.enemies[b.raw_id() as usize]),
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
        let Some(attacker) = source.complex.last_attacker.and_then(|id| world.units().get(id)) else {
            return Threat::None;
        };
        let Some(last) = attacker.key() else { return Threat::None };
        let goal = super::goal_obj::GoalLink::read(world, attacker.complex.goal_state);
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

/// The type in the answer of [`ClassField::UnitType`]; a unit without a class answers 0.
pub(super) fn unit_type_in(answer: i64) -> Option<crate::ids::ClassId> {
    crate::ids::ClassId::from_record(i32::try_from(answer).ok()?)
}

#[derive(Clone, Copy)]
pub(super) struct AffectingGraphic(pub i64);

#[cfg(not(test))]
impl RecordQuery for AffectingGraphic {
    type Value = Option<Option<crate::world::graphic_effects::GraphicEffectId>>;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> Self::Value {
        super::cu_world::graphic_in(world, rec::unit_in(world, unit)?, self)
    }
}

impl RecordQuery for FloatField {
    type Value = f32;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> f32 {
        let Some(u) = rec::unit_in(world, unit) else { return 0.0 };
        let class = || world.class(u.unit.unit_class?);
        let stats = || world.upgrade(u.unit.stats).map(|s| &s.fields);
        match self {
            Self::Scale => stats().map_or(0.0, |s| s.scale),
            Self::InnerSphere => class().map_or(0.0, |c| c.fields.inner_collision_sphere),
            Self::CruiseAltitude => class().map_or(0.0, |c| c.fields.cruise_altitude),
            Self::ComplexScale => {
                u.unit.complex_unit.and_then(|id| world.units().get(id)).map_or(0.0, |c| c.physical_model.scale)
            }
            Self::Growth => u.complex.growth,
            #[cfg(test)]
            Self::Radius => u.complex.collision_radius,
            Self::Range => stats().map_or(0.0, |s| s.range),
            Self::Attack => stats().map_or(0.0, |s| s.attack),
            Self::MaxVelocity => stats().map_or(0.0, |s| s.max_velocity),
            Self::AreaEffect => stats().map_or(0.0, |s| s.area_effect),
            Self::LineOfSight => stats().map_or(0.0, |s| s.line_of_sight),
            Self::InverseMaxVelocity => stats().map_or(0.0, |s| s.inverse_max_velocity),
            Self::ConversionResistance => stats().map_or(0.0, |s| s.conversion_resistance),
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
        Some(crate::app::active::swap_kind(world, unit))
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

/// The placed player of a slot. A slot that is empty or past the last player names nobody.
#[derive(Clone, Copy)]
pub(super) struct SlotPlayer(pub u16);

impl RecordQuery for SlotPlayer {
    type Value = Option<PlayerHandle>;
    fn resolve(self, world: &World, _: Option<UnitHandle>) -> Self::Value {
        let slot = crate::ids::PlayerId::from_index(usize::from(self.0)).filter(|_| self.0 < 17)?;
        world.player(slot)?.key()
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(Trace, u64, i64) -> i64) -> Self::Value {
        PlayerHandle::from_u64(read(Trace::SlotPlayer, 0, i64::from(self.0)) as u64)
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
                world.class(source()?.unit.unit_class?)
            }
        };
        let player =
            |handle| rec::unit_in(world, handle).and_then(|u| u.rts.player).and_then(|id| world.player_key(id));
        let units = world.units();
        match self {
            Self::WorldClearing => {
                return crate::world::WorldView::from_world(world).map_or(0, |v| i64::from(v.clearing()));
            }
            Self::InUnitSet(index) => {
                return i64::from(crate::units::UnitMembership { unit: handle, index: index as usize }.resolve(world));
            }
            Self::SetHasType(set) => {
                let ty = units
                    .get_by_handle(handle)
                    .and_then(|u| world.class(u.unit.unit_class?))
                    .map(|c| c.fields.unit_type)
                    .unwrap_or_default();
                return i64::from(crate::app::unit_sets::contains_handle_in(world, set, ty));
            }
            Self::NumPlayers => {
                return crate::world::WorldView::from_world(world).map_or(0, |v| v.num_players() as i64);
            }
            Self::BuildQueueIndex(other) => {
                let target = units.id_of_handle(other);
                return units
                    .get_by_handle(handle)
                    .and_then(|u| u.complex.citizen_build_queue.iter().position(|&t| t == target))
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
                    rec::order_map(world)
                        .and_then(|map| map.tile(x, y))
                        .is_some_and(|t| t.terrain_type() == TerrainType::SPACE),
                );
            }
            Self::AtcCargoRoom(other) => {
                return selected(other)
                    .and_then(|cls| {
                        let slot = usize::try_from(i64::from(cls.fields.air_traffic_type) - 1).ok()?;
                        let owner = world.player_by_handle(rec::player_key_in(world, source()?.rts.player))?;
                        let control = owner.objects.air_traffic.get(slot).copied().flatten()?;
                        let atc = world.atcs().get(control)?;
                        Some(i64::from(atc.max_cargo.wrapping_sub(atc.used_cargo)))
                    })
                    .unwrap_or(0);
            }
            _ => {}
        }
        let Some(x) = source() else {
            return match self {
                Self::SamePlayer(other) => i64::from(player(other).is_none()),
                Self::ContactMissing(_) | Self::Friend(_) => 1,
                Self::FindHeld(_) | Self::PassengerIndex(_) => -1,
                _ => 0,
            };
        };
        let cx = &x.complex;
        let complex = || x.unit.complex_unit.and_then(|id| units.get(id));
        let stats = || world.upgrade(x.unit.stats).map(|s| &s.fields);
        let owner = || x.rts.player.and_then(|id| world.player(id));
        let other_owner = |handle| world.player(rec::unit_in(world, handle)?.rts.player?);
        let explicit = |handle: Option<PlayerHandle>| world.player(world.player_id_of_addr(handle?)?);
        // Object/list queries also accept players staged during a load.
        let registered = || owner().or_else(|| world.player_by_handle(world.player_key(x.rts.player?)));
        #[cfg(test)]
        let lists = || registered()?.lists.as_deref();
        let classes = |other| {
            let left = world.class(x.unit.unit_class?)?;
            let right = world.class(rec::unit_in(world, other)?.unit.unit_class?)?;
            Some((left, right))
        };
        match self {
            Self::ComplexCommand => x
                .unit
                .complex_unit
                .and_then(|id| crate::world::UnitView::from_world_id(world, id))
                .map_or(crate::unit_ids::EEUnitActionID::kActionInvalid, |x| x.command_type()) as i64,
            Self::ComplexLocation(axis) => {
                complex().map_or(0, |x| i64::from(x.physical_model.location.m[axis.min(2)][3].to_bits()))
            }
            #[cfg(test)]
            Self::ProjectileClass => x
                .unit
                .unit_class
                .and_then(|id| world.class(id))
                .and_then(|class| world.class(class.links.projectile_class?))
                .map_or(0, |cls| cls.as_handle().raw_u64() as i64),
            Self::WorldClearing
            | Self::SetHasType(_)
            | Self::InUnitSet(_)
            | Self::NumPlayers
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
                i64::from(mine.is_some_and(|p| p.key() == handle) || stance(mine, explicit(handle)) == 0)
            }
            Self::ComplexDisabled => i64::from(complex().is_some_and(|u| u.complex.is_disabled)),
            Self::ComplexProtected => i64::from(complex().is_some_and(|u| u.complex.is_in_a_spell())),
            Self::HasComputer => i64::from(registered().is_some_and(|p| p.objects.computer_player.is_some())),
            Self::IsHuman => i64::from(registered().is_some_and(Player::is_human)),
            Self::Selected => {
                let selected = owner().and_then(|p| {
                    world.groups().get(p.objects.selected_group)
                });
                let complex = x.unit.complex_unit.and_then(|id| units.key_of(id));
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
                i64::from(player(other) == x.rts.player.and_then(|id| world.player_key(id)))
            }
            Self::SameType(other) => {
                i64::from(classes(other).is_some_and(|(a, b)| a.fields.unit_type == b.fields.unit_type))
            }
            Self::SameTileSize(other) => {
                i64::from(classes(other).is_some_and(|(a, b)| a.fields.tile_size == b.fields.tile_size))
            }
            Self::VitalBuildings => owner().map_or(0, |p| i64::from(p.saved.num_vital_buildings)),
            Self::Capitols => owner().map_or(0, |p| i64::from(p.saved.num_capitols)),
            #[cfg(test)]
            Self::HeroesInProduction => owner().map_or(0, |p| i64::from(p.fields.num_heroes_in_production)),
            #[cfg(test)]
            Self::HeroLimit => owner().map_or(0, |p| i64::from(p.fields.hero_limit)),
            Self::JitManufacturing => owner().map_or(0, |p| i64::from(p.fields.jit_manufacturing)),
            Self::InstantBuild => owner().map_or(0, |p| i64::from(p.fields.instant_build)),
            Self::PlayerId => owner().map_or(0, |p| i64::from(p.rts.player_id)),
            #[cfg(test)]
            Self::WeaponTag => i64::from(cx.weapon_tag_point),
            Self::HasSound => i64::from(cx.sound.is_some()),
            #[cfg(test)]
            Self::NoHealEffect => i64::from(cx.heal_effect.value == u32::MAX),
            #[cfg(test)]
            Self::NoConversion => i64::from(cx.conversion_effect.value == u32::MAX),
            #[cfg(test)]
            Self::FireEffect => i64::from(cx.fire_effect.value),
            Self::HitPoints => i64::from(x.unit.hit_points),
            Self::Built => i64::from(cx.is_built),
            Self::Research => i64::from(TechnologyId::to_record(cx.current_research)),
            #[cfg(test)]
            Self::PatrolGroup => cx.patrol_group.map_or(0, PatrolGroupId::to_raw) as i64,
            #[cfg(test)]
            Self::Foundation => i64::from(cx.is_foundation),
            #[cfg(test)]
            Self::HasCommand => i64::from(cx.command.is_some()),
            #[cfg(test)]
            Self::Animation => i64::from(cx.animation),
            Self::QueueSize => cx.build_queue.len() as i64,
            Self::QueueEmpty => i64::from(cx.build_queue.is_empty()),
            Self::FrontFlag => i64::from(cx.build_queue[0].flag),
            #[cfg(test)]
            Self::BackTech => i64::from(cx.build_queue.last().expect("nonempty production queue").technology.raw()),
            Self::CargoRoom => i64::from(cx.cargo_room),
            Self::GarrisonCount => i64::from(cx.garrison_count),
            Self::GarrisonPopulation => i64::from(cx.garrison_population),
            Self::CargoCount => cx.cargo.len() as i64,
            Self::TileX => i64::from(x.rts.tile_or_far()[0]),
            Self::TileY => i64::from(x.rts.tile_or_far()[1]),
            Self::IdleOffMap => i64::from(cx.goal_state.is_some_and(|id| {
                // A stale state still requires going idle. Only a live cast
                // of this technology continues off map.
                !world.goals().get(id).is_some_and(|g| {
                    g.kind == crate::unit_ids::EEUnitGoalKind::kGoalCastCalamity
                        && matches!(&g.state,crate::world::GoalKind::Calamity(c) if c.technology() == known::tech::TELEPORT)
                })
            })),
            Self::Disabled => i64::from(cx.is_disabled),
            Self::HasCloakTime => i64::from(cx.cloaked > 0),
            #[cfg(test)]
            Self::CloakTime => i64::from(cx.cloaked),
            Self::Cloakable => i64::from(cx.is_cloakable),
            Self::Cloaked => i64::from(cx.is_cloaked),
            #[cfg(test)]
            Self::GatheredValid => i64::from(
                cx.gathered_resource.and_then(|id| units.get(id)).is_some_and(|resource| resource.rts.is_valid),
            ),
            #[cfg(test)]
            Self::HasClass => i64::from(x.unit.unit_class.is_some()),
            #[cfg(test)]
            Self::Collidable => i64::from(cx.is_collidable != 0),
            Self::Deletable => i64::from(cx.is_deletable),
            #[cfg(test)]
            Self::HeldCount => cx.held_units.len() as i64,
            #[cfg(test)]
            Self::TargetCount => cx.citizen_build_queue.len() as i64,
            Self::UnitId => i64::from(x.rts.unit_id as i32),
            Self::TimesUpdated => complex().map_or(0, |u| i64::from(u.complex.times_updated)),
            Self::HasActiveGroup => i64::from(complex().is_some_and(|u| u.complex.active_group.is_some())),
            Self::Height => complex().map_or(0, |u| i64::from(u.complex.height.to_bits())),
            #[cfg(test)]
            Self::Valid => i64::from(x.rts.is_valid),
            Self::Planet => complex().map_or(0, |u| i64::from(u.complex.planet_id)),
            Self::Technology(index) => i64::from(cx.build_queue[index].technology.raw()),
            Self::PassengerIndex(saved) => passenger(units, x, saved).map_or(-1, |(index, _)| index as i64),
            #[cfg(test)]
            Self::HeldByUnit(index) => i64::from(
                cx.held_units[index]
                    .and_then(|id| units.get(id))
                    .is_some_and(|held| held.complex.holder == rec::unit_id_in(world, handle)),
            ),
            Self::ContactMissing(other) => i64::from(!other.is_some_and(|other| x.has_contact(other))),
            Self::FindHeld(other) => {
                let target = rec::unit_id_in(world, other);
                cx.held_units.iter().position(|&held| held == target).map_or(-1, |i| i as i64)
            }
            Self::FiresOverWalls => stats().map_or(0, |s| i64::from(s.can_fire_over_walls)),
            Self::MaxHitPoints => stats().map_or(0, |s| i64::from(s.max_hit_points)),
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
    MoveCoordinates(Option<(i64, i64)>),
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
    Research(Option<TechnologyId>),
    Foundation(bool),
    ProductionTime(i32),
    Animation(u32),
    PauseAnimation(bool),
    CargoRoom(i32),
    GarrisonCount(i32),
    GarrisonPopulation(i32),
    WaterState(i32),
    Disabled(bool),
    DisabledReason(Option<crate::ids::CalamityId>),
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
    QueueTechnology(usize, TechnologyId),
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
    carrier.complex.cargo.iter().enumerate().find_map(|(i, &link)| {
        let candidate = link.and_then(|id| units.get(id)).map_or(0, |u| i64::from(u.rts.unit_id));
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
                unit.complex.patrol_group = route;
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
                    world.units_mut().get_mut(id).expect("resolved unit").complex.reload_timer = timer;
                }
            }
            Self::MoveCoordinates(to) => {
                let Some(unit) = world.units_mut().get_mut(id) else {
                    return false;
                };
                crate::units::eu_body::set_moved_coordinates(unit, to);
                let class = unit.unit.unit_class;
                return to.is_some()
                    && class.and_then(|id| world.class(id)).is_some_and(|c| {
                        let k = &c.fields;
                        k.is_obstacle && !k.domains.has(Domains::AIR) && !k.is_projectile && k.max_velocity == 0.
                    });
            }
            Self::RestartSearch => {
                let interval = world
                    .units()
                    .get(id)
                    .and_then(|u| world.class(u.unit.unit_class?))
                    .map_or(0, |cls| cls.fields.target_search_interval);
                let Some(u) = world.units_mut().get_mut(id) else { return false };
                u.complex.target_search_timer = interval;
            }
            Self::ReleaseExiting(plane) => {
                let units = world.units_mut();
                let Some(airport) = units.get(id) else {
                    return false;
                };
                let exiting = airport.complex.exiting_unit_id;
                if !airport.rts.object_kind.is_complex() || exiting == -1 {
                    return false;
                }
                if passenger(units, airport, i64::from(exiting as u32)).and_then(|(_, handle)| handle) != plane {
                    return false;
                }
                units.get_mut(id).expect("live airport").complex.exiting_unit_id = -1;
                return true;
            }
            Self::UnloadCargo { cargo, index } => {
                let keep = retained(cargo);
                let weight = Query::Class(ClassField::Weight).get(world, cargo) as i32;
                if let Some(unit) = world.units_mut().get_mut(id) {
                    let cx = &mut unit.complex;
                    cx.cargo.remove(index);
                    cx.cargo_room = cx.cargo_room.wrapping_add(weight);
                }
                return keep;
            }
            Self::RestoreBehavior | Self::ResetLinks { .. } => {
                let Some(unit) = world.units().get(id) else {
                    return false;
                };
                let class = unit.unit.unit_class.and_then(|id| world.class(id)).and_then(|cls| cls.links.behavior);
                let available = |id: &crate::ids::BehaviorId| {
                    crate::world::unit_fields::behavior_id_from_index(world, id.index()).is_some()
                };
                let behavior = if let Self::ResetLinks { has_class } = self {
                    crate::units::cu_life::reset_behavior(has_class, class, available)
                } else {
                    let human = Query::IsHuman.get(world, handle) != 0;
                    crate::units::cu_life::inherited_behavior(unit.complex.behavior, human, class, available)
                };
                let Some(unit) = world.units_mut().get_mut(id) else {
                    return false;
                };
                unit.complex.behavior = behavior;
                if matches!(self, Self::ResetLinks { .. }) {
                    crate::units::cu_life::reset_links(&mut unit.complex);
                }
            }
            Self::InitializeClass(handle) => {
                let class = if handle.is_none() {
                    world.units().get(id).and_then(|u| u.unit.unit_class).and_then(|id| world.class(id))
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
                if let Some(pid) = world.units().get(id).and_then(|x| x.rts.player) {
                    if let Some(player) = world.player_mut(pid) {
                        player.fields.num_heroes_in_production = value;
                    }
                }
            }
            Self::Link(field, target) => {
                let link = rec::unit_id_in(world, target);
                let Some(x) = world.units_mut().get_mut(id) else { return false };
                let cx = &mut x.complex;
                match field {
                    Link::Owner => cx.owner = link,
                    Link::GatheredResource => cx.gathered_resource = link,
                    Link::PreviousPart => cx.previous_part = link,
                    Link::NextPart => cx.next_part = link,
                    Link::BlockingUnit => cx.blocking_unit = link,
                    Link::LastResource => cx.last_resource = link,
                    Link::Holder => cx.holder = link,
                    Link::Mine => cx.mine = link,
                    Link::HomeBase => cx.home_base = link,
                    Link::LandAtHomeBase => {
                        cx.home_base = link;
                        cx.flight_time = 0;
                    }
                    Link::LastAttacker => cx.last_attacker = link,
                    Link::Container => cx.container = link,
                    Link::HoldByGrowth => {
                        // A held unit can refer back to the holder. Detach the
                        // list to allow shared access to every growth value.
                        let mut held = std::mem::take(&mut cx.held_units);
                        held.push(link);
                        let growth = |item: Option<crate::ids::UnitId>| {
                            item.and_then(|i| world.units().get(i)).map_or(0.0, |u| u.complex.growth)
                        };
                        crate::units::msvc_sort::sort_by(&mut held, |x, y| growth(*x) < growth(*y));
                        world.units_mut().get_mut(id).expect("holder remains live during sort").complex.held_units =
                            held;
                    }
                    Link::AppendCargo => cx.cargo.push(link),
                    Link::CargoAt(index) => cx.cargo[index] = link,
                    Link::AppendTarget => cx.citizen_build_queue.push(link),
                    Link::PrependTarget => cx.citizen_build_queue.insert(0, link),
                }
            }
            Self::PreviousNext(set) => {
                let units = world.units_mut();
                if let Some(prev) = units.get(id).and_then(|x| x.complex.previous_part).and_then(|id| units.get_mut(id))
                {
                    prev.complex.next_part = set.then_some(id);
                }
            }
            Self::Stop => {
                let stats = world.units().get(id).and_then(|x| x.unit.stats);
                let bc = world.upgrade(stats).map_or(0.0, |s| s.fields.bc);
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
            Self::Sound(value) => cx.sound = value,
            Self::TimeWarp => cx.color = ee_base::math::types::GeColor { red: 0.2, green: 0.2, blue: 1.0 },
            Self::ClearHeal => cx.heal_effect.value = u32::MAX,
            Self::ClearConversion => cx.conversion_effect.value = u32::MAX,
            Self::ClearFire => cx.fire_effect.value = 0,
            #[cfg(test)]
            Self::Invalidate => record.rts.is_valid = false,
            Self::ClearGoal => cx.goal_state = None,
            Self::ClearActiveGoal => cx.active_goal = None,
            Self::ClearAnimationTime => cx.animation_time = 0,
            Self::ClearShiftQueued => cx.has_shift_queued_build = false,
            Self::ClearCloakedTime => cx.cloaked = 0,
            Self::ClearCloakable => cx.is_cloakable = false,
            Self::ClearCloaked => cx.is_cloaked = false,
            Self::ReplaceAffecting(kept) => cx.affecting_area_effects = kept,
            Self::ResetEffectCount => cx.num_area_effects = 0,
            Self::CountEffect => cx.num_area_effects = cx.num_area_effects.wrapping_add(1),
            Self::ClearGarrison => crate::units::u12a_small::clear_garrison(cx),
            Self::ClearCollision => crate::units::u12a_small::clear_collision_state(cx),
            #[cfg(test)]
            Self::ClearHeld => cx.held_units.clear(),
            Self::ClearBuildTargets => cx.citizen_build_queue.clear(),
            Self::ClearIgnored => cx.ignored_targets.clear(),
            Self::ClearQueue => cx.build_queue.clear(),
            Self::PopQueue => {
                cx.build_queue.pop().expect("nonempty production queue");
            }
            Self::Research(value) => cx.current_research = value,
            Self::Foundation(value) => cx.is_foundation = value,
            Self::ProductionTime(value) => cx.production_time = value,
            Self::Animation(value) => cx.animation = value,
            Self::PauseAnimation(value) => cx.is_animation_paused = value,
            Self::CargoRoom(value) => cx.cargo_room = value,
            Self::GarrisonCount(value) => cx.garrison_count = value,
            Self::GarrisonPopulation(value) => cx.garrison_population = value,
            Self::WaterState(value) => cx.water_state = value,
            Self::Disabled(value) => cx.is_disabled = value,
            Self::DisabledReason(value) => cx.disabled_reason = value,
            Self::CamouflageTimer(value) => cx.camouflage_timer = value,
            Self::U32C(value) => cx.u32c = value,
            Self::Growth(value) => cx.growth = value,
            Self::CollisionRadius(value) => cx.collision_radius = value,
            Self::Tinted(value) => cx.is_tinted = value,
            Self::Built(value) => cx.is_built = value,
            Self::Paid => cx.is_paid_for = true,
            Self::RemoveHeld(value) => {
                cx.held_units.remove(value);
            }
            Self::RemoveTarget(value) => {
                cx.citizen_build_queue.remove(value);
            }
            Self::RemoveProduction(value) => {
                cx.build_queue.remove(value);
            }
            Self::PrependProduction(value) => cx.build_queue.insert(0, value),
            Self::AppendProduction(value) => cx.build_queue.push(value),
            Self::QueueTechnology(index, tech) => cx.build_queue[index].technology = tech,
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
mod tests {
    use super::*;
    use crate::world::{Unit, UnitClassUpgrade};

    #[test]
    fn cargo_checks_the_passenger_then_classifies_the_carrier() {
        let mut reads = Vec::new();
        let kind = DeathSwap(Some(Some(UnitHandle::fixture(71)))).recorded(None, |key, unit, arg| {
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
        let (_, peer) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        Change::Field(Field::AddContact(peer)).apply(&mut world, Some(source));
        let remove = || Change::Field(Field::RemoveContact(peer));
        assert!(!remove().apply(&mut world, None));
        assert!(remove().apply(&mut world, Some(source)));
        assert!(!remove().apply(&mut world, Some(source)));
    }

    #[test]
    fn a_contact_that_names_no_unit_changes_nothing() {
        let mut world = World::new();
        let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let (peer_id, peer) = world.units_mut().insert(Box::new(Unit::new(true)), true);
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
        passenger.rts.unit_id = u32::MAX - 1;
        let (pid, plane) = world.units_mut().insert(passenger, true);
        let mut other = Box::new(Unit::new(true));
        other.rts.unit_id = u32::MAX - 1;
        let (other_id, other) = world.units_mut().insert(other, true);
        let mut airport = Box::new(Unit::new(true));
        airport.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        airport.complex.cargo = vec![None, Some(pid), Some(other_id)];
        airport.complex.exiting_unit_id = -2;
        let (id, carrier) = world.units_mut().insert(airport, true);
        assert_eq!(Query::PassengerIndex(0).get(&world, carrier), 0);
        assert_eq!(Query::PassengerIndex(-2).get(&world, carrier), -1);
        let saved = i64::from(u32::MAX - 1);
        assert_eq!(Query::PassengerIndex(saved).get(&world, carrier), 1);
        assert_eq!(LinkedUnit::Passenger(saved).get(&world, carrier), Some(plane));
        assert!(!Change::ReleaseExiting(Some(other)).apply(&mut world, Some(carrier)));
        assert_eq!(world.units().get(id).unwrap().complex.exiting_unit_id, -2);
        assert!(Change::ReleaseExiting(Some(plane)).apply(&mut world, Some(carrier)));
        assert_eq!(world.units().get(id).unwrap().complex.exiting_unit_id, -1);
    }

    #[test]
    fn unload_credits_live_weight_and_checks_holders_before_release() {
        let mut w = World::new();
        let class = crate::ids::ClassId::new(1);
        let mut item = crate::world::UnitClass::new();
        item.fields.weight = 2;
        w.unit_classes_mut().insert(class, item);
        let mut cargo = Box::new(Unit::new(true));
        cargo.unit.unit_class = Some(class);
        let (pid, peer) = w.units_mut().insert(cargo, true);
        let mut transport = Box::new(Unit::new(true));
        transport.complex.cargo_room = 1;
        transport.complex.cargo = vec![Some(pid), None, Some(pid)];
        let (id, holder) = w.units_mut().insert(transport, true);
        let unload = |index| Change::UnloadCargo { cargo: Some(peer), index };
        w.units_mut().set_holders(pid, 2);
        assert!(unload(2).apply(&mut w, Some(holder)));
        let cx = &w.units().get(id).unwrap().complex;
        assert_eq!(cx.cargo, [Some(pid), None]);
        assert_eq!(cx.cargo_room, 3);
        w.units_mut().set_holders(pid, 1);
        w.units_mut().get_mut(id).unwrap().complex.cargo_room = i32::MAX;
        assert!(!unload(0).apply(&mut w, Some(holder)));
        let cx = &w.units().get(id).unwrap().complex;
        assert_eq!(cx.cargo, [None]);
        assert_eq!(cx.cargo_room, i32::MIN + 1);
    }

    #[test]
    fn hidden_check_sees_new_coordinates_without_replacing_the_old_tile() {
        let mut w = World::new();
        let class = crate::ids::ClassId::new(1);
        let mut item = crate::world::UnitClass::new();
        item.fields.is_obstacle = true;
        item.fields.is_projectile = false;
        item.fields.domains = Domains::NONE;
        item.fields.max_velocity = 0.;
        w.unit_classes_mut().insert(class, item);
        let mut u = Box::new(Unit::new(true));
        u.unit.unit_class = Some(class);
        let old = crate::ids::TilePos::new(4, 5);
        u.rts.tile = Some(old);
        let (id, handle) = w.units_mut().insert(u, true);
        assert!(Change::MoveCoordinates(Some((9, 8))).apply(&mut w, Some(handle)));
        let u = w.units().get(id).unwrap();
        assert_eq!((u.rts.tile_xy, u.rts.tile), (Some([9, 8]), Some(old)));
        assert!(!Change::MoveCoordinates(None).apply(&mut w, Some(handle)));
    }

    #[test]
    fn selection_follows_the_complex_member_and_the_live_group_generation() {
        let mut w = World::new();
        let pid = crate::ids::PlayerId::new(1).unwrap();
        let mut p = Box::new(Player::new());
        let (cid, member) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let group = w.groups_mut().alloc(Default::default());
        w.groups_mut().get_mut(group).unwrap().units.push(member);
        p.objects.selected_group = Some(group);
        w.set_player(pid, p);
        let mut source = Box::new(Unit::new(true));
        source.rts.player = Some(pid);
        source.unit.complex_unit = Some(cid);
        let (_, handle) = w.units_mut().insert(source, true);
        assert_eq!(Query::Selected.get(&w, handle), 1);
        w.groups_mut().remove(group);
        let replacement = w.groups_mut().alloc(Default::default());
        w.groups_mut().get_mut(replacement).unwrap().units.push(member);
        assert_eq!(Query::Selected.get(&w, handle), 0);
    }

    #[test]
    fn holding_sorts_by_live_growth_including_self_and_missing_links() {
        let mut w = World::new();
        let (id, holder) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let (pid, peer) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        w.units_mut().get_mut(id).unwrap().complex.growth = 3.;
        w.units_mut().get_mut(pid).unwrap().complex.growth = 2.;
        for target in [Some(holder), None, Some(peer)] {
            Change::Link(Link::HoldByGrowth, target).apply(&mut w, Some(holder));
        }
        assert_eq!(w.units().get(id).unwrap().complex.held_units, [None, Some(pid), Some(id)]);
    }

    #[test]
    fn initializing_a_unit_uses_the_selected_class_and_falls_back_to_its_own_class() {
        let mut world = World::new();
        let id = crate::ids::ClassId::new(1);
        let mut own = crate::world::UnitClass::new();
        own.fields.scale = 1.5;
        own.fields.is_deletable = true;
        world.unit_classes_mut().insert(id, own);
        let mut other = crate::world::UnitClass::new();
        other.fields.scale = 2.0;
        other.fields.transport_capacity = 6;
        other.fields.inner_collision_sphere = 2.25;
        other.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        other.fields.is_deletable = false;
        let selected = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), other);
        let mut unit = Box::new(Unit::new(true));
        unit.unit.unit_class = Some(id);
        let (uid, source) = world.units_mut().insert(unit, true);
        Change::InitializeClass(Some(selected)).apply(&mut world, Some(source));
        let unit = world.units().get(uid).unwrap();
        assert_eq!(unit.physical_model.scale, 2.0);
        assert!(unit.complex.is_citizen);
        assert!(!unit.complex.is_deletable);
        assert_eq!((unit.complex.cargo_room, unit.complex.collision_radius), (6, 2.25));
        Change::InitializeClass(None).apply(&mut world, Some(source));
        let unit = world.units().get(uid).unwrap();
        assert_eq!(unit.physical_model.scale, 1.5);
        assert!(unit.complex.is_deletable);
    }

    #[test]
    fn class_queries_resolve_explicit_handles_without_requiring_a_source_unit() {
        let mut world = World::new();
        let id = crate::ids::ClassId::new(2);
        let mut class = crate::world::UnitClass::new();
        class.fields.unit_type = ClassId::new(u16::MAX);
        class.fields.weight = -7;
        let handle = world.unit_classes_mut().insert(id, class);
        assert_eq!(Query::LookupClass(2).get(&world, None::<UnitHandle>) as u64, handle.raw_u64());
        assert_eq!(Query::LookupClass(-1).get(&world, None::<UnitHandle>), 0);
        assert_eq!(Query::SelectedClass(Some(handle), ClassField::Weight).get(&world, None::<UnitHandle>), -7);
        assert_eq!(Query::SelectedClass(None, ClassField::Weight).get(&world, None::<UnitHandle>), 0);
        let mut unit = Box::new(Unit::new(true));
        unit.unit.unit_class = Some(id);
        let (_, source) = world.units_mut().insert(unit, true);
        assert_eq!(Query::SelectedClass(None, ClassField::Weight).get(&world, source), -7);
        assert_eq!(Query::Class(ClassField::UnitType).get(&world, source), 0xffff);
    }

    #[test]
    fn area_effect_replacement_installs_the_retained_handles() {
        let mut unit = Unit::new(true);
        let mut list = crate::tech::area_effect::EeAreaEffectList::default();
        list.items.push(crate::ids::AreaEffectHandle::fixture(1));
        Field::ReplaceAffecting(list.clone()).apply(&mut unit);
        assert_eq!(unit.complex.affecting_area_effects.items, list.items);
    }

    #[test]
    fn stance_uses_the_correct_side_and_skips_unplaced_players() {
        let mut world = World::new();
        let mut add = |slot: u8| {
            let id = crate::ids::PlayerId::new(slot).unwrap();
            let mut p = Box::new(Player::new());
            p.rts.player_id = u32::from(slot);
            p.saved.enemies[2] = 7;
            world.set_player(id, p);
            let mut record = Box::new(Unit::new(true));
            record.rts.player = Some(id);
            let (_, unit) = world.units_mut().insert(record, true);
            (unit, world.player_key(id), id)
        };
        let (a, pa, _) = add(1);
        let (b, pb, second) = add(2);
        assert_eq!(Query::Stance(Some(b)).get(&world, a), 7);
        assert_eq!(Query::StanceToward(pb).get(&world, a), 7);
        assert!(!crate::units::uai_cond::OwnerState::read(&world, world.units().get_by_handle(a)).flags.human);
        assert_eq!(Query::EnemyState(pa).get(&world, b), 7);
        assert_eq!(Query::Hostile(Some(b)).get(&world, a), 1);
        assert_eq!(Query::Hostile(Some(a)).get(&world, b), 0);
        assert_eq!(Query::Hostile(Some(b)).get(&world, b), 0);
        assert_eq!(Query::Friend(pb).get(&world, b), 1);
        assert_eq!(Query::Friend(pb).get(&world, a), 0);
        world.take_player(second);
        assert_eq!(Query::Stance(Some(b)).get(&world, a), 0);
        assert_eq!(Query::Friend(pb).get(&world, a), 1);
        assert_eq!(Query::Friend(pa).get(&world, None::<UnitHandle>), 1);
    }

    #[test]
    fn linked_model_reads_preserve_bits_and_missing_targets() {
        let mut world = World::new();
        let mut linked = Box::new(Unit::new(true));
        linked.physical_model.scale = -0.0;
        linked.physical_model.location.m[2][3] = -22.5;
        let (id, _) = world.units_mut().insert(linked, true);
        let mut record = Box::new(Unit::new(false));
        record.unit.complex_unit = Some(id);
        let (_, unit) = world.units_mut().insert(record, false);
        assert_eq!(FloatField::ComplexScale.resolve(&world, Some(unit)).to_bits(), (-0.0f32).to_bits());
        assert_eq!(Query::ComplexLocation(2).get(&world, unit), i64::from((-22.5f32).to_bits()));
        world.units_mut().remove(id);
        assert_eq!(FloatField::ComplexScale.resolve(&world, Some(unit)), 0.0);
        assert_eq!(Query::ComplexLocation(2).get(&world, unit), 0);
        assert_eq!(Query::BuildQueueIndex(Some(unit)).get(&world, None::<UnitHandle>), -1);
        assert_eq!(SlotPlayer(u16::MAX).resolve(&world, None), None);
    }

    #[test]
    fn protection_reads_the_linked_complex_unit() {
        let mut world = World::new();
        let mut linked = Box::new(Unit::new(true));
        linked.complex.is_disabled = true;
        linked.complex.disabled_reason = Some(known::calamity::LOGIC_BOMB);
        let (id, _) = world.units_mut().insert(linked, true);
        let mut record = Box::new(Unit::new(false));
        record.unit.complex_unit = Some(id);
        let (_, unit) = world.units_mut().insert(record, false);
        assert_eq!(Query::ComplexDisabled.get(&world, unit), 1);
        assert_eq!(Query::ComplexProtected.get(&world, unit), 1);
        world.units_mut().get_mut(id).unwrap().complex.disabled_reason = None;
        assert_eq!(Query::ComplexProtected.get(&world, unit), 0);
    }

    #[test]
    fn stop_reads_the_velocity_floor_from_the_supplied_world() {
        let mut world = World::new();
        let mut upgrade = UnitClassUpgrade::new(None);
        upgrade.fields.bc = 3.5;
        upgrade.fields.range = 9.25;
        upgrade.fields.line_of_sight = 13.;
        upgrade.fields.inverse_max_velocity = 0.25;
        upgrade.fields.conversion_resistance = 1.;
        let stats = world.register_upgrade(upgrade);
        let mut record = Box::new(Unit::new(true));
        record.unit.stats = Some(stats);
        record.complex.velocity = 8.0;
        let (id, unit) = world.units_mut().insert(record, true);
        assert_eq!(FloatField::Range.resolve(&world, Some(unit)), 9.25);
        assert_eq!(FloatField::LineOfSight.resolve(&world, Some(unit)), 13.);
        assert_eq!(FloatField::InverseMaxVelocity.resolve(&world, Some(unit)), 0.25);
        assert_eq!(FloatField::ConversionResistance.resolve(&world, Some(unit)), 1.);
        Change::Stop.apply(&mut world, Some(unit));
        let cx = &world.units().get(id).unwrap().complex;
        assert_eq!((cx.velocity, cx.f21c), (0.0, 3.5));
        world.remove_upgrade(stats);
        Change::Stop.apply(&mut world, Some(unit));
        assert_eq!(world.units().get(id).unwrap().complex.f21c, 0.0);
        assert_eq!(FloatField::Range.resolve(&world, Some(unit)), 0.0);
        assert_eq!(FloatField::LineOfSight.resolve(&world, Some(unit)), 0.);
        assert_eq!(FloatField::InverseMaxVelocity.resolve(&world, Some(unit)), 0.);
        assert_eq!(FloatField::ConversionResistance.resolve(&world, Some(unit)), 0.);
    }

    #[test]
    fn linked_parts_handle_self_links_and_retired_slots() {
        let mut world = World::new();
        let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let (other_id, other) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        assert_eq!(Query::SamePlayer(Some(other)).get(&world, unit), 1);
        Change::Link(Link::PreviousPart, Some(unit)).apply(&mut world, Some(unit));
        Change::PreviousNext(true).apply(&mut world, Some(unit));
        assert_eq!(LinkedUnit::PreviousNext.get(&world, unit), Some(unit));
        Change::Link(Link::PreviousPart, Some(other)).apply(&mut world, Some(unit));
        Change::PreviousNext(true).apply(&mut world, Some(unit));
        assert_eq!(LinkedUnit::NextPart.get(&world, other), Some(unit));
        world.units_mut().remove(other_id);
        assert_eq!(LinkedUnit::PreviousPart.get(&world, unit), None);
        assert_eq!(LinkedUnit::PreviousNext.get(&world, unit), None);
    }

    #[test]
    fn queues_keep_signed_technology_and_normalize_flags() {
        let mut world = World::new();
        let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        Change::Field(Field::AppendProduction(production_entry(TechnologyId::new(22), 0)))
            .apply(&mut world, Some(unit));
        Change::Field(Field::PrependProduction(production_entry(TechnologyId::new(-77), -1)))
            .apply(&mut world, Some(unit));
        assert_eq!(Query::Technology(0).get(&world, unit), -77);
        assert_eq!(Query::FrontFlag.get(&world, unit), 1);
        assert_eq!(Query::BackTech.get(&world, unit), 22);
        Change::Field(Field::QueueTechnology(1, TechnologyId::new(33))).apply(&mut world, Some(unit));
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
        assert_eq!(step.world.units().get(id).unwrap().complex.cargo_room, 7);
        let unit = step.world.units_mut().remove(id).unwrap().unit;
        let (replacement, same_handle) = step.world.units_mut().insert(unit, true);
        assert_eq!(same_handle, handle);
        assert_ne!(replacement, id);
        step.change(Change::Field(Field::CargoRoom(11)));
        assert_eq!(step.world.units().get(replacement).unwrap().complex.cargo_room, 7);
    }

    #[test]
    fn retained_generation_begins_model_teardown_only_on_the_final_release() {
        use crate::units::step::UnitStep;
        let mut world = World::new();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.complex.num_orbitals = 1;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().add_holder(key).unwrap();
        assert!(FinalRelease::from_step(UnitStep::retained(&mut world, key)).is_none());
        assert_eq!(world.units().get(key).unwrap().complex.num_orbitals, 1);
        let last = FinalRelease::from_step(UnitStep::retained(&mut world, key)).unwrap();
        assert_eq!(last.unit, Some(handle));
        assert!(matches!(last.release, Release::Complex(model) if model.key==key));
        assert_eq!(world.units().get(key).unwrap().complex.num_orbitals, 0);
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
            step.release(|u, item| (u.holders(id), item.key())),
            Some(Release::Retained((Some(1), Some(handle))))
        );
        assert_eq!(
            UnitStep::new(&mut world, handle, false).release(|_, _| panic!("final")),
            Some(Release::<()>::Simple)
        );
        world.units_mut().remove(id);
        assert_eq!(UnitStep::new(&mut world, handle, false).release::<()>(|_, _| panic!("stale")), None);
    }
}
