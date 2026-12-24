//! An effect's record: what every effect has ([`EffectBase`]) and what only its kind has ([`EffectState`]). An
//! operation of a kind gets both as one [`EffectOf`] its own state, so no kind can reach another's.

use crate::gfx::effect_additive::{EeGfxEffectPass, EE_GFX_EFFECT_KIND_ADDITIVE_PASS};
use crate::gfx::effect_beam::EE_GFX_EFFECT_KIND_CITIZEN_BEAM;
use crate::gfx::effect_confirm::{EeGfxEffectConfirm, EE_GFX_EFFECT_KIND_COMMAND_CONFIRMATION};
use crate::gfx::effect_decal::EE_GFX_EFFECT_KIND_DECAL;
use crate::gfx::effect_farm::{EeGfxEffectFarm, EE_GFX_EFFECT_KIND_FARM};
use crate::gfx::effect_follow::EE_GFX_EFFECT_KIND_SHIELD;
use crate::gfx::effect_glow::{EeGfxEffectGlow, EE_GFX_EFFECT_KIND_LIGHT_GLOW};
use crate::gfx::effect_hurricane::EE_GFX_EFFECT_KIND_HURRICANE;
use crate::gfx::effect_icon::{EeGfxEffectIcon, EE_GFX_EFFECT_KIND_GOAL, EE_GFX_EFFECT_KIND_ICON};
use crate::gfx::effect_icons::EeGfxEffectMarching;
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_multi::EE_GFX_EFFECT_KIND_MULTI_EFFECT;
use crate::gfx::effect_nuclear::{
    EeGfxEffectBlast, EE_GFX_EFFECT_KIND_ENERGY_WAVE, EE_GFX_EFFECT_KIND_NUCLEAR_EXPLOSION,
};
use crate::gfx::effect_orbit::{self, EeGfxEffectOrbit, EE_GFX_EFFECT_KIND_DISEASE, EE_GFX_EFFECT_KIND_VIRUS};
use crate::gfx::effect_particles::{EeGfxEffectMarch, EE_GFX_EFFECT_KIND_EMITTER, EE_GFX_EFFECT_KIND_MARCHING_LINE};
use crate::gfx::effect_parts::is_parts;
use crate::gfx::effect_quake::{EeGfxEffectQuake, EE_GFX_EFFECT_KIND_EARTHQUAKE};
use crate::gfx::effect_shot::{is_shot, EeGfxEffectShot};
use crate::gfx::effect_smoke::is_smoke;
use crate::gfx::effect_sprite::{is_sprite, EeGfxEffectSprite};
use crate::gfx::effect_state::{
    identity, EeGfxEffectAged, EeGfxEffectAmbient, EeGfxEffectDamaged, EeGfxEffectEmitter, EeGfxEffectParticle,
    EeGfxEffectPlume, EeGfxEffectShield, EeGfxEffectSmoke, EE_GFX_EFFECT_KIND_BLAST_WAVE,
    EE_GFX_EFFECT_KIND_CIRCULAR_ICONS, EE_GFX_EFFECT_KIND_DAMAGED, EE_GFX_EFFECT_KIND_PARTICLE_2D,
    EE_GFX_EFFECT_KIND_PARTICLE_3D, EE_GFX_EFFECT_KIND_SCREEN_FLASH, EE_GFX_EFFECT_KIND_SHOCKWAVE,
    EE_GFX_EFFECT_KIND_SMOKE_PLUME, EE_GFX_EFFECT_KIND_SQUARE_ICONS, EE_GFX_EFFECT_KIND_TELEPORT,
    EE_GFX_EFFECT_KIND_TIME_WARP, EE_GFX_EFFECT_KIND_VELOCITY_PARTICLE, EE_GFX_EFFECT_KIND_WATER_RIPPLE,
    EE_GFX_EFFECT_KIND_WATER_SPLASH,
};
use crate::gfx::effect_storm::EeGfxEffectStorm;
use crate::gfx::effect_tracer::{EeGfxEffectTracer, TracerDraw, EE_GFX_EFFECT_KIND_TRACER_BEAM};
use crate::gfx::effect_trail::is_trail;
use crate::gfx::effect_vent::{EeGfxEffectVent, EE_GFX_EFFECT_KIND_DAMAGE_VENT};
use crate::gfx::effect_volcano::{EeGfxEffectVolcano, EE_GFX_EFFECT_KIND_VOLCANO};
use crate::gfx::effect_vortex::EE_GFX_EFFECT_KIND_VORTEX;
use crate::gfx::effect_wall::{EeGfxEffectWall, EE_GFX_EFFECT_KIND_ENERGY_WALL};
use crate::gfx::effect_weather::is_weather;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;

