//! The units' render object's frame (EEROUnits.cpp's `UnitsFrame`: the graphics + LLE cluster's third round): the
//! fill's render lists borrowed from the pools (`RenderLists`) as the records and indices
//! ro_units.rs draws: each render unit with its graphic objects' models, textures and flags and its class's, each
//! placed map object, the lists by pool index, the ghost records.

#![allow(clippy::unnecessary_cast)] // c_ulong and c_long are u64 and i64 on LP64

use ee_base::math::types::Ge3DPoint;
use ee_sim::geom::graphic_store::GraphicTable;

use crate::gfx::effect_reads::Gobj;
use crate::gfx::effects::EeGfxColor;
use crate::gfx::fill::EeGfxFillObject;
use crate::gfx::raster::{EeGfxModel, EeGfxRaster, EeGfxTexture, System};
use crate::gfx::render_lists::{ListEntries, ListUnit, PoolSlot, RenderLists};
use crate::gfx::ro_units::{
    draw_labels, render_scene, EeGfxGhostRecord, EeGfxRenderObject, EeGfxRenderUnit, EeGfxUnitsScene,
};
use crate::renderer::textures::AnimatedTextureId;
use ee_sim::geom::model_handle::ModelHandle;

/// `kUnitTypeWaypoint`.
const UNIT_TYPE_WAYPOINT: u64 = ee_data::known::unit::WAYPOINT as u64;

fn color(c: [f32; 3]) -> EeGfxColor {
    EeGfxColor { red: c[0], green: c[1], blue: c[2] }
}

/// The object's model and texture for an animation.
fn loaded_part(g: &Gobj, animation: usize) -> (Option<ModelHandle>, Option<AnimatedTextureId>) {
    g.read(|o| (o.mModels.get(animation).copied().flatten(), o.mTextures.get(animation).copied().flatten()))
}

/// One render unit as its passes read it (`UnitRecord`), strictly from the Pass 0 frame copy without touching `World`.
fn unit_record<'a>(graphics: Option<&GraphicTable>, unit: &'a ListUnit) -> EeGfxRenderUnit<'a> {
    let u = unit.head;
    let object = graphics.and_then(|g| Gobj::of(g, u.source));
    let animation = u.animation as usize;
    // the object's model and texture for the animation, its bar and record
    let (model, texture, bar, center, drawn, alpha_ref, object_opacity) = object
        .as_ref()
        .map(|g| {
            let f = g.fields();
            let (model, texture) = loaded_part(g, animation);
            let center = g.model_info(animation).filter(|_| model.is_some()).map(|m| m.center).unwrap_or_default();
            (model, texture, g.bar(), center, f.mIsDrawn, f.mAlphaReference, f.mOpacity)
        })
        .unwrap_or_default();
    let mut r = EeGfxRenderUnit {
        transformation: u.transformation,
        player_color: color(u.player_color),
        tint_color: color(u.tint_color),
        object,
        model: EeGfxModel::loaded(model),
        texture: EeGfxTexture::loaded(u.texture.or(texture)),
        center,
        bar,
        drawn,
        alpha_ref,
        object_opacity,
        object2: None,
        model2: EeGfxModel::NULL,
        texture2: EeGfxTexture::NONE,
        drawn2: false,
        health_bars: &unit.health_bars,
        turret_angles: &unit.turret_angles,
        turret_models: &unit.turret_models,
        orbital_angles: &unit.orbital_angles,
        orbital_models: &unit.orbital_models,
        wheel_angles: &unit.wheel_angles,
        wheel_models: &unit.wheel_models,
        name: unit.name_bytes(),
        scale: u.scale,
        selection_size: u.selection_size,
        opacity: u.opacity,
        health: u.health,
        fraction: u.fraction,
        sub_model_offset_scale: u.sub_model_offset_scale,
        fog_scale: u.fog_scale,
        inner_collision_sphere: unit.inner_collision_sphere,
        category: u.category,
        command_type: u.command_type as i32,
        animation: u.animation as i32,
        current_frame: u.current_frame as u32,
        next_frame: u.next_frame as u32,
        area_effect_strength: u.area_effect_strength as u32,
        air: unit.air,
        waypoint: u.unit_class_index as u64 == UNIT_TYPE_WAYPOINT,
        fogged: u.is_fogged,
        tinted: u.is_tinted,
        has_sub_model_offset: u.has_sub_model_offset,
        second_full_opacity: u.second_full_opacity,
    };
    if let Some(second) = graphics.and_then(|g| Gobj::of(g, u.source2)) {
        second.read(|o| {
            r.model2 = EeGfxModel::loaded(o.mModel);
            r.texture2 = EeGfxTexture::loaded(o.mTexture);
        });
        r.drawn2 = second.fields().mIsDrawn;
        r.object2 = Some(second);
    }
    r
}

