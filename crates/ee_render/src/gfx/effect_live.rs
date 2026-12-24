//! The game's answers to what the effects ask ([`LiveHost`]), and the one place that hands an operation to its
//! effect's family.

use crate::gfx::draw_list::{DrawList, Resources};
use crate::gfx::effect_additive::{AdditiveHost, EeGfxUnitFrame};
use crate::gfx::effect_aged::AgedHost;
use crate::gfx::effect_beam::{BeamHost, EeGfxBeamUnit};
use crate::gfx::effect_confirm::{ConfirmHost, EeGfxConfirmGoal, EeGfxConfirmUnit};
use crate::gfx::effect_draw::EffectQueue;
use crate::gfx::effect_farm::{EeGfxFarmUnit, FarmHost};
use crate::gfx::effect_follow::FollowHost;
use crate::gfx::effect_glow::{EeGfxGlowArea, EeGfxGlowPlace, EeGfxGlowSetUp, GlowHost};
use crate::gfx::effect_host::{
    EffectHost, FramesHost, MeshHost, OrbitalHost, ParticleHost, PlaceHost, RandomHost, WindHost,
};
use crate::gfx::effect_hurricane::HurricaneHost;
use crate::gfx::effect_icon::IconHost;
use crate::gfx::effect_icons::{EeGfxIconUnit, MarchingIconsHost};
use crate::gfx::effect_multi::MultiHost;
use crate::gfx::effect_nuclear::{BlastHost, EeGfxUnitTile};
use crate::gfx::effect_obj::{EeGfxEffectAsk, EeGfxEffectTick, EffectUnitSlot};
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart, EffectTask};
use crate::gfx::effect_orbit::{EeGfxAnimation, EeGfxOrbital, OrbitHost};
use crate::gfx::effect_particle::{EeGfxParticleGround, EeGfxParticleTick};
use crate::gfx::effect_particles::{EmitterHost, LineEnd, MarchingLineHost, ParticleEmitterHost};
use crate::gfx::effect_parts::{EeGfx2DPart, EeGfx2DPlace, PartsHost};
use crate::gfx::effect_quake::QuakeHost;
use crate::gfx::effect_reads::{Ask, EffectScope, EffectUnit, Gobj, GraphicEffect, TagKind};
use crate::gfx::effect_record::{EeGfxEffectRecord, EffectBase, EffectOf, EffectState as S};
use crate::gfx::effect_rising::RisingHost;
use crate::gfx::effect_shockwave::ShockwaveHost;
use crate::gfx::effect_smoke::{EeGfxSmokeUnit, SmokeGeneratorHost, SmokeHost};
use crate::gfx::effect_sprite::{RippleHost, SpriteHost};
use crate::gfx::effect_state::{EffectRandom, OpResult, SaveVersion, Stop};
use crate::gfx::effect_storm::{EeGfxEffectStorm, RainHost, StormHost, Thunder};
use crate::gfx::effect_tracer::{EeGfxTracerEnds, TracerHost};
use crate::gfx::effect_vent::{EeGfxFrames, EeGfxVentPoints, EeGfxVentUnit, VentHost};
use crate::gfx::effect_volcano::{EeGfxVolcanoMesh, VolcanoHost};
use crate::gfx::effect_vortex::VortexHost;
use crate::gfx::effect_wall::{EnergyWallHost, WallHost};
use crate::gfx::effect_weather::WeatherHost;
use crate::gfx::effects::EeGfxColor;
use crate::gfx::manager_obj::{self, EeGfxEffectArgs};
use crate::gfx::raster::EeGfxTexture;
use crate::gfx::volcano::EeGfxVolcanoArea;
use crate::gfx::{
    effect_additive, effect_aged, effect_beam, effect_confirm, effect_decal, effect_farm, effect_follow, effect_glow,
    effect_hurricane, effect_icon, effect_icons, effect_multi, effect_nuclear, effect_obj, effect_orbit,
    effect_particles, effect_parts, effect_quake, effect_reads, effect_rising, effect_shockwave, effect_shot,
    effect_smoke, effect_sound, effect_sprite, effect_tracer, effect_trail, effect_vent, effect_views, effect_volcano,
    effect_vortex, effect_wall, effect_weather, effect_world,
};
use crate::renderer::system::System;
use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_sim::ids::PlayerId;
use ee_sim::world::effect_store::emitter::EmitterUnit as EeGfxEmitterUnit;
use ee_sim::world::effect_store::EffectEntry;
use ee_sim::world::graphic_effects::GraphicKind;

