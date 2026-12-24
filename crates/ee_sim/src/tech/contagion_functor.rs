//! The contagion functors (`EEFireFunctor.cpp`, `EELeprosyFunctor.cpp`, `EEPlagueFunctor.cpp`,
//! `EEAreaEffectFunctor.cpp`, `EEAEExtraDamageFunctor.cpp`, `EEAEMindControlFunctor.cpp`; 0xac7b9..0xacb75 and
//! 0xb6bd1..0xb70cc) as one record, [`EeContagionFunctorFields`], keyed by the functor's kind (the
//! [`FunctorKind`] the class's `Initialize` made, [`crate::tech::calamity_class::functor_kind`]).
//!
//! - [`EeContagionFunctorFields::new`]: the numbers each kind's constructor stored, from its class's record (what `Initialize` passed);
//! - [`EeContagionFunctorFields::params`]: the getters the helper's update reads (`GetSpreadTime`, `GetChance`, `GetRadius`, `SkipsSpread`,
//!   `InfectsAlliesOnly`), each kind's override or the base's default;
//! - [`EeContagionFunctorFields::discrete_time`]: `Update`'s discrete update time;
//!   [`EeContagionFunctorFields::apply_damage`]: `Apply`'s damage by kind (the arithmetic
//!   is [`super::contagion`]'s).
//!
//! The owning simulation applies unit flags, damage and orders, and issues
//! presentation requests after releasing the affected unit's records.

// the record keeps the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use crate::tech::calamity_class::{EeCalamityClassFields, FunctorKind};
use crate::tech::contagion::{area_damage, leprosy_damage, tick_damage, EeContagionParams};
use crate::world::graphic_effects::GraphicEffectId;

/// A functor's numbers (the six classes' members, each under its C++ name; the plague's `mDamageTime` and the area
/// effects' `mUpdateTime` are `spread_time`, the area effects' unit set `value` is `unit_set`, the extra damage's
/// flag `flag`). Its graphic links belong to [`ContagionFunctor`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeContagionFunctorFields {
    pub kind: FunctorKind,
    /// The spread radius (the fire's, the plague's).
    pub radius: f32,
    /// The spread chance (the fire's, the plague's).
    pub chance: f32,
    /// The fire's burn: hundredths of the unit's maximum hit points burnt at once.
    pub burn: i32,
    /// The damage per discrete update (the area effects': the factor of the unit's attack stat).
    pub damage: i32,
    /// The discrete update time (the fire's and the leprosy's spread time, the plague's damage time, the area
    /// effects' update time).
    pub spread_time: u32,
    /// The unit set it can infect.
    pub unit_set: u32,
    /// `TakeHit`'s mode: 2 when the class is blocked by immunity, else 3.
    pub mode: i32,
    /// The calamity's discrete updates of this helper update (`Update`).
    pub updates: u32,
    /// The extra damage's flag: the pulse cannon effect, else the battle cry.
    pub flag: bool,
}

/// What `Apply` does to a unit ([`EeContagionFunctorFields::apply_damage`]): whether it hits and the damage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeContagionFunctorHit {
    /// The unit takes a hit.
    pub hits: bool,
    /// Its damage.
    pub damage: i32,
}

impl EeContagionFunctorFields {
    /// The functor of `kind` for the class (`Initialize`'s `new`, its arguments from the class's record; `mode`: 2 when
    /// the class is blocked by immunity, else 3). The mind control and the extra damage pass no damage and no update
    /// time to their area effect base.
    pub fn new(class: &EeCalamityClassFields, kind: FunctorKind) -> Self {
        let mut f = EeContagionFunctorFields {
            kind,
            unit_set: class.unit_set,
            mode: if class.is_blocked_by_immunity { 2 } else { 3 },
            ..EeContagionFunctorFields::default()
        };
        match kind {
            FunctorKind::AreaEffect => {
                f.damage = class.damage_factor;
                f.spread_time = class.spread_time as u32;
            }
            FunctorKind::ExtraDamage => f.flag = class.functor_flag,
            FunctorKind::Fire => {
                f.burn = class.burn;
                f.radius = class.radius;
                f.chance = class.chance;
                f.damage = class.damage;
                f.spread_time = class.spread_time as u32;
            }
            FunctorKind::Leprosy => {
                f.damage = class.damage;
                f.spread_time = class.spread_time as u32;
            }
            FunctorKind::Plague => {
                f.radius = class.radius;
                f.chance = class.chance;
                f.damage = class.damage;
                f.spread_time = class.spread_time as u32;
            }
            FunctorKind::MindControl => {}
        }
        f
    }