/// Render placement can depend on queue frequency (particles) or viewer selection
/// (marching icons). Neither may change the effect's saved coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct DisplayPlacement {
    pub position: Ge3DPoint,
    pub region: (i32, i32),
}

/// What every effect has: `EEEffect`'s, `EEEffect3D`'s and `EEEffect2D`'s state.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectBase {
    /// The originating map's region table. Rebound on load, never serialized.
    pub(crate) region_table: Option<ee_sim::world::map::EffectRegionsId>,
    /// `mKind`
    pub kind: EffectKind,
    /// `mHandle` (saved)
    pub handle: u32,
    /// `mPlayer` (the local-only test; not saved)
    pub player: i32,
    /// `mTileX` / `mTileY`: the effect region it is in (-1: none; saved)
    pub tile_x: i32,
    pub tile_y: i32,
    /// `mKeepsUnit` (saved)
    pub keeps_unit: bool,
    /// `mIsLocalOnly`
    pub local_only: bool,
    /// `mIsSaved`
    pub saved: bool,
    /// `EEEffect3D::mTransformation` (saved)
    pub transformation: GeTransformation,
    /// `EEEffect3D::mBoundingRadius` and `EEEffect2D::mBoundingRadius` (saved)
    pub bounding_radius: f32,
    /// `EEEffect2D::mPosition` (saved)
    pub position: Ge3DPoint,
    /// Where it is shown, once that can differ from where it is.
    pub(super) shown: Option<DisplayPlacement>,
    /// On a tile the player does not see, the last base queue found the unit it stands on remembered there (the energy
    /// wall's `mSeen`: it then restarts its texture).
    pub(super) remembered: bool,
}

impl EffectBase {
    /// `Init`'s values (no handle, on no tile, everyone's, saved), the identity, no position.
    pub fn new(kind: EffectKind) -> EffectBase {
        EffectBase {
            region_table: None,
            kind,
            handle: 0,
            player: 0,
            tile_x: -1,
            tile_y: -1,
            keeps_unit: false,
            local_only: false,
            saved: true,
            transformation: identity(),
            bounding_radius: 0.0,
            position: Ge3DPoint::default(),
            shown: None,
            remembered: false,
        }
    }

    /// `EEEffect::Init`'s part (the C++ clears the unit and graphic effect pointers).
    pub fn init(&mut self) {
        self.shown = None;
        self.handle = 0;
        self.tile_x = -1;
        self.tile_y = -1;
        self.player = 0;
        self.keeps_unit = false;
        self.saved = true;
        self.local_only = false;
    }

    /// Visual variation is local to a queued effect at one game time.
    /// Repainting, skipping or reordering frames cannot advance either saved stream.
    pub(super) fn frame_random(&self, game_time: u32) -> ee_base::random::URandom {
        let seed = game_time.wrapping_mul(0x9e37_79b9) ^ self.handle.wrapping_mul(0x85eb_ca6b);
        ee_base::random::URandom::new(seed)
    }