/// The answers for one operation: from the call, the effect's unit and the World.
pub(super) struct LiveHost<'a> {
    pub world: &'a mut ee_sim::World,
    pub call: &'a EeGfxEffectAsk<'a>,
    /// the effect's unit: none, or one still to be looked up after a load
    pub unit: EffectUnit<'a>,
}

impl<'a> LiveHost<'a> {
    fn ask(&self) -> Ask<'a> {
        Ask { head: &self.call.head, unit: self.unit }
    }
    fn token(&self) -> EffectScope<'a> {
        self.unit.token
    }
    /// The effect's row.
    fn graphic(&self) -> GraphicEffect<'a> {
        self.token().graphic(self.call.head().graphic_effect)
    }
    /// The effect filed in `queue` with the picture that its object shows now.
    fn file(&self, queue: EffectQueue, object: Option<Gobj>) {
        let texture = object.and_then(|o| o.texture(self.call.effect.game().screen()));
        self.call.pending_queues.borrow_mut().push((queue, texture));
    }
    /// The graphic object is the row's own, not one chosen for this effect.
    fn take_own_media(&self) {
        let object = self.graphic().object().map(|o| o.handle());
        self.call.edit_head(|head| head.graphic_object = object);
    }
    fn tick(&self) -> EeGfxEffectTick {
        self.call.tick.unwrap_or_else(|| effect_world::tick(self.token(), self.world))
    }
    /// The row's linked effect `index` (0 to 2) made as `args` say.
    fn make_linked(&mut self, index: usize, args: EeGfxEffectArgs<'_>) -> OpResult {
        let args = EeGfxEffectArgs { graphic_effect: self.graphic().linked(index), ..args };
        manager_obj::create_current(self.token(), &args, self.world)
    }
    fn place_first_linked(&mut self, at: Ge3DPoint) -> OpResult {
        self.make_linked(0, EeGfxEffectArgs { entry: EffectEntry::Placed, at, ..Default::default() })
    }
    fn send_linked(&mut self, index: usize, start: Ge3DPoint, direction: GeVector) -> OpResult {
        let line = Ge3DLine { start, direction };
        self.make_linked(index, EeGfxEffectArgs { entry: EffectEntry::Line, line, ..Default::default() })
    }
}

impl EffectHost for LiveHost<'_> {
    fn base_queue(&mut self, r: &mut EffectBase) -> OpResult {
        r.base_queue(self.token(), self.call, true, self.world)
    }
    fn queue(&mut self, queue: EffectQueue) {
        self.file(queue, self.graphic().object());
    }
    fn load_media(&mut self) -> Result<()> {
        let Some(media) = self.call.media_setup(self.token()) else { return Err(Error::BeyondEnd) };
        let object = media.select(self.world);
        self.call.edit_head(|head| head.graphic_object = object);
        Ok(())
    }
    fn move_to(&mut self, r: &mut EffectBase, at: Ge3DPoint) {
        effect_obj::move_to_region(self.call.effect, r, at.x, at.y)
    }
}

impl RandomHost for LiveHost<'_> {
    fn effect_random(&self) -> std::sync::Arc<EffectRandom> {
        self.unit.token.session.effect_random.clone()
    }
}

impl PlaceHost for LiveHost<'_> {
    fn unit_location(&mut self) -> GeTransformation {
        self.unit.with_views(self.world, |v| effect_views::unit_location(v.world, v.source()))
    }
}

impl FramesHost for LiveHost<'_> {
    fn frames(&mut self, index: u32) -> EeGfxFrames {
        self.ask().frames(index)
    }
}

impl OrbitalHost for LiveHost<'_> {
    fn orbital_count(&mut self) -> u32 {
        self.ask().orbital_count()
    }
    fn orbital(&mut self, index: u32) -> EeGfxOrbital {
        self.ask().orbital(index)
    }
}

impl MeshHost for LiveHost<'_> {
    fn media_loaded(&mut self) -> bool {
        self.ask().media_loaded()
    }
    fn texture_at(&mut self, index: u32) -> EeGfxTexture {
        self.ask().texture_at(index)
    }
}

impl WindHost for LiveHost<'_> {
    fn wind(&mut self) -> Ge3DPoint {
        self.tick().wind
    }
}

impl ParticleHost for LiveHost<'_> {
    fn particle_tick(&mut self, at: Ge3DPoint) -> EeGfxParticleTick {
        let (tick, f) = (self.tick(), self.graphic().fields());
        EeGfxParticleTick {
            now: tick.game_clock,
            game_over: tick.game_over,
            wind: tick.wind,
            position: at,
            duration: f.duration as u32,
            rise: f.param4,
            gravity: f.param8,
            wind_share: f.param9,
            restitution: f.param10,
            drag: f.param11,
            bounces: f.flag2,
        }
    }
    fn particle_ground(&mut self) -> EeGfxParticleGround<'_> {
        EeGfxParticleGround::Terrain(effect_reads::terrain(self.world))
    }
}

