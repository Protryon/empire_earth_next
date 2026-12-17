//! The render lists in Rust: the texture maps and selections (game core lane, round 11; were EERenderLists' six
//! `std::multimap<GETexture*, ...>`, `mSelectedUnits`, `mSelectedObjects`, `mSelectedUnit`, `mSelectedObject`), the
//! pools (LLE/UI round 13; were ee/EERenderLists.h's `EERenderLists::sInstance` and EERenderObject.cpp's 3D lines
//! `gU529050`, labelled unit `gU529044`, its owner's name `gU529030` and picked ids `gU4E9230`) and the lists' view
//! ee_gfx reads (was EEROUnits.cpp's `EERenderListsView`): the fill (render_object.rs) files each render unit and
//! object here; the view hands the maps in the multimaps' order (by texture key: the renderer's texture id, where the
//! original ordered by texture address; equal keys in insertion order) with the pools, ghosts and lines. Only a game with a window fills and draws them (the tour; RFIL compares the
//! fills).

use std::sync::{LazyLock, Mutex};

use ee_render::gfx::fill::EeGfxFillObject;
use ee_render::gfx::rfil::{
    EeGfxListGhost, EeGfxListLine, EeGfxListUnit, EeGfxRfilFrame, EeGfxRfilPair, EeGfxRfilPairs,
};
use ee_render::renderer::terrain_state::texture_key;
use ee_render::renderer::textures::AnimatedTextureId;

/// The maps (0..2 the units' `mUnits0..2`, 3..5 the objects' `mShadows0..2`), whether each is in its order, the
/// selections.
struct Lists {
    maps: [EeGfxRfilPairs; 6],
    sorted: [bool; 6],
    selected_units: Vec<usize>,
    selected_objects: Vec<usize>,
    selected_unit: usize,
    selected_object: usize,
}

static LISTS: std::sync::LazyLock<Mutex<Lists>> = std::sync::LazyLock::new(|| {
    Mutex::new(Lists {
        maps: Default::default(),
        sorted: [true; 6],
        selected_units: Vec::new(),
        selected_objects: Vec::new(),
        selected_unit: 0,
        selected_object: 0,
    })
});

fn lists() -> std::sync::MutexGuard<'static, Lists> {
    LISTS.lock().unwrap_or_else(|e| e.into_inner())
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

/// One of the six render maps: the render units' (`mUnits0..2`) or the map objects' (`mShadows0..2`) of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMap {
    Units(Layer),
    Objects(Layer),
}

impl RenderMap {
    /// The map's place in the view's `maps` (the units' 0..2, the objects' 3..5).
    pub const fn index(self) -> usize {
        match self {
            Self::Units(layer) => layer as usize,
            Self::Objects(layer) => 3 + layer as usize,
        }
    }
}

/// A multimap's order: by key, equal keys in insertion order (a stable sort).
fn order(map: &mut [EeGfxRfilPair]) {
    map.sort_by_key(|p| p.key);
}

/// The six maps and the two selected lists emptied (FillRenderLists' and EEReleaseScene's).
pub fn clear() {
    let mut l = lists();
    for m in l.maps.iter_mut() {
        if let Some(entries) = std::sync::Arc::get_mut(m) {
            entries.clear();
        } else {
            *m = Default::default();
        }
    }
    l.sorted = [true; 6];
    l.selected_objects.clear();
    l.selected_units.clear();
}

/// A map's insert by texture.
pub fn insert(map: RenderMap, texture: Option<AnimatedTextureId>, item: usize) {
    let mut l = lists();
    let i = map.index();
    std::sync::Arc::make_mut(&mut l.maps[i]).push(EeGfxRfilPair { key: texture_key(texture), value: item });
    l.sorted[i] = false;
}

/// A render unit with a selection ring or bar.
pub fn select_unit(unit: usize) {
    lists().selected_units.push(unit);
}

/// A map object with a selection ring.
pub fn select_object(object: usize) {
    lists().selected_objects.push(object);
}

/// The render unit under the mouse (its bars are drawn outside the selections).
pub fn set_selected_unit(unit: usize) {
    lists().selected_unit = unit;
}

/// No unit or object under the mouse.
pub fn clear_selected() {
    let mut l = lists();
    l.selected_unit = 0;
    l.selected_object = 0;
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
    pub label_unit: usize,
    pub label_name: Vec<u8>,
    pub picked: Vec<u32>,
}

static POOLS: LazyLock<Mutex<Pools>> = LazyLock::new(|| {
    Mutex::new(Pools {
        units: (0..UNIT_POOL).map(|_| EeGfxListUnit::default()).collect(),
        objects: vec![EeGfxFillObject::default(); OBJECT_POOL],
        unit_count: 0,
        object_count: 0,
        ghosts: Vec::new(),
        lines: Vec::new(),
        label_unit: 0,
        label_name: Vec::new(),
        picked: Vec::new(),
    })
});

