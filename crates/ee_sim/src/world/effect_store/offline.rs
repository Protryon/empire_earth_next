//! Standalone projectile references. The same EffectUpdate that drives live
//! records owns deadlines, cancellation, newest-first order and settlement.
//! The two releases correspond to the effect's index and list references.
#[path = "projectile_checkpoint.rs"]
mod checkpoint;

use super::{tracer::Projectile, EffectAction, EffectKey, EffectStore, EffectTick, EffectUpdate};
use crate::ids::UnitId;
use crate::world::{
    effects::{EffectHandle, EffectPlace, EffectRequest},
    game_hooks::GameWorld,
    graphic_effects::GraphicEffects,
    outputs::{Output, UnitSwap},
    unit::Units,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug)]
struct Graphic {
    table: Arc<GraphicEffects>,
    handle: usize,
}

impl Drop for Graphic {
    fn drop(&mut self) {
        self.table.release(self.handle);
    }
}

#[derive(Debug)]
struct Holders {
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
    /// Camera and scenario replacement have finished. The swap queue
    /// still owns both units, so no last release can occur here.
    pub(crate) fn swap(&mut self, units: &mut Units, pair: UnitSwap) {
        let mut key = self.store.head();
        while key != 0 {
            let held = self.holders.get_mut(&key).expect("indexed projectile");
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
            self.store.rebind_projectile(key, Some(held.attachment), held.target);
            key = self.store.next(key);
        }
    }

    fn release(&mut self, key: EffectKey) -> Option<Holders> {
        let held = self.holders.get_mut(&key).expect("held projectile");
        if !held.released_once {
            held.released_once = true;
            return None;
        }
        self.holders.remove(&key)
    }
}

impl crate::World {
    /// Pending setup commands precede the first server step. Leave their
    /// presentation outputs intact and never scan them again on an idle step.
    pub fn start_offline_projectiles(&mut self) {
        if self.offline_projectiles.is_some() {
            return;
        }
        let store = EffectStore { handles: self.shared.effect_handles.clone(), ..Default::default() };
        self.offline_projectiles = Some(Box::new(Projectiles { store, ..Default::default() }));
        for i in 0..self.outputs.len() {
            match self.outputs[i] {
                Output::Effect { request, reserved } => self.launch_offline(request, reserved),
                Output::DestroyEffect(handle) => self.cancel_offline(handle),
                _ => {}
            }
        }
    }

    pub(crate) fn launch_offline(&mut self, request: EffectRequest<'static>, reserved: Option<EffectHandle>) {
        if self.offline_projectiles.is_none()
            || !matches!(request.place, EffectPlace::BetweenUnits { .. } | EffectPlace::UnitToPoint { .. })
        {
            return;
        }
        let time = self.shared.clock.saved().mGameTime;
        let Some(projectile) = Projectile::from_request(self, request, time) else { return };
        let (attachment, target) = match request.place {
            EffectPlace::BetweenUnits { from, to } if projectile.is_beam() => (from, Some(to)),
            EffectPlace::BetweenUnits { to, .. } => (to, None),
            EffectPlace::UnitToPoint { unit, .. } => (unit, None),
            _ => unreachable!(),
        };
        let table = self.shared.graphic_effects.clone();
        let mut retain = |handle| {
            let id = self.units().id_of_handle(handle).expect("admitted unit");
            self.units_mut().add_holder(id).expect("held generation");
            id
        };
        let attachment = retain(attachment);
        let graphic = Graphic { table, handle: request.graphic_effect as usize };
        graphic.table.retain(graphic.handle);
        let target = target.map(retain);
        let session = self.offline_projectiles.as_mut().unwrap();
        session.next = session.next.checked_add(1).expect("projectile key space exhausted");
        let key = session.next;
        session.holders.insert(key, Holders { attachment, target, graphic, released_once: false });
        session.store.admit(key, reserved.is_none(), reserved.unwrap_or_default().0, Some(projectile));
    }

    pub(crate) fn cancel_offline(&mut self, handle: EffectHandle) {
        if let Some(session) = &mut self.offline_projectiles {
            session.store.queue_destroy(handle.0);
        }
    }
}

pub(crate) fn update(owner: &dyn GameWorld, elapsed: f32) {
    let mut update = EffectUpdate::new(EffectTick { tick_time: elapsed, ..Default::default() });
    while let Some(action) = owner.update(|w| update.advance(&mut w.offline_projectiles.as_mut()?.store)) {
        match action {
            EffectAction::UpdateGoals => {}
            EffectAction::Step(_, tick) => {
                if let Some(child) = tick.linked_impact {
                    if let Some(at) = child.position(owner) {
                        owner.update(|w| {
                            w.emit_effect(EffectRequest {
                                graphic_effect: child.graphic,
                                place: EffectPlace::Placed { at },
                            })
                        });
                    }
                }
                update.finish_step(owner, None);
            }
            EffectAction::Release(key) => {
                let Some(held) = owner.update(|w| w.offline_projectiles.as_mut()?.release(key)) else { continue };
                let release = |id| {
                    if let Some(handle) = owner.inspect(|w| w.units().handle_of(id)) {
                        owner.release_effect_unit(handle, Some(id));
                    }
                };
                // Derived beam destructor, then base graphic and attachment.
                if let Some(id) = held.target {
                    release(id);
                }
                drop(held.graphic);
                release(held.attachment);
            }
        }
    }
}