impl AdditiveHost for LiveHost<'_> {
    fn unit_model_media(&mut self) -> Result<()> {
        let unit = self.call.head().unit.handle();
        let model = ee_sim::units::uu_body::unit_graphic(self.world, unit);
        self.call.edit_head(|head| head.unit_model = model);
        Ok(())
    }
    fn unit_scale(&mut self) -> f32 {
        self.unit.with_views(self.world, |v| effect_views::unit_scale(v.source()))
    }
    fn unit_model_radius(&mut self) -> f32 {
        self.ask().unit_model_radius()
    }
    fn unit_frame(&mut self) -> EeGfxUnitFrame {
        self.ask().unit_frame(self.world)
    }
}

impl AgedHost for LiveHost<'_> {
    fn complex_position(&mut self) -> Ge3DPoint {
        self.ask().complex_position(self.world)
    }
}

impl BeamHost for LiveHost<'_> {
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
        if self.graphic().linked(0).is_some() {
            let _ = self.place_first_linked(*point);
        }
    }
}

impl ConfirmHost for LiveHost<'_> {
    fn own_media(&mut self) -> Result<()> {
        self.take_own_media();
        Ok(())
    }
    fn selection_size(&mut self) -> f32 {
        self.unit.with_views(self.world, |v| effect_views::selection_size(v.world, v.source()))
    }
    fn confirm_enemy(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::confirm_enemy(v.world, v.source(), v.player()))
    }
    fn confirm_goal(&mut self, goal_index: u32, tile: [i32; 2]) -> EeGfxConfirmGoal {
        effect_world::confirm_goal(self.call, goal_index, tile, self.world)
    }
    fn confirm_unit(&mut self) -> EeGfxConfirmUnit {
        self.ask().confirm_unit(self.world)
    }
    fn terrain_z(&mut self, x: f32, y: f32) -> f32 {
        effect_reads::terrain(self.world).mesh_z(x, y)
    }
    fn effect_queue(&mut self, r: &mut EffectBase) -> OpResult {
        r.base_queue(self.token(), self.call, false, self.world)
    }
}

impl FarmHost for LiveHost<'_> {
    fn farm_unit(&mut self) -> EeGfxFarmUnit {
        self.unit.with_views(self.world, |v| effect_views::farm_unit(v.world, v.source()))
    }
    fn farm_terrain(&mut self) -> &dyn crate::gfx::farm::FarmTerrain {
        effect_reads::terrain(self.world)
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
}

impl FollowHost for LiveHost<'_> {
    fn follow_unit(&mut self, r: &mut EffectBase) {
        let e = self.call.effect;
        self.ask().follow(r, |r, at| effect_obj::move_to_region(e, r, at.x, at.y), self.world)
    }
}

impl GlowHost for LiveHost<'_> {
    fn glow_set_up(&mut self) -> EeGfxGlowSetUp {
        self.ask().glow_set_up(&|x, y| effect_reads::terrain(self.world).mesh_z(x, y), self.world)
    }
    fn glow_tag_name(&mut self, index: u32) -> Vec<u8> {
        self.ask().glow_tag_name(index, &|x, y| effect_reads::terrain(self.world).mesh_z(x, y), self.world)
    }
    fn glow_place(&mut self) -> EeGfxGlowPlace {
        self.ask().glow_place(&|x, y| effect_reads::terrain(self.world).mesh_z(x, y), self.world).0
    }
    fn glow_point(&mut self, index: u32) -> Ge3DPoint {
        self.ask().glow_place(&|x, y| effect_reads::terrain(self.world).mesh_z(x, y), self.world).1.point(index)
    }
    fn glow_area(&mut self) -> EeGfxGlowArea {
        effect_world::glow_area(self.call, self.world)
    }
}

impl HurricaneHost for LiveHost<'_> {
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
        self.place_first_linked(*point)
    }
}

impl IconHost for LiveHost<'_> {
    fn animation(&mut self) -> EeGfxAnimation {
        self.ask().animation13()
    }
    fn unit_raised_position(&mut self) -> Ge3DPoint {
        self.ask().unit_raised_position(self.world)
    }
    fn market_unbuilt(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::market_unbuilt(v.world, v.source()))
    }
    fn queue_screen(&mut self, queue: EffectQueue) {
        // The setup already chose and loaded the object. Drawing another frame must neither choose again nor advance
        // the simulation's random numbers.
        self.file(queue, Gobj::of(self.token().session.graphics.active(), self.call.head().graphic_object));
    }
}

