//! Record operations used when loading or repairing a complex unit and its
//! doppelganger. File I/O, saved-ID callbacks and action dispatch stay with
//! the caller. Each edit uses the supplied unit or World for its whole lifetime.

#[cfg(test)]
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{BehaviorId, DoppelgangerId, GraphicObjectHandle, HerdHandle, PatrolGroupId, TileHandle, UnitHandle};
use crate::save_versions::LoadSource;
#[cfg(test)]
use crate::unit_ids::EEUnitCategory;
use crate::units::obj_fields::EeUnitsComplexDopFields;
use crate::units::obj_fields::ImageLink;
use crate::units::rec;
use crate::units::waypoints::EeUnitsWaypoints;
use crate::world::unit_fields::EeUnitsProductionEntry;
use crate::world::Unit;
use crate::World;
use ee_base::math::types::GeTransformation;

/// Completed entries from the first four variable-length sections.
/// The counts start independent reads, so a short section can be followed
/// by a successful one. Install the prefixes together before any callback.
#[derive(Default)]
pub(super) struct SavedOrders {
    pub behavior: Option<BehaviorId>,
    pub build: Vec<EeUnitsProductionEntry>,
    pub citizens: Vec<u32>,
    pub cargo: Vec<u32>,
    pub waypoints: EeUnitsWaypoints,
}

pub(super) enum UnitEdit {
    SavedLink(crate::units::unit_load::Link, u32),
    Location(GeTransformation),
    Scale(f32),
    Orders(SavedOrders),
    ClearCitizens,
    ClearCargo,
    RestoreCargo(Vec<Option<crate::ids::UnitId>>),
    ClearClassless,
    ResizeTurrets(usize),
    Patrol(Option<PatrolGroupId>),
    CurrentResearch(Option<TechnologyId>),
    Behavior(Option<BehaviorId>),
    Herd(Option<HerdHandle>),
    EraseHeld(usize),
    PhysicsAction(u32),
    #[cfg(test)]
    ProductionTime(i32),
    WeaponTag(u32),
    ClearReleasedEffects,
    AreaEffects(u32),
    RottingTime(i32),
    Resource(i32),
    ResizeHeld(usize),
    Held(usize, u32),
    Variable(usize, i32),
    ClearLastAttacker,
    ClearOwner,
}

impl UnitEdit {
    pub(super) fn apply(self, u: &mut Unit) {
        let x = &mut u.complex;
        match self {
            Self::SavedLink(link, id) => link.save_id(u, id),
            Self::Location(t) => u.physical_model.location = t,
            Self::Scale(v) => u.physical_model.scale = v,
            Self::Orders(orders) => {
                x.behavior = orders.behavior;
                x.build_queue = orders.build;
                x.citizen_build_queue.clear();
                x.citizen_build_queue.resize(orders.citizens.len(), None);
                x.cargo.clear();
                if u.pending_load_refs.is_some() || !orders.citizens.is_empty() || !orders.cargo.is_empty() {
                    let pending = u.pending_load_refs_mut();
                    pending.citizen_build_queue = orders.citizens;
                    pending.cargo = orders.cargo;
                }
                if let Some(waypoints) = u.waypoints.as_deref_mut() {
                    *waypoints = orders.waypoints;
                }
            }
            Self::ClearCitizens => {
                x.citizen_build_queue.clear();
                if let Some(p) = u.pending_load_refs.as_deref_mut() {
                    p.citizen_build_queue.clear();
                }
            }
            Self::ClearCargo => {
                x.cargo.clear();
                if let Some(p) = u.pending_load_refs.as_deref_mut() {
                    p.cargo.clear();
                }
            }
            Self::RestoreCargo(cargo) => {
                x.cargo = cargo;
                if let Some(p) = u.pending_load_refs.as_deref_mut() {
                    p.cargo.clear();
                }
            }
            Self::ClearClassless => crate::units::dop_repair::clear_classless(u),
            Self::ResizeTurrets(parts) => crate::units::dop_repair::resize_turrets(x, parts),
            Self::Patrol(id) => x.patrol_group = id,
            Self::CurrentResearch(v) => x.current_research = v,
            Self::Behavior(id) => x.behavior = id,
            Self::Herd(id) => x.herd = id,
            Self::EraseHeld(i) => {
                x.held_units.remove(i);
            }
            Self::PhysicsAction(v) => x.current_physics_action = v,
            #[cfg(test)]
            Self::ProductionTime(v) => x.production_time = v,
            Self::WeaponTag(v) => x.weapon_tag_point = v,
            Self::ClearReleasedEffects => x.area_effects.clear(),
            Self::AreaEffects(v) => x.num_area_effects = v,
            Self::RottingTime(v) => x.rotting_away_time = v,
            Self::Resource(v) => u.unit.resource_amount = v,
            Self::ResizeHeld(n) => {
                x.held_units.resize(n, None);
                u.pending_load_refs_mut().held_units.resize(n, 0);
            }
            Self::Held(i, id) => u.pending_load_refs_mut().held_units[i] = id,
            Self::Variable(i, value) => x.unit_variables[i] = value,
            Self::ClearLastAttacker => x.last_attacker = None,
            Self::ClearOwner => x.owner = None,
        }
    }
}

