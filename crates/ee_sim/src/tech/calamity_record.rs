//! One active calamity's numbers and their saved form (`src/Empire Earth/Calamities/EECalamity.cpp`).
//!
//! [`EeCalamityFields`] holds `EECalamity`'s plain members. The simulation owns construction and release order.
//! CalamityFile streams the links. Scalar fields keep their original widths, and the first file error terminates either
//! direction of transfer.

// the record keeps the C++ member names; c_long/c_ulong are 32 bits on Windows: the casts are needed elsewhere
#![allow(clippy::unnecessary_cast)]

mod admission;
#[path = "calamity_checkpoint.rs"]
mod checkpoint;
mod file;
mod launch;
mod observation;
mod release;
mod tick;

use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::CalamityId;
use crate::world::graphic_effects::GraphicEffectId;
pub use checkpoint::{CalamityCheckpoint, CalamityCheckpointError, SavedCalamity, SavedContagion};

use crate::units::audio::SoundNode;

pub(crate) use admission::cast_unit;
pub use admission::{CastAdmission, CastOrder, CastTarget, Destination, Destruction, Release, ResolvedCast};
pub use file::{checksum, load, reset, save, CalamityFile, CalamityIo};
use file::{load_fields, save_fields};
pub(crate) use file::{read_bool, read_f32, read_long, read_ulong, write_bool, write_f32, write_long, write_ulong};
use launch::{BoundCast, CalamityStart, CastBinding, CastLaunch, PreparedCast};
#[cfg(test)]
use launch::{CastTargeting, TargetBinding};
pub use observation::{CastObservation, OrderMedia, OrderObservation};
use release::{ReleaseScope, StopEvent, TeleportStep};
pub use tick::CalamityTick;

/// An active calamity's plain members (`EECalamity` derives from it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityFields {
    /// 1.0 after `Reset`.
    pub epicenter_factor: f32,
    pub float_place_holder1: f32,
    pub float_place_holder2: f32,
    pub height: f32,
    pub time_alive: f32,
    pub discrete_update_time: f32,
    pub time_elapsed_since_last_update: f32,
    /// The area effect classes keep their contagion helper id here.
    pub int_place_holder1: i32,
    pub int_place_holder2: i32,
    pub target_unit_id: u32,
    /// The caster unit's id.
    pub originating_unit_id: u32,
    pub player_number: u32,
    pub bool_place_holder1: bool,
    pub bool_place_holder2: bool,
    pub initialized: bool,
    pub has_target_location: bool,
    pub has_target_unit: bool,
}

/// An active calamity's session-local handles and effect handle (`EECalamity`'s second record base, after
/// [`EeCalamityFields`]): the units it holds a reference to, its class, its sound nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeCalamityLinks {
    /// referenced (`GetTargetUnit`)
    pub target_unit: Option<UnitHandle>,
    /// referenced (EEEffectManager::CreateEffect's unit)
    pub caster_unit: Option<UnitHandle>,
    pub class: Option<CalamityClassHandle>,
    /// `SetSound`/`StopSound`
    pub sound: Option<SoundNode>,
    pub secondary_sound: Option<SoundNode>,
    /// the effect manager's handle (`kNoEffectHandle` when reset)
    pub effect_handle: crate::world::unit_fields::EeUnitsEffectHandle,
    /// saved first, no key (provisional name)
    pub rectangle: ee_base::math::types::GeRectangle,
    pub target_location: ee_base::math::types::Ge3DPoint,
    /// saved after the target location (provisional name)
    pub shake_location: ee_base::math::types::Ge3DPoint,
}

/// The tile a calamity remembers (`U2DPoint<unsigned long>`; Load reads a long into a temporary, Save writes a
/// (long) copy).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityTile {
    pub x: u32,
    pub y: u32,
}

/// An active calamity's last members (`EECalamity`'s third record base; game core round 25, were a `std::vector` and
/// a `U2DPoint`): the effect generations (six entries from its construction; a load appends what it reads, as
/// `FSLoadVector` did) and the remembered tile. See [`CalamityHead::empty`].
#[derive(Debug, Clone)]
pub struct EeCalamityTail {
    pub effect_generation: Vec<i32>,
    pub tile_place_holder1: EeCalamityTile,
}

use crate::ids::{CalamityClassHandle, CastHandle, UnitHandle};
use crate::world::heads::CalamityHead;

impl CalamityHead {
    /// Before repair a saved calamity owns only its records, with no live
    /// references to units, sounds or loaded class media.
    pub fn empty() -> Self {
        let mut fields = EeCalamityFields::default();
        reset(&mut fields);
        Self {
            fields,
            links: EeCalamityLinks {
                target_unit: None,
                caster_unit: None,
                class: None,
                sound: None,
                secondary_sound: None,
                effect_handle: Default::default(),
                rectangle: Default::default(),
                target_location: Default::default(),
                shake_location: Default::default(),
            },
            tail: EeCalamityTail { effect_generation: vec![0; 6], tile_place_holder1: EeCalamityTile::default() },
        }
    }
}

