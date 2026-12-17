//! Tick unit spells in list order. Unobserved orders can share the edit
//! until a gameplay callback, a queued effect or retirement needs the arena.
use super::*;
use crate::tech::{
    calamity_bomb::{self as bomb, Disable},
    calamity_bomb_fx, calamity_disease as disease,
    calamity_orders::{Observation, OrderPhase, PreparedOrder},
    calamity_teleport as teleport,
    calamity_update::kind,
    calamity_warp as warp,
};

pub(super) enum UnitOrder {
    Timed,
    Morale,
    Teleport,
    Bomb,
    Warp,
    Infection,
    Special(OrderPhase),
}

impl UnitOrder {
    pub(super) fn select(class: i32, elapsed: f32) -> Option<Self> {
        match class {
            kind::LINE_OF_SIGHT | kind::CLOAKING | kind::DROP_OBJECT => Some(Self::Timed),
            kind::MORALE => Some(Self::Morale),
            kind::TELEPORT => Some(Self::Teleport),
            kind::LOGIC_BOMB => Some(Self::Bomb),
            kind::TIME_WARP => Some(Self::Warp),
            id if INFECTIONS.contains(&id) => Some(Self::Infection),
            id => OrderPhase::select(id, cc::Phase::Update { elapsed }).map(Self::Special),
        }
    }

    /// A sound callback sees the new age, but the previous gameplay flags.
    fn audible(&self, class: &ClassSnapshot, age: f32) -> bool {
        let [primary, secondary] = class.sounds;
        match self {
            Self::Timed => class.kind != kind::LINE_OF_SIGHT && primary != 0,
            Self::Morale => age < class.morale_delay as f32 || secondary != 0,
            Self::Teleport => primary != 0 || secondary != 0,
            Self::Infection | Self::Bomb => primary != 0,
            Self::Warp => secondary != 0,
            Self::Special(_) => false,
        }
    }
}

enum Phase {
    Timed,
    Morale,
    ApplyMorale,
    Teleport(Option<TeleportStep>),
    Jump,
    Disease(disease::Disease),
    Warp(warp::Phase),
    Bomb(BombPhase),
    Special(OrderPhase),
}

enum BombPhase {
    Begin,
    Mark,
    Trigger,
    Effect,
    Attach(u32),
    Disable(Disable),
    Check,
}

enum Event {
    ObserveMorale,
    PlaySecondary,
    Hold,
    ObserveJump,
    Jump,
    Disease(disease::Event),
    Warp(warp::Event),
    ObserveMark,
    Marked,
    ObserveDisable,
    Reserved(u32),
    Action(bomb::Callback),
    Special(PreparedOrder),
    Done(bool),
}

struct Update<'a> {
    step: UnitSpell<'a>,
    kind: i32,
    before: f32,
    capture: bool,
    expired: bool,
    phase: Phase,
}

pub(super) struct Completed {
    pub(super) handle: usize,
    pub(super) kind: i32,
    pub(super) before: f32,
    pub(super) capture: bool,
    pub(super) fields: EeCalamityFields,
    pub(super) lifetime: f32,
    pub(super) result: i32,
}

