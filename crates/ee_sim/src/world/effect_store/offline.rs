//! Standalone projectile and area icon references. The same EffectUpdate that drives live
//! records owns deadlines, cancellation, newest-first order and settlement.
//! The two releases correspond to the effect's index and list references.
#[path = "projectile_checkpoint.rs"]
mod checkpoint;
#[path = "native_projectiles.rs"]
mod native_projectiles;

use super::{tracer::Projectile, EffectAction, EffectKey, EffectStore, EffectTick, EffectUpdate};
use crate::ids::UnitId;
use crate::units::{step::UnitStep, FinalRelease};
use crate::world::{
    effects::{AreaIcon, EffectHandle, EffectPlace, EffectRequest},
    game_hooks::GameWorld,
    graphic_effects::{GraphicEffectId, GraphicEffects, GraphicKind},
    outputs::{Output, UnitSwap},
    unit::Units,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug)]
struct Graphic {
    table: Arc<GraphicEffects>,
    id: GraphicEffectId,
}

impl Drop for Graphic {
    fn drop(&mut self) {
        self.table.release(self.id.handle());
    }
}

/// Records whose lifetime holds a simulation unit even without a renderer.
#[derive(Debug)]
enum Attachment {
    Glow,
    Farm,
    Damage { finished: bool, children: super::damage::Children },
    Emitter { time: f32 },
    Particle { age: f32, last_time: f32, duration: u32 },
}

impl Attachment {
    fn expired(&mut self, world: &mut crate::World, unit: UnitId, graphic: GraphicEffectId, tick: EffectTick) -> bool {
        let Some(owner) = world.units().get(unit) else { return true };
        match self {
            Self::Glow => owner.unit.mHitPoints == 0,
            Self::Farm => {
                owner.unit.mHitPoints <= 0
                    && !owner.rts.mTile.and_then(|pos| world.map()?.tile_at_pos(pos)).is_some_and(|tile| {
                        crate::units::dm_body::has_doppelganger(world, tile.as_handle(), owner.as_handle())
                    })
            }
            Self::Damage { finished, children } => {
                use super::damage::{Action, DamageTick};
                let mut damaged = owner;
                if owner.rts.mTileNode.is_some() {
                    let mut next = owner.unit.mComplexUnit;
                    for _ in 0..world.units().len() {
                        let Some(part) = next.and_then(|id| world.units().get(id)) else { break };
                        damaged = part;
                        next = part.complex.mPreviousPart;
                    }
                }
                let Some(param2) = world.shared.graphic_effects.read(graphic.handle(), |row| row.fields.mParam2) else {
                    return true;
                };
                // We need only the transition to zero damage tags. Any
                // positive tag count has the same healing threshold. New
                // visual bursts and changes of visibility stay with the renderer.
                let damage = DamageTick {
                    has_unit: true,
                    tag_count: 1,
                    hit_points: damaged.unit.mHitPoints,
                    max_hit_points: world
                        .upgrade(crate::ids::StatsHandle::opt_u64(damaged.unit.mStats))
                        .map_or(0, |s| s.fields.mMaxHitPoints),
                    param2,
                    has_linked2: !children.secondary.is_empty(),
                    hidden: false,
                };
                let mut changes = damage.step(finished, children);
                if *finished {
                    let session = world.offline_projectiles.as_mut().expect("active manager");
                    while let Some(Action::Destroy(handle)) = changes.next_action(children) {
                        let key = session.store.find(handle);
                        // An obsolete or malformed child must not cancel
                        // a projectile or an unrelated unit's emitter.
                        if session.holders.get(&key).is_some_and(|held| {
                            held.attachment == unit && matches!(held.binding.attachment, Some(Self::Emitter { .. }))
                        }) {
                            session.store.queue_destroy(handle);
                        }
                    }
                }
                changes.expired
            }
            Self::Emitter { time } => {
                let Some(fields) = world.shared.graphic_effects.read(graphic.handle(), |row| row.fields) else {
                    return true;
                };
                let complex = owner.unit.mComplexUnit.and_then(|id| world.units().get(id));
                let unit = super::emitter::EmitterUnit {
                    has_unit: true,
                    complex: complex.is_some(),
                    dead: complex
                        .and_then(|c| crate::world::UnitView::from_world_handle(world, c.as_handle()))
                        .is_some_and(|c| c.command_type() == crate::unit_ids::EEUnitActionID::kActionDead as u32),
                    hit_points: complex.unwrap_or(owner).unit.mHitPoints,
                    ..Default::default()
                };
                let mut emitter = super::emitter::Emitter { time: *time, ..Default::default() };
                emitter.begin(tick.tick_seconds);
                *time = emitter.time;
                unit.expired(*time, fields.mDuration, fields.mFlag2, fields.mEndsWithUnitOrDuration)
            }
            Self::Particle { age, last_time, duration } => {
                let mut particle = super::particle::Particle {
                    age: *age,
                    last_time: *last_time,
                    duration: *duration as f32,
                    ..Default::default()
                };
                matches!(particle.step(GraphicKind(0x2e), tick.game_clock), super::lifetime::Motion::Finished)
            }
        }
    }
}