use super::calamity_class as cc;
use super::calamity_class::{ClassKey, ClassSnapshot};
use crate::world::game_hooks::GameWorld;
use ee_base::math::types::Ge3DPoint;
use std::sync::Arc;

impl EeCalamityLinks {
    /// Destruction can reenter a cast. Observe the old link before
    /// destroying its effect and let callers clear it after delivery.
    pub(super) fn retire_effect(&mut self, owner: &dyn GameWorld, capture: bool, sim_world: &mut crate::World) {
        super::calamity_orders::EffectEnd::Visual(self.effect_handle.value)
            .retire(None)
            .finish(owner, capture, sim_world);
        self.effect_handle.value = 0;
    }

    /// Only a launch sets the sound position. This effect is fire-and-forget,
    /// so linked effects must receive their handles before the parent.
    fn launch_drop(
        &self,
        owner: &dyn GameWorld,
        graphic_effect: Option<GraphicEffectId>,
        capture: bool,
        sim_world: &mut crate::World,
    ) -> Ge3DPoint {
        use crate::world::{
            effects::{EffectPlace, EffectRequest},
            outputs::MediaRequest,
        };
        let Some(caster) = self.caster_unit.filter(|_| graphic_effect.is_some()) else { return Ge3DPoint::default() };
        let at = self.target_location;
        let place = EffectPlace::UnitToPoint { unit: Some(caster), at, goal_index: 0 };
        if capture {
            OrderObservation::StartPoint(at).emit(owner, sim_world);
        }
        MediaRequest::effect(EffectRequest { graphic_effect, place }).submit(owner, sim_world);
        at
    }
}

type Classes = Vec<Option<ClassSnapshot>>;

/// The loaded class rows. They belong to the world: a load or a teardown replaces
/// them between ticks, and never while a cast still holds its rows.
#[derive(Debug, Clone, Default)]
pub struct CalamityClasses(pub(super) Option<Arc<Classes>>);

impl CalamityClasses {
    pub fn loaded(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn rows(&self) -> &[Option<ClassSnapshot>] {
        self.0.as_deref().map(Vec::as_slice).unwrap_or_default()
    }

    /// The rows are the ones an order was issued with, not equal ones of another load.
    fn lends(&self, classes: &Arc<Classes>) -> bool {
        self.0.as_ref().is_some_and(|rows| Arc::ptr_eq(rows, classes))
    }

    fn replace(&mut self, rows: Option<Arc<Classes>>) -> u32 {
        if let Some(previous) = &self.0 {
            assert_eq!(Arc::strong_count(previous), 1, "cannot unload during a cast");
        }
        std::mem::replace(&mut self.0, rows).map_or(0, |old| old.len() as u32)
    }

    pub fn unload(&mut self) -> u32 {
        self.replace(None)
    }

    pub fn replace_classes(&mut self, rows: Vec<Option<ClassSnapshot>>) {
        self.replace(Some(Arc::new(rows)));
    }

    pub fn class_count(&self) -> u32 {
        self.rows().len() as u32
    }

    pub fn class(&self, key: ClassKey) -> Option<ClassSnapshot> {
        match key {
            ClassKey::Index(id) => *self.rows().get(usize::from(id.raw()))?,
            ClassKey::Handle(h) => self.rows().iter().flatten().copied().find(|row| h.is_some() && h == row.handle),
        }
    }

    /// Every calamity of the table, those without a class too.
    pub fn ids(&self) -> impl Iterator<Item = CalamityId> + use<> {
        (0..self.class_count() as u16).map(CalamityId::new)
    }

    /// The calamity that the class belongs to. `None` asks for the first one without a class.
    pub fn id_of(&self, handle: Option<CalamityClassHandle>) -> Option<CalamityId> {
        self.ids().find(|&id| self.class(ClassKey::Index(id)).and_then(|class| class.handle) == handle)
    }

    /// Before 0.30 the save cannot reconnect these contagions. Keep an
    /// empty file slot so helpers still resolve later records by index,
    /// and reject the record before acquiring unit references or media.
    pub fn stage_restore(&self, record: CalamityHead, version: (u32, u32)) -> Option<CalamityHead> {
        let class = self.class(ClassKey::Handle(record.links.class))?;
        (version >= (0, 30)
            || !matches!(
                class.kind,
                Some(Calamity::kCalamityPlague | Calamity::kCalamityLeprosy | Calamity::kCalamityFire)
            ))
        .then_some(record)
    }
}

impl Calamities {
    fn record_start(&self, class: &ClassSnapshot, fields: &EeCalamityFields, started: bool) {
        if self.recording.active() {
            let mut r = super::capture_rec::Bytes::default();
            r.i32(cc::kind_number(class.kind).into())
                .u32(fields.player_number)
                .f32(fields.time_alive)
                .u32(u32::from(started));
            self.recording.commit(super::capture_rec::tag(b"CALS"), &r.0);
        }
    }
}

/// Capture services shared across cast callbacks.
#[derive(Debug, Default)]
pub struct Calamities {
    /// Capture for this session, including casts during a staged load.
    pub recording: Arc<crate::app::capture::Recording>,
    pub(super) cast_depth: std::sync::atomic::AtomicUsize,
}

/// The casts live beside their unit references and contagion helpers. A handle
/// names one cast in its world for good, whichever list holds the record.
#[derive(Debug, Default)]
pub struct ActiveCasts {
    active: Vec<ActiveRecord>,
    /// Casts between their target binding and their activation or release. Only the
    /// operation that staged one removes it, so clearing the world leaves them.
    staged: Vec<CastRecord>,
    pub(crate) keys: crate::ids::KeyIssuer<CastHandle>,
}

/// A cast outside the active list. No borrow of a record may span the delivery
/// of an output: whoever receives it finds the record by its handle.
#[derive(Debug)]
struct CastRecord {
    handle: CastHandle,
    head: Box<CalamityHead>,
}

impl ActiveCasts {
    fn issue(&mut self, head: Box<CalamityHead>) -> CastRecord {
        CastRecord { handle: self.keys.issue(), head }
    }