impl MarchingIconsHost for LiveHost<'_> {
    fn icon_unit(&mut self) -> Option<EeGfxIconUnit> {
        self.ask().icon_unit(self.world)
    }
    fn area_effect(&mut self, area_type: i32, at: Ge2DPoint, player: PlayerId) -> bool {
        let Some(kind) = ee_sim::tech_consts::EEAreaEffectKind::from_id(area_type as u32) else { return false };
        self.unit.with_views(self.world, |views| {
            let exclude = views.source().and_then(|u| u.complex_unit_in(views.world)).map(|complex| complex.key());
            views
                .world
                .area_effects
                .search_in(views.world, ee_sim::tech::area_records::Search::Effect(kind), player.raw().into(), exclude)
                .find_in(views.world, at)
                .is_some()
        })
    }
}

impl MultiHost for LiveHost<'_> {
    fn create_linked(&mut self, index: u32) {
        let args = match self.call.task {
            EffectTask::Op(EffectOp::Start(EffectStart::Along(line))) => {
                EeGfxEffectArgs { entry: EffectEntry::Line, line, ..Default::default() }
            }
            EffectTask::Op(EffectOp::Start(EffectStart::At(at))) => {
                EeGfxEffectArgs { entry: EffectEntry::Placed, at, ..Default::default() }
            }
            EffectTask::Op(EffectOp::Start(EffectStart::OnUnit(unit))) => {
                EeGfxEffectArgs { entry: EffectEntry::Unit, unit, ..Default::default() }
            }
            task => unreachable!("linked effects are made as their effect starts, not in {task:?}"),
        };
        let _ = self.make_linked(index as usize - 1, args);
    }
}

impl BlastHost for LiveHost<'_> {
    fn complex_position(&mut self) -> Ge3DPoint {
        self.ask().complex_position(self.world)
    }
    fn unit_tile(&mut self) -> EeGfxUnitTile {
        self.unit.with_views(self.world, |v| effect_views::unit_tile(v.world, v.source()))
    }
    fn terrain_z(&mut self, x: f32, y: f32) -> f32 {
        effect_reads::terrain(self.world).mesh_z(x, y)
    }
    fn unit_hidden(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::unit_hidden(v.world, v.source(), v.player()))
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        effect_reads::terrain(self.world).is_space_tile(x, y)
    }
}

impl OrbitHost for LiveHost<'_> {
    fn animation(&mut self) -> EeGfxAnimation {
        self.ask().animation13()
    }
    fn animation_sound(&mut self, frame: u32, changed: bool) {
        effect_sound::animation(self.call, frame, changed, self.world)
    }
    fn follow_unit(&mut self, r: &mut EffectBase) {
        let e = self.call.effect;
        self.ask().follow(r, |r, at| effect_obj::move_to_region(e, r, at.x, at.y), self.world)
    }
}

impl ParticleEmitterHost for LiveHost<'_> {
    fn emitter_place(&mut self, r: &mut EffectBase) {
        let (location, size, (tx, ty)) = self.unit.read(self.world, |w, u| {
            let size = u.class_in(w).expect("a unit's class").unit_class().fields.tile_size;
            (u.complex_unit_in(w).map(|c| effect_reads::physical(&c).location), size, u.tile_or_far())
        });
        let t = match location {
            Some(_) if self.graphic().fields().flag1 => GeTransformation::IDENTITY, // it follows its tag point
            Some(location) => location,
            None => {
                let half = size as f32 * 0.5;
                let mut at = Ge3DPoint { x: tx as i32 as f32 + half, y: ty as i32 as f32 + half, z: 0.0 };
                let terrain = effect_reads::terrain(self.world);
                if terrain.is_valid_tile(tx as _, ty as _) {
                    at.z = terrain.mesh_z(at.x, at.y);
                }
                let mut t = GeTransformation::IDENTITY;
                t.m[0][3] = at.x;
                t.m[1][3] = at.y;
                t.m[2][3] = at.z;
                t
            }
        };
        effect_obj::set_transformation_in(self.call.effect, r, t);
    }
    fn emitter_unit(&mut self, tag_point: u32) -> EeGfxEmitterUnit {
        self.ask().emitter_unit(tag_point, self.world)
    }
    fn emitter_sound(&mut self, location: &Ge3DPoint, first: bool) {
        effect_sound::emitter(self.unit.token, self.call, location, first, self.world)
    }
}

