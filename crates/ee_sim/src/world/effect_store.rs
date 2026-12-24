//! Effect creation rules, saved handles, update order and destruction queue.
//! The manager steps newest first and saves in handle order. The order of
//! these operations affects both random draws and the lifetime of held units.
//! A host supplies nonzero keys for its records. No key is dereferenced here.

pub mod damage;
pub mod emitter;
pub mod launch;
pub mod lifetime;
#[cfg(not(test))]
pub(crate) mod offline;
pub mod particle;
pub mod plume;
pub mod projectile;
pub mod smoke;
pub mod tracer;
pub mod wall;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::hash::{BuildHasherDefault, Hash};
use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

use super::effects::EFFECT_NOT_MADE;
use super::graphic_effects::GraphicKind;
use super::handle_map::HandleHasher;
/// `kEffect3DMultiEffect`: created unsaved.

/// The manager's creation entry points (the effects' constructors differ by entry).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectEntry {
    /// `CreateUnitEffect`: on a unit
    Unit = 0,
    /// `CreateEffectBetweenUnits`: from a unit to a unit
    BetweenUnits = 1,
    /// `CreateEffect`: from a unit to a point
    UnitToPoint = 2,
    /// `CreatePlacedEffect`: at a point
    Placed = 3,
    /// `CreateTransformationEffect`: at a transformation
    Transformation = 4,
    /// `CreateLineEffect`: along a line
    Line = 5,
    /// `CreateEffectBetween`: between two points
    Between = 6,
    /// `CreateWeatherEffect`: over tiles
    Weather = 7,
}

/// What an entry point does for a kind: create the effect (saved or not), or return `result`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectPlan {
    pub create: bool,
    pub saved: bool,
    pub result: i32,
}

/// The units a kind needs to be created by an entry point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    Nothing,
    /// a living (complex) first unit
    From,
    /// both units living
    Both,
}

/// The kinds an entry point creates and the units each needs (None: the entry's default).
fn needs(entry: EffectEntry, kind: GraphicKind) -> Option<Needs> {
    use EffectEntry::*;
    use Needs::*;
    match entry {
        Unit => match kind {
            GraphicKind::EXPLOSION
            | GraphicKind::FIRE
            | GraphicKind::IMPACT
            | GraphicKind::IMPACT_BLOOD
            | GraphicKind::EXHAUST_TRAIL
            | GraphicKind::FIRE_TRAIL
            | GraphicKind::LIGHT_GLOW
            | GraphicKind::LIGHTNING
            | GraphicKind::ICON
            | GraphicKind::NUCLEAR_EXPLOSION
            | GraphicKind::PARTICLE_2D
            | GraphicKind::CONFIRMATION
            | GraphicKind::TELEPORT
            | GraphicKind::DAMAGED
            | GraphicKind::MULTI_EFFECT
            | GraphicKind::EMITTER
            | GraphicKind::TIME_WARP => Some(Nothing),
            GraphicKind::MUZZLE_FLASH
            | GraphicKind::SHOCKWAVE
            | GraphicKind::PLASMA_PULSE
            | GraphicKind::CIRCULAR_ICONS
            | GraphicKind::SQUARE_ICONS
            | GraphicKind::BLAST_WAVE
            | GraphicKind::ADDITIVE_PASS
            | GraphicKind::HURRICANE
            | GraphicKind::DISEASE
            | GraphicKind::DESTRUCTION_SMOKE
            | GraphicKind::FARM
            | GraphicKind::ENERGY_WALL
            | GraphicKind::PULSE_WAVE
            | GraphicKind::DAMAGE_SMOKE
            | GraphicKind::SMOKE_GENERATOR
            | GraphicKind::DAMAGE_VENT
            | GraphicKind::VIRUS
            | GraphicKind::ENERGY_WAVE
            | GraphicKind::SCREEN_FLASH
            | GraphicKind::SHIELD => Some(From),
            _ => None,
        },
        BetweenUnits => match kind {
            GraphicKind::SMOKE_MUZZLE_BLAST
            | GraphicKind::TRACERS
            | GraphicKind::PROJECTILE_2D
            | GraphicKind::TRACER_BEAM => Some(Both),
            GraphicKind::WINTER_BREATH => Some(From),
            GraphicKind::SHELLS => Some(Nothing),
            _ => None,
        },
        UnitToPoint => match kind {
            GraphicKind::SMOKE_MUZZLE_BLAST
            | GraphicKind::PROJECTILE_2D
            | GraphicKind::CITIZEN_BEAM
            | GraphicKind::TRACER_BEAM
            | GraphicKind::PULSE_CANNON_BALL => Some(From),
            GraphicKind::CONFIRMATION => Some(Nothing),
            _ => None,
        },
        Placed => match kind {
            GraphicKind::ICON
            | GraphicKind::IMPACT
            | GraphicKind::LIGHTNING
            | GraphicKind::SMOKE_PLUME
            | GraphicKind::SHOCKWAVE
            | GraphicKind::BLAST_WAVE
            | GraphicKind::WATER_SPLASH
            | GraphicKind::VOLCANO
            | GraphicKind::WATER_RIPPLE
            | GraphicKind::SMOKE_GENERATOR
            | GraphicKind::PARTICLE_2D
            | GraphicKind::VORTEX
            | GraphicKind::DECAL
            | GraphicKind::PARTICLE_3D
            | GraphicKind::EMITTER
            | GraphicKind::MULTI_EFFECT
            | GraphicKind::GOAL => Some(Nothing),
            _ => None,
        },
        Transformation => match kind {
            GraphicKind::WATER_RIPPLE | GraphicKind::DECAL => Some(Nothing),
            _ => None,
        },
        Line => match kind {
            GraphicKind::VELOCITY_PARTICLE
            | GraphicKind::PARTICLE_2D
            | GraphicKind::PARTICLE_3D
            | GraphicKind::EMITTER
            | GraphicKind::MULTI_EFFECT => Some(Nothing),
            _ => None,
        },
        Between => match kind {
            GraphicKind::EARTHQUAKE | GraphicKind::LINEAR_PROJECTILE | GraphicKind::MARCHING_LINE => Some(Nothing),
            _ => None,
        },
        Weather => match kind {
            GraphicKind::RAIN | GraphicKind::SNOW => Some(Nothing),
            _ => None,
        },
    }
}