    fn stage(&mut self, head: Box<CalamityHead>) -> CastHandle {
        let record = self.issue(head);
        let handle = record.handle;
        self.staged.push(record);
        handle
    }

    fn unstage(&mut self, handle: CastHandle) -> CastRecord {
        let index = self.staged.iter().position(|cast| cast.handle == handle).expect("staged cast");
        self.staged.remove(index)
    }

    /// The record of a cast that is active, starting or being released.
    pub fn get(&self, handle: CastHandle) -> Option<&CalamityHead> {
        let staged = self.staged.iter().map(|cast| (cast.handle, &*cast.head));
        let active = self.active.iter().map(|cast| (cast.handle, &*cast.head));
        staged.chain(active).find_map(|(key, head)| (key == handle).then_some(head))
    }

    pub fn head(&self, handle: CastHandle) -> &CalamityHead {
        self.get(handle).expect("live cast")
    }

    pub fn head_mut(&mut self, handle: CastHandle) -> &mut CalamityHead {
        let staged = self.staged.iter_mut().map(|cast| (cast.handle, &mut *cast.head));
        let active = self.active.iter_mut().map(|cast| (cast.handle, &mut *cast.head));
        staged.chain(active).find_map(|(key, head)| (key == handle).then_some(head)).expect("live cast")
    }
}

/// A disaster borrows its class for one dispatch. A unit spell carries a
/// snapshot between phases. Both publish to the same active slot, but each
/// owns a different subset of the links across a callback.
pub(super) type DisasterStep<'a> = CastStep<'a, &'a ClassSnapshot>;
pub(super) type UnitSpell<'a> = CastStep<'a, ClassSnapshot>;

#[cfg(not(test))]
enum StoppingSpell<'a> {
    Warp { step: UnitSpell<'a>, complex: Option<UnitHandle> },
    Infection(UnitSpell<'a>),
}

pub(super) struct CastStep<'a, C> {
    pub(super) owner: &'a dyn GameWorld,
    pub(super) class: C,
    pub(super) handle: CastHandle,
    pub(super) capture: bool,
    pub(super) fields: EeCalamityFields,
    pub(super) links: EeCalamityLinks,
    pub(super) tile: EeCalamityTile,
    active: Option<(&'a Calamities, usize)>,
}

pub(super) trait CastWrite {
    fn write(&self, head: &mut CalamityHead);
}

impl<'a, C> CastStep<'a, C> {
    pub(super) fn read(
        owner: &'a dyn GameWorld,
        class: C,
        handle: CastHandle,
        head: &CalamityHead,
        capture: bool,
    ) -> Self {
        Self {
            owner,
            class,
            handle,
            capture,
            fields: head.fields,
            links: head.links,
            tile: head.tail.tile_place_holder1,
            active: None,
        }
    }
}

#[cfg(test)]
impl<'a> DisasterStep<'a> {
    pub(super) fn fixture(owner: &'a dyn GameWorld, class: &'a ClassSnapshot, links: EeCalamityLinks) -> Self {
        let mut head = CalamityHead::empty();
        head.links = links;
        Self::read(owner, class, CastHandle::fixture(1), &head, false)
    }
}

impl CastWrite for DisasterStep<'_> {
    fn write(&self, head: &mut CalamityHead) {
        // Camera projection may have updated the viewer's shake strength.
        let factor = head.fields.epicenter_factor;
        head.fields = self.fields;
        head.fields.epicenter_factor = factor;
        head.links.target_unit = self.links.target_unit;
        head.links.target_location = self.links.target_location;
        head.links.rectangle = self.links.rectangle;
        head.links.effect_handle = self.links.effect_handle;
    }
}

#[cfg(test)]
impl<'a> UnitSpell<'a> {
    pub(super) fn fixture(owner: &'a dyn GameWorld, class: &ClassSnapshot, links: EeCalamityLinks) -> Self {
        let mut head = CalamityHead::empty();
        head.links = links;
        Self::read(owner, *class, CastHandle::fixture(1), &head, false)
    }
}

impl CastWrite for UnitSpell<'_> {
    fn write(&self, head: &mut CalamityHead) {
        head.fields = self.fields;
        head.links.effect_handle = self.links.effect_handle;
        // Only warp moves its target. Infection can reenter unit processing
        // and must leave the live location and both sound nodes alone.
        if self.class.kind == Some(Calamity::kCalamityTimeWarp) {
            head.links.target_location = self.links.target_location;
        }
    }
}

