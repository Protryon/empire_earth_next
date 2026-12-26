//! Portable subset of a complex unit. The production complex save
//! also walks orders and linked objects and defers repairs to FinishLoad.
//! Keep only independent idle state here, in the simulation's native units.
use super::{ambient::Ambient, flight::Flight, orders::Orders, worker::Worker};
use crate::ids::{ActionHandle, BehaviorId, SavedUnitId};
use crate::ids::{CalamityId, TechnologyId};
use crate::world::unit_fields::EeUnitsComplexUnitFields;
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};

#[path = "scalars.rs"]
mod scalars;
use scalars::Scalars;

// Aircraft store growth with their flight state. The initialization flag
// implies one for workers. Other idle records begin with positive zero.
// Newly created actors start with growth one and white color. Empty
// records use zero for both. A flight owns its own growth and color.
fn scalar_base(initial_angle: Option<f32>, flight: Option<&Flight>) -> Option<u32> {
    flight.is_none().then_some(if initial_angle.is_some() { 1f32.to_bits() } else { 0 })
}

// Both a zero-initialized record and the explicitly cleared research slot
// occur in running sessions. Preserve the distinction without admitting a job.

/// The spell deadline, the two camouflage timers and the visual flags
/// advance independently. Restoring a generated aura must not restart them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Concealment {
    cloak: u32,
    camouflage: u32,
    end: u32,
    can_hide: bool,
    cloakable: bool,
    cloaked: bool,
}

impl Concealment {
    fn write(self, file: &mut MemoryBuffer) -> Result<()> {
        file.write_u32(self.cloak)?;
        file.write_u32(self.camouflage)?;
        file.write_u32(self.end)?;
        file.write_u8(u8::from(self.can_hide) | u8::from(self.cloakable) << 1 | u8::from(self.cloaked) << 2)
    }

    fn read(file: &mut MemoryBuffer) -> Result<Self> {
        let cloak = file.read_u32()?;
        let camouflage = file.read_u32()?;
        let end = file.read_u32()?;
        let flags = file.read_u8()?;
        let saved = Self {
            cloak,
            camouflage,
            end,
            can_hide: flags & 1 != 0,
            cloakable: flags & 2 != 0,
            cloaked: flags & 4 != 0,
        };
        if flags > 7 || saved == Self::default() {
            return Err(Error::Failed);
        }
        Ok(saved)
    }
}

/// A unit can override its class behavior. Keep the table slot and all
/// seven gameplay flags so a different world may supply its own handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Behavior {
    id: BehaviorId,
    flags: u8,
}

impl Behavior {
    fn capture(world: &crate::World, id: BehaviorId) -> std::result::Result<Self, &'static str> {
        use crate::world::unit_fields::{behavior_fields, behavior_id_from_index};
        let fields =
            behavior_fields(world, behavior_id_from_index(world, id.index())).ok_or("missing unit behavior")?;
        let flags = u8::from(fields.can_move_freely)
            | u8::from(fields.melee_can_move_freely) << 1
            | u8::from(fields.ranged_can_move_freely) << 2
            | u8::from(fields.can_pursue_past_initial_contact_los) << 3
            | u8::from(fields.can_target_enemies) << 4
            | u8::from(fields.returns_to_initial_contact_location) << 5
            | u8::from(fields.can_flee) << 6;
        Ok(Self { id, flags })
    }
}

/// Gate animation and disable state can outlast the action that set them.
/// Keep the signed zero of the opening fraction for bitwise comparisons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Status {
    opening: u32,
    direction: u32,
    disabled: bool,
    reason: Option<CalamityId>,
    special_attack: bool,
    tinted: bool,
    experience: u16,
    // Counts include both the active casts and any unrelated bonuses.
    // Restored orders retain their applied flags and must not grant them again.
    morale: [i32; 2],
    calamity: u32,
    concealment: Concealment,
    scalars: Scalars,
    behavior: Option<Behavior>,
    // Native target repair can create a dead complex unit outside every
    // player list. It survives only while an attack or victim retains it.
    pub(super) ghost: bool,
}

