//! The effects as Rust objects (`EEEffect`, ee/EEEffect.h; the graphics + LLE cluster's second round). An effect is
//! an [`EeGfxEffectHead`] (what the C++ answers of `EEEffectHost.cpp` read in place: its record and the C++ objects it
//! holds) followed by its 2D parts and its map regions. This module owns its reference count and lifetime (the
//! original base constructor's part, the destructor, `ReleaseResources`), its `Load`, `Save` and `RepairPointers`, its
//! region on the map, its unit swaps, the base queues, the parts and one operation by its kind's class
//! (`effect_rising.rs` for the 3D kinds, `effect_2d.rs` for the 2D ones) over the C++ answers' tables, which the C++
//! registers once with the world it calls ([`EeGfxEffectWorld`]). The map's effect regions and the render queues
//! (the original's `RTSRegionTable<EEEffect*>` and `gEffectQueues`) are here too.
//!
//! Every C++ object an effect holds (its unit, graphic effect, models, graphic objects, sounds) is an opaque handle;
//! its references, loads and releases are the world's calls, in the original's order. The effects live in the
//! arena (`effect_arena.rs`) under their [`EffectId`]s, borrowed one call at a time; during one of its operations an
//! effect lends its head, parts and farm to the answers through the call's [`EeGfxEffectAsk`] and its record to the
//! kind's class (an effect's step creates other effects and queues destructions, never touches itself by its id).

// the C longs' widths differ by platform (a cast to the same type on Windows)
#![allow(clippy::unnecessary_cast)]

use crate::gfx::effect_arena::{self as arena, LiveEffects};
use crate::gfx::effect_reads::{graphic_handle, EffectScope, GraphicEffectId};
use crate::gfx::effect_state::SaveVersion;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um;
use ee_sim::ids::{UnitHandle, UnitId};
use ee_sim::world::graphic_effects::EffectMediaSetup;
use ee_sim::world::unit_class_fields::GraphicObjectHandle;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_2d::{self, EeGfxEffect2DHost};
use crate::gfx::effect_common::{EeGfxEffectFile, File};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_parts::{EeGfx2DPart, EeGfx2DPlace};
use crate::gfx::effect_reads::{self, EeGfxEffectRefs, EffectUnit, Gobj};
use crate::gfx::effect_rising::{self, EeGfxEffect3DHost, EeGfxEffect3DOp, EeGfxGraphicFacts};
use crate::gfx::effect_sprite::{self, EeGfx2DPoint};
use crate::gfx::effect_state::{self, EeGfxEffectLoaded, EeGfxEffectPart, EeGfxEffectRecord, EffectParts};
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::{EeGfxModel, EeGfxRaster, EeGfxTexture, System};
use crate::renderer::textures::AnimatedTextureId;

/// The kinds this module tells apart (ee/EEEffectKindIDs.h).
pub(crate) mod kind {
    use crate::gfx::effect_kinds::EffectKind;

    pub const ICON: EffectKind = EffectKind(2);
    pub const MARCHING_ICONS_SQUARE: EffectKind = EffectKind(0xf);
    pub const MARCHING_ICONS_CIRCULAR: EffectKind = EffectKind(0x10);
    pub const LIGHT_GLOW: EffectKind = EffectKind(0xd);
    pub const SHOCKWAVE: EffectKind = EffectKind(0x12);
    pub const EARTHQUAKE: EffectKind = EffectKind(0x1a);
    pub const WATER_RIPPLE: EffectKind = EffectKind(0x22);
    pub const FARM: EffectKind = EffectKind(0x29);
    pub const RAIN: EffectKind = EffectKind(0x2a);
    pub const MARCHING_LINE: EffectKind = EffectKind(0x2d);
    pub const PARTICLE_2D: EffectKind = EffectKind(0x2e);
    pub const PULSE_WAVE: EffectKind = EffectKind(0x2f);
    pub const VORTEX: EffectKind = EffectKind(0x31);
    pub const DECAL: EffectKind = EffectKind(0x32);
    pub const ENERGY_WALL: EffectKind = EffectKind(0x34);
    pub const PARTICLE_3D: EffectKind = EffectKind(0x39);
    pub const GOAL: EffectKind = EffectKind(0x3c);
    pub const SNOW: EffectKind = EffectKind(0x3d);
    pub const DAMAGED: EffectKind = EffectKind(0x3e);
    pub const TRACER_BEAM: EffectKind = EffectKind(0x40);
    pub const CONFIRMATION: EffectKind = EffectKind(0x41);
    pub const EXPLOSION: EffectKind = EffectKind(4);
}

/// `Step`'s and `RepairPointers`' "remove me".
const REMOVE: i32 = 7;
/// The tag of a 2D part at the effect's own position.
const OWN_POSITION: u32 = 10000;
/// The saved id of no unit (`USavedPointer`'s -1).
const NO_UNIT_SAVED: u32 = u32::MAX;

/// A unit an effect holds: none, its saved id from `Load` to `RepairPointers`, or a live unit. A live unit keeps its
/// handle, which ee_sim's effect-unit calls take, beside the arena generation retained for it (none for the marching
/// line's ends, which hold no generation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectUnitSlot {
    #[default]
    Empty,
    Saved(u32),
    Held {
        handle: UnitHandle,
        id: Option<UnitId>,
    },
}

impl EffectUnitSlot {
    /// A live unit by its handle and retained generation.
    pub fn held(handle: Option<UnitHandle>, id: Option<UnitId>) -> Self {
        handle.map_or(Self::Empty, |handle| Self::Held { handle, id })
    }
    /// The live unit's handle (none without one, or while saved).
    pub fn handle(self) -> Option<UnitHandle> {
        match self {
            Self::Held { handle, .. } => Some(handle),
            _ => None,
        }
    }
    /// The live unit's retained generation.
    pub fn id(self) -> Option<UnitId> {
        match self {
            Self::Held { id, .. } => id,
            _ => None,
        }
    }
    /// The member as `RepairPointers` reads it back as a saved id (the C++'s pointer member's low word).
    fn saved_value(self) -> u32 {
        match self {
            Self::Empty => 0,
            Self::Saved(id) => id,
            Self::Held { handle, .. } => handle.raw() as u32,
        }
    }
    /// The C++'s member is non-null.
    pub fn is_set(self) -> bool {
        match self {
            Self::Empty => false,
            Self::Saved(id) => id != 0,
            Self::Held { .. } => true,
        }
    }
}

/// A playing sound an effect holds a reference to, by the sound manager's number for its node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundNode(pub std::num::NonZeroUsize);

/// What the effects and their host read of an effect (`EEEffect`'s members).
#[derive(Clone, Copy, Debug, Default)]
pub struct EeGfxEffectHead {
    /// `mUnit` (an `EEUnit*`, referenced; its saved id from `Load` to `RepairPointers`)
    pub unit: EffectUnitSlot,
    /// `mGraphicEffect` (an `EEGraphicEffect*`, referenced and loaded)
    pub graphic_effect: Option<GraphicEffectId>,
    /// the 2D kinds' shared plane model (built in Rust, referenced)
    pub model: EeGfxModel,
    /// the kept graphic object (an `EEGraphicObject*`, its media loaded) and the additive pass's unit model
    pub graphic_object: GraphicObjectHandle,
    pub unit_model: GraphicObjectHandle,
    /// the animation sound (the rain's loop) and the rain's thunder, both referenced
    pub sound: Option<SoundNode>,
    pub rumble: Option<SoundNode>,
    /// the tracer beam's target unit (referenced; its saved id from `Load` to `RepairPointers`, `NO_UNIT_SAVED`
    /// for none)
    pub target: EffectUnitSlot,
    /// the volcano's model (built in Rust, referenced by its build)
    pub volcano_model: EeGfxModel,
    /// the marching line's end units (saved as their ids; none in practice)
    pub from_unit: EffectUnitSlot,
    pub to_unit: EffectUnitSlot,
    /// the reference count (`UReferenceCounter`'s: 1 when made)
    pub references: u32,
    /// a 2D kind (`effect_kinds.rs`)
    pub is_2d: bool,
}

/// The effect's head as [`EeGfxEffectAsk::head`] found it: a copy that cannot be written, so that nothing meant for the
/// effect is lost in it ([`EeGfxEffectAsk::edit_head`] writes).
#[derive(Clone, Copy, Debug)]
pub struct HeadNow(EeGfxEffectHead);

impl std::ops::Deref for HeadNow {
    type Target = EeGfxEffectHead;
    fn deref(&self) -> &EeGfxEffectHead {
        &self.0
    }
}

/// One sprite of a 2D effect (`EEEffect2D::mParts`' element).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Part {
    pub position: Ge3DPoint,
    /// its graphic object (`LoadMedia` when made, `UnloadMedia` by the effect)
    pub object: GraphicObjectHandle,
    /// the tag point's index ([`OWN_POSITION`] for the effect's own position)
    pub tag: u32,
    pub frame: u32,
    pub draw_frame: u32,
    pub time: f32,
    pub done: bool,
}

/// Holds the catalog and library used when the effect was attached, including
/// during teardown after the active world has changed.
struct EffectMedia {
    table: std::sync::Arc<ee_sim::world::graphic_effects::GraphicEffects>,
    graphics: std::sync::Arc<ee_sim::geom::graphic_store::GraphicLibrary>,
    effect: GraphicEffectId,
    /// loads or releases a row's media ([`EeGfxEffectWorld::effect_graphic`])
    effect_graphic: EffectGraphic,
}

/// Loads a graphic object's media: 0, or an error's number.
pub type MediaLoad = fn(GraphicObjectHandle) -> i32;

/// Loads (`true`) or releases the media of a graphic effect's object.
pub type EffectGraphic =
    fn(&ee_sim::geom::graphic_store::GraphicLibrary, std::sync::Arc<ee_sim::geom::graphic_store::GraphicRow>, bool);

impl EffectMedia {
    fn attach(token: EffectScope<'_>, effect: GraphicEffectId) -> Self {
        Self {
            table: token.session.graphic_effects.clone(),
            graphics: token.session.graphics.clone(),
            effect,
            effect_graphic: token.effects().world().effect_graphic,
        }
    }
}

impl Drop for EffectMedia {
    fn drop(&mut self) {
        for row in self.table.media_rows(self.graphics.active(), self.effect.handle(), false) {
            (self.effect_graphic)(&self.graphics, row, false);
        }
    }
}

/// An effect: its head, its plain state (`effect_state.rs`), its 2D parts and the marching line's regions.
pub(crate) struct Effect {
    /// Keep the originating cache alive through deferred destruction.
    graphics: std::sync::Arc<crate::gfx::raster::Graphics>,
    pub head: EeGfxEffectHead,
    pub record: EeGfxEffectRecord,
    pub parts: Vec<Part>,
    media: Option<EffectMedia>,
    farm: Option<Box<ee_sim::geom::farm::FarmGeometry>>,
    units: &'static SharedOwner,
    // Draws retain media but never extend the life of attached simulation units.
    queued_draws: usize,
    pub regions: Vec<(i64, i64)>,
}

pub use crate::gfx::effect_arena::{EffectId, EffectLink, EffectRef};

pub use ee_sim::world::effect_store::EffectTick as EeGfxEffectTick;

/// A constructor's argument (the multi-effect's linked effects are made the same way).
#[derive(Clone, Copy, Debug, Default)]
pub enum EffectArg {
    #[default]
    None,
    Unit(Option<UnitHandle>),
    Point(Ge3DPoint),
    Line(Ge3DLine),
}

/// One operation's context for the C++ answers (`EEEffectHost.cpp`'s `Ask`: the effect, the operation, the
/// constructor's argument), lending them the effect's head, 2D parts and farm while its record is the operation's.
pub struct EeGfxEffectAsk<'e> {
    pub owner: &'static dyn ee_sim::world::game_hooks::GameWorld,
    pub effect: EffectRef<'e>,
    pub op: EeGfxEffect3DOp,
    pub arg: EffectArg,
    pub(crate) tick: Option<EeGfxEffectTick>,
    /// Sampled during aim, placed only after the parent releases its arena borrow.
    pub(crate) impact_at: std::cell::Cell<Option<Ge3DPoint>>,
    pub(crate) pending_queues: RefCell<Vec<(u32, Option<AnimatedTextureId>)>>,
    pub(crate) head: RefCell<EeGfxEffectHead>,
    pub(crate) parts: RefCell<Vec<Part>>,
    pub(crate) farm: RefCell<Option<Box<ee_sim::geom::farm::FarmGeometry>>>,
}

impl EeGfxEffectAsk<'_> {
    /// Only initialization and restoration may select fallback media. A
    /// queue, draw, step or save must reuse the media already on the effect.
    fn media_setup<'a>(&self, token: EffectScope<'a>) -> Option<EffectMediaSetup<'a>> {
        use EeGfxEffect3DOp::{Load, Rebuild, Repair, SetUp};
        if !matches!(self.op, SetUp | Load | Repair | Rebuild) {
            return None;
        }
        let graphic = self.head().graphic_effect;
        token.world.effect_media_setup(token.session, graphic_handle(graphic))
    }

    /// The effect's head as it is now. A copy: an answer reads the head several times, also while it holds what an
    /// earlier read gave it.
    pub fn head(&self) -> HeadNow {
        HeadNow(*self.head.borrow())
    }

    /// Changes the effect's head. `edit` must not ask for the head itself.
    pub fn edit_head(&self, edit: impl FnOnce(&mut EeGfxEffectHead)) {
        edit(&mut self.head.borrow_mut());
    }

    /// The graphic object of the 2D part `index` (the impact's sound reads the first one's).
    pub fn part_object(&self, index: u32) -> GraphicObjectHandle {
        self.parts.borrow()[index as usize].object
    }
}