    /// `MoveToPoint` / `MoveToTransformation`'s region: the region under (x, y) for regions of `size` tiles; whether
    /// it differs from the one the effect is in (the C++ then leaves the old region's list, `set_region`s and joins
    /// the new one).
    pub fn region_of(x: f32, y: f32, size: i32) -> (i32, i32) {
        let rx = um::floor(x);
        let ry = um::floor(y);
        (rx.wrapping_div(size), ry.wrapping_div(size))
    }

    /// Shown at `position` from now on, in the region it is in until its first move.
    pub(super) fn show_at(&mut self, position: Ge3DPoint) {
        let region = (self.tile_x, self.tile_y);
        self.shown.get_or_insert(DisplayPlacement { position, region }).position = position;
    }

    pub(super) fn display_position(&self, origin: Ge3DPoint) -> Ge3DPoint {
        self.shown.map_or(origin, |v| v.position)
    }

    pub(super) fn display_region(&self) -> (i32, i32) {
        self.shown.map_or((self.tile_x, self.tile_y), |v| v.region)
    }

    pub(super) fn set_display_region(&mut self, region: (i32, i32)) {
        match &mut self.shown {
            Some(shown) => shown.region = region,
            None => (self.tile_x, self.tile_y) = region,
        }
    }
}

/// The blast wave's and the shield's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FollowState {
    pub aged: EeGfxEffectAged,
    pub shield: EeGfxEffectShield,
}

/// The 3D projectile's, the disease's and the virus's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrbitState {
    pub aged: EeGfxEffectAged,
    pub orbit: EeGfxEffectOrbit,
    pub shot: EeGfxEffectShot,
}

/// The hurricane's: `mAge` (saved), its place for the draw, its animation and orbitals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HurricaneState {
    pub age: f32,
    pub location: Ge3DPoint,
    pub orbit: EeGfxEffectOrbit,
}

/// The nuclear explosion's and the energy wave's (its `mAge` saved).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlastState {
    pub age: f32,
    pub blast: EeGfxEffectBlast,
}

/// The 3D icon's and the goal's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IconState {
    pub icon: EeGfxEffectIcon,
    pub orbit: EeGfxEffectOrbit,
}

/// The tracer beam's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TracerState {
    pub tracer: EeGfxEffectTracer,
    pub draw: TracerDraw,
}

/// A pooled particle's: the queue integrates motion from the previous visible position, and only where the effect is
/// shown follows it. The saved origin and velocity stay as they would in a session with no rendered frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParticleState {
    pub particle: EeGfxEffectParticle,
    /// The motion shown. Created on first display: queue frequency cannot affect saves or expiration.
    pub(super) view: Option<Box<EeGfxEffectParticle>>,
}

/// The smoke puff's and the velocity particle's, with the age and point the draw reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlumeState {
    pub plume: EeGfxEffectPlume,
    pub draw_age: f32,
    pub draw_position: Ge3DPoint,
}

/// The vortex's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VortexState {
    pub sprite: EeGfxEffectSprite,
    pub orbit: EeGfxEffectOrbit,
}

