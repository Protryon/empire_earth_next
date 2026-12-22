//! The Graphics Thread's other render objects' bodies (were EEROUserInterface.cpp, EEUnitPicker.cpp's EEROWater,
//! EEROGroundShadows.cpp, EEROTerrain.cpp, EERenderSnapshot.cpp, EEMouse.cpp, EERenderCapture.cpp): the UI's frame,
//! z-buffer clears and polygons, the water's pass, the ground shadows' lists, the terrain's frame, sky media and
//! scene, the render snapshot, the mouse's extra pointers and RFIL's fill. Each C++ call or member is a case of
//! EERenderSnapshot.cpp's `EERoViewsOp` or EEMouse.cpp's `EEMouseOp`; the draws themselves are ee_gfx's.
//!
//! Only a game with a window runs the draws (the tour, gates.sh); RFIL's fill runs under its capture only.

use ee_render::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, OnceLock};

use ee_base::math::types::{GeRectangle, GeTransformation};
use ee_base::math::um::floor;
use ee_render::gfx::lighting::EeGfxLighting;
use ee_render::gfx::rfil;
use ee_render::gfx::ro_terrain::{self, EeGfxTerrainFrame, EeGfxTerrainMedia, EeGfxTerrainScene};
use ee_render::gfx::shadows::{EeGfxShadow, EeGfxShadowScene, EeGfxUnitShadow};
use ee_render::renderer::terrain_state::TerrainRender;
#[cfg(not(test))]
use ee_sim::terrain::TerrainField;
use ee_sim::world::map_fields::EeMapColoredRectangle;

use super::rast::{frame_viewport, rast, scene_in};
use super::render_object::apply_lighting;
use super::ro_lists::{Layer, RenderMap};
use super::ro_raster::raster_table as raster;
use super::ro_units::RU_UNIT_PANEL_ACTIVE;
use super::P;
use ee_render::renderer::system::System;

/// The panel corners of the UI's z-buffer clears (.rdata 0x441c00..: the unit panel's right, the panels' top, the
/// right panel's left, as fractions of the game window).
const GU_UNIT_PANEL_RIGHT: f32 = 0.17;
const GU_PANEL_TOP: f32 = 0.716_666_64;
const GU_RIGHT_PANEL_LEFT: f32 = 0.8275;
/// The UI state of the free camera's full-window view (no panel clears).
const GU_STATE_NO_PANELS: i64 = 0x11;
/// `kUnitCategorySubmergedNaval`: no ground shadow.
const GS_SUBMERGED_NAVAL: i32 = 0xa;

// ---- EEROUserInterface

/// EEROUserInterface::FrameStarting: the UI's frame data copied, and whether the unit panel is shown (the current
/// player has a selected unit or a viewed unit).
pub fn ui_frame_starting(_owner: &dyn ee_sim::world::game_hooks::GameWorld, sim_world: &mut ee_sim::World) {
    crate::ui_runtime::ui_objects::copy_forms(sim_world);
    let player = crate::gamecpp::map::local_player(sim_world);
    let active = player != 0
        && (super::message::with_selected_members(
            player,
            |members| members.first().copied().unwrap_or(0) != 0,
            sim_world,
        ) || super::records::with_player(
            crate::gamecpp::map::local_player(sim_world),
            |p| p.objects.mSelectedViewedUnit,
            sim_world,
        )
        .raw()
            != 0);
    RU_UNIT_PANEL_ACTIVE.store(active, Ordering::Relaxed);
}

/// EEROUserInterface::SceneStarting: the z buffer cleared under the bottom-right panel, and under the unit panel when
/// it is shown, so the world draws behind them (not with the free camera or in UI state 0x11).
pub fn ui_scene_starting(g: &mut System, camera: &ee_sim::world::camera_targets::CameraTargets) {
    let zero = frame_viewport(g).view_rectangle;
    if camera.free() || super::records::with_main_form(|m| i64::from(m.mUIState)).unwrap_or(0) == GU_STATE_NO_PANELS {
        return;
    }
    let width = (super::records::with_settings(|s| s.mGameWindowWidth) as i64) as u32 as f32;
    let height = (super::records::with_settings(|s| s.mGameWindowHeight) as i64) as u32 as f32;
    let mut rectangle = GeRectangle {
        left: width * GU_RIGHT_PANEL_LEFT,
        top: height * GU_PANEL_TOP,
        right: zero.right,
        bottom: zero.bottom,
    };
    rast().clear_z_on(&mut g.gx(), 0.0, &rectangle);
    if !RU_UNIT_PANEL_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    rectangle.left = 0.0;
    rectangle.top = height * GU_PANEL_TOP;
    rectangle.right = width * GU_UNIT_PANEL_RIGHT;
    rectangle.bottom = zero.bottom;
    rast().clear_z_on(&mut g.gx(), 0.0, &rectangle);
}