impl MarchingLineHost for LiveHost<'_> {
    fn effect_queue(&mut self, r: &mut EffectBase) -> OpResult {
        r.base_queue(self.token(), self.call, false, self.world)
    }
    fn march_media(&mut self) {
        self.take_own_media();
    }
    fn march_ends(&mut self, from: &Ge3DPoint, to: &Ge3DPoint) -> [Ge3DPoint; 2] {
        self.ask().march_ends(from, to, self.world)
    }
    fn march_set_unit(&mut self, end: LineEnd, id: u32) {
        self.call.edit_head(|head| match end {
            LineEnd::From => head.from_unit = EffectUnitSlot::Saved(Some(id)),
            LineEnd::To => head.to_unit = EffectUnitSlot::Saved(Some(id)),
        });
    }
    fn march_unit_id(&mut self, end: LineEnd) -> Option<u32> {
        self.ask().march_unit_id(end, self.world)
    }
}

impl PartsHost for LiveHost<'_> {
    fn create_parts(&mut self, lift: f32) -> EeGfx2DPlace {
        effect_obj::create_parts(self.token(), self.call, lift, self.world)
    }
    fn part_count(&mut self) -> u32 {
        self.call.parts.borrow().len() as u32
    }
    fn part(&mut self, index: u32) -> EeGfx2DPart {
        let p = self.call.parts.borrow()[index as usize];
        EeGfx2DPart {
            position: p.position,
            tag: p.tag,
            frame: p.frame,
            draw_frame: p.draw_frame,
            time: p.time,
            done: p.done,
        }
    }
    fn set_part(&mut self, index: u32, part: &EeGfx2DPart) {
        let mut parts = self.call.parts.borrow_mut();
        let p = &mut parts[index as usize];
        p.position = part.position;
        p.tag = part.tag;
        p.frame = part.frame;
        p.draw_frame = part.draw_frame;
        p.time = part.time;
        p.done = part.done;
    }
    fn part_frames(&mut self, index: u32) -> EeGfxFrames {
        let object = Gobj::of(self.token().session.graphics.active(), self.call.part_object(index));
        object.as_ref().map(|g| g.frames(0)).unwrap_or_default()
    }
    fn parts_snapshot(&mut self) {
        for p in self.call.parts.borrow_mut().iter_mut() {
            p.draw_frame = p.frame;
        }
    }
    fn part_follow(&mut self, index: u32) -> Option<Ge3DPoint> {
        effect_obj::part_follow(self.token(), self.call, index, self.world)
    }
    fn max_hit_points(&mut self) -> i32 {
        self.unit.with_views(self.world, |v| effect_views::max_hit_points(v.source()))
    }
    fn unit_point(&mut self) -> Ge3DPoint {
        self.ask().unit_point(self.world)
    }
    fn part_sound(&mut self, location: Ge3DPoint, frame: u32, changed: bool, part0: bool) {
        effect_sound::part(self.call, location, frame, changed, part0, self.world)
    }
}

impl QuakeHost for LiveHost<'_> {
    fn ground_point(&mut self, point: &Ge3DPoint) -> Ge3DPoint {
        effect_world::ground(self.world, point)
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        effect_reads::terrain(self.world).is_space_tile(x, y)
    }
}

impl RisingHost for LiveHost<'_> {
    fn unit_position(&mut self) -> Ge3DPoint {
        self.ask().unit_position(self.world)
    }
    fn model_height(&mut self) -> f32 {
        self.ask().model_height()
    }
    fn create_line(&mut self, start: &Ge3DPoint, direction: &GeVector, linked: u32) {
        let _ = self.send_linked(if linked == 1 { 0 } else { 1 }, *start, *direction);
    }
}

impl ShockwaveHost for LiveHost<'_> {
    fn spawn_point(&mut self, kind: TagKind) -> Ge3DPoint {
        self.ask().spawn_point(kind, self.world)
    }
}

impl SpriteHost for LiveHost<'_> {
    fn tag_count(&mut self, kind: TagKind) -> u32 {
        self.ask().tag_count(kind, self.world)
    }
    fn tag_point(&mut self, kind: TagKind, index: u32) -> Option<Ge3DPoint> {
        self.ask().tag_point(kind, index, self.world)
    }
    fn weapon_point(&mut self) -> Ge3DPoint {
        use ee_sim::world::effect_store::launch::{weapon_point, WeaponSite};
        self.unit.read(self.world, |world, unit| weapon_point(world, &unit, WeaponSite::MuzzleFlash).0)
    }
    fn has_complex(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::has_complex(v.world, v.source()))
    }
    fn default_point(&mut self) -> Ge3DPoint {
        self.ask().default_point(self.world)
    }
    fn stats_scale(&mut self) -> f32 {
        self.unit.with_views(self.world, |v| effect_views::unit_scale(v.source()))
    }
    fn part_sound(&mut self, location: Ge3DPoint, frame: u32, changed: bool, part0: bool) {
        effect_sound::part(self.call, location, frame, changed, part0, self.world)
    }
}

