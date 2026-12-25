//! The render lists of one filled frame: what the fill (ee_game's gamecpp render_object.rs, under the world's read
//! lock) leaves for its drawing. A unit or map object of the frame is a value of its own, with the graphic it is drawn
//! with, so that the drawing asks nothing of the world or its tables.

use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::effects::reads::Gobj;
use crate::renderer::textures::AnimatedTextureId;
use ee_sim::geom::model_handle::ModelHandle;
use ee_sim::ids::ClassId;
use ee_sim::unit_ids::{EEUnitActionID, EEUnitCategory};

/// A map object of the frame (`EERenderShadow`).
#[derive(Clone, Debug, Default)]
pub struct RenderObject {
    pub location: [f32; 3],
    /// what it is drawn as (none: nothing)
    pub graphic: Option<Gobj>,
    pub model_scale: f32,
    pub selection_size: f32,
    pub shadow_scale: f32,
    pub health: f32,
    pub opacity: f32,
    pub fraction: f32,
    pub model_index: u32,
    pub current_frame: u32,
    pub next_frame: u32,
    pub is_fogged: bool,
}

impl RenderObject {
    pub fn place(&self) -> Ge3DPoint {
        let [x, y, z] = self.location;
        Ge3DPoint { x, y, z }
    }
}

/// A unit of the frame (`EERenderUnit`).
#[derive(Clone, Debug)]
pub struct RenderUnit {
    pub transformation: GeTransformation,
    pub player_color: [f32; 3],
    pub tint_color: [f32; 3],
    /// what it is drawn as (none: nothing), and the scaffolding around it
    pub graphic: Option<Gobj>,
    pub scaffolding: Option<Gobj>,
    /// Drawn in the place of the graphic's texture.
    pub texture: Option<AnimatedTextureId>,
    pub scale: f32,
    pub selection_size: f32,
    pub shadow_scale: f32,
    pub ground_z: f32,
    pub opacity: f32,
    /// the share of its power that is left, for the bar (none: no such bar)
    pub power: Option<f32>,
    pub fraction: f32,
    pub sub_model_offset_scale: f32,
    pub fog_scale: f32,
    /// its class's
    pub inner_collision_sphere: f32,
    pub class_scale: f32,
    pub air: bool,
    pub category: EEUnitCategory,
    pub unit_class_index: ClassId,
    pub command: EEUnitActionID,
    pub animation: i32,
    pub grid_size: i32,
    pub current_frame: u32,
    pub next_frame: u32,
    pub player_id: i32,
    pub area_effect_strength: u32,
    pub can_place: bool,
    pub is_fogged: bool,
    pub is_tinted: bool,
    pub has_sub_model_offset: bool,
    pub second_full_opacity: bool,
    /// the bars' fractions: its own hit points and its cargo's
    pub health_bars: Vec<f32>,
    /// the turning parts: yaw angles for the turrets' models, roll for the orbitals', pitch for the wheels'
    pub turret_angles: Vec<f32>,
    pub turret_models: Vec<Option<ModelHandle>>,
    pub orbital_angles: Vec<f32>,
    pub orbital_models: Vec<Option<ModelHandle>>,
    pub wheel_angles: Vec<f32>,
    pub wheel_models: Vec<Option<ModelHandle>>,
    pub name: Vec<u8>,
}