    /// What the helper's update reads of the functor: the fire's spread time, chance and radius; the plague's 1000 ms,
    /// chance and radius; 0 for the others (the base's defaults). The leprosy and the area effects skip the spread; the
    /// plague infects enemies too.
    pub fn params(&self, blocked_by_immunity: bool) -> EeContagionParams {
        let spreads = matches!(self.kind, FunctorKind::Fire | FunctorKind::Plague);
        EeContagionParams {
            spread_time: match self.kind {
                FunctorKind::Fire => self.spread_time as u32,
                FunctorKind::Plague => 1000,
                _ => 0,
            },
            chance: if spreads { self.chance } else { 0.0 },
            radius: if spreads { self.radius } else { 0.0 },
            skips_spread: !spreads,
            allies_only: self.kind != FunctorKind::Plague,
            blocked_by_immunity,
        }
    }

    /// `Update`'s discrete update time for the calamity (`discrete_update_time = ...`): the stored time converted as its
    /// C++ member's type (the area effects' `long mUpdateTime`, the others' `unsigned long`).
    pub fn discrete_time(&self) -> f32 {
        match self.kind {
            FunctorKind::AreaEffect | FunctorKind::ExtraDamage | FunctorKind::MindControl => {
                self.spread_time as i32 as f32
            }
            _ => self.spread_time as f32,
        }
    }

    /// `Apply`'s hit on a unit with `hit_points` and attack stat `attack`, only after a discrete update: the fire's and
    /// the plague's tick (whatever it is), the leprosy's (never below 1 hit point left) and the area effect's (times the
    /// attack stat) when above 1; none for the mind control and the extra damage.
    pub fn apply_damage(&self, hit_points: i32, attack: f32) -> EeContagionFunctorHit {
        if self.updates == 0 {
            return EeContagionFunctorHit::default();
        }
        let (damage, updates) = (self.damage as i32, self.updates as u32);
        let damage = match self.kind {
            FunctorKind::Fire | FunctorKind::Plague => {
                return EeContagionFunctorHit { hits: true, damage: tick_damage(damage, updates) }
            }
            FunctorKind::Leprosy => leprosy_damage(damage, updates, hit_points),
            FunctorKind::AreaEffect => area_damage(damage, updates, attack),
            _ => 0,
        };
        EeContagionFunctorHit { hits: damage != 0, damage }
    }
}

/// The class owns these three graphic links. Copy the values before calling into
/// combat or presentation so a nested infection cannot retain a class borrow.
#[derive(Clone, Copy, Debug, Default)]
pub struct ContagionFunctor {
    pub fields: EeContagionFunctorFields,
    pub effects: [Option<GraphicEffectId>; 3],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Cast {
    pub caster: Option<UnitHandle>,
    pub player: u32,
    pub target: ee_base::math::types::Ge3DPoint,
}

impl ContagionFunctor {
    pub fn from_fields(class: &EeCalamityClassFields, fields: EeContagionFunctorFields) -> Self {
        let effects = match fields.kind {
            FunctorKind::Fire => [class.graphic_effect2, None, None],
            FunctorKind::MindControl => [class.graphic_effect3, None, None],
            FunctorKind::AreaEffect => [None, class.graphic_effect2, class.graphic_effect3],
            _ => [None; 3],
        };
        Self { fields, effects }
    }

    pub fn can_infect_in(&self, world: &crate::World, unit: UnitHandle) -> bool {
        crate::units::UnitMembership { unit: Some(unit), index: self.fields.unit_set as usize }.resolve(world)
    }

    pub fn update(&mut self, elapsed: f32, calamity: &mut super::calamity_record::EeCalamityFields) {
        let period = self.fields.discrete_time();
        calamity.discrete_update_time = period;
        let step = super::contagion::discrete_updates(calamity.time_elapsed_since_last_update + elapsed, period);
        calamity.time_elapsed_since_last_update = step.elapsed;
        self.fields.updates = step.updates;
    }
}

use crate::ids::{UnitHandle, UnitId};
use crate::units::step::UnitStep;
use crate::world::effects::{EffectHandle, EffectPlace, EffectRequest};
use crate::World;
use ee_data::known::calamity;

fn unit_effect(unit: UnitHandle, graphic: Option<GraphicEffectId>) -> EffectRequest<'static> {
    EffectRequest {
        graphic_effect: graphic,
        place: EffectPlace::Unit { unit: Some(unit), keeps_unit: false, tag_point: 0, goal_index: 0 },
    }
}