/// An effect retains its original unit arena across swaps, save repair
/// and final release, even if a later game changes the registered world.
#[cfg(not(test))]
pub type EffectOwner = dyn ee_sim::world::game_hooks::GameWorld;
/// The same, kept in an effect: other threads read those.
#[cfg(not(test))]
pub type SharedOwner = dyn ee_sim::world::game_hooks::GameWorld + Sync;

#[cfg(test)]
pub type EffectOwner = dyn tests::MockEffectOwner;
#[cfg(test)]
pub type SharedOwner = dyn tests::MockEffectOwner + Sync;

fn release_endpoint(owner: &EffectOwner, unit: UnitHandle, sim_world: &mut ee_sim::World) {
    // The legacy marching-line endpoints are stored without generation IDs.
    #[cfg(not(test))]
    ee_sim::units::cu_fwd_view::release_unit_ref_in(owner, Some(unit), sim_world);
    #[cfg(test)]
    owner.release_effect_unit(Some(unit), None, sim_world);
}

/// Which retained unit supplies the remembered silhouette on a hidden tile.
#[derive(Clone, Copy, Debug)]
pub enum Silhouette {
    Unit(UnitHandle),
    ComplexUnit(UnitHandle),
}

/// The game services registered for new effects.
pub struct EeGfxEffectWorld {
    pub effect_graphic: EffectGraphic,
    /// an `EEGraphicObject`'s `LoadMedia` (its result) / `UnloadMedia`
    pub media_load: MediaLoad,
    pub media_unload: fn(object: GraphicObjectHandle),
    /// a sound node stopped (`gSoundManager->Stop(node, false)`) and dereferenced
    pub sound_release: fn(node: SoundNode),
    /// `EESoundObject::Get(id)`'s `UnloadMedia` / `LoadMedia` (none: nothing)
    pub sound_object_unload: fn(id: u32),
    pub sound_object_load: fn(id: u32),
    /// `gLoadingSavedGame`
    pub loading_saved_game: fn(&ee_sim::World) -> bool,
    /// the map's effect regions (`gWorld.mMap->mEffectRegions`, [`EffectRegions::create`]'s; none without a map)
    pub regions: fn(&ee_sim::World) -> Option<EffectRegionsId>,
    /// None means off-map. Even a free camera cannot display that tile.
    pub tile_seen: fn([i64; 2], &ee_sim::World) -> Option<bool>,
    pub doppelganger: fn([i64; 2], Silhouette, &ee_sim::World) -> bool,
    /// the frustum test of a sphere (`ee_gfx_effect_in_view` over `gViewport`, `gOrthographicView`)
    pub in_view: fn(point: &Ge3DPoint, radius: f32) -> bool,
    /// Fresh sample for creation or a new queue pass. Updates already have an admitted tick.
    pub tick: fn(EffectScope<'_>, &ee_sim::World) -> EeGfxEffectTick,
    /// `gScreenIndex` (false) or the preferences' screen (true)
    pub screen: fn(preferences: bool) -> u32,
    /// the raster table (`gEERustRaster`)
    pub raster: &'static EeGfxRaster,
    pub unit_graphic: effect_reads::UnitGraphic,
    /// the weather storms' map
    pub storm: crate::gfx::effect_common::EeGfxStormHost,
    /// the 3D and the 2D kinds' C++ answers (their context: the call's [`EeGfxEffectAsk`])
    pub answers3d: EeGfxEffectAnswers3D,
    pub answers2d: EeGfxEffectAnswers2D,
}

/// The 3D kinds' answers the C++ gives (`EeGfxEffect3DHost`'s entries of the same names).
pub struct EeGfxEffectAnswers3D {
    pub animation_sound:
        fn(ask: &crate::gfx::effect_obj::EeGfxEffectAsk, frame: u32, changed: bool, sim_world: &ee_sim::World),
    pub wall_gate_posts:
        fn(ask: &crate::gfx::effect_obj::EeGfxEffectAsk, sim_world: &ee_sim::World) -> Option<(Ge3DPoint, Ge3DPoint)>,
    pub wall_piece:
        fn(ask: &crate::gfx::effect_obj::EeGfxEffectAsk, x: i32, y: i32, sim_world: &ee_sim::World) -> Option<f32>,
    pub volcano_build: crate::gfx::effect_rising::VolcanoBuild,
    /// the terrain the farm's meshes follow (`gWorld.mMap->mTerrainMesh`)
    pub farm_drop_site:
        fn(ask: &crate::gfx::effect_obj::EeGfxEffectAsk, sim_world: &ee_sim::World) -> Option<(i32, i32)>,
    pub farm_set_variant: fn(ask: &crate::gfx::effect_obj::EeGfxEffectAsk, variant: i32, sim_world: &mut ee_sim::World),
    pub farm_doppelganger_any: fn(ask: &crate::gfx::effect_obj::EeGfxEffectAsk, sim_world: &ee_sim::World) -> bool,
    pub farm_doppelganger: fn(ask: &crate::gfx::effect_obj::EeGfxEffectAsk, sim_world: &ee_sim::World) -> i32,
    pub farm_opacity: fn(
        token: crate::gfx::effect_reads::EffectScope<'_>,
        ask: &crate::gfx::effect_obj::EeGfxEffectAsk,
        opacity: f32,
        sim_world: &ee_sim::World,
    ) -> f32,
    pub ground_point: fn(world: &ee_sim::World, point: &Ge3DPoint) -> Ge3DPoint,
    pub rain_sounds: fn(
        ask: &crate::gfx::effect_obj::EeGfxEffectAsk,
        r: &EeGfxEffectRecord,
        start: bool,
        rumble: i32,
        sim_world: &ee_sim::World,
    ),
    pub emitter_sound: fn(
        token: crate::gfx::effect_reads::EffectScope<'_>,
        ask: &crate::gfx::effect_obj::EeGfxEffectAsk,
        location: &Ge3DPoint,
        first: bool,
        sim_world: &ee_sim::World,
    ),
}

pub struct EffectVisibility {
    pub blood: bool,
    pub battlefield: bool,
}

/// The 2D kinds' answers the C++ gives (`EeGfxEffect2DHost`'s entries of the same names).
pub struct EeGfxEffectAnswers2D {
    pub confirm_goal: fn(
        ask: &crate::gfx::effect_obj::EeGfxEffectAsk,
        goal_index: u32,
        tile: [i32; 2],
        sim_world: &ee_sim::World,
    ) -> crate::gfx::effect_confirm::EeGfxConfirmGoal,
    pub animation_sound: fn(
        ask: &crate::gfx::effect_obj::EeGfxEffectAsk,
        location: Ge3DPoint,
        frame: u32,
        changed: bool,
        part0: bool,
        sim_world: &ee_sim::World,
    ),
    pub effect_visibility: fn() -> EffectVisibility,
    pub tile_blocked: fn(world: &ee_sim::World, x: i32, y: i32) -> bool,

    pub ground_point: fn(world: &ee_sim::World, at: Ge3DPoint) -> EeGfx2DPoint,
    pub glow_area: fn(
        ask: &crate::gfx::effect_obj::EeGfxEffectAsk,
        sim_world: &ee_sim::World,
    ) -> crate::gfx::effect_glow::EeGfxGlowArea,
}

// ---- the object

pub(super) fn effect_units(e: EffectRef<'_>) -> &'static EffectOwner {
    e.with(|fx| units_of(fx))
}

pub(super) fn units_of(fx: &Effect) -> &'static SharedOwner {
    fx.units
}

/// The effect's graphic effect (`mGraphicEffect`).
pub(crate) fn graphic_effect_of(e: EffectRef<'_>) -> Option<GraphicEffectId> {
    e.with(|fx| fx.head.graphic_effect)
}

/// Whether the effect is of a 2D kind.
pub(crate) fn is_2d_of(e: EffectRef<'_>) -> bool {
    e.with(|fx| fx.head.is_2d)
}

/// `f` over a live effect's record (`None`: the effect is gone).
pub fn with_record<R>(e: EffectRef<'_>, f: impl FnOnce(&mut EeGfxEffectRecord) -> R) -> Option<R> {
    e.try_with(|fx| f(&mut fx.record))
}

impl<'a> EffectRef<'a> {
    /// A new effect (zeroed: the port's `operator new`), its record a new one's (`Init`'s values, kind 0), one
    /// reference.
    pub fn new(
        region_table: Option<EffectRegionsId>,
        units: &'static SharedOwner,
        graphics: &'a std::sync::Arc<crate::gfx::raster::Graphics>,
    ) -> Self {
        graphics.media().effects.insert(Effect {
            graphics: graphics.clone(),
            units,
            queued_draws: 0,
            head: EeGfxEffectHead { references: 1, ..EeGfxEffectHead::default() },
            record: EeGfxEffectRecord { region_table, ..EeGfxEffectRecord::new(EffectKind::default()) },
            parts: Vec::new(),
            media: None,
            farm: None,
            regions: Vec::new(),
        })
    }
}

impl EffectRef<'_> {
    /// The kind's class: a 2D kind (`EEEffect2D`'s constructor) references its shared plane model, the ground plane for
    /// the shockwave's, confirmation's, pulse wave's, ripple's, vortex's and decal's, else the standing one; the 2D
    /// particle's motion, age, look and timing cleared (`EEE2DParticle::Clear`).
    pub fn begin(self, kind: EffectKind) {
        self.with(|fx| begin_in(fx, kind))
    }
}

fn begin_in(fx: &mut Effect, kind: EffectKind) {
    fx.record.kind = kind;
    let is_2d = kind.is_2d();
    fx.head.is_2d = is_2d;
    if !is_2d {
        return;
    }
    let ground = matches!(
        kind,
        kind::SHOCKWAVE | kind::CONFIRMATION | kind::PULSE_WAVE | kind::WATER_RIPPLE | kind::VORTEX | kind::DECAL
    );
    let model = fx.graphics.media().scene.effect_plane(!ground);
    fx.head.model = model;
    match model {
        EeGfxModel::None => {}
        EeGfxModel::Loaded(h) => fx.graphics.media().models.reference(h),
        EeGfxModel::Built(id) => fx.graphics.media().built_counts.reference(id),
    }
    if kind == kind::PARTICLE_2D {
        effect_state::particle_clear(&mut fx.record);
    }
}

/// A model's `Dereference` (none: nothing): a loaded model through its originating cache, a built one in the
/// renderer: the held graphics system's (`system`), else queued for it. The simulation calls this inside a tick, so it
/// must not wait for the renderer, which is held for a whole frame.
fn release_model(graphics: &crate::gfx::raster::Graphics, m: EeGfxModel, system: Option<&mut System>) {
    match (m, system) {
        (EeGfxModel::Loaded(h), _) => graphics.media().models.dereference(h),
        (EeGfxModel::Built(id), Some(g)) => g.renderer().raster_tables().dereference_built(id),
        (EeGfxModel::Built(id), None) => graphics.media().built_counts.dereference(id),
        (EeGfxModel::None, _) => {}
    }
}

impl EffectRef<'_> {
    /// The original base constructor's part (`EEEffect` 0x10258e: `Init`, both pointers referenced, the kind, the
    /// keeps-unit flag, the media load on demand unless a save is loading), then the kind's class.
    pub fn attach(
        self,
        token: EffectScope<'_>,
        unit: Option<UnitHandle>,
        graphic_effect: Option<GraphicEffectId>,
        kind: EffectKind,
        keeps_unit: bool,
        sim_world: &mut ee_sim::World,
    ) {
        let w = token.effects().world();
        let units = effect_units(self);
        let unit_id = unit.and_then(|unit| units.retain_effect_unit(Some(unit), sim_world));
        let slot = EffectUnitSlot::held(unit, unit_id);
        let media = graphic_effect.map(|g| EffectMedia::attach(token, g));
        let replaced = self.with(|fx| {
            fx.record.init();
            fx.head.unit = slot;
            fx.head.graphic_effect = graphic_effect;
            fx.record.kind = kind;
            fx.record.keeps_unit = keeps_unit;
            match media {
                Some(m) => fx.media.replace(m),
                None => None,
            }
        });
        drop(replaced);
        if let Some(g) = graphic_effect {
            for row in token.session.graphic_effects.media_rows(
                token.session.graphics.active(),
                g.handle(),
                !(w.loading_saved_game)(sim_world),
            ) {
                (w.effect_graphic)(&token.session.graphics, row, true);
            }
        }
        self.begin(kind);
    }
}

impl EffectRef<'_> {
    /// `UReferenceCounter::Reference`.
    pub fn reference(self) {
        self.with(|fx| fx.head.references += 1);
    }
}

impl EffectRef<'_> {
    /// Manager retirement is the last point at which a live effect needs its units.
    /// A queued draw already has its own snapshot. Keep its media until queue clear,
    /// but release unit references in the same order as an unqueued effect.
    pub fn release(self, sim_world: &mut ee_sim::World) {
        enum Retirement {
            Live,
            Destroy,
            Queued(&'static SharedOwner, EeGfxEffectHead, Option<Box<ee_sim::geom::farm::FarmGeometry>>),
        }
        let retirement = self.with(|fx| {
            fx.head.references -= 1;
            if fx.head.references != 0 {
                return Retirement::Live;
            }
            if fx.queued_draws == 0 {
                return Retirement::Destroy;
            }
            if fx.record.kind == kind::MARCHING_LINE {
                remove_regions(self, fx);
            }
            leave_region(self, fx);
            fx.record.tile_x = -1;
            fx.record.tile_y = -1;
            let h = &mut fx.head;
            let links = EeGfxEffectHead {
                unit: std::mem::take(&mut h.unit),
                target: std::mem::take(&mut h.target),
                from_unit: std::mem::take(&mut h.from_unit),
                to_unit: std::mem::take(&mut h.to_unit),
                ..Default::default()
            };
            Retirement::Queued(fx.units, links, fx.farm.take())
        });
        // A last unit dereference may reenter the manager. Never hold the effect
        // borrow or the queue lock while invoking those callbacks.
        match retirement {
            Retirement::Queued(units, links, farm) => {
                // The simulation is done with the field now, not when the renderer has drawn it.
                if let Some(farm) = farm {
                    farm.end(links.unit.handle(), sim_world);
                }
                release_targets(units, &links, sim_world);
                release_attachment(units, &links, sim_world);
            }
            Retirement::Destroy => destroy_removed(self, None, sim_world),
            Retirement::Live => {}
        }
    }
}

