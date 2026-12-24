//! The teleport (kind 0x3f) and the time warp (kind 0x44) whole in Rust (`EEE3DTeleport`, `EEE3DTimeWarp`, deleted):
//! a model on a unit that rises or sinks over the effect's duration, launching the effect's two linked line effects
//! from the far end of its span when it is made, and drawn in pass 4 fully transparent with z writes (a depth-only
//! mask). The generic C++ class `EEE3DRust` holds the graphic object and answers the world (`EeGfxEffect3DHost`);
//! the draw goes through the rasterizer table (`raster.rs`). Their age is the aged record's, their step
//! `effect_state::timed_step`, their Load and Save `load_aged`/`save_aged`.
//!
//! The record is reached through its raw pointer field by field: the C++ reads it (the transformation, the radius)
//! during the host calls, so no Rust reference to it lives across one.

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_state::{OpResult, SaveVersion};
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_sim::ids::UnitHandle;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_additive::{additive, EeGfxUnitFrame};
use crate::gfx::effect_aged::aged;
use crate::gfx::effect_beam::{beam, load_beam, save_beam, EeGfxBeamUnit};
use crate::gfx::effect_common::EeGfxParticleGround;
use crate::gfx::effect_farm::{farm_effect, farm_file, EeGfxFarmUnit};
use crate::gfx::effect_follow::{follow, load_shield, save_shield, EE_GFX_EFFECT_KIND_SHIELD};
use crate::gfx::effect_hurricane::{hurricane, load_hurricane, save_hurricane};
use crate::gfx::effect_icon::{icon, load_icon, save_icon};
use crate::gfx::effect_multi::multi;
use crate::gfx::effect_nuclear::{blast, load_blast, save_blast, EeGfxUnitTile};
use crate::gfx::effect_orbit::{load_orbit, orbit, save_orbit, EeGfxAnimation, EeGfxOrbital};
use crate::gfx::effect_particles::{emitter, march, march_file, particle, particle_file, EeGfxEmitterUnit};
use crate::gfx::effect_quake::{quake, quake_file};
use crate::gfx::effect_record::{EffectState as S, FollowState};
use crate::gfx::effect_shot::{load_shot, save_shot, shot};
use crate::gfx::effect_smoke::{smoke, EeGfxSmokeUnit};
use crate::gfx::effect_state::EeGfxParticleTick;
use crate::gfx::effect_state::{
    identity, load_aged, load_emitter, load_smoke, save_aged, save_emitter, save_smoke, timed_step, EeGfxEffectAged,
    EeGfxEffectRecord, EeGfxTimedTick, EffectBase, EffectOf, EE_GFX_EFFECT_KIND_TIME_WARP,
};
use crate::gfx::effect_storm::EeGfxEffectStorm;
use crate::gfx::effect_tracer::{tracer, tracer_file, EeGfxTracerEnds};
use crate::gfx::effect_vent::{damage_vent, EeGfxFrames, EeGfxVentPoints, EeGfxVentUnit};
use crate::gfx::effect_views;
use crate::gfx::effect_volcano::{volcano, volcano_file, EeGfxVolcanoMesh};
use crate::gfx::effect_wall::{wall, wall_file};
use crate::gfx::effect_weather::{weather, weather_file};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture};
use crate::gfx::volcano::EeGfxVolcanoArea;
use crate::gfx::{effect_sound, effect_world};

/// The time warp starts this far below the unit when it rises.
const TIME_WARP_DROP: f32 = 0.2;

/// A marching line's end: the unit it starts at or the one it goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnd {
    From,
    To,
}

impl LineEnd {
    /// both ends, in the save's order
    pub const BOTH: [LineEnd; 2] = [LineEnd::From, LineEnd::To];
}

/// The winter breath's constructor's: where the mouth is and what its unit is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breath {
    pub at: Ge3DPoint,
    /// the unit's scaled location
    pub location: GeTransformation,
    /// the point is one of the unit's mouth tag points
    pub tagged: bool,
    pub moving: bool,
}

/// The calls of `EEE3DRust`'s virtuals. A constructor's carries where the effect is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EeGfxEffect3DOp {
    /// the constructor on a unit (the effect's own, but the multi-effect's, which keeps none)
    Create(Option<UnitHandle>),
    SetUp,
    Queue,
    DrawPass2,
    DrawPass3,
    DrawPass4,
    DrawPass5,
    DrawPass6,
    Step,
    /// the constructor at a point
    CreateAt(Ge3DPoint),
    /// `RepairPointers` after `EEEffect`'s
    Repair,
    /// `Load` and `Save` after `EEEffect3D`'s (`ee_gfx_effect3d_file`)
    Load,
    Save,
    /// the constructor along a line (the 3D particle, the emitter and the velocity particle move along it)
    CreateLine(Ge3DLine),
    /// the constructor at a transformation (the 2D water ripple's)
    CreateTransformation(GeTransformation),
    /// the constructor between two units or from a unit to a point (the 2D muzzle blast's and projectile's)
    CreateBetween {
        from: Ge3DPoint,
        to: Ge3DPoint,
    },
    /// the winter breath's constructor
    CreateBreath(Breath),
    /// the farm's rebuild on its unit (`EEE3DRust::ElevationChanged` after its rectangle test): the area placed again,
    /// set up, the crops built if the farm is
    Rebuild,
}

impl EeGfxEffect3DOp {
    /// Whether the operation is a draw pass (2..6): the one whose draw list reads the scene (`draw_list.rs`).
    pub fn draws(self) -> bool {
        matches!(
            self,
            EeGfxEffect3DOp::DrawPass2
                | EeGfxEffect3DOp::DrawPass3
                | EeGfxEffect3DOp::DrawPass4
                | EeGfxEffect3DOp::DrawPass5
                | EeGfxEffect3DOp::DrawPass6
        )
    }

    /// Whether the operation runs in the frame, with the graphics system held. Every other one is the simulation's and
    /// must not build a model or read the renderer's tables: a tick would wait for the frame being drawn.
    pub fn has_renderer(self) -> bool {
        self == EeGfxEffect3DOp::Queue || self.draws()
    }
}

