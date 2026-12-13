//! The unit picker's bodies (was EEUnitPicker.cpp; game core lane round 9): its walks' host (ee_gfx pick_walk.rs's
//! questions of the units, the classes and the picker), Contains, the two pickers' lock and reference, AddUnit's entry,
//! Clear, Reset and the fog factor. Each C++ call or member is a case of EEUnitPicker.cpp's `EEPickerOp` (chained
//! from EERenderObject.cpp's `EECore9OpA`); the methods forward here. Only a game with a window runs these.

use std::ffi::c_void;

use ee_base::math::types::{Ge2DPoint, Ge3DPlane, GeRectangle, GeTransformation};
use ee_base::ts::{EeTsSection, PlatHost};
use ee_render::ge::viewport::GeViewport;
use ee_render::geval::viewport_ffi::{ee_ge_viewport_default, ee_ge_viewport_frustum_planes};
use ee_render::gfx::pick::{admits, EeGfxPickAdd, EeGfxPickQuestion, EeGfxPickUnit};
use ee_render::gfx::pick_walk::{self, EeGfxPickBoxUnit, EeGfxPickEntry, EeGfxPickFindUnit, EeGfxPickView, PickHost};
use ee_render::model_cache::set_placed_model;
use ee_sim::geom::collision::CollisionModelId;
use ee_sim::geom::model_handle::ModelHandle;
use std::sync::{Mutex, MutexGuard, OnceLock};

use super::P;

/// `EEUnitPicker`'s storage.
struct PickerFields {
    viewport: GeViewport,
    entries: Box<[EeGfxPickEntry]>,
    count: u32,
    show_hidden: i32,
    orthographic: bool,
}

/// The renderer holds this recursive section across the frame. A separate guard
/// bounds each mutable borrow of the picker within that interval.
pub(crate) fn lock_default(enter: bool) {
    static SECTION: OnceLock<EeTsSection> = OnceLock::new();
    let section = SECTION.get_or_init(|| EeTsSection::new(&PlatHost));
    if enter {
        section.enter(&PlatHost)
    } else {
        section.leave(&PlatHost)
    }
}

struct PickGuard;
impl PickGuard {
    fn acquire() -> Self {
        lock_default(true);
        Self
    }
}
impl Drop for PickGuard {
    fn drop(&mut self) {
        lock_default(false);
    }
}

/// A unit's members the walks read, from its records (units round 16: were EEUnitPicker.cpp's field cases); each
/// keeps the C++ `return`'s conversion. A handle is a live `EEUnit*` (with a class; with stats for the scale).
mod rec {
    use super::P;
    use crate::gamecpp::records;

    pub(super) fn unit_type(u: P) -> u32 {
        records::uc(records::unit_class(u)).mUnitType as u32
    }
    pub(super) fn category(u: P) -> u32 {
        records::uc(records::unit_class(u)).mCategory as u32
    }
    pub(super) fn family(u: P) -> u32 {
        records::uc(records::unit_class(u)).mFamily as u32
    }
    pub(super) fn wall(u: P) -> bool {
        records::uc(records::unit_class(u)).mIsWall
    }
    pub(super) fn projectile(u: P) -> bool {
        records::uc(records::unit_class(u)).mIsProjectile
    }
    pub(super) fn resource_type(u: P) -> u32 {
        records::with_unit(u, |unit| unit.unit.mResourceType as u32)
    }
    pub(super) fn scale(u: P) -> f32 {
        ee_sim::units::rec::with_unit_stats(u as u64, |s| s.mScale).expect("live unit stats for picker scale")
    }
}

/// EEUnitPicker::Contains: search the active entries from the last one.
pub fn contains(unit: P) -> bool {
    let id = super::unit_id(unit);
    let picker = unit_picker();
    picker.entries[..picker.count as usize].iter().rev().any(|entry| i64::from(entry.unit_id) == id)
}

/// Picks a unit from `gUnitPicker` at screen point `at`.
pub(crate) fn pick_default_at(at: [f32; 2], prefer_resources: i32, reference: bool) -> P {
    let _world = super::WorldReadGuard::acquire();
    let _guard = PickGuard::acquire();
    let unit = find_unit(Ge2DPoint { x: at[0], y: at[1] }, prefer_resources);
    if reference && unit != 0 {
        super::unit_reference(unit);
    }
    unit
}

fn set_entry_model(slot: &mut Option<ModelHandle>, model: Option<ModelHandle>) -> CollisionModelId {
    set_placed_model(slot, model)
}

/// Release the previous frame's models and adopt the current frame's view.
pub fn reset() {
    let mut k = unit_picker();
    let n = k.count as usize;
    for e in &mut k.entries[..n] {
        e.collision_model = set_entry_model(&mut e.model, None);
    }
    k.count = 0;
    k.viewport = *super::records::at_head_mut::<GeViewport>(super::rast::frame_viewport() as P, 0);
    k.orthographic = super::orthographic();
    k.show_hidden = *super::records::at_head_mut::<i32>(super::global_objects::gHiddenUnitsMode.0 as P, 0);
}