impl<C> CastStep<'_, C>
where
    Self: CastWrite,
{
    /// Start publishes the pending record immediately after it returns.
    /// A registered cast can be observed again during the next effect.
    pub(super) fn commit(&self, sim_world: &mut crate::World) {
        if self.active.is_some() {
            self.owner.update_in(sim_world, |world| self.commit_in(world));
        }
    }

    pub(super) fn commit_in(&self, world: &mut crate::World) {
        if let Some((_, slot)) = self.active {
            world.active_casts.edit_order(slot, self.handle, |head| self.write(head));
        }
    }
}

/// Every active record has one stable identity, including restored casts.
#[derive(Debug)]
struct ActiveRecord {
    handle: CastHandle,
    kind: Calamity,
    head: Box<CalamityHead>,
    /// Whether its sounds are stopped at its release.
    media: bool,
}

const DISASTERS: &[Calamity] = &[
    Calamity::kCalamityEarthquake,
    Calamity::kCalamityVolcano,
    Calamity::kCalamityMeteorStorm,
    Calamity::kCalamityHurricane,
];

const INFECTIONS: &[Calamity] = &[
    Calamity::kCalamityFire,
    Calamity::kCalamityPlague,
    Calamity::kCalamityLeprosy,
    Calamity::kCalamityAreaEffect,
    Calamity::kCalamityAEExtraDamage,
    Calamity::kCalamityAEMindControl,
];

/// These orders keep their sounds until release, including after save repair.
const MEDIA_ORDERS: &[Calamity] = &[
    Calamity::kCalamityCloaking,
    Calamity::kCalamityMorale,
    Calamity::kCalamityLogicBomb,
    Calamity::kCalamityDropObject,
    Calamity::kCalamityTeleport,
    Calamity::kCalamityTimeWarp,
];

impl ClassSnapshot {
    fn owns_media(&self) -> bool {
        self.kind
            .is_some_and(|kind| DISASTERS.contains(&kind) || INFECTIONS.contains(&kind) || MEDIA_ORDERS.contains(&kind))
    }
}

impl ClassSnapshot {
    pub fn is_simulation_order(&self) -> bool {
        self.owns_media()
            || matches!(
                self.kind,
                Some(
                    Calamity::kCalamitySpecialAttack
                        | Calamity::kCalamitySpecialLocation
                        | Calamity::kCalamityConscription
                        | Calamity::kCalamityLineOfSight
                )
            )
    }
}

impl ActiveRecord {
    fn new(CastRecord { handle, head }: CastRecord, class: &ClassSnapshot, media_loaded: bool) -> Self {
        let kind = class.kind.expect("a simulation order has a kind");
        Self { handle, kind, head, media: media_loaded && class.owns_media() }
    }
}

type OrderSnapshot = (CastHandle, Calamity, EeCalamityFields, EeCalamityLinks);

impl ActiveCasts {
    /// The save and capture readers name the cast by the handle this returns.
    pub fn activate_order(&mut self, head: Box<CalamityHead>, class: &ClassSnapshot) -> (CastHandle, u32) {
        let record = self.issue(head);
        self.push(record, class)
    }

    fn activate(&mut self, handle: CastHandle, class: &ClassSnapshot) -> (CastHandle, u32) {
        let record = self.unstage(handle);
        self.push(record, class)
    }

    fn push(&mut self, record: CastRecord, class: &ClassSnapshot) -> (CastHandle, u32) {
        assert!(class.is_simulation_order());
        debug_assert!(class.owns_media() || class.assets().next().is_none());
        assert_eq!(record.head.links.class, class.handle);
        let (handle, slot) = (record.handle, self.active.len() as u32);
        self.active.push(ActiveRecord::new(record, class, true));
        (handle, slot)
    }

    pub(crate) fn order(&self, slot: usize) -> Option<OrderSnapshot> {
        let record = self.active.get(slot)?;
        let head = &record.head;
        Some((record.handle, record.kind, head.fields, head.links))
    }

    pub(super) fn clear_effect(&mut self, slot: usize, handle: CastHandle) {
        self.edit_order(slot, handle, |head| head.links.effect_handle.value = 0);
    }

    fn edit_order(&mut self, slot: usize, handle: CastHandle, edit: impl FnOnce(&mut CalamityHead)) {
        let current = &mut self.active[slot];
        assert_eq!(current.handle, handle);
        edit(&mut current.head);
    }
}

