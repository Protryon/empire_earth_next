//! The unit picker's bodies (was EEUnitPicker.cpp; game core lane round 9): its walks' host (ee_gfx pick_walk.rs's
//! questions of the units, the classes and the picker), Contains, the pick's reference, AddUnit's entry,
//! Clear, Reset and the fog factor. Each C++ call or member is a case of EEUnitPicker.cpp's `EEPickerOp` (chained
//! from EERenderObject.cpp's `EECore9OpA`); the methods forward here. Only a game with a window runs these.

use ee_base::math::types::{Ge2DPoint, GeRectangle, GeTransformation};
use ee_data::unit_roles::Role;
use ee_render::gfx::pick::{admits, EeGfxPickAdd, EeGfxPickQuestion, EeGfxPickUnit};
use ee_render::gfx::pick_walk::{self, EeGfxPickBoxUnit, EeGfxPickEntry, EeGfxPickFindUnit, EeGfxPickView, PickHost};
use ee_sim::geom::catalog::ModelCatalog;
use ee_sim::geom::viewport::GeViewport;
use ee_sim::ids::{ClassId, UnitHandle, UnitHandleKey};
use std::sync::{Arc, Weak};

/// The unit picker (was EEGraphics.cpp's `EEUnitPicker gUnitPicker(0x600)`): the units the last fill drew, for the pointer
/// and the selection box. The session's cell owns it (`WorldCell::picker`). A frame's units are put in and a unit is
/// picked with the World in hand, so a pick never sees a frame that is half filled.
pub struct UnitPicker {
    viewport: GeViewport,
    entries: Box<[EeGfxPickEntry]>,
    /// The models this frame's entries name, bound at the first admitted entry.
    models: Weak<ModelCatalog>,
    count: u32,
    show_hidden: i32,
    orthographic: bool,
}

impl Default for UnitPicker {
    fn default() -> Self {
        let empty = EeGfxPickEntry {
            location: GeTransformation::IDENTITY,
            model: None,
            volumes: None,
            field: None,
            scale: 1.0,
            frame: 0,
            unit_id: 0,
        };
        Self {
            viewport: GeViewport::default(),
            entries: vec![empty; 0x600].into_boxed_slice(),
            models: Weak::new(),
            count: 0,
            show_hidden: 0,
            orthographic: false,
        }
    }
}

/// EEUnitPicker::Contains: search the active entries from the last one.
pub fn contains(owner: &crate::sim_world::WorldCell, id: u32) -> bool {
    let picker = owner.picker.lock();
    picker.entries[..picker.count as usize].iter().rev().any(|entry| entry.unit_id == id)
}

/// Whether the frame already draws `unit`: every drawn unit and every remembered copy is in the picker.
pub(crate) fn draws(owner: &crate::sim_world::WorldCell, unit: Option<UnitHandle>, sim_world: &ee_sim::World) -> bool {
    let id = super::records::try_with_unit_in(unit, |u| u.rts.mUnitID, sim_world);
    id.is_some_and(|id| contains(owner, id))
}

/// Picks a unit from `gUnitPicker` at screen point `at`.
pub(crate) fn pick_default_at(
    owner: &crate::sim_world::WorldCell,
    at: [f32; 2],
    prefer_resources: i32,
    reference: bool,
    sim_world: &mut ee_sim::World,
) -> Option<UnitHandle> {
    let _world = super::WorldReadGuard::acquire();
    let unit = find_unit(owner, Ge2DPoint { x: at[0], y: at[1] }, prefer_resources, sim_world);
    if reference && unit.is_some() {
        super::unit_reference(owner, unit, sim_world);
    }
    unit
}

/// Drop the previous frame's entries and adopt the current frame's view.
pub fn reset(owner: &crate::sim_world::WorldCell) {
    let mut k = owner.picker.lock();
    let n = k.count as usize;
    for e in &mut k.entries[..n] {
        e.model = None;
        e.field = None;
    }
    k.count = 0;
    k.models = Weak::new();
    k.viewport = owner.camera.frame.snapshot();
    k.orthographic = super::orthographic();
    k.show_hidden = super::global_objects::with_settings(|p| p.mL5BC);
}