// ---- EEROWater

/// EEROWater::RenderScene: the water over the terrain (alpha-blended, z test only, no culling, no lighting, the
/// scene's fog; drawn by the wgpu renderer), then the effects' water pass (queue 6); the alpha
/// reference restored.
pub fn water_render_scene(g: &mut System, owner: &crate::sim_world::WorldCell) {
    let alpha_ref = scene_in(g, |s| {
        let alpha_ref = s.alpha_ref;
        s.alpha_ref = 0.0;
        s.blending = (BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
        s.z_buffer = ZBufferMode::TestOnly;
        s.z_compare = CompareFunction::LessEqual;
        s.shading_color_source = 1;
        s.culling = CullMode::None;
        alpha_ref
    });
    let (off, fog) = (
        super::render_object::lighting_ops(EeGfxLighting::Off),
        super::render_object::lighting_ops(EeGfxLighting::SceneFog),
    );
    let r = g.renderer();
    [off, fog].iter().for_each(|ops| apply_lighting(r, ops));
    let map = snapshot().map;
    if map != 0 {
        draw_water(g, &owner.terrain_views.read(map));
    }
    super::effect_queues_draw_in(g, super::EffectQueue::Water);
    scene_in(g, |s| s.alpha_ref = alpha_ref);
}

/// Draws the water through the wgpu terrain pass, from the frame's terrain.
#[cfg(not(test))]
fn draw_water(g: &mut System, render: &TerrainRender) {
    wa_water_frame(g, render);
    crate::rts::frame::run_pass(g, ee_render::renderer::Pass::Water);
}
#[cfg(test)]
fn draw_water(_: &mut System, _: &TerrainRender) {}

/// The new renderer's water this frame (docs/progress/renderer-simplification-plan.md R3.3), at
/// the water's scene (after the water's frame start stepped its animation): the plan's water polygons over the
/// frame's terrain window, each water material's texture (its animation frame), the water's lit colour.
#[cfg(not(test))]
fn wa_water_frame(g: &mut System, mesh: &TerrainRender) {
    use ee_render::renderer::water::{water_color, water_draw};
    let r = g.renderer();
    if !r.frame_mut().is_some_and(|f| f.terrain.is_some()) {
        return;
    }
    let named: Vec<_> = mesh.water_textures().into_iter().map(|t| te_texture_named(r, t)).collect();
    {
        let textures: Vec<_> = named
            .iter()
            .map(|n| {
                n.as_ref().and_then(|(name, load, packed)| {
                    r.texture_library().textures().named(name, *load, || pass_texture_png(name, *packed))
                })
            })
            .collect();
        let color = water_color(mesh.water_color(), r.terrain_lights().water_light());
        if let Some(t) = r.frame_mut().and_then(|f| f.terrain.as_mut()) {
            t.water = water_draw(mesh.plan(), &textures, &t.window, color);
        }
    }
}

// ---- EEROGroundShadows

/// The snapshot mesh's water information at a tile (-1 off the map).
fn gs_tile_water(x: u32, y: u32) -> i32 {
    let s = snapshot();
    s.water
        .get(y as usize)
        .and_then(|(start, row)| row.get(x.wrapping_sub(*start) as usize))
        .map_or(-1, |v| i32::from(*v))
}

fn gs_effects(g: &mut System) {
    // flush recorded ground shadows before the effects' ground queue (queue 2)
    super::ro_models::held::scene_shadows(g, false);
    super::effect_queues_draw_in(g, super::EffectQueue::Ground);
}

/// The frame's static shadows (`mShadows2`) and unit shadows (`mUnits2`, not the submerged units nor those without a
/// shadow scale), in their order.
// `!(x > 0.0)`: a NaN shadow scale casts no shadow, as the C++'s test
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn gs_lists(frame: &rfil::EeGfxRfilFrame<'_>, shadows: &mut Vec<EeGfxShadow>, units: &mut Vec<EeGfxUnitShadow>) {
    for pair in frame.maps[RenderMap::Objects(Layer::Shadow).index()].iter() {
        let Some(s) = frame.shadow_at(pair.value) else { continue };
        shadows.push(EeGfxShadow {
            // the shadow's graphic object's texture (the map's key)
            texture: ee_render::gfx::raster::EeGfxTexture::loaded(ee_render::renderer::terrain_state::texture_of_key(
                pair.key,
            )),
            location: ee_base::math::types::Ge3DPoint { x: s.location[0], y: s.location[1], z: s.location[2] },
            scale: s.scale,
            opacity: s.opacity,
        });
    }
    for pair in frame.maps[RenderMap::Units(Layer::Shadow).index()].iter() {
        let Some(list_u) = frame.unit_at(pair.value) else { continue };
        let u = &list_u.head;
        if u.category == GS_SUBMERGED_NAVAL || !(u.shadow_scale > 0.0) {
            continue;
        }
        let Some(object) = frame.graphics.and_then(|g| ee_render::gfx::effect_reads::Gobj::of(g, u.source as P)) else {
            continue;
        };
        units.push(EeGfxUnitShadow {
            transformation: u.transformation,
            model: ee_render::gfx::raster::EeGfxModel::loaded(object.shadow_model()),
            texture: ee_render::gfx::raster::EeGfxTexture::loaded(object.shadow_texture()),
            category: u.category as i32,
            shadow_scale: u.shadow_scale,
            ground_z: u.ground_z,
            scale: u.scale,
            class_scale: list_u.class_scale,
            opacity: u.opacity,
        });
    }
}

/// EEROGroundShadows::RenderScene: the static shadows and the unit shadows (when ground shadows are on), then the
/// effects' ground pass, by ee_gfx shadows.rs over the frame's lists.
/// `quad` is the shadows' model ([`ee_render::gfx::shadows::shadow_model`], read before the system is held).
pub fn ground_shadows_render_scene(
    g: &mut System,
    graphics: &ee_sim::geom::graphic_store::GraphicLibrary,
    quad: ee_render::gfx::raster::EeGfxModel,
) {
    let mut shadows = Vec::new();
    let mut units = Vec::new();
    let draw = super::global_objects::with_settings(|p| p.mDisplayShadows);
    if draw {
        super::ro_lists::with_view(Some(graphics), |frame| gs_lists(&frame, &mut shadows, &mut units));
    }
    let scene = EeGfxShadowScene {
        shadows: &shadows,
        units: &units,
        draw_shadows: draw,
        space_map: snapshot().space_map,
        tile_water: &gs_tile_water,
        draw_effects: &gs_effects,
    };
    super::ro_models::held::scene_shadows(g, true);
    ee_render::gfx::shadows::render_scene(g, quad, scene.shadows, scene.units, &scene, |g, draws, f| {
        raster().drawn_in(g, draws, f)
    });
    super::ro_models::held::scene_shadows(g, false);
}

// ---- EEROTerrain

fn te_media() -> EeGfxTerrainMedia {
    EeGfxTerrainMedia {
        mip_levels_to_drop: super::global_objects::with_settings(|p| p.mMIPLevelsToDrop as u32),
        trilinear: super::global_objects::with_settings(|p| p.mTrilinearFilter),
        draw_clouds: super::global_objects::with_settings(|p| p.mDisplayClouds),
    }
}

/// EEROTerrain::FrameStarting: the sky colours and models, the clouds (a black fog on space maps instead), the fog
/// of war (all seen for see-all or the free camera), the map's grid runs and the terrain's snapshot.
pub fn terrain_frame_starting(
    g: &mut System,
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let camera = &session.camera;
    super::render_object::frame_clocks_and_camera(g, owner, camera, sim_world);
    let (time_of_day, cloud_offset) = super::render_object::time_of_day_and_cloud_offset();
    let published = super::records::PublishedWorld::from_world(sim_world);
    let map = published.map;
    let dimensions = super::map::rts(map, sim_world);
    let frame = EeGfxTerrainFrame {
        time_of_day,
        size: dimensions.mSize,
        width: dimensions.mL195614,
        space_map: super::map::terrain_in(sim_world).is_space_map(),
        cloud_offset,
        media: te_media(),
    };
    #[cfg(not(test))]
    te_sky_meshes(g, &frame);
    let out = raster().drawn_in(g, false, |l| ro_terrain::frame(l, &frame));
    let current = published.current();
    let runs = {
        super::render_object::set_terrain_atmosphere(out.fog, out.cloud_offset);
        super::render_object::terrain_setup(g, owner, camera, sim_world);
        let all_seen = super::records::player_rts(current, sim_world).mSeesAll || camera.free();
        let live = sim_world.map_by_handle(map as u64).expect("frame map");
        owner.terrain_views.write(map).update_fog_of_war(&live.terrain, all_seen);
        live.tile_runs.as_slice().iter().map(|r| [r.mStartX, r.mStartY, r.mEndX, r.mEndY]).collect()
    };
    snapshot().grid_runs = runs;
    sn_take_terrain(map, sim_world);
    #[cfg(not(test))]
    te_terrain_frame(g, &frame, &owner.terrain_views.read(map), super::map::terrain_in(sim_world));
}

/// The texture pack's file and load a loaded texture's first frame was decoded from (owner-approved 2026-12-10), for
/// a pass that decodes the file again; None when it is the original's (the pass's own file and load then).
#[cfg(not(test))]
pub(crate) fn decoded_as(
    r: &mut ee_render::renderer::Renderer,
    texture: Option<ee_render::renderer::textures::AnimatedTextureId>,
) -> Option<(String, ee_render::renderer::textures::TextureLoad)> {
    let animated = r.texture_library().animated();
    texture.and_then(|t| animated.packed_as(t)).map(|(file, load)| (file.to_owned(), load))
}

/// A texture file's PNG as a pass decodes it: a pack file (`packed`) on the data path, else [`sky_texture_png`].
#[cfg(not(test))]
pub(crate) fn pass_texture_png(name: &str, packed: bool) -> Option<ee_base::png::PngTexture> {
    if packed {
        super::ro_models::texture_png(name)
    } else {
        sky_texture_png(name)
    }
}

/// A sky texture's PNG (`textures\<name>`: `Data/Textures/<name>.png` under the data root, the classic loads'
/// file).
#[cfg(not(test))]
pub(crate) fn sky_texture_png(name: &str) -> Option<ee_base::png::PngTexture> {
    let stem = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let bytes = std::fs::read(format!("Data/Textures/{stem}.png")).ok()?;
    let png = ee_base::png::png_to_texture(&[&bytes]).ok()?;
    ee_render::renderer::texture_pack_log::original(
        "the sky's fallback",
        format!("textures\\{stem}").as_bytes(),
        ee_render::renderer::texture_pack_log::pack_file_on_disk,
    );
    Some(png)
}

/// The wgpu renderer's sky this frame (docs/progress/renderer-simplification-plan.md R3.1): the
/// meshes built from the sky facts, and their textures, into the frame's description.
#[cfg(not(test))]
fn te_sky_meshes(g: &mut System, frame: &EeGfxTerrainFrame) {
    use ee_render::gfx::ro_terrain::{sky_meshes, CLOUD_TEXTURE_NAME, STAR_TEXTURE_NAME};
    use ee_render::renderer::{sky::SkyDraw, textures::TextureLoad};
    // the sky's textures (the renderer's media: read before the renderer is borrowed)
    let (cloud_texture, star_texture) = ee_render::gfx::ro_terrain::sky_textures(g);
    {
        let r = g.renderer();
        if r.frame_mut().is_none() {
            return;
        }
        let load =
            TextureLoad { drop_levels: frame.media.mip_levels_to_drop, mip_maps: frame.media.trilinear, opaque: false };
        let (mut cloud, mut stars) = (None, None);
        // the sky's own files and load, or the pack's file its load decoded
        let mut sky = |name: &str, texture: ee_render::gfx::raster::EeGfxTexture| match decoded_as(
            r,
            texture.material().map(|m| m.texture),
        ) {
            Some((file, packed)) => {
                r.texture_library().textures().named(&file, packed, || pass_texture_png(&file, true))
            }
            None => r.texture_library().textures().named(name, load, || sky_texture_png(name)),
        };
        if frame.space_map {
            stars = sky(STAR_TEXTURE_NAME, star_texture);
        } else if frame.media.draw_clouds {
            cloud = sky(CLOUD_TEXTURE_NAME, cloud_texture);
        }
        let meshes = sky_meshes(frame, cloud, stars);
        if let Some(f) = r.frame_mut() {
            f.sky = Some(SkyDraw::new(meshes));
        }
    }
}

/// The wgpu renderer's terrain this frame (docs/progress/renderer-simplification-plan.md R3.2), after frame start
/// planned, lit and moved it: the chunks of the map's points under the visible window that are new or changed, the
/// window's fog of war and ripple, the visible plan's polygons material by
/// material with their textures.
#[cfg(not(test))]
fn te_terrain_frame(g: &mut System, frame: &EeGfxTerrainFrame, mesh: &TerrainRender, terrain: &TerrainField) {
    use ee_render::renderer::terrain::{
        corners_by_material, grid_corners, grid_line_corners, highlight_corners, material_order, plan_polygons,
        plan_window, LineDraw, TerrainDraw, TerrainPoints, TerrainSampler,
    };
    use ee_render::renderer::textures::TextureLoad;
    if g.renderer().frame_mut().is_none() {
        return;
    }

    // the materials' textures by name, with their loads (read outside the renderer)
    let map: Vec<(Option<PassFile>, u32)> = mesh
        .material_map_in_order()
        .into_iter()
        .map(|(texture, index)| (te_texture_named(g.renderer(), texture), index))
        .collect();
    // the editor's brush, the map's coloured rectangles, and the map's grid runs
    let (highlights, grid_runs) = {
        let s = snapshot();
        let brush =
            s.brush_shown.then_some((s.brush_tiles, TE_BRUSH_COLOR, ee_render::gfx::ro_terrain::HIGHLIGHT_OPACITY));
        let highlights: Vec<_> =
            brush.into_iter().chain(s.colored.iter().map(|c| (c.mRect, c.mColor, c.mOpacity))).collect();
        (highlights, s.grid_runs.clone())
    };
    let grid_mode = crate::rts::render_objects::grid_mode() != 0;
    let grid_phase = super::globals::get!(gU4E9330);
    let sampler = TerrainSampler::for_settings(
        frame.media.trilinear,
        super::global_objects::with_settings(|p| p.mTextureFiltering) as u32,
    );
    {
        let r = g.renderer();
        let (ripple, time) = r.terrain_ripple();
        let points = mesh.points(terrain);
        let size = points.size();
        let plan = mesh.plan();
        let mut draw = TerrainDraw { points: size, sampler, ..TerrainDraw::default() };
        match plan_window(plan, size) {
            None => draw.empty_view = true,
            Some(window) => {
                let cliff_count = if terrain.is_space_map() { mesh.space_cliff_texture_count() as u32 } else { 0 };
                let resolved: Vec<_> = map
                    .iter()
                    .map(|(named, index)| {
                        let is_cliff = *index >= 1 && *index <= cliff_count;
                        let texture = named.as_ref().and_then(|(name, load, packed)| {
                            if is_cliff {
                                r.texture_library()
                                    .textures()
                                    .named_a4r4g4b4(name, *load, || pass_texture_png(name, *packed))
                            } else {
                                r.texture_library().textures().named(name, *load, || pass_texture_png(name, *packed))
                            }
                        });
                        (texture, *index)
                    })
                    .collect();
                let order = material_order(&resolved, terrain.is_space_map());
                let cliff_textures: Vec<Option<ee_render::renderer::textures::TextureId>> =
                    resolved.iter().filter(|&&(_, idx)| idx >= 1 && idx <= cliff_count).map(|&(t, _)| t).collect();
                draw.chunks = r.terrain_chunks(&points, window);
                draw.window = mesh.terrain_window(terrain, window, ripple, time);
                (draw.corners, draw.draws) = corners_by_material(&plan_polygons(plan), &order, &draw.window);
                if !cliff_textures.is_empty() {
                    for d in &mut draw.draws {
                        if d.texture.is_some() && cliff_textures.contains(&d.texture) {
                            d.point_sample = true;
                        }
                    }
                }
                let (x0, y0) = (plan.bottom_left_x, plan.bottom_left_y);
                let bounds = (
                    x0,
                    y0,
                    plan.tile_width.wrapping_add(x0).wrapping_add(1),
                    plan.tile_height.wrapping_add(y0).wrapping_add(1),
                );
                let visible = |x: u32, y: u32| plan.is_point_visible(x, y);
                for &(rect, color, opacity) in &highlights {
                    draw.highlights.extend(highlight_corners(rect, color, opacity, bounds, visible, |x, y| {
                        terrain.is_valid_tile(x, y)
                    }));
                }
                if grid_mode {
                    let start = draw.grid_corners.len() as u32;
                    draw.grid_corners.extend(grid_corners(bounds, visible));
                    let end = draw.grid_corners.len() as u32;
                    if end > start {
                        // Classic `DrawTerrainGrid` leaves the last terrain material's texture bound when no
                        // highlights were drawn, modulating the red grid lines by its texel at UV (0, 0).
                        let inherited =
                            if draw.highlights.is_empty() { order.last().and_then(|&(t, _)| t) } else { None };
                        draw.grid_draws.push(LineDraw { texture: inherited, corners: start..end });
                    }
                }
                if !grid_runs.is_empty() {
                    let area_load = TextureLoad { drop_levels: 0, mip_maps: false, opaque: true };
                    let area_tex = match decoded_as(r, area_effect_texture().material().map(|m| m.texture)) {
                        Some((file, packed)) => {
                            r.texture_library().textures().named(&file, packed, || pass_texture_png(&file, true))
                        }
                        None => r
                            .texture_library()
                            .textures()
                            .named("textures\\AreaEffect", area_load, || sky_texture_png("textures\\AreaEffect")),
                    };
                    let start = draw.grid_corners.len() as u32;
                    draw.grid_corners.extend(grid_line_corners(
                        &grid_runs,
                        grid_phase,
                        area_tex.is_some(),
                        bounds,
                        visible,
                        |x, y| terrain.z(x, y),
                    ));
                    let end = draw.grid_corners.len() as u32;
                    if end > start {
                        draw.grid_draws.push(LineDraw { texture: area_tex, corners: start..end });
                    }
                }
            }
        }
        if let Some(f) = r.frame_mut() {
            f.terrain = Some(draw);
        }
    }
}

/// A file a pass decodes: its name, its load and whether it is the texture pack's.
#[cfg(not(test))]
type PassFile = (String, ee_render::renderer::textures::TextureLoad, bool);

/// A terrain or water texture's file and load as the new renderer decoded it (the pack's when it decoded the pack's
/// file) and whether it is the pack's (None: no texture).
#[cfg(not(test))]
pub(crate) fn te_texture_named(
    renderer: &ee_render::renderer::Renderer,
    texture: Option<ee_render::renderer::textures::AnimatedTextureId>,
) -> Option<PassFile> {
    let texture = texture?;
    let media = renderer.media();
    let a = media.textures.animated();
    match a.packed_as(texture) {
        Some((file, load)) => Some((file.to_owned(), load, true)),
        None => a.loaded_as(texture).map(|(name, load)| (name.to_owned(), load, false)),
    }
}

/// The lights the classic `Light` gathered, to the new renderer's terrain (its points are lit with them until the
/// next; None: none gathered, the last stay).
pub(crate) fn te_terrain_lights(g: &mut System, lights: Option<ee_render::renderer::terrain::TerrainLights>) {
    #[cfg(not(test))]
    if let Some(lights) = lights {
        g.renderer().set_terrain_lights(lights);
    }
    #[cfg(test)]
    let _ = (g, lights);
}

/// The water's ripple and clock as `TransformToCamera` left them, to the new renderer's terrain (the underwater
/// points' heights).
pub(crate) fn te_terrain_ripple(g: &mut System, ripple: (ee_render::renderer::terrain::Ripple, f32)) {
    #[cfg(not(test))]
    g.renderer().set_terrain_ripple(ripple);
    #[cfg(test)]
    let _ = (g, ripple);
}

/// The scene's camera and fog on the frame's terrain (when the new renderer draws it), before the terrain's scene.
#[cfg(not(test))]
pub fn te_place_terrain(g: &mut System) {
    use ee_render::renderer::terrain::{polyline_3d_corners, LineDraw};
    let viewport = super::rast::frame_viewport(g);
    let orthographic = orthographic();
    let fog = super::render_object::scene_fog();
    let lines: Vec<_> = super::ro_lists::lines_snapshot().into_iter().collect();
    let r = g.renderer();
    {
        // (the lines' texture at the frame it shows: the area-effect texture's one)
        let resolved: Vec<_> = lines
            .iter()
            .map(|(pts, texture, width)| {
                let tex =
                    texture.material().and_then(|m| r.texture_library().animated().resolve(m)).and_then(|(t, _)| t);
                (pts, tex, *width)
            })
            .collect();
        if let Some(t) = r.frame_mut().and_then(|f| f.terrain.as_mut()) {
            ee_render::renderer::terrain::place_terrain(t, &viewport, orthographic, fog);
            for (pts, tex, width) in resolved {
                let start = t.grid_corners.len() as u32;
                t.grid_corners.extend(polyline_3d_corners(pts, width, tex.is_some()));
                let end = t.grid_corners.len() as u32;
                if end > start {
                    t.grid_draws.push(LineDraw { texture: tex, corners: start..end });
                }
            }
        }
    }
}

/// The scene's camera and lights on the frame's sky (when the new renderer draws it), before the terrain's scene.
#[cfg(not(test))]
pub fn te_place_sky(g: &mut System) {
    let (fade, cloud) = super::render_object::sky_lights();
    let viewport = super::rast::frame_viewport(g);
    let orthographic = orthographic();
    if let Some(sky) = g.renderer().frame_mut().and_then(|f| f.sky.as_mut()) {
        ee_render::gfx::ro_terrain::place_sky(sky, &viewport, orthographic, fade, cloud);
    }
}

/// EEROTerrain::CreateSkyModel: the sky dome, the stars, the clouds (when on) and the area-effect textures (ee_gfx
/// ro_terrain.rs).
pub fn create_sky_model(l: &mut ee_render::gfx::draw_list::DrawList) {
    let media = te_media();
    let textures = ro_terrain::create_sky_model(l, &media);
    *area_textures() = Some(textures);
}

/// EEROTerrain::ReleaseSkyModels: the sky, cloud and star models and textures, and the area-effect textures.
pub fn release_sky_models(l: &mut ee_render::gfx::draw_list::DrawList) {
    ro_terrain::release_sky_models(l);
    *area_textures() = None;
}

/// `gAreaEffectTexture` (0x5293f4: the area effects' ring texture, the ground circles' 3D lines, the grid lines) and
/// `gCircleAreaEffectTexture` (0x5293f8), the renderer's, from the sky model's creation to its release.
static AREA_TEXTURES: Mutex<Option<ee_render::gfx::ro_terrain::EeGfxTerrainTextures>> = Mutex::new(None);

fn area_textures() -> MutexGuard<'static, Option<ee_render::gfx::ro_terrain::EeGfxTerrainTextures>> {
    AREA_TEXTURES.lock().unwrap_or_else(|e| e.into_inner())
}

