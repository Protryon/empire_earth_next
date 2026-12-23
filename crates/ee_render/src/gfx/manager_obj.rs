//! The effect manager as a Rust object (`EEEffectManager`, ee/EEEffectManager.h: the C++ class is its shell, an
//! `FSRestorable` for the saves): its containers (`effect_store.rs`), the goal markers (`goal_markers.rs`), the
//! creation entry points (`effect_manager.rs`' plan, the constructor, the registration), the destruction queue,
//! `ClearEffects`, `RepairPointers`, `Load`, `Save`, `Update`, the unit swaps and the terrain changes over the
//! effects as Rust objects (`effect_obj.rs`), and the TEST ONLY captures of every update (EFMU, EFST).
//!
//! The constructors are `effect_ctor.rs`'; the goal markers' questions and the damage controller's tick facts are
//! the C++'s. No store borrow is held across an effect's call: a
//! step, a set-up or a load creates and destroys effects in between.

// the C longs' widths differ by platform (a cast to the same type on Windows)
#![allow(clippy::unnecessary_cast)]

use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_reads::{EffectScope, GraphicEffectId};
use crate::gfx::effect_state::SaveVersion;
use ee_sim::ids::{UnitHandle, UnitId};
use ee_sim::world::{game_hooks::EffectResources, WorldRead};
use parking_lot::Mutex;
use std::sync::Arc;

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};

use crate::gfx::effect_common::{EeGfxEffectFile, File};
use crate::gfx::effect_manager::{self, ManagerHost, StoreAccess};
use crate::gfx::effect_obj::{self as obj, EffectId, EffectLink, EffectRef};
use crate::gfx::effect_reads::EffectUnit;
use crate::gfx::effect_state::{self, EeGfxDamagedTick, EffectFile};
use crate::gfx::goal_markers::{EeGfxGoalMarkers, GoalQueries, MarkerType};
use ee_sim::world::effect_store::EffectEntry;
use ee_sim::world::effect_store::{self, EffectStore};

/// The capture's tags (ee/EESimCapture.h).
pub(crate) const fn tag(t: &[u8; 4]) -> u32 {
    t[0] as u32 | (t[1] as u32) << 8 | (t[2] as u32) << 16 | (t[3] as u32) << 24
}
pub(crate) const EFMU: u32 = tag(b"EFMU");
pub(crate) const EFST: u32 = tag(b"EFST");

/// The damage controller's tick facts hook.
pub type DamagedTick = fn(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    token: EffectScope<'_>,
    graphic_effect: Option<GraphicEffectId>,
    unit: Option<UnitId>,
    finished: bool,
    sim_world: &ee_sim::World,
) -> EeGfxDamagedTick;

/// What the manager asks the C++ besides the effects' world (`EEEffectHost.cpp`).
pub struct EeGfxManagerWorld {
    /// the damage controller's tick facts (the unit's damage points, health, cloak) from its graphic effect, its
    /// unit's retained generation and whether it finished
    pub damaged_tick: DamagedTick,
    /// the game's manager (`gEffectManager`'s Rust object; none between games)
    pub current: fn(&ee_sim::World) -> Option<std::sync::Arc<EeGfxEffectManager>>,
    /// the goal markers' questions (their effect calls are answered here)
    pub goals: &'static dyn GoalQueries,
    /// an `FSMemoryFile` as the effects' file (TEST ONLY: EFST and the sweep), its bytes, its rewind and its end
    pub memory_file: fn() -> EeGfxEffectFile,
    pub memory_file_data: fn(file: ee_base::fs::FileHandle) -> Vec<u8>,
    pub memory_file_rewind: fn(file: ee_base::fs::FileHandle),
    pub memory_file_free: fn(file: ee_base::fs::FileHandle),
    /// the save's version (`kSaveGameMajorVersion`, `kSaveGameMinorVersion`)
    pub save_version: SaveVersion,
}