pub(super) enum Appearance {
    Complex(Option<UnitHandle>),
    Simple { scale: f32, position: [f32; 3] },
}

/// Resolve the observed unit and the destination generation again after the model
/// lookup. Only a surviving image acquires a reference to the returned graphic.
pub(super) struct Observation {
    pub unit: Option<UnitHandle>,
    pub model: Option<GraphicObjectHandle>,
    pub appearance: Appearance,
}

impl RecordUpdate<DoppelgangerId> for Observation {
    type Output = Option<GraphicObjectHandle>;
    fn apply(self, world: &mut World, id: DoppelgangerId) -> Self::Output {
        let Self { unit, model, appearance } = self;
        let mut view = world.doppelganger(id)?.complex.clone();
        view.model = ImageLink::to(model);
        match appearance {
            Appearance::Complex(source) => {
                let u = rec::unit_in(world, source);
                view.frame = u.map_or(0, |u| u.physical_model.frame);
                view.animation = u.map_or(0, |u| u.complex.animation);
                if u.is_some_and(|u| u.complex.is_built) {
                    view.packed_hit_points |= i32::MIN;
                }
                view.transformation = u.map(|u| u.physical_model.location).unwrap_or_default();
                view.scale = u.map_or(0., |u| u.physical_model.scale);
                view.parts = u.map(crate::units::obj_fields::PartAngles::of).unwrap_or_default();
                view.is_foundation = u.is_some_and(|u| {
                    u.rts.object_kind.value == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.is_foundation
                });
            }
            Appearance::Simple { scale, position } => {
                crate::units::dop_file::place_simple(&mut view, scale);
                for (row, v) in view.transformation.m.iter_mut().zip(position) {
                    row[3] = v;
                }
            }
        }
        (view.tile_x, view.tile_y) =
            rec::unit_in(world, unit).map(|u| (u.rts.tile_x, u.rts.tile_y)).unwrap_or_default();
        world.doppelganger_mut(id)?.complex = view;
        model
    }
}

fn finish_fractions(world: &mut World, unit: UnitHandle, legacy: bool) {
    let Some(u) = rec::unit_in(world, unit) else { return };
    let stats = world.upgrade(u.unit.stats);
    let class = u.unit.unit_class.and_then(|id| world.class(id));
    let input = crate::units::unit_load::EeUnitsFinishLoadIn {
        max_hit_points: stats.map_or(0, |s| s.fields.max_hit_points),
        flight_time: stats.map_or(0, |s| s.fields.flight_time),
        power: stats.map_or(0, |s| s.fields.power),
        garrison_capacity: class.map_or(0, |c| c.fields.garrison_capacity),
    };
    let kind = class.map(|c| c.fields.unit_type).unwrap_or_default();
    let land = legacy && class.is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.category));
    let Some(u) = rec::unit_mut_in(world, unit) else { return };
    crate::units::unit_load::finish_fractions(&mut u.complex, &input);
    if legacy {
        crate::units::dop_more::old_foundation(u, land, kind);
    }
}

