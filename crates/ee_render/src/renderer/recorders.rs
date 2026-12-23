//! What the draws record into the frame, for a caller that holds the graphics system: the blocks of the shadows, models
//! and effects, a model's draw in or outside a block, an effect's quads, and the 2D over the world (bars, lines, labels,
//! the selection box). A block's draws are drawn at its end, the lines and the selection box at once, the bars and
//! labels with the next [`System::flush_world2d`].
//!
//! The viewport is the frame's ([`FrameViewport`](crate::camera::FrameViewport)), and so are the player's settings
//! ([`SceneSettings`]).

use ee_base::math::types::GeRectangle;
use ee_sim::geom::viewport::GeViewport;

use super::effects::{EffectBatchKind, EffectVertex};
use super::frame::{Rect, Rgba};
use super::model_store::{MaterialDrawOverride, ModelDrawState, ModelId, ModelView};
use super::sky::viewport_pixels;
use super::system::System;
use super::terrain::{scene_matrices, TerrainSampler};
use super::textures::{TextureLoad, TextureStage};
use super::world2d::{BarSlot, World2dAlign, World2dLabel};
use super::{Pass, RecordTarget, Renderer};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::raster::{EeGfxLabel, EeGfxModel, EeGfxScreenLine, EeGfxTexture, LabelFont};
use crate::gfx::units::label_targets;
use crate::model_cache::RenderEntries;

/// The texture of the building placement's dotted lines.
const DOTTED_LINE: &str = "textures\\DottedLine";

/// How the player's settings show the models: the view's projection and their textures' sampling.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawView {
    pub orthographic: bool,
    pub sampler: TerrainSampler,
}

impl DrawView {
    /// The settings' view: `trilinear` and the texture `filtering` as in [`TerrainSampler::for_settings`], the MIP
    /// level's bias each texture's own.
    pub fn for_settings(orthographic: bool, trilinear: bool, filtering: u32) -> Self {
        let sampler = TerrainSampler { lod_bias: 0.0, ..TerrainSampler::for_settings(trilinear, filtering) };
        Self { orthographic, sampler }
    }
}

/// What the player's settings ask of a frame's 3D scene.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneSettings {
    pub view: DrawView,
    /// whether the units are lit
    pub unit_lighting: bool,
    /// how far the camera may zoom out: the fog's band widens with it
    pub zoom_lock: f32,
    /// where the fog starts, as a part of the view's distance, when a mod says it (None: the game's own band)
    pub fog_start: Option<f32>,
}

fn pixels(r: &GeRectangle) -> [u32; 4] {
    viewport_pixels([r.left, r.top, r.right, r.bottom])
}

fn rect(r: &GeRectangle) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

fn rgba(c: EeGfxColor) -> Rgba {
    Rgba::new(c.red, c.green, c.blue, 1.0)
}

impl RecordTarget {
    /// The pass that draws a block's records.
    fn pass(self) -> Option<Pass> {
        match self {
            Self::None => None,
            Self::Shadows => Some(Pass::Shadows),
            Self::Models => Some(Pass::Models),
            Self::Effects => Some(Pass::Effects),
        }
    }
}

impl Renderer {
    /// The frame's camera as a model's walk culls and picks its details with it.
    fn model_view(&self) -> ModelView {
        ModelView::from_viewport(&self.media().camera.frame.snapshot(), self.scene_settings().view.orthographic)
    }
}

impl System {
    /// Runs `pass` into the current frame's targets.
    pub fn run_pass(&mut self, pass: Pass) {
        self.draw_into_frame(&mut |r, targets| {
            r.run_pass(pass, Some(targets));
        });
    }

    /// Draws the recorded 2D over the world, if there is any.
    pub fn flush_world2d(&mut self) {
        if self.renderer().frame_mut().is_some_and(|f| !f.world2d.is_empty()) {
            self.run_pass(Pass::World2d);
        }
    }

    /// `viewport` set for the 3D scene (its view rectangle and depth range) and, its rectangle, for the frame's clears.
    pub fn set_scene_viewport(&mut self, viewport: &GeViewport) {
        self.set_view(viewport.view_rectangle);
        let (near, far) = (viewport.near_depth, viewport.far_depth);
        self.renderer().scene_state_mut().set_viewport(viewport.view_rectangle, near, far);
    }

    /// The depths the frame's viewport draws between from now.
    pub fn set_depth_range(&mut self, near: f32, far: f32) {
        let viewport = self.renderer().media().camera.frame.set_depth_range(near, far);
        self.set_scene_viewport(&viewport);
    }