impl Default for RenderUnit {
    /// What every filling starts from: the identity transformation, white player and tint colours, no bars, parts or name.
    fn default() -> Self {
        RenderUnit {
            transformation: GeTransformation::IDENTITY,
            player_color: [1.0; 3],
            tint_color: [1.0; 3],
            graphic: None,
            scaffolding: None,
            texture: None,
            scale: 0.0,
            selection_size: 0.0,
            shadow_scale: 0.0,
            ground_z: 0.0,
            opacity: 0.0,
            power: None,
            fraction: 0.0,
            sub_model_offset_scale: 0.0,
            fog_scale: 0.0,
            inner_collision_sphere: 0.0,
            class_scale: 0.0,
            air: false,
            category: EEUnitCategory::default(),
            unit_class_index: ClassId::default(),
            command: EEUnitActionID::kActionInvalid,
            animation: 0,
            grid_size: 0,
            current_frame: 0,
            next_frame: 0,
            player_id: 0,
            area_effect_strength: 0,
            can_place: false,
            is_fogged: false,
            is_tinted: false,
            has_sub_model_offset: false,
            second_full_opacity: false,
            health_bars: Vec::new(),
            turret_angles: Vec::new(),
            turret_models: Vec::new(),
            orbital_angles: Vec::new(),
            orbital_models: Vec::new(),
            wheel_angles: Vec::new(),
            wheel_models: Vec::new(),
            name: Vec::new(),
        }
    }
}

/// A building being placed (`EERenderUnitRecord`): its render unit, the footprint grid's corner heights and
/// which of its cells can be built on, and its tile.
#[derive(Clone, Debug)]
pub struct RenderGhost {
    pub unit: RenderUnit,
    pub heights: [[f32; 12]; 12],
    pub usable: [[bool; 12]; 12],
    pub tile_x: i32,
    pub tile_y: i32,
    pub land_building: bool,
}

/// A textured 3D line (`EERenderLine`): its points (x, y, z, advance), texture and width.
#[derive(Clone, Debug, Default)]
pub struct ListLine {
    pub points: Vec<[f32; 4]>,
    pub texture: crate::scene::draw_names::EeGfxTexture,
    pub width: f32,
}

/// A render unit's place in the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSlot(usize);

/// A map object's place in the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectSlot(usize);

/// A render map's layer: the models drawn solid, those drawn see-through, the shadows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Solid = 0,
    SeeThrough = 1,
    Shadow = 2,
}

impl Layer {
    /// The layer a model is drawn in.
    pub fn drawn(see_through: bool) -> Self {
        if see_through {
            Self::SeeThrough
        } else {
            Self::Solid
        }
    }
}

/// One layer's entries, each filed under a texture.
type Filed<S> = Vec<(Option<AnimatedTextureId>, S)>;

/// The entries by texture id, equal textures in insertion order (a multimap's order; the original's was by the
/// texture's address).
fn by_texture<S>(layer: &mut Filed<S>) {
    layer.sort_by_key(|(texture, _)| texture.map_or(0, |t| t.to_raw()));
}

/// What one fill leaves for the frame's drawing: the render units and objects, each made anew, the ghost records, the
/// 3D lines, the labelled unit and its owner's name, the rectangle's picked unit ids, the units and objects by
/// [`Layer`] and the selections.
///
/// The graphics thread owns it: it fills it with the World in hand and draws from it without. Each fill empties it
/// first, and so does the end of the session, since the entries keep their graphics loaded.
#[derive(Default)]
pub struct FrameLists {
    units: Vec<RenderUnit>,
    objects: Vec<RenderObject>,
    pub ghosts: Vec<RenderGhost>,
    pub lines: Vec<ListLine>,
    label: Option<(UnitSlot, Vec<u8>)>,
    pub picked: Vec<u32>,
    unit_layers: [Filed<UnitSlot>; 3],
    object_layers: [Filed<ObjectSlot>; 3],
    selected_units: Vec<UnitSlot>,
    selected_objects: Vec<ObjectSlot>,
    /// The render unit under the mouse (its bars are drawn outside the selections).
    pointed_at: Option<UnitSlot>,
}

impl FrameLists {
    /// The lists of a frame without units, objects, ghosts and lines (UnloadRenderUnits, UnloadRenderShadows,
    /// UnloadGhostRecords, the maps and the selections).
    pub fn clear(&mut self) {
        self.units.clear();
        self.objects.clear();
        self.ghosts.clear();
        self.lines.clear();
        self.label = None;
        self.pointed_at = None;
        self.unit_layers.iter_mut().for_each(Vec::clear);
        self.object_layers.iter_mut().for_each(Vec::clear);
        self.selected_objects.clear();
        self.selected_units.clear();
    }

