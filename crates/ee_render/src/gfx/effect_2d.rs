//! The 2D effects whole in Rust: `EEE2DRust` (`src/Empire Earth/Graphics Thread/EEE2DRust.cpp`), the twin of
//! `EEE3DRust` over `EEEffect2D`, calls these by the record's kind; the C++ answers the world through
//! `EeGfxEffect2DHost` and draws through the rasterizer table (`raster.rs`). Kinds: 0x41 the command confirmation
//! (`effect_confirm.rs`), 0x12 the shockwave (`effect_shockwave.rs`), the sprites of `effect_sprite.rs` (6, 7, 8, 9, 0xa,
//! 0xe, 0x22, 0x2f), of `effect_parts.rs` (3, 4, 5, 0xb, 0xc, 0x14), of `effect_trail.rs` (0x16, 0x30) and the vortex
//! (0x31, `effect_vortex.rs`); since the twenty-first round the marching icons (0xf, 0x10, `effect_icons.rs`), the light
//! glow (0xd, `effect_glow.rs`), the battlefield decal (0x32) and the pooled 2D particle (0x2e, `effect_decal.rs`).
//! The ops are `EEE3DRust`'s (`EeGfxEffect3DOp`), the facts the same `EeGfxGraphicFacts`.
//!
//! The record is reached through its raw pointer field by field: the C++ reads it (the position, the radius) during
//! the host calls, so no Rust reference to it lives across one.

use crate::gfx::effect_state::SaveVersion;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_common::EeGfxParticleGround;
use crate::gfx::effect_confirm::{
    confirm, EeGfxConfirmGoal, EeGfxConfirmUnit, EE_GFX_EFFECT_KIND_COMMAND_CONFIRMATION,
};
use crate::gfx::effect_decal::{decal, decal_file, EE_GFX_EFFECT_KIND_DECAL, EE_GFX_EFFECT_KIND_PARTICLE_2D};
use crate::gfx::effect_glow::{
    glow, glow_file, EeGfxGlowArea, EeGfxGlowPlace, EeGfxGlowSetUp, EE_GFX_EFFECT_KIND_LIGHT_GLOW,
};
use crate::gfx::effect_icons::{marching, marching_file, EeGfxIconUnit};
use crate::gfx::effect_orbit::EeGfxOrbital;
use crate::gfx::effect_parts::{is_parts, parts, parts_file, EeGfx2DPart, EeGfx2DPlace};
use crate::gfx::effect_reads::TagKind;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts};
use crate::gfx::effect_shockwave::{shockwave, shockwave_file};
use crate::gfx::effect_sprite::{sprite, sprite_file, EeGfx2DPoint};
use crate::gfx::effect_state::{
    EeGfxEffectRecord, EeGfxParticleTick, EffectFile, EE_GFX_EFFECT_KIND_CIRCULAR_ICONS, EE_GFX_EFFECT_KIND_SHOCKWAVE,
    EE_GFX_EFFECT_KIND_SQUARE_ICONS,
};
use crate::gfx::effect_trail::{is_trail, trail, trail_file};
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::effect_views;
use crate::gfx::effect_vortex::{vortex, vortex_file, EE_GFX_EFFECT_KIND_VORTEX};
use crate::gfx::raster::{EeGfxModel, EeGfxTexture};