    // ---- the blocks

    /// A scene block's recording begins: into `target` from now, with the frame's viewport and settings.
    pub fn begin_block(&mut self, target: RecordTarget) {
        let viewport = self.renderer().media().camera.frame.snapshot();
        let r = self.renderer();
        r.set_recording(target);
        if r.recording() != target {
            return;
        }
        let view = r.scene_settings().view;
        let pixels = pixels(&viewport.view_rectangle);
        let matrices = scene_matrices(&viewport, view.orthographic);
        let Some(f) = r.frame_mut() else { return };
        let draws = match target {
            RecordTarget::Shadows => {
                f.shadows.sampler = view.sampler;
                &mut f.shadows.draws
            }
            RecordTarget::Models => {
                f.model_sampler = view.sampler;
                &mut f.models
            }
            RecordTarget::Effects => {
                f.effects.sampler = view.sampler;
                &mut f.effects.models
            }
            RecordTarget::None => return,
        };
        (draws.camera_inverse, draws.camera_to_clip) = matrices;
        draws.viewport = pixels;
    }

    /// A scene block ends: what `target` recorded is drawn now. Nothing when another block has begun since.
    pub fn end_block(&mut self, target: RecordTarget) {
        let r = self.renderer();
        if r.recording() == target {
            r.set_recording(RecordTarget::None);
            if let Some(pass) = target.pass() {
                self.run_pass(pass);
            }
        }
    }

    /// An effect's quads with `texture`, in the effects' block (outside it none are recorded).
    pub fn record_batch(&mut self, batch: EffectBatchKind, vertices: &[EffectVertex], texture: EeGfxTexture) {
        let r = self.renderer();
        if vertices.len() < 4 || r.recording() != RecordTarget::Effects {
            return;
        }
        let state = r.model_state();
        let (texture, stage) = texture
            .material()
            .and_then(|m| r.texture_library().animated().resolve(m))
            .unwrap_or((None, TextureStage::default()));
        let Some(frame) = r.frame_mut() else { return };
        let TextureStage { mip_map_bias, address_mode, color_mode, alpha_mode } = stage;
        frame.effects.push_quad_batch(
            batch,
            vertices,
            texture,
            state,
            mip_map_bias,
            address_mode,
            color_mode,
            alpha_mode,
        );
    }

    // ---- the models

    /// A model's draw with `detail`: recorded into the block in progress, else drawn now by itself.
    pub fn draw_model(&mut self, model: EeGfxModel, detail: f32) {
        if model.is_null() {
            return;
        }
        let target = self.renderer().recording();
        if target != RecordTarget::None {
            self.record_model(model, detail, target);
            return;
        }
        self.models_view();
        self.record_model(model, detail, RecordTarget::Models);
        self.draw_recorded_models();
    }

    /// A model built in Rust drawn now by itself with the state `draw` and, when it has one, `texture`, not with the
    /// model's own transform, frame and materials.
    pub fn draw_model_with_state(
        &mut self,
        model: EeGfxModel,
        mut draw: ModelDrawState,
        texture: EeGfxTexture,
        detail: f32,
    ) {
        let EeGfxModel::Built(id) = model else { return };
        if draw.materials.is_empty() && !texture.is_none() {
            draw.materials
                .push(MaterialDrawOverride { texture: Some(texture.material()), ..MaterialDrawOverride::default() });
        }
        self.models_view();
        let r = self.renderer();
        let camera = r.model_view();
        let state = r.model_state();
        r.built_models_mut().set_draw_state(id, draw);
        r.record_built_for(RecordTarget::Models, id, &camera, detail, state);
        self.draw_recorded_models();
    }

    /// The camera, viewport and sampling of the models drawn outside a block.
    fn models_view(&mut self) {
        let r = self.renderer();
        let viewport = r.media().camera.frame.snapshot();
        let view = r.scene_settings().view;
        if let Some(f) = r.frame_mut() {
            (f.models.camera_inverse, f.models.camera_to_clip) = scene_matrices(&viewport, view.orthographic);
            f.models.viewport = pixels(&viewport.view_rectangle);
            f.model_sampler = view.sampler;
        }
    }

    fn draw_recorded_models(&mut self) {
        if self.renderer().frame_mut().is_some_and(|f| !f.models.pieces.is_empty()) {
            self.run_pass(Pass::Models);
        }
    }