/// An entry point's arguments (the manager's `Create*` methods): the graphic effect, the units, the points, the
/// transformation, the line, the tiles (x, y pairs) and the unit effect's flags.
#[derive(Clone, Copy, Debug)]
pub struct EeGfxEffectArgs<'a> {
    pub entry: EffectEntry,
    /// an `EEGraphicEffect*`
    pub graphic_effect: Option<GraphicEffectId>,
    /// the unit and, between units, the other one
    pub unit: Option<UnitHandle>,
    pub to_unit: Option<UnitHandle>,
    /// the point, and between points or from a unit, the end
    pub at: Ge3DPoint,
    pub to: Ge3DPoint,
    pub transformation: GeTransformation,
    pub line: Ge3DLine,
    pub tiles: &'a [[i32; 2]],
    /// `CreateUnitEffect`'s: the light glow keeps its unit, the emitter's tag point, the confirmation's goal queue
    /// (and `CreateEffect`'s goal queue)
    pub keeps_unit: bool,
    pub tag_point: i32,
    pub goal_index: u32,
}

impl Default for EeGfxEffectArgs<'_> {
    fn default() -> Self {
        EeGfxEffectArgs {
            entry: EffectEntry::Unit,
            graphic_effect: None,
            unit: None,
            to_unit: None,
            at: Ge3DPoint::default(),
            to: Ge3DPoint::default(),
            transformation: GeTransformation::IDENTITY,
            line: Ge3DLine::default(),
            tiles: &[],
            keeps_unit: false,
            tag_point: 0,
            goal_index: 0,
        }
    }
}

/// The manager: its containers (the effects by handle, the list, the destruction queue, the last handle) and the
/// current player's goal markers. Effects create and destroy effects while the manager runs them (a step's linked
/// effects, the markers' lines), so the containers are locked only between effect calls.
pub struct EeGfxEffectManager {
    pub(super) graphics: std::sync::Arc<crate::gfx::raster::Graphics>,
    units: &'static obj::SharedOwner,
    session: Arc<EffectResources>,
    containers: Mutex<Containers>,
}

struct Containers {
    store: EffectStore,
    /// none while they are updated: their update calls the game and the manager
    goals: Option<EeGfxGoalMarkers>,
}

struct Store<'m>(&'m EeGfxEffectManager);

impl StoreAccess for Store<'_> {
    fn with<R>(&mut self, f: impl FnOnce(&mut EffectStore) -> R) -> R {
        // this borrow ends before any effect's call
        f(&mut self.0.containers.lock().store)
    }
}

/// The effects as the manager calls them (the file and the save's versions for `Load` and `Save`).
struct Objects<'a> {
    token: EffectScope<'a>,
    m: &'a EeGfxEffectManager,
    file: Option<&'a EeGfxEffectFile>,
    version: SaveVersion,
}

impl<'a> Objects<'a> {
    fn of(token: EffectScope<'a>, m: &'a EeGfxEffectManager) -> Self {
        Objects { token, m, file: None, version: SaveVersion::default() }
    }
}