impl Calamities {
    fn disaster_step<'a>(
        &'a self,
        owner: &'a dyn GameWorld,
        class: &'a ClassSnapshot,
        slot: usize,
        snapshot: OrderSnapshot,
    ) -> DisasterStep<'a> {
        let (handle, _, fields, links) = snapshot;
        DisasterStep {
            owner,
            class,
            handle,
            capture: self.recording.active(),
            fields,
            links,
            tile: Default::default(),
            active: Some((self, slot)),
        }
    }

    fn unit_spell_in<'a>(
        &'a self,
        world: &crate::World,
        owner: &'a dyn GameWorld,
        class: &ClassSnapshot,
        slot: usize,
    ) -> UnitSpell<'a> {
        let record = &world.active_casts.active[slot];
        let mut step = UnitSpell::read(owner, *class, record.handle, &record.head, self.recording.active());
        step.active = Some((self, slot));
        step
    }

    #[cfg(not(test))]
    fn dispatch_stop(
        &self,
        owner: &dyn GameWorld,
        slot: usize,
        snapshot: OrderSnapshot,
        unit_spell: Option<StoppingSpell<'_>>,
        sim_world: &mut crate::World,
    ) {
        let (handle, kind, fields, links) = snapshot;
        if DISASTERS.contains(&kind) {
            let class = sim_world.calamity_classes.class(ClassKey::Handle(links.class)).expect("live disaster class");
            let mut step = self.disaster_step(owner, &class, slot, snapshot);
            match kind {
                Calamity::kCalamityEarthquake => super::calamity_quake::stop(&mut step, sim_world),
                Calamity::kCalamityHurricane | Calamity::kCalamityVolcano => {
                    super::calamity_hurricane::stop(&mut step, sim_world)
                }
                _ => {}
            }
            step.commit(sim_world);
        } else if let Some(stop) = unit_spell {
            match stop {
                StoppingSpell::Warp { mut step, complex } => {
                    if let Some(complex) = complex {
                        super::calamity_warp::stop(&mut step, complex, sim_world);
                        step.commit(sim_world);
                    }
                    OrderMedia::StopSounds { handle }.emit(owner, sim_world);
                }
                StoppingSpell::Infection(mut step) => {
                    super::calamity_disease::stop(&mut step, sim_world);
                    step.commit(sim_world);
                }
            }
        } else if kind == Calamity::kCalamityTeleport {
            OrderMedia::StopSounds { handle }.emit(owner, sim_world);
        } else if matches!(
            kind,
            Calamity::kCalamityLogicBomb | Calamity::kCalamityDropObject | Calamity::kCalamityMorale
        ) {
            let cast = Some((slot, handle));
            if kind == Calamity::kCalamityMorale {
                let class = sim_world.calamity_classes.class(ClassKey::Handle(links.class)).expect("live morale class");
                if let Some(target) = links.target_unit {
                    super::calamity_orders::EffectEnd::Morale {
                        target,
                        positive: class.positive,
                        applied: fields.bool_place_holder1,
                        effect: links.effect_handle.value,
                    }
                    .retire(cast)
                    .finish(owner, self.recording.active(), sim_world);
                }
            } else {
                if kind == Calamity::kCalamityDropObject {
                    let class =
                        sim_world.calamity_classes.class(ClassKey::Handle(links.class)).expect("live drop class");
                    super::calamity_drop::perform(owner, &links, &class, sim_world);
                }
                let end = super::calamity_orders::EffectEnd::Visual(links.effect_handle.value).retire(cast);
                match links.target_unit.filter(|_| kind == Calamity::kCalamityLogicBomb) {
                    Some(target) => super::calamity_bomb::restore(owner, target, end, &self.recording, sim_world),
                    None => end.finish(owner, self.recording.active(), sim_world),
                }
            }
            OrderMedia::StopSounds { handle }.emit(owner, sim_world);
        }
        if self.recording.active() {
            OrderObservation::Stopped { handle }.emit(owner, sim_world);
        }
    }

    /// Release links while retaining the caller's slot.
    #[cfg(not(test))]
    pub fn release_order(&self, owner: &dyn GameWorld, slot: usize, sim_world: &mut crate::World) -> bool {
        self.release(owner, ReleaseScope::Keep(slot), sim_world)
    }

    /// Ordinary holder decrements stay with the link lookup. Final unit
    /// destruction and sounds run outside the edit while that link is still visible.
    fn release(&self, owner: &dyn GameWorld, mut scope: ReleaseScope<'_>, sim_world: &mut crate::World) -> bool {
        use std::ops::ControlFlow::{Break, Continue};
        enum Pause {
            #[cfg(not(test))]
            Stop(StopEvent),
            #[cfg(not(test))]
            Sight(CastHandle, super::calamity_orders::SightChange),
            Final(crate::units::FinalRelease),
            Sounds(CastHandle, Release),
        }
        let mut pass = None;
        #[cfg(not(test))]
        let mut sight: Option<(CastHandle, super::calamity_orders::SightChange)> = None;
        let mut destruction = Destruction::default();
        let mut pending = None;
        loop {
            // A failed start or repair still owns a detached record. Run
            // sounds there, entering the arena only to release live links.
            if let ReleaseScope::Pending { handle } = &scope {
                loop {
                    let head = sim_world.active_casts.head_mut(*handle);
                    match destruction.advance(&mut head.links) {
                        Some(link @ Release::Unit(_)) => {
                            pending = Some(link);
                            break;
                        }
                        Some(sounds) => sounds.present(owner, *handle, sim_world),
                        None => {
                            sim_world.active_casts.unstage(*handle);
                            return true;
                        }
                    }
                }
            }
            #[cfg(not(test))]
            let mut spell = None;
            let next = owner.update_in(sim_world, |world| {
                #[cfg(not(test))]
                if let Some((handle, mut change)) = sight.take() {
                    change.apply_in(world);
                    return Continue(Pause::Sight(handle, change));
                }
                if pass.is_none() {
                    pass = scope.begin(&world.active_casts);
                }
                let Some(pass) = &mut pass else { return Break(false) };
                #[cfg(not(test))]
                if let Some(stop) = pass.advance_stop(world, self.recording.active()) {
                    if let StopEvent::Dispatch { slot, snapshot: (handle, kind, _, links), .. } = stop {
                        if kind == Calamity::kCalamityTimeWarp || INFECTIONS.contains(&kind) {
                            let class = world
                                .calamity_classes
                                .class(ClassKey::Handle(links.class))
                                .expect("live unit spell class");
                            let mut step = self.unit_spell_in(world, owner, &class, slot);
                            spell = Some(if kind == Calamity::kCalamityTimeWarp {
                                let complex = super::calamity_warp::prepare_stop(world, &mut step);
                                StoppingSpell::Warp { step, complex }
                            } else {
                                StoppingSpell::Infection(step)
                            });
                        } else if kind == Calamity::kCalamityTeleport {
                            super::calamity_teleport::stop(world, links.caster_unit);
                        } else if kind == Calamity::kCalamityLineOfSight {
                            let class =
                                world.calamity_classes.class(ClassKey::Handle(links.class)).expect("live sight class");
                            if let Some(change) = super::calamity_orders::SightChange::prepare(
                                world,
                                links.caster_unit,
                                false,
                                class.sight_bonus,
                            ) {
                                return Continue(Pause::Sight(handle, change));
                            }
                        }
                    }
                    return Continue(Pause::Stop(stop));
                }
                let slots = &mut pass.links;
                while slots.start < slots.end {
                    let (head, handle, media) = match &scope {
                        ReleaseScope::Pending { handle } => (world.active_casts.head_mut(*handle), *handle, true),
                        _ => {
                            let Some(entry) = world.active_casts.active.get_mut(slots.start) else {
                                return Break(false);
                            };
                            (&mut *entry.head, entry.handle, entry.media)
                        }
                    };
                    match pending.take().or_else(|| destruction.advance(&mut head.links)) {
                        Some(Release::Unit(unit)) => {
                            if let Some(last) = crate::units::FinalRelease::take(world, Some(unit)) {
                                return Continue(Pause::Final(last));
                            }
                        }
                        Some(action) if media => return Continue(Pause::Sounds(handle, action)),
                        Some(_) => {}
                        None => {
                            slots.start += 1;
                            destruction = Destruction::default();
                        }
                    }
                }
                scope.finish(&world.calamity_classes, &mut world.active_casts);
                Break(true)
            });
            match next {
                Break(found) => return found,
                #[cfg(not(test))]
                Continue(Pause::Sight(handle, change)) => {
                    sight = change.deliver(owner, sim_world).map(|change| (handle, change));
                    if sight.is_none() && self.recording.active() {
                        OrderObservation::Stopped { handle }.emit(owner, sim_world);
                    }
                }
                #[cfg(not(test))]
                Continue(Pause::Stop(StopEvent::Cloak(callback))) => callback.deliver(owner, sim_world),
                #[cfg(not(test))]
                Continue(Pause::Stop(StopEvent::Stopped(handle))) => {
                    OrderObservation::Stopped { handle }.emit(owner, sim_world)
                }
                #[cfg(not(test))]
                Continue(Pause::Stop(StopEvent::Observe(handle))) => {
                    OrderObservation::Stopping { handle }.emit(owner, sim_world)
                }
                #[cfg(not(test))]
                Continue(Pause::Stop(StopEvent::Dispatch { slot, snapshot, observe })) => {
                    if observe {
                        OrderObservation::Stopping { handle: snapshot.0 }.emit(owner, sim_world);
                    }
                    self.dispatch_stop(owner, slot, snapshot, spell, sim_world);
                }
                Continue(Pause::Final(last)) => {
                    #[cfg(not(test))]
                    last.finish(owner, sim_world);
                    #[cfg(test)]
                    panic!("fixture must retain its own holder: {last:?}");
                }
                Continue(Pause::Sounds(handle, action)) => action.present(owner, handle, sim_world),
            }
        }
    }

    /// Stop the original prefix before releasing any of its links. A nested
    /// cast appended during teardown stays ahead of the repaired file records.
    #[cfg(not(test))]
    fn replace_orders(
        &self,
        owner: &dyn GameWorld,
        restored: Option<&mut RepairedCasts>,
        sim_world: &mut crate::World,
    ) {
        self.release(owner, ReleaseScope::Replace { count: 0, restored }, sim_world);
    }

    /// Standalone sessions must also release orders that never reached an update.
    #[cfg(not(test))]
    pub fn destroy_orders(&self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        self.replace_orders(owner, None, sim_world);
    }
}