/// Scoped access to the render pools (made at first use; `units` and `objects` buffers never reallocate).
pub fn with_pools<R>(f: impl FnOnce(&mut Pools) -> R) -> R {
    f(&mut POOLS.lock().unwrap_or_else(|e| e.into_inner()))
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

/// The render unit `i` of the pool (its address, the fill's `out`). Its fields are in Rust's order, so the head
/// need not be first: callers take `&raw mut (*out).head`, and `render_object::list_unit` goes back from a head.
pub fn unit_at(i: usize) -> *mut EeGfxListUnit {
    with_pools(|p| &raw mut p.units[i])
}

/// The render object `i` of the pool.
pub fn object_at(i: usize) -> *mut EeGfxFillObject {
    with_pools(|p| &raw mut p.objects[i])
}

/// The labelled unit and its owner's name.
pub fn set_label(unit: usize, name: &[u8]) {
    with_pools(|p| {
        p.label_unit = unit;
        p.label_name.clear();
        p.label_name.extend_from_slice(name);
    });
}

/// Snapshot of the frame's 3D terrain polylines (`points`, `texture`, `width`) for the wgpu terrain pass.
#[cfg(not(test))]
pub(crate) fn lines_snapshot() -> Vec<(Vec<[f32; 4]>, ee_render::gfx::raster::EeGfxTexture, f32)> {
    with_pools(|p| p.lines.iter().map(|l| (l.points.clone(), l.texture, l.width)).collect())
}

/// The render lists as ee_gfx reads them (rfil.rs, units_lists.rs), lent to `f` with both locks held: the pools'
/// used entries and vectors, the maps in their order, and `graphics` (the session's graphic objects, which the entries
/// name). `f` must not fill the lists.
pub fn with_view<R>(
    graphics: Option<&ee_sim::geom::graphic_store::GraphicLibrary>,
    f: impl FnOnce(EeGfxRfilFrame<'_>) -> R,
) -> R {
    let pools = POOLS.lock().unwrap_or_else(|e| e.into_inner());
    let mut guard = lists();
    let lists = &mut *guard;
    for (i, m) in lists.maps.iter_mut().enumerate() {
        if !lists.sorted[i] {
            order(std::sync::Arc::make_mut(m).as_mut_slice());
            lists.sorted[i] = true;
        }
    }
    let lists = &*lists;
    f(EeGfxRfilFrame {
        units: &pools.units[..pools.unit_count as usize],
        shadows: &pools.objects[..pools.object_count as usize],
        maps: lists.maps.clone(),
        selected_units: &lists.selected_units,
        selected_objects: &lists.selected_objects,
        selected_unit: lists.selected_unit,
        selected_object: lists.selected_object,
        label_unit: pools.label_unit,
        label_name: &pools.label_name,
        picked_ids: &pools.picked,
        ghosts: &pools.ghosts,
        lines: &pools.lines,
        graphics,
        ..EeGfxRfilFrame::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_frame_has_no_storage_or_selections() {
        let frame = EeGfxRfilFrame::default();
        assert!(frame.shadows.is_empty());
        assert!(frame.maps.iter().all(|m| m.is_empty()));
        assert!(frame.selected_unit == 0 && frame.selected_object == 0);
        assert!(frame.picked_ids.is_empty());
    }

    #[test]
    fn a_map_is_in_key_order_with_equal_keys_in_insertion_order() {
        let mut m = vec![
            EeGfxRfilPair { key: 30, value: 1 },
            EeGfxRfilPair { key: 10, value: 2 },
            EeGfxRfilPair { key: 30, value: 3 },
            EeGfxRfilPair { key: 10, value: 4 },
            EeGfxRfilPair { key: 20, value: 5 },
        ];
        order(&mut m);
        let values: Vec<usize> = m.iter().map(|p| p.value).collect();
        assert_eq!(values, vec![2, 4, 5, 1, 3]);
    }

    #[test]
    fn the_objects_maps_follow_the_units() {
        assert_eq!(RenderMap::Units(Layer::Solid).index(), 0);
        assert_eq!(RenderMap::Units(Layer::Shadow).index(), 2);
        assert_eq!(RenderMap::Objects(Layer::Solid).index(), 3);
        assert_eq!(RenderMap::Objects(Layer::SeeThrough).index(), 4);
        assert_eq!(RenderMap::Objects(Layer::Shadow).index(), 5);
        assert_eq!(Layer::drawn(true), Layer::SeeThrough);
        assert_eq!(Layer::drawn(false), Layer::Solid);
    }
}
