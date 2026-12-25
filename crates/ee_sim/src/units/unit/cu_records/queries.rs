//! What may be asked of a unit's record.

use super::*;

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
    LookupClass(Option<ClassId>),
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
    pub(in crate::units) fn get(self, world: &World, unit: impl Into<rec::UnitRef>) -> Option<UnitHandle> {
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

/// Resolve the linked attacker and its current goal from the same generation.
#[derive(Clone, Copy)]
pub(in crate::units) struct LastAttack;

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
        let goal = super::super::goal_obj::GoalLink::read(world, attacker.complex.goal_state);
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
pub(in crate::units) struct ShootsOverWalls;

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

#[derive(Clone, Copy)]
pub(in crate::units) struct AffectingGraphic(pub crate::tech_consts::EEAreaEffectKind);

#[cfg(not(test))]
impl RecordQuery for AffectingGraphic {
    type Value = Option<Option<crate::world::graphic_effects::GraphicEffectId>>;
    fn resolve(self, world: &World, unit: Option<UnitHandle>) -> Self::Value {
        super::super::cu_world::graphic_in(world, rec::unit_in(world, unit)?, self)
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
pub(in crate::units) struct DeathSwap(pub Option<Option<UnitHandle>>);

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
pub(in crate::units) struct SlotPlayer(pub u16);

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
    pub(in crate::units) fn get(self, world: &World, unit: impl Into<rec::UnitRef>) -> i64 {
        self.read(world, unit.into())
    }

    pub(super) fn read(self, world: &World, unit: rec::UnitRef) -> i64 {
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
                return index.and_then(|id| world.class(id)).map_or(0, |cls| cls.as_handle().raw_u64() as i64);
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
            Self::PlayerId => owner().map_or(0, |p| i64::from(p.raw_id())),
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
