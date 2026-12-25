//! What a cast shows to the player: sounds, and the orders that are watched.

use super::*;

/// Presentation requests for a live cast. Presentation can own its audio
/// nodes but never decides whether a cast is active or a buff is applied.
#[derive(Debug, PartialEq)]
pub enum OrderMedia {
    StartSound {
        handle: CastHandle,
    },
    PlayAtTarget {
        handle: CastHandle,
    },
    QuakeSound {
        handle: CastHandle,
        volume: f32,
    },
    /// Shake contains the sampled angle and the amplitude before camera attenuation.
    QuakeCamera {
        handle: CastHandle,
        volume: f32,
        minimum: f32,
        falloff: f32,
        shake: Option<[f32; 2]>,
    },
    StartAt {
        handle: CastHandle,
        at: Ge3DPoint,
    },
    UpdateSound {
        handle: CastHandle,
        secondary: bool,
    },
    StartSecondary {
        handle: CastHandle,
    },
    UpdateSecondary {
        handle: CastHandle,
    },
    PlaySecondary {
        handle: CastHandle,
    },
    StopPrimary {
        handle: CastHandle,
    },
    StopSounds {
        handle: CastHandle,
    },
    ReleaseSounds {
        handle: CastHandle,
    },
    WarpSound {
        handle: CastHandle,
        departing: bool,
    },
    UpdateWarpSounds {
        handle: CastHandle,
    },
}

/// Synchronous capture points. A handle is valid only for the duration of
/// delivery, so these observations must never enter a standalone output queue.
#[derive(Debug, PartialEq)]
pub enum OrderObservation {
    Begin { handle: CastHandle },
    Started { handle: CastHandle, started: bool },
    Saved { handle: CastHandle, slot: u32 },
    Updating { handle: CastHandle, elapsed: f32 },
    SpecialAttack(u32),
    SpecialLocation,
    Morale,
    StartPoint(Ge3DPoint),
    TeleportHold,
    TeleportJump,
    BombMark,
    BombDisable,
    ApplyEffect,
    PlacedEffect { effect: u32, at: Ge3DPoint },
    CreateHelper(i32),
    HelperUpdate { id: i32, present: bool },
    ContagionBegin { helper: super::super::contagion_store::ContagionSnapshot, elapsed: f32 },
    ContagionEnd(super::super::contagion_store::ContagionSnapshot),
    DestroyEffect(u32),
    LaunchMeteor,
    RandomGenerate(f32),
    RandomRange(f32),
    CreateVolcano(i32),
    CreateStorm(bool),
    Strike(u32),
    UnitsNear(u32),
    Immune(u32),
    TakeHit { unit: u32, damage: i32, player: u32, mode: i32 },
    Cracks,
    WarpTint,
    WarpDepart,
    WarpReturn,
    WarpBlink,
    Updated { handle: CastHandle, result: i32 },
    Aged { handle: CastHandle, slot: u32, before: f32 },
    Stopping { handle: CastHandle },
    Stopped { handle: CastHandle },
}

impl super::super::calamity_orders::OrderPhase {
    pub(super) fn prepare_for(
        self,
        world: &crate::World,
        links: &EeCalamityLinks,
    ) -> super::super::calamity_orders::PreparedOrder {
        let at = links.target_location;
        let actors = [links.caster_unit, links.target_unit];
        self.prepare(world, actors, [at.x, at.y, at.z])
    }
}

/// An already committed special order or a rejected cast. The observer
/// cannot register or remove a cast.
#[derive(Debug, PartialEq)]
pub struct CastObservation {
    pub(super) start: CalamityStart,
    pub(super) active: Option<(CastHandle, u32)>,
}

impl CastObservation {
    pub fn active(&self, world: &crate::World) -> Option<(CastHandle, u32)> {
        let (_, class, _) = self.start.request(&world.calamity_classes)?;
        let (handle, slot) = self.active?;
        let (current, _, _, links) = world.active_casts.order(slot as usize)?;
        (current == handle && links.class == class).then_some((handle, slot))
    }
    pub fn record_start(&self, world: &crate::World, fields: &EeCalamityFields) {
        if let Some((row, _, _)) = self.start.request(&world.calamity_classes) {
            world.shared.environment.calamities.record_start(
                self.start.classes[usize::from(row.raw())].as_ref().unwrap(),
                fields,
                true,
            );
        }
    }
    pub fn finish(self, world: &crate::World) {
        self.start.finish(world);
    }
}