/// What the effects read of their graphic effect and the tick, gathered by the C++ for each call.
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

/// The answers for a 3D kind: from the call, the effect's unit and the World.
pub struct EeGfxEffect3DHost<'a> {
    pub(super) world: &'a mut ee_sim::World,
    pub(super) call: &'a crate::gfx::effect_obj::EeGfxEffectAsk<'a>,
    /// The effect's unit, or zero if absent or awaiting pointer repair.
    pub unit: crate::gfx::effect_reads::EffectUnit<'a>,
}

/// The world as the effects ask it.
/// A drawing pass asks some of these through the queued effect's snapshot (effect_obj.rs `DrawQueuedHost`). An answer
/// it needs has a default only in the tests, so that a host of the game that lacks it does not compile.
pub trait Effect3DHost {
    #[cfg(not(test))]
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom>;
    #[cfg(test)]
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom> {
        panic!("test host has no effect sequence")
    }
    fn unit_position(&mut self) -> Ge3DPoint;
    fn model_height(&mut self) -> f32;
    /// `MoveToTransformation`: the effect's region under `at`
    fn move_to(&mut self, r: &mut EffectBase, at: Ge3DPoint);
    /// `MoveToTransformation(transformation)`: the region under the record's translation
    fn move_to_transformation(&mut self, r: &mut EffectBase) {
        let at = Ge3DPoint { x: r.transformation.x(), y: r.transformation.y(), z: r.transformation.z() };
        self.move_to(r, at);
    }
    fn create_line(&mut self, start: &Ge3DPoint, direction: &GeVector, linked: u32);
    fn base_queue(&mut self, r: &mut EffectBase) -> OpResult;
    fn queue(&mut self, index: u32);
    fn load_media(&mut self) -> Result<()>;
    /// Whether the graphic object's textures can be read. The first one to find that they cannot asks for the load.
    fn media_loaded(&mut self) -> bool {
        true
    }
    fn model(&mut self) -> EeGfxModel;
    fn texture(&mut self) -> EeGfxTexture;
    fn follow_unit(&mut self, r: &mut EffectBase);
    fn model_at(&mut self, index: u32) -> EeGfxModel;
    fn beam_start(&mut self) -> Ge3DPoint;
    fn beam_unit(&mut self) -> EeGfxBeamUnit;
    fn beam_hidden(&mut self) -> bool;
    fn place_linked(&mut self, point: &Ge3DPoint);
    /// the tests' hosts answer the unit's position
    fn complex_position(&mut self) -> Ge3DPoint {
        self.unit_position()
    }
    /// the tests' hosts that do not draw the additive pass answer nothing
    fn unit_model_media(&mut self) -> Result<()> {
        Ok(())
    }
    fn unit_scale(&mut self) -> f32 {
        0.0
    }
    fn unit_location(&mut self) -> GeTransformation {
        identity()
    }
    fn unit_model_radius(&mut self) -> f32 {
        0.0
    }
    fn unit_frame(&mut self) -> EeGfxUnitFrame {
        EeGfxUnitFrame::default()
    }
    #[cfg(not(test))]
    fn unit_model_at(&mut self, index: u32) -> EeGfxModel;
    #[cfg(test)]
    fn unit_model_at(&mut self, _index: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
    /// the tests' hosts that make no orbiting effect have no orbitals
    fn orbital_count(&mut self) -> u32 {
        0
    }
    fn orbital(&mut self, _index: u32) -> EeGfxOrbital {
        EeGfxOrbital { speed: 0.0, angle: 0.0 }
    }
    /// The loaded model of orbiting part `index`, which only a drawing asks for. Every host has to answer: a part
    /// without its model gets no texture and does not turn.
    fn orbital_model(&mut self, index: u32) -> EeGfxModel;
    fn animation(&mut self) -> EeGfxAnimation {
        EeGfxAnimation::default()
    }
    fn animation_sound(&mut self, _frame: u32, _changed: bool) {}
    /// the tests' hosts that make no hurricane spawn nothing
    fn spawn_count(&mut self) -> u32 {
        0
    }
    fn spawn_at(&mut self, _index: u32, _frame: u32) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn spawn(&mut self, _point: &Ge3DPoint) -> OpResult {
        Ok(())
    }
    /// the tests' hosts that draw no explosion or wave answer nothing
    #[cfg(not(test))]
    fn texture_at(&mut self, index: u32) -> EeGfxTexture;
    #[cfg(test)]
    fn texture_at(&mut self, _index: u32) -> EeGfxTexture {
        EeGfxTexture::NONE
    }
    fn unit_tile(&mut self) -> EeGfxUnitTile {
        EeGfxUnitTile::default()
    }
    fn terrain_z(&mut self, _x: f32, _y: f32) -> f32 {
        0.0
    }
    fn unit_hidden(&mut self) -> bool {
        false
    }
    fn space_tile(&mut self, _x: u32, _y: u32) -> bool {
        false
    }
    /// the tests' hosts that make no multi-effect make nothing
    fn create_linked(&mut self, _index: u32) {}
    /// the tests' hosts that make no energy wall stand on no gate and find no wall
    fn wall_gate_posts(&mut self) -> Option<(Ge3DPoint, Ge3DPoint)> {
        None
    }
    fn wall_piece(&mut self, _x: i32, _y: i32) -> Option<f32> {
        None
    }
    fn gate_open(&mut self) -> Option<f32> {
        None
    }
    fn player_color(&mut self) -> EeGfxColor {
        EeGfxColor::default()
    }
    /// the tests' hosts that make no damage vent have no vents
    fn vent_lists(&mut self) {}
    fn vent_unit(&mut self) -> EeGfxVentUnit {
        EeGfxVentUnit::default()
    }
    fn vent_count(&mut self) -> u32 {
        0
    }
    fn vent_offsets(&mut self, _tag: i32) -> (Ge3DPoint, Ge3DPoint) {
        (Ge3DPoint::default(), Ge3DPoint::default())
    }
    fn vent_points(&mut self, _tag: i32) -> EeGfxVentPoints {
        EeGfxVentPoints::default()
    }
    fn frames(&mut self, _index: u32) -> EeGfxFrames {
        EeGfxFrames::default()
    }
    fn unit_class_scale(&mut self) -> f32 {
        0.0
    }
    /// the tests' hosts that make no icon load nothing more and stand at the origin
    fn reload_media(&mut self) -> Result<()> {
        Ok(())
    }
    fn unit_raised_position(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn market_unbuilt(&mut self) -> bool {
        false
    }
    fn queue_screen(&mut self, _index: u32) {}
    /// the tests' hosts that make no tracer beam aim from the origin to the origin, without a target
    fn tracer_ends(&mut self, _weapon: u32, _target_point: Ge3DPoint) -> EeGfxTracerEnds {
        EeGfxTracerEnds::default()
    }
    fn tracer_saved_target(&mut self, _id: u32) {}
    fn tracer_target_id(&mut self) -> u32 {
        0xffff_ffff
    }
    /// the tests' hosts that make no volcano build nothing
    fn volcano_build(
        &mut self,
        _r: &mut EffectBase,
        _area: &mut EeGfxVolcanoArea,
        _mesh: &mut EeGfxVolcanoMesh,
    ) -> OpResult {
        Ok(())
    }
    fn farm_unit(&mut self) -> EeGfxFarmUnit {
        EeGfxFarmUnit::default()
    }
    fn farm_terrain(&mut self) -> &dyn crate::gfx::farm::FarmTerrain {
        &crate::gfx::effect_farm::FlatTerrain
    }
    fn farm_drop_site(&mut self) -> Option<(i32, i32)> {
        None
    }
    fn farm_set_variant(&mut self, _variant: i32) {}
    fn farm_loops(&mut self, _index: u32) -> bool {
        false
    }
    fn farm_doppelganger_any(&mut self) -> bool {
        false
    }
    fn farm_doppelganger(&mut self) -> Option<bool> {
        None
    }
    fn farm_opacity(&mut self, opacity: f32) -> f32 {
        opacity
    }
    fn with_farm<R>(
        &mut self,
        _f: impl FnOnce(
            &mut Option<Box<ee_sim::geom::farm::FarmGeometry>>,
            &ee_sim::world::game_hooks::EffectResources,
        ) -> R,
    ) -> R
    where
        Self: Sized,
    {
        unreachable!("farm operation requires a farm host")
    }
    fn install_farm(&mut self, _built: Option<ee_sim::world::unit::BuiltModel>) {}
    /// The farm's geometry gone, and its mesh from the unit.
    fn end_farm(&mut self) {}
    fn ground_point(&mut self, point: &Ge3DPoint) -> Ge3DPoint {
        *point
    }
    fn smoke_unit(&mut self, _kind: EffectKind) -> EeGfxSmokeUnit {
        EeGfxSmokeUnit::default()
    }
    fn smoke_tag_point(&mut self, _index: u32) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn smoke_place(&mut self, _point: &Ge3DPoint) -> OpResult {
        Ok(())
    }
    /// the weather storms' map (the tests' hosts that make no storm: no tile is on it)
    fn storm_is_water(&mut self, _x: i32, _y: i32) -> bool {
        false
    }
    fn storm_ground_z(&mut self, _x: i32, _y: i32) -> f32 {
        0.0
    }
    fn storm_ripple(&mut self, _x: f32, _y: f32) {}
    fn rain_sounds(&mut self, _r: &EffectOf<'_, EeGfxEffectStorm>, _start: bool, _rumble: i32) {}
    /// the particles' world (the tests' hosts that make none: the clock at 0, flat ground everywhere)
    fn particle_tick(&mut self, position: &Ge3DPoint) -> EeGfxParticleTick {
        EeGfxParticleTick { position: *position, ..Default::default() }
    }
    fn particle_ground(&mut self) -> EeGfxParticleGround<'_> {
        crate::gfx::effect_common::flat_ground()
    }
    fn effect_duration(&mut self) -> u32 {
        0
    }
    fn emitter_place(&mut self, _r: &mut EffectBase) {}
    fn emitter_unit(&mut self, _tag_point: u32) -> EeGfxEmitterUnit {
        EeGfxEmitterUnit::default()
    }
    fn emitter_sound(&mut self, _location: &Ge3DPoint, _first: bool) {}
    fn emitter_line(&mut self, _start: &Ge3DPoint, _direction: &Ge3DPoint) -> OpResult {
        Ok(())
    }
    fn effect_queue(&mut self, r: &mut EffectBase) -> OpResult {
        self.base_queue(r)
    }
    fn march_media(&mut self) {}
    fn march_ends(&mut self, from: &Ge3DPoint, to: &Ge3DPoint) -> [Ge3DPoint; 2] {
        [*from, *to]
    }
    fn march_set_unit(&mut self, _end: LineEnd, _id: u32) {}
    fn march_unit_id(&mut self, _end: LineEnd) -> Option<u32> {
        None
    }
}

impl<'a> EeGfxEffect3DHost<'a> {
    /// The Rust answers' view of the effect.
    fn ask(&self) -> crate::gfx::effect_reads::Ask<'a> {
        crate::gfx::effect_reads::Ask { head: &self.call.head, unit: self.unit }
    }
}

impl Effect3DHost for EeGfxEffect3DHost<'_> {
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom> {
        self.unit.token.session.effect_random.clone()
    }
    fn unit_position(&mut self) -> Ge3DPoint {
        self.ask().unit_position(self.world)
    }
    fn model_height(&mut self) -> f32 {
        self.ask().model_height()
    }
    fn move_to(&mut self, r: &mut EffectBase, at: Ge3DPoint) {
        crate::gfx::effect_obj::move_to_region(self.call.effect, r, at.x, at.y)
    }
    fn create_line(&mut self, start: &Ge3DPoint, direction: &GeVector, linked: u32) {
        crate::gfx::effect_obj::a_line(self.unit.token, self.call, start, direction, linked, self.world)
    }
    fn base_queue(&mut self, r: &mut EffectBase) -> OpResult {
        crate::gfx::effect_obj::a_base_queue_3d(self.unit.token, self.call, r, self.world)
    }
    fn queue(&mut self, index: u32) {
        crate::gfx::effect_obj::a_queue(self.unit.token, self.call, index)
    }
    fn load_media(&mut self) -> Result<()> {
        crate::gfx::effect_obj::a_media(self.unit.token, self.call, self.world)
    }
    fn media_loaded(&mut self) -> bool {
        self.ask().media_loaded()
    }
    fn model(&mut self) -> EeGfxModel {
        self.ask().model()
    }
    fn texture(&mut self) -> EeGfxTexture {
        self.ask().texture_at(0)
    }
    fn follow_unit(&mut self, r: &mut EffectBase) {
        let e = self.call.effect;
        self.ask().follow(r, |r, at| crate::gfx::effect_obj::move_to_region(e, r, at.x, at.y), self.world)
    }
    fn model_at(&mut self, index: u32) -> EeGfxModel {
        self.ask().model_at(index)
    }
    fn beam_start(&mut self) -> Ge3DPoint {
        self.ask().beam_start(self.world)
    }
    fn beam_unit(&mut self) -> EeGfxBeamUnit {
        self.ask().beam_unit(self.world)
    }
    fn beam_hidden(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::beam_hidden(v.world, v.source(), v.player()))
    }
    fn place_linked(&mut self, point: &Ge3DPoint) {
        crate::gfx::effect_obj::a_place_linked(self.unit.token, self.call, point, self.world)
    }
    fn complex_position(&mut self) -> Ge3DPoint {
        self.ask().complex_position(self.world)
    }
    fn unit_model_media(&mut self) -> Result<()> {
        crate::gfx::effect_obj::a_unit_model_media(self.call, self.world);
        Ok(())
    }
    fn unit_scale(&mut self) -> f32 {
        self.unit.with_views(self.world, |v| effect_views::unit_scale(v.source()))
    }
    fn unit_location(&mut self) -> GeTransformation {
        self.unit.with_views(self.world, |v| effect_views::unit_location(v.world, v.source()))
    }
    fn unit_model_radius(&mut self) -> f32 {
        self.ask().unit_model_radius()
    }
    fn unit_frame(&mut self) -> EeGfxUnitFrame {
        self.ask().unit_frame(self.world)
    }
    fn unit_model_at(&mut self, index: u32) -> EeGfxModel {
        self.ask().unit_model_at(index)
    }
    fn orbital_count(&mut self) -> u32 {
        self.ask().orbital_count()
    }
    fn orbital(&mut self, index: u32) -> EeGfxOrbital {
        self.ask().orbital(index)
    }
    fn orbital_model(&mut self, index: u32) -> EeGfxModel {
        self.ask().orbital_model(index)
    }
    fn animation(&mut self) -> EeGfxAnimation {
        self.ask().animation13()
    }
    fn animation_sound(&mut self, frame: u32, changed: bool) {
        effect_sound::animation(self.call, frame, changed, self.world)
    }
    fn spawn_count(&mut self) -> u32 {
        self.ask().spawn_count()
    }
    fn spawn_at(&mut self, index: u32, frame: u32) -> Ge3DPoint {
        self.ask().spawn_at(index, frame, self.world)
    }
    fn spawn(&mut self, point: &Ge3DPoint) -> OpResult {
        crate::gfx::effect_obj::a_spawn(self.unit.token, self.call, point, self.world)
    }
    fn texture_at(&mut self, index: u32) -> EeGfxTexture {
        self.ask().texture_at(index)
    }
    fn unit_tile(&mut self) -> EeGfxUnitTile {
        self.unit.with_views(self.world, |v| effect_views::unit_tile(v.world, v.source()))
    }
    fn terrain_z(&mut self, x: f32, y: f32) -> f32 {
        crate::gfx::effect_reads::terrain(self.world).mesh_z(x, y)
    }
    fn unit_hidden(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::unit_hidden(v.world, v.source(), v.player()))
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        crate::gfx::effect_reads::terrain(self.world).is_space_tile(x, y)
    }
    fn create_linked(&mut self, index: u32) {
        crate::gfx::effect_obj::a_create_linked(self.unit.token, self.call, index, self.world)
    }
    fn wall_gate_posts(&mut self) -> Option<(Ge3DPoint, Ge3DPoint)> {
        effect_world::wall_gate_posts(self.call, self.world)
    }
    fn wall_piece(&mut self, x: i32, y: i32) -> Option<f32> {
        effect_world::wall_piece(self.call, x, y, self.world)
    }
    fn gate_open(&mut self) -> Option<f32> {
        self.ask().gate_open(self.world)
    }
    fn player_color(&mut self) -> EeGfxColor {
        self.unit.with_views(self.world, |v| effect_views::player_color(v.world, v.source()))
    }
    fn vent_lists(&mut self) {
        // each answer looks the lists up again (the same lists while the call lasts)
    }
    fn vent_unit(&mut self) -> EeGfxVentUnit {
        self.unit.with_views(self.world, |v| effect_views::vent_unit(v.world, v.source()))
    }
    fn vent_count(&mut self) -> u32 {
        self.ask().vent_count(self.world)
    }
    fn vent_offsets(&mut self, tag: i32) -> (Ge3DPoint, Ge3DPoint) {
        self.ask().vent_offsets(tag, self.world)
    }
    fn vent_points(&mut self, tag: i32) -> EeGfxVentPoints {
        self.ask().vent_points(tag, self.world)
    }
    fn frames(&mut self, index: u32) -> EeGfxFrames {
        self.ask().frames(index)
    }
    fn unit_class_scale(&mut self) -> f32 {
        self.unit.with_views(self.world, |v| effect_views::unit_class_scale(v.world, v.source()))
    }
    fn reload_media(&mut self) -> Result<()> {
        crate::gfx::effect_obj::a_media(self.unit.token, self.call, self.world)
    }
    fn unit_raised_position(&mut self) -> Ge3DPoint {
        self.ask().unit_raised_position(self.world)
    }
    fn market_unbuilt(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::market_unbuilt(v.world, v.source()))
    }
    fn queue_screen(&mut self, index: u32) {
        crate::gfx::effect_obj::a_queue_screen(self.unit.token, self.call, index)
    }
    fn tracer_ends(&mut self, weapon: u32, target_point: Ge3DPoint) -> EeGfxTracerEnds {
        let impact = self.call.tick.and_then(|tick| tick.linked_impact);
        let (ends, at) = self.ask().tracer_ends(weapon, target_point, impact, self.world);
        self.call.impact_at.set(at);
        ends
    }
    fn tracer_saved_target(&mut self, id: u32) {
        crate::gfx::effect_obj::a_tracer_saved_target(self.call, id)
    }
    fn tracer_target_id(&mut self) -> u32 {
        self.ask().tracer_target_id(self.world)
    }
    fn volcano_build(
        &mut self,
        r: &mut EffectBase,
        area: &mut EeGfxVolcanoArea,
        mesh: &mut EeGfxVolcanoMesh,
    ) -> OpResult {
        crate::gfx::effect_volcano::shape_on_map(self.unit.token, self.call, (r, area), mesh, self.world)
    }
    fn farm_unit(&mut self) -> EeGfxFarmUnit {
        self.unit.with_views(self.world, |v| effect_views::farm_unit(v.world, v.source()))
    }
    fn farm_terrain(&mut self) -> &dyn crate::gfx::farm::FarmTerrain {
        crate::gfx::effect_reads::terrain(self.world)
    }
    fn farm_drop_site(&mut self) -> Option<(i32, i32)> {
        effect_world::farm_drop_site(self.call, self.world)
    }
    fn farm_set_variant(&mut self, variant: i32) {
        effect_world::farm_set_variant(self.call, variant, self.world)
    }
    fn farm_loops(&mut self, index: u32) -> bool {
        self.ask().loops(index)
    }
    fn farm_doppelganger_any(&mut self) -> bool {
        effect_world::farm_doppelganger_any(self.call, self.world)
    }
    fn farm_doppelganger(&mut self) -> Option<bool> {
        effect_world::farm_doppelganger(self.call, self.world)
    }
    fn farm_opacity(&mut self, opacity: f32) -> f32 {
        effect_world::farm_opacity(self.unit.token, self.call, opacity, self.world)
    }
    fn with_farm<R>(
        &mut self,
        f: impl FnOnce(&mut Option<Box<ee_sim::geom::farm::FarmGeometry>>, &ee_sim::world::game_hooks::EffectResources) -> R,
    ) -> R {
        f(&mut self.call.farm.borrow_mut(), self.unit.token.session)
    }
    fn install_farm(&mut self, built: Option<ee_sim::world::unit::BuiltModel>) {
        if let Some(unit) = self.unit.handle {
            ee_sim::geom::farm::install(self.call.owner, unit, built, self.world);
        }
    }
    fn end_farm(&mut self) {
        if let Some(farm) = self.call.farm.borrow_mut().take() {
            farm.end(self.unit.handle, self.world);
        }
    }
    fn ground_point(&mut self, point: &Ge3DPoint) -> Ge3DPoint {
        effect_world::ground(self.world, point)
    }
    fn smoke_unit(&mut self, kind: EffectKind) -> EeGfxSmokeUnit {
        self.ask().smoke_unit(kind, self.world)
    }
    fn smoke_tag_point(&mut self, index: u32) -> Ge3DPoint {
        self.ask().smoke_tag_point(index, self.world)
    }
    fn smoke_place(&mut self, point: &Ge3DPoint) -> OpResult {
        crate::gfx::effect_obj::a_spawn(self.unit.token, self.call, point, self.world)
    }
    fn storm_is_water(&mut self, x: i32, y: i32) -> bool {
        effect_world::is_water(self.world, x, y)
    }
    fn storm_ground_z(&mut self, x: i32, y: i32) -> f32 {
        crate::gfx::effect_reads::terrain(self.world).z(x as u32, y as u32)
    }
    fn storm_ripple(&mut self, x: f32, y: f32) {
        let token = self.unit.token;
        let ripple = token.session.graphic_effects.id(13);
        let _ = crate::gfx::effect_obj::place(token, ripple, Ge3DPoint::new(x, y, 0.0), self.world);
    }
    fn rain_sounds(&mut self, r: &EffectOf<'_, EeGfxEffectStorm>, start: bool, rumble: i32) {
        effect_sound::rain(self.call, r, start, rumble, self.world)
    }
    fn particle_tick(&mut self, position: &Ge3DPoint) -> EeGfxParticleTick {
        crate::gfx::effect_obj::particle_tick(self.unit.token, self.call, *position, self.world)
    }
    fn particle_ground(&mut self) -> EeGfxParticleGround<'_> {
        EeGfxParticleGround::Terrain(crate::gfx::effect_reads::terrain(self.world))
    }
    fn effect_duration(&mut self) -> u32 {
        self.ask().effect_duration()
    }
    fn emitter_place(&mut self, r: &mut EffectBase) {
        crate::gfx::effect_obj::a_emitter_place(self.unit.token, self.call, r, self.world)
    }
    fn emitter_unit(&mut self, tag_point: u32) -> EeGfxEmitterUnit {
        self.ask().emitter_unit(tag_point, self.world)
    }
    fn emitter_sound(&mut self, location: &Ge3DPoint, first: bool) {
        effect_sound::emitter(self.unit.token, self.call, location, first, self.world)
    }
    fn emitter_line(&mut self, start: &Ge3DPoint, direction: &Ge3DPoint) -> OpResult {
        crate::gfx::effect_obj::a_emitter_line(self.unit.token, self.call, start, direction, self.world)
    }
    fn effect_queue(&mut self, r: &mut EffectBase) -> OpResult {
        crate::gfx::effect_obj::a_effect_queue(self.unit.token, self.call, r, self.world)
    }
    fn march_media(&mut self) {
        crate::gfx::effect_obj::a_own_media(self.unit.token, self.call);
    }
    fn march_ends(&mut self, from: &Ge3DPoint, to: &Ge3DPoint) -> [Ge3DPoint; 2] {
        self.ask().march_ends(from, to, self.world)
    }
    fn march_set_unit(&mut self, end: LineEnd, id: u32) {
        crate::gfx::effect_obj::a_march_set_unit(self.call, end, id)
    }
    fn march_unit_id(&mut self, end: LineEnd) -> Option<u32> {
        self.ask().march_unit_id(end, self.world)
    }
}