/// A retired effect out of the arena and destroyed (`system`: the held graphics system its built models go back to).
fn destroy_removed(e: EffectRef<'_>, system: Option<&mut System>, sim_world: &mut ee_sim::World) {
    let cell = e.remove().expect("a live effect");
    arena::with_removed(&cell, |fx| destroy(e, fx, system, sim_world));
}

/// The destructor: the leaves' parts (the marching line's regions, the sounds, the rain's sound media, the storms',
/// the farm's and the earthquake's models, the kept graphic objects, the tracer beam's target, the marching line's
/// ends), the 2D parts and plane model (`EEEffect2D` 0x1042cf), then the base's.
fn destroy(e: EffectRef<'_>, fx: &mut Effect, mut system: Option<&mut System>, sim_world: &mut ee_sim::World) {
    let w = e.world();
    let units: &EffectOwner = fx.units;
    let k = fx.record.kind;
    if k == kind::MARCHING_LINE {
        remove_regions(e, fx);
    }
    for s in [&mut fx.head.sound, &mut fx.head.rumble] {
        if let Some(node) = s.take() {
            (w.sound_release)(node);
        }
    }
    if k == kind::RAIN {
        for i in 0..3 {
            (w.sound_object_unload)(fx.record.storm.sounds[i]);
        }
    }
    let mut models = [EeGfxModel::NULL; 5];
    if k == kind::RAIN || k == kind::SNOW {
        models[0] = fx.record.storm.model;
    }
    if k == kind::FARM {
        if let Some(farm) = fx.farm.take() {
            farm.end(fx.head.unit.handle(), sim_world);
        }
        models[1] = fx.record.farm.ground;
        models[2] = fx.record.farm.ground_copy;
        models[3] = fx.record.farm.crops_copy;
    }
    if k == kind::EARTHQUAKE {
        models[4] = fx.record.quake.model;
    }
    for i in 0..2 {
        if i == 0 {
            release_model(&fx.graphics, models[0], system.as_deref_mut());
        }
        let object = if i == 0 { &mut fx.head.graphic_object } else { &mut fx.head.unit_model };
        if !object.is_null() {
            (w.media_unload)(*object);
            *object = GraphicObjectHandle::NONE;
        }
    }
    let h = &mut fx.head;
    release_targets(units, h, sim_world);
    release_model(&fx.graphics, std::mem::take(&mut h.volcano_model), system.as_deref_mut());
    for &m in &models[1..] {
        release_model(&fx.graphics, m, system.as_deref_mut());
    }
    for p in &fx.parts {
        (w.media_unload)(p.object);
    }
    release_model(&fx.graphics, std::mem::take(&mut fx.head.model), system);
    release_base(e, fx, sim_world);
}

fn release_targets(units: &EffectOwner, h: &EeGfxEffectHead, sim_world: &mut ee_sim::World) {
    // a saved target holds no generation: nothing to release
    if let EffectUnitSlot::Held { handle, id } = h.target {
        units.release_effect_unit(Some(handle), id, sim_world);
    }
    // the marching line's units (not referenced by a repair: as the original); still saved ids after a load that
    // failed before the repair: no units
    for end in [h.from_unit, h.to_unit] {
        if let EffectUnitSlot::Held { handle, .. } = end {
            release_endpoint(units, handle, sim_world);
        }
    }
}

fn release_attachment(units: &EffectOwner, h: &EeGfxEffectHead, sim_world: &mut ee_sim::World) {
    if let EffectUnitSlot::Held { handle, id } = h.unit {
        units.release_effect_unit(Some(handle), id, sim_world);
    }
}

fn leave_region(e: EffectRef<'_>, fx: &mut Effect) {
    let (x, y) = fx.record.display_region();
    fx.record.particle_view = None;
    fx.record.marching.lists = None;
    if x != -1 && y != -1 {
        e.leave_list(fx.record.region_table, x as i64, y as i64);
    }
}

/// The base's release (`EEEffect`'s destructor 0x102600 and `ReleaseResources` 0x102e61): the graphic effect unloaded
/// and released, the map region left, the unit released (not a failed load's saved id).
fn release_base(e: EffectRef<'_>, fx: &mut Effect, sim_world: &mut ee_sim::World) {
    if fx.head.graphic_effect.is_some() {
        drop(fx.media.take());
        fx.head.graphic_effect = None;
    }
    leave_region(e, fx);
    let h = &mut fx.head;
    release_attachment(fx.units, h, sim_world);
    h.unit = EffectUnitSlot::Empty;
}

impl EffectRef<'_> {
    /// `ReleaseResources`: what the destructor releases without destroying the effect (the particles' graphic object,
    /// the marching line's regions, the 2D parts and plane model, the base's).
    pub fn release_resources(self, sim_world: &mut ee_sim::World) {
        let w = self.world();
        self.with(|fx| {
            let k = fx.record.kind;
            if (k == kind::PARTICLE_3D || k == kind::PARTICLE_2D) && !fx.head.graphic_object.is_null() {
                (w.media_unload)(fx.head.graphic_object);
                fx.head.graphic_object = GraphicObjectHandle::NONE;
            }
            if k == kind::MARCHING_LINE {
                remove_regions(self, fx);
            }
            if fx.head.is_2d {
                for p in std::mem::take(&mut fx.parts) {
                    (w.media_unload)(p.object);
                }
                release_model(&fx.graphics, std::mem::take(&mut fx.head.model), None);
            }
            release_base(self, fx, sim_world);
            fx.record.tile_x = -1;
            fx.record.tile_y = -1;
        });
    }
}

/// The 3D kinds' tile test (`EEEffect3D` 0x105429: the current player sees the tile at (x, y)); the farm's
/// (`EEE3DFarm::IsTileVisible`: any tile of its field seen, else the current player's doppelganger of it there) and
/// the energy wall's (`EEE3DEnergyWall::IsTileVisible`: else a doppelganger, which marks the wall seen).
fn tile_visible(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    r: &mut EeGfxEffectRecord,
    [x, y]: [i64; 2],
    seen: bool,
    sim_world: &ee_sim::World,
) -> bool {
    let w = ask.effect.world();
    let k = r.kind;
    if k == kind::FARM {
        let mut seen = false;
        let unit = attached_unit(token, &ask.head());
        let (alive, size, (tx, ty)) = unit.read(sim_world, |w, u| {
            let size = u.class_in(w).expect("a unit's class").unit_class().fields.mTileSize;
            (u.hit_points() > 0, size as u64, u.tile_xy())
        });
        if alive {
            'tiles: for dy in 0..size {
                for dx in 0..size {
                    if (w.tile_seen)([tx + dx as i64, ty + dy as i64], sim_world) == Some(true) {
                        seen = true;
                        break 'tiles;
                    }
                }
            }
        }
        if !seen {
            seen = (w.doppelganger)([x, y], Silhouette::ComplexUnit(unit.handle.expect("a farm's unit")), sim_world);
        }
        return seen;
    }

    if seen || k != kind::ENERGY_WALL {
        return seen;
    }
    let unit = ask.head().unit.handle();
    let held = unit.is_some_and(|unit| (w.doppelganger)([x, y], Silhouette::Unit(unit), sim_world));
    if held {
        r.wall.seen = true;
    }
    held
}

impl EeGfxEffectRecord {
    /// The base queues: 10 (skip) for an effect shown only to another player; with `in_view` also off the map, on a tile
    /// the current player does not see (the 3D kinds' tile test) unless the camera is free, or with its bounding sphere
    /// out of view (`EEEffect2D::Queue` at its position, `EEEffect3D::Queue` at its translation); else 0.
    pub fn base_queue(
        &mut self,
        token: EffectScope<'_>,
        ask: &EeGfxEffectAsk,
        in_view: bool,
        sim_world: &ee_sim::World,
    ) -> i32 {
        let w = ask.effect.world();
        if self.local_only && self.player != ask.tick.unwrap_or_else(|| (w.tick)(token, sim_world)).viewer {
            return 10;
        }
        if !in_view {
            return 0;
        }
        let is_2d = ask.head().is_2d;
        let at = if is_2d {
            self.position
        } else {
            Ge3DPoint { x: self.transformation.x(), y: self.transformation.y(), z: self.transformation.z() }
        };
        let at = self.display_position(at);
        let (x, y) = (um::floor(at.x) as i64, um::floor(at.y) as i64);
        let Some(seen) = (w.tile_seen)([x, y], sim_world) else {
            return 10;
        };
        let seen = if is_2d { seen } else { tile_visible(token, ask, self, [x, y], seen, sim_world) };
        if !seen && !token.session.camera.free() {
            return 10;
        }
        let radius = self.bounding_radius;
        if !(w.in_view)(&at, radius) {
            return 10;
        }
        0
    }
}

// ---- the map's effect regions

/// The effects per map region (the original's `EEEffectsTable : RTSRegionTable<EEEffect*>`: a square grid of
/// regions of `size` tiles, a vector of effects each).
pub struct EeGfxEffectRegions {
    size: i32,
    count: u64,
    cells: Vec<Vec<EffectId>>,
}

impl EeGfxEffectRegions {
    fn region(&mut self, x: i64, y: i64) -> Option<&mut Vec<EffectId>> {
        // GetRegion(unsigned long, unsigned long): a negative coordinate is past the grid
        if (x as u64) < self.count && (y as u64) < self.count {
            Some(&mut self.cells[(x as u64 * self.count + y as u64) as usize])
        } else {
            None
        }
    }
}

pub use ee_sim::world::map::EffectRegionsId;

/// The maps' region tables by their id. An id is never used again: an effect may outlive its map, and must not remove
/// itself from another map's lists.
#[derive(Default)]
pub(crate) struct RegionTables {
    tables: BTreeMap<std::num::NonZeroU32, EeGfxEffectRegions>,
    /// the last id given
    last: u32,
}

impl LiveEffects {
    /// A map's effect regions: `count` regions per side of `size` tiles (`EEMap`'s `new EEEffectsTable(this, 10)`).
    pub fn create_regions(&self, count: u32, size: i32) -> EffectRegionsId {
        let n = u64::from(count);
        let table = EeGfxEffectRegions { size, count: n, cells: vec![Vec::new(); (n * n) as usize] };
        let mut regions = self.regions.lock();
        regions.last = regions.last.checked_add(1).expect("effect region ids exhausted");
        let id = EffectRegionsId(std::num::NonZeroU32::new(regions.last).expect("one-based"));
        regions.tables.insert(id.0, table);
        id
    }

    /// The regions freed (none or a freed id: nothing).
    pub fn free_regions(&self, id: Option<EffectRegionsId>) {
        let Some(id) = id else { return };
        let removed = self.regions.lock().tables.remove(&id.0);
        drop(removed);
    }

    fn with_regions<R>(
        &self,
        table: Option<EffectRegionsId>,
        f: impl FnOnce(&mut EeGfxEffectRegions) -> R,
    ) -> Option<R> {
        self.regions.lock().tables.get_mut(&table?.0).map(f)
    }
}

impl EffectRef<'_> {
    /// Out of the region's list.
    fn leave_list(self, table: Option<EffectRegionsId>, x: i64, y: i64) {
        self.effects.with_regions(table, |t| {
            if let Some(list) = t.region(x, y) {
                if let Some(i) = list.iter().position(|&o| o == self.id()) {
                    list.remove(i);
                }
            }
        });
    }

    /// Last in the region's list.
    fn join_list(self, table: Option<EffectRegionsId>, x: i64, y: i64) {
        self.effects.with_regions(table, |t| {
            if let Some(list) = t.region(x, y) {
                list.push(self.id());
            }
        });
    }
}

/// `MoveToRegion`: to the region under (x, y) when it changed (the old region's list left, the new one's joined).
pub(crate) fn move_to_region(e: EffectRef<'_>, r: &mut EeGfxEffectRecord, x: f32, y: f32) {
    let Some(size) = e.effects.with_regions(r.region_table, |t| t.size) else { return };
    let (rx, ry) = EeGfxEffectRecord::region_of(x, y, size);
    let (old_x, old_y) = r.display_region();
    if (rx, ry) == (old_x, old_y) {
        return;
    }
    e.leave_list(r.region_table, old_x as i64, old_y as i64);
    r.set_display_region((rx, ry));
    e.join_list(r.region_table, rx as i64, ry as i64);
}