impl ManagerHost for Objects<'_> {
    fn kind(&mut self, e: effect_store::EffectKey) -> EffectKind {
        self.m.record(e, |r| r.kind)
    }
    fn handle(&mut self, e: effect_store::EffectKey) -> u32 {
        self.m.record(e, |r| r.handle)
    }
    fn loaded_registration(&mut self, e: effect_store::EffectKey) -> (u32, Option<effect_store::tracer::Projectile>) {
        use effect_store::tracer::{ProjectileClock, ShotFlight};
        self.m.live(e).with(|fx| {
            let r = &fx.record;
            let clock = ProjectileClock::admit(
                r.kind.graphic(),
                ShotFlight { position: r.shot.position, speed: r.shot.speed },
                &r.tracer,
                &self.token.session.graphic_effects,
                fx.head.graphic_effect,
            );
            let projectile = clock.map(|clock| {
                let t = r.transformation;
                clock.bind(fx.head.unit.id(), fx.head.target.id()).with_impact(
                    self.token.graphic(fx.head.graphic_effect).linked(0),
                    r.shot.path,
                    Ge3DPoint { x: t.x(), y: t.y(), z: t.z() },
                    r.tracer.target_point,
                )
            });
            (r.handle, projectile)
        })
    }
    fn set_handle(&mut self, e: effect_store::EffectKey, handle: u32) {
        self.m.record(e, |r| r.handle = handle)
    }
    fn saved(&mut self, e: effect_store::EffectKey) -> bool {
        self.m.record(e, |r| r.saved)
    }
    fn set_saved(&mut self, e: effect_store::EffectKey, saved: bool) {
        self.m.record(e, |r| r.saved = saved)
    }
    fn reference(&mut self, e: effect_store::EffectKey) {
        self.m.live(e).reference()
    }
    fn release(&mut self, e: effect_store::EffectKey, sim_world: &mut ee_sim::World) {
        self.m.live(e).release(sim_world)
    }
    fn set_up(&mut self, e: effect_store::EffectKey, sim_world: &mut ee_sim::World) -> i32 {
        self.m.live(e).set_up(self.token, sim_world)
    }
    fn step(
        &mut self,
        e: effect_store::EffectKey,
        tick: effect_store::EffectTick,
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        step(self.token, self.m.live(e), tick, sim_world)
    }
    fn repair(&mut self, e: effect_store::EffectKey, sim_world: &mut ee_sim::World) -> i32 {
        let result = self.m.live(e).repair(self.token, sim_world);
        if result == 0 {
            self.m.refresh_attachment(self.m.live(e));
        }
        result
    }
    fn above_detail(&mut self, e: effect_store::EffectKey) -> bool {
        let g = self.token.graphic(self.m.live(e).with(|fx| fx.head.graphic_effect));
        // (unsigned long)mDetailLevel > gEffectDetail
        let fields = g.fields();
        !ee_sim::world::graphic_effects::GraphicKind(fields.mKind).is_area_icon()
            && fields.mDetailLevel as u32 > self.token.session.graphic_effects.detail()
    }
    fn new_loaded(&mut self, kind: EffectKind, sim_world: &ee_sim::World) -> effect_store::EffectKey {
        EffectRef::new_loaded((self.token.effects().world().regions)(sim_world), self.m.units, &self.m.graphics, kind)
            .map_or(0, |e| e.id().key())
    }
    fn load<F: EffectFile>(&mut self, e: effect_store::EffectKey, _file: &mut F, sim_world: &mut ee_sim::World) -> i32 {
        // the manager's own file (the one `file` wraps)
        let file = self.file.expect("the manager's file");
        self.m.live(e).load(self.token, file, self.version, sim_world)
    }
    fn save<F: EffectFile>(&mut self, e: effect_store::EffectKey, _file: &mut F, sim_world: &mut ee_sim::World) -> i32 {
        let file = self.file.expect("the manager's file");
        self.m.live(e).save(self.token, file, self.version, sim_world)
    }
    fn goals_update(&mut self, sim_world: &mut ee_sim::World) {
        let mut goals = self.m.containers.lock().goals.take().expect("one update of the goal markers at a time");
        goals.update_in(self.token, self.token.effects().manager_world().goals, sim_world);
        self.m.containers.lock().goals = Some(goals);
    }
    fn goals_load<F: EffectFile>(&mut self, _file: &mut F) -> i32 {
        0
    }
    fn goals_repair(&mut self) -> i32 {
        0
    }
}

impl<'a> EffectRef<'a> {
    /// A load-time effect of a saved kind (the original's Load switch: `effect_kinds.rs`; none for a kind without
    /// one).
    pub fn new_loaded(
        regions: Option<obj::EffectRegionsId>,
        units: &'static obj::SharedOwner,
        graphics: &'a std::sync::Arc<crate::gfx::raster::Graphics>,
        kind: EffectKind,
    ) -> Option<Self> {
        if !kind.loadable() {
            return None;
        }
        let e = EffectRef::new(regions, units, graphics);
        e.begin(kind);
        Some(e)
    }
}

// ---- the damage controller's step (its children through the game's manager)

struct DamageChildren<'a> {
    world: &'a mut ee_sim::World,
    token: EffectScope<'a>,
    /// the controller's unit and graphic effect
    unit: Option<UnitHandle>,
    graphic_effect: Option<GraphicEffectId>,
}

impl crate::gfx::effect_state::DamagedHost for DamageChildren<'_> {
    fn create(&mut self, secondary: bool, index: u32) -> u32 {
        let (unit, g) = (self.unit, self.token.graphic(self.graphic_effect));
        let args = EeGfxEffectArgs {
            entry: EffectEntry::Unit,
            graphic_effect: g.linked(if secondary { 1 } else { 0 }),
            unit,
            tag_point: index as i32,
            ..EeGfxEffectArgs::default()
        };
        current(self.token, self.world).and_then(|m| m.create_in(self.token, &args, None, self.world).1).unwrap_or(0)
    }
    fn destroy(&mut self, handle: u32) {
        if let Some(m) = current(self.token, self.world) {
            m.destroy(handle);
        }
    }
}