impl UnitSpell<'_> {
    fn finish_travel(&mut self, world: &mut crate::World, action: TeleportStep) {
        let (_, slot) = self.active.expect("active teleport");
        self.fields.finish_teleport_step(action);
        world.active_casts.edit_order(slot, self.handle, |head| head.fields.finish_teleport_step(action));
    }

    fn jump(&mut self, world: &mut crate::World) -> Event {
        if teleport::alive(world, self.links.mCasterUnit as u64) {
            return Event::Jump;
        }
        // The hold or capture observer killed the caster. Consume the jump
        // without placement, but defer the death check until the next tick.
        self.finish_travel(world, TeleportStep::Jump);
        Event::Done(false)
    }

    /// Each callback sees the new flag and the previous visual. After a
    /// reservation, bind its handle before resolving the new target generation.
    fn advance_bomb(&mut self, world: &mut crate::World, mut phase: BombPhase) -> Event {
        use BombPhase::*;
        let (db, slot) = self.active.expect("active bomb");
        let target = self.links.mTargetUnit as u64;
        let action = loop {
            phase = match phase {
                Begin if self.fields.mTimeAlive >= self.class.bomb_time2 as f32 && !self.fields.mBoolPlaceHolder1 => {
                    self.fields.mBoolPlaceHolder1 = true;
                    world.active_casts.edit_order(slot, self.handle, |head| head.fields.mBoolPlaceHolder1 = true);
                    if self.class.effects[1] == 0 {
                        Trigger
                    } else if db.recording.active() {
                        return Event::ObserveMark;
                    } else {
                        Mark
                    }
                }
                Begin => Trigger,
                Mark => {
                    calamity_bomb_fx::mark(world, &self.links, &self.class);
                    return Event::Marked;
                }
                Trigger => {
                    if self.fields.mTimeAlive >= self.class.bomb_time3 as f32 && !self.fields.mBoolPlaceHolder2 {
                        self.fields.mBoolPlaceHolder2 = true;
                        world.active_casts.edit_order(slot, self.handle, |head| head.fields.mBoolPlaceHolder2 = true);
                        if db.recording.active() {
                            return Event::ObserveDisable;
                        }
                        Effect
                    } else {
                        Check
                    }
                }
                Effect => {
                    if let Some(effect) = calamity_bomb_fx::disable_effect(world, &self.links, &self.class) {
                        return Event::Reserved(effect);
                    }
                    break bomb::Disable::Begin;
                }
                Attach(effect) => {
                    world.active_casts.edit_order(slot, self.handle, |head| head.links.mEffectHandle.mValue = effect);
                    break bomb::Disable::Begin;
                }
                Disable(action) => break action,
                Check => return Event::Done(bomb::dead(world, target)),
            };
        };
        match action.advance(world, target) {
            Some(action) => Event::Action(action),
            None => Event::Done(bomb::dead(world, target)),
        }
    }
}

impl<'a> Update<'a> {
    /// When already inside a sweep, decline before any action that can
    /// invoke the observer or audio sink. The outer loop will start it.
    fn begin(
        db: &'a Calamities,
        owner: &'a dyn GameWorld,
        slot: usize,
        elapsed: f32,
        mut world: Option<&mut crate::World>,
        snapshot: OrderSnapshot,
    ) -> Option<Self> {
        let borrowed = world.is_some();
        let (handle, kind, mut fields, links) = snapshot;
        let order = UnitOrder::select(kind, elapsed)?;
        let timed = !matches!(order, UnitOrder::Infection | UnitOrder::Special(_));
        let infection = matches!(order, UnitOrder::Infection);
        let capture = db.recording.active();
        if capture {
            if borrowed {
                return None;
            }
            OrderObservation::Updating { handle, elapsed }.emit(owner);
        }
        let class = if timed || infection || capture {
            db.class(ClassKey::Handle(links.mClass as u64)).expect("live order class")
        } else {
            ClassSnapshot::default()
        };
        let before = fields.mTimeAlive;
        let audible = order.audible(&class, before + elapsed);
        if borrowed && audible {
            return None;
        }
        let expired = if timed {
            let age = crate::tech::calamity::update_time_alive(before, elapsed, class.lifetime);
            fields.mTimeAlive = age.time_alive;
            let publish = |w: &mut crate::World| {
                w.active_casts.edit_order(slot, handle, |head| head.fields.mTimeAlive = age.time_alive)
            };
            match world.as_deref_mut() {
                Some(w) => publish(w),
                None => owner.update(publish),
            }
            age.done
        } else {
            false
        };
        if audible {
            match order {
                UnitOrder::Warp => OrderMedia::UpdateWarpSounds { handle }.emit(owner),
                UnitOrder::Teleport => {
                    if class.sounds[0] != 0 {
                        OrderMedia::UpdateSound { handle, secondary: false }.emit(owner);
                    }
                    if class.sounds[1] != 0 {
                        OrderMedia::UpdateSecondary { handle }.emit(owner);
                    }
                }
                // Each infection applies its own sound after its helper phase.
                UnitOrder::Infection => {}
                _ => {
                    let secondary = kind == kind::MORALE && fields.mTimeAlive >= class.morale_delay as f32;
                    OrderMedia::UpdateSound { handle, secondary }.emit(owner);
                }
            }
        }
        // Warp rereads the live cast after audio. A bomb or a special
        // order uses the original links sampled before Updating.
        let mut step = if kind == kind::TIME_WARP || infection {
            match world.as_deref() {
                Some(w) => db.unit_spell_in(w, owner, &class, slot),
                None => db.unit_spell(owner, &class, slot),
            }
        } else {
            UnitSpell {
                owner,
                class,
                handle,
                capture,
                fields,
                links,
                tile: Default::default(),
                active: Some((db, slot)),
            }
        };
        let phase = match order {
            UnitOrder::Timed => Phase::Timed,
            UnitOrder::Morale => Phase::Morale,
            UnitOrder::Teleport => Phase::Teleport(None),
            UnitOrder::Infection => Phase::Disease(disease::Disease::begin(&mut step, elapsed, world)),
            UnitOrder::Warp => Phase::Warp(warp::Phase::Check),
            UnitOrder::Bomb => Phase::Bomb(BombPhase::Begin),
            UnitOrder::Special(phase) => Phase::Special(phase),
        };
        Some(Self { step, kind, before, capture, expired, phase })
    }