/// `U2DPoint::GetLineTiles(to, step)`: the tiles a line from `from` to `to` crosses, `to` last.
pub(crate) fn line_tiles(from: (i64, i64), to: (i64, i64), step: f32) -> Vec<(i64, i64)> {
    let mut tiles = Vec::new();
    if from != to {
        let mut d = GeVector { x: to.0 as f32 - from.0 as f32, y: to.1 as f32 - from.1 as f32, z: 0.0 };
        d.normalize();
        d.x *= step;
        d.y *= step;
        let line = Ge3DLine { start: Ge3DPoint { x: from.0 as f32, y: from.1 as f32, z: 0.0 }, direction: d };
        let length = line.solve_for_x(to.0 as f32).or_else(|| line.solve_for_y(to.1 as f32)).unwrap_or(0.0);
        let mut distance = 0.0f32;
        let mut last = (0i64, 0i64);
        while distance < length {
            let p = line.point_at(distance);
            let tile = (p.x as i64, p.y as i64);
            if last != tile || tiles.is_empty() {
                tiles.push(tile);
            }
            distance += step;
            last = tile;
        }
    }
    tiles.push(to);
    tiles
}

/// The marching line's regions along it from `from` to `to` but its ends' and its own (`AddRegions`).
fn add_regions(e: EffectRef<'_>, fx: &mut Effect, from: Ge3DPoint, to: Ge3DPoint) {
    let Some(size) = e.effects.with_regions(fx.record.region_table, |t| t.size as i64) else { return };
    let start = (um::floor(from.x) as i64 / size, um::floor(from.y) as i64 / size);
    let end = (um::floor(to.x) as i64 / size, um::floor(to.y) as i64 / size);
    let own = (fx.record.tile_x as i64, fx.record.tile_y as i64);
    let tiles = line_tiles(start, end, 1.0);
    for &tile in tiles.iter().rev() {
        if tile == start || tile == end || tile == own || fx.regions.contains(&tile) {
            continue;
        }
        fx.regions.push(tile);
        e.join_list(fx.record.region_table, tile.0, tile.1);
    }
}

/// The marching line's regions left (`RemoveRegions`).
fn remove_regions(e: EffectRef<'_>, fx: &mut Effect) {
    let regions = std::mem::take(&mut fx.regions);
    for &(x, y) in regions.iter().rev() {
        e.leave_list(fx.record.region_table, x, y);
    }
}

impl EffectRef<'_> {
    /// `MoveToPoint`: to the region under the point (the marching line: its regions along it again).
    pub fn move_to_point(self, at: Ge3DPoint) {
        self.with(|fx| move_to_point_in(self, fx, at));
    }
}

fn move_to_point_in(e: EffectRef<'_>, fx: &mut Effect, at: Ge3DPoint) {
    let march = fx.record.kind == kind::MARCHING_LINE;
    if march {
        remove_regions(e, fx);
    }
    move_to_region(e, &mut fx.record, at.x, at.y);
    if march {
        let to = fx.record.march.to;
        add_regions(e, fx, at, to);
    }
}

impl EffectRef<'_> {
    /// `SetPosition` (the 2D kinds'): the position, then its region.
    pub fn set_position(self, at: Ge3DPoint) {
        self.with(|fx| {
            fx.record.position = at;
            move_to_point_in(self, fx, at);
        });
    }
}

impl EffectRef<'_> {
    /// `SetTransformation` (the 3D kinds'): the transformation, then the region under its translation.
    pub fn set_transformation(self, t: GeTransformation) {
        self.with(|fx| {
            fx.record.transformation = t;
            move_to_point_in(self, fx, Ge3DPoint { x: t.x(), y: t.y(), z: t.z() });
        });
    }
}

/// `SetTransformation` during one of the effect's own operations, on the record the operation holds (a 3D kind:
/// not the marching line).
pub(crate) fn set_transformation_in(e: EffectRef<'_>, r: &mut EeGfxEffectRecord, t: GeTransformation) {
    debug_assert_ne!(r.kind, kind::MARCHING_LINE);
    r.transformation = t;
    move_to_region(e, r, t.x(), t.y());
}

/// `SetTransformation` from an answer during the effect's operation, on the record the operation holds.
pub fn set_transformation_for(ask: &EeGfxEffectAsk, r: &mut EeGfxEffectRecord, t: GeTransformation) {
    set_transformation_in(ask.effect, r, t);
}

impl EffectRef<'_> {
    /// `SetFrom` / `SetTo` (the marching line's ends, set unless the end follows a unit): whether it was set.
    pub fn set_end(self, to: bool, at: Ge3DPoint) -> bool {
        self.with(|fx| {
            let unit = if to { fx.head.to_unit } else { fx.head.from_unit };
            if unit.is_set() {
                return false;
            }
            if to {
                fx.record.march.to = at;
            } else {
                fx.record.march.from = at;
            }
            true
        })
    }
}

impl EffectRef<'_> {
    /// `SetLocation` (the icon's and goal's): a fixed one moves to `at`; others ignore it.
    pub fn set_location(self, at: Ge3DPoint) {
        self.with(|fx| {
            let r = &mut fx.record;
            if (r.kind == kind::ICON || r.kind == kind::GOAL) && !r.icon.follow_unit {
                r.icon.location = at;
            }
        });
    }
}

impl EffectRef<'_> {
    /// `ReplaceUnit`: the effect on `old` moves to `new` unless it keeps its unit; the marching line's ends and the
    /// tracer beam's target (unless it keeps its unit) too; the farm's is empty.
    pub fn replace_unit(self, old: UnitHandle, new: UnitHandle, sim_world: &mut ee_sim::World) {
        self.with(|fx| replace_unit(fx, old, new, sim_world));
    }
}

fn replace_unit(fx: &mut Effect, old: UnitHandle, new: UnitHandle, sim_world: &mut ee_sim::World) {
    let units: &EffectOwner = fx.units;
    let k = fx.record.kind;
    if k == kind::FARM {
        return;
    }
    let keeps = fx.record.keeps_unit;
    let h = &mut fx.head;
    let retain = |world: &mut ee_sim::World| units.retain_effect_unit(Some(new), world);
    if h.unit.handle() == Some(old) && !keeps {
        units.release_effect_unit(Some(old), h.unit.id(), sim_world);
        h.unit = EffectUnitSlot::held(Some(new), retain(sim_world));
    }
    for i in 0..3 {
        let moves = if i < 2 { k == kind::MARCHING_LINE } else { k == kind::TRACER_BEAM && !keeps };
        let end = match i {
            0 => &mut h.from_unit,
            1 => &mut h.to_unit,
            _ => &mut h.target,
        };
        if moves && end.handle() == Some(old) {
            if i == 2 {
                units.release_effect_unit(Some(old), end.id(), sim_world);
            } else {
                release_endpoint(units, old, sim_world);
            }
            let held = retain(sim_world);
            // the ends keep no generation (their releases are by handle)
            *end = EffectUnitSlot::held(Some(new), if i == 2 { held } else { None });
        }
    }
}

impl EffectRef<'_> {
    /// The farm's `ElevationChanged`: rebuilt on its unit when the changed rectangle overlaps its field.
    pub fn elevation_changed(
        self,
        token: EffectScope<'_>,
        left: i64,
        bottom: i64,
        right: i64,
        top: i64,
        sim_world: &mut ee_sim::World,
    ) {
        let Some(a) = self.with(|fx| (fx.record.kind == kind::FARM).then_some(fx.record.farm.area)) else {
            return;
        };
        // GERectangle(inLeft, inTop, inRight, inBottom) from longs: floats
        let (l, t, r, b) = (left as f32, top as f32, right as f32, bottom as f32);
        if !(l <= a.right) || !(r >= a.left) || !(t <= a.bottom) || !(b >= a.top) {
            return;
        }
        call_op(token, self, EeGfxEffect3DOp::Rebuild, EffectArg::None, sim_world);
    }
}

// ---- Load, Save, RepairPointers

/// The 2D parts as `effect_state.rs`' Load and Save use them: a loaded part takes the effect's graphic object and is
/// kept when its media loads.
struct LoadParts<'a> {
    /// the media's choice, the world it draws from and the load ([`EeGfxEffectWorld::media_load`])
    media: Option<(EffectMediaSetup<'a>, &'a mut ee_sim::World, MediaLoad)>,
    parts: &'a mut Vec<Part>,
}

impl EffectParts for LoadParts<'_> {
    fn push(&mut self, p: &EeGfxEffectPart) -> i32 {
        let Some((media, sim_world, load)) = &mut self.media else { return 10 };
        let object = GraphicObjectHandle::from_raw(media.select(sim_world));
        let res = load(object);
        if res == 0 {
            self.parts.push(Part {
                position: p.position,
                object,
                tag: p.tag,
                frame: p.frame,
                draw_frame: 0,
                time: p.time,
                done: p.done,
            });
        }
        res
    }
    fn count(&mut self) -> u32 {
        self.parts.len() as u32
    }
    fn get(&mut self, i: u32) -> EeGfxEffectPart {
        let p = self.parts[i as usize];
        EeGfxEffectPart { position: p.position, tag: p.tag, frame: p.frame, time: p.time, done: p.done }
    }
}

impl EffectRef<'_> {
    /// `Load`: the base's state (the graphic effect, whose media loads, the region, the saved unit id, the handle, the
    /// keeps-unit flag; its result ignored by every class), then the 3D kinds' transformation and radius or the 2D kinds'
    /// position, radius and parts, then the kind's own; the command confirmation is never saved, the explosion has no
    /// state of its own, the damage controller its children's handles; the first error.
    pub fn load(
        self,
        token: EffectScope<'_>,
        f: &EeGfxEffectFile,
        version: SaveVersion,
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        let k = self.with(|fx| fx.record.kind);
        if k == kind::CONFIRMATION {
            return call_op(token, self, EeGfxEffect3DOp::Load, EffectArg::None, sim_world);
        }
        let mut loaded = EeGfxEffectLoaded::default();
        self.with(|fx| effect_state::load_base(&mut fx.record, &mut File(f), &mut loaded));
        if loaded.has_graphic_effect {
            let g = token.session.graphic_effects.id(loaded.graphic_effect_id);
            let media = g.map(|g| EffectMedia::attach(token, g));
            let replaced = self.with(|fx| {
                fx.head.graphic_effect = g;
                media.and_then(|m| fx.media.replace(m))
            });
            drop(replaced);
            if let Some(g) = g {
                for row in token.session.graphic_effects.media_rows(token.session.graphics.active(), g.handle(), false)
                {
                    (token.effects().world().effect_graphic)(&token.session.graphics, row, true);
                }
            }
        }
        let is_2d = self.with(|fx| {
            let saved = if loaded.has_unit { loaded.unit_id } else { fx.head.unit.saved_value() };
            fx.head.unit = EffectUnitSlot::Saved(saved);
            fx.head.is_2d
        });
        if !is_2d {
            let base = self.with(|fx| {
                let base = effect_state::load_3d(&mut fx.record, &mut File(f));
                if k == kind::TRACER_BEAM {
                    fx.head.target = EffectUnitSlot::Saved(NO_UNIT_SAVED);
                }
                base
            });
            return file_op(token, self, EeGfxEffect3DOp::Load, f, base, version, sim_world);
        }
        let base = self.with(|fx| {
            let media = token.world.effect_media_setup(token.session, graphic_handle(fx.head.graphic_effect));
            let load = token.effects().world().media_load;
            let mut parts =
                LoadParts { media: media.map(|media| (media, &mut *sim_world, load)), parts: &mut fx.parts };
            effect_state::load_2d(&mut fx.record, &mut File(f), &mut parts)
        });
        if k == kind::DAMAGED {
            return self.with(|fx| crate::gfx::effect_common::load_damaged(&mut fx.record, f, version));
        }
        if k == kind::EXPLOSION {
            return base;
        }
        file_op(token, self, EeGfxEffect3DOp::Load, f, 0, version, sim_world)
    }
}

impl EffectRef<'_> {
    /// `Save`: the base's state (the graphic effect's id, the region, the unit's id or -1, the handle, the keeps-unit
    /// flag; its result ignored), then the 3D kinds' or the 2D kinds' (the particle where it was drawn), then the kind's
    /// own (the marching icons stop at the 2D part's error); the command confirmation is never saved.
    pub fn save(
        self,
        token: EffectScope<'_>,
        f: &EeGfxEffectFile,
        version: SaveVersion,
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        let (k, position, drawn) =
            self.with(|fx| (fx.record.kind, fx.record.position, fx.record.particle.draw_position));
        if k == kind::CONFIRMATION {
            return call_op(token, self, EeGfxEffect3DOp::Save, EffectArg::None, sim_world);
        }
        if k == kind::PARTICLE_2D && position != drawn {
            self.set_position(drawn);
        }
        let (graphic_effect, has_unit, unit, is_2d) = self
            .with(|fx| (fx.head.graphic_effect, fx.head.unit.is_set(), attached_unit(token, &fx.head), fx.head.is_2d));
        let g = token.graphic(graphic_effect);
        let unit_id = if has_unit { unit.read(sim_world, |_, u| u.id()) } else { 0xffff_ffff };
        self.with(|fx| effect_state::save_base(&fx.record, &mut File(f), g.fields().mID as i32, unit_id));
        if !is_2d {
            let base = self.with(|fx| effect_state::save_3d(&fx.record, &mut File(f)));
            return file_op(token, self, EeGfxEffect3DOp::Save, f, base, version, sim_world);
        }
        let base = self.with(|fx| {
            let mut parts = LoadParts { media: None, parts: &mut fx.parts };
            effect_state::save_2d(&fx.record, &mut File(f), &mut parts)
        });
        if k == kind::DAMAGED {
            return self.with(|fx| crate::gfx::effect_common::save_damaged(&mut fx.record, f, g.linked(1).is_some()));
        }
        if k == kind::EXPLOSION
            || ((k == kind::MARCHING_ICONS_SQUARE || k == kind::MARCHING_ICONS_CIRCULAR) && base != 0)
        {
            return base;
        }
        file_op(token, self, EeGfxEffect3DOp::Save, f, 0, version, sim_world)
    }
}