impl Status {
    // The portable status record stores a 16-bit calamity ID in a word.
    // Reserve the top bit for the unit's independent special attack flag.
    // Older records always had a clear upper half. Reject other high bits.
    const SPECIAL_ATTACK: u32 = 1 << 31;

    pub(super) fn has_prior_attackers(&self) -> bool {
        self.scalars.prior_attackers != 0
    }

    pub(super) fn set_prior_attackers(&mut self, count: u32) {
        self.scalars.prior_attackers = count;
    }

    pub(super) fn write(self, file: &mut MemoryBuffer) -> Result<()> {
        file.write_u32(self.opening)?;
        file.write_u32(self.direction)?;
        let special = if self.special_attack { Self::SPECIAL_ATTACK } else { 0 };
        file.write_u32(u32::from(CalamityId::to_record(self.reason)) | special)?;
        file.write_u16(self.experience)?;
        let has_scalars = self.scalars != Scalars::default();
        let has_morale = self.morale != [0; 2];
        let has_concealment = self.concealment != Concealment::default();
        file.write_u8(
            u8::from(self.disabled)
                | u8::from(self.tinted) << 1
                | u8::from(has_morale) << 2
                | u8::from(self.calamity != 0) << 3
                | u8::from(has_concealment) << 4
                | u8::from(self.ghost) << 5
                | u8::from(self.behavior.is_some()) << 6
                | u8::from(has_scalars) << 7,
        )?;
        if has_morale {
            file.write_i32(self.morale[0])?;
            file.write_i32(self.morale[1])?;
        }
        if self.calamity != 0 {
            file.write_u32(self.calamity)?;
        }
        if has_concealment {
            self.concealment.write(file)?;
        }
        if let Some(behavior) = self.behavior {
            file.write_u8(behavior.id.raw())?;
            file.write_u8(behavior.flags)?;
        }
        if has_scalars {
            self.scalars.write(file)?;
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, idle: &Idle) -> Result<Self> {
        let opening = file.read_u32()?;
        let direction = file.read_u32()?;
        let word = file.read_u32()?;
        let reason = match word & !Self::SPECIAL_ATTACK {
            0 => None,
            row => Some(CalamityId::new(u16::try_from(row).map_err(|_| Error::Failed)?)),
        };
        let experience = file.read_u16()?;
        let flags = file.read_u8()?;
        if !f32::from_bits(opening).is_finite() {
            return Err(Error::Failed);
        }
        let morale = if flags & 4 != 0 {
            let counts = [file.read_i32()?, file.read_i32()?];
            if counts == [0; 2] {
                return Err(Error::Failed);
            }
            counts
        } else {
            [0; 2]
        };
        let calamity = if flags & 8 != 0 {
            let mask = file.read_u32()?;
            if mask == 0 {
                return Err(Error::Failed);
            }
            mask
        } else {
            0
        };
        Ok(Self {
            opening,
            direction,
            reason,
            special_attack: word & Self::SPECIAL_ATTACK != 0,
            experience,
            disabled: flags & 1 != 0,
            tinted: flags & 2 != 0,
            morale,
            calamity,
            ghost: flags & 32 != 0,
            concealment: if flags & 16 != 0 { Concealment::read(file)? } else { Concealment::default() },
            behavior: if flags & 64 != 0 {
                let id = BehaviorId::new(file.read_u8()?);
                let flags = file.read_u8()?;
                if flags > 127 {
                    return Err(Error::Failed);
                }
                Some(Behavior { id, flags })
            } else {
                None
            },
            scalars: if flags & 128 != 0 {
                Scalars::read(file, scalar_base(idle.initial_angle, idle.flight.as_ref()))?
            } else {
                Scalars::default()
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Idle {
    pub(super) status: Status,
    pub(super) orders: Orders,
    pub(super) flight: Option<Flight>,
    pub(super) worker: Option<Box<Worker>>,
    pub(super) ambient: Option<Ambient>,
    pub(super) last_attacker: Option<SavedUnitId>,
    // Creation initializes growth, color and the empty exit slot together.
    // Store the sampled angle without consuming another physics draw.
    initial_angle: Option<f32>,
    last_hp: i32,
    power: i32,
    regeneration: i32,
    power_regen: i32,
    reload: i32,
    search: i32,
    heal_search: f32,
    wake: i32,
    work: i32,
    next_trigger: u32,
    updates: u32,
    pub(super) built: bool,
    commandable: bool,
    pub(super) detached: bool,
    deletable: bool,
    paid: bool,
    research_cleared: bool,
    pub(super) roll_bits: u32,
    // Independent of active area links. One surviving icon consumes
    // one positive pending count when it steps on the owning unit.
    pending_icons: u32,
    pub(super) jobs: Option<Box<super::production::Production>>,
    // Script detachment can target a producer or a unit without a
    // movement model. Workers already store their own AI state.
    ai_state: i32,
    paused: bool,
    production: i32,
    foundation: bool,
    shift: bool,
}

impl Idle {
    // Row::remains checks the terminal command and lifetime first.
    pub(super) fn retired_building(&self) -> bool {
        self.built && self.paid && self.deletable && !self.foundation && self.jobs.is_none()
    }

    pub(super) fn retired_paid_unit(&self) -> bool {
        self.detached && self.deletable && self.built && self.paid
    }

    pub(super) fn retired_from_combat(&self) -> bool {
        !self.commandable && self.detached && self.deletable
    }

    pub(super) fn check_behavior(&self, world: &crate::World) -> std::result::Result<(), &'static str> {
        if let Some(saved) = self.status.behavior {
            if Behavior::capture(world, saved.id)? != saved {
                return Err("unit behavior mismatch");
            }
        }
        Ok(())
    }

    pub(super) fn capture(
        world: &crate::World,
        unit: &crate::world::Unit,
        last_attacker: Option<SavedUnitId>,
        complete_turn: bool,
    ) -> std::result::Result<Self, &'static str> {
        let cx = &unit.complex;
        let worker = Worker::capture(world, unit)?;
        let flight = Flight::capture(world, unit)?;
        if !cx.open_fraction.is_finite() {
            return Err("invalid gate fraction");
        }
        let initial_angle = (worker.is_some() && cx.exiting_unit_id == -1 && cx.f220.is_finite() && flight.is_none())
            .then_some(cx.f220);
        let idle = Self {
            status: Status {
                ghost: false,
                scalars: Scalars::capture(cx, scalar_base(initial_angle, flight.as_ref()))?,
                behavior: cx.behavior.map(|id| Behavior::capture(world, id)).transpose()?,
                opening: cx.open_fraction.to_bits(),
                direction: cx.gate_direction,
                disabled: cx.is_disabled,
                reason: cx.disabled_reason,
                special_attack: cx.is_special_attack,
                tinted: cx.is_tinted,
                experience: cx.experience,
                morale: [cx.positive_morale, cx.negative_morale],
                calamity: cx.calamity_flags,
                concealment: Concealment {
                    cloak: cx.cloaked,
                    camouflage: cx.camouflage_timer,
                    end: cx.u32c,
                    can_hide: cx.can_be_hidden,
                    cloakable: cx.is_cloakable,
                    cloaked: cx.is_cloaked,
                },
            },
            orders: Orders::capture(unit)?,
            ambient: if worker.is_none() { Ambient::capture(world, unit)? } else { None },

            paused: worker.is_none() && cx.is_animation_paused,
            ai_state: if worker.is_none() { cx.ai_state } else { 0 },
            initial_angle,
            flight,
            worker,
            last_attacker,
            last_hp: cx.last_hit_points,
            power: cx.power,
            regeneration: cx.regeneration_timer,
            power_regen: cx.power_regen_timer,
            reload: cx.reload_timer,
            search: cx.target_search_timer,
            heal_search: cx.heal_search_timer,
            wake: cx.wake_timer,
            work: cx.work_timer,
            next_trigger: cx.next_trigger_time,
            updates: cx.times_updated,
            built: cx.is_built,
            commandable: cx.is_commandable,
            detached: cx.is_detached_from_ai,
            deletable: cx.is_deletable,
            paid: cx.is_paid_for,
            research_cleared: cx.current_research.is_none(),
            roll_bits: cx.roll.to_bits(),
            pending_icons: cx.num_area_effects,
            jobs: super::production::Production::capture(world, unit)?,
            production: cx.production_time,
            foundation: cx.is_foundation,
            shift: cx.has_shift_queued_build,
        };
        // Reconstruct before accepting. New fields, outstanding paths, goals,
        // and untracked links all have to be in their pristine state.
        // Validate the two aliases against their owned queues once all owners are known.
        let mut restored = idle.fields(cx.command);
        // Each counted attacker must match a retained target in the complete goal archive.
        restored.last_attacker = cx.last_attacker;
        // The collision section rebinds the obstacle by saved unit ID.
        restored.blocking_unit = cx.blocking_unit;
        restored.num_attackers = cx.num_attackers;
        // Counted construction goals restore this field once per participating worker.
        restored.num_builders = cx.num_builders;
        // Cargo validates both directions and all player-list holds separately.
        restored.cargo.clone_from(&cx.cargo);
        restored.container = cx.container;
        restored.cargo_room = cx.cargo_room;
        restored.garrison_count = cx.garrison_count;
        restored.garrison_population = cx.garrison_population;
        // Resource links and their capacity claims use saved IDs on the unit row.
        restored.gathered_resource = cx.gathered_resource;
        restored.last_resource = cx.last_resource;
        restored.goal_state = cx.goal_state;
        restored.active_goal = cx.active_goal;
        restored.active_group = cx.active_group;
        // The route catalog validates each point and rebinds its route after installation.
        restored.patrol_group = cx.patrol_group;
        // The herd archive checks membership in both directions and binds
        // fresh handles after unit installation. Never serialize the alias.
        restored.herd = cx.herd;
        // Launches binds the owner after allocating every projectile and launcher.
        if cx.launcher_class.is_some() {
            restored.launcher_class = cx.launcher_class;
            restored.owner = cx.owner;
            restored.projectile_start = cx.projectile_start;
            restored.flight_time = cx.flight_time;
        }
        // Each occupied construction slot is validated and retained by Citizens.
        restored.citizen_build_queue.clone_from(&cx.citizen_build_queue);
        // Growth links and their separate references are checked by Held.
        restored.holder = cx.holder;
        restored.held_units.clone_from(&cx.held_units);
        // Parts checks reciprocal IDs and the independent holder on each side.
        restored.previous_part = cx.previous_part;
        restored.next_part = cx.next_part;
        // Moving parts check the complete arrays against their shared model
        // separately. Only the angles are mutable during a match.
        restored.num_orbitals = cx.num_orbitals;
        restored.orbitals.clone_from(&cx.orbitals);
        restored.num_wheels = cx.num_wheels;
        restored.wheels.clone_from(&cx.wheels);
        // The matching AreaCheckpoint validates every list alias and restores
        // the new handles only after unit installation. No address is encoded.
        if complete_turn {
            // The projectile section verifies the emitter against the
            // current heal goal and rebinds its logical handle.
            // This alias belongs to the running mixer's voice table. Compare
            // the rest of the unit exactly, but start with no attached sound
            // after loading. A voice ID from the previous world is meaningless.
            restored.sound = cx.sound;
            restored.heal_effect = cx.heal_effect;
            restored.area_effects.clone_from(&cx.area_effects);
            restored.affecting_area_effects.clone_from(&cx.affecting_area_effects);
        }
        if !idle.heal_search.is_finite() || !cx.roll.is_finite() || &restored != cx {
            return Err("unsupported complex unit state");
        }
        Ok(idle)
    }

    pub(super) fn fields(&self, command: Option<ActionHandle>) -> EeUnitsComplexUnitFields {
        let mut fields = EeUnitsComplexUnitFields {
            open_fraction: f32::from_bits(self.status.opening),
            gate_direction: self.status.direction,
            is_disabled: self.status.disabled,
            disabled_reason: self.status.reason,
            is_special_attack: self.status.special_attack,
            is_tinted: self.status.tinted,
            experience: self.status.experience,
            positive_morale: self.status.morale[0],
            negative_morale: self.status.morale[1],
            calamity_flags: self.status.calamity,
            cloaked: self.status.concealment.cloak,
            camouflage_timer: self.status.concealment.camouflage,
            u32c: self.status.concealment.end,
            can_be_hidden: self.status.concealment.can_hide,
            is_cloakable: self.status.concealment.cloakable,
            is_cloaked: self.status.concealment.cloaked,
            behavior: self.status.behavior.map(|behavior| behavior.id),
            command,
            ai_state: self.ai_state,
            is_animation_paused: self.paused,
            roll: f32::from_bits(self.roll_bits),
            num_area_effects: self.pending_icons,
            production_time: self.production,
            is_foundation: self.foundation,
            has_shift_queued_build: self.shift,
            rotting_away_time: self.ambient.as_ref().map_or(0, |cmd| cmd.remaining),
            is_path_done: self.orders.path_done,
            has_arrived: self.orders.arrived,
            last_hit_points: self.last_hp,
            power: self.power,
            regeneration_timer: self.regeneration,
            power_regen_timer: self.power_regen,
            reload_timer: self.reload,
            target_search_timer: self.search,
            heal_search_timer: self.heal_search,
            wake_timer: self.wake,
            work_timer: self.work,
            next_trigger_time: self.next_trigger,
            times_updated: self.updates,
            is_built: self.built,
            is_commandable: self.commandable,
            is_detached_from_ai: self.detached,
            is_deletable: self.deletable,
            is_paid_for: self.paid,
            current_research: if self.research_cleared { None } else { Some(TechnologyId::new(0)) },
            ..Default::default()
        };
        if let Some(angle) = self.initial_angle {
            fields.f220 = angle;
            fields.growth = 1.;
            fields.exiting_unit_id = -1;
            fields.color = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
        }
        if let Some(jobs) = &self.jobs {
            jobs.apply(&mut fields);
        }
        if let Some(worker) = &self.worker {
            worker.apply(&mut fields);
        }
        if let Some(flight) = &self.flight {
            flight.apply(&mut fields);
        }
        self.status.scalars.apply(&mut fields);
        fields
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> Result<()> {
        file.write_i32(self.last_hp)?;
        file.write_i32(self.power)?;
        file.write_i32(self.regeneration)?;
        file.write_i32(self.power_regen)?;
        file.write_i32(self.reload)?;
        file.write_i32(self.search)?;
        file.write_f32(self.heal_search)?;
        file.write_i32(self.wake)?;
        file.write_i32(self.work)?;
        file.write_u32(self.next_trigger)?;
        file.write_u32(self.updates)?;
        let has_orders = self.orders != Orders::default();
        file.write_u8(
            u8::from(self.built)
                | u8::from(self.commandable) << 1
                | u8::from(self.deletable) << 2
                | u8::from(self.paid) << 3
                | u8::from(has_orders) << 4
                | u8::from(self.ambient.is_some()) << 5
                | u8::from(self.worker.is_some()) << 6
                | u8::from(self.research_cleared) << 7,
        )?;
        if has_orders {
            self.orders.write(file)?;
        }
        if let Some(cmd) = &self.ambient {
            cmd.write(file)?;
        }
        if let Some(worker) = &self.worker {
            worker.write(file)?;
        }
        if let Some(flight) = &self.flight {
            flight.write(file)?;
        }
        if self.roll_bits != 0 {
            file.write_u32(self.roll_bits)?;
        }
        if self.has_extension() {
            file.write_i32(self.production)?;
            file.write_u8(
                u8::from(self.foundation)
                    | u8::from(self.shift) << 1
                    | u8::from(self.jobs.is_some()) << 2
                    | u8::from(self.ai_state != 0) << 3
                    | u8::from(self.paused) << 4
                    | u8::from(self.last_attacker.is_some()) << 5
                    | u8::from(self.initial_angle.is_some()) << 6
                    | u8::from(self.pending_icons != 0) << 7,
            )?;
            if let Some(jobs) = &self.jobs {
                jobs.write(file)?;
            }
            if self.ai_state != 0 {
                file.write_i32(self.ai_state)?;
            }
            if let Some(id) = self.last_attacker {
                file.write_u32(id.raw())?;
            }
            if let Some(angle) = self.initial_angle {
                // The initialization flag still restores growth, color and
                // exit state. A ship already stores this phase with movement.
                if self.worker.as_deref().and_then(Worker::bob_phase).is_none() {
                    file.write_f32(angle)?;
                }
            }
            if self.pending_icons != 0 {
                file.write_u32(self.pending_icons)?;
            }
        }
        Ok(())
    }

    pub(super) fn has_extension(&self) -> bool {
        self.production != 0
            || self.foundation
            || self.shift
            || self.jobs.is_some()
            || self.ai_state != 0
            || self.paused
            || self.last_attacker.is_some()
            || self.initial_angle.is_some()
            || self.pending_icons != 0
    }
    pub(super) fn read(file: &mut MemoryBuffer, kind: u8) -> Result<Self> {
        let has_roll = kind & super::WITH_ROLL != 0;
        let has_extension = kind & super::WITH_EXTENSION != 0;
        let detached = kind & super::DETACHED_FROM_AI != 0;
        let last_hp = file.read_i32()?;
        let power = file.read_i32()?;
        let regeneration = file.read_i32()?;
        let power_regen = file.read_i32()?;
        let reload = file.read_i32()?;
        let search = file.read_i32()?;
        let heal_search = file.read_f32()?;
        let wake = file.read_i32()?;
        let work = file.read_i32()?;
        let next_trigger = file.read_u32()?;
        let updates = file.read_u32()?;
        let flags = file.read_u8()?;
        if flags & 0x60 == 0x60 || !heal_search.is_finite() {
            return Err(Error::Failed);
        }
        let mut state = Self {
            status: Status::default(),
            initial_angle: None,
            pending_icons: 0,
            last_attacker: None,
            jobs: None,
            ai_state: 0,
            paused: false,
            production: 0,
            foundation: false,
            shift: false,
            orders: if flags & 16 != 0 { Orders::read(file)? } else { Orders::default() },
            ambient: if flags & 32 != 0 { Some(Ambient::read(file)?) } else { None },
            worker: if flags & 64 != 0 { Some(Box::new(Worker::read(file)?)) } else { None },
            flight: if kind & super::WITH_FLIGHT != 0 { Some(Flight::read(file)?) } else { None },
            last_hp,
            power,
            regeneration,
            power_regen,
            reload,
            search,
            heal_search,
            wake,
            work,
            next_trigger,
            updates,
            built: flags & 1 != 0,
            commandable: flags & 2 != 0,
            detached,
            deletable: flags & 4 != 0,
            paid: flags & 8 != 0,
            research_cleared: flags & 128 != 0,
            roll_bits: if has_roll {
                let bits = file.read_u32()?;
                if bits == 0 || !f32::from_bits(bits).is_finite() {
                    return Err(Error::Failed);
                }
                bits
            } else {
                0
            },
        };
        if has_extension {
            state.production = file.read_i32()?;
            let bits = file.read_u8()?;
            state.foundation = bits & 1 != 0;
            state.shift = bits & 2 != 0;
            if bits & 4 != 0 {
                state.jobs = Some(Box::new(super::production::Production::read(file, state.research_cleared)?));
            }
            if bits & 8 != 0 {
                state.ai_state = file.read_i32()?;
                if state.worker.is_some() || state.ai_state == 0 {
                    return Err(Error::Failed);
                }
            }
            state.paused = bits & 16 != 0;
            if bits & 32 != 0 {
                state.last_attacker = Some(SavedUnitId::new(file.read_u32()?));
            }
            if bits & 64 != 0 {
                let angle = match state.worker.as_deref().and_then(Worker::bob_phase) {
                    Some(phase) => phase,
                    None => file.read_f32()?,
                };
                if !angle.is_finite() || state.worker.is_none() || state.flight.is_some() {
                    return Err(Error::Failed);
                }
                state.initial_angle = Some(angle);
            }
            if bits & 128 != 0 {
                state.pending_icons = file.read_u32()?;
                if state.pending_icons == 0 {
                    return Err(Error::Failed);
                }
            }
            if (state.paused && state.worker.is_some()) || !state.has_extension() {
                return Err(Error::Failed);
            }
        }
        Ok(state)
    }
}
