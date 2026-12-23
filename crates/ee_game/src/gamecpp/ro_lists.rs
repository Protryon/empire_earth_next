//! The render lists: what one fill (render_object.rs) leaves for the frame's drawing. The fill files each render unit and
//! object here. [`FrameLists::view`] hands ee_gfx the maps in the order of the original's multimaps (by texture key: the
//! renderer's texture id, where the original ordered by texture address; equal keys in insertion order) with the pools,
//! ghosts and lines. Only a game with a window fills and draws them (the tour; RFIL compares the fills).

use std::sync::Arc;

use ee_render::gfx::fill::EeGfxFillObject;
use ee_render::gfx::rfil::{
    EeGfxListGhost, EeGfxListLine, EeGfxListUnit, EeGfxRfilFrame, EeGfxRfilPair, EeGfxRfilPairs, ObjectSlot, UnitSlot,
};
use ee_render::renderer::textures::AnimatedTextureId;

/// One render map: its entries and whether they are in their order.
struct Map<S> {
    pairs: EeGfxRfilPairs<S>,
    sorted: bool,
}

impl<S> Default for Map<S> {
    fn default() -> Self {
        Self { pairs: Default::default(), sorted: true }
    }
}

impl<S: Copy> Map<S> {
    fn clear(&mut self) {
        if let Some(entries) = Arc::get_mut(&mut self.pairs) {
            entries.clear();
        } else {
            self.pairs = Default::default();
        }
        self.sorted = true;
    }

    fn insert(&mut self, texture: Option<AnimatedTextureId>, slot: S) {
        Arc::make_mut(&mut self.pairs).push(EeGfxRfilPair { texture, slot });
        self.sorted = false;
    }

    /// The entries by texture id, equal textures in insertion order (a multimap's order).
    fn ordered(&mut self) -> EeGfxRfilPairs<S> {
        if !self.sorted {
            Arc::make_mut(&mut self.pairs).sort_by_key(|p| p.texture.map_or(0, |t| t.to_raw()));
            self.sorted = true;
        }
        self.pairs.clone()
    }
}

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

/// The render units' and objects' pool sizes.
const UNIT_POOL: usize = 0x200;
const OBJECT_POOL: usize = 0x600;

/// What one fill leaves for the frame's drawing: the pools of render units and objects with their counts, the ghost
/// records, the 3D lines, the labelled unit and its owner's name, the rectangle's picked unit ids, the maps by [`Layer`]
/// (the units' `mUnits0..2`, the objects' `mShadows0..2`) and the selections.
///
/// The session's cell owns it (`WorldCell::frame_lists`). The graphics thread fills it with the World in hand and draws
/// from it without. The end of a scene empties it. Whoever changes it locks it once and passes it on, and asks for no
/// World while it has it.
pub struct FrameLists {
    pub units: Vec<EeGfxListUnit>,
    pub objects: Vec<EeGfxFillObject>,
    pub unit_count: u32,
    pub object_count: u32,
    pub ghosts: Vec<EeGfxListGhost>,
    pub lines: Vec<EeGfxListLine>,
    pub label_unit: Option<UnitSlot>,
    label_name: Vec<u8>,
    pub picked: Vec<u32>,
    unit_maps: [Map<UnitSlot>; 3],
    object_maps: [Map<ObjectSlot>; 3],
    selected_units: Vec<UnitSlot>,
    selected_objects: Vec<ObjectSlot>,
    /// The render unit under the mouse (its bars are drawn outside the selections).
    pub selected_unit: Option<UnitSlot>,
}

impl Default for FrameLists {
    fn default() -> Self {
        Self {
            units: (0..UNIT_POOL).map(|_| EeGfxListUnit::default()).collect(),
            objects: vec![EeGfxFillObject::default(); OBJECT_POOL],
            unit_count: 0,
            object_count: 0,
            ghosts: Vec::new(),
            lines: Vec::new(),
            label_unit: None,
            label_name: Vec::new(),
            picked: Vec::new(),
            unit_maps: Default::default(),
            object_maps: Default::default(),
            selected_units: Vec::new(),
            selected_objects: Vec::new(),
            selected_unit: None,
        }
    }
}

impl FrameLists {
    /// The six maps and the two selected lists emptied (FillRenderLists' and EEReleaseScene's).
    pub fn clear_maps(&mut self) {
        self.unit_maps.iter_mut().for_each(Map::clear);
        self.object_maps.iter_mut().for_each(Map::clear);
        self.selected_objects.clear();
        self.selected_units.clear();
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
        self.units[unit.0 as usize].head.texture = drawn;
        self.insert_unit(layer, own, unit);
    }

    /// A render unit filed in a layer by a texture.
    pub fn insert_unit(&mut self, layer: Layer, texture: Option<AnimatedTextureId>, unit: UnitSlot) {
        self.unit_maps[layer as usize].insert(texture, unit);
    }

