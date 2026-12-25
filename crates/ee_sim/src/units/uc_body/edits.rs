//! What a tick changes in a unit.

use super::*;

/// Inline unit changes. Each edit targets a single unit and finishes before
/// the next host call, which may change the unit, its class or its stats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnitEdit {
    Transform([[f32; 4]; 4]),
    CopyTransform(Option<UnitHandle>),
    Position(f32, f32, Option<f32>),
    KeepMapPosition,
    AdvanceOrbitals,
    AdvanceWheels,
    ModelFrame(u32),
    ModelScale(f32),
    Color(ee_base::math::types::GeColor),
    Collidable(bool),
    Hideable(bool),
    Command(Option<crate::ids::ActionHandle>),
    FireEffect(u32),
    AddGeneratedEffect(crate::ids::AreaEffectHandle),
    ClearReleasedEffects(crate::tech::area_effect::UnitEffectList),
    ProductionTime(i32),
    RottingTime(i32),
    RegenerationTimer(i32),
    PhysicsAction(u32),
    DisableCommands,
    Commandable(bool),
    Refuel(Option<UnitClassHandle>),
    AnimationPaused(bool),
    AnimationTime(u32),
    NextFrame(i32),
    AnimationFrame {
        next: i32,
        fraction: f32,
    },
    ResetTrailFrom(Option<UnitClassHandle>),
    #[cfg(test)]
    TrailTimer(i32),
    RememberHitPoints,
    RememberMaxHitPoints,
    OwnLauncher,
    Launcher(Option<UnitClassHandle>),
    Height(f32),
    /// Aircraft assign height unconditionally, including the sign of zero.
    FlightHeight(f32),
    ExitingUnit(i32),
    Facing(u32),
    Tinted(bool),
    Power(i32),
    SpendFaith(i32),
    HealDelayFrom(Option<UnitClassHandle>),
    LoadoutFrom(Option<UnitClassHandle>),
    RestoreBehavior,
    GatherBehavior,
    ResourceFrom(Option<UnitClassHandle>),
    LandResources(Option<UnitClassHandle>),
    TurnFarmPiece(f32),
    PowerFromClass,
    LaunchTimers,
    Velocity(f32),
    FullSpeed,
    FlightTime(i32),
    WorkTimer(i32),
    ClearResourceAmount,
    ConversionEffect(u32),
    ClearConversionStart,
    Cloaked(u32),
    LaunchYaw(f32),
    GrowTime(u32),
    Contact(ee_base::math::types::Ge3DPoint),
    StartContact,
    ProjectileStart([f32; 3]),
    RaiseToCruise(Option<UnitClassHandle>),
    Opacity(f32),
    Orientation(ee_base::math::types::GeOrientation),
    DeathSpin {
        roll: Option<f32>,
        velocity: ee_base::math::types::GeOrientation,
    },
    Camouflaged(bool),
    SpecialAttack(bool),
    Formation {
        slot: Option<u32>,
        rank: i32,
    },
    EmptyLoad(ResourceType),
    WakeTimer(i32),
    TurretAngle(usize, f32),
}

/// Only a successfully placed cheat unit recharges its linked complex part.
pub(in crate::units) fn ready_placed_unit(world: &mut crate::World, unit: Option<UnitHandle>) -> Option<()> {
    let parent = world.units().get_by_handle(unit)?;
    parent.rts.tile_node?;
    let part = parent.unit.complex_unit?;
    let linked = world.units_mut().get_mut(part)?;
    linked.complex.reload_timer = 0;
    let stats = linked.unit.stats;
    let current = linked.complex.power;
    let power = world.upgrade(stats).map_or(0, |s| s.fields.power);
    if current != power {
        world.units_mut().get_mut(part)?.complex.power = power;
    }
    Some(())
}

pub(in crate::units) fn trail_remaining(time: i32, step: i32) -> i32 {
    time.wrapping_sub(step).max(0)
}

/// The class may change during delivery. Queue the effect observed at
/// expiry and leave the reset delay for the next borrow.
pub(super) fn emit_trail_if_due(
    world: &mut crate::World,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
) -> bool {
    if let Some(id) = world.units().id_of_handle(unit) {
        let time = world.units().get(id).unwrap().complex.trail_effect_timer;
        if time > 0 {
            let step = world.simulation_clock().map_or(0, |p| p.tick_time_ms);
            world.units_mut().get_mut(id).unwrap().complex.trail_effect_timer = trail_remaining(time, step);
            return false;
        }
    }
    let Some(class) = world.unit_classes().by_handle(class) else { return false };
    world.emit_effect(EffectRequest {
        graphic_effect: class.links.trail_effect,
        place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
    });
    true
}