/// An edit of a complex image, whose handle is the target.
pub(super) enum ImageEdit {
    PackAmount(Option<UnitHandle>),
    /// The model record.
    Model(EeUnitsComplexDopFields),
}

pub(super) enum RecordEdit {
    Unit(UnitEdit),
    FinishFractions { legacy: bool },
    LauncherClass(u32),
    Scale { saved: f32, source: LoadSource },
    ClassDeletability,
}

/// Ordinary edits target a handle. Sight updates use the published map
/// view so an editor map remains distinct from the active map. Return
/// only owned work for callbacks after releasing the arena.
pub(super) trait RecordUpdate<Target = UnitHandle>: Sized {
    type Output;
    fn apply(self, world: &mut World, target: Target) -> Self::Output;
    fn commit_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        target: Target,
        sim_world: &mut crate::World,
    ) -> Self::Output {
        owner.update_in(sim_world, |world| self.apply(world, target))
    }
}

/// Read the pending ID, find its owning player's route and transfer the
/// unit reference without exposing an unretained group between operations.
pub(super) struct RestorePatrol(pub i32);

impl RecordUpdate for RestorePatrol {
    type Output = i32;

    fn apply(self, world: &mut World, target: UnitHandle) -> i32 {
        use super::player::PlayerQuery;
        use super::player_body::PatrolById;
        let Some(unit) = rec::unit_in(world, target) else { return 3 };
        let saved = unit.pending_load_refs().map_or(0, |p| p.patrol_group);
        let id = if saved == u32::MAX {
            None
        } else {
            let player = rec::player_key_in(world, unit.rts.player);
            PatrolById(saved).read(world, player)
        };
        UnitEdit::Patrol(id).apply(rec::unit_mut_in(world, target).expect("live patrol unit"));
        if let Some(group) = id {
            world.patrol_groups_mut().get_mut(group).expect("live patrol group handle").retain();
        } else if saved != u32::MAX {
            return 3;
        }
        self.0
    }
}

/// A live image inherits its owner's footprint and tile. Save records
/// supply their own kind before the links are read from disk.
pub(super) enum NewImage {
    Live,
    Saved(bool),
}
pub(super) struct CreatedImage {
    pub id: DoppelgangerId,
    pub tile: Option<TileHandle>,
    pub complex: Option<UnitHandle>,
}
impl RecordUpdate<Option<UnitHandle>> for NewImage {
    type Output = CreatedImage;
    fn apply(self, world: &mut World, unit: Option<UnitHandle>) -> CreatedImage {
        let (large, tile, complex) = match self {
            Self::Saved(large) => (large, None, None),
            Self::Live => {
                let raw = rec::unit_in(world, unit);
                let tile = raw.and_then(|u| world.map()?.tile_at_pos(u.rts.tile?)?.key());
                let complex = raw.and_then(|u| world.units().key_of(u.unit.complex_unit?));
                let large = raw.is_some_and(|u| {
                    u.rts.object_kind.value >= crate::units::kinds::EE_OBJECT_UNIT
                        && (complex.is_some()
                            || u.unit.unit_class.and_then(|id| world.class(id)).is_some_and(|c| c.fields.tile_size > 1))
                });
                (large, tile, complex)
            }
        };
        let mut obj = super::obj_fields::DoppelgangerObj::default();
        obj.base.is_complex = large;
        if large {
            obj.complex.reset();
        }
        CreatedImage { id: world.register_doppelganger(obj), tile, complex }
    }
}

/// Register an image after its nested load and before attaching its tile.
/// The queue only appends an ID here. Actual repair runs later, outside
/// the arena borrow.
pub(super) fn queue_loaded_image(world: &mut World, id: DoppelgangerId, tile: TileHandle) {
    world.restorables.push(crate::world::restore::Restorable::Doppelganger(id));
    super::dm_dop::Links { tile: Some(Some(tile)), ..Default::default() }.apply(world, id);
}