impl RippleHost for LiveHost<'_> {
    fn tile_blocked(&mut self, x: i32, y: i32) -> bool {
        effect_world::tile_blocked(self.world, x, y)
    }
}

impl TracerHost for LiveHost<'_> {
    fn tracer_ends(&mut self, weapon: u32, target_point: Ge3DPoint) -> EeGfxTracerEnds {
        let impact = self.call.tick.and_then(|tick| tick.linked_impact);
        let (ends, at) = self.ask().tracer_ends(weapon, target_point, impact, self.world);
        self.call.impact_at.set(at);
        ends
    }
    fn tracer_saved_target(&mut self, target: Option<u32>) {
        self.call.edit_head(|head| head.target = EffectUnitSlot::Saved(target));
    }
    fn tracer_target_id(&mut self) -> Option<u32> {
        self.ask().tracer_target_id(self.world)
    }
}

impl VentHost for LiveHost<'_> {
    fn unit_position(&mut self) -> Ge3DPoint {
        self.ask().unit_position(self.world)
    }
    fn place_linked(&mut self, point: &Ge3DPoint) {
        if self.graphic().linked(0).is_some() {
            let _ = self.place_first_linked(*point);
        }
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
    fn unit_class_scale(&mut self) -> f32 {
        self.unit.with_views(self.world, |v| effect_views::unit_class_scale(v.world, v.source()))
    }
}

impl VolcanoHost for LiveHost<'_> {
    fn volcano_build(
        &mut self,
        r: &mut EffectBase,
        area: &mut EeGfxVolcanoArea,
        mesh: &mut EeGfxVolcanoMesh,
    ) -> OpResult {
        effect_volcano::shape_on_map(self.unit.token, self.call, (r, area), mesh, self.world)
    }
}

impl VortexHost for LiveHost<'_> {
    fn has_complex(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::has_complex(v.world, v.source()))
    }
}

impl EnergyWallHost for LiveHost<'_> {
    fn complex_position(&mut self) -> Ge3DPoint {
        self.ask().complex_position(self.world)
    }
    fn wall_gate_posts(&mut self) -> Option<(Ge3DPoint, Ge3DPoint)> {
        effect_world::wall_gate_posts(self.call, self.world)
    }
    fn gate_open(&mut self) -> Option<f32> {
        self.ask().gate_open(self.world)
    }
    fn player_color(&mut self) -> EeGfxColor {
        self.unit.with_views(self.world, |v| effect_views::player_color(v.world, v.source()))
    }
    fn unit_hidden(&mut self) -> bool {
        self.unit.with_views(self.world, |v| effect_views::unit_hidden(v.world, v.source(), v.player()))
    }
}

impl WeatherHost for LiveHost<'_> {
    fn rain_sounds(&mut self, r: &EffectOf<'_, EeGfxEffectStorm>, start: bool, thunder: Option<Thunder>) {
        effect_sound::rain(self.call, r, start, thunder, self.world)
    }
}

impl SmokeGeneratorHost for LiveHost<'_> {
    fn smoke_unit(&mut self, kind: GraphicKind) -> EeGfxSmokeUnit {
        self.ask().smoke_unit(kind, self.world)
    }
}

impl SmokeHost for LiveHost<'_> {
    fn tag_point(&mut self, i: u32) -> Ge3DPoint {
        self.ask().smoke_tag_point(i, self.world)
    }
    fn place(&mut self, point: Ge3DPoint) -> OpResult {
        self.place_first_linked(point)
    }
    fn line(&mut self, start: Ge3DPoint, direction: Ge3DPoint) {
        let _ = self.send_linked(0, start, GeVector::new(direction.x, direction.y, direction.z));
    }
}

impl EmitterHost for LiveHost<'_> {
    fn line(&mut self, start: Ge3DPoint, direction: Ge3DPoint) -> OpResult {
        self.send_linked(0, start, GeVector { x: direction.x, y: direction.y, z: direction.z })
    }
}

impl WallHost for LiveHost<'_> {
    fn wall_piece(&mut self, x: i32, y: i32) -> Option<f32> {
        effect_world::wall_piece(self.call, x, y, self.world)
    }
}

