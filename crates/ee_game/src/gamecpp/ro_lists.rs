//! The render lists in Rust: the texture maps and selections (game core lane, round 11; were EERenderLists' six
//! `std::multimap<GETexture*, ...>`, `mSelectedUnits`, `mSelectedObjects`, `mSelectedUnit`, `mSelectedObject`), the
//! pools (LLE/UI round 13; were ee/EERenderLists.h's `EERenderLists::sInstance` and EERenderObject.cpp's 3D lines
//! `gU529050`, labelled unit `gU529044`, its owner's name `gU529030` and picked ids `gU4E9230`) and the lists' view
//! ee_gfx reads (was EEROUnits.cpp's `EERenderListsView`): the fill (render_object.rs) files each render unit and
//! object here; the view hands the maps in the multimaps' order (by texture key: the renderer's texture id, where the
//! original ordered by texture address; equal keys in insertion order) with the pools, ghosts and lines. Only a game with a window fills and draws them (the tour; RFIL compares the
//! fills).

use std::sync::{Arc, LazyLock};

use ee_render::gfx::fill::EeGfxFillObject;
use ee_render::gfx::rfil::{
    EeGfxListGhost, EeGfxListLine, EeGfxListUnit, EeGfxRfilFrame, EeGfxRfilPair, EeGfxRfilPairs, ObjectSlot, UnitSlot,
};
use ee_render::renderer::textures::AnimatedTextureId;

use super::record::Record;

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

/// The maps by [`Layer`] (the units' `mUnits0..2`, the objects' `mShadows0..2`) and the selections.
#[derive(Default)]
struct Lists {
    units: [Map<UnitSlot>; 3],
    objects: [Map<ObjectSlot>; 3],
    selected_units: Vec<UnitSlot>,
    selected_objects: Vec<ObjectSlot>,
    selected_unit: Option<UnitSlot>,
}

/// What one fill leaves for the frame's drawing.
struct Frame {
    lists: Lists,
    pools: Pools,
}

/// The graphics thread fills it with the World in hand and draws from it without. A session's end empties it.
static FRAME: LazyLock<Record<Frame>> =
    LazyLock::new(|| Record::new("the frame's render lists", Frame { lists: Lists::default(), pools: Pools::new() }));

fn with_lists<R>(f: impl FnOnce(&mut Lists) -> R) -> R {
    FRAME.edit(|frame| f(&mut frame.lists))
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

/// The six maps and the two selected lists emptied (FillRenderLists' and EEReleaseScene's).
pub fn clear() {
    with_lists(|l| {
        l.units.iter_mut().for_each(Map::clear);
        l.objects.iter_mut().for_each(Map::clear);
        l.selected_objects.clear();
        l.selected_units.clear();
    });
}

/// A render unit filed in a layer by its texture.
pub fn insert_unit(layer: Layer, texture: Option<AnimatedTextureId>, unit: UnitSlot) {
    with_lists(|l| l.units[layer as usize].insert(texture, unit));
}

/// A map object filed in a layer by its texture.
pub fn insert_object(layer: Layer, texture: Option<AnimatedTextureId>, object: ObjectSlot) {
    with_lists(|l| l.objects[layer as usize].insert(texture, object));
}

/// A render unit with a selection ring or bar.
pub fn select_unit(unit: UnitSlot) {
    with_lists(|l| l.selected_units.push(unit));
}

/// A map object with a selection ring.
pub fn select_object(object: ObjectSlot) {
    with_lists(|l| l.selected_objects.push(object));
}

/// The render unit under the mouse (its bars are drawn outside the selections).
pub fn set_selected_unit(unit: UnitSlot) {
    with_lists(|l| l.selected_unit = Some(unit));
}

/// No unit under the mouse.
pub fn clear_selected() {
    with_lists(|l| l.selected_unit = None);
}

// ---- the pools

/// The render units' and objects' pool sizes.
const UNIT_POOL: usize = 0x200;
const OBJECT_POOL: usize = 0x600;

/// The frame's pools and lists: the render units and objects with their counts, the ghost records, the 3D lines,
/// the labelled unit and its owner's name, the rectangle's picked unit ids.
pub struct Pools {
    pub units: Vec<EeGfxListUnit>,
    pub objects: Vec<EeGfxFillObject>,
    pub unit_count: u32,
    pub object_count: u32,
    pub ghosts: Vec<EeGfxListGhost>,
    pub lines: Vec<EeGfxListLine>,
    pub label_unit: Option<UnitSlot>,
    pub label_name: Vec<u8>,
    pub picked: Vec<u32>,
}

impl Pools {
    fn new() -> Self {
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
        }
    }
}

/// Scoped access to the render pools (made at first use). `f` calls no other function of this module: the lists share
/// the pools' lock, and a second access from inside it panics.
pub fn with_pools<R>(f: impl FnOnce(&mut Pools) -> R) -> R {
    FRAME.edit(|frame| f(&mut frame.pools))
}

pub fn unit_count() -> u32 {
    with_pools(|p| p.unit_count)
}

pub fn set_unit_count(n: u32) {
    with_pools(|p| p.unit_count = n);
}

pub fn object_count() -> u32 {
    with_pools(|p| p.object_count)
}

pub fn set_object_count(n: u32) {
    with_pools(|p| p.object_count = n);
}

/// The labelled unit and its owner's name.
pub fn set_label(unit: UnitSlot, name: &[u8]) {
    with_pools(|p| {
        p.label_unit = Some(unit);
        p.label_name.clear();
        p.label_name.extend_from_slice(name);
    });
}

/// Snapshot of the frame's 3D terrain polylines (`points`, `texture`, `width`) for the wgpu terrain pass.
#[cfg(not(test))]
pub(crate) fn lines_snapshot() -> Vec<(Vec<[f32; 4]>, ee_render::gfx::raster::EeGfxTexture, f32)> {
    with_pools(|p| p.lines.iter().map(|l| (l.points.clone(), l.texture, l.width)).collect())
}

/// The render lists as ee_gfx reads them (rfil.rs, units_lists.rs), lent to `f` with the lock held: the pools'
/// used entries and vectors, the maps in their order, and `graphics` (the session's graphic objects, which the entries
/// name). `f` must not fill the lists.
pub fn with_view<R>(
    graphics: Option<&ee_sim::geom::graphic_store::GraphicTable>,
    f: impl FnOnce(EeGfxRfilFrame<'_>) -> R,
) -> R {
    FRAME.edit(|Frame { lists, pools }| {
        let unit_maps = lists.units.each_mut().map(Map::ordered);
        let object_maps = lists.objects.each_mut().map(Map::ordered);
        let lists = &*lists;
        f(EeGfxRfilFrame {
            units: &pools.units[..pools.unit_count as usize],
            shadows: &pools.objects[..pools.object_count as usize],
            unit_maps,
            object_maps,
            selected_units: &lists.selected_units,
            selected_objects: &lists.selected_objects,
            selected_unit: lists.selected_unit,
            label_unit: pools.label_unit,
            label_name: &pools.label_name,
            picked_ids: &pools.picked,
            ghosts: &pools.ghosts,
            lines: &pools.lines,
            graphics,
            ..EeGfxRfilFrame::default()
        })
    })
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
    fn a_models_layer_follows_its_translucence() {
        assert_eq!(Layer::drawn(true), Layer::SeeThrough);
        assert_eq!(Layer::drawn(false), Layer::Solid);
    }
}