/// EEUnitPicker::AddUnit: a unit at a transformation when there is room and it is big enough on screen (ee_gfx
/// pick.rs admits): its id, and its complex unit's physical model at the transformation, or its graphic's first model
/// at its stats' scale.
pub fn add_unit(unit: P, loc: &GeTransformation, pixel_size: f32) {
    let mut picker = unit_picker();
    let complex = crate::gamecpp::gameops_direct::un_get_complex(unit, &[], &[]) as usize;
    let index = picker.count;
    let add = EeGfxPickAdd {
        count: index as u32,
        capacity: picker.entries.len() as u32,
        pixel_size,
        unit_type: rec::unit_type(unit),
        category: rec::category(unit),
        projectile: rec::projectile(unit),
        free_camera: crate::gamecpp::globals::get!(gFreeCamera),
    };
    if !admits(&add) {
        return;
    }
    let entry = &mut picker.entries[index as usize];
    entry.unit_id = super::unit_id(unit) as u32;
    if complex != 0 {
        let pm = &super::records::at_head_mut::<ee_sim::world::unit::Unit>(complex, 0).physical_model;
        let _ = set_entry_model(&mut entry.model, pm.model);
        entry.volumes = pm.built_volumes;
        entry.collision_model = pm.collision_model;
        entry.scale = pm.scale;
        entry.frame = pm.frame;
        entry.location = *loc;
    } else {
        entry.frame = 0;
        let model =
            ee_render::gfx::effect_reads::Gobj(crate::gamecpp::gameops_direct::un_get_model(unit, &[], &[]) as usize)
                .model(0);
        entry.collision_model = set_entry_model(&mut entry.model, model);
        entry.volumes = None;
        let scale = rec::scale(unit);
        entry.location = *loc;
        entry.scale = scale;
    }
    picker.count += 1;
}

/// the facts GetUnitPickPriority reads
fn facts(unit: P) -> EeGfxPickUnit {
    let (hit_points, resource_amount) =
        crate::gamecpp::records::with_unit(unit, |u| (u.unit.mHitPoints as i32, u.unit.mResourceAmount as i32));
    EeGfxPickUnit {
        complex: crate::gamecpp::gameops_direct::un_get_complex(unit, &[], &[]) as usize != 0,
        gaia: crate::gamecpp::gameops_direct::un_player(unit, &[], &[]) as usize
            == crate::gamecpp::records::g_player(0),
        wall: rec::wall(unit),
        hit_points,
        family: rec::family(unit),
        category: rec::category(unit),
        resource_type: rec::resource_type(unit),
        resource_amount,
    }
}

struct Walk {
    viewport: GeViewport,
    orthographic: bool,
    ids: Vec<u32>,
}

impl PickHost for Walk {
    fn unit(&mut self, _: u32, id: u32) -> *mut c_void {
        super::map::world_unit(id as i64) as *mut c_void
    }

    fn find_unit(&mut self, unit: *mut c_void) -> EeGfxPickFindUnit {
        let unit = unit as P;
        let tile_x = crate::gamecpp::records::with_unit(unit, |u| u.rts.mTileX as i32);
        EeGfxPickFindUnit { facts: facts(unit), tile_x }
    }

    fn ask(&mut self, unit: *mut c_void, question: EeGfxPickQuestion) -> bool {
        let unit = unit as P;
        if question == EeGfxPickQuestion::LandBuilding {
            let cls = crate::gamecpp::records::unit_class(unit);
            return crate::gamecpp::gameops_direct::uc_is_land_building(cls, &[], &[]) != 0;
        }
        let current = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as P;
        super::map::player_is_ally(current, crate::gamecpp::gameops_direct::un_player(unit, &[], &[]) as P)
    }

    fn group_nonempty(&mut self) -> bool {
        let player = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
        // SAFETY: the current player's objects
        let group = super::pobj(player).mSelectedGroup;
        crate::gamecpp::sim_calls::group_len(group.raw()) != 0
    }

    fn pixel_size(&mut self, entry: &EeGfxPickEntry) -> f32 {
        if let Some(volumes) = &entry.volumes {
            return ee_render::ge::rastobj::volumes_pixel_size(
                &entry.location,
                entry.scale,
                volumes,
                &self.viewport,
                self.orthographic,
            );
        }
        let info = ee_render::gfx::effect_reads::model_info(entry.model);
        ee_render::ge::rastobj::placed_pixel_size(
            &entry.location,
            entry.scale,
            entry.frame as usize,
            &info,
            &self.viewport,
            self.orthographic,
        )
    }

    fn carrier(&mut self, unit: *mut c_void) -> *mut c_void {
        crate::gamecpp::records::with_units(|units| crate::gamecpp::records::outer_part_in(units, unit as P))
            as *mut c_void
    }