    fn advance(&mut self, world: &mut crate::World, elapsed: f32) -> Event {
        let step = &mut self.step;
        let target = step.links.mTargetUnit as u64;
        let links = &step.links;
        match std::mem::replace(&mut self.phase, Phase::Timed) {
            Phase::Timed => Event::Done(false),
            phase @ (Phase::Morale | Phase::ApplyMorale) => {
                let (db, slot) = step.active.expect("active morale");
                if matches!(phase, Phase::Morale) {
                    if step.fields.mBoolPlaceHolder1 || step.fields.mTimeAlive < step.class.morale_delay as f32 {
                        return Event::Done(false);
                    }
                    step.fields.mBoolPlaceHolder1 = true;
                    world.active_casts.edit_order(slot, step.handle, |head| head.fields.mBoolPlaceHolder1 = true);
                    if db.recording.active() {
                        self.phase = Phase::ApplyMorale;
                        return Event::ObserveMorale;
                    }
                }
                // Even the final tick can apply the bonus. Stop will balance it.
                let effect = crate::tech::calamity_orders::apply_morale(
                    world,
                    target,
                    step.class.positive,
                    links.mEffectHandle.mValue,
                );
                world.active_casts.edit_order(slot, step.handle, |head| head.links.mEffectHandle.mValue = effect);
                if step.class.sounds[1] != 0 {
                    Event::PlaySecondary
                } else {
                    Event::Done(false)
                }
            }
            Phase::Teleport(previous) => {
                if let Some(done) = previous {
                    // The action must observe its old flag. A jump on the same
                    // tick sees the completed hold, even if it killed the caster.
                    step.finish_travel(world, done);
                } else {
                    step.capture = step.active.expect("active teleport").0.recording.active();
                }
                let alive = previous.is_some() || teleport::alive(world, step.links.mCasterUnit as u64);
                let Some(mut due) = step.fields.teleport_steps(&step.class, alive) else {
                    return Event::Done(true);
                };
                match due.next() {
                    None => Event::Done(false),
                    Some(TeleportStep::Hold) => Event::Hold,
                    Some(TeleportStep::Jump) if step.capture => Event::ObserveJump,
                    Some(TeleportStep::Jump) => step.jump(world),
                }
            }
            Phase::Jump => step.jump(world),
            Phase::Disease(mut cast) => {
                let event = cast.advance_in(world, step);
                self.phase = Phase::Disease(cast);
                Event::Disease(event)
            }
            Phase::Warp(mut phase) => {
                let event = phase.advance(world, step, elapsed);
                self.phase = Phase::Warp(phase);
                if let Some(event) = event {
                    return Event::Warp(event);
                }
                step.commit_in(world);
                Event::Done(step.fields.mIntPlaceHolder2 == -1)
            }
            Phase::Special(order) => Event::Special(order.prepare_for(world, links)),
            Phase::Bomb(phase) => step.advance_bomb(world, phase),
        }
    }