#[derive(Clone, Copy)]
struct Victim {
    key: UnitId,
    complex: Option<UnitId>,
}

impl Victim {
    #[cfg(test)]
    fn read(world: &World, unit: UnitHandle) -> Option<Self> {
        Self::resolve(world, world.units().id_of_handle(unit)?)
    }

    fn resolve(world: &World, key: UnitId) -> Option<Self> {
        Some(Self { key, complex: world.units().get(key)?.unit.complex_unit })
    }

    fn class(self, world: &World) -> Option<&crate::world::UnitClass> {
        world.class(world.units().get(self.key)?.unit.unit_class?)
    }
}

/// Follow-up actions run only after the infection's presentation request
/// has been delivered. Keep generational IDs across that boundary.
#[derive(Debug, PartialEq)]
enum AfterEffect {
    Done,
    Fire {
        damage: i32,
        reserved: Option<EffectHandle>,
    },
    TickDamage(i32),
    Plague,
    Morale,
    MindControl,
    #[cfg(not(test))]
    Enable(UnitHandle),
}

struct Tick {
    victim: Victim,
    after: AfterEffect,
}

/// Only queued outputs or gameplay commands can interrupt a unit visit.
pub(super) struct Pending {
    victim: Victim,
    pause: Pause,
}

enum Pause {
    Delivery(AfterEffect),
    Command(FollowUp),
}

impl Tick {
    fn advance(self, step: UnitStep<'_>, plague: bool) -> Option<Pending> {
        let Self { victim, after } = self;
        let after = match after {
            AfterEffect::Done if plague => AfterEffect::Plague,
            AfterEffect::Done => return None,
            after => after,
        };
        let pause = if step.world.has_outputs() {
            Pause::Delivery(after)
        } else {
            Pause::Command(victim.finish_in(step, after)?)
        };
        Some(Pending { victim, pause })
    }
}

impl ContagionFunctor {
    fn infect_in(self, world: &mut World, victim: Victim, unit: UnitHandle, cast: Cast) -> AfterEffect {
        use ee_base::math::um::floor;
        use AfterEffect::*;
        let kind = self.fields.kind;
        let show = |world: &mut World, graphic: Option<GraphicEffectId>| {
            if graphic.is_some() {
                world.emit_effect(unit_effect(unit, graphic));
            }
        };
        match kind {
            FunctorKind::Fire => {
                let max_hp = world
                    .units()
                    .get(victim.key)
                    .and_then(|u| world.upgrade(u.unit.stats?))
                    .map_or(0, |stats| stats.fields.max_hit_points);
                let ignite = victim.complex.and_then(|id| world.units_mut().get_mut(id)).and_then(|cx| {
                    cx.complex.is_deletable = false;
                    (cx.complex.fire_effect.value == 0).then(|| cx.key()).flatten()
                });
                let reserved = ignite.map(|cx| world.create_effect(unit_effect(cx, self.effects[0])).handle);
                Fire { damage: crate::tech::contagion::fire_burn(self.fields.burn, max_hp), reserved }
            }
            FunctorKind::Leprosy | FunctorKind::Plague => {
                if let Some(class) = victim.class(world) {
                    let links = &class.links;
                    let graphic = if kind == FunctorKind::Leprosy { links.leprosy_effect } else { links.plague_effect };
                    show(world, graphic);
                }
                if kind == FunctorKind::Plague {
                    Plague
                } else {
                    Done
                }
            }
            FunctorKind::AreaEffect if self.effects[1].is_some() => {
                let mut at = cast.target;
                at.z = world
                    .map()
                    .and_then(|map| {
                        let tile = map.tile(i64::from(floor(at.x)), i64::from(floor(at.y)))?;
                        Some(if tile.terrain_type().is_water() { 0. } else { map.terrain.mesh_z(at.x, at.y) })
                    })
                    .unwrap_or(0.);
                world.emit_effect(EffectRequest {
                    graphic_effect: self.effects[1],
                    place: EffectPlace::UnitToPoint { unit: Some(unit), at, goal_index: 0 },
                });
                Done
            }
            FunctorKind::ExtraDamage => {
                let Some(graphic) = self.morale_graphic(world, victim, unit, cast.caster) else { return Done };
                show(world, graphic);
                Morale
            }
            FunctorKind::MindControl => {
                show(world, self.effects[0]);
                MindControl
            }
            _ => Done,
        }
    }