/// `gAreaEffectTexture`.
pub(crate) fn area_effect_texture() -> ee_render::gfx::raster::EeGfxTexture {
    area_textures().map_or(ee_render::gfx::raster::EeGfxTexture::NONE, |t| t.area_effect)
}

/// The brush highlight's colour (`gBrushHighlightColor` 0x5293e8: GEColor's default white).
#[cfg(not(test))]
const TE_BRUSH_COLOR: [f32; 3] = [1.0, 1.0, 1.0];

fn te_draw(g: &mut System) {
    #[cfg(not(test))]
    crate::rts::frame::run_pass(g, ee_render::renderer::Pass::Terrain);
    #[cfg(test)]
    let _ = g;
}

fn te_effects(g: &mut System) {
    super::effect_queues_draw_in(g, super::EffectQueue::Terrain);
}

/// EEROTerrain::RenderScene: the terrain pass (with its highlights, grid, grid runs and 3D polylines) and the ground
/// effects (ee_gfx ro_terrain.rs), from the frame's snapshot; the sky is the wgpu sky pass's.
pub fn terrain_render_scene(g: &mut System) {
    let scene = EeGfxTerrainScene { draw_terrain: &te_draw, draw_effects: &te_effects };
    ro_terrain::render_scene(g, &scene, |g, draws, f| raster().drawn_in(g, draws, f));
}