#[derive(Debug, Default)]
struct Binding {
    keeps_unit: bool,
    attachment: Option<Attachment>,
}

#[derive(Debug)]
struct Holders {
    handle: u32,
    binding: Binding,
    attachment: UnitId,
    target: Option<UnitId>,
    graphic: Graphic,
    released_once: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Projectiles {
    store: EffectStore,
    holders: BTreeMap<EffectKey, Holders>,
    next: EffectKey,
}

impl Projectiles {
    /// Icon records share the same ordering, handles and two-release protocol
    /// as projectiles. Their attachment is the source part, never the parent
    /// complex unit whose retirement count is checked during the walk.
    fn admit(&mut self, mut held: Holders, reserved: Option<EffectHandle>, flight: Option<Projectile>) {
        self.next = self.next.checked_add(1).expect("effect key space exhausted");
        let key = self.next;
        let handle = self.store.admit(key, reserved.is_none(), reserved.unwrap_or_default().0, flight);
        held.handle = handle;
        if flight.is_none() && held.binding.attachment.is_none() {
            self.store.bind_icon(key, handle, Some(held.attachment));
        }
        self.holders.insert(key, held);
    }

    /// Camera and scenario replacement have finished. The swap queue
    /// still owns both units during live swaps. During startup the surviving
    /// arena entries predate the new projectile holders. Neither transfer
    /// can cause a last release.
    pub(crate) fn swap(&mut self, units: &mut Units, pair: UnitSwap) {
        let mut key = self.store.head();
        while key != 0 {
            let held = self.holders.get_mut(&key).expect("indexed effect");
            if held.binding.keeps_unit || matches!(held.binding.attachment, Some(Attachment::Farm)) {
                key = self.store.next(key);
                continue;
            }
            let mut transfer = |id: &mut UnitId| {
                if *id == pair.old {
                    let left = units.release_holder(pair.old).expect("held original");
                    assert!(left > 0, "swap queue retains the original");
                    units.add_holder(pair.new).expect("held replacement");
                    *id = pair.new;
                }
            };
            transfer(&mut held.attachment);
            if let Some(target) = &mut held.target {
                transfer(target);
            }
            if let Some(icon) = self.store.icons.get_mut(&key) {
                icon.attachment = Some(held.attachment);
            } else {
                self.store.rebind_projectile(key, Some(held.attachment), held.target);
            }
            key = self.store.next(key);
        }
    }

    fn release(&mut self, key: EffectKey) -> Option<Holders> {
        let held = self.holders.get_mut(&key).expect("held effect");
        if !held.released_once {
            held.released_once = true;
            return None;
        }
        self.holders.remove(&key)
    }
}

/// Setup effects can precede the first standalone step. Keep the exact
/// issuing generations until the corresponding output is consumed. Saved
/// IDs alone could be reused before the server gets its first turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QueuedEndpoints {
    index: usize,
    source: UnitId,
    target: Option<UnitId>,
}

impl QueuedEndpoints {
    fn read(units: &Units, index: usize, place: EffectPlace<'_>) -> Option<Self> {
        let (source, target) = match place {
            EffectPlace::BetweenUnits { from, to } => (from, Some(units.id_of_handle(to)?)),
            EffectPlace::UnitToPoint { unit, .. } | EffectPlace::Unit { unit, .. } => (unit, None),
            _ => return None,
        };
        Some(Self { index, source: units.id_of_handle(source)?, target })
    }
}