    fn deliver(&mut self, event: Event, elapsed: f32) -> Option<i32> {
        let step = &mut self.step;
        let owner = step.owner;
        match event {
            Event::ObserveMorale => OrderObservation::Morale.emit(owner),
            Event::PlaySecondary => {
                OrderMedia::PlaySecondary { handle: step.handle }.emit(owner);
                return Some(if self.expired { 7 } else { 0 });
            }
            Event::Hold => {
                if step.capture {
                    OrderObservation::TeleportHold.emit(owner);
                }
                teleport::hold(owner, step.links.mCasterUnit as u64);
                self.phase = Phase::Teleport(Some(TeleportStep::Hold));
            }
            Event::ObserveJump => {
                OrderObservation::TeleportJump.emit(owner);
                self.phase = Phase::Jump;
            }
            Event::Jump => {
                OrderMedia::StartSecondary { handle: step.handle }.emit(owner);
                #[cfg(not(test))]
                {
                    teleport::jump(owner, &step.links, &step.class);
                    self.phase = Phase::Teleport(Some(TeleportStep::Jump));
                }
                #[cfg(test)]
                unreachable!("placement requires the production terrain driver");
            }
            Event::Disease(event) => {
                let Phase::Disease(cast) = &mut self.phase else { unreachable!() };
                if !cast.deliver(step, elapsed, event) {
                    return Some(cast.finish(step));
                }
            }
            Event::Warp(event) => event.deliver(step),
            Event::ObserveMark => {
                OrderObservation::BombMark.emit(owner);
                self.phase = Phase::Bomb(BombPhase::Mark);
            }
            Event::Marked => self.phase = Phase::Bomb(BombPhase::Trigger),
            Event::ObserveDisable => {
                OrderObservation::BombDisable.emit(owner);
                self.phase = Phase::Bomb(BombPhase::Effect);
            }
            Event::Reserved(effect) => self.phase = Phase::Bomb(BombPhase::Attach(effect)),
            Event::Action(call) => {
                self.phase = Phase::Bomb(call.resume(owner).map_or(BombPhase::Check, BombPhase::Disable))
            }
            Event::Special(order) => {
                if self.capture {
                    match order.observation() {
                        Some(Observation::SpecialAttack(id)) => OrderObservation::SpecialAttack(id).emit(owner),
                        Some(Observation::SpecialLocation) => OrderObservation::SpecialLocation.emit(owner),
                        None => {}
                    }
                }
                return Some(order.execute(owner));
            }
            Event::Done(dead) => return Some(if self.expired || dead { 7 } else { 0 }),
        }
        None
    }
}

impl CalamityTick {
    #[cfg(test)]
    pub(super) fn update_units(&mut self, owner: &dyn GameWorld) -> Option<Completed> {
        let snapshot = owner.inspect(|world| world.active_casts.order(self.slot))?;
        self.update_units_from(owner, snapshot)
    }

    pub(super) fn update_units_from(&mut self, owner: &dyn GameWorld, snapshot: OrderSnapshot) -> Option<Completed> {
        let db = self.db.clone();
        let elapsed = self.elapsed;
        // Only casts that can immediately produce an observation or sound
        // need a detached start. Quiet timers and the unit check share one edit.
        let (_, kind, _, links) = snapshot;
        let order = UnitOrder::select(kind, elapsed)?;
        let detached = db.recording.active()
            || (!matches!(order, UnitOrder::Special(_))
                && db
                    .class(ClassKey::Handle(links.mClass as u64))
                    .is_some_and(|class| order.audible(&class, snapshot.2.mTimeAlive + elapsed)));
        let (mut first, mut pending) = if detached {
            (None, Some(Update::begin(&db, owner, self.slot, elapsed, None, snapshot)?))
        } else {
            (Some(snapshot), None)
        };
        loop {
            let event = if matches!(pending.as_ref().map(|update| &update.phase), Some(Phase::Disease(cast)) if !cast.needs_world())
            {
                Event::Disease(disease::Event::Done)
            } else {
                owner.update(|world| loop {
                    if pending.is_none() {
                        let row = first.take().or_else(|| world.active_casts.order(self.slot))?;
                        pending = Some(Update::begin(&db, owner, self.slot, elapsed, Some(world), row)?);
                    }
                    let current = pending.as_mut().unwrap();
                    let event = current.advance(world, elapsed);
                    if !matches!(event, Event::Done(false))
                        || current.expired
                        || current.capture
                        || db.recording.active()
                        || world.has_outputs()
                    {
                        return Some(event);
                    }
                    let active = self.current(&world.active_casts).expect("active unit spell");
                    assert_eq!(active.handle, current.step.handle);
                    assert!(active
                        .updated(current.before, &current.step.fields, current.step.class.lifetime, 0)
                        .is_none());
                    pending = None;
                })?
            };
            let current = pending.as_mut().expect("a pending spell produced the event");
            if let Some(result) = current.deliver(event, elapsed) {
                return Some(Completed {
                    handle: current.step.handle,
                    kind: current.kind,
                    before: current.before,
                    capture: current.capture,
                    fields: current.step.fields,
                    lifetime: current.step.class.lifetime,
                    result,
                });
            }
        }
    }
}