    fn record_model(&mut self, model: EeGfxModel, detail: f32, target: RecordTarget) {
        let r = self.renderer();
        let view = r.model_view();
        let state = r.model_state();
        let handle = match model {
            // a model built in Rust is the renderer's: its draw is recorded from its table
            EeGfxModel::Built(id) => {
                r.record_built_for(target, id, &view, detail, state);
                return;
            }
            EeGfxModel::Loaded(h) => h,
            EeGfxModel::None => return,
        };
        // The draw's per-frame state (transforms, scale, opacity, frames, material textures and colours, the
        // sub-models' sparse overrides, the vertex edits) is the root's draw state: nothing of it is read from the
        // meshes here.
        let Some(entries) = r.media().models.render_entries(handle) else { return };
        let is_static = entries.static_id.is_some_and(|id| r.model_store().is_static(id));
        let Some(first) = r.media().models.draw_view(handle, false) else { return };
        let plan = plan_model_slot(target, entries.static_id, is_static, first.loaded, entries.dynamic_id);
        // A static model in `ModelStore` draws its preloaded meshes; the rest (and every effect's draw, whose vertex
        // edits change its frame 0) build their `LoadedModel` from the cache's meshes, reusing it while the nodes'
        // `MeshKey`s are unchanged.
        let (model_id, draw) = if let ModelSlotPlan::UseStatic(id) = plan {
            (Some(id), first.draw)
        } else {
            let Some(full) = r.media().models.draw_view(handle, true) else { return };
            let resolved = if let ModelSlotPlan::SyncDynamic(existing) = plan {
                let keys = full.keys();
                r.sync_dynamic_model(existing, &keys, |meshes| full.loaded_model(meshes))
            } else {
                r.register_static_loaded(|meshes| full.loaded_model(meshes))
            };
            r.media().models.set_render_entries(handle, apply_model_slot(entries, plan, resolved));
            (resolved, full.draw)
        };
        if let Some(model_id) = model_id {
            r.record_model_for(target, model_id, &draw, &view, detail, state);
        }
    }

    // ---- the 2D over the world

    /// The rectangle (none: as it was) and corner colours (none: as they were) of the bars drawn from `slot`.
    pub fn set_bar(&mut self, slot: BarSlot, area: Option<GeRectangle>, colors: Option<[EeGfxColor; 4]>) {
        self.renderer().set_bar_slot(slot, area.as_ref().map(rect), colors.map(|c| c.map(rgba)));
    }

    /// The bar of `slot` as it is set now.
    pub fn record_bar(&mut self, slot: BarSlot) {
        self.world2d_view();
        self.renderer().push_bar_slot(slot);
    }

    /// The building placement's dotted lines, drawn now, from the texture coordinate `start_u` to `end_u`.
    pub fn draw_placement_lines(&mut self, lines: &[EeGfxScreenLine], start_u: f32, end_u: f32) {
        self.world2d_view();
        let r = self.renderer();
        let textures = r.texture_library().clone();
        if let Some(frame) = r.frame_mut() {
            let load = TextureLoad { drop_levels: 0, mip_maps: false, opaque: true };
            let dots = textures.named(DOTTED_LINE, load, || textures.picture(DOTTED_LINE));
            for l in lines {
                let (start, end) = ([l.start.x, l.start.y], [l.end.x, l.end.y]);
                frame.world2d.push_placement_line(start, end, rgba(l.color), start_u, end_u, dots);
            }
        }
        self.flush_world2d();
    }

    /// An effect's screen line (the marching order's), from `start` to `end` in the scene viewport's pixels, its opacity
    /// going from the first to the second, drawn now.
    pub fn draw_effect_line(&mut self, start: [f32; 2], end: [f32; 2], opacity: (f32, f32)) {
        let r = self.renderer();
        // drawn in the scene's states as the effect left them: its graphic object's alpha test
        let alpha_test = r.scene_state_mut().alpha_test();
        if let Some(frame) = r.frame_mut() {
            // the viewport of the effects' block (this frame's main view): the line is an effect's
            frame.world2d.viewport = Some(frame.effects.models.viewport);
            frame.world2d.push_effect_line(start, end, opacity, alpha_test);
        }
        self.flush_world2d();
    }