impl EeCalamityFields {
    /// The two saved flags are independent. A long tick can cross both
    /// thresholds, and a restored cast may already have crossed either one.
    fn teleport_steps(&self, class: &ClassSnapshot, alive: bool) -> Option<impl Iterator<Item = TeleportStep> + use<>> {
        if !alive {
            return None;
        }
        let hold = class.teleport_hold_time as f32;
        let due_hold = self.time_alive >= hold && !self.bool_place_holder1;
        let due_jump = self.time_alive >= class.lifetime - hold && !self.bool_place_holder2;
        Some([due_hold.then_some(TeleportStep::Hold), due_jump.then_some(TeleportStep::Jump)].into_iter().flatten())
    }

    fn finish_teleport_step(&mut self, step: TeleportStep) {
        match step {
            TeleportStep::Hold => self.bool_place_holder1 = true,
            TeleportStep::Jump => self.bool_place_holder2 = true,
        }
    }
}

#[path = "calamity_unit_tick.rs"]
mod unit_tick;

/// Repaired orders wait outside the world until the contagion links and the
/// destination world are installed. Keep holes in file order until then. A load
/// that is given up drops the records with this list.
#[must_use]
pub struct RepairedCasts(Vec<Option<CastRecord>>);

impl RepairedCasts {
    pub fn repair(owner: &dyn GameWorld, records: Vec<Option<CalamityHead>>, sim_world: &mut crate::World) -> Self {
        Self(records.into_iter().map(|record| Self::repair_one(owner, record?, sim_world)).collect())
    }