/// Area icons carry a saved unit counter. Detail only filters their projection.
/// For other kinds: nothing above the detail setting (0); a kind the entry
/// does not create (10, but 0 for the point pair and the weather); a kind without the living units it needs (10);
/// else create it (the multi-effect unsaved).
pub fn plan(entry: EffectEntry, kind: GraphicKind, detail_ok: bool, from_alive: bool, to_alive: bool) -> EffectPlan {
    let none = |result| EffectPlan { create: false, saved: true, result };
    if !detail_ok && !(entry == EffectEntry::Unit && kind.is_area_icon()) {
        return none(0);
    }
    let units_ok = match needs(entry, kind) {
        None => {
            let default = match entry {
                EffectEntry::Between | EffectEntry::Weather => 0,
                _ => EFFECT_NOT_MADE,
            };
            return none(default);
        }
        Some(Needs::Nothing) => true,
        Some(Needs::From) => from_alive,
        Some(Needs::Both) => from_alive && to_alive,
    };
    if !units_ok {
        return none(EFFECT_NOT_MADE);
    }
    EffectPlan { create: true, saved: kind != GraphicKind::MULTI_EFFECT, result: 0 }
}

/// Check unit admission using a single snapshot of the source and target.
/// Shells retain the original exception to the complex-unit checks.
pub fn unit_plan(
    entry: EffectEntry,
    kind: GraphicKind,
    detail_ok: bool,
    from: Option<&super::UnitView<'_>>,
    to: Option<&super::UnitView<'_>>,
) -> EffectPlan {
    plan(
        entry,
        kind,
        detail_ok,
        from.and_then(super::UnitView::complex_unit_id).is_some(),
        to.and_then(super::UnitView::complex_unit_id).is_some(),
    )
}

/// An effect in the list, with what the simulation keeps for it.
#[derive(Debug)]
struct Listed<K> {
    prev: Option<K>,
    next: Option<K>,
    /// a shot's handle and flight; few effects have one
    projectile: Option<Box<(u32, tracer::Projectile)>>,
    icon: Option<IconBinding>,
}

/// Saved effects, goals and retained unit effects share a single number
/// space. Each staged manager starts with a private sequence. Only the
/// installed manager joins the session's sequence.
#[derive(Debug, Default, Clone)]
pub struct EffectHandles(Arc<AtomicU32>);

impl EffectHandles {
    pub(crate) fn last_reserved(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    /// A full turn may have already restored later projectile IDs. Publishing
    /// a weather checkpoint must neither rewind that sequence nor reserve again.
    pub(crate) fn restore_floor(&self, last: u32) {
        self.0.fetch_max(last, Ordering::Relaxed);
    }

    pub(crate) fn reserve(&self) -> u32 {
        self.0.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }
}

/// `EEEffectManager`'s containers. `K` is the owner's id of an effect.
#[derive(Debug)]
pub struct EffectStore<K> {
    handles: EffectHandles,
    by_handle: BTreeMap<u32, K>,
    /// Only ever looked up: the order is the links'.
    list: HashMap<K, Listed<K>, BuildHasherDefault<HandleHasher>>,
    head: Option<K>,
    destroyed: VecDeque<u32>,
}

impl<K> Default for EffectStore<K> {
    fn default() -> Self {
        Self {
            handles: EffectHandles::default(),
            by_handle: BTreeMap::new(),
            list: HashMap::default(),
            head: None,
            destroyed: VecDeque::new(),
        }
    }
}

impl<K: Copy + Eq + Hash> EffectStore<K> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn last_handle(&self) -> u32 {
        self.handles.last_reserved()
    }

    pub fn set_last_handle(&mut self, h: u32) {
        self.handles.0.store(h, Ordering::Relaxed);
    }

    /// After retiring the previous manager, publish this manager's loaded
    /// counter so the next retained request cannot collide with saved IDs.
    pub fn activate(&mut self, handles: &EffectHandles) {
        let last = self.last_handle();
        self.handles = handles.clone();
        self.set_last_handle(last);
    }

    /// `AddEffect`: a new handle when asked (else `own`), the effect at the head of the list and in the index under
    /// its handle (unless the handle is there already); returns the handle.
    pub fn add(&mut self, effect: K, new_handle: bool, own: u32) -> u32 {
        self.admit(effect, new_handle, own, None)
    }