impl StormHost for LiveHost<'_> {
    fn is_water(&mut self, x: i32, y: i32) -> bool {
        effect_world::is_water(self.world, x, y)
    }
    fn ground_z(&mut self, x: i32, y: i32) -> f32 {
        effect_reads::terrain(self.world).z(x as u32, y as u32)
    }
}

impl RainHost for LiveHost<'_> {
    fn ripple(&mut self, x: f32, y: f32) {
        let token = self.unit.token;
        let ripple = token.session.graphic_effects.id(13);
        let _ = effect_obj::place(token, ripple, Ge3DPoint::new(x, y, 0.0), self.world);
    }
}

/// One operation of the effect's family. Only four families draw into the frame's list as they are queued.
pub(super) fn effect(
    op: EffectOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut LiveHost<'_>,
    system: Option<&mut System>,
) -> OpResult {
    let EeGfxEffectRecord { base, own } = r;
    match own {
        S::Confirm(own) => effect_confirm::confirm(op, &mut EffectOf { base, own }, g, h),
        S::Shockwave(own) => effect_shockwave::shockwave(op, &mut EffectOf { base, own }, g, h),
        S::Parts(own) => effect_parts::parts(op, &mut EffectOf { base, own }, g, h),
        S::Plume(own) => effect_parts::plume(op, &mut EffectOf { base, own }, g, h),
        S::Trail(own) => effect_trail::trail(op, &mut EffectOf { base, own }, g, h),
        S::Vortex(own) => effect_vortex::vortex(op, &mut EffectOf { base, own }, g, h),
        S::Marching(own) => effect_icons::marching(op, &mut EffectOf { base, own }, g, h),
        S::Glow(own) => effect_glow::glow(op, &mut EffectOf { base, own }, g, h),
        S::Decal(own) => effect_decal::decal(op, &mut EffectOf { base, own }, g, h),
        S::Particle2d(own) => effect_decal::particle(op, &mut EffectOf { base, own }, g, h),
        S::Ripple(own) => effect_sprite::ripple(op, &mut EffectOf { base, own }, g, h),
        S::Sprite(own) => effect_sprite::sprite(op, &mut EffectOf { base, own }, g, h),
        S::Volcano(own) => drawn_by(op, system, |l| effect_volcano::volcano(op, &mut EffectOf { base, own }, g, h, l)),
        S::Storm(own) => drawn_by(op, system, |l| effect_weather::weather(op, &mut EffectOf { base, own }, g, h, l)),
        S::Rising(own) => effect_rising::rising(op, &mut EffectOf { base, own }, g, h),
        S::Follow(own) => effect_follow::follow(op, &mut EffectOf { base, own }, g, h),
        S::Shot(own) => effect_shot::shot(op, &mut EffectOf { base, own }, g, h),
        S::Beam(own) => effect_beam::beam(op, &mut EffectOf { base, own }, g, h),
        S::Aged(own) => effect_aged::aged(op, &mut EffectOf { base, own }, g, h),
        S::Additive(own) => effect_additive::additive(op, &mut EffectOf { base, own }, g, h),
        S::Orbit(own) => effect_orbit::orbit(op, &mut EffectOf { base, own }, g, h),
        S::Hurricane(own) => effect_hurricane::hurricane(op, &mut EffectOf { base, own }, g, h),
        S::Blast(own) => effect_nuclear::blast(op, &mut EffectOf { base, own }, g, h),
        S::Multi(own) => effect_multi::multi(op, &mut EffectOf { base, own }, g, h),
        S::Wall(own) => effect_wall::wall(op, &mut EffectOf { base, own }, g, h),
        S::Vent(own) => effect_vent::damage_vent(op, &mut EffectOf { base, own }, g, h),
        S::Icon(own) => effect_icon::icon(op, &mut EffectOf { base, own }, g, h),
        S::Tracer(own) => effect_tracer::tracer(op, &mut EffectOf { base, own }, g, h),
        S::Farm(own) => drawn_by(op, system, |l| effect_farm::farm_effect(op, &mut EffectOf { base, own }, g, h, l)),
        S::Quake(own) => drawn_by(op, system, |l| effect_quake::quake(op, &mut EffectOf { base, own }, g, h, l)),
        S::Smoke(own) => effect_smoke::smoke(op, &mut EffectOf { base, own }, g, h),
        S::Particle3d(own) => effect_particles::particle(op, &mut EffectOf { base, own }, g, h),
        S::Emitter(own) => effect_particles::emitter(op, &mut EffectOf { base, own }, g, h),
        S::March(own) => effect_particles::march(op, &mut EffectOf { base, own }, g, h),
        // the damage controller draws nothing and sets up nothing; its manager steps it
        S::Damaged(_) if op == EffectOp::Queue => Err(Stop::Unseen),
        S::Damaged(_) | S::None => Ok(()),
    }
}