    /// A text centred on `x`, y its top, drawn once in each of `clips`.
    pub fn record_label(
        &mut self,
        text: &[u8],
        (x, y): (f32, f32),
        color: EeGfxColor,
        font: LabelFont,
        clips: &[GeRectangle],
    ) {
        if text.is_empty() {
            return;
        }
        let label = World2dLabel {
            text: String::from_utf8_lossy(text).into_owned(),
            x,
            y,
            color: rgba(color),
            font_height: i32::from(font.height()),
            bold: false,
            shadow: true,
            align: World2dAlign::Center,
            clips: clips.iter().map(rect).collect(),
        };
        if let Some(f) = self.renderer().frame_mut() {
            f.world2d.push_label(label);
        }
    }

    /// A text over the scene (the 3D goal's): Tahoma 10, clipped to the scene's view.
    pub fn record_scene_text(&mut self, text: &[u8], at: (f32, f32), color: EeGfxColor) {
        let view = self.renderer().scene_state().view_rectangle;
        self.record_label(text, at, color, LabelFont::Tahoma10, &[view]);
    }

    /// A unit's label, in the clips `label_targets` gives for its height: the main game form's view and strip, or the
    /// scenario editor's view (none under the free camera).
    pub fn record_unit_label(&mut self, l: &EeGfxLabel<'_>) {
        let free_camera = self.renderer().media().camera.free();
        let rects = [*l.view, *l.strip];
        let clips = label_clips(&rects, l.y, f32::from(l.font.height()), l.bottom, free_camera);
        self.record_label(l.text, (l.x, l.y), l.color, l.font, clips);
    }

    /// The lasso's selection box (four shadow edges, then four foreground edges, each `[x0, y0, x1, y1]`), drawn now.
    pub fn draw_selection_box(&mut self, segments: &[[f32; 4]; 8]) {
        if let Some(f) = self.renderer().frame_mut() {
            f.world2d.push_selection_box(segments);
        }
        self.flush_world2d();
    }

    /// The 2D over the world is in the frame's viewport from now.
    fn world2d_view(&mut self) {
        let r = self.renderer();
        let pixels = pixels(&r.media().camera.frame.snapshot().view_rectangle);
        if let Some(frame) = r.frame_mut() {
            frame.world2d.viewport = Some(pixels);
        }
    }
}

/// A label crossing the boundary is drawn once in each clip, in view then strip order.
fn label_clips(rects: &[GeRectangle; 2], y: f32, height: f32, bottom: f32, free_camera: bool) -> &[GeRectangle] {
    match label_targets(y, height, bottom, free_camera) {
        1 | 4 => &rects[..1],
        2 => &rects[1..],
        3 => rects,
        _ => &[],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModelSlotPlan {
    /// Reuse the model's existing static `ModelStore` entry without rebuilding procedural meshes.
    UseStatic(ModelId),
    /// Lazily register the static `LoadedModel` and store its id in the static entry.
    RegisterStatic,
    /// Sync through the separate dynamic entry (never touching the static one).
    SyncDynamic(Option<ModelId>),
}

/// How [`System::record_model`] resolves a model's `ModelStore` entry for `target`.
///
/// The effects always go through the dynamic entry (even for a static-loaded model whose entry is already static in
/// `ModelStore`): effect models (such as the volcano crater's lava dome) change their texture coordinates every frame
/// and must never reuse or overwrite the static entry.
fn plan_model_slot(
    target: RecordTarget,
    existing_id: Option<ModelId>,
    existing_id_is_static: bool,
    is_static_loaded: bool,
    existing_dyn: Option<ModelId>,
) -> ModelSlotPlan {
    if target != RecordTarget::Effects {
        if let Some(id) = existing_id.filter(|_| existing_id_is_static) {
            return ModelSlotPlan::UseStatic(id);
        }
        if is_static_loaded && existing_id.is_none() {
            return ModelSlotPlan::RegisterStatic;
        }
    }
    ModelSlotPlan::SyncDynamic(existing_dyn)
}

/// The root's renderer entries after `plan` resolved `resolved`: only the static entry for `RegisterStatic` (when one
/// was registered), only the dynamic entry for `SyncDynamic`.
fn apply_model_slot(mut entries: RenderEntries, plan: ModelSlotPlan, resolved: Option<ModelId>) -> RenderEntries {
    match plan {
        ModelSlotPlan::UseStatic(_) => {}
        ModelSlotPlan::RegisterStatic => {
            if resolved.is_some() {
                entries.static_id = resolved;
            }
        }
        ModelSlotPlan::SyncDynamic(_) => entries.dynamic_id = resolved,
    }
    entries
}

#[cfg(test)]
#[path = "recorders_tests.rs"]
mod tests;