impl UnitEdit {
    pub(crate) fn apply_in(self, world: &mut crate::World, unit: impl Into<UnitRef>) -> Option<()> {
        let unit = unit.into();
        let id = unit.id_in(world.units())?;
        let tick_seconds = match self {
            Self::AdvanceWheels | Self::AdvanceOrbitals => world.simulation_clock().map_or(0., |p| p.tick_seconds),
            _ => 0.,
        };
        let u = world.units_mut().get_mut(id)?;
        let c = &mut u.complex;
        match self {
            Self::AdvanceWheels => {
                if c.num_wheels == 0 {
                    return Some(());
                }
                let stats = u.unit.stats?;
                let mut input = crate::units::cu_wheel::EeUnitsWheelIn {
                    scale: u.physical_model.scale,
                    mode: c.current_physics_action,
                    speed: c.velocity,
                    yaw: c.angular_velocity.yaw,
                    tick_seconds,
                    ..Default::default()
                };
                let fields = &world.upgrade(stats)?.fields;
                input.inverse_max_velocity = fields.inverse_max_velocity;
                input.inverse_max_angular_velocity = fields.inverse_max_angular_velocity;
                input.max_velocity = fields.max_velocity;
                let c = &mut world.units_mut().get_mut(id)?.complex;
                for wheel in c.wheels.iter_mut().take(c.num_wheels as usize) {
                    input.angle = wheel.angle;
                    input.radius = wheel.radius;
                    wheel.angle = crate::units::cu_wheel::wheel_angle(&input);
                }
            }
            Self::AdvanceOrbitals => {
                for orb in c.orbitals.iter_mut().take(c.num_orbitals as usize) {
                    orb.angle = ee_base::math::um::advance_orbital(orb.angle, orb.speed, tick_seconds);
                }
            }
            Self::TurnFarmPiece(yaw) => {
                // The corner animation can replace the wall's complex part.
                let part = u.unit.complex_unit?;
                let part = world.units().get(part)?;
                let mut t = part.physical_model.location;
                t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, 0.0, 0.0);
                let handle = part.key();
                return Self::Transform(t.m).apply_in(world, handle);
            }
            Self::LandResources(class) => {
                // The creating class supplies resources. A started action
                // may have changed the current class that supplies power.
                Self::ResourceFrom(class).apply_in(world, unit);
                let class = world.units().get(id).and_then(|u| world.class(u.unit.unit_class?));
                if class.is_some_and(|c| c.fields.has_role(ee_data::unit_roles::Role::StartsFullPower)) {
                    return Self::PowerFromClass.apply_in(world, unit);
                }
            }
            Self::ResourceFrom(class) => {
                let fields = &world.unit_classes().by_handle(class)?.fields;
                let (kind, amount) = (fields.resource_type, fields.resource_amount);
                let dest = &mut world.units_mut().get_mut(id)?.unit;
                dest.resource_type = kind;
                if kind != ResourceType::NONE {
                    dest.resource_amount = amount;
                }
            }
            Self::PowerFromClass => {
                let class = u.unit.unit_class?;
                let power = world.class(class)?.fields.power;
                world.units_mut().get_mut(id)?.complex.power = power;
            }
            Self::LaunchTimers => {
                let class = c.launcher_class?;
                let delay = world.class(class)?.fields.missile_delay_time;
                let fields = &mut world.units_mut().get_mut(id)?.complex;
                fields.flight_time = delay;
                fields.cloaked = 300_000;
            }
            Self::Velocity(_) | Self::FullSpeed => {
                let stats = u.unit.stats?;
                let fields = &world.upgrade(stats)?.fields;
                let speed = if let Self::Velocity(v) = self { v } else { fields.max_velocity };
                let bc = fields.bc;
                crate::units::cu_inline::set_velocity(&mut world.units_mut().get_mut(id)?.complex, bc, speed);
            }
            Self::FlightTime(t) => c.flight_time = t,
            Self::WorkTimer(t) => c.work_timer = t,
            Self::ClearResourceAmount => u.unit.resource_amount = 0,
            Self::ConversionEffect(v) => c.conversion_effect.value = v,
            Self::ClearConversionStart => c.conversion_start_time = 0,
            Self::Cloaked(v) => c.cloaked = v,
            Self::LaunchYaw(yaw) => c.launch_yaw = yaw,
            Self::GrowTime(v) => c.grow_time = v,
            Self::Contact(p) => c.initial_contact_location = p,
            Self::ProjectileStart([x, y, z]) => {
                let start = &mut c.projectile_start;
                if start.x != x || start.y != y || start.z != z {
                    *start = ee_base::math::types::Ge3DPoint { x, y, z };
                }
            }
            Self::StartContact => {
                let m = &u.physical_model.location.m;
                let p = ee_base::math::types::Ge3DPoint::new(m[0][3], m[1][3], m[2][3]);
                if c.initial_contact_location != p {
                    c.initial_contact_location = p;
                }
                if c.initial_contact_heading != 0.0 {
                    c.initial_contact_heading = 0.0;
                }
            }
            Self::RaiseToCruise(class) => {
                let cruise = world.unit_classes().by_handle(class)?.fields.cruise_altitude;
                let height = &mut world.units_mut().get_mut(id)?.complex.height;
                if *height < cruise {
                    *height = cruise;
                }
            }
            Self::Opacity(v) => c.opacity = v,
            Self::Orientation(v) => c.orientation = v,
            Self::DeathSpin { roll, velocity } => {
                if let Some(v) = roll.filter(|&v| c.f220 != v) {
                    c.f220 = v;
                }
                c.angular_velocity = velocity;
            }
            Self::Camouflaged(v) => c.camouflage_timer = (c.camouflage_timer & 0x7fff_ffff) | (u32::from(v) << 31),
            Self::SpecialAttack(v) => c.is_special_attack = v,
            Self::Formation { slot, rank } => {
                if let Some(slot) = slot {
                    c.formation_slot = slot;
                }
                c.formation_rank = rank;
            }
            Self::EmptyLoad(resource) => {
                u.unit.resource_amount = 0;
                u.unit.resource_type = resource;
            }
            Self::WakeTimer(v) if c.wake_timer != v => c.wake_timer = v,
            Self::WakeTimer(_) => {}
            Self::TurretAngle(i, v) => c.turret_angles[i] = v,
            Self::Launcher(class) => {
                let launcher = world.unit_classes().id_of_handle(class);
                world.units_mut().get_mut(id)?.complex.launcher_class = launcher;
            }
            Self::RememberMaxHitPoints => {
                let stats = world.units().get(id)?.unit.stats?;
                let hp = world.upgrade(stats)?.fields.max_hit_points;
                world.units_mut().get_mut(id)?.complex.last_hit_points = hp;
            }
            Self::HealDelayFrom(class) => {
                let delay = world.unit_classes_mut().by_handle_mut(class)?.fields.heal_delay;
                world.units_mut().get_mut(id)?.complex.heal_search_timer = delay;
            }
            Self::LoadoutFrom(class) => {
                let base = world.unit_classes_mut().by_handle_mut(class)?;
                let (ammo, behavior) = (base.fields.ammunition, base.links.behavior);
                let u = &mut world.units_mut().get_mut(id)?.complex;
                u.ammunition = ammo as u32;
                u.behavior = behavior;
            }
            Self::GatherBehavior => {
                let behavior = crate::world::unit_fields::behavior_id_from_index(world, 5);
                world.units_mut().get_mut(id)?.complex.behavior = behavior;
            }
            Self::RestoreBehavior => {
                let class = world.units().get(id)?.unit.unit_class?;
                let behavior = world.class(class)?.links.behavior;
                world.units_mut().get_mut(id)?.complex.behavior = behavior;
            }
            Self::CopyTransform(src) => {
                let matrix = world.units().get_by_handle(src).map_or([[0.; 4]; 4], |s| s.physical_model.location.m);
                world.units_mut().get_mut(id)?.physical_model.location.m = matrix;
            }
            Self::Transform(matrix) => u.physical_model.location.m = matrix,
            Self::Position(x, y, z) => {
                let m = &mut u.physical_model.location.m;
                m[0][3] = x;
                m[1][3] = y;
                if let Some(z) = z {
                    m[2][3] = z;
                }
            }
            Self::KeepMapPosition => {
                let m = &u.physical_model.location.m;
                c.last_map_position = ee_base::math::types::Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] };
            }
            Self::ModelFrame(frame) => u.physical_model.frame = frame,
            Self::ModelScale(scale) => u.physical_model.scale = scale,
            Self::Color(color) if c.color != color => c.color = color,
            Self::Color(_) => {}
            Self::Collidable(v) => c.is_collidable = i32::from(v),
            Self::Hideable(v) => c.can_be_hidden = v,
            Self::Command(action) => c.command = action,
            Self::AddGeneratedEffect(effect) => c.area_effects.items.push(effect),
            Self::ClearReleasedEffects(kind) => kind.get_mut(c).clear(),
            Self::FireEffect(handle) => c.fire_effect.value = handle,
            Self::ProductionTime(time) => c.production_time = time,
            Self::RottingTime(time) => c.rotting_away_time = time,
            Self::RegenerationTimer(time) => c.regeneration_timer = time,
            Self::PhysicsAction(action) => c.current_physics_action = action,
            Self::Commandable(allowed) => c.is_commandable = allowed,
            Self::Refuel(class) => {
                let stats = u.unit.stats;
                let flight = stats.and_then(|s| world.upgrade(s)).map(|s| s.fields.flight_time);
                let ammo = world
                    .unit_classes()
                    .by_handle(class)
                    .filter(|c| !c.fields.is_paratrooper_bomber)
                    .map(|c| c.fields.ammunition as u32);
                let aircraft = &mut world.units_mut().get_mut(id)?.complex;
                if let Some(time) = flight {
                    aircraft.flight_time = time;
                }
                if let Some(amount) = ammo {
                    aircraft.ammunition = amount;
                }
            }
            Self::DisableCommands => c.is_commandable = false,
            Self::AnimationPaused(paused) => c.is_animation_paused = paused,
            Self::AnimationTime(time) => c.animation_time = time,
            Self::NextFrame(frame) => c.next_frame = frame,
            Self::AnimationFrame { next, fraction } => {
                if c.animation_fraction != fraction {
                    c.animation_fraction = fraction;
                }
                c.next_frame = next;
            }
            Self::ResetTrailFrom(class) => {
                let effect = world.unit_classes().by_handle(class)?.links.trail_effect;
                let duration = world.shared.graphic_effects.active_fields(effect).unwrap_or_default().time1;
                world.units_mut().get_mut(id)?.complex.trail_effect_timer = duration as i32;
            }
            #[cfg(test)]
            Self::TrailTimer(time) => c.trail_effect_timer = time,
            Self::RememberHitPoints => c.last_hit_points = u.unit.hit_points,
            Self::OwnLauncher => c.launcher_class = u.unit.unit_class,
            // Preserve the sign of zero when the previous and new heights compare equal.
            Self::Height(height) if c.height != height => c.height = height,
            Self::Height(_) => {}
            Self::FlightHeight(height) => c.height = height,
            Self::ExitingUnit(id) => c.exiting_unit_id = id,
            Self::Facing(facing) => c.facing = facing,
            Self::Tinted(tinted) => c.is_tinted = tinted,
            Self::SpendFaith(cost) => c.power = c.power.wrapping_sub(cost),
            Self::Power(power) => c.power = power,
        }
        Some(())
    }
}