    /// A map object filed in a layer by its texture.
    pub fn insert_object(&mut self, layer: Layer, texture: Option<AnimatedTextureId>, object: ObjectSlot) {
        self.object_maps[layer as usize].insert(texture, object);
    }

    /// A render unit with a selection ring or bar.
    pub fn select_unit(&mut self, unit: UnitSlot) {
        self.selected_units.push(unit);
    }

    /// A map object with a selection ring.
    pub fn select_object(&mut self, object: ObjectSlot) {
        self.selected_objects.push(object);
    }

    /// The labelled unit and its owner's name.
    pub fn set_label(&mut self, unit: UnitSlot, name: Vec<u8>) {
        self.label_unit = Some(unit);
        self.label_name = name;
    }

    /// The render lists as ee_gfx reads them (rfil.rs, units_lists.rs): the pools' used entries and vectors, the maps in
    /// their order, and `graphics` (the session's graphic objects, which the entries name).
    pub fn view<'a>(
        &'a mut self,
        graphics: Option<&'a ee_sim::geom::graphic_store::GraphicTable>,
    ) -> EeGfxRfilFrame<'a> {
        EeGfxRfilFrame {
            unit_maps: self.unit_maps.each_mut().map(Map::ordered),
            object_maps: self.object_maps.each_mut().map(Map::ordered),
            units: &self.units[..self.unit_count as usize],
            shadows: &self.objects[..self.object_count as usize],
            selected_units: &self.selected_units,
            selected_objects: &self.selected_objects,
            selected_unit: self.selected_unit,
            label_unit: self.label_unit,
            label_name: &self.label_name,
            picked_ids: &self.picked,
            ghosts: &self.ghosts,
            lines: &self.lines,
            graphics,
            ..EeGfxRfilFrame::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_frame_has_no_storage_or_selections() {
        let frame = EeGfxRfilFrame::default();
        assert!(frame.shadows.is_empty());
        assert!(frame.unit_maps.iter().all(|m| m.is_empty()) && frame.object_maps.iter().all(|m| m.is_empty()));
        assert!(frame.selected_unit.is_none() && frame.selected_object.is_none());
        assert!(frame.picked_ids.is_empty());
    }

    #[test]
    fn a_map_is_in_texture_order_with_equal_textures_in_insertion_order() {
        let mut map = Map::default();
        for (key, slot) in [(30, 1), (10, 2), (30, 3), (10, 4), (20, 5)] {
            map.insert(AnimatedTextureId::from_raw(key), UnitSlot(slot));
        }
        map.insert(None, UnitSlot(6));
        let reader = map.ordered();
        let slots: Vec<u32> = reader.iter().map(|p| p.slot.0).collect();
        assert_eq!(slots, [6, 2, 4, 5, 1, 3]);
        // a reader keeps its frame while the next one is filled
        map.clear();
        assert_eq!((reader.len(), map.ordered().len()), (6, 0));
    }

    #[test]
    fn the_mods_textures_do_not_change_the_order_of_the_units() {
        let id = AnimatedTextureId::from_raw;
        let (building, citizen) = ((id(10), UnitSlot(0)), (id(20), UnitSlot(1)));
        // (whichever of the mods' two textures was there first)
        for drawn in [[None, None], [id(30), id(31)], [id(31), id(30)], [id(30), None]] {
            let mut lists = FrameLists::default();
            for ((own, slot), drawn) in [citizen, building].into_iter().zip(drawn) {
                lists.insert_unit_model(Layer::Solid, own, drawn, slot);
            }
            lists.unit_count = 2;
            let frame = lists.view(None);
            let order: Vec<_> = frame.unit_maps[Layer::Solid as usize].iter().map(|p| p.slot.0).collect();
            assert_eq!(order, [0, 1], "drawn with {drawn:?}");
            assert_eq!([1, 0].map(|i: usize| frame.units[i].head.texture), drawn);
        }
    }

    #[test]
    fn units_of_one_texture_keep_their_order_whatever_the_mods_draw_them_with() {
        let id = AnimatedTextureId::from_raw;
        for drawn in [[None, None], [id(30), id(31)], [id(31), id(30)], [None, id(30)], [id(30), None]] {
            let mut lists = FrameLists::default();
            for (slot, drawn) in [1, 0].into_iter().zip(drawn) {
                lists.insert_unit_model(Layer::Solid, id(20), drawn, UnitSlot(slot));
            }
            lists.unit_count = 2;
            let frame = lists.view(None);
            let order: Vec<_> = frame.unit_maps[Layer::Solid as usize].iter().map(|p| p.slot.0).collect();
            assert_eq!(order, [1, 0], "drawn with {drawn:?}");
        }
    }

    #[test]
    fn a_models_layer_follows_its_translucence() {
        assert_eq!(Layer::drawn(true), Layer::SeeThrough);
        assert_eq!(Layer::drawn(false), Layer::Solid);
    }
}