/// `Step`: the damage controller's (one child per damage tag point, more as the health drops; 7 when it ends), the
/// others' by their class.
fn step(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    tick: effect_store::EffectTick,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let (kind, units, unit, graphic_effect, finished) = e.with(|fx| {
        (fx.record.kind, obj::units_of(fx), fx.head.unit, fx.head.graphic_effect, fx.record.damaged.finished)
    });
    if kind != obj::kind::DAMAGED {
        let (result, impact_at) = obj::step_at(token, e, tick, sim_world);
        if let Some((impact, at)) = tick.linked_impact.zip(impact_at) {
            let placed = obj::place(token, Some(impact.graphic), at, sim_world);
            // A retiring projectile always reports REMOVE, including
            // when the linked effect fails to load.
            if result == 0 {
                return placed;
            }
        }
        return result;
    }
    let tick =
        (token.effects().manager_world().damaged_tick)(units, token, graphic_effect, unit.id(), finished, sim_world);
    let mut host = DamageChildren { world: sim_world, token, unit: unit.handle(), graphic_effect };
    // the children are other effects: the controller stays borrowed for its step
    e.with(|fx| crate::gfx::effect_common::damaged_step(&mut fx.record, &tick, &mut host))
}

// ---- the goal markers' effects

/// The game's manager (none between games).
pub(crate) fn current(token: EffectScope<'_>, world: &ee_sim::World) -> Option<std::sync::Arc<EeGfxEffectManager>> {
    (token.effects().manager_world().current)(world)
}

/// `f` on the effect under `handle` on the game's manager.
fn with_current(handle: u32, token: EffectScope<'_>, world: &ee_sim::World, f: impl FnOnce(EffectRef<'_>)) {
    let Some(m) = current(token, world) else { return };
    if let Some(id) = m.find(handle) {
        f(m.effect(id));
    }
}

/// The graphic effects of the markers (ee/EEGraphicEffect.h): the basic marching line, the waypoint indicator and
/// the rally flags of a building, a fighter, a bomber, an atomic bomber and a paratrooper.
const GOAL_EFFECTS: [u32; 7] = [0x60, 0x62, 0xd2, 0xd4, 0xd5, 0xd6, 0xf5];

/// `EEGraphicalGoal`'s constructor: type 0 a marching line, 1 a waypoint icon, 2..6 the rally flags, at the origin,
/// shown only to `player` and not saved; its handle (0: none).
pub(super) fn goal_create(
    token: EffectScope<'_>,
    marker: MarkerType,
    player: u32,
    sim_world: &mut ee_sim::World,
) -> u32 {
    let Some(m) = current(token, sim_world) else { return 0 };
    let mut handle = 0u32;
    if let Some(&effect) = GOAL_EFFECTS.get(marker.index()) {
        let g = token.session.graphic_effects.id(effect);
        let entry = if marker == MarkerType::LINE { EffectEntry::Between } else { EffectEntry::Placed };
        let args = EeGfxEffectArgs { entry, graphic_effect: g, ..EeGfxEffectArgs::default() };
        if let (_, Some(made)) = m.create_in(token, &args, None, sim_world) {
            handle = made;
        }
    }
    if let Some(e) = m.find(handle) {
        m.effect(e).set_local_to(player as i32);
    }
    handle
}

pub(super) fn goal_destroy(token: EffectScope<'_>, world: &ee_sim::World, handle: u32) {
    if let Some(m) = current(token, world) {
        m.destroy(handle);
    }
}

/// A line's effect to its ends (`SetFrom`, `SetTo`), its transformation at `from` (`MoveToTransformation`).
pub(super) fn goal_move_line(
    token: EffectScope<'_>,
    world: &ee_sim::World,
    handle: u32,
    from: &Ge3DPoint,
    to: &Ge3DPoint,
) {
    with_current(handle, token, world, |e| {
        let (from, to) = (*from, *to);
        e.set_end(false, from);
        e.set_end(true, to);
        let mut t = GeTransformation::IDENTITY;
        t.m[0][3] = from.x;
        t.m[1][3] = from.y;
        t.m[2][3] = from.z;
        e.set_transformation(t);
    });
}