    /// Admit both freshly launched and restored projectiles at the same
    /// list position as their presentation record.
    pub fn admit(&mut self, effect: K, new_handle: bool, own: u32, projectile: Option<tracer::Projectile>) -> u32 {
        let handle = if new_handle { self.handles.reserve() } else { own };
        self.unlink(effect);
        let old = self.head;
        if let Some(l) = old.and_then(|old| self.list.get_mut(&old)) {
            l.prev = Some(effect);
        }
        let projectile = projectile.map(|projectile| Box::new((handle, projectile)));
        self.list.insert(effect, Listed { prev: None, next: old, projectile, icon: None });
        self.head = Some(effect);
        self.by_handle.entry(handle).or_insert(effect);
        handle
    }

    /// Fresh creations already hold the unit. Loaded effects bind only
    /// after pointer repair, when their source is a live generation again.
    pub fn bind_icon(&mut self, effect: K, handle: u32, attachment: Option<crate::ids::UnitId>) {
        let listed = self.list.get_mut(&effect);
        debug_assert!(listed.is_some());
        if let Some(listed) = listed {
            listed.icon = Some(IconBinding { handle, attachment });
        }
    }

    /// Call after saved IDs resolve or a holder transfers to another unit.
    /// Preserve elapsed flight and any already-created linked impact.
    pub fn rebind_projectile(
        &mut self,
        effect: K,
        attachment: Option<crate::ids::UnitId>,
        beam_target: Option<crate::ids::UnitId>,
    ) {
        if let Some(shot) = self.list.get_mut(&effect).and_then(|l| l.projectile.as_mut()) {
            shot.1.rebind(attachment, beam_target);
        }
    }

    /// `RemoveEffect`'s unlink (the C++ releases the effect).
    pub fn unlink(&mut self, effect: K) {
        let Some(l) = self.list.remove(&effect) else { return };
        if let Some(p) = l.prev.and_then(|prev| self.list.get_mut(&prev)) {
            p.next = l.next;
        }
        if let Some(n) = l.next.and_then(|next| self.list.get_mut(&next)) {
            n.prev = l.prev;
        }
        if self.head == Some(effect) {
            self.head = l.next;
        }
    }

    /// The list's first effect.
    pub fn head(&self) -> Option<K> {
        self.head
    }

    /// The effect after `effect` in the list (none too when `effect` is not in it).
    pub fn next(&self, effect: K) -> Option<K> {
        self.list.get(&effect)?.next
    }

    /// A shot's handle and flight.
    fn projectile(&self, effect: K) -> Option<&(u32, tracer::Projectile)> {
        self.list.get(&effect)?.projectile.as_deref()
    }

    /// The list's length.
    pub fn list_len(&self) -> usize {
        self.list.len()
    }

    /// `GetEffect`'s lookup.
    pub fn find(&self, handle: u32) -> Option<K> {
        self.by_handle.get(&handle).copied()
    }

    /// The index's entry at `handle`, erased; whether there was one.
    pub fn erase(&mut self, handle: u32) -> bool {
        self.by_handle.remove(&handle).is_some()
    }

    pub fn count(&self) -> usize {
        self.by_handle.len()
    }

    /// The index's first entry at or after `cursor` (a handle, or one past the last as a u64), in handle order.
    pub fn at_or_after(&self, cursor: u64) -> Option<(u32, K)> {
        if cursor > u32::MAX as u64 {
            return None;
        }
        self.by_handle.range(cursor as u32..).next().map(|(&h, &e)| (h, e))
    }

    /// `DestroyEffect`: queue a handle.
    pub fn queue_destroy(&mut self, handle: u32) {
        self.destroyed.push_back(handle);
    }

    /// The queue's front handle, taken.
    pub fn take_destroyed(&mut self) -> Option<u32> {
        self.destroyed.pop_front()
    }

    pub fn destroyed_len(&self) -> usize {
        self.destroyed.len()
    }

    pub fn destroyed_at(&self, i: usize) -> u32 {
        self.destroyed.get(i).copied().unwrap_or(0)
    }
}

/// The tick facts the effects read besides their graphic effect's (`gPhysics`, `gWorld`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EffectTick {
    /// Projection of the current area icon, after settling its lifetime.
    pub icon: IconFrame,
    /// Set by EffectUpdate for the current projectile only.
    pub projectile: Option<tracer::ProjectileFrame>,
    pub linked_impact: Option<tracer::LinkedImpact>,
    pub tick_seconds: f32,
    pub tick_time: f32,
    /// `(unsigned long)gPhysics->mGameTime`
    pub game_time_bits: u32,
    /// The local viewer at this phase of queue construction.
    pub viewer: Option<crate::ids::PlayerId>,
    /// `gPhysics->mSpeed`
    pub speed: f32,
    /// `gWorld.GetGameSpeed()`
    pub world_speed: f32,
    /// `gPhysics->mGameTime`, `gPhysics->GetGameClock()`
    pub game_time: i64,
    pub game_clock: f32,
    /// `gPhysics->mGameOver`, `gWorld.wind_direction`
    pub game_over: bool,
    pub wind: ee_base::math::types::Ge3DPoint,
}

impl From<crate::units::physics_save::EeUnitsPhysicsSaved> for EffectTick {
    fn from(clock: crate::units::physics_save::EeUnitsPhysicsSaved) -> Self {
        Self {
            tick_seconds: clock.tick_seconds,
            tick_time: clock.tick_time,
            game_time_bits: clock.game_time as u32,
            game_time: i64::from(clock.game_time),
            game_clock: clock.game_clock,
            game_over: clock.game_over,
            ..Default::default()
        }
    }
}