impl crate::World {
    /// Each icon or flight owns one attachment and optionally one target. A beam
    /// aimed at its own source holds that generation twice. Include pending
    /// cancellations until the stepping pass actually releases the units.
    pub(crate) fn projectile_holders(&self) -> impl Iterator<Item = UnitId> + '_ {
        self.offline_projectiles.iter().flat_map(|session| {
            session.holders.values().flat_map(|held| std::iter::once(held.attachment).chain(held.target))
        })
    }

    /// Pending setup commands precede the first server step. Leave their
    /// presentation outputs intact and never scan them again on an idle step.
    pub fn start_offline_projectiles(&mut self) {
        if self.offline_projectiles.is_some() {
            return;
        }
        let store = EffectStore { handles: self.shared.effect_handles.clone(), ..Default::default() };
        self.offline_projectiles = Some(Box::new(Projectiles { store, ..Default::default() }));
        let mut pending = std::mem::take(&mut self.queued_endpoints).into_iter().peekable();
        for i in 0..self.outputs.len() {
            match self.outputs[i] {
                Output::Effect { request, reserved } => {
                    let Some(expected) = pending.next_if(|item| item.index == i) else { continue };
                    if QueuedEndpoints::read(self.units(), i, request.place) == Some(expected) {
                        self.launch_offline(request, reserved);
                    }
                }
                Output::AreaIcon(icon) => self.attach_offline_icon(icon),
                Output::SwapEffects(pair) if pair.handles(self).is_some() => self.swap_projectiles(pair),
                Output::DestroyEffect(handle) => self.cancel_offline(handle),
                _ => {}
            }
        }
    }

    pub(crate) fn launch_offline(&mut self, request: EffectRequest<'static>, reserved: Option<EffectHandle>) {
        let binding = match request.place {
            EffectPlace::Unit { unit, keeps_unit, .. } => {
                if self.offline_projectiles.is_none() && !self.standalone_match() {
                    return;
                }
                let Some((kind, duration)) = self
                    .shared
                    .graphic_effects
                    .read(request.graphic_effect as usize, |row| (row.fields.mKind, row.fields.mDuration))
                else {
                    return;
                };
                let attachment = match kind {
                    0xd => Attachment::Glow,
                    0x29 => Attachment::Farm,
                    0x2e => Attachment::Particle { age: 0., last_time: self.shared.clock.saved().mGameClock, duration },
                    0x3a => Attachment::Emitter { time: 0. },
                    0x3e => Attachment::Damage { finished: false, children: Default::default() },
                    _ => return,
                };
                if self.units().id_of_handle(unit).is_none() || request.admission(self).is_none_or(|plan| !plan.create)
                {
                    return;
                }
                Some((unit, Binding { keeps_unit, attachment: Some(attachment) }))
            }
            EffectPlace::BetweenUnits { .. } | EffectPlace::UnitToPoint { .. } => None,
            _ => return,
        };
        if self.offline_projectiles.is_none() {
            let index = self.outputs.len();
            // A failed edit may have truncated the tail of the output batch.
            while self.queued_endpoints.last().is_some_and(|item| item.index >= index) {
                self.queued_endpoints.pop();
            }
            if let Some(item) = QueuedEndpoints::read(self.units(), index, request.place) {
                self.queued_endpoints.push(item);
            }
            return;
        }
        let Some(graphic) = request.graphic_id() else { return };
        if let Some((unit, binding)) = binding {
            self.hold_effect(graphic, unit, None, reserved, None, binding);
            return;
        }
        let Some(projectile) = Projectile::from_request(self, request) else { return };
        let (attachment, target) = match request.place {
            EffectPlace::BetweenUnits { from, to } if projectile.is_beam() => (from, Some(to)),
            EffectPlace::BetweenUnits { to, .. } => (to, None),
            EffectPlace::UnitToPoint { unit, .. } => (unit, None),
            _ => unreachable!(),
        };
        self.hold_effect(graphic, attachment, target, reserved, Some(projectile), Binding::default());
    }

    pub(crate) fn attach_offline_icon(&mut self, icon: AreaIcon) {
        if self.offline_projectiles.is_none() || self.units().handle_of(icon.source) != Some(icon.unit) {
            return;
        }
        self.hold_effect(icon.graphic_effect, icon.unit, None, icon.reserved, None, Binding::default());
    }

    fn hold_effect(
        &mut self,
        graphic_effect: GraphicEffectId,
        attachment: u64,
        target: Option<u64>,
        reserved: Option<EffectHandle>,
        flight: Option<Projectile>,
        binding: Binding,
    ) {
        let table = self.shared.graphic_effects.clone();
        let mut retain = |handle| {
            let id = self.units().id_of_handle(handle).expect("admitted unit");
            self.units_mut().add_holder(id).expect("held generation");
            id
        };
        let attachment = retain(attachment);
        let graphic = Graphic { table, id: graphic_effect };
        graphic.table.retain(graphic.id.handle());
        let target = target.map(retain);
        let session = self.offline_projectiles.as_mut().unwrap();
        session.admit(
            Holders { handle: 0, binding, attachment, target, graphic, released_once: false },
            reserved,
            flight,
        );
    }

    pub(crate) fn cancel_offline(&mut self, handle: EffectHandle) {
        if let Some(session) = &mut self.offline_projectiles {
            session.store.queue_destroy(handle.0);
        }
    }
}