    fn box_unit(&mut self, unit: *mut c_void) -> EeGfxPickBoxUnit {
        let unit = unit as P;
        let (complex, cls, alive, player, outer_id, outer_cls) = crate::sim_world::with_world(|w| {
            let units = w.units();
            let uid = crate::gamecpp::records::unit_id_in(units, unit as u64).expect("live picked unit");
            let u = units.get(uid).expect("live picked unit");
            let (_, oid) = crate::gamecpp::records::outer_part_with_id_in(units, uid, unit);
            let ou = units.get(oid).expect("live outer unit");
            let player_ptr = u
                .rts
                .mPlayer
                .and_then(|pid| w.player(pid))
                .map_or(std::ptr::null(), |p| std::ptr::with_exposed_provenance::<c_void>(p.as_handle() as usize));
            (
                u.unit.mComplexUnit.is_some(),
                u.unit.mUnitClass.and_then(|c| w.class(c)).map_or(0, |c| c.as_handle() as P),
                u.unit.mHitPoints > 0,
                player_ptr,
                ou.rts.mUnitID,
                ou.unit.mUnitClass.and_then(|c| w.class(c)).map_or(0, |c| c.as_handle() as P),
            )
        });
        EeGfxPickBoxUnit {
            complex,
            pickable: crate::gamecpp::sim_calls::class_ask(ee_sim::units::cls_dispatch::EE_UNITS_BODY_IS_PICKABLE, cls)
                != 0,
            alive,
            category: rec::category(unit),
            unit_type: rec::unit_type(unit),
            player,
            outer_id,
            outer_land_building: crate::gamecpp::gameops_direct::uc_is_land_building(outer_cls, &[], &[]) != 0,
        }
    }

    fn push(&mut self, id: u32) {
        self.ids.push(id);
    }
}

impl PickerFields {
    fn walk(&mut self) -> (Walk, &mut [EeGfxPickEntry]) {
        (
            Walk { viewport: self.viewport, orthographic: self.orthographic, ids: Vec::new() },
            &mut self.entries[..self.count as usize],
        )
    }
}

fn collision_models() -> ee_sim::geom::collision::CollisionStore {
    crate::sim_world::with_world(|w| w.collision().shared())
}

/// EEUnitPicker::FindUnit: PickUnit's search (the picker's lock held), over the frame's view (ee_gfx pick_walk.rs).
fn find_unit(point: Ge2DPoint, prefer_resources: i32) -> P {
    let models = collision_models();
    let mut k = unit_picker();
    let view = EeGfxPickView {
        viewport: k.viewport,
        orthographic: k.orthographic,
        show_hidden: k.show_hidden != 0,
        free_camera: super::globals::get!(gFreeCamera),
        window_width: *super::records::at_head_mut::<u32>(super::global_objects::gGameWindowWidth.0 as P, 0),
    };
    let (mut host, entries) = k.walk();
    pick_walk::find_unit(&mut host, &models, entries, &view, point, prefer_resources != 0) as P
}

/// The game's unit picker (was EEGraphics.cpp's `EEUnitPicker gUnitPicker(0x600)`).
fn unit_picker() -> MutexGuard<'static, PickerFields> {
    static PICKER: OnceLock<Mutex<PickerFields>> = OnceLock::new();
    PICKER
        .get_or_init(|| {
            let mut vp = GeViewport::default();
            ee_ge_viewport_default(&mut vp);
            let empty = EeGfxPickEntry {
                location: GeTransformation::IDENTITY,
                model: None,
                volumes: None,
                collision_model: CollisionModelId::NULL,
                scale: 1.0,
                frame: 0,
                unit_id: 0,
            };
            let entries = vec![empty; 0x600].into_boxed_slice();
            Mutex::new(PickerFields { viewport: vp, entries, count: 0, show_hidden: 0, orthographic: false })
        })
        .lock()
        .unwrap()
}

/// EEUnitPicker::PickBox (PickUnits and PickUnitsInRectangle): under the lock, the ids of the units inside a screen
/// rectangle's frustum (`all`: every pickable unit, else `player`'s of a type).
pub fn pick_ids(rectangle: &GeRectangle, all: bool, player: *mut c_void, kind: i32) -> Vec<u32> {
    let _world = super::WorldReadGuard::acquire();
    let models = collision_models();
    let _guard = PickGuard::acquire();
    let mut picker = unit_picker();
    let (mut host, entries) = picker.walk();
    if !entries.is_empty() {
        let mut planes = [Ge3DPlane::default(); 6];
        ee_ge_viewport_frustum_planes(&host.viewport, rectangle, super::orthographic(), &mut planes);
        let sides = &[planes[2], planes[3], planes[4], planes[5]];
        if all {
            pick_walk::pick_units_in_rectangle(&mut host, &models, entries, Some(sides), kind as u32);
        } else {
            pick_walk::pick_units(&mut host, &models, entries, Some(sides), player, kind as u32);
        }
    }
    host.ids
}