    /// How many render units and objects the frame has so far.
    pub fn counts(&self) -> (u32, u32) {
        (self.units.len() as u32, self.objects.len() as u32)
    }

    /// A render unit of the frame.
    pub fn add_unit(&mut self, unit: RenderUnit) -> UnitSlot {
        self.units.push(unit);
        UnitSlot(self.units.len() - 1)
    }

    /// A map object of the frame.
    pub fn add_object(&mut self, object: RenderObject) -> ObjectSlot {
        self.objects.push(object);
        ObjectSlot(self.objects.len() - 1)
    }

    pub fn unit(&self, slot: UnitSlot) -> &RenderUnit {
        &self.units[slot.0]
    }

    /// A render unit whose model is drawn with `drawn` (none: its graphic's textures), filed in a layer by `own`, its
    /// graphic's texture. The mods' textures are loaded and made by threads of their own, so their ids come in another
    /// order each time: filed by those, a unit's half-transparent texels would show the building behind it once and the
    /// ground the next time.
    pub fn insert_unit_model(
        &mut self,
        layer: Layer,
        own: Option<AnimatedTextureId>,
        drawn: Option<AnimatedTextureId>,
        unit: UnitSlot,
    ) {
        self.units[unit.0].texture = drawn;
        self.insert_unit(layer, own, unit);
    }

    /// A render unit filed in a layer by a texture.
    pub fn insert_unit(&mut self, layer: Layer, texture: Option<AnimatedTextureId>, unit: UnitSlot) {
        self.unit_layers[layer as usize].push((texture, unit));
    }

    /// A map object filed in a layer by its texture.
    pub fn insert_object(&mut self, layer: Layer, texture: Option<AnimatedTextureId>, object: ObjectSlot) {
        self.object_layers[layer as usize].push((texture, object));
    }

    /// A render unit with a selection ring or bar.
    pub fn select_unit(&mut self, unit: UnitSlot) {
        self.selected_units.push(unit);
    }

    /// A map object with a selection ring.
    pub fn select_object(&mut self, object: ObjectSlot) {
        self.selected_objects.push(object);
    }

    pub fn point_at(&mut self, unit: UnitSlot) {
        self.pointed_at = Some(unit);
    }

    /// The labelled unit and its owner's name.
    pub fn set_label(&mut self, unit: UnitSlot, name: Vec<u8>) {
        self.label = Some((unit, name));
    }

    /// Ends the fill: brings the layers into the order they are drawn in.
    pub fn finish(&mut self) {
        self.unit_layers.iter_mut().for_each(by_texture);
        self.object_layers.iter_mut().for_each(by_texture);
    }

    /// A layer's units in their order.
    pub fn units_in(&self, layer: Layer) -> impl Iterator<Item = &RenderUnit> {
        self.unit_layers[layer as usize].iter().map(|&(_, slot)| self.unit(slot))
    }

    /// A layer's map objects in their order.
    pub fn objects_in(&self, layer: Layer) -> impl Iterator<Item = &RenderObject> {
        self.object_layers[layer as usize].iter().map(|&(_, slot)| &self.objects[slot.0])
    }

    pub fn selected_units(&self) -> impl Iterator<Item = &RenderUnit> {
        self.selected_units.iter().map(|&slot| self.unit(slot))
    }

    pub fn selected_objects(&self) -> impl Iterator<Item = &RenderObject> {
        self.selected_objects.iter().map(|slot| &self.objects[slot.0])
    }

    pub fn pointed_at(&self) -> Option<&RenderUnit> {
        self.pointed_at.map(|slot| self.unit(slot))
    }