/// EEUnitPicker::AddUnit: a unit at a transformation when there is room and it is big enough on screen (ee_gfx
/// pick.rs admits): its id, and its complex unit's physical model at the transformation, or its graphic's first model
/// at its stats' scale.
pub fn add_unit(
    owner: &crate::sim_world::WorldCell,
    unit: impl UnitHandleKey,
    loc: &GeTransformation,
    pixel_size: f32,
    sim_world: &ee_sim::World,
) {
    let mut picker = owner.picker.lock();
    let index = picker.count;
    let free_camera = owner.camera.free();
    let (admitted, id, model, simple_graphic) = super::records::read_unit_in(
        super::records::UnitKey::of(unit),
        |world, u| {
            let class = &world.class(u.unit.mUnitClass?)?.fields;
            let add = EeGfxPickAdd {
                count: index as u32,
                capacity: picker.entries.len() as u32,
                pixel_size,
                unit_type: class.mUnitType,
                category: class.mCategory,
                projectile: class.mIsProjectile,
                player_missile: class.has_role(Role::PlayerMissile),
                free_camera,
            };
            let model = u.unit.mComplexUnit.and_then(|id| world.units().get(id)).map(|cx| {
                let pm = &cx.physical_model;
                (pm.model, pm.built.clone(), pm.scale, pm.frame)
            });
            let admitted = admits(&add);
            if admitted && index == 0 {
                picker.models = Arc::downgrade(world.graphics().models());
            }
            let simple_graphic = if admitted && model.is_none() {
                let graphic = ee_sim::units::uc_anim::UnitGraphic::read(world, u);
                Some((graphic.model(), graphic.scale()))
            } else {
                None
            };
            Some((admitted, u.rts.mUnitID, model, simple_graphic))
        },
        sim_world,
    )
    .expect("live picker unit");
    if !admitted {
        return;
    }
    let entry = &mut picker.entries[index as usize];
    entry.unit_id = id;
    if let Some((model, built, scale, frame)) = model {
        entry.model = model;
        entry.volumes = built.as_ref().map(|built| built.volumes);
        entry.field = built.and_then(|built| built.mesh);
        entry.scale = scale;
        entry.frame = frame;
        entry.location = *loc;
    } else {
        entry.frame = 0;
        let (object, scale) = simple_graphic.expect("admitted pick without a physical model");
        entry.model = sim_world.graphics().model(object, 0);
        entry.volumes = None;
        entry.field = None;
        let scale = scale.expect("live unit stats for picker scale");
        entry.location = *loc;
        entry.scale = scale;
    }
    picker.count += 1;
}

struct Walk {
    models: Arc<ModelCatalog>,
    viewport: GeViewport,
    orthographic: bool,
    ids: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Candidate {
    ally: bool,
    id: ee_sim::ids::UnitId,
    land_building: bool,
}

impl Candidate {
    fn carrier(self, units: &ee_sim::world::unit::Units) -> Option<UnitHandle> {
        // Geometric tests and ranking happen after releasing the arena.
        // A unit removed since then is no candidate.
        units.get(self.id)?;
        Some(units.key_of(super::records::outer_part(units, self.id)).expect("live carrier"))
    }
}

impl PickHost for Walk {
    type Candidate = Candidate;
    type Picked = UnitHandle;
    fn find_unit(
        &mut self,
        _: u32,
        id: u32,
        sim_world: &ee_sim::World,
    ) -> Option<(Self::Candidate, EeGfxPickFindUnit)> {
        let key = super::records::UnitKey::message(id, sim_world)?;
        let gaia = super::records::player_in(sim_world, 0);
        super::records::read_unit_in(
            key,
            |world, u| {
                let class = &world.class(u.unit.mUnitClass.expect("picked unit class")).expect("live class").fields;
                let owner = u.rts.mPlayer.and_then(|id| world.player_key(id));
                let facts = EeGfxPickUnit {
                    complex: u.unit.mComplexUnit.is_some_and(|id| world.units().get(id).is_some()),
                    gaia: owner == gaia,
                    armed: owner == gaia
                        && ee_sim::world::UnitView::from_world_handle(world, u.as_handle())
                            .and_then(|view| view.stats())
                            .is_some_and(|stats| stats.upgrade().fields.mAttack > 0.0),
                    wall: class.mIsWall,
                    hit_points: u.unit.mHitPoints,
                    family: class.mFamily,
                    category: class.mCategory,
                    resource_type: u.unit.mResourceType,
                    resource_amount: u.unit.mResourceAmount as i32,
                };
                Some((
                    Candidate {
                        ally: super::map::player_is_ally(super::map::local(world), owner, world),
                        id: world.units().id_of_handle(u.as_handle())?,
                        land_building: ee_sim::units::cls_dispatch::is_land_building(class.mCategory),
                    },
                    EeGfxPickFindUnit { facts, tile_x: u.rts.mTileX },
                ))
            },
            sim_world,
        )
    }

