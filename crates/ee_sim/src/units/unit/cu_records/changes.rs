//! What may be changed in a unit's record.

use super::*;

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
pub(in crate::units) fn passenger(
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
    pub(in crate::units) fn apply(self, world: &mut World, handle: Option<UnitHandle>) -> bool {
        let id = rec::unit_id_in(world, handle);
        self.apply_to(world, handle, id)
    }

    pub(super) fn apply_to(
        self,
        world: &mut World,
        handle: Option<UnitHandle>,
        id: Option<crate::ids::UnitId>,
    ) -> bool {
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
    pub(super) fn apply(self, record: &mut crate::world::Unit) -> bool {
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