/// A kind's own state. The variant is the family that runs the kind (`effect_rising::effect3d`, `effect_2d::effect2d`).
#[derive(Clone, Debug, PartialEq)]
pub enum EffectState {
    /// a kind no class runs
    None,
    Volcano(EeGfxEffectVolcano),
    /// rain and snow
    Storm(EeGfxEffectStorm),
    /// the teleport and the time warp
    Rising(EeGfxEffectAged),
    Follow(FollowState),
    /// the pulse cannon ball, the tracers and the shells
    Shot(EeGfxEffectShot),
    /// the citizen beam
    Beam(EeGfxEffectShot),
    /// the water splash and the screen flash
    Aged(EeGfxEffectAged),
    Additive(EeGfxEffectPass),
    Orbit(OrbitState),
    Hurricane(HurricaneState),
    Blast(BlastState),
    /// the multi-effect: it only makes others
    Multi(()),
    Wall(EeGfxEffectWall),
    Vent(EeGfxEffectVent),
    Icon(IconState),
    Tracer(TracerState),
    Farm(EeGfxEffectFarm),
    Quake(EeGfxEffectQuake),
    /// the smoke generators
    Smoke(EeGfxEffectSmoke),
    Particle3d(ParticleState),
    Emitter(EeGfxEffectEmitter),
    March(EeGfxEffectMarch),
    Confirm(EeGfxEffectConfirm),
    Damaged(EeGfxEffectDamaged),
    Shockwave(EeGfxEffectAged),
    /// the exhaust trail, the explosion, the fire and the smoke muzzle blast
    Parts(EeGfxEffectSprite),
    /// the smoke puff and the velocity particle
    Plume(PlumeState),
    /// the winter breath and the 2D projectile
    Trail(EeGfxEffectSprite),
    Vortex(VortexState),
    /// the marching icons
    Marching(EeGfxEffectMarching),
    Glow(EeGfxEffectGlow),
    /// the battlefield decal
    Decal(EeGfxEffectAmbient),
    Particle2d(ParticleState),
    /// the water ripple
    Ripple(EeGfxEffectAged),
    /// the impacts, the muzzle flash, the lightning, the plasma pulse, the pulse wave and the fire trail
    Sprite(EeGfxEffectSprite),
}

impl EffectState {
    /// A new effect's of `kind`.
    pub fn new(kind: EffectKind) -> EffectState {
        match kind {
            EE_GFX_EFFECT_KIND_VOLCANO => EffectState::Volcano(Default::default()),
            k if is_weather(k) => EffectState::Storm(Default::default()),
            EE_GFX_EFFECT_KIND_TELEPORT | EE_GFX_EFFECT_KIND_TIME_WARP => EffectState::Rising(Default::default()),
            EE_GFX_EFFECT_KIND_BLAST_WAVE | EE_GFX_EFFECT_KIND_SHIELD => EffectState::Follow(Default::default()),
            k if is_shot(k) => EffectState::Shot(Default::default()),
            EE_GFX_EFFECT_KIND_CITIZEN_BEAM => EffectState::Beam(Default::default()),
            EE_GFX_EFFECT_KIND_WATER_SPLASH | EE_GFX_EFFECT_KIND_SCREEN_FLASH => EffectState::Aged(Default::default()),
            EE_GFX_EFFECT_KIND_ADDITIVE_PASS => EffectState::Additive(Default::default()),
            effect_orbit::EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE
            | EE_GFX_EFFECT_KIND_DISEASE
            | EE_GFX_EFFECT_KIND_VIRUS => EffectState::Orbit(Default::default()),
            EE_GFX_EFFECT_KIND_HURRICANE => EffectState::Hurricane(Default::default()),
            EE_GFX_EFFECT_KIND_NUCLEAR_EXPLOSION | EE_GFX_EFFECT_KIND_ENERGY_WAVE => {
                EffectState::Blast(Default::default())
            }
            EE_GFX_EFFECT_KIND_MULTI_EFFECT => EffectState::Multi(()),
            EE_GFX_EFFECT_KIND_ENERGY_WALL => EffectState::Wall(Default::default()),
            EE_GFX_EFFECT_KIND_DAMAGE_VENT => EffectState::Vent(Default::default()),
            EE_GFX_EFFECT_KIND_ICON | EE_GFX_EFFECT_KIND_GOAL => EffectState::Icon(Default::default()),
            EE_GFX_EFFECT_KIND_TRACER_BEAM => EffectState::Tracer(Default::default()),
            EE_GFX_EFFECT_KIND_FARM => EffectState::Farm(Default::default()),
            EE_GFX_EFFECT_KIND_EARTHQUAKE => EffectState::Quake(Default::default()),
            k if is_smoke(k) => EffectState::Smoke(Default::default()),
            EE_GFX_EFFECT_KIND_PARTICLE_3D => EffectState::Particle3d(Default::default()),
            EE_GFX_EFFECT_KIND_EMITTER => EffectState::Emitter(Default::default()),
            EE_GFX_EFFECT_KIND_MARCHING_LINE => EffectState::March(Default::default()),
            EE_GFX_EFFECT_KIND_COMMAND_CONFIRMATION => EffectState::Confirm(Default::default()),
            EE_GFX_EFFECT_KIND_DAMAGED => EffectState::Damaged(Default::default()),
            EE_GFX_EFFECT_KIND_SHOCKWAVE => EffectState::Shockwave(Default::default()),
            EE_GFX_EFFECT_KIND_SMOKE_PLUME | EE_GFX_EFFECT_KIND_VELOCITY_PARTICLE => {
                EffectState::Plume(Default::default())
            }
            k if is_parts(k) => EffectState::Parts(Default::default()),
            k if is_trail(k) => EffectState::Trail(Default::default()),
            EE_GFX_EFFECT_KIND_VORTEX => EffectState::Vortex(Default::default()),
            EE_GFX_EFFECT_KIND_SQUARE_ICONS | EE_GFX_EFFECT_KIND_CIRCULAR_ICONS => {
                EffectState::Marching(Default::default())
            }
            EE_GFX_EFFECT_KIND_LIGHT_GLOW => EffectState::Glow(Default::default()),
            EE_GFX_EFFECT_KIND_DECAL => EffectState::Decal(Default::default()),
            EE_GFX_EFFECT_KIND_PARTICLE_2D => EffectState::Particle2d(Default::default()),
            EE_GFX_EFFECT_KIND_WATER_RIPPLE => EffectState::Ripple(Default::default()),
            k if is_sprite(k) => EffectState::Sprite(Default::default()),
            _ => EffectState::None,
        }
    }
}