fn repair_line(ends: [EffectUnitSlot; 2], lookup: impl Fn(u32) -> Option<UnitHandle>) -> [EffectUnitSlot; 2] {
    ends.map(|end| match end.saved_value() {
        0 => end,
        id => EffectUnitSlot::held(lookup(id), None),
    })
}

impl EffectRef<'_> {
    /// `RepairPointers`: the saved unit id back to the unit (7 when it is gone) and the map region joined (not the
    /// command confirmation's), then the tracer beam's target, the marching line's ends, the kind's own, or the light
    /// glow's set-up again.
    pub fn repair(self, token: EffectScope<'_>, sim_world: &mut ee_sim::World) -> i32 {
        let (units, k) = self.with(|fx| (fx.units as &EffectOwner, fx.record.kind));
        if k == kind::CONFIRMATION {
            return call_op(token, self, EeGfxEffect3DOp::Repair, EffectArg::None, sim_world);
        }
        let mut res = 0;
        let id = self.with(|fx| fx.head.unit.saved_value());
        let (unit, unit_id) = if id == NO_UNIT_SAVED { (None, None) } else { units.restore_effect_unit(id, sim_world) };
        if id != NO_UNIT_SAVED && unit.is_none() {
            res = REMOVE;
        }
        let (regions, tile, is_2d, target, ends) = self.with(|fx| {
            fx.head.unit = EffectUnitSlot::held(unit, unit_id);
            let h = &fx.head;
            (fx.record.region_table, (fx.record.tile_x, fx.record.tile_y), h.is_2d, h.target, [h.from_unit, h.to_unit])
        });
        self.join_list(regions, tile.0 as i64, tile.1 as i64);
        if is_2d {
            return if k == kind::LIGHT_GLOW && res == 0 {
                call_op(token, self, EeGfxEffect3DOp::SetUp, EffectArg::None, sim_world)
            } else {
                res
            };
        }
        if k == kind::TRACER_BEAM {
            let (target, target_id) = if res == 0 && target != EffectUnitSlot::Saved(NO_UNIT_SAVED) {
                let restored = units.restore_effect_unit(target.saved_value(), sim_world);
                if restored.0.is_none() {
                    res = REMOVE;
                }
                restored
            } else {
                (None, None)
            };
            self.with(|fx| fx.head.target = EffectUnitSlot::held(target, target_id));
            return res;
        }
        if k == kind::MARCHING_LINE {
            let repaired = if res == 0 {
                if ends.iter().any(|end| end.saved_value() != 0) {
                    // Neither endpoint owns its unit. Resolve both against one view of this effect's arena.
                    #[cfg(not(test))]
                    let repaired = repair_line(ends, |id| ee_sim::units::uu_cases::world_unit_in(sim_world, id));
                    #[cfg(test)]
                    let repaired = repair_line(ends, |id| UnitHandle::from_u64(units.effect_unit_by_id(id)));
                    repaired
                } else {
                    ends
                }
            } else {
                // port: a failed repair drops the effect; its ends are ids, not units
                [EffectUnitSlot::Empty; 2]
            };
            self.with(|fx| [fx.head.from_unit, fx.head.to_unit] = repaired);
        }
        if res != 0 {
            res
        } else {
            call_op(token, self, EeGfxEffect3DOp::Repair, EffectArg::None, sim_world)
        }
    }
}

// ---- the 2D parts

/// `CreateParts`: one sprite part per tag point of the effect's kind on the unit's model (else one at the unit, tag
/// 10000), a buried position lifted by `lift`; the position and the height (the farthest part plus the effect's size).
fn create_parts(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    lift: f32,
    sim_world: &mut ee_sim::World,
) -> EeGfx2DPlace {
    let w = ask.effect.world();
    let mut position = Ge3DPoint::default();
    let mut height = 1.0f32;
    let unit = attached_unit(token, &ask.head());
    let graphic_effect = ask.head().graphic_effect;
    if unit.handle.is_some() {
        let (point, animation, stats_scale, physical) = unit.read(sim_world, |w, u| {
            let c = u.complex_unit_in(w);
            let physical = c.as_ref().map(effect_reads::physical);
            let point = match physical {
                Some(p) => Ge3DPoint { x: p.location.x(), y: p.location.y(), z: p.location.z() },
                None => {
                    let (x, y) = u.tile_xy();
                    Ge3DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5, z: u.tile_in(w).map_or(0.0, |t| t.height()) }
                }
            };
            (point, c.as_ref().map_or(0, effect_reads::animation), u.stats().expect("a unit's stats").scale(), physical)
        });
        position = point;
        let g = token.graphic(graphic_effect);
        let size = g.fields().mSize;
        let model = Gobj::of(token.session.graphics.active(), (w.unit_graphic)(ask.owner, unit.handle, sim_world));
        let list = model.and_then(|m| m.tag_points(animation, crate::gfx::effect_reads::TagKind(g.fields().mKind)));
        let terrain = effect_reads::terrain(sim_world);
        let (y, x) = (um::floor_unsigned(position.y), um::floor_unsigned(position.x));
        if terrain.is_valid_point(x as _, y as _) {
            let z = terrain.mesh_z(position.x, position.y);
            if position.z < z {
                position.z = z + lift;
            }
        }
        let Some(media) = ask.media_setup(token) else { return EeGfx2DPlace { position, height } };
        match list.filter(|l| !l.is_empty()) {
            Some(list) => {
                let (mut t, scale, frame) = match physical {
                    Some(p) => (p.location, p.scale, p.frame),
                    None => {
                        let mut t = GeTransformation::IDENTITY;
                        t.m[0][3] = position.x;
                        t.m[1][3] = position.y;
                        t.m[2][3] = position.z;
                        (t, stats_scale, 0)
                    }
                };
                crate::gfx::tags::scale(&mut t, scale);
                let mut maximum = 0.0f32;
                for i in 0..list.len() {
                    let object = GraphicObjectHandle::from_raw(media.select(sim_world));
                    (w.media_load)(object);
                    let point = effect_reads::tag_point_in(&token.graphics.media().models, &list, i, frame, &t, None);
                    let start = Gobj::of(token.session.graphics.active(), object)
                        .as_ref()
                        .map(|g| g.frames(0))
                        .unwrap_or_default()
                        .start;
                    ask.parts.borrow_mut().push(Part {
                        position: point,
                        object,
                        tag: i as u32,
                        frame: start,
                        ..Part::default()
                    });
                    let distance = position.distance_to_squared(point);
                    if distance > maximum {
                        maximum = distance;
                    }
                }
                height = (f64::from(maximum)).sqrt() as f32 + size;
            }
            None => {
                let object = GraphicObjectHandle::from_raw(media.select(sim_world));
                (w.media_load)(object);
                let start = Gobj::of(token.session.graphics.active(), object)
                    .as_ref()
                    .map(|g| g.frames(0))
                    .unwrap_or_default()
                    .start;
                ask.parts.borrow_mut().push(Part {
                    position,
                    object,
                    tag: OWN_POSITION,
                    frame: start,
                    ..Part::default()
                });
                height = size;
            }
        }
    }
    EeGfx2DPlace { position, height }
}

/// Part `index` on the unit's current frame: its model's tag point (the unit itself for tag 10000) under the unit's
/// location (`EEE2DFire::UpdatePart`; nothing without a complex unit).
fn part_follow(token: EffectScope<'_>, ask: &EeGfxEffectAsk, index: u32, sim_world: &ee_sim::World) -> EeGfx2DPoint {
    let unit = attached_unit(token, &ask.head());
    let physical = unit.read(sim_world, |w, u| {
        u.complex_unit_in(w).map(|c| (UnitHandle::from_u64(c.handle()), effect_reads::physical(&c)))
    });
    let Some((complex, p)) = physical else { return EeGfx2DPoint::default() };
    let tag = ask.parts.borrow()[index as usize].tag;
    let mut offset = Ge3DPoint::default();
    if tag != OWN_POSITION {
        let model =
            Gobj::of(token.session.graphics.active(), (ask.effect.world().unit_graphic)(ask.owner, complex, sim_world))
                .as_ref()
                .and_then(|g| g.shared_model());
        offset = crate::gfx::effect_reads::model_tag_point(
            &token.graphics.media().models,
            model,
            tag as usize,
            p.frame as usize,
        );
    }
    EeGfx2DPoint { has: true, point: p.location.apply_point(offset) }
}

// ---- one operation by the kind's class

/// The effect's refs for the answers (`effect_reads.rs`).
fn refs<'a>(ask: &'a EeGfxEffectAsk<'_>) -> EeGfxEffectRefs<'a> {
    EeGfxEffectRefs { head: &ask.head, unit_graphic: ask.effect.world().unit_graphic }
}

/// The effects' facts: their graphic effect's (the record and its object), the unit's hit points, the tick's.
fn facts_at(
    token: EffectScope<'_>,
    g: Option<GraphicEffectId>,
    unit: EffectUnit<'_>,
    kind: EffectKind,
    op: EeGfxEffect3DOp,
    tick: EeGfxEffectTick,
    sim_world: &ee_sim::World,
) -> EeGfxGraphicFacts {
    let mut f = EeGfxGraphicFacts {
        projectile: tick.projectile,
        icon: tick.icon,
        tick_seconds: tick.tick_seconds,
        tick_time: tick.tick_time,
        game_time_bits: tick.game_time_bits,
        free_camera: token.session.camera.free(),
        speed: tick.speed,
        world_speed: tick.world_speed,
        has_unit: unit.handle.is_some(),
        ..EeGfxGraphicFacts::default()
    };
    // Steps can consume health. The only other consumers are shield
    // initialization and the fire and farm visibility passes. The later draw
    // passes use prepared opacity and visibility, never the live unit.
    let needs_health = match op {
        EeGfxEffect3DOp::Step => !ee_sim::world::graphic_effects::GraphicKind(kind.0).is_area_icon(),
        EeGfxEffect3DOp::SetUp => kind == crate::gfx::effect_follow::EE_GFX_EFFECT_KIND_SHIELD,
        EeGfxEffect3DOp::Queue => matches!(kind, kind::FARM | crate::gfx::effect_parts::EE_GFX_EFFECT_KIND_FIRE),
        _ => false,
    };
    if unit.handle.is_some() && needs_health {
        f.unit_hit_points = unit.read(sim_world, |_, u| u.hit_points() as i32);
    }
    if g.is_some() {
        let ge = token.graphic(g);
        let object = ge.read(|row| {
            let r = &row.fields;
            // Detail filters only a visible projection. It must never suppress
            // retirement or change which unit owns the saved counter.
            if f.icon == ee_sim::world::effect_store::IconFrame::Visible
                && r.mDetailLevel as u32 > token.session.graphic_effects.detail()
            {
                f.icon = ee_sim::world::effect_store::IconFrame::Hidden;
            }
            f.size = r.mSize;
            f.start_size = r.mStartSize;
            f.param1 = r.mParam1;
            f.param2 = r.mParam2;
            f.param3 = r.mParam3;
            f.param4 = r.mParam4;
            f.param5 = r.mParam5;
            f.param6 = r.mParam6;
            f.flag1 = r.mFlag1;
            f.flag2 = r.mFlag2;
            f.param7 = r.mParam7;
            f.param8 = r.mParam8;
            f.duration = r.mDuration as u32;
            f.int_param1 = r.mIntParam1 as i32;
            f.int_param2 = r.mIntParam2 as i32;
            f.int_param3 = r.mIntParam3 as i32;
            f.has_linked1 = row.linked[0] != 0;
            f.has_linked3 = row.linked[2] != 0;
            f.alpha = r.mAlpha;
            f.param9 = r.mParam9;
            f.param10 = r.mParam10;
            f.param11 = r.mParam11;
            f.has_effect = true;
            f.time1 = r.mTime1 as u32;
            f.time2 = r.mTime2 as i32;
            f.ends_with_unit = r.mEndsWithUnitOrDuration;
            f.emit_spread = r.mEmitPositionSpread;
            f.emit_flat = r.mIsEmitFlat;
            row.object
        });
        // Only the draws read the object's alpha.
        if op != EeGfxEffect3DOp::Step {
            let object = ge.object_at(GraphicObjectHandle::from_raw(object));
            f.has_object = object.is_some();
            f.alpha_ref = object.map_or(0.0, |o| o.alpha_reference());
        }
    }
    f
}