// ---- the render snapshot (was ee/EERenderSnapshot.h's EERenderSnapshot)

/// The render phase's view of the world: plain data taken under the world's lock at the start of every frame (the
/// world-wide part by `take_render_snapshot` in EEGraphics::FrameStarting, the terrain's in EEROTerrain's
/// FrameStarting) and read after the lock is released, while the physics tick runs.
#[derive(Default)]
pub(crate) struct Snapshot {
    /// the camera (`RTSWorld::mTransformation`, `mCameraYaw`, `mCameraPitch`): the effects' billboards and sprites
    pub(crate) camera: GeTransformation,
    pub(crate) camera_yaw: f32,
    pub(crate) camera_pitch: f32,
    /// `EEWorld::mInCinematic`: no rings, bars or labels
    pub(crate) in_cinematic: bool,
    /// Key for the graphics-owned terrain view. Shadow queries use the copied water rows.
    pub(crate) map: usize,
    pub(crate) space_map: bool,
    water: Vec<(u32, Vec<u8>)>,
    /// the map's coloured rectangles with an opacity, back to front
    colored: Vec<EeMapColoredRectangle>,
    /// the scenario editor's brush highlight, in whole tiles (bottom, left, right, top)
    brush_shown: bool,
    brush_tiles: [i32; 4],
    /// the map's tile runs as of the frame (four longs each)
    grid_runs: Vec<[i32; 4]>,
}