enum Pending {
    Draw(crate::units::cls_status::Recoil),
    Destroy { last: FinalRelease, tail: Option<(Graphic, UnitId)> },
}

/// The effect retained a generation, not an address. Begin the final
/// release here and finish model and unit teardown outside this borrow.
fn release(world: &mut crate::World, id: UnitId) -> Option<FinalRelease> {
    FinalRelease::from_step(UnitStep::retained(world, id))
}

/// Keep the queue and the target transform in one snapshot. Only damage
/// notification and last-holder teardown can reenter the simulation.
fn prepare(world: &mut crate::World, update: &mut EffectUpdate) -> Option<Pending> {
    loop {
        let projectiles = world.offline_projectiles.as_mut()?;
        match update.advance(&mut projectiles.store)? {
            EffectAction::UpdateGoals => {}
            EffectAction::AreaIcon(_) => {
                if let super::IconResolution::Retires(Some(pending)) = update.resolve_icon(world) {
                    pending.consume(world);
                }
            }
            EffectAction::Step(key, tick) => {
                let held = projectiles.holders.get_mut(&key).expect("indexed effect");
                if let Some(mut lifetime) = held.binding.attachment.take() {
                    let (unit, handle, graphic) = (held.attachment, held.handle, held.graphic.id);
                    let expired = lifetime.expired(world, unit, graphic, tick);
                    let held = world.offline_projectiles.as_mut()?.holders.get_mut(&key).expect("indexed effect");
                    held.binding.attachment = Some(lifetime);
                    update.complete(expired.then_some(handle));
                    continue;
                }
                if let Some(child) = tick.linked_impact {
                    if let Some(at) = child.position_in(world) {
                        world.emit_effect(EffectRequest {
                            graphic_effect: child.graphic.handle() as u64,
                            place: EffectPlace::Placed { at },
                        });
                    }
                }
                if let Some(draw) = update
                    .complete(None)
                    .and_then(|id| world.units().get(id))
                    .and_then(|unit| crate::units::cls_status::Recoil::prepare(world, unit))
                {
                    if let Err(pending) = draw.try_apply(world) {
                        return Some(Pending::Draw(pending));
                    }
                }
            }
            EffectAction::Release(key) => {
                let Some(held) = projectiles.release(key) else { continue };
                if let Some(id) = held.target {
                    if let Some(last) = release(world, id) {
                        return Some(Pending::Destroy { last, tail: Some((held.graphic, held.attachment)) });
                    }
                }
                drop(held.graphic);
                if let Some(last) = release(world, held.attachment) {
                    return Some(Pending::Destroy { last, tail: None });
                }
            }
        }
    }
}

pub(crate) fn update(owner: &dyn GameWorld, tick: EffectTick, sim_world: &mut crate::World) {
    let mut update = EffectUpdate::new(tick);
    let mut roll: Option<crate::units::cls_status::DamageRoll> = None;
    let mut attachment = None;
    while let Some(action) = (|world: &mut crate::World| {
        if let Some(roll) = roll.take() {
            if !roll.apply_in(world) {
                return None;
            }
        }
        if let Some(id) = attachment.take() {
            if let Some(last) = release(world, id) {
                return Some(Pending::Destroy { last, tail: None });
            }
        }
        prepare(world, &mut update)
    })(sim_world)
    {
        match action {
            Pending::Draw(recoil) => {
                let Some(drawn) = recoil.finish(owner, sim_world) else { return };
                roll = Some(drawn);
            }
            Pending::Destroy { last, tail } => {
                last.finish(owner, sim_world);
                if let Some((graphic, next)) = tail {
                    drop(graphic);
                    attachment = Some(next);
                }
            }
        }
    }
}
