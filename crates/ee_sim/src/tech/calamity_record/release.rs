//! The end of casts: which ones go, and in which order their links are let go.

use super::*;

pub(super) enum ReleaseScope<'a> {
    Pending { handle: CastHandle },
    Keep(usize),
    Retire { slot: usize, handle: CastHandle },
    Replace { count: usize, restored: Option<&'a mut RepairedCasts> },
}

/// Both passes own the original range. An observer may append orders,
/// but the first reference cannot be released until the last Stop returns.
pub(super) struct ReleasePass {
    stops: std::ops::Range<usize>,
    pub(super) links: std::ops::Range<usize>,
    observed: Option<OrderSnapshot>,
    cloak: Option<(CastHandle, super::super::calamity_cloak::Stop)>,
}

pub(super) enum StopEvent {
    Cloak(super::super::calamity_cloak::Callback),
    Stopped(CastHandle),
    Observe(CastHandle),
    Dispatch { slot: usize, snapshot: OrderSnapshot, observe: bool },
}

impl ReleasePass {
    // Resolve a cloak with its slot, then continue directly to the next
    // stop or link release once the sound observer has seen the old flag.
    pub(super) fn advance_stop(&mut self, world: &mut crate::World, capture: bool) -> Option<StopEvent> {
        loop {
            if let Some((handle, mut stop)) = self.cloak.take() {
                if let Some(callback) = stop.advance(world) {
                    self.cloak = Some((handle, stop));
                    return Some(StopEvent::Cloak(callback));
                }
                if capture {
                    return Some(StopEvent::Stopped(handle));
                }
            }
            let next = self.next_stop(&world.active_casts, capture)?;
            if let StopEvent::Dispatch { snapshot: (handle, Calamity::kCalamityCloaking, _, links), .. } = next {
                self.cloak = Some((handle, super::super::calamity_cloak::Stop::new(links.caster_unit, handle)));
            } else {
                return Some(next);
            }
        }
    }

    pub(super) fn next_stop(&mut self, casts: &ActiveCasts, capture: bool) -> Option<StopEvent> {
        while !self.stops.is_empty() {
            let slot = self.stops.start;
            let observed = self.observed.take();
            let snapshot = observed.or_else(|| casts.order(slot))?;
            let (handle, kind, _, _) = snapshot;
            let observe = capture && observed.is_none();
            // These spells resample live data after Stopping. Retain the
            // original snapshot for the handle and class through reentry.
            if observe
                && (matches!(
                    kind,
                    Calamity::kCalamityTimeWarp
                        | Calamity::kCalamityLineOfSight
                        | Calamity::kCalamityCloaking
                        | Calamity::kCalamityTeleport
                ) || INFECTIONS.contains(&kind))
            {
                self.observed = Some(snapshot);
                return Some(StopEvent::Observe(handle));
            }
            self.stops.start += 1;
            // Special orders have no Stop action outside capture.
            if !observe
                && matches!(
                    kind,
                    Calamity::kCalamitySpecialAttack
                        | Calamity::kCalamitySpecialLocation
                        | Calamity::kCalamityConscription
                )
            {
                continue;
            }
            return Some(StopEvent::Dispatch { slot, snapshot, observe });
        }
        None
    }
}

impl ReleaseScope<'_> {
    pub(super) fn begin(&mut self, casts: &ActiveCasts) -> Option<ReleasePass> {
        let links = match self {
            Self::Pending { .. } => 0..1,
            Self::Keep(slot) | Self::Retire { slot, .. } => *slot..slot.checked_add(1)?,
            Self::Replace { count, .. } => {
                *count = casts.active_count();
                0..*count
            }
        };
        let stops = match self {
            Self::Pending { .. } | Self::Keep(_) => 0..0,
            Self::Retire { .. } | Self::Replace { .. } => links.clone(),
        };
        Some(ReleasePass { stops, links, observed: None, cloak: None })
    }

    pub(super) fn finish(&mut self, classes: &CalamityClasses, casts: &mut ActiveCasts) {
        match self {
            Self::Pending { handle } => drop(casts.unstage(*handle)),
            Self::Keep(_) => {}
            Self::Retire { slot, handle } => {
                assert_eq!(casts.active_handle(*slot), Some(*handle));
                casts.remove_active(*slot);
            }
            Self::Replace { count, restored } => {
                casts.active.drain(..*count);
                if let Some(records) = restored {
                    for record in records.0.iter_mut().filter_map(Option::take) {
                        let class =
                            classes.class(ClassKey::Handle(record.head.links.class)).expect("repaired calamity class");
                        casts.push(record, &class);
                    }
                }
            }
        }
    }
}

#[cfg(not(test))]
impl super::tick::Retirement<'_> {
    pub(super) fn release(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        assert!(self.tick.db.release(
            owner,
            ReleaseScope::Retire { slot: self.tick.slot, handle: self.handle },
            sim_world
        ));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TeleportStep {
    Hold,
    Jump,
}