/// The frame's snapshot (graphics thread only).
pub(crate) fn snapshot() -> MutexGuard<'static, Snapshot> {
    static SNAPSHOT: OnceLock<Mutex<Snapshot>> = OnceLock::new();
    SNAPSHOT
        .get_or_init(|| Mutex::new(Snapshot { camera: GeTransformation::IDENTITY, ..Default::default() }))
        .lock()
        .unwrap()
}

/// `gOrthographicView`.
#[cfg(not(test))]
fn orthographic() -> bool {
    super::orthographic()
}

/// EETakeRenderSnapshot: the camera, its yaw and pitch, the cinematic, the terrain mesh and the space map, as the
/// render phase reads them after the world's lock is released.
pub fn take_render_snapshot(view: ee_sim::world::WorldView<'_>, sim_world: &ee_sim::World) {
    let rts = *view.rts().get();
    let camera = rts.mTransformation;
    let yaw = rts.mCameraYaw;
    let pitch = rts.mCameraPitch;
    let cinematic = view.fields().get().mInCinematic;
    let map = rts.mMap as usize;
    let mut s = snapshot();
    s.camera = camera;
    s.camera_yaw = yaw;
    s.camera_pitch = pitch;
    s.in_cinematic = cinematic;
    s.map = map;
    if map == 0 {
        s.space_map = false;
        s.water.clear();
        return;
    }
    crate::rts::map::read_terrain(
        map,
        |t| {
            s.space_map = t.is_space_map();
            s.water.resize_with(t.tile_rows().len(), Default::default);
            for ((start, data), row) in s.water.iter_mut().zip(t.tile_rows()) {
                *start = row.start;
                data.clear();
                data.extend(row.items.iter().take(row.count as usize).map(|tile| tile.water_info));
            }
        },
        sim_world,
    );
}