/// The model being edited. Editor commands identify their parent by its
/// live RTS ID. Resolve the parent and its complex part in the same arena.
pub enum EditTarget {
    Direct(Option<UnitHandle>),
    EditorUnit(u32),
}

impl EditTarget {
    pub fn set_transform_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        matrix: [[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<()> {
        self.edit(&mut crate::units::eu_more::Game::for_owner(owner), UnitEdit::Transform(matrix), sim_world)
    }
    #[cfg(test)]
    pub fn set_transform(self, matrix: [[f32; 4]; 4], sim_world: &mut crate::World) -> Option<()> {
        self.edit(&mut crate::units::eu_more::Game, UnitEdit::Transform(matrix), sim_world)
    }

    pub(super) fn resolve(self, world: &crate::World) -> Option<Option<UnitHandle>> {
        let parent = match self {
            Self::Direct(unit) => return Some(unit),
            Self::EditorUnit(id) => crate::units::ffi::resolve_unit_in(world, id)?,
        };
        world.units().key_of(parent.unit.complex_unit?).map(Some)
    }

    /// Resolve editor links against the same arena as the model write.
    pub(in crate::units) fn edit(
        self,
        records: &mut impl crate::units::eu_more::UnitRecords,
        edit: UnitEdit,
        sim_world: &mut crate::World,
    ) -> Option<()> {
        if matches!(self, Self::Direct(None)) {
            return None;
        }
        records.records(|world| edit.apply_in(world, self.resolve(world)?), sim_world)
    }
}