pub(super) fn goal_move_icon(token: EffectScope<'_>, world: &ee_sim::World, handle: u32, to: &Ge3DPoint) {
    with_current(handle, token, world, |e| e.set_location(*to));
}

// ---- the manager's interface

impl EeGfxEffectManager {
    /// A new manager: no effects, no queued destructions, no markers (`EEEffectManager`'s constructor).
    pub fn new(
        units: &'static obj::SharedOwner,
        graphics: std::sync::Arc<crate::gfx::raster::Graphics>,
        session: Arc<EffectResources>,
    ) -> EeGfxEffectManager {
        EeGfxEffectManager {
            graphics,
            units,
            session,
            containers: Mutex::new(Containers { store: EffectStore::new(), goals: Some(EeGfxGoalMarkers::new()) }),
        }
    }

    /// Publish the loaded counter only after retiring the old manager.
    /// Loading and discarding a staged save leaves the live counter alone.
    pub fn activate(&self) {
        self.containers.lock().store.activate(&self.session.effect_handles);
    }

    /// Copy the visual identity before any callback can alter the store.
    /// A caller retaining it across updates must first acquire a reference.
    pub fn visual(&self, handle: u32) -> Option<EffectLink> {
        Some(EffectLink::new(&self.graphics.media().effects, self.find(handle)?))
    }