/// An effect with its kind's own state `S`, as the kind's operations have it.
#[derive(Debug)]
pub struct EffectOf<'a, S> {
    pub base: &'a mut EffectBase,
    pub own: &'a mut S,
}

/// An effect's plain state.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectRecord {
    pub base: EffectBase,
    pub own: EffectState,
}

impl EeGfxEffectRecord {
    /// A new effect's record of `kind`.
    pub fn new(kind: EffectKind) -> EeGfxEffectRecord {
        EeGfxEffectRecord { base: EffectBase::new(kind), own: EffectState::new(kind) }
    }

    /// The effect becomes one of `kind`, with a new effect's state of it.
    pub(super) fn set_kind(&mut self, kind: EffectKind) {
        self.base.kind = kind;
        self.own = EffectState::new(kind);
    }
}

/// A test's effect's own state, read (`own!(r, Shot).speed`) or written (`own_mut!(r, Shot).speed = 1.0`).
#[cfg(test)]
macro_rules! own {
    ($record:expr, $family:ident) => {
        match &$record.own {
            $crate::gfx::effect_record::EffectState::$family(own) => own,
            other => panic!("not a {}: {other:?}", stringify!($family)),
        }
    };
}
#[cfg(test)]
macro_rules! own_mut {
    ($record:expr, $family:ident) => {
        match &mut $record.own {
            $crate::gfx::effect_record::EffectState::$family(own) => own,
            other => panic!("not a {}: {other:?}", stringify!($family)),
        }
    };
}
/// A test's effect as its family's functions take it.
#[cfg(test)]
macro_rules! of {
    ($record:expr, $family:ident) => {
        &mut $crate::gfx::effect_record::EffectOf {
            base: &mut $record.base,
            own: $crate::gfx::effect_record::own_mut!($record, $family),
        }
    };
}
/// The same, only to be read.
#[cfg(test)]
macro_rules! seen {
    ($record:expr, $family:ident) => {
        &$crate::gfx::effect_record::EffectOf {
            base: &mut $record.base,
            own: $crate::gfx::effect_record::own_mut!($record, $family),
        }
    };
}
#[cfg(test)]
pub(crate) use {of, own, own_mut, seen};