/// One virtual of an `EEE3DRust` of the record's kind.
pub fn effect3d<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    l: &mut DrawList,
) -> OpResult {
    let EeGfxEffectRecord { base, own } = r;
    let kind = base.kind;
    let result = match own {
        S::Volcano(own) => volcano(op, &mut EffectOf { base, own }, g, h, l),
        S::Storm(own) => weather(op, &mut EffectOf { base, own }, g, h, l),
        S::Rising(own) => rising(op, &mut EffectOf { base, own }, g, h, l),
        S::Follow(own) => follow(op, &mut EffectOf { base, own }, g, h, l),
        S::Shot(own) => shot(op, &mut EffectOf { base, own }, g, h, l),
        S::Beam(own) => beam(op, &mut EffectOf { base, own }, g, h, l),
        S::Aged(own) => aged(op, &mut EffectOf { base, own }, g, h, l),
        S::Additive(own) => additive(op, &mut EffectOf { base, own }, g, h, l),
        S::Orbit(own) => orbit(op, &mut EffectOf { base, own }, g, h, l),
        S::Hurricane(own) => hurricane(op, &mut EffectOf { base, own }, g, h, l),
        S::Blast(own) => blast(op, &mut EffectOf { base, own }, g, h, l),
        S::Multi(own) => multi(op, &mut EffectOf { base, own }, g, h, l),
        S::Wall(own) => wall(op, &mut EffectOf { base, own }, g, h, l),
        S::Vent(own) => damage_vent(op, &mut EffectOf { base, own }, g, h, l),
        S::Icon(own) => icon(op, &mut EffectOf { base, own }, g, h, l),
        S::Tracer(own) => tracer(op, &mut EffectOf { base, own }, g, h, l),
        S::Farm(own) => farm_effect(op, &mut EffectOf { base, own }, g, h, l),
        S::Quake(own) => quake(op, &mut EffectOf { base, own }, g, h, l),
        S::Smoke(own) => smoke(op, &mut EffectOf { base, own }, g, h),
        S::Particle3d(own) => particle(op, &mut EffectOf { base, own }, g, h, l),
        S::Emitter(own) => emitter(op, &mut EffectOf { base, own }, g, h),
        S::March(own) => march(op, &mut EffectOf { base, own }, g, h, l),
        // the 2D kinds and those no class runs
        _ => Ok(()),
    };
    debug_assert!(op.has_renderer() || l.items().is_empty(), "effect {kind:?} built or drew in {op:?}");
    result
}