/// The C++'s answers for an `EEE2DRust`.
pub struct EeGfxEffect2DHost<'a> {
    pub(super) world: Option<&'a mut ee_sim::World>,
    pub(super) call: &'a crate::gfx::effect_obj::EeGfxEffectAsk,
    pub(super) is_confirm: bool,
    /// The effect's unit, or zero if absent or awaiting pointer repair.
    pub unit: crate::gfx::effect_reads::EffectUnit<'a>,
    /// the effect's members the Rust answers read (effect_reads.rs: the graphic objects, tag points and physical
    /// models)
    pub refs: crate::gfx::effect_reads::EeGfxEffectRefs<'a>,
    /// the goal the confirmation shows (`EeGfxConfirmGoal`) for the unit's goal queue at the tile
    pub confirm_goal: fn(
        ask: &crate::gfx::effect_obj::EeGfxEffectAsk,
        goal_index: u32,
        tile: [i32; 2],
        sim_world: &ee_sim::World,
    ) -> EeGfxConfirmGoal,
    /// the kept graphic object's (`part0`: the first part's) animation 0 sound for `frame` at `location`
    /// (`PlayAnimationSound`), kept as the effect's (`SetSound`) and dereferenced
    pub animation_sound: fn(
        ask: &crate::gfx::effect_obj::EeGfxEffectAsk,
        location: Ge3DPoint,
        frame: u32,
        changed: bool,
        part0: bool,
        sim_world: &ee_sim::World,
    ),
    /// `gWorld.IsTileBlocked`
    pub tile_blocked: fn(crate::gfx::effect_reads::EffectScope<'_>, x: i32, y: i32) -> bool,
    /// the ground under a point on a map tile (`GetGroundPoint`; `has` false off the map)
    pub ground_point: fn(crate::gfx::effect_reads::EffectScope<'_>, at: Ge3DPoint) -> EeGfx2DPoint,
    /// the visible terrain and the unit's tile; its visible rows
    pub glow_area: fn(ask: &crate::gfx::effect_obj::EeGfxEffectAsk, sim_world: &ee_sim::World) -> EeGfxGlowArea,
}

pub trait Effect2DHost {
    #[cfg(not(test))]
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom>;
    #[cfg(test)]
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom> {
        panic!("test host has no effect sequence")
    }
    fn base_queue(&mut self, r: &mut crate::gfx::effect_state::EeGfxEffectRecord) -> i32;
    fn queue(&mut self, index: u32);
    fn load_media(&mut self) -> i32;
    fn frames(&mut self, index: u32) -> EeGfxFrames;
    /// `MoveToPoint(at)`: the effect's region under `at` (the second half of `SetPosition`)
    fn move_to_point(&mut self, r: &mut crate::gfx::effect_state::EeGfxEffectRecord, at: Ge3DPoint);
    /// `MoveToPoint(mPosition)`
    fn move_to_position(&mut self, r: &mut crate::gfx::effect_state::EeGfxEffectRecord) {
        let at = r.position;
        self.move_to_point(r, at);
    }
    fn model(&mut self) -> EeGfxModel;
    fn selection_size(&mut self) -> f32;
    fn confirm_enemy(&mut self) -> bool;
    fn confirm_goal(&mut self, goal_index: u32, tile: [i32; 2]) -> EeGfxConfirmGoal;
    fn confirm_unit(&mut self) -> EeGfxConfirmUnit;
    fn unit_location(&mut self) -> GeTransformation;
    fn terrain_z(&mut self, x: f32, y: f32) -> f32;
    fn command_texture(&mut self, x: &DrawList, index: u32) -> EeGfxTexture {
        x.media(|m| crate::gfx::ro_units::command_texture_in(m, index))
    }
    /// the tests' hosts that make no shockwave answer the origin, no media and no texture
    fn spawn_point(&mut self, _kind: TagKind) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn object_media(&mut self) -> i32 {
        0
    }
    fn object_texture(&mut self, _index: u32) -> EeGfxTexture {
        EeGfxTexture::NONE
    }
    /// the sprites' (the tests' other hosts answer nothing)
    fn tag_count(&mut self, _kind: TagKind) -> i32 {
        -1
    }
    fn tag_point(&mut self, _kind: TagKind, _index: u32) -> EeGfx2DPoint {
        EeGfx2DPoint::default()
    }
    fn weapon_point(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn animation_sound(&mut self, _location: Ge3DPoint, _frame: u32, _changed: bool, _part0: bool) {}
    fn draw_blood(&mut self) -> bool {
        false
    }
    fn has_complex(&mut self) -> bool {
        false
    }
    fn default_point(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn stats_scale(&mut self) -> f32 {
        1.0
    }
    fn tile_blocked(&mut self, _x: i32, _y: i32) -> bool {
        false
    }
    fn wind(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn create_parts(&mut self, _lift: f32) -> EeGfx2DPlace {
        EeGfx2DPlace::default()
    }
    fn part_count(&mut self) -> u32 {
        0
    }
    fn part(&mut self, _index: u32) -> EeGfx2DPart {
        EeGfx2DPart::default()
    }
    fn set_part(&mut self, _index: u32, _part: &EeGfx2DPart) {}
    fn part_frames(&mut self, _index: u32) -> EeGfxFrames {
        EeGfxFrames::default()
    }
    fn part_texture(&mut self, _index: u32) -> EeGfxTexture {
        EeGfxTexture::NONE
    }
    fn parts_snapshot(&mut self) {}
    fn part_follow(&mut self, _index: u32) -> EeGfx2DPoint {
        EeGfx2DPoint::default()
    }
    fn max_hit_points(&mut self) -> i32 {
        1
    }
    fn unit_point(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn object_model(&mut self) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn orbital_count(&mut self) -> u32 {
        0
    }
    fn orbital(&mut self, _index: u32) -> EeGfxOrbital {
        EeGfxOrbital { model: EeGfxModel::NULL, speed: 0.0, angle: 0.0 }
    }
    /// the marching icons' (the tests' other hosts answer no unit)
    fn icon_unit(&mut self) -> EeGfxIconUnit {
        EeGfxIconUnit::default()
    }
    /// whether `at` is under an area effect of `area_type` of `player` (the unit's own left out)
    fn area_effect(&mut self, _area_type: i32, _at: Ge2DPoint, _player: u32) -> bool {
        false
    }
    fn ground_point(&mut self, _at: Ge3DPoint) -> EeGfx2DPoint {
        EeGfx2DPoint::default()
    }
    /// the light glow's
    fn glow_set_up(&mut self) -> EeGfxGlowSetUp {
        EeGfxGlowSetUp::default()
    }
    fn glow_tag_name(&mut self, _index: u32) -> Vec<u8> {
        Vec::new()
    }
    fn glow_place(&mut self) -> EeGfxGlowPlace {
        EeGfxGlowPlace::default()
    }
    fn glow_point(&mut self, _index: u32) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn glow_area(&mut self) -> EeGfxGlowArea {
        EeGfxGlowArea::default()
    }
    /// the particle's
    fn particle_tick(&mut self, _at: Ge3DPoint) -> EeGfxParticleTick {
        EeGfxParticleTick::default()
    }
    fn particle_ground(&mut self) -> EeGfxParticleGround<'_> {
        EeGfxParticleGround::Empty
    }
}

impl<'a> EeGfxEffect2DHost<'a> {
    /// The Rust answers' view of the effect.
    fn ask(&self) -> crate::gfx::effect_reads::Ask<'a> {
        crate::gfx::effect_reads::Ask { owner: self.call.owner, refs: self.refs, unit: self.unit }
    }
}

impl Effect2DHost for EeGfxEffect2DHost<'_> {
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom> {
        self.unit.token.session.effect_random.clone()
    }
    fn base_queue(&mut self, r: &mut crate::gfx::effect_state::EeGfxEffectRecord) -> i32 {
        r.base_queue(
            self.unit.token,
            self.call,
            !self.is_confirm,
            self.world.as_deref_mut().expect("live effect operation"),
        )
    }
    fn queue(&mut self, index: u32) {
        crate::gfx::effect_obj::a_queue(self.unit.token, self.call, index)
    }
    fn load_media(&mut self) -> i32 {
        crate::gfx::effect_obj::a_own_media(self.unit.token, self.call)
    }
    fn frames(&mut self, index: u32) -> EeGfxFrames {
        self.ask().frames(index)
    }
    fn move_to_point(&mut self, r: &mut crate::gfx::effect_state::EeGfxEffectRecord, at: Ge3DPoint) {
        crate::gfx::effect_obj::move_to_region(self.call.effect, r, at.x, at.y)
    }
    fn model(&mut self) -> EeGfxModel {
        self.ask().plane_model()
    }
    fn selection_size(&mut self) -> f32 {
        self.unit.with_views(self.world.as_deref().expect("live effect operation"), |v| {
            effect_views::selection_size(v.world, v.source())
        })
    }
    fn confirm_enemy(&mut self) -> bool {
        self.unit.with_views(self.world.as_deref().expect("live effect operation"), |v| {
            effect_views::confirm_enemy(v.world, v.source(), v.player())
        })
    }
    fn confirm_goal(&mut self, goal_index: u32, tile: [i32; 2]) -> EeGfxConfirmGoal {
        (self.confirm_goal)(self.call, goal_index, tile, self.world.as_deref_mut().expect("live effect operation"))
    }
    fn confirm_unit(&mut self) -> EeGfxConfirmUnit {
        self.ask().confirm_unit(self.world.as_deref_mut().expect("live effect operation"))
    }
    fn unit_location(&mut self) -> GeTransformation {
        self.unit.with_views(self.world.as_deref().expect("live effect operation"), |v| {
            effect_views::unit_location(v.world, v.source())
        })
    }
    fn terrain_z(&mut self, x: f32, y: f32) -> f32 {
        self.unit.token.terrain().mesh_z(x, y)
    }
    fn spawn_point(&mut self, kind: TagKind) -> Ge3DPoint {
        self.ask().spawn_point(kind, self.world.as_deref_mut().expect("live effect operation"))
    }
    fn object_media(&mut self) -> i32 {
        crate::gfx::effect_obj::a_media(self.unit.token, self.call)
    }
    fn object_texture(&mut self, index: u32) -> EeGfxTexture {
        self.ask().texture_at(index)
    }
    fn tag_count(&mut self, kind: TagKind) -> i32 {
        self.ask().tag_count(kind, self.world.as_deref_mut().expect("live effect operation"))
    }
    fn tag_point(&mut self, kind: TagKind, index: u32) -> EeGfx2DPoint {
        self.ask().tag_point(kind, index, self.world.as_deref_mut().expect("live effect operation"))
    }
    fn weapon_point(&mut self) -> Ge3DPoint {
        use ee_sim::world::effect_store::launch::{weapon_point, WeaponSite};
        self.unit.read(self.world.as_deref().expect("live effect operation"), |world, unit| {
            weapon_point(world, &unit, WeaponSite::MuzzleFlash).0
        })
    }
    fn animation_sound(&mut self, location: Ge3DPoint, frame: u32, changed: bool, part0: bool) {
        (self.animation_sound)(
            self.call,
            location,
            frame,
            changed,
            part0,
            self.world.as_deref_mut().expect("live effect operation"),
        )
    }
    fn draw_blood(&mut self) -> bool {
        // `gDrawBlood`
        (crate::gfx::effect_obj::world().answers2d.effect_visibility)().blood
    }
    fn has_complex(&mut self) -> bool {
        self.unit.with_views(self.world.as_deref().expect("live effect operation"), |v| {
            effect_views::has_complex(v.world, v.source())
        })
    }
    fn default_point(&mut self) -> Ge3DPoint {
        self.ask().default_point(self.world.as_deref_mut().expect("live effect operation"))
    }
    fn stats_scale(&mut self) -> f32 {
        self.unit
            .with_views(self.world.as_deref().expect("live effect operation"), |v| effect_views::unit_scale(v.source()))
    }
    fn tile_blocked(&mut self, x: i32, y: i32) -> bool {
        (self.tile_blocked)(self.unit.token, x, y)
    }
    fn wind(&mut self) -> Ge3DPoint {
        crate::gfx::effect_obj::a_wind(self.unit.token, self.call)
    }
    fn create_parts(&mut self, lift: f32) -> EeGfx2DPlace {
        crate::gfx::effect_obj::a_create_parts(
            self.unit.token,
            self.call,
            lift,
            self.world.as_deref_mut().expect("live effect operation"),
        )
    }
    fn part_count(&mut self) -> u32 {
        crate::gfx::effect_obj::a_part_count(self.call)
    }
    fn part(&mut self, index: u32) -> EeGfx2DPart {
        crate::gfx::effect_obj::a_part(self.call, index)
    }
    fn set_part(&mut self, index: u32, part: &EeGfx2DPart) {
        crate::gfx::effect_obj::a_set_part(self.call, index, part)
    }
    fn part_frames(&mut self, index: u32) -> EeGfxFrames {
        crate::gfx::effect_obj::a_part_frames(self.unit.token, self.call, index)
    }
    fn part_texture(&mut self, index: u32) -> EeGfxTexture {
        crate::gfx::effect_obj::a_part_texture(self.unit.token, self.call, index)
    }
    fn parts_snapshot(&mut self) {
        crate::gfx::effect_obj::a_parts_snapshot(self.call)
    }
    fn part_follow(&mut self, index: u32) -> EeGfx2DPoint {
        crate::gfx::effect_obj::a_part_follow(
            self.unit.token,
            self.call,
            index,
            self.world.as_deref_mut().expect("live effect operation"),
        )
    }
    fn max_hit_points(&mut self) -> i32 {
        self.unit.with_views(self.world.as_deref().expect("live effect operation"), |v| {
            effect_views::max_hit_points(v.source())
        })
    }
    fn unit_point(&mut self) -> Ge3DPoint {
        self.ask().unit_point(self.world.as_deref().expect("live effect operation"))
    }
    fn object_model(&mut self) -> EeGfxModel {
        self.ask().model()
    }
    fn orbital_count(&mut self) -> u32 {
        self.ask().orbital_count()
    }
    fn orbital(&mut self, index: u32) -> EeGfxOrbital {
        self.ask().orbital(index)
    }
    fn icon_unit(&mut self) -> EeGfxIconUnit {
        self.ask().icon_unit(self.world.as_deref().expect("live effect operation"))
    }
    fn area_effect(&mut self, area_type: i32, at: Ge2DPoint, player: u32) -> bool {
        self.unit.with_views(self.world.as_deref().expect("live effect operation"), |views| {
            let exclude = views
                .source()
                .and_then(|u| u.complex_unit_in(views.world))
                .and_then(|complex| ee_sim::ids::AreaOwnerHandle::from_raw(complex.handle() as usize));
            views
                .world
                .area_effects
                .search_in(views.world, ee_sim::tech::area_records::Search::Effect(area_type), player, exclude)
                .find_in(views.world, at)
                .is_some()
        })
    }
    fn ground_point(&mut self, at: Ge3DPoint) -> EeGfx2DPoint {
        (self.ground_point)(self.unit.token, at)
    }
    fn glow_set_up(&mut self) -> EeGfxGlowSetUp {
        self.ask().glow_set_up(
            &|x, y| self.unit.token.terrain().mesh_z(x, y),
            self.world.as_deref_mut().expect("live effect operation"),
        )
    }
    fn glow_tag_name(&mut self, index: u32) -> Vec<u8> {
        self.ask().glow_tag_name(
            index,
            &|x, y| self.unit.token.terrain().mesh_z(x, y),
            self.world.as_deref_mut().expect("live effect operation"),
        )
    }
    fn glow_place(&mut self) -> EeGfxGlowPlace {
        self.ask()
            .glow_place(
                &|x, y| self.unit.token.terrain().mesh_z(x, y),
                self.world.as_deref_mut().expect("live effect operation"),
            )
            .0
    }
    fn glow_point(&mut self, index: u32) -> Ge3DPoint {
        self.ask()
            .glow_place(
                &|x, y| self.unit.token.terrain().mesh_z(x, y),
                self.world.as_deref_mut().expect("live effect operation"),
            )
            .1
            .point(index)
    }
    fn glow_area(&mut self) -> EeGfxGlowArea {
        (self.glow_area)(self.call, self.world.as_deref_mut().expect("live effect operation"))
    }
    fn particle_tick(&mut self, at: Ge3DPoint) -> EeGfxParticleTick {
        crate::gfx::effect_obj::particle_tick(self.unit.token, self.call, at)
    }
    fn particle_ground(&mut self) -> EeGfxParticleGround<'_> {
        EeGfxParticleGround::Terrain(self.unit.token.terrain())
    }
}

/// One virtual of an `EEE2DRust` of the record's kind (0 for a kind without one).
pub fn effect2d<H: Effect2DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    l: &mut DrawList,
) -> i32 {
    match r.kind {
        EE_GFX_EFFECT_KIND_COMMAND_CONFIRMATION => confirm(op, r, g, h, l),
        // the damage controller draws nothing (its queue's 10, 0x1020dc) and sets up nothing; its tick is the C++'s
        crate::gfx::effect_state::EE_GFX_EFFECT_KIND_DAMAGED => {
            if op == EeGfxEffect3DOp::Queue {
                10
            } else {
                0
            }
        }
        EE_GFX_EFFECT_KIND_SHOCKWAVE => shockwave(op, r, g, h, l),
        k if is_parts(k) => parts(op, r, g, h, l),
        k if is_trail(k) => trail(op, r, g, h, l),
        EE_GFX_EFFECT_KIND_VORTEX => vortex(op, r, g, h, l),
        EE_GFX_EFFECT_KIND_SQUARE_ICONS | EE_GFX_EFFECT_KIND_CIRCULAR_ICONS => marching(op, r, g, h, l),
        EE_GFX_EFFECT_KIND_LIGHT_GLOW => glow(op, r, g, h, l),
        EE_GFX_EFFECT_KIND_DECAL | EE_GFX_EFFECT_KIND_PARTICLE_2D => decal(op, r, g, h, l),
        _ => sprite(op, r, g, h, l),
    }
}