    fn repair_one(owner: &dyn GameWorld, record: CalamityHead, sim_world: &mut crate::World) -> Option<CastRecord> {
        let class = sim_world.calamity_classes.class(ClassKey::Handle(record.links.class))?;
        let request = CastBinding::Saved { class: &class, head: Box::new(record) };
        let (_, BoundCast::Prepared(PreparedCast { handle, missing_link, .. })) = request.acquire(owner, sim_world)?
        else {
            unreachable!("save repair never registers the cast");
        };
        if missing_link {
            let db = sim_world.shared.environment.calamities.clone();
            db.release(owner, ReleaseScope::Pending { handle }, sim_world);
            return None;
        }
        match class.kind.map_or(cc::Playback::Silent, cc::sound_mode) {
            cc::Playback::Node => OrderMedia::StartSound { handle }.emit(owner, sim_world),
            cc::Playback::AtTarget => OrderMedia::PlayAtTarget { handle }.emit(owner, sim_world),
            cc::Playback::Silent => {}
        }
        Some(sim_world.active_casts.unstage(handle))
    }

    /// Use the save's player bucket, never an unrelated unit with the same
    /// low bits. A published roster is authoritative during game restore.
    /// A cast outlives its caster, so a dead unit comes from the save's ghosts.
    fn retain_saved(world: &mut crate::World, id: u32) -> Option<UnitHandle> {
        let slot = (id >> 24) as usize;
        let player = match crate::world::WorldView::from_world(world) {
            Some(view) if slot < view.num_players() as usize => view.player(slot).map(|player| player.key()),
            Some(_) => return None,
            None => crate::ids::PlayerId::from_index(slot).and_then(|player| world.player_key(player)),
        };
        let live = player
            .and_then(|player| crate::units::player_units::player_unit_in(world, player, id))
            .and_then(|unit| unit.key());
        let unit = live.or_else(|| crate::units::world_save::held_ghost(world, id))?;
        let key = world.units().id_of_handle(unit)?;
        world.units_mut().add_holder(key).expect("saved unit holder");
        Some(unit)
    }

    pub fn handles(&self) -> Vec<Option<CastHandle>> {
        self.0.iter().map(|record| record.as_ref().map(|cast| cast.handle)).collect()
    }

    /// What a contagion helper keeps of the repaired cast at each file index.
    pub fn sources(&self, classes: &CalamityClasses) -> Vec<Option<super::contagion_store::HelperSource>> {
        let source = |cast: &CastRecord| {
            let class = classes.class(ClassKey::Handle(cast.head.links.class)).expect("repaired calamity class");
            super::contagion_store::HelperSource {
                calamity: Some(cast.handle),
                functor: class.functor_handle,
                class_flags: class.class_flags,
            }
        };
        self.0.iter().map(|record| record.as_ref().map(source)).collect()
    }

    /// Replace the old manager only when world installation reaches the
    /// calamity phase. Moving registrations preserves every repaired helper link.
    #[cfg(not(test))]
    pub fn install(&mut self, owner: &dyn GameWorld, db: &Calamities, sim_world: &mut crate::World) {
        let restored = self.0.iter().flatten().count();
        db.replace_orders(owner, Some(self), sim_world);
        for cloak in ActiveCasts::restored_cloaks(sim_world, restored) {
            cloak.install(owner, sim_world);
        }
    }
}