/// `Load` (`op` Load) or `Save` of an `EEE3DRust` after `EEEffect3D`'s, whose result is `base`; the file versions.
pub fn effect3d_file<H: Effect3DHost, F: FileIo>(
    op: EeGfxEffect3DOp,
    before: Result<()>,
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> Result<()> {
    let load = op == EeGfxEffect3DOp::Load;
    let EeGfxEffectRecord { base, own } = r;
    match own {
        S::Follow(own) if base.kind == EE_GFX_EFFECT_KIND_SHIELD => {
            // the base's and the media's results are ignored
            if load {
                let _ = h.load_media();
                load_shield(&mut EffectOf { base, own }, f, version)
            } else {
                save_shield(&EffectOf { base, own }, f)
            }
        }
        // the blast wave
        S::Follow(FollowState { aged: own, .. }) => {
            if load {
                // the base's result is ignored; the media's stops the load
                h.load_media()?;
                load_aged(&mut EffectOf { base, own }, f)
            } else {
                before?;
                save_aged(&EffectOf { base, own }, f)
            }
        }
        S::Shot(own) => {
            // the base's and the media's results are ignored
            if load {
                let _ = h.load_media();
                load_shot(&mut EffectOf { base, own }, f)
            } else {
                save_shot(&EffectOf { base, own }, f)
            }
        }
        S::Beam(own) => {
            // the base's result is ignored on loading; the media's stops it
            if load {
                h.load_media()?;
                load_beam(&mut EffectOf { base, own }, f)
            } else {
                before?;
                save_beam(&EffectOf { base, own }, f)
            }
        }
        S::Aged(own) => {
            // the base's and the media's results are ignored
            if load {
                let _ = h.load_media();
                load_aged(&mut EffectOf { base, own }, f)
            } else {
                save_aged(&EffectOf { base, own }, f)
            }
        }
        S::Additive(_) => {
            // the base's error stops it; the load's result is the media's
            before?;
            if load {
                h.load_media()?;
            }
            Ok(())
        }
        S::Orbit(own) => {
            // the base's result is ignored
            if load {
                load_orbit(&mut EffectOf { base, own }, f, h)
            } else {
                save_orbit(&EffectOf { base, own }, f)
            }
        }
        S::Hurricane(own) => {
            // the base's result is ignored
            if load {
                load_hurricane(&mut EffectOf { base, own }, f, h)
            } else {
                save_hurricane(&EffectOf { base, own }, f)
            }
        }
        S::Blast(own) => {
            // the base's result is ignored
            if load {
                load_blast(&mut EffectOf { base, own }, f, h)
            } else {
                save_blast(&EffectOf { base, own }, f)
            }
        }
        S::Wall(own) => wall_file(load, before, &mut EffectOf { base, own }, f, version, h),
        // the base's result ignored on loading: the media's
        S::Vent(_) => {
            if load {
                h.load_media()
            } else {
                before
            }
        }
        // the base's error stops it
        S::Icon(own) => {
            before?;
            if load {
                load_icon(&mut EffectOf { base, own }, f)
            } else {
                save_icon(&EffectOf { base, own }, f)
            }
        }
        S::Tracer(own) => tracer_file(load, before, &mut EffectOf { base, own }, f, version, h),
        // the base's result is ignored
        S::Volcano(own) => volcano_file(load, &mut EffectOf { base, own }, f, h),
        // the base's result is ignored
        S::Farm(own) => farm_file(load, &mut EffectOf { base, own }, f, version, h),
        // the base's result is ignored
        S::Quake(own) => quake_file(load, &mut EffectOf { base, own }, f, h),
        // the base's result is ignored
        S::Smoke(own) => {
            if load {
                load_smoke(&mut EffectOf { base, own }, f)
            } else {
                save_smoke(&EffectOf { base, own }, f)
            }
        }
        S::Storm(own) => weather_file(load, before, &mut EffectOf { base, own }, f),
        S::Particle3d(own) => particle_file(load, &mut EffectOf { base, own }, f, version, h),
        // the base's result is ignored
        S::Emitter(own) => {
            if load {
                load_emitter(&mut EffectOf { base, own }, f)
            } else {
                save_emitter(&EffectOf { base, own }, f)
            }
        }
        S::March(own) => march_file(load, before, &mut EffectOf { base, own }, f, h),
        S::Rising(own) => {
            before?;
            if load {
                load_aged(&mut EffectOf { base, own }, f)
            } else {
                save_aged(&EffectOf { base, own }, f)
            }
        }
        // the multi-effect: the base's alone; the 2D kinds never come here
        _ => before,
    }
}

/// The teleport's and time warp's virtuals.
fn rising<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, EeGfxEffectAged>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    let warp = r.base.kind == EE_GFX_EFFECT_KIND_TIME_WARP;
    match op {
        EeGfxEffect3DOp::Create(_) => {
            if warp {
                // the warp's age starts at zero (the original left it unset)
                r.own.age = 0.0;
            }
            let mut point = h.unit_position();
            let mut t = identity();
            t.m[0][3] = point.x;
            t.m[1][3] = point.y;
            t.m[2][3] = point.z;
            let height = h.model_height() * g.size;
            if g.flag1 {
                t.m[2][3] = if warp { point.z - TIME_WARP_DROP } else { point.z };
                point.z = point.z + height;
            } else {
                t.m[2][3] = point.z - height;
            }
            r.base.transformation = t;
            h.move_to_transformation(r.base);
            r.base.bounding_radius = g.size;
            let direction = GeVector { x: 0.0, y: 0.0, z: if g.flag1 { -g.param1 } else { g.param1 } };
            h.create_line(&point, &direction, 1);
            h.create_line(&point, &direction, 2);
            Ok(())
        }
        EeGfxEffect3DOp::Repair => Ok(h.load_media()?),
        EeGfxEffect3DOp::SetUp => {
            let _ = h.load_media();
            if !warp {
                r.own.age = 0.0;
            }
            r.base.bounding_radius = g.size;
            Ok(())
        }
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            {
                r.own.draw_age = r.own.age;
                let t = r.base.transformation;
                r.own.location = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
            }
            h.queue(2);
            Ok(())
        }
        EeGfxEffect3DOp::DrawPass4 => {
            let model = h.model();
            x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
            let fog = x.get_fog();
            let ambient = x.get_ambient();
            x.set_zbuffer(ZBufferMode::TestAndWrite);
            x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
            x.set_shading_source(ShadingSource::Material);
            x.lighting(EeGfxLighting::White);
            x.set_alpha_testing(false);
            x.model_opacity(model, 0.0);
            let (location, mut t) = (r.own.location, r.base.transformation);
            x.fog_factor(&location, fog);
            t.m[0][3] = location.x;
            t.m[1][3] = location.y;
            t.m[2][3] = location.z;
            x.model_transform(model, &t);
            x.model_scale(model, g.size);
            x.model_draw(model, 1.0);
            x.set_ambient(ambient);
            x.set_fog(fog);
            x.set_alpha_testing(true);
            Ok(())
        }
        EeGfxEffect3DOp::Step => {
            let tick = EeGfxTimedTick {
                tick_seconds: g.tick_seconds,
                tick_time: g.tick_time,
                duration: g.duration,
                speed: if warp { g.param1 } else { g.param2 },
                sinking: g.flag1,
            };
            if timed_step(r.base, r.own, &tick)? {
                h.move_to_transformation(r.base);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effect_record::{own, own_mut};
    use crate::gfx::effect_state::Stop;
    use crate::gfx::effect_state::EE_GFX_EFFECT_KIND_TELEPORT;
    use crate::gfx::raster::LogRaster;

    #[derive(Default)]
    struct Host {
        calls: Vec<String>,
        queue_stop: Option<Stop>,
    }

    impl Effect3DHost for Host {
        fn unit_position(&mut self) -> Ge3DPoint {
            Ge3DPoint { x: 10.0, y: 20.0, z: 3.0 }
        }
        fn model_height(&mut self) -> f32 {
            2.0
        }
        fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
            self.calls.push("move".into());
        }
        fn create_line(&mut self, s: &Ge3DPoint, d: &GeVector, linked: u32) {
            self.calls.push(format!("line {} {} {} {} {linked}", s.x, s.y, s.z, d.z));
        }
        fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
            self.queue_stop.map_or(Ok(()), Err)
        }
        fn queue(&mut self, index: u32) {
            self.calls.push(format!("queue {index}"));
        }
        fn load_media(&mut self) -> Result<()> {
            self.calls.push("media".into());
            Ok(())
        }
        fn model(&mut self) -> EeGfxModel {
            EeGfxModel::NULL
        }
        fn texture(&mut self) -> EeGfxTexture {
            EeGfxTexture::NONE
        }
        fn follow_unit(&mut self, _r: &mut EffectBase) {
            self.calls.push("follow".into());
        }
        fn model_at(&mut self, _index: u32) -> EeGfxModel {
            EeGfxModel::NULL
        }
        fn beam_start(&mut self) -> Ge3DPoint {
            Ge3DPoint::default()
        }
        fn beam_unit(&mut self) -> EeGfxBeamUnit {
            EeGfxBeamUnit::default()
        }
        fn beam_hidden(&mut self) -> bool {
            false
        }
        fn place_linked(&mut self, _point: &Ge3DPoint) {}
        fn orbital_model(&mut self, _: u32) -> EeGfxModel {
            EeGfxModel::NULL
        }
    }

    fn facts() -> EeGfxGraphicFacts {
        EeGfxGraphicFacts {
            size: 1.5,
            param1: 4.0,
            param2: 8.0,
            flag1: true,
            duration: 1000,
            has_object: true,
            alpha_ref: 0.25,
            tick_seconds: 0.125,
            tick_time: 125.0,
            ..Default::default()
        }
    }

    fn run(
        op: EeGfxEffect3DOp,
        r: &mut EeGfxEffectRecord,
        g: &EeGfxGraphicFacts,
        h: &mut Host,
    ) -> (OpResult, LogRaster) {
        let mut x = LogRaster { fog: true, ..Default::default() };
        let result = x.drawn(op.draws(), |l| effect3d(op, r, g, h, l));
        (result, x)
    }

    #[test]
    fn made_on_a_unit_they_launch_two_lines_from_the_far_end() {
        let mut h = Host::default();
        let mut w = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TIME_WARP);
        own_mut!(w, Rising).age = 7.0;
        let _ = run(EeGfxEffect3DOp::Create(None), &mut w, &facts(), &mut h);
        // rising: the warp starts 0.2 below the unit, the lines go down from the model's top
        assert_eq!((w.base.transformation.m[0][3], w.base.transformation.m[2][3]), (10.0, 3.0 - 0.2));
        assert_eq!((own!(w, Rising).age, w.base.bounding_radius), (0.0, 1.5));
        assert_eq!(h.calls, ["move", "line 10 20 6 -4 1", "line 10 20 6 -4 2"]);
        let mut p = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TELEPORT);
        let mut h = Host::default();
        let _ = run(EeGfxEffect3DOp::Create(None), &mut p, &EeGfxGraphicFacts { flag1: false, ..facts() }, &mut h);
        // sinking: the model starts one height below the unit, the lines go up from the unit
        assert_eq!(p.base.transformation.m[2][3], 0.0);
        assert_eq!(h.calls[1], "line 10 20 3 4 1");
    }

    #[test]
    fn set_up_queue_and_step() {
        let mut h = Host::default();
        let mut p = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TELEPORT);
        own_mut!(p, Rising).age = 5.0;
        let _ = run(EeGfxEffect3DOp::SetUp, &mut p, &facts(), &mut h);
        assert_eq!((own!(p, Rising).age, p.base.bounding_radius), (0.0, 1.5));
        p.base.transformation.m[1][3] = 9.0;
        own_mut!(p, Rising).age = 3.0;
        assert_eq!(run(EeGfxEffect3DOp::Queue, &mut p, &facts(), &mut h).0, Ok(()));
        assert_eq!((own!(p, Rising).draw_age, own!(p, Rising).location.y), (3.0, 9.0));
        h.queue_stop = Some(Stop::Unseen);
        assert_eq!(run(EeGfxEffect3DOp::Queue, &mut p, &facts(), &mut h).0, Err(Stop::Unseen));
        assert_eq!(h.calls, ["media", "queue 2"]);
        // the teleport sinks (flag 1) by param 2; the step moves it through the host
        own_mut!(p, Rising).age = 0.0;
        assert_eq!(run(EeGfxEffect3DOp::Step, &mut p, &facts(), &mut h).0, Ok(()));
        assert_eq!((own!(p, Rising).age, p.base.transformation.m[2][3]), (125.0, -1.0));
        assert_eq!(h.calls.last().map(String::as_str), Some("move"));
        own_mut!(p, Rising).age = 1000.0;
        assert_eq!(run(EeGfxEffect3DOp::Step, &mut p, &facts(), &mut h).0, Err(Stop::Ended));
        let mut w = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TIME_WARP);
        own_mut!(w, Rising).age = 5.0;
        let _ = run(EeGfxEffect3DOp::SetUp, &mut w, &facts(), &mut h);
        assert_eq!(own!(w, Rising).age, 5.0);
        let _ = run(EeGfxEffect3DOp::Step, &mut w, &facts(), &mut h);
        assert_eq!(w.base.transformation.m[2][3], -0.5);
    }

    #[test]
    fn the_draw_masks_the_depth_and_restores_the_state() {
        let mut h = Host::default();
        let mut p = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TELEPORT);
        own_mut!(p, Rising).location = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
        let (result, x) = run(EeGfxEffect3DOp::DrawPass4, &mut p, &facts(), &mut h);
        assert_eq!(result, Ok(()));
        assert_eq!(
            x.calls,
            [
                "alpharef 0.25",
                "zbuffer 3",
                "blend 4 5",
                "shading 0",
                "lighting White",
                "alphatest 0",
                "opacity 0",
                "fogfactor 1 2 3 1",
                "transform 1 2 3",
                "scale 1.5",
                "draw 1",
                "ambient 0 0 0",
                "fog 1",
                "alphatest 1"
            ]
        );
        for op in [EeGfxEffect3DOp::DrawPass2, EeGfxEffect3DOp::DrawPass5, EeGfxEffect3DOp::DrawPass6] {
            let (result, x) = run(op, &mut p, &facts(), &mut h);
            assert_eq!((result, x.calls.len()), (Ok(()), 0));
        }
        let (_, x) =
            run(EeGfxEffect3DOp::DrawPass4, &mut p, &EeGfxGraphicFacts { has_object: false, ..facts() }, &mut h);
        assert_eq!(x.calls[0], "alpharef 0");
    }
}