    fn ask(&mut self, unit: Self::Candidate, question: EeGfxPickQuestion) -> bool {
        if question == EeGfxPickQuestion::LandBuilding {
            return unit.land_building;
        }
        unit.ally
    }

    fn group_nonempty(&mut self, sim_world: &ee_sim::World) -> bool {
        let player = crate::gamecpp::map::local(sim_world);
        super::message::with_selected_members(player, |members| !members.is_empty(), sim_world)
    }

    fn pixel_size(&mut self, entry: &EeGfxPickEntry) -> f32 {
        if let Some(volumes) = &entry.volumes {
            return ee_sim::geom::visibility::volumes_pixel_size(
                &entry.location,
                entry.scale,
                volumes,
                &self.viewport,
                self.orthographic,
            );
        }
        let info = entry
            .model
            .and_then(|id| self.models.info(id))
            .cloned()
            .unwrap_or_else(ee_sim::geom::model_info::ModelInfo::constructed);
        ee_sim::geom::visibility::placed_pixel_size(
            &entry.location,
            entry.scale,
            entry.frame as usize,
            &info,
            &self.viewport,
            self.orthographic,
        )
    }

    fn carrier(&mut self, unit: Self::Candidate, sim_world: &ee_sim::World) -> Option<UnitHandle> {
        super::records::read_unit_in(
            super::records::UnitKey::Id(unit.id),
            |world, _| unit.carrier(world.units()),
            sim_world,
        )
    }

    fn box_unit(&mut self, _: u32, id: u32, sim_world: &ee_sim::World) -> Option<EeGfxPickBoxUnit> {
        let key = super::records::UnitKey::message(id, sim_world)?;
        super::records::read_unit_in(
            key,
            |w, u| {
                let units = w.units();
                let uid = units.id_of_handle(u.as_handle())?;
                let oid = super::records::outer_part(units, uid);
                let outer = units.get(oid).expect("live outer unit");
                let class = &w.class(u.unit.mUnitClass.expect("picked unit class")).expect("live class").fields;
                let player = u.rts.mPlayer.and_then(|pid| w.player(pid)).map(|p| p.handle());
                Some(EeGfxPickBoxUnit {
                    complex: u.unit.mComplexUnit.is_some(),
                    pickable: ee_sim::units::cls_dispatch::pickable(class.mCategory, class.mUnitType, class.mIsFlare),
                    alive: u.unit.mHitPoints > 0,
                    category: class.mCategory,
                    unit_type: class.mUnitType,
                    player_missile: class.has_role(Role::PlayerMissile),
                    player,
                    outer_id: outer.rts.mUnitID,
                    outer_land_building: outer
                        .unit
                        .mUnitClass
                        .and_then(|id| w.class(id))
                        .is_some_and(|c| ee_sim::units::cls_dispatch::is_land_building(c.fields.mCategory)),
                })
            },
            sim_world,
        )
    }