    /// Every unit in the order it was filled, with the name to label it with.
    pub fn labelled(&self) -> impl Iterator<Item = (&RenderUnit, Option<&[u8]>)> {
        self.units.iter().enumerate().map(|(i, unit)| {
            let label = self.label.as_ref().filter(|(slot, _)| slot.0 == i);
            (unit, label.map(|(_, name)| &name[..]))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(player_id: i32) -> RenderUnit {
        RenderUnit { player_id, ..Default::default() }
    }

    fn order(lists: &FrameLists, layer: Layer) -> Vec<i32> {
        lists.units_in(layer).map(|u| u.player_id).collect()
    }

    #[test]
    fn a_new_frame_is_empty() {
        let mut lists = FrameLists::default();
        let (slot, object) = (lists.add_unit(unit(0)), lists.add_object(RenderObject::default()));
        lists.insert_unit(Layer::Solid, None, slot);
        lists.insert_object(Layer::Shadow, None, object);
        lists.select_unit(slot);
        lists.select_object(object);
        lists.point_at(slot);
        lists.set_label(slot, b"Name".to_vec());
        lists.clear();
        assert_eq!(lists.counts(), (0, 0));
        assert!([Layer::Solid, Layer::SeeThrough, Layer::Shadow].into_iter().all(|l| lists
            .units_in(l)
            .next()
            .is_none()
            && lists.objects_in(l).next().is_none()));
        assert!(lists.selected_units().next().is_none() && lists.selected_objects().next().is_none());
        assert!(lists.pointed_at().is_none() && lists.label.is_none());
    }

    #[test]
    fn a_layer_is_in_texture_order_with_equal_textures_in_insertion_order() {
        let mut lists = FrameLists::default();
        for (key, name) in [(30, 1), (10, 2), (30, 3), (10, 4), (20, 5), (0, 6)] {
            let slot = lists.add_unit(unit(name));
            lists.insert_unit(Layer::Shadow, AnimatedTextureId::from_raw(key), slot);
        }
        lists.finish();
        assert_eq!(order(&lists, Layer::Shadow), [6, 2, 4, 5, 1, 3]);
    }

    #[test]
    fn the_mods_textures_do_not_change_the_order_of_the_units() {
        let id = AnimatedTextureId::from_raw;
        // (whichever of the mods' two textures was there first)
        for drawn in [[None, None], [id(30), id(31)], [id(31), id(30)], [id(30), None]] {
            let mut lists = FrameLists::default();
            let [building, citizen] = [0, 1].map(|name| lists.add_unit(unit(name)));
            for ((own, slot), drawn) in [(id(20), citizen), (id(10), building)].into_iter().zip(drawn) {
                lists.insert_unit_model(Layer::Solid, own, drawn, slot);
            }
            lists.finish();
            assert_eq!(order(&lists, Layer::Solid), [0, 1], "drawn with {drawn:?}");
            assert_eq!([citizen, building].map(|slot| lists.unit(slot).texture), drawn);
        }
    }

    #[test]
    fn units_of_one_texture_keep_their_order_whatever_the_mods_draw_them_with() {
        let id = AnimatedTextureId::from_raw;
        for drawn in [[None, None], [id(30), id(31)], [id(31), id(30)], [None, id(30)], [id(30), None]] {
            let mut lists = FrameLists::default();
            let [first, second] = [0, 1].map(|name| lists.add_unit(unit(name)));
            for (slot, drawn) in [second, first].into_iter().zip(drawn) {
                lists.insert_unit_model(Layer::Solid, id(20), drawn, slot);
            }
            lists.finish();
            assert_eq!(order(&lists, Layer::Solid), [1, 0], "drawn with {drawn:?}");
        }
    }

    #[test]
    fn a_models_layer_follows_its_translucence() {
        assert_eq!(Layer::drawn(true), Layer::SeeThrough);
        assert_eq!(Layer::drawn(false), Layer::Solid);
    }
}