/// `f` with a list in the held graphics system ([`System::drawn`]), else with one that can neither build nor
/// read a model.
fn drawn_by(op: EffectOp, system: Option<&mut System>, f: impl FnOnce(&mut DrawList<'_>) -> OpResult) -> OpResult {
    match system {
        Some(system) => system.drawn(f),
        None => {
            let mut list = DrawList::unread(Resources::Live);
            let result = f(&mut list);
            debug_assert!(op.has_renderer() || list.items().is_empty(), "an effect built or drew in {op:?}");
            result
        }
    }
}

/// The family's `Load` or `Save` after the base's, whose result is `before` (a flat effect's is not looked at).
pub(super) fn effect_file<F: FileIo>(
    load: bool,
    before: Result<()>,
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    version: SaveVersion,
    h: &mut LiveHost<'_>,
) -> Result<()> {
    let EeGfxEffectRecord { base, own } = r;
    match own {
        S::Shockwave(own) => effect_shockwave::shockwave_file(load, &mut EffectOf { base, own }, f, h),
        S::Parts(own) => effect_parts::parts_file(load, &mut EffectOf { base, own }, f, h),
        S::Plume(own) => effect_parts::plume_file(load, &mut EffectOf { base, own }, f, h),
        S::Trail(own) => effect_trail::trail_file(load, &mut EffectOf { base, own }, f, h),
        S::Vortex(own) => effect_vortex::vortex_file(load, &mut EffectOf { base, own }, f, h),
        S::Marching(own) => effect_icons::marching_file(load, &mut EffectOf { base, own }, f, h),
        S::Glow(own) => effect_glow::glow_file(load, &mut EffectOf { base, own }, f),
        S::Decal(own) => effect_decal::decal_file(load, &mut EffectOf { base, own }, f, h),
        S::Particle2d(own) => effect_decal::particle_file(load, &mut EffectOf { base, own }, f, version, h),
        S::Ripple(own) => effect_sprite::ripple_file(load, &mut EffectOf { base, own }, f, h),
        S::Sprite(own) => effect_sprite::sprite_file(load, &mut EffectOf { base, own }, f, version, h),
        S::Volcano(own) => effect_volcano::volcano_file(load, &mut EffectOf { base, own }, f, h),
        S::Storm(own) => effect_weather::weather_file(load, before, &mut EffectOf { base, own }, f),
        S::Rising(own) => effect_rising::rising_file(load, before, &mut EffectOf { base, own }, f),
        S::Follow(own) => effect_follow::follow_file(load, before, &mut EffectOf { base, own }, f, version, h),
        S::Shot(own) => effect_shot::shot_file(load, &mut EffectOf { base, own }, f, h),
        S::Beam(own) => effect_beam::beam_file(load, before, &mut EffectOf { base, own }, f, h),
        S::Aged(own) => effect_aged::aged_file(load, &mut EffectOf { base, own }, f, h),
        S::Additive(_) => effect_additive::additive_file(load, before, h),
        S::Orbit(own) => effect_orbit::orbit_file(load, &mut EffectOf { base, own }, f, h),
        S::Hurricane(own) => effect_hurricane::hurricane_file(load, &mut EffectOf { base, own }, f, h),
        S::Blast(own) => effect_nuclear::blast_file(load, &mut EffectOf { base, own }, f, h),
        S::Wall(own) => effect_wall::wall_file(load, before, &mut EffectOf { base, own }, f, version, h),
        S::Vent(_) => effect_vent::vent_file(load, before, h),
        S::Icon(own) => effect_icon::icon_file(load, before, &mut EffectOf { base, own }, f),
        S::Tracer(own) => effect_tracer::tracer_file(load, before, &mut EffectOf { base, own }, f, version, h),
        S::Farm(own) => effect_farm::farm_file(load, &mut EffectOf { base, own }, f, version, h),
        S::Quake(own) => effect_quake::quake_file(load, &mut EffectOf { base, own }, f, h),
        S::Smoke(own) => effect_smoke::smoke_file(load, &mut EffectOf { base, own }, f),
        S::Particle3d(own) => effect_particles::particle_file(load, &mut EffectOf { base, own }, f, version, h),
        S::Emitter(own) => effect_particles::emitter_file(load, &mut EffectOf { base, own }, f),
        S::March(own) => effect_particles::march_file(load, before, &mut EffectOf { base, own }, f, h),
        // nothing of their own
        S::Multi(_) => before,
        S::Confirm(_) | S::Damaged(_) => Ok(()),
        S::None => before,
    }
}