// the answers this module gives (the tables' entries it replaces)
pub(super) fn a_base_queue_3d(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    r: &mut EeGfxEffectRecord,
    sim_world: &ee_sim::World,
) -> i32 {
    r.base_queue(token, ask, true, sim_world)
}
pub(super) fn a_effect_queue(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    r: &mut EeGfxEffectRecord,
    sim_world: &ee_sim::World,
) -> i32 {
    r.base_queue(token, ask, false, sim_world)
}
/// pushes the effect on render queue `index` under its graphic effect's object's texture for `gScreenIndex`
pub(super) fn a_queue(token: EffectScope<'_>, ask: &EeGfxEffectAsk, index: u32) {
    let g = ask.head().graphic_effect;
    let object = token.graphic(g).object();
    let texture = object.and_then(|o| o.texture((ask.effect.world().screen)(false) as usize));
    ask.pending_queues.borrow_mut().push((index, texture));
}
/// Icon setup already selected and loaded the object. Drawing another
/// frame must neither reroll its material nor advance the physics stream.
pub(super) fn a_queue_screen(token: EffectScope<'_>, ask: &EeGfxEffectAsk, index: u32) {
    let object = Gobj::of(token.session.graphics.active(), ask.head().graphic_object);
    let texture = object.and_then(|o| o.texture((ask.effect.world().screen)(true) as usize));
    ask.pending_queues.borrow_mut().push((index, texture));
}
/// the graphic object is `GetGraphicObject()`; its `LoadMedia`
pub(super) fn a_media(token: EffectScope<'_>, ask: &EeGfxEffectAsk, sim_world: &mut ee_sim::World) -> i32 {
    let Some(media) = ask.media_setup(token) else { return 10 };
    let object = GraphicObjectHandle::from_raw(media.select(sim_world));
    ask.edit_head(|head| head.graphic_object = object);
    (ask.effect.world().media_load)(object)
}
/// the graphic object is the graphic effect's own (not `GetGraphicObject`); its `LoadMedia`
pub(super) fn a_own_media(token: EffectScope<'_>, ask: &EeGfxEffectAsk) -> i32 {
    let g = ask.head().graphic_effect;
    let object = token.graphic(g).object().map_or(GraphicObjectHandle::NONE, |o| o.handle());
    ask.edit_head(|head| head.graphic_object = object);
    (ask.effect.world().media_load)(object)
}
/// the icon's set-up: the new object loaded, then the one it replaces unloaded (shared media stays loaded)
pub(super) fn a_reload_media(token: EffectScope<'_>, ask: &EeGfxEffectAsk, sim_world: &mut ee_sim::World) -> i32 {
    let Some(media) = ask.media_setup(token) else { return 10 };
    let previous = ask.head().graphic_object;
    let object = GraphicObjectHandle::from_raw(media.select(sim_world));
    ask.edit_head(|head| head.graphic_object = object);
    let res = (ask.effect.world().media_load)(object);
    if !previous.is_null() {
        (ask.effect.world().media_unload)(previous);
    }
    res
}
/// the additive pass's unit model (`mUnit->GetModel()`), loaded
pub(super) fn a_unit_model_media(ask: &EeGfxEffectAsk, sim_world: &ee_sim::World) -> i32 {
    let unit = ask.head().unit.handle();
    let model = (ask.effect.world().unit_graphic)(ask.owner, unit, sim_world);
    ask.edit_head(|head| head.unit_model = model);
    (ask.effect.world().media_load)(model)
}
/// the tracer beam's target as its saved id (`USavedPointer`: sign-extended, so a saved "none" is the -1 pointer)
pub(super) fn a_tracer_saved_target(ask: &EeGfxEffectAsk, id: u32) {
    ask.edit_head(|head| head.target = EffectUnitSlot::Saved(id));
}
pub(super) fn a_march_set_unit(ask: &EeGfxEffectAsk, end: effect_rising::LineEnd, id: u32) {
    ask.edit_head(|head| match end {
        effect_rising::LineEnd::From => head.from_unit = EffectUnitSlot::Saved(id),
        effect_rising::LineEnd::To => head.to_unit = EffectUnitSlot::Saved(id),
    });
}
pub(super) fn a_create_parts(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    lift: f32,
    sim_world: &mut ee_sim::World,
) -> EeGfx2DPlace {
    create_parts(token, ask, lift, sim_world)
}
pub(super) fn a_part_count(ask: &EeGfxEffectAsk) -> u32 {
    ask.parts.borrow().len() as u32
}
pub(super) fn a_part(ask: &EeGfxEffectAsk, index: u32) -> EeGfx2DPart {
    let p = ask.parts.borrow()[index as usize];
    EeGfx2DPart {
        position: p.position,
        tag: p.tag,
        frame: p.frame,
        draw_frame: p.draw_frame,
        time: p.time,
        done: p.done,
    }
}
pub(super) fn a_set_part(ask: &EeGfxEffectAsk, index: u32, p: &EeGfx2DPart) {
    let mut parts = ask.parts.borrow_mut();
    let q = &mut parts[index as usize];
    q.position = p.position;
    q.tag = p.tag;
    q.frame = p.frame;
    q.draw_frame = p.draw_frame;
    q.time = p.time;
    q.done = p.done;
}
pub(super) fn a_part_frames(token: EffectScope<'_>, ask: &EeGfxEffectAsk, index: u32) -> EeGfxFrames {
    Gobj::of(token.session.graphics.active(), ask.part_object(index)).as_ref().map(|g| g.frames(0)).unwrap_or_default()
}
pub(super) fn a_part_texture(token: EffectScope<'_>, ask: &EeGfxEffectAsk, index: u32) -> EeGfxTexture {
    EeGfxTexture::loaded(
        Gobj::of(token.session.graphics.active(), ask.part_object(index)).as_ref().and_then(|g| g.texture(0)),
    )
}
pub(super) fn a_parts_snapshot(ask: &EeGfxEffectAsk) {
    for p in ask.parts.borrow_mut().iter_mut() {
        p.draw_frame = p.frame;
    }
}
pub(super) fn a_part_follow(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    index: u32,
    sim_world: &ee_sim::World,
) -> EeGfx2DPoint {
    part_follow(token, ask, index, sim_world)
}

/// The graphic effect's linked effect `i` (0..2; none: unset).
fn linked(token: EffectScope<'_>, ask: &EeGfxEffectAsk, i: usize) -> Option<GraphicEffectId> {
    let g = ask.head().graphic_effect;
    token.graphic(g).linked(i)
}

pub(super) fn place(
    token: EffectScope<'_>,
    graphic_effect: Option<GraphicEffectId>,
    at: Ge3DPoint,
    sim_world: &mut ee_sim::World,
) -> i32 {
    use crate::gfx::manager_obj::{create_current, EeGfxEffectArgs};
    let args = EeGfxEffectArgs {
        entry: ee_sim::world::effect_store::EffectEntry::Placed,
        graphic_effect,
        at,
        ..EeGfxEffectArgs::default()
    };
    create_current(token, &args, sim_world)
}

fn line_effect(
    token: EffectScope<'_>,
    graphic_effect: Option<GraphicEffectId>,
    start: Ge3DPoint,
    direction: GeVector,
    sim_world: &mut ee_sim::World,
) -> i32 {
    use crate::gfx::manager_obj::{create_current, EeGfxEffectArgs};
    let args = EeGfxEffectArgs {
        entry: ee_sim::world::effect_store::EffectEntry::Line,
        graphic_effect,
        line: Ge3DLine { start, direction },
        ..EeGfxEffectArgs::default()
    };
    create_current(token, &args, sim_world)
}

/// `CreateLineEffect` from `start` along `direction` with linked effect 1 or 2
pub(super) fn a_line(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    start: &Ge3DPoint,
    direction: &GeVector,
    which: u32,
    sim_world: &mut ee_sim::World,
) {
    let (start, direction) = (*start, *direction);
    line_effect(token, linked(token, ask, if which == 1 { 0 } else { 1 }), start, direction, sim_world);
}
/// the linked effect 1 placed at `point`, when there is one
pub(super) fn a_place_linked(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    point: &Ge3DPoint,
    sim_world: &mut ee_sim::World,
) {
    if let g @ Some(_) = linked(token, ask, 0) {
        place(token, g, *point, sim_world);
    }
}
/// the linked effect 1 placed at `point`: the placement's result
pub(super) fn a_spawn(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    point: &Ge3DPoint,
    sim_world: &mut ee_sim::World,
) -> i32 {
    place(token, linked(token, ask, 0), *point, sim_world)
}
/// a line effect of the linked effect 1 from `start` along `direction`: its result
pub(super) fn a_emitter_line(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    start: &Ge3DPoint,
    direction: &Ge3DPoint,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let (start, d) = (*start, *direction);
    line_effect(token, linked(token, ask, 0), start, GeVector { x: d.x, y: d.y, z: d.z }, sim_world)
}
/// the multi-effect's linked effect `index` (1..3) through its constructor's entry point (on its unit, at its
/// point, along its line: the ask's argument)
pub(super) fn a_create_linked(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    index: u32,
    sim_world: &mut ee_sim::World,
) -> i32 {
    use crate::gfx::manager_obj::{create_current, EeGfxEffectArgs};
    use ee_sim::world::effect_store::EffectEntry;
    let g = linked(token, ask, index as usize - 1);
    let mut args = EeGfxEffectArgs { graphic_effect: g, ..EeGfxEffectArgs::default() };
    match (ask.op, ask.arg) {
        (EeGfxEffect3DOp::CreateLine, EffectArg::Line(line)) => {
            args.entry = EffectEntry::Line;
            args.line = line;
        }
        (EeGfxEffect3DOp::CreateAt, EffectArg::Point(at)) => {
            args.entry = EffectEntry::Placed;
            args.at = at;
        }
        (EeGfxEffect3DOp::CreateLine | EeGfxEffect3DOp::CreateAt, _) => unreachable!("a constructor's argument"),
        (_, arg) => {
            args.entry = EffectEntry::Unit;
            args.unit = if let EffectArg::Unit(unit) = arg { unit } else { None };
        }
    }
    create_current(token, &args, sim_world)
}
pub(crate) fn decal_host(token: EffectScope<'_>) -> crate::gfx::effect_placement::EeGfxDecalHost<'_> {
    crate::gfx::effect_placement::EeGfxDecalHost { token }
}

/// The game's manager's effect after `effect` (none: its first), none past its last.
pub(crate) fn current_next(
    token: EffectScope<'_>,
    effect: Option<EffectId>,
    world: &ee_sim::World,
) -> Option<EffectId> {
    let m = crate::gfx::manager_obj::current(token, world)?;
    match effect {
        None => m.first(),
        Some(e) => m.next(e),
    }
}

/// the rain's three sound objects' media (`EEE3DRain::Virtual64`)
pub(super) fn a_rain_media(token: EffectScope<'_>, sounds: [u32; 3]) {
    for id in sounds {
        (token.effects().world().sound_object_load)(id);
    }
}
/// The particles' move facts at `position` (`EEParticleTick`: the game clock, the wind, the graphic effect's).
pub(super) fn particle_tick(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    position: Ge3DPoint,
    sim_world: &ee_sim::World,
) -> effect_state::EeGfxParticleTick {
    let tick = ask.tick.unwrap_or_else(|| (ask.effect.world().tick)(token, sim_world));
    let g = ask.head().graphic_effect;
    let f = token.graphic(g).fields();
    effect_state::EeGfxParticleTick {
        now: tick.game_clock,
        game_over: tick.game_over,
        wind: tick.wind,
        position,
        duration: f.mDuration as u32,
        param4: f.mParam4,
        param8: f.mParam8,
        param9: f.mParam9,
        param10: f.mParam10,
        param11: f.mParam11,
        flag2: f.mFlag2,
    }
}
pub(super) fn a_wind(token: EffectScope<'_>, ask: &EeGfxEffectAsk, sim_world: &ee_sim::World) -> Ge3DPoint {
    ask.tick.unwrap_or_else(|| (ask.effect.world().tick)(token, sim_world)).wind
}

/// the emitter on a unit (`EEE3DParticleEmitter`'s unit constructor): at its complex unit's location unless it follows
/// the tag point (the identity then); a unit without a complex unit at its tile's centre on the map (0 off it)
pub(super) fn a_emitter_place(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    r: &mut EeGfxEffectRecord,
    sim_world: &ee_sim::World,
) {
    let g = ask.head().graphic_effect;
    let flag1 = token.graphic(g).fields().mFlag1;
    let (location, size, (tx, ty)) = attached_unit(token, &ask.head()).read(sim_world, |w, u| {
        let size = u.class_in(w).expect("a unit's class").unit_class().fields.mTileSize;
        (u.complex_unit_in(w).map(|c| effect_reads::physical(&c).location), size, u.tile_xy())
    });
    let t = match location {
        Some(l) => {
            if flag1 {
                GeTransformation::IDENTITY
            } else {
                l
            }
        }
        None => {
            let half = size as f32 * 0.5;
            let mut at = Ge3DPoint { x: tx as i32 as f32 + half, y: ty as i32 as f32 + half, z: 0.0 };
            let terrain = effect_reads::terrain(sim_world);
            if terrain.is_valid_tile(tx as _, ty as _) {
                at.z = terrain.mesh_z(at.x, at.y);
            }
            let mut t = GeTransformation::IDENTITY;
            t.m[0][3] = at.x;
            t.m[1][3] = at.y;
            t.m[2][3] = at.z;
            t
        }
    };
    set_transformation_in(ask.effect, r, t);
}

/// The 3D kinds' answers for one call: this module's and the C++'s.
fn host3d<'a>(
    ask: &'a EeGfxEffectAsk,
    unit: EffectUnit<'a>,
    sim_world: &'a mut ee_sim::World,
) -> EeGfxEffect3DHost<'a> {
    let w = ask.effect.world();
    let c = &w.answers3d;
    EeGfxEffect3DHost {
        world: sim_world,
        unit,
        call: ask,
        refs: refs(ask),
        animation_sound: c.animation_sound,
        wall_gate_posts: c.wall_gate_posts,
        wall_piece: c.wall_piece,
        volcano_build: c.volcano_build,
        farm_drop_site: c.farm_drop_site,
        farm_set_variant: c.farm_set_variant,
        farm_doppelganger_any: c.farm_doppelganger_any,
        farm_doppelganger: c.farm_doppelganger,
        farm_opacity: c.farm_opacity,
        ground_point: c.ground_point,
        storm: w.storm,
        rain_sounds: c.rain_sounds,
        emitter_sound: c.emitter_sound,
    }
}

/// The 2D kinds' answers for one call: this module's and the C++'s.
fn host2d<'a>(
    ask: &'a EeGfxEffectAsk,
    unit: EffectUnit<'a>,
    is_confirm: bool,
    sim_world: &'a mut ee_sim::World,
) -> EeGfxEffect2DHost<'a> {
    let c = &ask.effect.world().answers2d;
    EeGfxEffect2DHost {
        world: sim_world,
        unit,
        is_confirm,
        call: ask,
        refs: refs(ask),
        confirm_goal: c.confirm_goal,
        animation_sound: c.animation_sound,
        tile_blocked: c.tile_blocked,
        ground_point: c.ground_point,
        glow_area: c.glow_area,
    }
}

