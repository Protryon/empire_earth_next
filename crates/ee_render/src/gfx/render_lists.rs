//! The render lists of one filled frame: what the fill (ee_game's gamecpp render_object.rs, under the world's read
//! lock) leaves for its drawing. The pools' entries ([`ListUnit`], [`EeGfxFillObject`], [`ListGhost`], [`ListLine`])
//! belong to ro_lists.rs's `FrameLists`; [`RenderLists`] lends them to the drawing, with the maps in their order.

use ee_base::math::types::GeTransformation;

use crate::gfx::fill::{EeGfxFillObject, EeGfxFillUnit};
use crate::renderer::textures::AnimatedTextureId;
use ee_sim::geom::graphic_store::GraphicTable;
use ee_sim::geom::model_handle::ModelHandle;

/// A place in one of the frame's pools.
pub trait PoolSlot: Copy {
    fn index(self) -> usize;
}

/// A render unit's place in the units' pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSlot(pub u32);

/// A map object's place in the objects' pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectSlot(pub u32);

impl PoolSlot for UnitSlot {
    fn index(self) -> usize {
        self.0 as usize
    }
}

impl PoolSlot for ObjectSlot {
    fn index(self) -> usize {
        self.0 as usize
    }
}

/// One entry of a texture map (`std::multimap<GETexture*, entry*>`), in the map's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListEntry<S> {
    pub texture: Option<AnimatedTextureId>,
    pub slot: S,
}

/// Keep the ordered entries alive while a reader has the frame.
pub type ListEntries<S> = std::sync::Arc<Vec<ListEntry<S>>>;

/// One render unit (`EERenderUnit`, Rust-owned since LLE/UI round 13: gamecpp ro_lists.rs holds the pool): the
/// fill's head, the extra bars' fractions, the turning parts (yaw angles for the turrets' models, roll for the
/// orbitals', pitch for the wheels') and the name (its bytes, then a NUL).
#[derive(Clone, Debug)]
pub struct ListUnit {
    pub head: EeGfxFillUnit,
    pub inner_collision_sphere: f32,
    pub class_scale: f32,
    pub air: bool,
    pub health_bars: Vec<f32>,
    pub turret_angles: Vec<f32>,
    pub turret_models: Vec<Option<ModelHandle>>,
    pub orbital_angles: Vec<f32>,
    pub orbital_models: Vec<Option<ModelHandle>>,
    pub wheel_angles: Vec<f32>,
    pub wheel_models: Vec<Option<ModelHandle>>,
    pub name: Vec<u8>,
}

impl Default for ListUnit {
    /// The C++ constructor's: the identity transformation, white player and tint colours, no name.
    fn default() -> Self {
        let head = EeGfxFillUnit {
            transformation: GeTransformation::IDENTITY,
            player_color: [1.0; 3],
            tint_color: [1.0; 3],
            ..EeGfxFillUnit::default()
        };
        ListUnit {
            head,
            inner_collision_sphere: 0.0,
            class_scale: 0.0,
            air: false,
            health_bars: Vec::new(),
            turret_angles: Vec::new(),
            turret_models: Vec::new(),
            orbital_angles: Vec::new(),
            orbital_models: Vec::new(),
            wheel_angles: Vec::new(),
            wheel_models: Vec::new(),
            name: vec![0],
        }
    }
}

impl ListUnit {
    /// The name's bytes (no NUL).
    pub fn name_bytes(&self) -> &[u8] {
        &self.name[..self.name.len().saturating_sub(1)]
    }
    /// The name set to `bytes` (a NUL added).
    pub fn set_name(&mut self, bytes: &[u8]) {
        self.name.clear();
        self.name.extend_from_slice(bytes);
        self.name.push(0);
    }
}

/// A building being placed (`EERenderUnitRecord`): its render unit, the footprint grid's corner heights and cells (0:
/// the cell's edges are drawn) and its tile.
#[derive(Clone, Debug)]
pub struct ListGhost {
    pub unit: ListUnit,
    pub heights: [[f32; 12]; 12],
    pub cells: [[u8; 12]; 12],
    pub tile_x: i32,
    pub tile_y: i32,
    pub land_building: bool,
}

impl Default for ListGhost {
    fn default() -> Self {
        ListGhost {
            unit: ListUnit::default(),
            heights: [[0.0; 12]; 12],
            cells: [[0; 12]; 12],
            tile_x: 0,
            tile_y: 0,
            land_building: false,
        }
    }
}

/// A textured 3D line (`EERenderLine`): its points (x, y, z, advance), texture and width.
#[derive(Clone, Debug, Default)]
pub struct ListLine {
    pub points: Vec<[f32; 4]>,
    pub texture: crate::gfx::raster::EeGfxTexture,
    pub width: f32,
}

/// One filled frame: the render lists borrowed from the pools (gamecpp ro_lists.rs `FrameLists::view`). An
/// entry of the maps and selections is named by its slot in its pool.
#[derive(Clone, Default)]
pub struct RenderLists<'a> {
    /// the pools' used entries (`mRenderUnits` / `mRenderShadows` up to their counts)
    pub units: &'a [ListUnit],
    pub objects: &'a [EeGfxFillObject],
    /// `mUnits0..2`, `mShadows0..2`
    pub unit_maps: [ListEntries<UnitSlot>; 3],
    pub object_maps: [ListEntries<ObjectSlot>; 3],
    /// `mSelectedUnits`, `mSelectedObjects`, `mSelectedUnit`, `mSelectedObject`
    pub selected_units: &'a [UnitSlot],
    pub selected_objects: &'a [ObjectSlot],
    pub selected_unit: Option<UnitSlot>,
    pub selected_object: Option<ObjectSlot>,
    /// the labelled unit (`gU529044`) and its owner's name (`gU529030`'s text)
    pub label_unit: Option<UnitSlot>,
    pub label_name: &'a [u8],
    /// `mGhostRecords`, `gU529050`
    pub ghosts: &'a [ListGhost],
    pub lines: &'a [ListLine],
    /// the graphic objects the entries name (`source`, `source2`, `object`: rows of the session's library; None:
    /// none, each read as a record as constructed)
    pub graphics: Option<&'a GraphicTable>,
}

impl<'a> RenderLists<'a> {
    /// The render unit in `slot` (a map's or a selection's entry; none outside the used entries).
    pub fn unit(&self, slot: UnitSlot) -> Option<&'a ListUnit> {
        self.units.get(slot.index())
    }

    /// The map object in `slot`.
    pub fn object(&self, slot: ObjectSlot) -> Option<&'a EeGfxFillObject> {
        self.objects.get(slot.index())
    }
}
