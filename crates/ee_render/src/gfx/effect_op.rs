//! What can happen to an effect, and what its family reads of the graphic effect and the tick while it does. The
//! effect's family decides what each operation means (`effect_live::effect`).

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_sim::ids::UnitHandle;

/// Where and on what an effect is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectStart {
    /// on a unit (the effect's own, but the multi-effect's, which keeps none); without one, where its state says
    OnUnit(Option<UnitHandle>),
    /// at a point
    At(Ge3DPoint),
    /// along a line (the 3D particle, the emitter and the velocity particle move along it)
    Along(Ge3DLine),
    /// at a transformation (the 2D water ripple)
    Placed(GeTransformation),
    /// between two units or from a unit to a point (the 2D muzzle blast and projectile)
    Between { from: Ge3DPoint, to: Ge3DPoint },
    /// at a unit's mouth (the winter breath)
    Breath(Breath),
}

/// What can happen to an effect. A family's `match` names every one, so a new one cannot be forgotten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectOp {
    Start(EffectStart),
    SetUp,
    /// after a load, once every unit and effect can be looked up again
    Repair,
    /// the ground under the farm changed: the area placed again, set up, the crops built if the farm is
    Rebuild,
    Step,
    /// chosen for a frame
    Queue,
}

/// What an effect is asked for: one of its operations, or its part of a save.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectTask {
    Op(EffectOp),
    Load,
    Save,
}

impl EffectOp {
    /// Whether the operation runs in the frame, with the graphics system held. Every other one is the simulation's and
    /// must not build a model or read the renderer's tables: a tick would wait for the frame being drawn.
    pub fn has_renderer(self) -> bool {
        self == EffectOp::Queue
    }
}

/// Where a winter breath starts: where the mouth is and what its unit is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breath {
    pub at: Ge3DPoint,
    /// the unit's scaled location
    pub location: GeTransformation,
    /// the point is one of the unit's mouth tag points
    pub tagged: bool,
    pub moving: bool,
}

/// What the effects read of their graphic effect and the tick, gathered by the caller for each call.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxGraphicFacts {
    pub icon: ee_sim::world::effect_store::IconFrame,
    pub projectile: Option<ee_sim::world::effect_store::tracer::ProjectileFrame>,
    /// `size`
    pub size: f32,
    pub param1: f32,
    pub param2: f32,
    pub param3: f32,
    pub param4: f32,
    pub param5: f32,
    pub param6: f32,
    pub flag1: bool,
    /// ms
    pub duration: u32,
    /// the graphic effect has its graphic object, and that object's alpha reference
    pub has_object: bool,
    pub alpha_ref: f32,
    /// `GetTickSeconds`, `GetTickTime`
    pub tick_seconds: f32,
    pub tick_time: f32,
    /// the effect has a unit, and its hit points
    pub has_unit: bool,
    pub unit_hit_points: i32,
    /// `int_param1` .. `int_param3`
    pub int_param1: i32,
    pub int_param2: i32,
    pub int_param3: i32,
    /// `(unsigned long)gPhysics->mGameTime`
    pub game_time_bits: u32,
    /// `start_size`
    pub start_size: f32,
    /// the graphic effect has its linked effect 1
    pub has_linked1: bool,
    /// the graphic effect has its linked effect 3
    pub has_linked3: bool,
    /// `gFreeCamera`
    pub free_camera: bool,
    /// `flag2`, `param7`, `param8`
    pub flag2: bool,
    pub param7: f32,
    pub param8: f32,
    /// `gPhysics->mSpeed` (the game speed)
    pub speed: f32,
    /// `param9` .. `param11`
    pub param9: f32,
    pub param10: f32,
    pub param11: f32,
    /// the effect has its graphic effect
    pub has_effect: bool,
    /// `time1`, `time2` (ms)
    pub time1: u32,
    pub time2: i32,
    /// `alpha` (the 2D smoke's opacity and trail spacing)
    pub alpha: f32,
    /// `gWorld.GetGameSpeed()` (the snow's fall)
    pub world_speed: f32,
    /// `ends_with_unit_or_duration`, `emit_position_spread`, `is_emit_flat` (the particle emitter's)
    pub ends_with_unit: bool,
    pub emit_spread: f32,
    pub emit_flat: bool,
}

impl EeGfxGraphicFacts {
    /// The alpha that a texel must have to be drawn: the graphic object's, 0 without one.
    pub fn alpha_reference(&self) -> f32 {
        if self.has_object {
            self.alpha_ref
        } else {
            0.0
        }
    }
}