/// `Load` (`op` Load) or `Save` of an `EEE2DRust` after `EEEffect2D`'s (the confirmation has none: its `Call`'s 0).
pub fn effect2d_file<H: Effect2DHost, F: EffectFile>(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> i32 {
    match r.kind {
        EE_GFX_EFFECT_KIND_SHOCKWAVE => shockwave_file(op == EeGfxEffect3DOp::Load, r, f, h),
        k if is_parts(k) => parts_file(op == EeGfxEffect3DOp::Load, r, f, h),
        k if is_trail(k) => trail_file(op == EeGfxEffect3DOp::Load, r, f, h),
        EE_GFX_EFFECT_KIND_VORTEX => vortex_file(op == EeGfxEffect3DOp::Load, r, f, h),
        EE_GFX_EFFECT_KIND_SQUARE_ICONS | EE_GFX_EFFECT_KIND_CIRCULAR_ICONS => {
            marching_file(op == EeGfxEffect3DOp::Load, r, f, h)
        }
        EE_GFX_EFFECT_KIND_LIGHT_GLOW => glow_file(op == EeGfxEffect3DOp::Load, r, f),
        EE_GFX_EFFECT_KIND_DECAL | EE_GFX_EFFECT_KIND_PARTICLE_2D => {
            decal_file(op == EeGfxEffect3DOp::Load, r, f, version, h)
        }
        _ => sprite_file(op == EeGfxEffect3DOp::Load, r, f, version, h),
    }
}