/// EETakeTerrainSnapshot (EEROTerrain's frame): the map's coloured rectangles back to front under their lock (a zero
/// opacity erases the element; the others are kept in that order) and the editor's brush highlight.
fn sn_take_terrain(map: usize, sim_world: &ee_sim::World) {
    let colored = if map == 0 {
        Vec::new()
    } else {
        super::global_objects::with_map(map, |map| map.colored_rectangle_snapshot(), sim_world)
    };
    let mut brush = None;
    if crate::ui_runtime::ui_objects::editor_form().is_some() {
        let r = super::gfxops_direct::brush_rectangle();
        if super::brush_highlight_shown() {
            // the rectangle's left, top, right, bottom in whole tiles, stored as a U2DRectangle (bottom first)
            brush = Some([floor(r.bottom), floor(r.left), floor(r.right), floor(r.top)].map(|v| v as i32));
        }
    }
    let mut s = snapshot();
    s.colored = colored;
    s.brush_shown = brush.is_some();
    if let Some(tiles) = brush {
        s.brush_tiles = tiles;
    }
}

// ---- RFIL (TEST ONLY: ee/EERenderCapture.h)

/// RFIL's fill record of the frame (EERenderObject::FillRenderLists, under the world's read lock): the render lists'
/// view and the world's key. `info` is FillRenderLists' frame state (EERenderFrameInfo).
pub(super) fn rc_fill(
    owner: &crate::sim_world::WorldCell,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    info: &super::render_object::FrameInfo,
    sway: u32,
    unit_count: f32,
    sim_world: &ee_sim::World,
) {
    if !rfil::active() {
        return;
    }
    let ticks = owner.try_physics().map_or(0, |physics| physics.worker().rts.mTicksRun.get());
    let world_transformation = crate::gamecpp::records::world_rts(&sim_world.shared).mTransformation;
    let flags = (if camera.free() { 1 } else { 0 })
        | (if super::orthographic() { 2 } else { 0 })
        | (if info.ambient { 4 } else { 0 });

    // Snapshot list identities before borrowing the simulation. Resolving
    // model names and writing the record may acquire unrelated locks.
    let handles = super::ro_lists::with_pools(|p| {
        p.units[..p.unit_count as usize]
            .iter()
            .map(|u| u.head.info)
            .chain(p.ghosts.iter().map(|g| g.unit.head.info))
            .collect::<Vec<_>>()
    });
    use ee_sim::units::group_obj::GroupRecords;
    let (picked, world_key, classes) = {
        let world = sim_world;
        let (player, group) = world.current_selection().expect("RFIL player");
        let picked = if info.picked_unit == 0 {
            -1
        } else {
            world.units().get_by_handle(info.picked_unit as u64).expect("live picked unit").rts.mUnitID as i32
        };
        let world_key = super::render_object::world_key(owner, world, player, group);
        (picked, world_key, rfil::ClassNames::capture(world, handles))
    };
    let session = owner.shared();
    super::ro_lists::with_view(Some(&session.graphics), |lists| {
        let f = rfil::EeGfxRfilFrame {
            frame: info.frame,
            ticks,
            sway,
            yaw: info.yaw,
            world_transformation,
            flags,
            picked,
            world_key,
            fighting: info.fighting,
            unit_count,
            ..lists
        };
        rfil::write(&owner.graphics().media().models, &classes, &f);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_corners() {
        assert_eq!(GU_PANEL_TOP, 0.716_666_64_f32);
        assert_eq!((1024.0f32 * GU_RIGHT_PANEL_LEFT), 847.36);
    }

    #[test]
    fn a_frame_retains_its_ordered_pairs_after_the_next_fill() {
        use ee_render::gfx::rfil::{EeGfxRfilPair, EeGfxRfilPairs};
        let mut pairs = EeGfxRfilPairs::default();
        assert!(pairs.is_empty());
        std::sync::Arc::make_mut(&mut pairs).push(EeGfxRfilPair { key: 1, value: 3 });
        let reader = pairs.clone();
        std::sync::Arc::make_mut(&mut pairs).clear();
        assert_eq!(reader[0].value, 3);
        assert!(pairs.is_empty());
    }
}