    pub(super) fn apply_step(self, step: UnitStep<'_>) -> Option<Pending> {
        let victim = Victim::resolve(step.world, step.key?)?;
        let tick = self.tick_in(step.world, step.handle?, victim)?;
        tick.advance(step, self.fields.kind == FunctorKind::Plague)
    }

    fn tick_in(self, world: &mut World, unit: UnitHandle, victim: Victim) -> Option<Tick> {
        let kind = self.fields.kind;
        if kind == FunctorKind::Fire {
            if let Some(cx) = victim.complex.and_then(|id| world.units_mut().get_mut(id)) {
                cx.complex.is_deletable = false;
            }
            if victim.carried(world) {
                return None;
            }
        }
        let row = world.units().get(victim.key)?;
        let attack = if kind == FunctorKind::AreaEffect {
            row.unit.stats.and_then(|id| world.upgrade(id)).map_or(0., |stats| stats.fields.attack)
        } else {
            0.
        };
        let hit = self.fields.apply_damage(row.unit.hit_points, attack);
        if !hit.hits {
            return Some(Tick { victim, after: AfterEffect::Done });
        }
        if kind == FunctorKind::AreaEffect && self.effects[2].is_some() {
            world.emit_effect(unit_effect(unit, self.effects[2]));
        }
        Some(Tick { victim, after: AfterEffect::TickDamage(hit.damage) })
    }

    /// The outer: the victim is an enemy (or nobody cast it); the inner: the graphic its class shows, if any.
    fn morale_graphic(
        self,
        world: &World,
        victim: Victim,
        unit: UnitHandle,
        caster: Option<UnitHandle>,
    ) -> Option<Option<GraphicEffectId>> {
        if let Some(caster) = caster {
            let player = |unit: UnitHandle| {
                let slot = world.units().get_by_handle(unit)?.rts.player?;
                world.player_by_handle(world.player_key(slot))
            };
            let caster = player(caster)?;
            let target = player(unit)?;
            if std::ptr::eq(caster, target) || *caster.saved.enemies.get(target.rts.player_id as usize)? == 0 {
                return None;
            }
        }
        let links = &victim.class(world)?.links;
        Some(if self.fields.flag { links.pulse_cannon_effect } else { links.battle_cry_effect })
    }
}

/// Unit commands cross back into combat and can run another helper.
#[derive(Debug, PartialEq)]
enum FollowUp {
    Hit {
        unit: UnitHandle,
        damage: i32,
    },
    Halt {
        cx: UnitHandle,
        change: Option<(Option<UnitHandle>, i64)>,
    },
    #[cfg(not(test))]
    Free(UnitHandle),
}

impl Victim {
    fn carried(self, world: &World) -> bool {
        self.complex
            .and_then(|id| world.units().get(id))
            .is_some_and(|cx| crate::units::cu_inline::outermost_carrier(world.units(), cx).key() != cx.key())
    }

    /// Resolve the original generation after any effect delivery. Capture
    /// the damage before calling combat with the resolved unit.
    fn damage_in(step: UnitStep<'_>, damage: i32) -> Option<FollowUp> {
        step.key?;
        #[cfg(not(test))]
        step.world.contagion_event(crate::world::outputs::ContagionEvent::Damage { id: step.id, damage });
        Some(FollowUp::Hit { unit: step.handle?, damage })
    }