/// Drains the live FIFO, including requests made by either release.
/// The record stays indexed through the second release. The first
/// release can still see it in the step list.
pub struct DestroyQueue<K> {
    unlink: Option<(u32, K)>,
    erase: Option<u32>,
    result: i32,
}

impl<K> Default for DestroyQueue<K> {
    fn default() -> Self {
        Self { unlink: None, erase: None, result: 0 }
    }
}

impl<K: Copy + Eq + Hash> DestroyQueue<K> {
    pub fn next_release(&mut self, store: &mut EffectStore<K>) -> Option<K> {
        if let Some((handle, effect)) = self.unlink.take() {
            store.unlink(effect);
            self.erase = Some(handle);
            return Some(effect);
        }
        if let Some(handle) = self.erase.take() {
            store.erase(handle);
        }
        while let Some(handle) = store.take_destroyed() {
            self.result = if handle == 0 { 9 } else { 3 };
            if handle != 0 {
                if let Some(effect) = store.find(handle) {
                    self.unlink = Some((handle, effect));
                    return Some(effect);
                }
            }
        }
        None
    }

    /// Legacy DestroyQueued status for the last dequeued handle.
    pub fn result(&self) -> i32 {
        self.result
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectAction<K> {
    UpdateGoals,
    Release(K),
    Step(K, EffectTick),
    AreaIcon(K),
}

/// Only the connected projection uses the viewer, selection and placement
/// ghosts. They cannot affect the simulation's retirement decision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconFrame {
    #[default]
    Hidden,
    Visible,
    Retire,
}

impl IconFrame {
    pub fn owned_by(world: &crate::World, complex: super::UnitView<'_>, viewer: Option<super::PlayerView<'_>>) -> bool {
        complex.player_in(world).map(|p| p.handle()) == viewer.map(|p| p.handle()) && complex.is_built()
    }

    fn project(world: &crate::World, id: crate::ids::UnitId) -> Self {
        fn selected(world: &crate::World, id: crate::ids::UnitId) -> Option<bool> {
            let complex = world.units().get(id)?;
            let kind = world.class(complex.unit.unit_class?)?.fields.unit_type;
            let group = world.player(complex.rts.player?)?.objects.active_group;
            let group = world.groups().get(group)?;
            let has = |ty: u32| group.type_counts.contains_key(&i64::from(ty));
            // Town centers and capitols share a selection.
            const TOWN: u32 = ee_data::known::unit::B_TOWN_CENTER as u32;
            const CAPITOL: u32 = ee_data::known::unit::B_CAPITOL as u32;
            Some(has(kind) || (matches!(kind, TOWN | CAPITOL) && (has(TOWN) || has(CAPITOL))))
        }

        let Some(complex) = super::UnitView::from_world_id(world, id) else { return Self::Hidden };
        let viewer = super::WorldView::from_world(world).and_then(|view| view.current_player_in(world));
        if Self::owned_by(world, complex, viewer)
            && (selected(world, id).unwrap_or(false) || crate::app::ghosts::count_in(world) != 0)
        {
            Self::Visible
        } else {
            Self::Hidden
        }
    }
}

enum IconResolution {
    Survives(crate::ids::UnitId),
    Retires(Option<crate::units::cu_world::PendingAreaIcon>),
}

#[derive(Clone, Copy, Debug)]
struct IconBinding {
    handle: u32,
    attachment: Option<crate::ids::UnitId>,
}

#[derive(Clone, Copy)]
enum Phase<K> {
    AreaIcon {
        effect: K,
        next: Option<K>,
        icon: IconBinding,
    },
    Goals,
    Drain,
    /// the walk is at this effect (none: past the last)
    Walk(Option<K>),
    Stepping {
        effect: K,
        next: Option<K>,
        victim: Option<crate::ids::UnitId>,
        retire: Option<u32>,
    },
    Finished {
        effect: K,
        handle: u32,
        next: Option<K>,
    },
    Release {
        effect: K,
        next: Option<K>,
    },
}

/// A single physics tick. No arena or effect-store borrow spans an action.
/// The driver reports the handle of an effect that finished its step.
/// Newly created effects wait until next tick once the walk has begun.
pub struct EffectUpdate<K> {
    tick: EffectTick,
    phase: Phase<K>,
    destroy: DestroyQueue<K>,
}

impl<K: Copy + Eq + Hash> EffectUpdate<K> {
    pub fn new(tick: EffectTick) -> Self {
        Self { tick, phase: Phase::Goals, destroy: DestroyQueue::default() }
    }

    pub fn advance(&mut self, store: &mut EffectStore<K>) -> Option<EffectAction<K>> {
        let effect = match self.phase {
            Phase::Goals => {
                self.phase = Phase::Drain;
                return Some(EffectAction::UpdateGoals);
            }
            Phase::Drain => {
                if let Some(effect) = self.destroy.next_release(store) {
                    return Some(EffectAction::Release(effect));
                }
                store.head()
            }
            Phase::Walk(effect) => effect,
            Phase::AreaIcon { .. } | Phase::Stepping { .. } => panic!("missing effect step result"),
            Phase::Finished { effect, handle, next } => {
                store.erase(handle);
                store.unlink(effect);
                self.phase = Phase::Release { effect, next };
                return Some(EffectAction::Release(effect));
            }
            Phase::Release { effect, next } => {
                self.phase = Phase::Walk(next);
                return Some(EffectAction::Release(effect));
            }
        };
        let Some(effect) = effect else {
            self.phase = Phase::Walk(None);
            return None;
        };
        // (an effect a release took out of the list since is stepped still, as the last one)
        let mut listed = store.list.get_mut(&effect);
        let next = listed.as_ref().and_then(|l| l.next);
        if let Some(icon) = listed.as_ref().and_then(|l| l.icon) {
            self.phase = Phase::AreaIcon { effect, next, icon };
            return Some(EffectAction::AreaIcon(effect));
        }
        let (projectile, victim, retire, linked_impact) = match listed.as_mut().and_then(|l| l.projectile.as_mut()) {
            Some(shot) => {
                let (handle, projectile) = &mut **shot;
                let (frame, victim, impact) = projectile.advance(self.tick.tick_time);
                (Some(frame), victim, frame.finished().then_some(*handle), impact)
            }
            None => (None, None, None, None),
        };
        self.phase = Phase::Stepping { effect, next, victim, retire };
        Some(EffectAction::Step(effect, EffectTick { projectile, linked_impact, ..self.tick }))
    }