/// One placed map object as its passes read it (`ObjectRecord`).
fn object_record(graphics: Option<&GraphicTable>, s: &EeGfxFillObject) -> EeGfxRenderObject {
    let object = graphics.and_then(|g| Gobj::of(g, s.object));
    let (model, texture) = object.as_ref().map(|g| loaded_part(g, s.model_index as usize)).unwrap_or_default();
    let bar = object.as_ref().map(Gobj::bar).unwrap_or_default();
    let (alpha_ref, object_opacity) = object.as_ref().map_or_else(
        || {
            let default = ee_data::tables::graphic_object_default();
            (default.mAlphaReference, default.mOpacity)
        },
        |g| (g.fields().mAlphaReference, g.fields().mOpacity),
    );
    EeGfxRenderObject {
        location: Ge3DPoint { x: s.location[0], y: s.location[1], z: s.location[2] },
        model: EeGfxModel::loaded(model),
        texture: EeGfxTexture::loaded(texture),
        bar,
        alpha_ref,
        object_opacity,
        model_scale: s.model_scale,
        selection_size: s.selection_size,
        health: s.health,
        opacity: s.opacity,
        fraction: s.fraction,
        current_frame: s.current_frame as u32,
        next_frame: s.next_frame as u32,
        fogged: s.is_fogged,
    }
}

/// The pool indices of a map's or a selection's entries (the pool's used entries: an entry outside them is left out).
fn indices<S: PoolSlot>(entries: impl IntoIterator<Item = S>, used: usize) -> Vec<u32> {
    entries.into_iter().map(PoolSlot::index).filter(|&i| i < used).map(|i| i as u32).collect()
}

fn slots<S: PoolSlot>(map: &ListEntries<S>) -> impl Iterator<Item = S> + '_ {
    map.iter().map(|pair| pair.slot)
}

/// An entry's pool index, none outside the used entries.
fn used_index(slot: Option<impl PoolSlot>, used: usize) -> Option<usize> {
    slot.map(PoolSlot::index).filter(|&i| i < used)
}

/// The frame's records and lists, then `scene` (its settings: the viewport, flags, window) with them, drawn
/// (`labels`: the labels' pass, else the scene's), all in the graphics system the caller holds (`system`).
pub fn draw_lists(
    raster: &EeGfxRaster,
    system: &mut System,
    f: &RenderLists<'_>,
    s: EeGfxUnitsScene<'_>,
    labels: bool,
) {
    if labels {
        // only the units that may have one: the rest of the scene has no labels
        let label_unit = f.label_unit.map(PoolSlot::index);
        let labelled = || (0..).zip(f.units).filter(|&(i, u)| u.head.command_type != 0 || label_unit == Some(i));
        let units: Vec<_> = labelled().map(|(_, u)| unit_record(f.graphics, u)).collect();
        let debug_unit = labelled().position(|(i, _)| label_unit == Some(i));
        let s = EeGfxUnitsScene { units: &units, debug_unit, debug_text: f.label_name, ..s };
        return raster.drawn_in(system, false, |l| draw_labels(l, &s));
    }
    let units: Vec<EeGfxRenderUnit<'_>> = f.units.iter().map(|u| unit_record(f.graphics, u)).collect();
    let ghosts: Vec<EeGfxGhostRecord<'_>> = f
        .ghosts
        .iter()
        .map(|record| {
            let u = record.unit.head;
            EeGfxGhostRecord {
                unit: unit_record(f.graphics, &record.unit),
                heights: record.heights,
                cells: record.cells,
                tile_x: record.tile_x as i32,
                tile_y: record.tile_y as i32,
                grid_size: u.grid_size as i32,
                can_place: u.can_place,
                land_building: record.land_building,
            }
        })
        .collect();
    let objects: Vec<EeGfxRenderObject> = f.objects.iter().map(|s| object_record(f.graphics, s)).collect();
    let (unit_count, object_count) = (f.units.len(), f.objects.len());
    let lists = [
        indices(slots(&f.unit_maps[0]), unit_count),
        indices(slots(&f.unit_maps[1]), unit_count),
        indices(f.selected_units.iter().copied(), unit_count),
        indices(slots(&f.object_maps[0]), object_count),
        indices(slots(&f.object_maps[1]), object_count),
        indices(f.selected_objects.iter().copied(), object_count),
    ];
    let s = EeGfxUnitsScene {
        units: &units,
        objects: &objects,
        units0: &lists[0],
        units1: &lists[1],
        selected_units: &lists[2],
        objects0: &lists[3],
        objects1: &lists[4],
        selected_objects: &lists[5],
        selected_unit: used_index(f.selected_unit, unit_count),
        selected_object: used_index(f.selected_object, object_count),
        ghosts: &ghosts,
        debug_unit: used_index(f.label_unit, unit_count),
        debug_text: f.label_name,
        ..s
    };
    render_scene(&s, system, |g, draws, f| raster.drawn_in(g, draws, f));
}