fn attached_unit<'a>(token: EffectScope<'a>, h: &EeGfxEffectHead) -> EffectUnit<'a> {
    EffectUnit { token, handle: h.unit.handle(), id: h.unit.id() }
}

/// One operation by the kind's class (`arg`: a constructor's unit, point or line, for the answers that need it).
pub fn call_op(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    op: EeGfxEffect3DOp,
    arg: EffectArg,
    sim_world: &mut ee_sim::World,
) -> i32 {
    call_at(token, e, op, arg, (e.world().tick)(token, sim_world), None, sim_world).0
}

pub(super) fn step_at(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    tick: EeGfxEffectTick,
    sim_world: &mut ee_sim::World,
) -> Result<(i32, Option<Ge3DPoint>), DamageController> {
    e.with(|fx| {
        if fx.record.kind == kind::DAMAGED {
            return Err(DamageController {
                units: fx.units,
                unit: fx.head.unit,
                graphic_effect: fx.head.graphic_effect,
                finished: fx.record.damaged.finished,
            });
        }
        if let Some(res) = plain_step(token, e, fx, &tick, sim_world) {
            return Ok((res, None));
        }
        Ok(call_in(token, e, fx, EeGfxEffect3DOp::Step, EffectArg::None, tick, None, sim_world))
    })
}

/// The step of the kinds that only age or drift: nearly all of a battle's effects, hundreds a tick. It does what
/// [`call_in`] does for them, without the facts, answers and draw list they never look at. None: not such a kind, or
/// a particle the renderer moved, which takes its new place.
fn plain_step(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    fx: &mut Effect,
    tick: &EeGfxEffectTick,
    sim_world: &ee_sim::World,
) -> Option<i32> {
    let r = &mut fx.record;
    let g = fx.head.graphic_effect;
    let duration = || g.map_or(0, |_| token.graphic(g).read(|row| row.fields.mDuration as u32));
    Some(match r.kind {
        kind::PARTICLE_2D | kind::PARTICLE_3D if r.particle_view.is_none() => {
            effect_state::particle_step(r, tick.game_clock).err().unwrap_or(0)
        }
        kind::DECAL => effect_state::ambient_step(r, tick.tick_seconds, duration()),
        kind::WATER_RIPPLE => {
            let blocked = e.world().answers2d.tile_blocked;
            effect_sprite::ripple_step(r, tick.tick_seconds, duration(), |[x, y]| blocked(sim_world, x, y))
        }
        effect_state::EE_GFX_EFFECT_KIND_SMOKE_PLUME if g.is_some() => {
            let plume = token.graphic(g).read(|row| effect_state::EeGfxPlumeTick {
                tick_seconds: tick.tick_seconds,
                tick_time: tick.tick_time,
                wind: tick.wind,
                duration: row.fields.mDuration as u32,
                int_param1: row.fields.mIntParam1 as i32,
                param3: row.fields.mParam3,
                flag1: row.fields.mFlag1,
            });
            // (only a velocity particle moves the effect)
            effect_state::plume_step(r, &plume, &mut false)
        }
        _ => return None,
    })
}

/// What a damage controller's step needs: the manager runs it, since it makes and destroys other effects.
pub(super) struct DamageController {
    pub units: &'static SharedOwner,
    pub unit: EffectUnitSlot,
    pub graphic_effect: Option<GraphicEffectId>,
    pub finished: bool,
}

/// The ask of one operation on the borrowed effect: its head, parts and farm lent to the answers until [`restore`].
fn lend<'e>(
    e: EffectRef<'e>,
    fx: &mut Effect,
    op: EeGfxEffect3DOp,
    arg: EffectArg,
    tick: Option<EeGfxEffectTick>,
) -> EeGfxEffectAsk<'e> {
    EeGfxEffectAsk {
        owner: fx.units,
        effect: e,
        op,
        arg,
        tick,
        impact_at: std::cell::Cell::new(tick.and_then(|t| t.linked_impact?.fixed_position())),
        pending_queues: RefCell::new(Vec::new()),
        head: RefCell::new(std::mem::take(&mut fx.head)),
        parts: RefCell::new(std::mem::take(&mut fx.parts)),
        farm: RefCell::new(fx.farm.take()),
    }
}

/// The lent members back in the effect; the render queues the operation asked for.
fn restore(fx: &mut Effect, ask: EeGfxEffectAsk) -> Vec<(u32, Option<AnimatedTextureId>)> {
    fx.head = ask.head.into_inner();
    fx.parts = ask.parts.into_inner();
    fx.farm = ask.farm.into_inner();
    ask.pending_queues.into_inner()
}

/// `f` over an operation's ask and the effect's record (the tests' way into the answers).
#[cfg(test)]
pub(crate) fn with_ask<R>(
    e: EffectRef<'_>,
    op: EeGfxEffect3DOp,
    f: impl FnOnce(&EeGfxEffectAsk, &mut EeGfxEffectRecord) -> R,
) -> R {
    e.with(|fx| {
        let ask = lend(e, fx, op, EffectArg::None, None);
        let res = f(&ask, &mut fx.record);
        restore(fx, ask);
        res
    })
}

/// One operation at `tick`; its draw list in the held graphics system (`system`: the queue pass's), else made
/// outside it and replayed under one lock ([`EeGfxRaster::effect`]).
fn call_at(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    op: EeGfxEffect3DOp,
    arg: EffectArg,
    tick: EeGfxEffectTick,
    system: Option<&mut System>,
    sim_world: &mut ee_sim::World,
) -> (i32, Option<Ge3DPoint>) {
    let result = e.try_with(|fx| {
        if op == EeGfxEffect3DOp::Queue && fx.head.references == 0 {
            return (REMOVE, None);
        }
        call_in(token, e, fx, op, arg, tick, system, sim_world)
    });
    // Queue traversal works on a copy of each region. A concurrent manager
    // update may already have retired an entry from that copy.
    if op == EeGfxEffect3DOp::Queue {
        result.unwrap_or((REMOVE, None))
    } else {
        result.expect("a live effect")
    }
}

/// [`call_at`] on the borrowed effect.
#[expect(clippy::too_many_arguments, reason = "an operation's inputs")]
fn call_in(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    fx: &mut Effect,
    op: EeGfxEffect3DOp,
    arg: EffectArg,
    tick: EeGfxEffectTick,
    system: Option<&mut System>,
    sim_world: &mut ee_sim::World,
) -> (i32, Option<Ge3DPoint>) {
    let w = e.world();
    let ask = lend(e, fx, op, arg, Some(tick));
    let (unit, graphic_effect, is_2d) = {
        let h = ask.head();
        (attached_unit(token, &h), h.graphic_effect, h.is_2d)
    };
    let g = facts_at(token, graphic_effect, unit, fx.record.kind, op, tick, sim_world);
    let res = if is_2d {
        let is_confirm = fx.record.kind == kind::CONFIRMATION;
        let mut h = host2d(&ask, unit, is_confirm, sim_world);
        drawn_by(w.raster, token.graphics, system, op.draws(), |l| {
            effect_2d::effect2d(op, &mut fx.record, &g, &mut h, l)
        })
    } else {
        let mut h = host3d(&ask, unit, sim_world);
        drawn_by(w.raster, token.graphics, system, op.draws(), |l| {
            effect_rising::effect3d(op, &mut fx.record, &g, &mut h, l)
        })
    };
    let impact_at = ask.impact_at.get();
    let pending = restore(fx, ask);
    if !pending.is_empty() {
        debug_assert_eq!(op, EeGfxEffect3DOp::Queue, "only the queue operation queues its effect");
        queue_snapshot(token, e, fx, g, pending, sim_world);
    }
    (res, impact_at)
}

/// `f`'s list in the held graphics system ([`EeGfxRaster::drawn_in`]), else in the table's locking way
/// ([`EeGfxRaster::effect`]).
fn drawn_by<T>(
    raster: &EeGfxRaster,
    graphics: &crate::gfx::raster::Graphics,
    system: Option<&mut System>,
    draws: bool,
    f: impl FnOnce(&mut DrawList<'_>) -> T,
) -> T {
    match system {
        Some(g) => raster.drawn_in(g, draws, f),
        None => raster.effect(graphics, draws, f),
    }
}

/// `Load` or `Save` of the kind's class after the base's (`base`: the 3D base's result).
fn file_op(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    op: EeGfxEffect3DOp,
    f: &EeGfxEffectFile,
    base: i32,
    version: SaveVersion,
    sim_world: &mut ee_sim::World,
) -> i32 {
    e.with(|fx| {
        let ask = lend(e, fx, op, EffectArg::None, None);
        let (unit, is_2d) = {
            let h = ask.head();
            (attached_unit(token, &h), h.is_2d)
        };
        let res = if is_2d {
            let is_confirm = fx.record.kind == kind::CONFIRMATION;
            let mut h = host2d(&ask, unit, is_confirm, sim_world);
            effect_2d::effect2d_file(op, &mut fx.record, &mut File(f), version, &mut h)
        } else {
            let mut h = host3d(&ask, unit, sim_world);
            effect_rising::effect3d_file(op, base, &mut fx.record, &mut File(f), version, &mut h)
        };
        restore(fx, ask);
        res
    })
}

impl EffectRef<'_> {
    /// `SetUp`.
    pub fn set_up(self, token: EffectScope<'_>, sim_world: &mut ee_sim::World) -> i32 {
        call_op(token, self, EeGfxEffect3DOp::SetUp, EffectArg::None, sim_world)
    }
}

// ---- the render queues

/// Complete immutable Pass-0 draw snapshot of a queued effect so Passes 1-3 never touch `World` or live tick-mutated
/// effect state (`record`, `parts`, or sub-record heap lists).
#[derive(Clone, Debug)]
struct QueuedEffect {
    /// The effect, holding the queue's reference until [`LiveEffects::clear_queues`].
    effect: EffectId,
    is_2d: bool,
    graphic_object: Option<Gobj>,
    unit_model: Option<Gobj>,
    volcano_model: EeGfxModel,
    plane_model: EeGfxModel,
    /// the record without the lists only the simulation reads (the damage controller's children, the storm's tiles
    /// and drops, the volcano's mesh)
    record: EeGfxEffectRecord,
    facts: EeGfxGraphicFacts,
    parts: Vec<(Part, Option<Gobj>)>,
    marching_grounds: Vec<EeGfx2DPoint>,
}

impl QueuedEffect {
    fn snapshot(
        token: EffectScope<'_>,
        e: EffectRef<'_>,
        fx: &mut Effect,
        facts: EeGfxGraphicFacts,
        sim_world: &ee_sim::World,
    ) -> Self {
        let record = draw_copy(&mut fx.record);
        let marching_grounds =
            if record.kind == kind::MARCHING_ICONS_SQUARE || record.kind == kind::MARCHING_ICONS_CIRCULAR {
                match record.marching.lists.as_ref() {
                    Some(lists) => {
                        let loc = record.marching.location;
                        let ground_fn = e.world().answers2d.ground_point;
                        lists
                            .shown
                            .iter()
                            .map(|offset| {
                                let at = Ge3DPoint { x: loc.x + offset.x, y: loc.y + offset.y, z: loc.z + offset.z };
                                ground_fn(sim_world, at)
                            })
                            .collect()
                    }
                    None => Vec::new(),
                }
            } else {
                Vec::new()
            };
        let h = &fx.head;
        Self {
            effect: e.id(),
            is_2d: h.is_2d,
            graphic_object: Gobj::of(token.session.graphics.active(), h.graphic_object),
            unit_model: Gobj::of(token.session.graphics.active(), h.unit_model),
            volcano_model: h.volcano_model,
            plane_model: h.model,
            record,
            facts,
            parts: fx.parts.iter().map(|p| (*p, Gobj::of(token.session.graphics.active(), p.object))).collect(),
            marching_grounds,
        }
    }
}

/// A copy of the record for the draws: without the lists only the simulation reads.
fn draw_copy(r: &mut EeGfxEffectRecord) -> EeGfxEffectRecord {
    let damaged = r.damaged.lists.take();
    let storm = r.storm.lists.take();
    let mesh = r.volcano.mesh.take();
    let particle = r.particle_view.take();
    let mut copy = r.clone();
    if let Some(view) = &particle {
        copy.particle = view.motion;
    }
    r.particle_view = particle;
    r.damaged.lists = damaged;
    r.storm.lists = storm;
    r.volcano.mesh = mesh;
    copy
}

/// One pass's render queue: the [`QueuedEffect`]s grouped under their texture (one batch each), the groups in the
/// order their texture was first queued and each group's effects in queue order.
#[derive(Debug, Default)]
pub(crate) struct RenderQueue {
    groups: Vec<(Option<AnimatedTextureId>, VecDeque<Arc<QueuedEffect>>)>,
}

impl RenderQueue {
    fn push(&mut self, texture: Option<AnimatedTextureId>, entry: Arc<QueuedEffect>) {
        match self.groups.iter_mut().find(|(t, _)| *t == texture) {
            Some((_, effects)) => effects.push_back(entry),
            None => self.groups.push((texture, VecDeque::from([entry]))),
        }
    }

    /// Every queued snapshot's effect, group by group.
    fn effects(&self) -> impl Iterator<Item = EffectId> + '_ {
        self.groups.iter().flat_map(|(_, d)| d.iter().map(|q| q.effect))
    }

    fn clear(&mut self) {
        self.groups.clear();
    }

    #[cfg(test)]
    fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