    /// Resolve this icon after prior effects and both their releases, but
    /// before any presentation work. A dead part retires without consuming
    /// the complex unit's counter. Duplicates consume newest first.
    fn resolve_icon(&mut self, world: &crate::World) -> IconResolution {
        let Phase::AreaIcon { effect, next, icon } = self.phase else { panic!("unexpected icon step") };
        let alive = icon
            .attachment
            .and_then(|key| world.units().get(key))
            .filter(|unit| unit.unit.hit_points > 0)
            .and_then(|unit| unit.unit.complex_unit)
            .filter(|&id| world.units().get(id).is_some());
        let pending = alive.and_then(|id| crate::units::cu_world::PendingAreaIcon::read(world, id));
        if let (Some(id), None) = (alive, &pending) {
            self.phase = Phase::Walk(next);
            IconResolution::Survives(id)
        } else {
            self.phase = Phase::Finished { effect, handle: icon.handle, next };
            IconResolution::Retires(pending)
        }
    }

    /// No store borrow spans world access. A surviving icon is projected
    /// only after the simulation has advanced the cursor.
    pub fn step_icon(&mut self, _owner: &dyn super::game_hooks::GameWorld, sim_world: &mut crate::World) -> EffectTick {
        use std::ops::ControlFlow::{Break, Continue};
        // Only consuming a live counter is a publication boundary. A
        // projection or a dead attachment must leave queued outputs alone.
        let icon = sim_world.prepare_update(|world| match self.resolve_icon(world) {
            IconResolution::Survives(id) => Break(IconFrame::project(world, id)),
            IconResolution::Retires(None) => Break(IconFrame::Retire),
            IconResolution::Retires(Some(pending)) => Continue(move |world: &mut crate::World| {
                pending.consume(world);
                IconFrame::Retire
            }),
        });
        EffectTick { icon, ..self.tick }
    }

    /// Complete any linked placement before settlement. A disconnected
    /// consumer may pass None: both the victim and deadline come from the
    /// admitted projectile. No effect-store borrow spans the physics draws.
    pub fn finish_step(
        &mut self,
        owner: &dyn super::game_hooks::GameWorld,
        finished: Option<u32>,
        sim_world: &mut crate::World,
    ) {
        if let Some(victim) = self.complete(finished) {
            crate::units::cls_status::notify_damage(owner, victim, sim_world);
        }
    }