    /// The effect `id` names among the manager's.
    pub fn effect(&self, id: EffectId) -> EffectRef<'_> {
        self.graphics.media().effects.at(id)
    }

    /// The effect under a store key.
    fn live(&self, e: effect_store::EffectKey) -> EffectRef<'_> {
        self.effect(EffectId::from_key(e).expect("an effect's store key"))
    }

    /// `f` over a live effect's record.
    fn record<R>(&self, e: effect_store::EffectKey, f: impl FnOnce(&mut effect_state::EeGfxEffectRecord) -> R) -> R {
        obj::with_record(self.live(e), f).expect("a live effect")
    }

    /// A game action's target marker; its handle (none: none made).
    pub fn target_marker(
        &self,
        world: &WorldRead,
        unit: Option<UnitHandle>,
        at: Ge3DPoint,
        index: u32,
        sim_world: &mut ee_sim::World,
    ) -> Option<u32> {
        let resources = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &resources };
        let args = EeGfxEffectArgs {
            entry: EffectEntry::UnitToPoint,
            graphic_effect: resources.graphic_effects.id(index),
            unit,
            at,
            transformation: GeTransformation { m: [[0.; 4]; 4] },
            ..Default::default()
        };
        self.create_in(token, &args, None, sim_world).1
    }

    /// The kind of the effect under `handle`.
    pub fn kind(&self, handle: u32) -> Option<EffectKind> {
        obj::with_record(self.effect(self.find(handle)?), |r| r.kind)
    }

    /// The fire under `handle` ends at its next step (none there: nothing).
    pub fn finish_damaged(&self, handle: u32) {
        if let Some(id) = self.find(handle) {
            obj::with_record(self.effect(id), |r| r.damaged.finished = true);
        }
    }

    /// The effect under `handle` shown only to `player` and left out of the saves (none there: nothing).
    pub fn set_local(&self, handle: u32, player: i32) {
        if let Some(id) = self.find(handle) {
            self.effect(id).set_local_to(player);
        }
    }

    /// The effects manager retains the environment across editor resets
    /// so the replacement weather manager uses the same catalog.
    pub fn environment(&self) -> Arc<ee_sim::world::environment::Environment> {
        Arc::clone(&self.session.environment)
    }

    /// The effects' units.
    pub(super) fn units(&self) -> &'static obj::SharedOwner {
        self.units
    }

    /// The session the manager's effects read.
    pub(super) fn session(&self) -> Arc<EffectResources> {
        Arc::clone(&self.session)
    }

    /// The destructor: every effect released (`ClearEffects`), then the markers (each marker's effect destroyed
    /// through the game's manager), then the containers.
    pub fn free(self, world: &WorldRead, sim_world: &mut ee_sim::World) {
        self.clear(world, sim_world);
        let session = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &session };
        let goals = self.containers.lock().goals.take();
        if let Some(mut goals) = goals {
            goals.clear_in(token, token.effects().manager_world().goals, sim_world);
        }
    }

    /// The detail test and the living units an entry point's kind needs, then the effect made, set up and
    /// registered under a new handle; the plan's result or the set-up's, and the handle (`reserved`: the one the
    /// simulation chose).
    pub(crate) fn create_in(
        &self,
        token: EffectScope<'_>,
        args: &EeGfxEffectArgs,
        reserved: Option<u32>,
        sim_world: &mut ee_sim::World,
    ) -> (i32, Option<u32>) {
        let g = token.graphic(args.graphic_effect).fields();
        let kind = ee_sim::world::graphic_effects::GraphicKind(g.mKind as i32);
        let detail_ok = (args.entry == EffectEntry::Unit && kind.is_area_icon())
            || g.mDetailLevel as u32 <= token.session.graphic_effects.detail();
        use crate::gfx::effect_ctor::{self, Geometry};
        use ee_sim::world::UnitView;
        let (plan, geometry) = if !detail_ok
            || !matches!(args.entry, EffectEntry::Unit | EffectEntry::UnitToPoint | EffectEntry::BetweenUnits)
        {
            (effect_store::plan(args.entry, kind, detail_ok, false, false), Geometry::Direct)
        } else {
            EffectUnit { token, handle: args.unit, id: None }.with_views(sim_world, |views| {
                let world = views.world;
                let from = views.source();
                let to = UnitView::from_world_handle(world, UnitHandle::opt_u64(args.to_unit));
                let plan = effect_store::unit_plan(args.entry, kind, detail_ok, from.as_ref(), to.as_ref());
                let geometry = if plan.create {
                    effect_ctor::geometry(world, args.entry, &g, from.as_ref(), to.as_ref())
                } else {
                    Geometry::Direct
                };
                (plan, geometry)
            })
        };
        if !plan.create {
            return (plan.result, None);
        }
        self.register(token, args, &g, geometry, plan.saved, reserved, sim_world)
    }

    /// The issuing world already checked the source and requested an icon.
    /// Never resolve a recycled address as the original unit.
    pub(crate) fn create_icon(
        &self,
        token: EffectScope<'_>,
        icon: ee_sim::world::effects::AreaIcon,
        sim_world: &mut ee_sim::World,
    ) {
        let unit = EffectUnit { token, handle: UnitHandle::from_u64(icon.unit), id: Some(icon.source) };
        if !unit.with_views(sim_world, |views| views.source().and_then(|u| u.unit_id()) == Some(icon.source)) {
            return;
        }
        let args =
            EeGfxEffectArgs { unit: unit.handle, graphic_effect: Some(icon.graphic_effect), ..Default::default() };
        let fields = token.graphic(args.graphic_effect).fields();
        if fields.mKind != icon.kind.0 || !icon.kind.is_area_icon() {
            return;
        }
        self.register(
            token,
            &args,
            &fields,
            crate::gfx::effect_ctor::Geometry::Direct,
            true,
            icon.reserved.map(|h| h.0),
            sim_world,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn register(
        &self,
        token: EffectScope<'_>,
        args: &EeGfxEffectArgs,
        g: &ee_data::tables::EeDataGraphicEffectFields,
        geometry: crate::gfx::effect_ctor::Geometry,
        saved: bool,
        reserved: Option<u32>,
        sim_world: &mut ee_sim::World,
    ) -> (i32, Option<u32>) {
        let (e, projectile) = crate::gfx::effect_ctor::construct(self.units, token, args, g, geometry, sim_world);
        let result = effect_manager::create(
            &mut Store(self),
            &mut Objects::of(token, self),
            e.id().key(),
            saved,
            reserved,
            projectile,
            sim_world,
        );
        if ee_sim::world::graphic_effects::GraphicKind(g.mKind).is_area_icon() {
            self.refresh_attachment(e);
        }
        result
    }

    /// An entry point (`CreateUnitEffect` .. `CreateWeatherEffect`): its result and the new effect's handle
    /// (`reserved`: the one the simulation chose).
    pub fn create(
        &self,
        world: &WorldRead,
        args: &EeGfxEffectArgs,
        reserved: Option<ee_sim::world::effects::EffectHandle>,
        sim_world: &mut ee_sim::World,
    ) -> (i32, Option<u32>) {
        let session = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &session };
        self.create_in(token, args, reserved.map(|h| h.0), sim_world)
    }

    /// `GetEffect`: the effect under the handle.
    pub fn find(&self, handle: u32) -> Option<EffectId> {
        if handle == 0 {
            return None;
        }
        EffectId::from_key(self.containers.lock().store.find(handle))
    }

    /// `DestroyEffect`: the handle queued for the next update.
    pub fn destroy(&self, handle: u32) {
        self.containers.lock().store.queue_destroy(handle)
    }

    /// The effect list's first effect (newest first).
    pub fn first(&self) -> Option<EffectId> {
        EffectId::from_key(self.containers.lock().store.head())
    }

    /// The effect after `e` in the list.
    pub fn next(&self, e: EffectId) -> Option<EffectId> {
        EffectId::from_key(self.containers.lock().store.next(e.key()))
    }

    /// The index's size, or the destruction queue's.
    pub fn count(&self, destroyed: bool) -> u32 {
        let store = &self.containers.lock().store;
        (if destroyed { store.destroyed_len() } else { store.count() }) as u32
    }

    /// `ClearEffects`: every effect, in handle order, released, removed and unindexed.
    pub fn clear(&self, world: &WorldRead, sim_world: &mut ee_sim::World) {
        let session = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &session };
        effect_manager::clear(&mut Store(self), &mut Objects::of(token, self), sim_world)
    }

    /// `RepairPointers`: each effect's, dropping those whose unit is gone or that are above the detail setting;
    /// the first other error.
    pub fn repair(&self, world: &WorldRead, sim_world: &mut ee_sim::World) -> i32 {
        let session = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &session };
        effect_manager::repair(&mut Store(self), &mut Objects::of(token, self), sim_world)
    }

    /// `Load`: the handle counter, each effect by kind, the markers, the destruction queue; the first read error.
    pub fn load(
        &self,
        world: &WorldRead,
        file: &EeGfxEffectFile,
        version: SaveVersion,
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        let session = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &session };
        let mut f = File(file);
        effect_manager::load(
            &mut Store(self),
            &mut Objects { token, m: self, file: Some(file), version },
            &mut f,
            version,
            sim_world,
        )
    }

    /// `Save`: the handle counter, the saved effects (kind, then data), the destruction queue.
    pub fn save(
        &self,
        world: &WorldRead,
        file: &EeGfxEffectFile,
        version: SaveVersion,
        missing_storms: Vec<super::effect_storm::ArchivedStorm>,
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        let session = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &session };
        let mut f = File(file);
        effect_manager::save(
            &mut Store(self),
            &mut Objects { token, m: self, file: Some(file), version },
            &mut f,
            missing_storms,
            sim_world,
        )
    }

    /// `Update`: the goal markers, the queued destructions, every effect's step (removing those that finish),
    /// then the TEST ONLY captures (EFMU, EFST).
    pub fn update(&self, world: &WorldRead, tick: effect_store::EffectTick, sim_world: &mut ee_sim::World) {
        let session = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &session };
        effect_manager::update(self.units, &mut Store(self), &mut Objects::of(token, self), tick, sim_world);
        self.capture_manager(&session.recording);
        self.capture_states(token, sim_world);
    }

    fn refresh_attachment(&self, effect: EffectRef<'_>) {
        let (kind, handle, attachment, target) =
            effect.with(|fx| (fx.record.kind, fx.record.handle, fx.head.unit.id(), fx.head.target.id()));
        let store = &mut self.containers.lock().store;
        if ee_sim::world::graphic_effects::GraphicKind(kind.0).is_area_icon() {
            store.bind_icon(effect.id().key(), handle, attachment);
        } else {
            store.rebind_projectile(effect.id().key(), attachment, target);
        }
    }

    /// `ReplaceUnit`: every effect on `old` moves to `new`.
    pub fn replace_unit(&self, old: UnitHandle, new: UnitHandle, sim_world: &mut ee_sim::World) {
        let mut e = self.first();
        while let Some(id) = e {
            let effect = self.effect(id);
            effect.replace_unit(old, new, sim_world);
            self.refresh_attachment(effect);
            e = self.next(id);
        }
    }

    /// `ElevationChanged`: every effect told that the terrain changed in the rectangle (the next one taken first).
    pub fn elevation_changed(
        &self,
        world: &WorldRead,
        left: i64,
        top: i64,
        right: i64,
        bottom: i64,
        sim_world: &mut ee_sim::World,
    ) {
        let session = self.session();
        let token = EffectScope { graphics: &self.graphics, world, session: &session };
        let mut e = self.first();
        while let Some(id) = e {
            e = self.next(id);
            self.effect(id).elevation_changed(token, left, top, right, bottom, sim_world);
        }
    }

    /// EFMU: the manager's state after every Update, folded (`ffi_mesh.rs`' capture words).
    fn capture_manager(&self, recording: &ee_sim::app::capture::Recording) {
        if !recording.active() {
            return;
        }
        let words = crate::gfx::ffi_mesh::capture_words(&self.containers.lock().store, &|e| {
            self.record(e, |r| (r.kind.0 as u32, r.handle))
        });
        recording.commit(EFMU, &capture_payload(&words, &[]));
    }

    /// EFST: every effect's state after every Update: the effects' random seed, then per effect of the index in
    /// handle order its handle, kind, player, local-only and saved flags and a saved effect's own Save bytes,
    /// folded into the count, the length and an FNV-1a 64.
    fn capture_states(&self, token: EffectScope<'_>, sim_world: &mut ee_sim::World) {
        let w = token.effects().manager_world();
        let recording = &token.session.recording;
        if !recording.active() {
            return;
        }
        let file = (w.memory_file)();
        let mut f = File(&file);
        let mut count = 0u32;
        let mut cursor = 0u64;
        loop {
            let Some((handle, e)) = self.containers.lock().store.at_or_after(cursor) else { break };
            cursor = u64::from(handle) + 1;
            let (kind, player, local_only, saved) = self.record(e, |r| (r.kind, r.player, r.local_only, r.saved));
            f.write_u32(handle);
            f.write_i32(kind.0);
            f.write_i32(player);
            f.write_bool(local_only);
            f.write_bool(saved);
            if saved {
                self.live(e).save(token, &file, w.save_version, sim_world);
            }
            count += 1;
        }
        let bytes = memory_bytes(w, &file);
        (w.memory_file_free)(file.context);
        let hash = fnv(FNV_START, &bytes);
        let words =
            [token.session.effect_random.random_seed(), count, bytes.len() as u32, hash as u32, (hash >> 32) as u32];
        recording.commit(EFST, &capture_payload(&words, &[]));
    }
}