    /// The complex unit may outlive an attached part. Apply its independent
    /// changes even when the original damage recipient has gone away.
    fn finish_in(self, step: UnitStep<'_>, after: AfterEffect) -> Option<FollowUp> {
        let complex = self.complex.and_then(|id| step.world.units_mut().get_mut(id));
        match after {
            AfterEffect::Done => {}
            AfterEffect::Fire { damage, reserved } => {
                if let (Some(cx), Some(handle)) = (complex, reserved) {
                    cx.complex.fire_effect.value = handle.0;
                }
                if !self.carried(step.world) {
                    return Self::damage_in(step, damage);
                }
            }
            AfterEffect::TickDamage(damage) => return Self::damage_in(step, damage),
            AfterEffect::Plague => complex?.complex.is_deletable = false,
            AfterEffect::Morale => {
                let cx = &mut complex?.complex;
                cx.negative_morale = cx.negative_morale.wrapping_add(1);
            }
            AfterEffect::MindControl => {
                let cx = complex?.key()?;
                let change = UnitStep::for_tick(step.world, cx).disable(Some(calamity::MIND_CONTROL));
                return Some(FollowUp::Halt { cx, change });
            }
            #[cfg(not(test))]
            AfterEffect::Enable(cx) => UnitStep::for_tick(step.world, cx).enable(),
        }
        None
    }
}

