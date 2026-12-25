//! A tick of the casts.

use super::*;

/// Walk the live list in insertion order. A class update can add another
/// instance and retiring one shifts the next instance into the same slot.
pub struct CalamityTick {
    pub(super) started: bool,
    pub(super) db: Arc<Calamities>,
    pub(super) slot: usize,
    pub(super) elapsed: f32,
}

pub(super) struct ActiveCast<'a> {
    tick: &'a mut CalamityTick,
    kind: Calamity,
    pub handle: CastHandle,
}

#[must_use]
pub(super) struct Retirement<'a> {
    pub(super) handle: CastHandle,
    pub(super) tick: &'a mut CalamityTick,
}

impl CalamityTick {
    pub fn begin(db: &Arc<Calamities>, elapsed: f32) -> Self {
        Self { db: db.clone(), slot: 0, elapsed, started: false }
    }

    /// Consume the entire list, including casts appended during this tick.
    #[cfg(not(test))]
    pub fn advance(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        while let Some(next) = self.sweep(owner, sim_world) {
            let snapshot = match next {
                unit_tick::Next::Unit(completed) => {
                    self.finish_order(owner, completed, sim_world);
                    continue;
                }
                unit_tick::Next::Outside(snapshot) => snapshot,
            };
            let (handle, kind, mut fields, links) = snapshot;
            let slot = self.slot;
            let elapsed = self.elapsed;
            let capture = self.db.recording.active();
            let before = fields.time_alive;
            if capture {
                OrderObservation::Updating { handle, elapsed }.emit(owner, sim_world);
            }
            let disaster = DISASTERS.contains(&kind);
            let class = (capture || disaster)
                .then(|| sim_world.calamity_classes.class(ClassKey::Handle(links.class)).expect("live order class"));
            let lifetime = class.as_ref().map_or(0., |c| c.lifetime);
            let result = if disaster {
                let mut step = self.db.disaster_step(owner, class.as_ref().expect("disaster class"), slot, snapshot);
                let result = match kind {
                    Calamity::kCalamityEarthquake => {
                        super::super::calamity_quake::update(&mut step, elapsed, sim_world)
                    }
                    Calamity::kCalamityHurricane => {
                        super::super::calamity_hurricane::update(&mut step, elapsed, sim_world)
                    }
                    _ => super::super::calamity_disaster::update(&mut step, elapsed, sim_world),
                };
                step.commit(sim_world);
                fields = step.fields;
                result
            } else {
                assert_eq!(kind, Calamity::kCalamityConscription);
                7
            };
            self.finish_order(
                owner,
                unit_tick::Completed { handle, kind, before, capture, fields, lifetime, result },
                sim_world,
            );
        }
    }

    #[cfg(not(test))]
    fn finish_order(&mut self, owner: &dyn GameWorld, completed: unit_tick::Completed, sim_world: &mut crate::World) {
        let unit_tick::Completed { handle, kind, before, capture, fields, lifetime, result } = completed;
        let slot = self.slot;
        if capture {
            OrderObservation::Updated { handle, result }.emit(owner, sim_world);
        }
        // Updating an order can append casts, but only retirement removes
        // one. The completed snapshot carries the kind even after a run
        // of quiet unit spells advanced the cursor within a single edit.
        let active = ActiveCast { tick: self, handle, kind };
        let retire = active.updated(before, &fields, lifetime, result);
        if capture {
            OrderObservation::Aged { handle, slot: slot as u32, before }.emit(owner, sim_world);
        }
        let Some(retire) = retire else { return };
        retire.release(owner, sim_world);
    }

    pub(super) fn current(&mut self, casts: &ActiveCasts) -> Option<ActiveCast<'_>> {
        let (handle, kind) = casts.active.get(self.slot).map(|r| (r.handle, r.kind))?;
        Some(ActiveCast { tick: self, kind, handle })
    }
}

impl<'a> ActiveCast<'a> {
    #[cfg(test)]
    pub(super) fn slot(&self) -> u32 {
        self.tick.slot as u32
    }

    /// Record the same post-update fields used by save capture. The stop
    /// phase must still see the active entry until destruction finishes.
    pub fn updated(self, before: f32, fields: &EeCalamityFields, lifetime: f32, status: i32) -> Option<Retirement<'a>> {
        let recording = &self.tick.db.recording;
        if recording.active() {
            let mut r = super::super::capture_rec::Bytes::default();
            r.i32((self.kind as i32).into())
                .u32(fields.player_number)
                .f32(before)
                .f32(self.tick.elapsed)
                .f32(fields.time_alive)
                .f32(lifetime)
                .i32(status.into());
            recording.commit(super::super::capture_rec::tag(b"CALU"), &r.0);
        }
        if status == 7 {
            Some(Retirement { tick: self.tick, handle: self.handle })
        } else {
            self.tick.slot += 1;
            None
        }
    }
}

impl Retirement<'_> {
    #[cfg(test)]
    pub(super) fn handle(&self) -> CastHandle {
        self.handle
    }

    #[cfg(test)]
    pub fn finish(self, owner: &dyn GameWorld) {
        owner.update(|world| {
            let slot = self.tick.slot;
            assert_eq!(world.active_casts.active_handle(slot), Some(self.handle));
            world.active_casts.remove_active(slot);
        });
    }
}