impl EffectRef<'_> {
    /// `EEEffect::SetLocalTo(player)`: the effect shown only to `player` and left out of the saves (gone: nothing).
    fn set_local_to(self, player: i32) {
        obj::with_record(self, |state| {
            state.saved = false;
            state.local_only = true;
            state.player = player;
        });
    }
}

// ---- TEST ONLY: the captures (tools/sim_capture.py EFMU, EFST)

/// Effects write little-endian words followed by the unmodified saved bytes.
pub(super) fn capture_payload(words: &[u32], bytes: &[u8]) -> Vec<u8> {
    let mut data: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    data.extend_from_slice(bytes);
    data
}

/// FNV-1a 64 of `data` from `hash`.
pub(crate) fn fnv(mut hash: u64, data: &[u8]) -> u64 {
    for &b in data {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub(crate) const FNV_START: u64 = 0xcbf29ce484222325;

/// A memory file's bytes (TEST ONLY).
pub(crate) fn memory_bytes(w: &EeGfxManagerWorld, f: &EeGfxEffectFile) -> Vec<u8> {
    (w.memory_file_data)(f.context)
}

/// The game's manager's entry point (the effects' own creations: the linked effects); its result.
pub(crate) fn create_current(token: EffectScope<'_>, args: &EeGfxEffectArgs, sim_world: &mut ee_sim::World) -> i32 {
    current(token, sim_world).map_or(0, |m| m.create_in(token, args, None, sim_world).0)
}

#[cfg(test)]
#[path = "manager_obj_tests.rs"]
pub(crate) mod tests;