impl ActiveCasts {
    /// Only the last `restored` records came from the file. A nested cast launched
    /// during teardown already owns its area. Preserve file order for effect slots.
    fn restored_cloaks(world: &crate::World, restored: usize) -> Vec<super::calamity_cloak::Cloak> {
        use super::calamity_cloak::{generated, Cloak};
        let casts = &world.active_casts.active;
        let first = casts.len() - restored;
        let mut available = std::collections::BTreeMap::new();
        let mut missing = Vec::new();
        for (index, cast) in casts.iter().enumerate() {
            if cast.kind != Calamity::kCalamityCloaking {
                continue;
            }
            let Some(caster) = cast.head.links.caster_unit else { continue };
            // Each cast releases one area. Account for the live prefix first,
            // then reuse each area supplied by the archive at most once.
            let count = available.entry(caster).or_insert_with(|| {
                world.units().get_by_handle(caster).map_or(0, |unit| generated(world, unit).count())
            });
            if *count > 0 {
                *count -= 1;
            } else if index >= first {
                missing.extend(Cloak::saved(world, Some(caster)));
            }
        }
        missing
    }

    pub(crate) fn stage_cloaks(world: &mut crate::World) -> Result<(), &'static str> {
        for cloak in Self::restored_cloaks(world, world.active_casts.active_count()) {
            cloak.stage(world)?;
        }
        Ok(())
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &CalamityHead> {
        self.active.iter().map(|entry| &*entry.head)
    }

    /// The most recently added live instance, in the same order used for saves.
    pub fn last_active(&self, class_enum: Calamity) -> Option<CastHandle> {
        self.active.iter().rev().find_map(|entry| (entry.kind == class_enum).then_some(entry.handle))
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    pub fn active_handle(&self, index: usize) -> Option<CastHandle> {
        self.active.get(index).map(|entry| entry.handle)
    }

    pub fn sync_checksum(&self) -> i32 {
        self.active.iter().fold(0i32, |sum, record| {
            let head = &record.head;
            let at = head.links.target_location;
            let tile = head.tail.tile_place_holder1;
            sum.wrapping_add(checksum(&head.fields, [at.x, at.y, at.z], [tile.x, tile.y]))
        })
    }

    pub fn active_handles(&self) -> Vec<CastHandle> {
        self.active.iter().map(|entry| entry.handle).collect()
    }

    pub fn is_active(&self, class_enum: Calamity) -> bool {
        self.active.iter().any(|entry| class_enum == entry.kind)
    }

    pub fn remove_active(&mut self, index: usize) {
        self.active.remove(index);
    }

    /// Wholesale World::clear drains the whole arena, including all holders.
    /// Forget links into it without running final releases during the borrow.
    pub(crate) fn discard_orders(&mut self) {
        self.clear_active();
    }

    pub fn clear_active(&mut self) {
        self.active.clear();
    }
}

#[test]
fn calamities_keep_database_holes_and_restore_order_per_world() {
    const CLOAKING: Calamity = Calamity::kCalamityCloaking;
    const HURRICANE: Calamity = Calamity::kCalamityHurricane;
    let mut a = crate::World::new();
    let b = crate::World::new();
    let index = &mut a.calamity_classes;
    let handle = Some(CalamityClassHandle::fixture(17));
    let row = ClassSnapshot { handle, kind: Some(CLOAKING), ..Default::default() };
    index.replace_classes(vec![None, Some(row)]);
    assert!(index.class(ClassKey::Index(CalamityId::new(0))).is_none());
    assert_eq!(index.id_of(None), Some(CalamityId::new(0)));
    assert_eq!(index.id_of(handle), Some(CalamityId::new(1)));
    assert_eq!(index.class(ClassKey::Index(CalamityId::new(1))).unwrap().kind, Some(CLOAKING));
    assert_eq!(index.class(ClassKey::Handle(handle)).unwrap().handle, handle);
    assert!(b.calamity_classes.class(ClassKey::Handle(handle)).is_none());
    let mut add = |kind: Calamity| {
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = row.handle;
        head.fields.player_number = kind as u32;
        a.active_casts.activate_order(head, &ClassSnapshot { kind: Some(kind), ..row }).0
    };
    add(CLOAKING);
    let second = add(HURRICANE);
    let third = add(CLOAKING);
    assert_eq!(a.active_casts.last_active(CLOAKING), Some(third));
    a.active_casts.remove_active(0);
    assert_eq!(a.active_casts.active_handles(), [second, third]);
    // Each empty record contributes two missing unit IDs (-1 each).
    assert_eq!(a.active_casts.sync_checksum(), 4 + 23 - 4);
    assert!(a.active_casts.is_active(CLOAKING));
    assert_eq!(a.active_casts.last_active(HURRICANE), Some(second));
    assert!(!b.active_casts.is_active(CLOAKING));
    a.active_casts.remove_active(1);
    assert!(!a.active_casts.is_active(CLOAKING));
    assert_eq!(a.active_casts.last_active(CLOAKING), None);
    a.active_casts.clear_active();
    assert!(a.active_casts.active_handle(0).is_none());
    let index = &mut a.calamity_classes;
    index.unload();
    assert!(!index.loaded());
    assert!(index.class(ClassKey::Handle(handle)).is_none());

    let owner = crate::world::game_hooks::WorldAccess::new(a);
    owner.update(|w| {
        w.calamity_classes.replace_classes(vec![Some(row)]);
        assert_eq!(w.calamity_classes.class_count(), 1);
    });
}

#[cfg(test)]
#[path = "calamity_record_tests.rs"]
mod tests;