fn queue_snapshot(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    fx: &mut Effect,
    g: EeGfxGraphicFacts,
    pending: Vec<(u32, Option<AnimatedTextureId>)>,
    sim_world: &ee_sim::World,
) {
    let snapshot = QueuedEffect::snapshot(token, e, fx, g, sim_world);
    // A zero handle is intentional for effects without a model. A nonzero
    // handle that failed to resolve belongs to a retired catalog. Discard
    // that draw before acquiring any queue references.
    if (!fx.head.graphic_object.is_null() && snapshot.graphic_object.is_none())
        || (!fx.head.unit_model.is_null() && snapshot.unit_model.is_none())
        || snapshot.parts.iter().any(|(part, object)| !part.object.is_null() && object.is_none())
    {
        return;
    }
    fx.queued_draws += pending.len();
    let snapshot = Arc::new(snapshot);
    let mut queues = e.effects.queues.lock();
    for (index, texture) in pending {
        queues[index as usize].push(texture, Arc::clone(&snapshot));
    }
}

impl LiveEffects {
    /// Start a scene with empty queues. The previous scene has already released
    /// its effects. No simulation edit is needed to discard the snapshots.
    pub fn reset_queues(&self) {
        for queue in self.queues.lock().iter_mut() {
            queue.clear();
        }
    }

    /// Drop queued snapshots and release the effects they retained. Their retired
    /// models go back to the held graphics system (`system`) when there is one.
    pub fn clear_queues(&self, mut system: Option<&mut System>, sim_world: &mut ee_sim::World) {
        let queued: Vec<EffectId> = {
            let mut q = self.queues.lock();
            let all = q.iter().flat_map(RenderQueue::effects).collect();
            for m in q.iter_mut() {
                m.clear();
            }
            all
        };
        for id in queued {
            let e = self.at(id);
            let retired = e.with(|fx| {
                fx.queued_draws -= 1;
                fx.queued_draws == 0 && fx.head.references == 0
            });
            if retired {
                destroy_removed(e, system.as_deref_mut(), sim_world);
            }
        }
    }
}

/// `EERenderObject::QueueEffects`: the queues rebuilt from the effects of every map region under a visible tile row
/// (`rows`: each row's y and first and last x, in the mesh's order); an effect shown only to another player is
/// left out. Each queued entry holds its media until the next clear. All of it in the graphics system the caller
/// holds (`system`): the effects' lists and the retired effects' releases; nothing locks it.
pub fn queues_fill(system: &mut System, token: EffectScope<'_>, rows: &[[i32; 3]], sim_world: &mut ee_sim::World) {
    // the previous queues hold references until this pass clears them
    let live = &token.effects();
    live.clear_queues(Some(&mut *system), sim_world);
    let table = (token.effects().world().regions)(sim_world);
    let Some(size) = live.with_regions(table, |t| t.size as i64) else { return };
    let mut keyed: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    for &row in rows {
        let r = row.map(i64::from);
        let (y, first, last) = (r[0], r[1] / size, r[2] / size);
        let key = y / size;
        keyed.entry(key).and_modify(|v| *v = (v.0.min(first), v.1.max(last))).or_insert((first, last));
    }
    // All visibility decisions, timing facts and queued draw copies in
    // this pass observe the same viewer and clock, including after reentry.
    let frame = (token.effects().world().tick)(token, sim_world);
    for (&key, &(first, last)) in &keyed {
        for x in first..=last {
            let Some(effects) = live.with_regions(table, |t| t.region(x, key).map(|l| l.clone())).flatten() else {
                continue;
            };
            for id in effects {
                let e = live.at(id);
                if e.try_with(|fx| fx.record.local_only && fx.record.player != frame.viewer).unwrap_or(true) {
                    continue;
                }
                call_at(token, e, EeGfxEffect3DOp::Queue, EffectArg::None, frame, Some(&mut *system), sim_world);
            }
        }
    }
}

/// Pure snapshot-backed host for Passes 2-3 (`DrawPass2..DrawPass6`): never touches `World` or live tick-mutated
/// effect state.
struct DrawQueuedHost<'a> {
    queued: &'a QueuedEffect,
    world: &'a EeGfxEffectWorld,
    ground_cursor: usize,
}

impl crate::gfx::effect_2d::Effect2DHost for DrawQueuedHost<'_> {
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom> {
        unreachable!("snapshot drawing cannot advance simulation effects")
    }
    fn base_queue(&mut self, _r: &mut crate::gfx::effect_state::EeGfxEffectRecord) -> i32 {
        debug_assert!(false, "DrawPass2..6 invoked 2D base_queue");
        0
    }
    fn queue(&mut self, _: u32) {
        debug_assert!(false, "DrawPass2..6 invoked 2D queue");
    }
    fn load_media(&mut self) -> i32 {
        debug_assert!(false, "DrawPass2..6 invoked 2D load_media");
        0
    }
    fn frames(&mut self, index: u32) -> EeGfxFrames {
        self.queued.graphic_object.as_ref().map(|g| g.frames(index as usize)).unwrap_or_default()
    }
    fn move_to_point(&mut self, _r: &mut crate::gfx::effect_state::EeGfxEffectRecord, _: Ge3DPoint) {
        debug_assert!(false, "DrawPass2..6 invoked 2D move_to_point");
    }
    fn model(&mut self) -> EeGfxModel {
        self.queued.plane_model
    }
    fn selection_size(&mut self) -> f32 {
        debug_assert!(false, "DrawPass2..6 invoked 2D selection_size");
        0.0
    }
    fn confirm_enemy(&mut self) -> bool {
        debug_assert!(false, "DrawPass2..6 invoked 2D confirm_enemy");
        false
    }
    fn confirm_goal(&mut self, _: u32, _: [i32; 2]) -> crate::gfx::effect_confirm::EeGfxConfirmGoal {
        debug_assert!(false, "DrawPass2..6 invoked 2D confirm_goal");
        crate::gfx::effect_confirm::EeGfxConfirmGoal::default()
    }
    fn confirm_unit(&mut self) -> crate::gfx::effect_confirm::EeGfxConfirmUnit {
        debug_assert!(false, "DrawPass2..6 invoked 2D confirm_unit");
        crate::gfx::effect_confirm::EeGfxConfirmUnit::default()
    }
    fn unit_location(&mut self) -> GeTransformation {
        debug_assert!(false, "DrawPass2..6 invoked 2D unit_location");
        GeTransformation::IDENTITY
    }
    fn terrain_z(&mut self, _: f32, _: f32) -> f32 {
        debug_assert!(false, "DrawPass2..6 invoked 2D terrain_z");
        0.0
    }
    fn object_texture(&mut self, index: u32) -> EeGfxTexture {
        resolve_texture(self.queued.graphic_object.as_ref().and_then(|g| g.texture(index as usize)))
    }
    fn object_model(&mut self) -> EeGfxModel {
        EeGfxModel::loaded(self.queued.graphic_object.as_ref().and_then(|g| g.shared_model()))
    }
    fn draw_blood(&mut self) -> bool {
        (self.world.answers2d.effect_visibility)().blood
    }
    fn part_count(&mut self) -> u32 {
        self.queued.parts.len() as u32
    }
    fn part(&mut self, index: u32) -> EeGfx2DPart {
        let p = self.queued.parts[index as usize].0;
        EeGfx2DPart {
            position: p.position,
            tag: p.tag,
            frame: p.frame,
            draw_frame: p.draw_frame,
            time: p.time,
            done: p.done,
        }
    }
    fn part_frames(&mut self, index: u32) -> EeGfxFrames {
        self.queued.parts[index as usize].1.as_ref().map(|g| g.frames(0)).unwrap_or_default()
    }
    fn part_texture(&mut self, index: u32) -> EeGfxTexture {
        resolve_texture(self.queued.parts[index as usize].1.as_ref().and_then(|g| g.texture(0)))
    }
    fn ground_point(&mut self, _: Ge3DPoint) -> EeGfx2DPoint {
        let idx = self.ground_cursor;
        self.ground_cursor += 1;
        self.queued.marching_grounds.get(idx).copied().unwrap_or_default()
    }
}

impl crate::gfx::effect_rising::Effect3DHost for DrawQueuedHost<'_> {
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom> {
        unreachable!("snapshot drawing cannot advance simulation effects")
    }
    fn unit_position(&mut self) -> Ge3DPoint {
        debug_assert!(false, "DrawPass2..6 invoked 3D unit_position");
        Ge3DPoint::default()
    }
    fn model_height(&mut self) -> f32 {
        debug_assert!(false, "DrawPass2..6 invoked 3D model_height");
        0.0
    }
    fn move_to(&mut self, _r: &mut crate::gfx::effect_state::EeGfxEffectRecord, _: Ge3DPoint) {
        debug_assert!(false, "DrawPass2..6 invoked 3D move_to");
    }
    fn create_line(&mut self, _: &Ge3DPoint, _: &GeVector, _: u32) {
        debug_assert!(false, "DrawPass2..6 invoked 3D create_line");
    }
    fn base_queue(&mut self, _r: &mut crate::gfx::effect_state::EeGfxEffectRecord) -> i32 {
        debug_assert!(false, "DrawPass2..6 invoked 3D base_queue");
        0
    }
    fn queue(&mut self, _: u32) {
        debug_assert!(false, "DrawPass2..6 invoked 3D queue");
    }
    fn load_media(&mut self) -> i32 {
        debug_assert!(false, "DrawPass2..6 invoked 3D load_media");
        0
    }
    fn model(&mut self) -> EeGfxModel {
        EeGfxModel::loaded(self.queued.graphic_object.as_ref().and_then(|g| g.shared_model()))
    }
    fn texture(&mut self) -> EeGfxTexture {
        resolve_texture(self.queued.graphic_object.as_ref().and_then(|g| g.texture(0)))
    }
    fn texture_at(&mut self, index: u32) -> EeGfxTexture {
        resolve_texture(self.queued.graphic_object.as_ref().and_then(|g| g.texture(index as usize)))
    }
    fn follow_unit(&mut self, _: &mut EeGfxEffectRecord) {
        debug_assert!(false, "DrawPass2..6 invoked 3D follow_unit");
    }
    fn model_at(&mut self, index: u32) -> EeGfxModel {
        EeGfxModel::loaded(self.queued.graphic_object.as_ref().and_then(|g| g.model(index as usize)))
    }
    fn unit_model_at(&mut self, index: u32) -> EeGfxModel {
        EeGfxModel::loaded(self.queued.unit_model.as_ref().and_then(|g| g.model(index as usize)))
    }
    fn volcano_model(&mut self) -> EeGfxModel {
        self.queued.volcano_model
    }
    fn beam_start(&mut self) -> Ge3DPoint {
        debug_assert!(false, "DrawPass2..6 invoked 3D beam_start");
        Ge3DPoint::default()
    }
    fn beam_unit(&mut self) -> crate::gfx::effect_beam::EeGfxBeamUnit {
        debug_assert!(false, "DrawPass2..6 invoked 3D beam_unit");
        crate::gfx::effect_beam::EeGfxBeamUnit::default()
    }
    fn beam_hidden(&mut self) -> bool {
        debug_assert!(false, "DrawPass2..6 invoked 3D beam_hidden");
        false
    }
    fn place_linked(&mut self, _: &Ge3DPoint) {
        debug_assert!(false, "DrawPass2..6 invoked 3D place_linked");
    }
}

/// A graphic object's texture (the renderer's) as the draws take it.
fn resolve_texture(texture: Option<AnimatedTextureId>) -> EeGfxTexture {
    EeGfxTexture::loaded(texture)
}

fn draw_queued_effect(system: &mut System, queued: &QueuedEffect, op: EeGfxEffect3DOp, world: &EeGfxEffectWorld) {
    let mut record = queued.record.clone();
    let mut host = DrawQueuedHost { queued, world, ground_cursor: 0 };
    world.raster.drawn_in(system, op.draws(), |l| {
        if queued.is_2d {
            effect_2d::effect2d(op, &mut record, &queued.facts, &mut host, l);
        } else {
            effect_rising::effect3d(op, &mut record, &queued.facts, &mut host, l);
        }
    });
}

/// One pass's draws over its queue (2..6: queues 0..4), batched per texture but the units' overlays (pass 3), in the
/// graphics system the caller holds (nothing here locks it).
/// Draws purely from Pass 0's immutable [`QueuedEffect`] snapshots without touching `World` or live tick-mutated
/// effect records (the queued effects' references keep their media until [`LiveEffects::clear_queues`]).
pub fn queues_draw(system: &mut System, pass: u32) {
    let index = (pass - 2) as usize;
    let op = match pass {
        2 => EeGfxEffect3DOp::DrawPass2,
        3 => EeGfxEffect3DOp::DrawPass3,
        4 => EeGfxEffect3DOp::DrawPass4,
        5 => EeGfxEffect3DOp::DrawPass5,
        _ => EeGfxEffect3DOp::DrawPass6,
    };
    let effects = system.renderer().media().effects.clone();
    let entries: Vec<(Option<AnimatedTextureId>, Vec<Arc<QueuedEffect>>)> =
        effects.queues.lock()[index].groups.iter().map(|(t, d)| (*t, d.iter().cloned().collect())).collect();
    let world = effects.world();
    for (texture, queued_effects) in entries {
        if pass != 3 {
            let texture = resolve_texture(texture);
            system.renderer().effect_batches_mut().begin(texture);
        }
        for queued in &queued_effects {
            draw_queued_effect(system, queued, op, world);
        }
        if pass != 3 {
            crate::gfx::effect_batch::BatchRecorder::new(world.raster, system).flush_all();
        }
    }
}

#[cfg(test)]
#[path = "effect_obj_tests.rs"]
pub(crate) mod tests;