    fn push(&mut self, id: u32) {
        self.ids.push(id);
    }
}

impl UnitPicker {
    fn walk(&mut self, models: Arc<ModelCatalog>) -> (Walk, &mut [EeGfxPickEntry]) {
        (
            Walk { models, viewport: self.viewport, orthographic: self.orthographic, ids: Vec::new() },
            &mut self.entries[..self.count as usize],
        )
    }
}

/// EEUnitPicker::FindUnit: PickUnit's search, over the frame's view (ee_gfx pick_walk.rs).
fn find_unit(
    owner: &crate::sim_world::WorldCell,
    point: Ge2DPoint,
    prefer_resources: i32,
    sim_world: &ee_sim::World,
) -> Option<UnitHandle> {
    #[cfg(test)]
    if let Some((hit, expected_preference)) = TEST_HIT.get() {
        assert_eq!(prefer_resources, expected_preference, "resource preference is not a reference flag");
        return Some(hit);
    }
    let mut k = owner.picker.lock();
    let models = k.models.upgrade()?;
    let view = EeGfxPickView {
        viewport: k.viewport,
        orthographic: k.orthographic,
        show_hidden: k.show_hidden != 0,
        free_camera: owner.camera.free(),
        window_width: super::global_objects::with_settings(|p| p.mGameWindowWidth),
    };
    let (mut host, entries) = k.walk(models.clone());
    pick_walk::find_unit(&mut host, &*models, entries, &view, point, prefer_resources != 0, sim_world)
}

/// Whose units a box pick takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickScope {
    /// Every pickable unit (`PickUnitsInRectangle`).
    Pickable,
    /// The units of a player (none: any player's) (`PickUnits`).
    Owned(Option<ee_sim::ids::PlayerHandle>),
}

/// EEUnitPicker::PickBox (PickUnits and PickUnitsInRectangle): the ids of the units of `scope` and of
/// a type inside a screen rectangle's frustum.
pub fn pick_ids(
    owner: &crate::sim_world::WorldCell,
    rectangle: &GeRectangle,
    scope: PickScope,
    class: Option<ClassId>,
    sim_world: &ee_sim::World,
) -> Vec<u32> {
    let _world = super::WorldReadGuard::acquire();
    let mut picker = owner.picker.lock();
    let Some(models) = picker.models.upgrade() else { return Vec::new() };
    let (mut host, entries) = picker.walk(models.clone());
    if !entries.is_empty() {
        let planes = host.viewport.frustum_world_planes(rectangle, super::orthographic());
        let sides = &[planes[2], planes[3], planes[4], planes[5]];
        let unit_type = class.map(|class| u32::from(class.raw()));
        match scope {
            PickScope::Pickable => {
                pick_walk::pick_units_in_rectangle(&mut host, &*models, entries, Some(sides), unit_type, sim_world);
            }
            PickScope::Owned(player) => {
                pick_walk::pick_units(&mut host, &*models, entries, Some(sides), player, unit_type, sim_world);
            }
        }
    }
    host.ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim_world::WorldCell;

    /// Two sessions of one process used to share the picker.
    #[test]
    fn a_session_picks_from_its_own_frame() {
        let (played, other) = (WorldCell::isolated(), WorldCell::isolated());
        {
            let mut picker = played.picker.lock();
            picker.entries[0].unit_id = 31;
            picker.count = 1;
        }
        assert_eq!((contains(&played, 31), contains(&other, 31)), (true, false));
        reset(&other);
        assert!(contains(&played, 31));
        reset(&played);
        assert!(!contains(&played, 31));
    }
    use ee_sim::world::unit::{Unit, Units};

    /// The fish out of sight and their remembered copy used to be drawn both, one school in the other.
    #[test]
    fn a_unit_in_the_picker_is_drawn_already() {
        let owner = WorldCell::isolated();
        let mut world = ee_sim::World::new();
        let [drawn, other] = [31, 32].map(|id| {
            let mut unit = Box::new(Unit::new(false));
            unit.rts.mUnitID = id;
            Some(world.units_mut().insert(unit, false).1)
        });
        assert!(!draws(&owner, drawn, &world));
        {
            let mut picker = owner.picker.lock();
            picker.entries[0].unit_id = 31;
            picker.count = 1;
        }
        assert_eq!([drawn, other, None].map(|unit| draws(&owner, unit, &world)), [true, false, false]);
    }

    #[test]
    fn a_ranked_pick_cannot_follow_a_recycled_slot() {
        let mut units = Units::new();
        let (id, handle) = units.insert(Box::new(Unit::new(false)), false);
        let hit = Candidate { ally: true, id, land_building: false };
        assert_eq!(hit.carrier(&units), Some(handle));
        units.remove(id).unwrap();
        let (next, _) = units.insert(Box::new(Unit::new(false)), false);
        assert_ne!(id, next);
        assert_eq!(hit.carrier(&units), None);
    }
}

#[cfg(test)]
thread_local! {
    pub(super) static TEST_HIT: std::cell::Cell<Option<(UnitHandle, i32)>> = const { std::cell::Cell::new(None) };
}