impl RecordUpdate<DoppelgangerId> for super::dm_dop::Links {
    type Output = super::dm_dop::ModelTail;
    fn apply(self, w: &mut World, id: DoppelgangerId) -> Self::Output {
        let tile = self.tile.map(|t| w.map()?.array_index_of_handle(t?));
        let d = w.doppelganger_mut(id)?;
        if let Some(unit) = self.unit {
            d.base.unit = unit;
        }
        if let Some(player) = self.player {
            d.base.player = player;
        }
        if let Some(tile) = tile {
            d.base.tile = tile;
        }
        d.base.is_complex.then(|| d.complex.clone())
    }
}

impl RecordUpdate<DoppelgangerId> for ImageEdit {
    type Output = ();
    fn apply(self, world: &mut World, id: DoppelgangerId) {
        match self {
            Self::PackAmount(source) => {
                let amount = rec::unit_in(world, source).map_or(0, |u| {
                    let class = u.unit.unit_class.and_then(|id| world.class(id));
                    if class
                        .is_some_and(|c| c.fields.category == crate::unit_ids::EEUnitCategory::kUnitCategoryResource)
                    {
                        u.unit.resource_amount | i32::MIN
                    } else {
                        u.unit.hit_points
                    }
                });
                if let Some(d) = world.doppelganger_mut(id) {
                    d.complex.packed_hit_points = amount;
                }
            }
            Self::Model(fields) => {
                if let Some(image) = world.doppelganger_mut(id) {
                    image.complex = fields;
                }
            }
        }
    }
}

