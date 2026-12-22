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

enum UnitOrder {
    Timed,
    Morale,
    Teleport,
    Bomb,
    Warp,
    Infection,
    Special(OrderPhase),
}

impl UnitOrder {
    fn select(class: i32, elapsed: f32) -> Option<Self> {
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
    Hold(Option<crate::ids::UnitId>),
    Jump,
    #[cfg(not(test))]
    Arrival(teleport::Arrival),
    Disease(disease::Disease),
    Warp(warp::Phase),
    ResumeWarp,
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
    Sound,
    ObserveMorale,
    PlaySecondary,
    ObserveHold,
    Hold(teleport::Hold),
    ObserveJump,
    Jump,
    #[cfg(not(test))]
    Arrival(Option<crate::world::ui_posts::IconRefresh>),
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
    // Updating has been delivered if requested. Read the class afterwards.
    // Publish age before any audio and resume warp against the live record.
    fn begin(
        db: &'a Calamities,
        owner: &'a dyn GameWorld,
        slot: usize,
        elapsed: f32,
        world: &mut crate::World,
        start: Start,
    ) -> (Self, Option<Event>) {
        let Start { order, snapshot: (handle, kind, mut fields, links), capture } = start;
        let timed = !matches!(order, UnitOrder::Infection | UnitOrder::Special(_));
        let infection = matches!(order, UnitOrder::Infection);
        let class = if timed || infection || capture {
            world.calamity_classes.class(ClassKey::Handle(links.mClass as u64)).expect("live order class")
        } else {
            ClassSnapshot::default()
        };
        let before = fields.mTimeAlive;
        let expired = if timed {
            let age = crate::tech::calamity::update_time_alive(before, elapsed, class.lifetime);
            fields.mTimeAlive = age.time_alive;
            world.active_casts.edit_order(slot, handle, |head| head.fields.mTimeAlive = age.time_alive);
            age.done
        } else {
            false
        };
        let audible = order.audible(&class, fields.mTimeAlive);
        let mut step = if infection || kind == kind::TIME_WARP && !audible {
            db.unit_spell_in(world, owner, &class, slot)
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
            UnitOrder::Infection if audible => Phase::Timed,
            UnitOrder::Infection => Phase::Disease(disease::Disease::begin(&mut step, elapsed, world)),
            UnitOrder::Warp if audible => Phase::ResumeWarp,
            UnitOrder::Warp => Phase::Warp(warp::Phase::Check),
            UnitOrder::Bomb => Phase::Bomb(BombPhase::Begin),
            UnitOrder::Special(phase) => Phase::Special(phase),
        };
        (Self { step, kind, before, capture, expired, phase }, audible.then_some(Event::Sound))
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
                    Some(TeleportStep::Hold) if step.capture => Event::ObserveHold,
                    Some(TeleportStep::Hold) => {
                        Event::Hold(teleport::Hold::prepare(world, step.links.mCasterUnit as u64, None))
                    }
                    Some(TeleportStep::Jump) if step.capture => Event::ObserveJump,
                    Some(TeleportStep::Jump) => step.jump(world),
                }
            }
            Phase::Hold(resume) => Event::Hold(teleport::Hold::prepare(world, step.links.mCasterUnit as u64, resume)),
            Phase::Jump => step.jump(world),
            #[cfg(not(test))]
            Phase::Arrival(mut arrival) => {
                let ui = arrival.advance(world);
                self.phase =
                    if arrival.done() { Phase::Teleport(Some(TeleportStep::Jump)) } else { Phase::Arrival(arrival) };
                Event::Arrival(ui)
            }
            Phase::Disease(mut cast) => {
                let event = cast.advance_in(world, step);
                self.phase = Phase::Disease(cast);
                Event::Disease(event)
            }
            phase @ (Phase::Warp(_) | Phase::ResumeWarp) => {
                let mut phase = if let Phase::Warp(phase) = phase {
                    phase
                } else {
                    let (db, slot) = step.active.expect("active warp");
                    *step = db.unit_spell_in(world, step.owner, &step.class, slot);
                    warp::Phase::Check
                };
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

    fn deliver(
        &mut self,
        event: Event,
        elapsed: f32,
        random: &ee_base::random::RandomStream,
        sim_world: &mut crate::World,
    ) -> Option<i32> {
        let step = &mut self.step;
        let owner = step.owner;
        match event {
            Event::Sound => {
                let handle = step.handle;
                match self.kind {
                    kind::TIME_WARP => OrderMedia::UpdateWarpSounds { handle }.emit(owner, sim_world),
                    kind::TELEPORT => {
                        if step.class.sounds[0] != 0 {
                            OrderMedia::UpdateSound { handle, secondary: false }.emit(owner, sim_world);
                        }
                        if step.class.sounds[1] != 0 {
                            OrderMedia::UpdateSecondary { handle }.emit(owner, sim_world);
                        }
                    }
                    kind if INFECTIONS.contains(&kind) => {
                        self.phase = Phase::Disease(disease::Disease::begin(step, elapsed, sim_world));
                    }
                    _ => {
                        let secondary =
                            self.kind == kind::MORALE && step.fields.mTimeAlive >= step.class.morale_delay as f32;
                        OrderMedia::UpdateSound { handle, secondary }.emit(owner, sim_world);
                    }
                }
            }
            Event::ObserveMorale => OrderObservation::Morale.emit(owner, sim_world),
            Event::PlaySecondary => {
                OrderMedia::PlaySecondary { handle: step.handle }.emit(owner, sim_world);
                return Some(if self.expired { 7 } else { 0 });
            }
            Event::ObserveHold => {
                OrderObservation::TeleportHold.emit(owner, sim_world);
                self.phase = Phase::Hold(None);
            }
            Event::Hold(hold) => {
                self.phase = match hold.deliver(owner, sim_world) {
                    Some(key) => Phase::Hold(Some(key)),
                    None => Phase::Teleport(Some(TeleportStep::Hold)),
                };
            }
            Event::ObserveJump => {
                OrderObservation::TeleportJump.emit(owner, sim_world);
                self.phase = Phase::Jump;
            }
            Event::Jump => {
                OrderMedia::StartSecondary { handle: step.handle }.emit(owner, sim_world);
                #[cfg(not(test))]
                {
                    self.phase = teleport::jump(owner, &step.links, &step.class, sim_world)
                        .map_or(Phase::Teleport(Some(TeleportStep::Jump)), Phase::Arrival);
                }
                #[cfg(test)]
                unreachable!("placement requires the production terrain driver");
            }
            #[cfg(not(test))]
            Event::Arrival(ui) => {
                if let Some(ui) = ui {
                    ui.deliver(sim_world);
                }
            }
            Event::Disease(event) => {
                let Phase::Disease(cast) = &mut self.phase else { unreachable!() };
                if !cast.deliver(step, elapsed, event, random, sim_world) {
                    return Some(cast.finish(step, sim_world));
                }
            }
            Event::Warp(event) => event.deliver(step, sim_world),
            Event::ObserveMark => {
                OrderObservation::BombMark.emit(owner, sim_world);
                self.phase = Phase::Bomb(BombPhase::Mark);
            }
            Event::Marked => self.phase = Phase::Bomb(BombPhase::Trigger),
            Event::ObserveDisable => {
                OrderObservation::BombDisable.emit(owner, sim_world);
                self.phase = Phase::Bomb(BombPhase::Effect);
            }
            Event::Reserved(effect) => self.phase = Phase::Bomb(BombPhase::Attach(effect)),
            Event::Action(call) => {
                self.phase = Phase::Bomb(call.resume(owner, sim_world).map_or(BombPhase::Check, BombPhase::Disable))
            }
            Event::Special(order) => {
                if self.capture {
                    match order.observation() {
                        Some(Observation::SpecialAttack(id)) => {
                            OrderObservation::SpecialAttack(id).emit(owner, sim_world)
                        }
                        Some(Observation::SpecialLocation) => OrderObservation::SpecialLocation.emit(owner, sim_world),
                        None => {}
                    }
                }
                return Some(order.execute(owner, sim_world));
            }
            Event::Done(dead) => return Some(if self.expired || dead { 7 } else { 0 }),
        }
        None
    }
}

struct Start {
    snapshot: OrderSnapshot,
    order: UnitOrder,
    capture: bool,
}

pub(super) enum Next {
    Unit(Completed),
    Outside(OrderSnapshot),
}

enum Boundary {
    Observe(Start),
    Outside(OrderSnapshot),
    Deliver(Event),
}

impl CalamityTick {
    #[cfg(test)]
    pub(super) fn update_units(&mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<Completed> {
        let random = {
            let world = &*sim_world;
            world.shared.random.clone()
        };
        match self.sweep(owner, &random, sim_world)? {
            Next::Unit(completed) => Some(completed),
            Next::Outside(snapshot) => {
                panic!("unexpected outside order {}", snapshot.1)
            }
        }
    }

    /// Read the next live slot under the same edit as its quiet gameplay.
    /// A capture retains the original snapshot, but looks up the class only
    /// after the observer returns. Draws use the session admitted for this pass.
    pub(super) fn sweep(
        &mut self,
        owner: &dyn GameWorld,
        random: &ee_base::random::RandomStream,
        sim_world: &mut crate::World,
    ) -> Option<Next> {
        let db = self.db.clone();
        let elapsed = self.elapsed;
        let mut observed = None;
        let mut pending: Option<Update<'_>> = None;
        loop {
            let boundary = if matches!(pending.as_ref().map(|update| &update.phase), Some(Phase::Disease(cast)) if !cast.needs_world())
            {
                Boundary::Deliver(Event::Disease(disease::Event::Done))
            } else {
                (|world: &mut crate::World| loop {
                    // Clear the capture-visible viewer latches once, before the
                    // first order, including empty ticks. Slot zero is nature.
                    // Retirement can return us to slot zero later in this tick.
                    if !self.started {
                        self.started = true;
                        let count = crate::world::WorldView::from_world(world)
                            .map_or(crate::ids::PlayerId::MAX_SLOTS, |view| view.num_players() as usize);
                        for (id, player) in world.players_mut() {
                            if (1..count).contains(&id.index()) {
                                player.fields.mEarthquakeShaken = false;
                            }
                        }
                    }
                    if pending.is_none() {
                        let start = if let Some(start) = observed.take() {
                            start
                        } else {
                            let snapshot = world.active_casts.order(self.slot)?;
                            let Some(order) = UnitOrder::select(snapshot.1, elapsed) else {
                                return Some(Boundary::Outside(snapshot));
                            };
                            let start = Start { snapshot, order, capture: db.recording.active() };
                            if start.capture {
                                return Some(Boundary::Observe(start));
                            }
                            start
                        };
                        let (update, event) = Update::begin(&db, owner, self.slot, elapsed, world, start);
                        pending = Some(update);
                        if let Some(event) = event {
                            return Some(Boundary::Deliver(event));
                        }
                    }
                    let current = pending.as_mut().unwrap();
                    let event = current.advance(world, elapsed);
                    if !matches!(event, Event::Done(false))
                        || current.expired
                        || current.capture
                        || db.recording.active()
                        || world.has_outputs()
                    {
                        return Some(Boundary::Deliver(event));
                    }
                    let active = self.current(&world.active_casts).expect("active unit spell");
                    assert_eq!(active.handle, current.step.handle);
                    assert!(active
                        .updated(current.before, &current.step.fields, current.step.class.lifetime, 0)
                        .is_none());
                    pending = None;
                })(sim_world)?
            };
            owner.flush_outputs_in(sim_world);
            let event = match boundary {
                Boundary::Observe(start) => {
                    OrderObservation::Updating { handle: start.snapshot.0, elapsed }.emit(owner, sim_world);
                    observed = Some(start);
                    continue;
                }
                Boundary::Outside(snapshot) => return Some(Next::Outside(snapshot)),
                Boundary::Deliver(event) => event,
            };
            let current = pending.as_mut().expect("a pending spell produced the event");
            if let Some(result) = current.deliver(event, elapsed, random, sim_world) {
                return Some(Next::Unit(Completed {
                    handle: current.step.handle,
                    kind: current.kind,
                    before: current.before,
                    capture: current.capture,
                    fields: current.step.fields,
                    lifetime: current.step.class.lifetime,
                    result,
                }));
            }
        }
    }
}