    fn complete(&mut self, finished: Option<u32>) -> Option<crate::ids::UnitId> {
        let Phase::Stepping { effect, next, victim, retire } = self.phase else {
            panic!("unexpected effect step result")
        };
        self.phase = match retire.or(finished) {
            Some(handle) => Phase::Finished { effect, handle, next },
            None => Phase::Walk(next),
        };
        victim
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_follow_the_entry_points() {
        use EffectEntry::*;
        let c = |saved| EffectPlan { create: true, saved, result: 0 };
        let n = |result| EffectPlan { create: false, saved: true, result };
        // An area icon needs its unit at every detail level.
        for kind in [GraphicKind::SQUARE_ICONS, GraphicKind::CIRCULAR_ICONS] {
            assert_eq!(plan(Unit, kind, false, true, false), c(true));
            assert_eq!(plan(Unit, kind, false, false, false), n(10));
            assert_eq!(plan(Placed, kind, false, true, false), n(0));
        }
        // Pure visuals above the detail setting: nothing, 0.
        assert_eq!(plan(Unit, GraphicKind::EXPLOSION, false, true, true), n(0));
        assert_eq!(plan(Unit, GraphicKind(99), false, true, true), n(0));
        // unknown kinds: 10, but 0 for the point pair and the weather
        for entry in [Unit, BetweenUnits, UnitToPoint, Placed, Transformation, Line] {
            assert_eq!(plan(entry, GraphicKind(0x11), true, true, true), n(10), "{entry:?}");
            assert_eq!(plan(entry, GraphicKind(-1), true, true, true), n(10), "{entry:?}");
        }
        assert_eq!(plan(Between, GraphicKind(0x11), true, true, true), n(0));
        assert_eq!(plan(Weather, GraphicKind::EXPLOSION, true, true, true), n(0));
        // a unit's kinds with and without the living unit
        assert_eq!(plan(Unit, GraphicKind::EXPLOSION, true, false, false), c(true));
        assert_eq!(plan(Unit, GraphicKind::MUZZLE_FLASH, true, false, false), n(10));
        assert_eq!(plan(Unit, GraphicKind::MUZZLE_FLASH, true, true, false), c(true));
        assert_eq!(plan(Unit, GraphicKind::MULTI_EFFECT, true, false, false), c(false));
        // two units: both, the first, none
        assert_eq!(plan(BetweenUnits, GraphicKind::TRACER_BEAM, true, true, false), n(10));
        assert_eq!(plan(BetweenUnits, GraphicKind::TRACER_BEAM, true, true, true), c(true));
        assert_eq!(plan(BetweenUnits, GraphicKind::WINTER_BREATH, true, true, false), c(true));
        assert_eq!(plan(BetweenUnits, GraphicKind::SHELLS, true, false, false), c(true));
        assert_eq!(plan(UnitToPoint, GraphicKind::CONFIRMATION, true, false, false), c(true));
        assert_eq!(plan(UnitToPoint, GraphicKind::PULSE_CANNON_BALL, true, false, false), n(10));
        assert_eq!(plan(Placed, GraphicKind::MULTI_EFFECT, true, false, false), c(false));
        assert_eq!(plan(Placed, GraphicKind::GOAL, true, false, false), c(true));
        assert_eq!(plan(Line, GraphicKind::MULTI_EFFECT, true, false, false), c(false));
        assert_eq!(plan(Transformation, GraphicKind::DECAL, true, false, false), c(true));
        assert_eq!(plan(Between, GraphicKind::MARCHING_LINE, true, false, false), c(true));
        assert_eq!(plan(Weather, GraphicKind::SNOW, true, false, false), c(true));
        // every kind each entry creates (the C++ switches' cases)
        let count = |entry| (-1..0x60).filter(|&k| needs(entry, GraphicKind(k)).is_some()).count();
        assert_eq!(
            [Unit, BetweenUnits, UnitToPoint, Placed, Transformation, Line, Between, Weather].map(count),
            [37, 6, 6, 17, 2, 5, 3, 2]
        );
    }

    fn list(s: &EffectStore<u32>) -> Vec<u32> {
        std::iter::successors(s.head(), |&e| s.next(e)).collect()
    }

    #[test]
    fn effects_link_newest_first_and_index_by_handle() {
        let mut s = EffectStore::new();
        assert_eq!(s.add(10, true, 0), 1);
        assert_eq!(s.add(20, true, 0), 2);
        assert_eq!(s.add(30, false, 7), 7);
        assert_eq!(list(&s), vec![30, 20, 10]);
        assert_eq!(s.find(2), Some(20));
        // a handle already in the index keeps its effect; the list takes the new one
        assert_eq!(s.add(40, false, 2), 2);
        assert_eq!(s.find(2), Some(20));
        assert_eq!(list(&s), vec![40, 30, 20, 10]);
        s.unlink(30);
        s.unlink(99);
        assert_eq!(list(&s), vec![40, 20, 10]);
        s.unlink(40);
        assert_eq!(s.head(), Some(20));
        assert_eq!(s.next(10), None);
        assert_eq!(s.at_or_after(3), Some((7, 30)));
        assert_eq!(s.at_or_after(8), None);
        assert!(s.erase(1) && !s.erase(1));
        assert_eq!(s.count(), 2);
    }

    #[test]
    fn a_staged_store_keeps_its_own_sequence_until_installed() {
        let handles = EffectHandles::default();
        let mut live = EffectStore::new();
        live.activate(&handles);
        assert_eq!(live.add(10, true, 0), 1);
        let reserved = handles.reserve();
        let mut loaded = EffectStore::new();
        loaded.set_last_handle(54);
        assert_eq!(loaded.add(80, false, 40), 40);
        assert_eq!(live.add(11, false, reserved), 2);
        assert_eq!(live.last_handle(), 2);
        assert_eq!(live.add(12, true, 0), 3);
        drop(live);
        loaded.activate(&handles);
        assert_eq!(handles.reserve(), 55);
        assert_eq!(loaded.last_handle(), 55);
        assert_eq!(loaded.find(40), Some(80));
        assert_eq!(loaded.add(81, true, 0), 56);
    }

    #[test]
    fn destruction_reentry_observes_the_list_and_index_in_order() {
        use EffectAction::*;
        let mut store = EffectStore::new();
        let first = store.add(11, true, 0);
        let second = store.add(22, true, 0);
        let mut update = EffectUpdate::new(EffectTick::default());
        assert_eq!(update.advance(&mut store), Some(UpdateGoals));
        store.queue_destroy(first);
        store.queue_destroy(first);
        assert_eq!(update.advance(&mut store), Some(Release(11)));
        assert_eq!(list(&store), [22, 11]);
        store.queue_destroy(second);
        assert_eq!(update.advance(&mut store), Some(Release(11)));
        assert_eq!(list(&store), [22]);
        assert_eq!(store.find(first), Some(11));
        assert_eq!(update.advance(&mut store), Some(Release(22)));
        assert_eq!(store.find(first), None);
        assert_eq!(update.advance(&mut store), Some(Release(22)));
        assert_eq!(update.advance(&mut store), None);
        assert_eq!((store.count(), store.destroyed_len()), (0, 0));
    }

    #[test]
    fn a_step_can_spawn_and_queue_a_removal_for_the_following_tick() {
        use EffectAction::*;
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
        let mut store = EffectStore::new();
        let first = store.add(11, true, 0);
        let tick = EffectTick { tick_time: 62.5, game_clock: 125.0, ..Default::default() };
        let mut update = EffectUpdate::new(tick);
        assert_eq!(update.advance(&mut store), Some(UpdateGoals));
        let second = store.add(22, true, 0);
        assert_eq!(update.advance(&mut store), Some(Step(22, tick)));
        store.add(33, true, 0);
        store.queue_destroy(first);
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|world| update.finish_step(&owner, Some(second), world));
        assert_eq!(update.advance(&mut store), Some(Release(22)));
        assert_eq!(store.find(second), None);
        assert_eq!(list(&store), [33, 11]);
        assert_eq!(update.advance(&mut store), Some(Release(22)));
        assert_eq!(update.advance(&mut store), Some(Step(11, tick)));
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| update.finish_step(&owner, None, world));
        assert_eq!(update.advance(&mut store), None);
        let next = EffectTick { game_clock: 187.5, ..tick };
        let mut update = EffectUpdate::new(next);
        assert_eq!(update.advance(&mut store), Some(UpdateGoals));
        assert_eq!(update.advance(&mut store), Some(Release(11)));
        assert_eq!(update.advance(&mut store), Some(Release(11)));
        assert_eq!(update.advance(&mut store), Some(Step(33, next)));
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| update.finish_step(&owner, None, world));
        assert_eq!(update.advance(&mut store), None);
    }

    #[test]
    fn linked_impacts_without_rendering_follow_the_live_target_and_last_shot_position() {
        use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
        use tracer::{BeamClock, ProjectileClock, ShotFlight, Tracer, TracerTick};
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind.value = 2;
        unit.physical_model.location = GeTransformation::IDENTITY;
        let (id, _) = world.units_mut().insert(unit, true);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let mut store = EffectStore::new();
        let path = Ge3DLine { start: Ge3DPoint::new(0., 2., 0.), direction: GeVector { x: 0., y: 8., z: 0. } };
        let shot = ProjectileClock::Shot(ShotFlight { position: 0., speed: 0.75 }).bind(None, None).with_impact(
            crate::world::graphic_effects::GraphicEffectId::from_handle(11),
            path,
            path.start,
            Default::default(),
        );
        let beam = ProjectileClock::Beam(BeamClock::new(
            &Tracer { timed: true, ..Default::default() },
            &TracerTick { duration: 4, impact_age: 0.25, has_impact: true, hit_age: 0.9, ..Default::default() },
        ))
        .bind(None, Some(id))
        .with_impact(
            crate::world::graphic_effects::GraphicEffectId::from_handle(22),
            Default::default(),
            Default::default(),
            Ge3DPoint::new(1., 2., 0.),
        );
        store.admit(1, true, 0, Some(shot));
        store.admit(2, true, 0, Some(beam));
        let mut seen = Vec::new();
        for pass in 1..=3 {
            if pass == 2 {
                owner.0.lock().unwrap().units_mut().get_mut(id).unwrap().physical_model.location.m[0][3] = 10.;
            }
            let mut update = EffectUpdate::new(EffectTick { tick_time: 1., ..Default::default() });
            while let Some(action) = update.advance(&mut store) {
                if let EffectAction::Step(_, tick) = action {
                    if let Some(impact) = tick.linked_impact {
                        seen.push((pass, impact.graphic, impact.position_in(&owner.0.lock().unwrap()).unwrap()));
                    }
                    (&owner as &dyn crate::world::game_hooks::GameWorld)
                        .update(|world| update.finish_step(&owner, None, world));
                }
            }
        }
        let effect = |id| crate::world::graphic_effects::GraphicEffectId::from_handle(id).unwrap();
        assert_eq!(seen, [(2, effect(22), Ge3DPoint::new(11., 2., 0.)), (2, effect(11), Ge3DPoint::new(0., 8., 0.))]);
    }

    #[test]
    fn queued_destruction_precedes_projectile_deadlines_and_reuse_resets_the_clock() {
        use tracer::{BeamClock, ProjectileClock, ProjectileHit, ShotFlight, Tracer, TracerTick};
        use EffectAction::*;

        let mut store = EffectStore::new();
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
        let shot = ProjectileClock::Shot(ShotFlight { position: 0.75, speed: 0.25 });
        // Restored effects continue at the saved fraction. This beam will
        // land exactly on its threshold, then hit again on the next tick.
        let beam = ProjectileClock::Beam(BeamClock::new(
            &Tracer { timed: true, age: 0.25, ..Default::default() },
            &TracerTick { duration: 4, hit_age: 0.5, ..Default::default() },
        ));
        store.admit(1, false, 41, Some(shot.bind(None, None)));
        store.admit(2, false, 42, Some(beam.bind(None, None)));
        store.admit(3, false, 43, Some(shot.bind(None, None)));
        store.queue_destroy(43);
        let tick = EffectTick { tick_time: 1., ..Default::default() };
        for pass in 0..2 {
            let mut update = EffectUpdate::new(tick);
            assert_eq!(update.advance(&mut store), Some(UpdateGoals));
            if pass == 0 {
                for _ in 0..2 {
                    assert_eq!(update.advance(&mut store), Some(Release(3)));
                }
            } else {
                assert_eq!(update.advance(&mut store), Some(Step(3, tick)));
                (&owner as &dyn crate::world::game_hooks::GameWorld)
                    .update(|world| update.finish_step(&owner, None, world));
            }
            let Some(Step(2, frame)) = update.advance(&mut store) else { panic!("beam") };
            assert_eq!(frame.projectile.unwrap().hit(true), Some(ProjectileHit::Beam));
            assert_eq!(frame.projectile.unwrap().hit(false), None);
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|world| update.finish_step(&owner, None, world));
            let Some(Step(1, frame)) = update.advance(&mut store) else { panic!("shot") };
            let shot = frame.projectile.unwrap();
            assert_eq!(shot.hit(true), (pass == 1).then_some(ProjectileHit::Shot));
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|world| update.finish_step(&owner, None, world));
            if pass == 1 {
                assert_eq!(update.advance(&mut store), Some(Release(1)));
                assert_eq!(update.advance(&mut store), Some(Release(1)));
            }
            assert_eq!(update.advance(&mut store), None);
            if pass == 0 {
                assert!(store.projectile(3).is_none());
                store.add(3, false, 44);
            }
        }
        assert_eq!(store.list.values().filter(|l| l.projectile.is_some()).count(), 1);
        assert!(store.projectile(2).is_some());
    }

    #[test]
    fn icons_resolve_newest_first_after_destroy_repair_and_swap_without_a_visual_step() {
        use EffectAction::*;
        let mut world = crate::World::new();
        let mut insert = |points| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.hit_points = points;
            world.units_mut().insert(unit, false).0
        };
        let base = insert(1);
        let old = insert(1);
        let live = insert(1);
        let dead = insert(0);
        for id in [old, live, dead] {
            world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(if id == old { old } else { base });
        }
        world.units_mut().get_mut(base).unwrap().complex.num_area_effects = 1;
        world.units_mut().get_mut(old).unwrap().complex.num_area_effects = 1;
        let owner = super::super::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let mut store = EffectStore::new();
        for (key, id) in [(1, live), (2, old), (3, dead), (4, live)] {
            let handle = store.add(key, false, key);
            store.bind_icon(key, handle, Some(id));
        }
        store.bind_icon(2, 2, Some(live));
        store.queue_destroy(4);
        let mut update = EffectUpdate::new(EffectTick::default());
        assert_eq!(update.advance(&mut store), Some(UpdateGoals));
        for key in [4, 3, 2] {
            if key != 4 {
                assert_eq!(update.advance(&mut store), Some(AreaIcon(key)));
                assert_eq!(
                    (&owner as &dyn crate::world::game_hooks::GameWorld)
                        .update(|sim_world| update.step_icon(&owner, sim_world))
                        .icon,
                    IconFrame::Retire
                );
            }
            assert_eq!(update.advance(&mut store), Some(Release(key)));
            assert_eq!(update.advance(&mut store), Some(Release(key)));
        }
        assert_eq!(update.advance(&mut store), Some(AreaIcon(1)));
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| update.step_icon(&owner, sim_world))
                .icon,
            IconFrame::Hidden
        );
        assert_eq!(update.advance(&mut store), None);
        assert_eq!(store.count(), 1);
        let world = owner.0.lock().unwrap();
        assert_eq!(world.units().get(base).unwrap().complex.num_area_effects, 0);
        assert_eq!(world.units().get(old).unwrap().complex.num_area_effects, 1);
    }

    #[test]
    fn surviving_icon_projection_reads_the_current_selection_and_ghosts_without_advancing_counts() {
        use crate::ids::{ClassId, GhostId, PlayerId};
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, Unit, UnitClass, WorldView};
        let mut world = crate::World::new();
        let mut header = FakeWorld::default();
        header.rts.num_players = 2;
        header.fields.current_player = 1;
        let slot = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        let group = world.groups_mut().alloc(Default::default());
        player.objects.active_group = Some(group);
        header.rts.players[1] = Some(world.name_player(&mut player));
        world.set_player(slot, player);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let class = ClassId::new(1);
        let mut town = UnitClass::new();
        town.fields.unit_type = 0x23;
        world.unit_classes_mut().insert(class, town);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.unit_class = Some(class);
        unit.rts.player = Some(slot);
        unit.complex.is_built = true;
        let (id, _) = world.units_mut().insert(unit, false);
        assert_eq!(IconFrame::project(&world, id), IconFrame::Hidden);
        world.groups_mut().get_mut(group).unwrap().type_counts.insert(0x29, 1);
        assert_eq!(IconFrame::project(&world, id), IconFrame::Visible);
        world.groups_mut().get_mut(group).unwrap().type_counts.clear();
        crate::app::ghosts::push_in(&mut world, GhostId::from_parts(1, 1));
        assert_eq!(IconFrame::project(&world, id), IconFrame::Visible);
        world.units_mut().get_mut(id).unwrap().complex.is_built = false;
        assert_eq!(IconFrame::project(&world, id), IconFrame::Hidden);
        world.units_mut().get_mut(id).unwrap().complex.is_built = true;
        world.units_mut().get_mut(id).unwrap().rts.player = None;
        assert_eq!(IconFrame::project(&world, id), IconFrame::Hidden);
    }

    #[test]
    fn handles_wrap_and_the_queue_is_fifo() {
        let mut s = EffectStore::new();
        s.set_last_handle(u32::MAX);
        assert_eq!(s.add(5, true, 0), 0);
        assert_eq!(s.at_or_after(u32::MAX as u64 + 1), None);
        s.queue_destroy(4);
        s.queue_destroy(9);
        assert_eq!((s.destroyed_len(), s.destroyed_at(1)), (2, 9));
        assert_eq!(s.take_destroyed(), Some(4));
        assert_eq!(s.take_destroyed(), Some(9));
        assert_eq!(s.take_destroyed(), None);
    }
}