impl RecordUpdate for RecordEdit {
    type Output = ();
    fn apply(self, world: &mut World, target: UnitHandle) {
        match self {
            Self::Unit(edit) => {
                if let Some(u) = rec::unit_mut_in(world, target) {
                    edit.apply(u);
                }
            }
            Self::FinishFractions { legacy } => finish_fractions(world, target, legacy),
            Self::LauncherClass(index) => {
                if let Some(id) = world.units().id_of_handle(target) {
                    crate::units::unit_load::restore_launcher_class(world, id, index);
                }
            }
            Self::Scale { saved, source } => {
                let scale = crate::units::unit_load::saved_scale(saved, source == LoadSource::Scenario, || {
                    let class = rec::unit_in(world, target)?.unit.unit_class?;
                    Some(world.class(class)?.fields.scale)
                });
                if let Some(u) = rec::unit_mut_in(world, target) {
                    UnitEdit::Scale(scale).apply(u);
                }
            }
            Self::ClassDeletability => {
                let deletable = rec::unit_in(world, target)
                    .and_then(|u| world.class(u.unit.unit_class?))
                    .is_some_and(|c| c.fields.is_deletable);
                if let Some(u) = rec::unit_mut_in(world, target) {
                    u.complex.is_deletable = deletable;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::world::unit_fields::EeUnitsIgnoredTarget;

    #[test]
    fn repair_queue_and_tile_are_owned_by_the_loading_world() {
        use crate::world::restore::Restorable;
        let mut w = World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        w.name_map(&mut map);
        map.reserve_tiles(2);
        map.take_next_tile(0.).unwrap();
        let (index, tile) = map.take_next_tile(0.).unwrap();
        w.install_map(map);
        let id = NewImage::Saved(true).apply(&mut w, None).id;
        w.restorables.push(Restorable::Effects(crate::ids::EffectManagerHandle::fixture(3)));
        queue_loaded_image(&mut w, id, tile.unwrap());
        assert_eq!(w.doppelganger(id).unwrap().base.tile, Some(index));
        assert_eq!(w.restorables.at(0), Some(Restorable::Effects(crate::ids::EffectManagerHandle::fixture(3))));
        assert_eq!(w.restorables.at(1), Some(Restorable::Doppelganger(id)));
        assert_eq!(w.restorables.at(2), None);
        assert_eq!(World::new().restorables.at(0), None);
    }

    #[test]
    fn new_images_start_off_the_map_or_on_their_unit() {
        let mut w = World::new();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.is_valid = true;
        unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (uid, handle) = w.units_mut().insert(unit, false);
        w.units_mut().get_mut(uid).unwrap().unit.complex_unit = Some(uid);
        let live = NewImage::Live.apply(&mut w, Some(handle));
        assert_eq!((live.tile, live.complex), (None, Some(handle)));
        assert!(w.doppelganger(live.id).unwrap().base.is_complex);
        let empty = NewImage::Saved(false).apply(&mut w, None);
        assert!(!w.doppelganger(empty.id).unwrap().base.is_complex);
        let saved = NewImage::Saved(true).apply(&mut w, None);
        let obj = w.doppelganger(saved.id).unwrap();
        assert_eq!(obj.complex.tile_x, -10000);
    }
    #[test]
    fn load_resolves_the_class_and_only_reconstructs_old_foundations() {
        let mut world = World::new();
        let mut class = crate::world::UnitClass::new();
        class.fields.unit_type = ClassId::new(43);
        class.fields.category = EEUnitCategory::kUnitCategoryBuilding;
        class.fields.scale = 1.25;
        let id = crate::ids::ClassId::new(3);
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(Unit::new(true));
        unit.unit.unit_class = Some(id);
        unit.unit.hit_points = 1;
        unit.complex.is_built = false;
        unit.complex.is_foundation = false;
        let (_, handle) = world.units_mut().insert(unit, false);
        RecordEdit::Scale { saved: 2.0, source: LoadSource::Scenario }.apply(&mut world, handle);
        RecordEdit::LauncherClass(3).apply(&mut world, handle);
        RecordEdit::FinishFractions { legacy: false }.apply(&mut world, handle);
        let u = rec::unit_in(&world, handle).unwrap();
        assert!(!u.complex.is_foundation);
        assert_eq!(u.physical_model.scale, 1.25);
        assert_eq!(u.complex.launcher_class, Some(id));
        RecordEdit::Scale { saved: 2.0, source: LoadSource::SavedGame }.apply(&mut world, handle);
        RecordEdit::FinishFractions { legacy: true }.apply(&mut world, handle);
        let u = rec::unit_in(&world, handle).unwrap();
        assert!(u.complex.is_foundation);
        assert_eq!(u.physical_model.scale, 2.0);
    }

    #[test]
    fn loaded_ids_remain_pending_until_repair_and_clears_reset_both_lists() {
        use UnitEdit::*;
        let mut unit = Unit::new(true);
        unit.complex.unit_variables = vec![0; 2];
        let entry = EeUnitsProductionEntry { technology: TechnologyId::new(42), flag: -1 };
        Orders(SavedOrders { build: vec![entry], citizens: vec![91], cargo: vec![45], ..Default::default() })
            .apply(&mut unit);
        for edit in [ResizeHeld(2), Held(1, 23), Variable(1, -42)] {
            edit.apply(&mut unit);
        }
        let pending = unit.pending_load_refs().unwrap();
        assert_eq!(pending.citizen_build_queue, [91]);
        assert_eq!(pending.cargo, [45]);
        assert_eq!(pending.held_units, [0, 23]);
        assert_eq!(unit.complex.held_units, [None, None]);
        assert_eq!(unit.complex.citizen_build_queue, [None]);
        assert_eq!(unit.complex.unit_variables, [0, -42]);
        assert_eq!(unit.complex.build_queue, [entry]);
        for edit in [ClearCitizens, ClearCargo, EraseHeld(0)] {
            edit.apply(&mut unit);
        }
        assert!(unit.complex.citizen_build_queue.is_empty());
        let pending = unit.pending_load_refs().unwrap();
        assert!(pending.citizen_build_queue.is_empty() && pending.cargo.is_empty());
        assert_eq!(unit.complex.held_units, [None]);
        Orders(SavedOrders::default()).apply(&mut unit);
        assert!(unit.complex.build_queue.is_empty());
        Orders(SavedOrders { build: vec![entry], ..Default::default() }).apply(&mut unit);
        RestoreCargo(vec![None]).apply(&mut unit);
        assert_eq!(unit.complex.build_queue, [entry]);
        assert_eq!(unit.complex.cargo, [None]);
    }

    #[test]
    fn save_queries_resolve_citizens_in_the_supplied_world_and_preserve_scalar_widths() {
        let mut w = World::new();
        let mut target = Box::new(Unit::new(true));
        target.rts.is_valid = true;
        target.rts.unit_id = u32::MAX - 1;
        let (id, _) = w.units_mut().insert(target, false);
        let mut u = Box::new(Unit::new(true));
        u.complex.citizen_build_queue = vec![Some(id), None];
        u.complex.num_turret_angles = 2;
        u.complex.ignored_targets.push(EeUnitsIgnoredTarget {
            tile_x: -3,
            tile_y: 5,
            from_x: 71,
            from_y: -1,
            unit_id: u32::MAX,
            time: 33,
        });
        u.complex.turret_angles = vec![1.0, -3.25];
        let (_, h) = w.units_mut().insert(u, false);
        let saved = rec::unit_in(&w, h).unwrap();
        assert_eq!(saved.complex.turret_angles[1], -3.25);
        assert_eq!(crate::units::dop_save::citizen_id(&w, saved.complex.citizen_build_queue[0]), Some(u32::MAX - 1));
        assert_eq!(crate::units::dop_save::citizen_id(&w, saved.complex.citizen_build_queue[1]), None);
        assert_eq!(crate::units::dop_save::citizen_id(&World::new(), saved.complex.citizen_build_queue[0]), None);
        RecordEdit::Unit(UnitEdit::ResizeTurrets(0)).apply(&mut w, h);
        assert!(rec::unit_in(&w, h).unwrap().complex.turret_angles.is_empty());
    }

    #[test]
    fn live_fields_stay_on_the_target_and_fraction_repair_uses_class_defaults() {
        use UnitEdit::*;
        let mut w = World::new();
        let (_, h) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        let half = 0.5_f32.to_bits() as i32;
        for e in [
            Patrol(None),
            CurrentResearch(Some(TechnologyId::new(-2))),
            Behavior(None),
            Herd(None),
            ClearOwner,
            ClearLastAttacker,
            PhysicsAction(u32::MAX),
            ProductionTime(3),
            WeaponTag(84),
            ClearReleasedEffects,
            AreaEffects(3),
            RottingTime(-3),
            Resource(50),
        ] {
            RecordEdit::Unit(e).apply(&mut w, h);
        }
        let x = &mut rec::unit_mut_in(&mut w, h).unwrap().complex;
        x.flight_time = half;
        x.garrison_count = half;
        x.last_hit_points = 0;
        x.power = 0;
        RecordEdit::ClassDeletability.apply(&mut w, h);
        RecordEdit::FinishFractions { legacy: false }.apply(&mut w, h);
        let u = rec::unit_in(&w, h).unwrap();
        let x = &u.complex;
        assert!(!x.is_deletable);
        assert_eq!((x.last_hit_points, x.flight_time, x.garrison_count, x.power), (0, 1, 1, 0));
        assert_eq!(
            (x.current_physics_action, x.current_research, x.production_time),
            (u32::MAX, Some(TechnologyId::new(-2)), 3)
        );
        assert_eq!(
            (x.weapon_tag_point, x.num_area_effects, x.rotting_away_time, u.unit.resource_amount),
            (84, 3, -3, 50)
        );
    }

    #[test]
    fn a_loaded_model_tail_respects_the_image_generation() {
        let mut world = World::new();
        let image = world.register_doppelganger(Default::default());
        let mut tail = EeUnitsComplexDopFields { frame: 9, tile_x: 42, ..Default::default() };
        tail.transformation.m[0][3] = 4.5;
        ImageEdit::Model(tail.clone()).apply(&mut world, image);
        assert_eq!(world.doppelganger(image).unwrap().complex, tail);
        world.remove_doppelganger(image).unwrap();
        let replacement = world.register_doppelganger(Default::default());
        let original = world.doppelganger(replacement).unwrap().complex.clone();
        ImageEdit::Model(tail).apply(&mut world, image);
        assert_eq!(world.doppelganger(replacement).unwrap().complex, original);
    }

    #[test]
    fn doppelganger_copies_the_seen_unit() {
        let mut w = World::new();
        let mut u = Box::new(Unit::new(true));
        u.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.complex.is_foundation = true;
        u.unit.resource_amount = 55;
        u.unit.hit_points = 9;
        u.physical_model.frame = 11;
        u.physical_model.scale = 1.25;
        u.complex.animation = 48;
        u.complex.turret_angles = vec![0.75];
        u.complex.orbitals = vec![crate::world::unit_fields::EeUnitsOrbital { model: None, speed: 2.0, angle: -1.5 }];
        let (_, source) = w.units_mut().insert(u, false);
        let id = w.register_doppelganger(Default::default());
        let cid = crate::ids::ClassId::new(3);
        let mut cls = crate::world::unit_class::UnitClass::new();
        cls.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryResource;
        w.unit_classes_mut().insert(cid, cls);
        rec::unit_mut_in(&mut w, source).unwrap().unit.unit_class = Some(cid);
        ImageEdit::PackAmount(Some(source)).apply(&mut w, id);
        let model = Some(GraphicObjectHandle::fixture(37));
        assert_eq!(
            Observation { unit: Some(source), model, appearance: Appearance::Complex(Some(source)) }.apply(&mut w, id),
            model
        );
        let d = &w.doppelganger(id).unwrap().complex;
        assert!(d.is_foundation);
        assert_eq!(d.model.live(), Some(GraphicObjectHandle::fixture(37)));
        assert_eq!((d.packed_hit_points, d.frame, d.animation, d.scale), (i32::MIN | 55, 11, 48, 1.25));
        assert_eq!(
            (&d.parts.orbitals[..], &d.parts.wheels[..], &d.parts.turrets[..]),
            (&[-1.5][..], &[][..], &[0.75][..])
        );
        // the unit turns on, its image does not
        rec::unit_mut_in(&mut w, source).unwrap().complex.turret_angles[0] = 3.0;
        assert_eq!(w.doppelganger(id).unwrap().complex.parts.turrets, [0.75]);
        rec::unit_mut_in(&mut w, source).unwrap().unit.unit_class = None;
        ImageEdit::PackAmount(Some(source)).apply(&mut w, id);
        let rts = &mut rec::unit_mut_in(&mut w, source).unwrap().rts;
        (rts.tile_x, rts.tile_y) = (-10000, 8);
        let simple = Appearance::Simple { scale: 0., position: [1., 2., 3.] };
        assert_eq!(Observation { unit: Some(source), model, appearance: simple }.apply(&mut w, id), model);
        let d = &w.doppelganger(id).unwrap().complex;
        assert_eq!((d.tile_x, d.tile_y, d.scale, d.packed_hit_points), (-10000, 8, 0.0, i32::MIN | 9));
        assert!(d.parts.lists().into_iter().all(Vec::is_empty));
        let m = &d.transformation.m;
        assert_eq!([m[0][3], m[1][3], m[2][3]], [1.0, 2.0, 3.0]);
        w.remove_doppelganger(id).unwrap();
        let replacement = w.register_doppelganger(Default::default());
        assert_eq!(
            Observation { unit: Some(source), model, appearance: Appearance::Complex(Some(source)) }.apply(&mut w, id),
            None
        );
        assert!(w.doppelganger(replacement).unwrap().complex.model == ImageLink::None);
    }

    #[test]
    fn loaded_waypoints_require_complex_storage_and_keep_the_model_transform() {
        use UnitEdit::*;
        let mut u = Unit::new(true);
        let mut t = GeTransformation::IDENTITY;
        t.m[1][3] = -4.0;
        Location(t).apply(&mut u);
        Scale(1.25).apply(&mut u);
        let route = || {
            let mut orders = SavedOrders::default();
            orders
                .waypoints
                .push_back(crate::units::waypoints::EeUnitsWaypoint { distance: 5.0, ..Default::default() });
            Orders(orders)
        };
        route().apply(&mut u);
        assert!(u.waypoints.is_none());
        u.waypoints = Some(Box::default());
        route().apply(&mut u);
        assert_eq!(u.waypoints.as_ref().unwrap().front().unwrap().distance, 5.0);
        Orders(SavedOrders::default()).apply(&mut u);
        assert!(u.waypoints.as_ref().unwrap().is_empty());
        assert_eq!(u.physical_model.location.m[1][3], -4.0);
        assert_eq!(u.physical_model.scale, 1.25);
    }
}