#[cfg(not(test))]
pub use live::clear_orders;

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::units::{cu_body, cu_misc, cu_world, eu_hit, rec, uck_kinds};
    use crate::world::game_hooks::GameWorld;
    use crate::world::outputs::ContagionEvent;

    pub fn clear_orders(owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
        let mut game = cu_body::game::Game::for_owner(owner);
        cu_world::clear_build_targets(&mut game, Some(unit), sim_world);
        crate::units::cu_small::clear_actor_queues(
            &mut game,
            crate::units::goals::QueueActor::Listed { unit: Some(unit), complex_only: true },
            sim_world,
        );
        cu_misc::cancel_goals(owner, unit.into(), 0, true, sim_world);
    }

    enum Visit {
        Infect,
        Apply,
        Cure(u32),
    }

    enum Work {
        Begin(UnitHandle, Visit),
        Resume(Pending),
    }

    impl ContagionFunctor {
        fn visit_in(self, step: UnitStep<'_>, cast: Cast, visit: Visit) -> Option<Pending> {
            match visit {
                Visit::Apply => self.apply_step(step),
                Visit::Infect => {
                    let victim = Victim::resolve(step.world, step.key?)?;
                    let unit = step.handle?;
                    step.world.contagion_event(ContagionEvent::Infect { id: step.id });
                    let after = self.infect_in(step.world, victim, unit, cast);
                    Tick { victim, after }.advance(step, false)
                }
                Visit::Cure(flags) => {
                    let victim = Victim::resolve(step.world, step.key?)?;
                    if let Some(cx) = victim.complex.filter(|_| flags != 0) {
                        crate::tech::contagion_store::mark_complex(step.world.units_mut(), cx, flags, false);
                    }
                    if matches!(self.fields.kind, FunctorKind::Leprosy | FunctorKind::AreaEffect) {
                        return None;
                    }
                    step.world.contagion_event(ContagionEvent::Cure { id: step.id });
                    let (cx, alive) = self.cure_in(step.world, victim)?;
                    if !alive {
                        return Tick { victim, after: AfterEffect::Enable(cx) }.advance(step, false);
                    }
                    Some(Pending { victim, pause: Pause::Command(FollowUp::Free(cx)) })
                }
            }
        }

        pub fn infect(self, owner: &dyn GameWorld, unit: UnitHandle, cast: Cast, sim_world: &mut crate::World) {
            self.run(owner, cast, Work::Begin(unit, Visit::Infect), sim_world);
        }

        /// Return the freed unit only for mind control. All other cures are
        /// complete once their flags and any fire cancellation have committed.
        fn cure_in(self, world: &mut World, victim: Victim) -> Option<(UnitHandle, bool)> {
            let kind = self.fields.kind;
            match kind {
                FunctorKind::Fire | FunctorKind::Plague => {
                    let deletable = victim.class(world)?.fields.is_deletable;
                    let cx = world.units_mut().get_mut(victim.complex?)?;
                    cx.complex.is_deletable = deletable;
                    if kind == FunctorKind::Fire {
                        let handle = std::mem::take(&mut cx.complex.fire_effect.value);
                        if handle != 0 {
                            world.finish_fire(EffectHandle(handle));
                        }
                    }
                }
                FunctorKind::ExtraDamage => {
                    let cx = &mut world.units_mut().get_mut(victim.complex?)?.complex;
                    cx.negative_morale = cx.negative_morale.wrapping_sub(1);
                }
                FunctorKind::MindControl => {
                    let cx = world.units().get(victim.complex?)?;
                    return Some((cx.key()?, cx.unit.hit_points > 0));
                }
                _ => {}
            }
            None
        }

        pub fn cure(self, owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
            self.cure_marked(owner, unit, 0, sim_world);
        }

        pub(in crate::tech) fn cure_marked(
            self,
            owner: &dyn GameWorld,
            unit: UnitHandle,
            flags: u32,
            sim_world: &mut crate::World,
        ) {
            self.run(owner, Cast::default(), Work::Begin(unit, Visit::Cure(flags)), sim_world);
        }

        fn free(owner: &dyn GameWorld, victim: Victim, cx: UnitHandle, sim_world: &mut crate::World) {
            clear_orders(owner, cx, sim_world);
            cu_body::start_action(
                &mut cu_body::game::Game::for_owner(owner),
                Some(cx),
                crate::unit_ids::EEUnitActionID::kActionIdle,
                sim_world,
            );
            let class =
                rec::with_unit_and_class_in(owner, victim.key, |_, _, class| class.map(|k| k.as_handle()), sim_world);
            if let Some(Some(class)) = class {
                uck_kinds::game::action_changed_in(owner, Some(class), Some(cx), sim_world);
            }
        }

        /// Apply one standalone tick. The manager already holds the World
        /// when selecting a victim and calls the two phases directly.
        pub fn apply(self, owner: &dyn GameWorld, unit: UnitHandle, cast: Cast, sim_world: &mut crate::World) {
            self.run(owner, cast, Work::Begin(unit, Visit::Apply), sim_world);
        }

        pub(in crate::tech) fn finish_tick(
            self,
            owner: &dyn GameWorld,
            cast: Cast,
            pending: Pending,
            sim_world: &mut crate::World,
        ) {
            self.run(owner, cast, Work::Resume(pending), sim_world);
        }

        fn advance(self, world: &mut World, cast: Cast, work: Work) -> Option<Pending> {
            match work {
                Work::Begin(unit, visit) => self.visit_in(UnitStep::for_tick(world, unit), cast, visit),
                Work::Resume(Pending { victim, pause: Pause::Delivery(after) }) => {
                    let mark = self.fields.kind == FunctorKind::Plague && matches!(after, AfterEffect::TickDamage(_));
                    let command = victim.finish_in(UnitStep::retained(world, victim.key), after);
                    if command.is_none() && mark {
                        // Delivery removed the part but its complex unit can survive.
                        victim.finish_in(UnitStep::retained(world, victim.key), AfterEffect::Plague);
                    }
                    Some(Pending { victim, pause: Pause::Command(command?) })
                }
                Work::Resume(Pending { pause: Pause::Command(_), .. }) => unreachable!("commands run after delivery"),
            }
        }

        fn run(self, owner: &dyn GameWorld, cast: Cast, mut work: Work, sim_world: &mut crate::World) {
            loop {
                match work {
                    Work::Resume(Pending { victim, pause: Pause::Command(command) }) => {
                        match command {
                            FollowUp::Hit { unit, damage } => {
                                eu_hit::game::run_take_hit(
                                    owner,
                                    (unit, cast.caster),
                                    i64::from(damage),
                                    cast.player,
                                    i64::from(self.fields.mode),
                                    sim_world,
                                );
                                if self.fields.kind == FunctorKind::Plague {
                                    work =
                                        Work::Resume(Pending { victim, pause: Pause::Delivery(AfterEffect::Plague) });
                                    continue;
                                }
                            }
                            FollowUp::Halt { cx, change } => {
                                let mut game = cu_body::game::Game::for_owner(owner);
                                if let Some(airport) = change {
                                    cu_misc::finish_disabled(
                                        &mut game,
                                        airport,
                                        Some(calamity::MIND_CONTROL),
                                        sim_world,
                                    );
                                }
                                cu_misc::halt(&mut game, Some(cx), sim_world);
                            }
                            FollowUp::Free(cx) => Self::free(owner, victim, cx, sim_world),
                        }
                        return;
                    }
                    phase => {
                        let next = self.advance(sim_world, cast, phase);
                        owner.flush_outputs_in(sim_world);
                        let Some(next) = next else { return };
                        work = Work::Resume(next);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "contagion_functor_tests.rs"]
mod tests;
