//! The contagion manager and its helpers whole (`EEContagionManager`, `EEContagionHelper`; calamities lane, round 4):
//! the helpers' ids, timers, held units (by handle, each referenced), loaded unit ids, functors and calamities; the
//! manager's helper list, next id and loaded calamity indexes; every member function: creating, finding, destroying
//! and swapping, a unit's infection and cure bookkeeping, the update and spread, the checksums, the out-of-sync dump, `Load`, `Save` and `RestorePointers`.
//!
//! Live spells use [`ContagionRuntime`]. Archives and pointer repair additionally use [`ContagionIo`].
//! Plain unit and player reads use the simulation arena.
//!
//! The manager owns its helpers by value. Dropping it frees them without the world's release (no cure, no unit
//! dereferenced), as the original's destructor left them; `DestroyContagionHelper` and `Load`'s clear release them.

// the record keeps the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::ids::{CastHandle, ContagionFunctorHandle, PlayerHandle, UnitHandle};
use crate::tech::contagion::{
    self, EeContagionParams, EE_CONTAGION_ALLIES_ONLY, EE_CONTAGION_BLOCKED_BY_IMMUNITY, EE_CONTAGION_SKIPS_SPREAD,
};
use crate::tech::contagion_save::{
    helper_checksum, helper_load, helper_save, manager_load, manager_save, ContagionFile, ContagionNumber,
    EeContagionHelperFields, ManagerLoad, ManagerSave,
};
use ee_base::fs::FileHandle;

/// The capture's contagion events (`EEContagionCaptureOp`, ee/EETechCapture.h) the store sends itself.
const EVENT_SPREAD: i32 = 1;
const EVENT_CANDIDATE: i32 = 3;
pub const EE_CONTAGION_EVENT_UPDATE_UNITS: i32 = 2;
pub const EE_CONTAGION_EVENT_NEW: i32 = 4;
pub const EE_CONTAGION_EVENT_APPLY: i32 = 5;
pub const EE_CONTAGION_EVENT_REMOVE: i32 = 6;
pub const EE_CONTAGION_EVENT_FUNCTOR_UPDATE: i32 = 10;

/// What a unit handle's plain members say (the world views' reads).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContagionUnit {
    /// `mHitPoints > 0`.
    pub alive: bool,
    /// `mComplexUnit`.
    pub complex: Option<UnitHandle>,
    /// `mUnitID`.
    pub id: u32,
    /// `mPlayer`.
    pub player: Option<PlayerHandle>,
}

/// Read the arena once. The snapshot contains no references, so later
/// operations may move or destroy either unit.
pub fn unit_in(world: &crate::World, unit: Option<UnitHandle>) -> ContagionUnit {
    let Some(u) = world.units().get_by_handle(unit) else { return ContagionUnit::default() };
    ContagionUnit {
        alive: u.unit.mHitPoints > 0,
        complex: u.unit.mComplexUnit.and_then(|id| world.units().key_of(id)),
        id: u.rts.mUnitID,
        player: u.rts.mPlayer.and_then(|id| world.player_key(id)),
    }
}

/// Read the near player's relation to the held unit's player.
pub fn enemies_in(world: &crate::World, player: Option<PlayerHandle>, other_player: Option<PlayerHandle>) -> bool {
    let (Some(pid), Some(oid)) = (world.player_id_of_addr(player), world.player_id_of_addr(other_player)) else {
        return false;
    };
    let (Some(p), Some(o)) = (world.player(pid), world.player(oid)) else { return false };
    p.saved.mEnemies.get(o.rts.mPlayerID as usize).copied().unwrap_or(0) != 0
}

pub fn held_distance_in(world: &crate::World, unit: Option<UnitHandle>, other: UnitHandle) -> f32 {
    use ee_base::math::types::GeTransformation;
    let units = world.units();
    let held = units.get_by_handle(unit).and_then(|u| units.get(u.unit.mComplexUnit?));
    let at = |unit: Option<&crate::world::unit::Unit>| {
        unit.map_or(GeTransformation { m: [[0.; 4]; 4] }, |u| u.physical_model.location)
    };
    at(held).distance_squared_to(&at(units.get_by_handle(other)))
}

/// One CONT record entry in its original field order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContagionEvent {
    pub tag: i32,
    pub unit: i32,
    pub result: i32,
    pub x: f32,
    pub y: f32,
}

/// Live spell records. Unit access goes through the session world.
pub trait ContagionRuntime {
    /// Class flags are fixed at creation or pointer repair, before live swaps.
    #[cfg(test)]
    fn class_flags(&mut self, calamity: Option<CastHandle>) -> u32;
    fn functor(
        &self,
        id: Option<ContagionFunctorHandle>,
        sim_world: &crate::World,
    ) -> super::contagion_functor::ContagionFunctor;
    #[cfg(not(test))]
    fn cast(&self, calamity: Option<CastHandle>, sim_world: &crate::World) -> super::contagion_functor::Cast;
    /// The class timer and the individual cast timer are updated together.
    #[cfg(not(test))]
    fn update_timers(
        &mut self,
        functor: Option<ContagionFunctorHandle>,
        calamity: Option<CastHandle>,
        elapsed: f32,
        sim_world: &mut crate::World,
    );
    /// Publish cast timers before damage or conversion can reenter gameplay.
    /// Archive-backed records already expose their timer changes in place.
    fn timers_updated(&mut self, _elapsed: f32, _sim_world: &mut crate::World) {}
    #[cfg(test)]
    fn log(&mut self) -> &mut Vec<String>;
}

/// Archive, pointer repair and out-of-sync operations. Loading clears
/// the current helpers first, which also requires live cure operations.
pub trait ContagionIo: ContagionRuntime {
    /// The calamity's `GetOutOfSynchChecksum`.
    fn calamity_checksum(&mut self, calamity: Option<CastHandle>, sim_world: &crate::World) -> i32;
    /// The calamity's `DumpOutOfSynch` to the file.
    fn calamity_dump(&mut self, calamity: Option<CastHandle>, file: FileHandle, sim_world: &mut crate::World);
    /// The text written to the out-of-sync dump file.
    fn text(&mut self, file: FileHandle, text: &str, sim_world: &mut crate::World);
    /// A number read from or written to the file; the `FSFile` result.
    fn number(&mut self, file: FileHandle, number: ContagionNumber<'_>) -> i32;
}

pub struct ContagionSession<'a, W> {
    owner: &'a dyn GameWorld,
    io: W,
    #[cfg(test)]
    nearby: Vec<UnitHandle>,
}

// Copy the class data before entering gameplay. Only the timer update
// borrows the backing records, and that arithmetic cannot reenter.
#[cfg(not(test))]
impl<W: ContagionRuntime> ContagionSession<'_, W> {
    pub(super) fn infect(
        &self,
        functor: Option<ContagionFunctorHandle>,
        unit: UnitHandle,
        calamity: Option<CastHandle>,
        sim_world: &mut crate::World,
    ) {
        self.io.functor(functor, sim_world).infect(self.owner, unit, self.io.cast(calamity, sim_world), sim_world);
    }
    fn cure(&self, helper: &EeContagionHelper, unit: UnitHandle, flags: u32, sim_world: &mut crate::World) {
        self.io.functor(helper.functor, sim_world).cure_marked(self.owner, unit, flags, sim_world);
    }
    fn functor_update(
        &mut self,
        functor: Option<ContagionFunctorHandle>,
        calamity: Option<CastHandle>,
        elapsed: f32,
        sim_world: &mut crate::World,
    ) {
        self.io.update_timers(functor, calamity, elapsed, sim_world);
    }
}

fn near_area(x: f32, y: f32, radius: f32) -> (i32, i32, i32, i32) {
    use ee_base::math::um::floor;
    (floor(x - radius), floor(y - radius), floor(x + radius), floor(y + radius))
}

impl<'a, W: ContagionRuntime> ContagionSession<'a, W> {
    pub fn new(owner: &'a dyn GameWorld, io: W) -> Self {
        Self {
            owner,
            io,
            #[cfg(test)]
            nearby: Vec::new(),
        }
    }

    fn capture_in(&mut self, world: &mut crate::World, event: ContagionEvent) {
        #[cfg(not(test))]
        world.contagion_event(crate::world::outputs::ContagionEvent::Helper(event));
        #[cfg(test)]
        {
            let _ = world;
            self.io.log().push(format!("event {} {} {}", event.tag, event.unit, event.result));
        }
    }

    fn release(&self, unit: UnitHandle, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_fwd_view::release_unit_ref_in(self.owner, Some(unit), sim_world);
        #[cfg(test)]
        self.owner.update_in(sim_world, |world| {
            let id = world.units().id_of_handle(unit).unwrap();
            assert!(world.units_mut().release_holder(id).unwrap() > 0);
        });
    }

    fn near_in(&self, world: &crate::World, unit: Option<UnitHandle>, radius: f32, out: &mut Vec<UnitHandle>) {
        let Some(complex) = world.units().get_by_handle(unit).and_then(|u| world.units().get(u.unit.mComplexUnit?))
        else {
            return;
        };
        if complex.complex.mContainer.is_some() {
            return;
        }
        let at = complex.physical_model.location;
        let rect = near_area(at.x(), at.y(), radius);
        #[cfg(not(test))]
        {
            use crate::units::uu_ffi::{collect_matching, RegionFilter};
            let mut near = Vec::new();
            collect_matching(world, rect, RegionFilter::All, &mut near);
            *out = UnitHandle::list(near);
        }
        #[cfg(test)]
        {
            let _ = rect;
            out.extend_from_slice(&self.nearby);
        }
    }

    fn immune_in(&mut self, world: &mut crate::World, record: ContagionUnit) -> bool {
        let Some(effect) = crate::units::rec::unit_in(world, record.complex)
            .and_then(|unit| crate::units::cu_world::immunity_graphic_in(world, unit))
        else {
            return false;
        };
        self.capture_in(
            world,
            ContagionEvent { tag: EE_CONTAGION_EVENT_NEW, unit: record.id as i32, result: 2, ..Default::default() },
        );
        if effect != 0 {
            use crate::world::effects::{EffectPlace, EffectRequest};
            world.emit_effect(EffectRequest {
                graphic_effect: effect as u64,
                place: EffectPlace::Unit {
                    unit: UnitHandle::opt_u64(record.complex),
                    keeps_unit: false,
                    tag_point: 0,
                    goal_index: 0,
                },
            });
        }
        true
    }
}

/// Apply a contagion to the complex part, if the held unit has one.
pub fn mark(units: &mut crate::world::unit::Units, handle: UnitHandle, flags: u32, on: bool) {
    let Some(cx) = units.get_by_handle(handle).and_then(|unit| unit.unit.mComplexUnit) else { return };
    mark_complex(units, cx, flags, on);
}

pub(super) fn mark_complex(units: &mut crate::world::unit::Units, cx: crate::ids::UnitId, flags: u32, on: bool) {
    if let Some(unit) = units.get_mut(cx) {
        if on {
            unit.complex.mCalamityFlags |= flags;
        } else {
            unit.complex.mCalamityFlags &= !flags;
        }
    }
}

use crate::world::game_hooks::GameWorld;

/// Resource identities fixed for this helper's lifetime.
#[derive(Clone, Copy, Debug)]
pub struct InfectionSource {
    pub calamity: Option<CastHandle>,
    pub functor: Option<ContagionFunctorHandle>,
}

enum Origin {
    New(InfectionSource, u32),
    Existing(i32),
}

/// Lend the held units to the caller without retaining an owner or a store
/// borrow across callbacks. The existing slot keeps its position and timers.
#[must_use = "finish the update in the same manager after the callbacks return"]
pub struct ActiveHelper {
    slot: Option<i32>,
    pub helper: EeContagionHelper,
}

impl Origin {
    fn admit(self, world: &mut crate::World, target: Option<UnitHandle>) -> (i32, Option<ActiveHelper>) {
        let mut pending = self.take(&mut world.contagions).expect("active contagion");
        if target.is_some_and(|target| pending.helper.add_in(world.units_mut(), target)) {
            (pending.helper.fields.mHelperID, Some(pending))
        } else {
            // No infection can reenter. Publish the empty or unchanged helper now.
            (pending.finish(&mut world.contagions), None)
        }
    }

    fn take(self, manager: &mut EeContagionManager) -> Option<ActiveHelper> {
        let (helper, slot) = match self {
            Origin::New(source, flags) => (manager.new_helper(source, flags), None),
            Origin::Existing(id) => {
                let slot = manager.helper_mut(id)?;
                let held = EeContagionHelper {
                    fields: slot.fields,
                    functor: slot.functor,
                    calamity: slot.calamity,
                    class_flags: slot.class_flags,
                    units: std::mem::take(&mut slot.units),
                    unit_ids: std::mem::take(&mut slot.unit_ids),
                };
                (held, Some(id))
            }
        };
        Some(ActiveHelper { slot, helper })
    }
}

impl ActiveHelper {
    pub fn finish(self, manager: &mut EeContagionManager) -> i32 {
        let id = self.helper.fields.mHelperID;
        match self.slot {
            Some(slot) => *manager.helper_mut(slot).expect("active contagion helper") = self.helper,
            None => manager.helpers.push(self.helper),
        }
        id
    }
}

/// The cast already holds the target generation during Reset. Admit it
/// before releasing the world, but leave the helper hidden until infection
/// callbacks have returned.
pub(super) fn create_in(
    world: &mut crate::World,
    source: InfectionSource,
    flags: u32,
    target: Option<UnitHandle>,
) -> (i32, Option<ActiveHelper>) {
    Origin::New(source, flags).admit(world, target)
}

/// Hold a selected unit in the same world that checked its allegiance.
/// Finish the helper after infection and before selecting any later unit.
pub(super) fn admit_target(world: &mut crate::World, id: i32, target: UnitHandle) -> Option<ActiveHelper> {
    Origin::Existing(id).admit(world, Some(target)).1
}

#[cfg(test)]
pub(super) use tests::{add_target, create};

/// A cure may reenter unit management. Remove the helper before running it.
pub fn destroy<W: ContagionRuntime>(w: &mut ContagionSession<'_, W>, id: i32, sim_world: &mut crate::World) -> bool {
    if let Some(mut helper) = w.owner.update_in(sim_world, |world| world.contagions.remove(id)) {
        helper.release(w, sim_world);
    }
    true
}

/// One contagion helper (`EEContagionHelper`).
#[derive(Clone, Debug, Default)]
pub struct EeContagionHelper {
    pub fields: EeContagionHelperFields,
    /// The held units (`mUnits`, each referenced).
    pub units: Vec<UnitHandle>,
    /// The loaded unit ids (`mUnitIDs`, until `RestorePointers`).
    pub unit_ids: Vec<u32>,
    /// `mFunctor`.
    pub functor: Option<ContagionFunctorHandle>,
    /// `mCalamity`. None once the helper is released, and in a loaded one until `RestorePointers`.
    pub calamity: Option<CastHandle>,
    class_flags: u32,
}

/// Synchronous observation of a helper temporarily removed from its manager.
/// The unit and calamity handles are valid only during delivery. Copy the
/// ordered membership so observers have no access to the active helper.
#[derive(Debug, PartialEq)]
pub struct ContagionSnapshot {
    pub fields: EeContagionHelperFields,
    pub units: Box<[UnitHandle]>,
    pub calamity: Option<CastHandle>,
}

impl From<&EeContagionHelper> for ContagionSnapshot {
    fn from(helper: &EeContagionHelper) -> Self {
        Self { fields: helper.fields, units: helper.units.as_slice().into(), calamity: helper.calamity }
    }
}

/// The contagion manager (`EEContagionManager`).
#[derive(Clone, Debug, Default)]
pub struct EeContagionManager {
    /// Helpers keep their order for serialization and are identified by ID.
    helpers: Vec<EeContagionHelper>,
    /// `mNextHelperID` (the last id handed out).
    pub next_id: i32,
    /// `mCalamityIndexes` (each loaded helper's calamity index, until `RestorePointers`).
    pub calamity_indexes: Vec<u32>,
}

/// Pointer repair holds even dead units and duplicate IDs. Restore all of
/// a helper's links after its game-owned class data has been resolved.
impl EeContagionHelper {
    fn restore_units(&mut self, world: &mut crate::World) {
        for id in std::mem::take(&mut self.unit_ids) {
            let Some(unit) = crate::units::uu_cases::world_unit_in(world, id) else { continue };
            let Some(key) = world.units().id_of_handle(unit) else { continue };
            mark(world.units_mut(), unit, self.class_flags, true);
            world.units_mut().add_holder(key);
            self.units.push(unit);
        }
    }
}

/// One walk yields a capture sequence and an ordered list of candidates.
/// Both remain private until the last draw. The first admission publishes
/// the entire walk, preserving the original output batch.
#[derive(Default)]
struct Candidates {
    events: Vec<ContagionEvent>,
    units: Vec<UnitHandle>,
}

impl Candidates {
    fn record(&mut self, unit: UnitHandle, id: u32, test: contagion::InfectTest) {
        let result = i32::from(test.type_ok) | (i32::from(test.ally_ok) << 1) | (i32::from(test.takes) << 2);
        self.events.push(ContagionEvent {
            tag: EVENT_CANDIDATE,
            unit: id as i32,
            result,
            x: test.draw,
            y: test.distance,
        });
        if test.takes {
            self.units.push(unit);
        }
    }
}

/// Hold identities across a draw, but measure distance only when the
/// observer has returned. The source list stays fixed until admission.
struct CandidateWalk {
    functor: super::contagion_functor::ContagionFunctor,
    chance: f32,
    radius: f32,
    radius_squared: f32,
    allies_only: bool,
    next_source: usize,
    held: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    nearby: Vec<UnitHandle>,
    index: usize,
    previous: Option<(UnitHandle, u32, f32)>,
    result: Candidates,
}

impl CandidateWalk {
    fn new(params: &EeContagionParams, elapsed: f32, functor: super::contagion_functor::ContagionFunctor) -> Self {
        let chance = params.chance * (elapsed * 0.001);
        let mut result = Candidates::default();
        result.events.push(ContagionEvent { tag: EVENT_SPREAD, x: elapsed, y: chance, ..Default::default() });
        Self {
            functor,
            chance,
            radius: params.radius,
            radius_squared: params.radius * params.radius,
            allies_only: params.flags & EE_CONTAGION_ALLIES_ONLY != 0,
            next_source: 0,
            held: None,
            player: None,
            nearby: Vec::new(),
            index: 0,
            previous: None,
            result,
        }
    }

    fn advance<W: ContagionRuntime>(
        &mut self,
        world: &crate::World,
        w: &ContagionSession<'_, W>,
        sources: &[UnitHandle],
    ) -> Option<(UnitHandle, u32)> {
        if let Some((near, id, draw)) = self.previous.take() {
            let test = contagion::infects(
                true,
                true,
                self.chance,
                self.radius_squared,
                || draw,
                || held_distance_in(world, self.held, near),
            );
            self.result.record(near, id, test);
        }
        loop {
            while let Some(&near) = self.nearby.get(self.index) {
                self.index += 1;
                let target = unit_in(world, Some(near));
                let type_ok = self.functor.can_infect_in(world, near);
                let allowed =
                    !self.allies_only || self.player == target.player || !enemies_in(world, target.player, self.player);
                if type_ok && allowed {
                    return Some((near, target.id));
                }
                self.result.record(
                    near,
                    target.id,
                    contagion::InfectTest { type_ok, ally_ok: false, draw: -1., distance: -1., takes: false },
                );
            }
            self.held = Some(*sources.get(self.next_source)?);
            self.next_source += 1;
            self.nearby.clear();
            w.near_in(world, self.held, self.radius, &mut self.nearby);
            self.player = unit_in(world, unit_in(world, self.held).complex).player;
            self.index = 0;
        }
    }
}

enum SpreadPause {
    Draw { unit: UnitHandle, id: u32 },
    Infect(UnitHandle),
    Flush,
}

struct Spread<'a, 'session, W> {
    helper: &'a mut EeContagionHelper,
    session: &'a mut ContagionSession<'session, W>,
    flags: u32,
    scan: Option<CandidateWalk>,
    pending: std::vec::IntoIter<UnitHandle>,
    skip: bool,
}

impl<W: ContagionRuntime> Spread<'_, '_, W> {
    fn advance(&mut self, world: &mut crate::World) -> Option<SpreadPause> {
        if let Some(scan) = self.scan.as_mut() {
            if let Some((unit, id)) = scan.advance(world, self.session, &self.helper.units) {
                return Some(SpreadPause::Draw { unit, id });
            }
            let candidates = self.scan.take().unwrap().result;
            for event in candidates.events {
                self.session.capture_in(world, event);
            }
            self.pending = candidates.units.into_iter();
        }
        for unit in self.pending.by_ref() {
            if self.helper.admit_in(world, self.session, unit, self.flags) {
                return Some(SpreadPause::Infect(unit));
            }
            // Deliver captures before the next admission can observe any side effects.
            if world.has_outputs() {
                return Some(SpreadPause::Flush);
            }
        }
        if self.skip {
            self.session
                .capture_in(world, ContagionEvent { tag: EE_CONTAGION_EVENT_UPDATE_UNITS, ..Default::default() });
        }
        self.session.capture_in(world, ContagionEvent { tag: EE_CONTAGION_EVENT_FUNCTOR_UPDATE, ..Default::default() });
        None
    }
}

impl EeContagionHelper {
    /// `EEContagionHelper(inFunctor, inCalamity)`: no units, no id, both timers 0.
    pub fn new(functor: Option<ContagionFunctorHandle>, calamity: Option<CastHandle>) -> Self {
        EeContagionHelper {
            fields: EeContagionHelperFields { mHelperID: -1, mTimeSinceLastSpread: 0.0, mTimeSinceLastUpdate: 0.0 },
            functor,
            calamity,
            ..Default::default()
        }
    }

    fn add_in(&mut self, units: &mut crate::world::unit::Units, unit: UnitHandle) -> bool {
        let Some(id) = units.id_of_handle(unit) else { return false };
        let Some(record) = units.get(id) else { return false };
        if self.units.contains(&unit) || record.unit.mHitPoints <= 0 {
            return false;
        }
        let complex = record.unit.mComplexUnit;
        units.add_holder(id).expect("live contagion target");
        if let Some(cx) = complex {
            mark_complex(units, cx, self.class_flags, true);
        }
        self.units.push(unit);
        true
    }

    fn release_at<W: ContagionRuntime>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        index: usize,
        flags: u32,
        sim_world: &mut crate::World,
    ) {
        let unit = self.units[index];
        w.cure(self, unit, flags, sim_world);
        w.release(unit, sim_world);
        self.units.remove(index);
    }

    /// `~EEContagionHelper`: every held unit removed and cured.
    pub fn release<W: ContagionRuntime>(&mut self, w: &mut ContagionSession<'_, W>, sim_world: &mut crate::World) {
        while !self.units.is_empty() {
            self.release_at(w, 0, self.class_flags, sim_world);
        }
        self.calamity = None;
    }

    fn archive(&self, units: &crate::world::unit::Units) -> HelperArchive {
        let ids = self.units.iter().map(|&h| units.get_by_handle(h).map_or(0, |u| u.rts.mUnitID)).collect();
        HelperArchive { fields: self.fields, calamity: self.calamity, ids }
    }

    /// Timers remain local until every callback has returned. A spread uses
    /// the previous update timer, without this tick's elapsed time.
    pub fn update<W: ContagionRuntime>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        params: &EeContagionParams,
        elapsed: f32,
        sim_world: &mut crate::World,
    ) {
        let owner = w.owner;
        let mut since_spread = self.fields.mTimeSinceLastSpread + elapsed;
        let mut since_update = self.fields.mTimeSinceLastUpdate;
        let due = params.spread_time == 0 || since_spread > params.spread_time as f32;
        let skip = due && params.flags & EE_CONTAGION_SKIPS_SPREAD != 0;
        let scan =
            (due && !skip).then(|| CandidateWalk::new(params, since_update, w.io.functor(self.functor, sim_world)));
        let mut spread =
            Spread { helper: self, session: w, flags: params.flags, scan, pending: Default::default(), skip };
        while let Some(pause) = owner.update_in(sim_world, |world| spread.advance(world)) {
            match pause {
                SpreadPause::Draw { unit, id } => {
                    spread.scan.as_mut().unwrap().previous = Some((unit, id, sim_world.draw()));
                }
                SpreadPause::Infect(unit) => {
                    spread.session.infect(spread.helper.functor, unit, spread.helper.calamity, sim_world)
                }
                SpreadPause::Flush => {}
            }
        }
        if due {
            since_spread -= params.spread_time as f32;
            since_update = 0.;
        } else {
            since_update += elapsed;
        }
        w.functor_update(self.functor, self.calamity, elapsed, sim_world);
        w.io.timers_updated(elapsed, sim_world);

        // Apply can kill another held unit. Recheck each one after the last
        // operation and revisit the same index after erasing a dead unit.
        let mut index = 0;
        while index < self.units.len() {
            let functor = w.io.functor(self.functor, sim_world);
            #[cfg(not(test))]
            let cast = w.io.cast(self.calamity, sim_world);
            let Some((_unit, alive, tick)) =
                owner.update_in(sim_world, |world| self.advance_held(world, w, functor, &mut index))
            else {
                break;
            };
            if !alive {
                self.release_at(w, index, 0, sim_world);
                continue;
            }
            #[cfg(not(test))]
            if let Some(tick) = tick {
                functor.finish_tick(owner, cast, tick, sim_world);
            }
            #[cfg(test)]
            {
                let _ = tick;
                w.apply(self.functor, _unit, self.calamity, elapsed, sim_world);
            }
            index += 1;
        }
        self.fields.mTimeSinceLastSpread = since_spread;
        self.fields.mTimeSinceLastUpdate = since_update;
    }

    /// The held list stays borrowed through quiet ticks. A delivery, cure
    /// or combat call can change any later victim and the spell parameters.
    fn advance_held<W: ContagionRuntime>(
        &self,
        world: &mut crate::World,
        w: &mut ContagionSession<'_, W>,
        functor: super::contagion_functor::ContagionFunctor,
        index: &mut usize,
    ) -> Option<(UnitHandle, bool, Option<super::contagion_functor::Pending>)> {
        while let Some(&unit) = self.units.get(*index) {
            let step = crate::units::step::UnitStep::for_tick(world, unit);
            let row = step.key.and_then(|key| step.world.units().get(key));
            let alive = row.is_some_and(|unit| unit.unit.mHitPoints > 0);
            let complex = row.and_then(|unit| unit.unit.mComplexUnit);
            let tag = if alive { EE_CONTAGION_EVENT_APPLY } else { EE_CONTAGION_EVENT_REMOVE };
            w.capture_in(step.world, ContagionEvent { tag, unit: step.id as i32, ..Default::default() });
            if !alive {
                if let Some(cx) = complex {
                    mark_complex(step.world.units_mut(), cx, self.class_flags, false);
                }
                return Some((unit, false, None));
            }
            let tick = functor.apply_step(step);
            // Fixtures record an Apply callback even on a silent tick.
            if cfg!(test) || tick.is_some() || world.has_outputs() {
                return Some((unit, true, tick));
            }
            *index += 1;
        }
        None
    }

    /// A previous infection can change the next candidate's immunity or
    /// kill it. Record the attempt before checking for a live holder.
    fn admit_in<W: ContagionRuntime>(
        &mut self,
        world: &mut crate::World,
        w: &mut ContagionSession<'_, W>,
        unit: UnitHandle,
        flags: u32,
    ) -> bool {
        let record = unit_in(world, Some(unit));
        let duplicate = record.complex.is_none_or(|complex| self.units.contains(&complex));
        if !duplicate && flags & EE_CONTAGION_BLOCKED_BY_IMMUNITY != 0 && w.immune_in(world, record) {
            return false;
        }
        w.capture_in(
            world,
            ContagionEvent {
                tag: EE_CONTAGION_EVENT_NEW,
                unit: record.id as i32,
                result: if duplicate { 3 } else { 1 },
                ..Default::default()
            },
        );
        !duplicate && self.add_in(world.units_mut(), unit)
    }

    /// `Load`: the unit ids, the id, the timers (the update timer from 0.231 on); the first read error.
    pub fn load<W: ContagionIo>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        file: FileHandle,
        major: u32,
        minor: u32,
    ) -> i32 {
        helper_load(&mut HelperStream { io: &mut w.io, file }, &mut self.unit_ids, &mut self.fields, major, minor)
    }
}

/// The cast a loaded helper belongs to, with what it keeps of the cast's class.
#[derive(Clone, Copy, Debug)]
pub struct HelperSource {
    pub calamity: Option<CastHandle>,
    pub functor: Option<ContagionFunctorHandle>,
    pub class_flags: u32,
}

/// An ordered list of saved IDs, independent of the unit arena and its holders.
pub struct HelperArchive {
    fields: EeContagionHelperFields,
    calamity: Option<CastHandle>,
    ids: Vec<u32>,
}

impl HelperArchive {
    /// `GetOutOfSynchChecksum`.
    pub fn checksum<W: ContagionIo>(&self, io: &mut W, sim_world: &crate::World) -> i32 {
        let ids = self.ids.iter().copied().fold(0i32, |sum, id| sum.wrapping_add(id as i32));
        let calamity = io.calamity_checksum(self.calamity, sim_world);
        helper_checksum(&self.fields, ids, calamity)
    }

    /// `DumpOutOfSynch`.
    pub fn dump<W: ContagionIo>(&self, io: &mut W, file: FileHandle, sim_world: &mut crate::World) {
        let mut s = format!(
            "\nOUT OF SYNCH DUMP:  Contangion Helper id is {}\nOUT OF SYNCH DUMP:  Contangion Helper time since last \
             spread: {:.6}\nOUT OF SYNCH DUMP:  Contangion Helper unit list size is {}\n",
            self.fields.mHelperID,
            self.fields.mTimeSinceLastSpread,
            self.ids.len()
        );
        for (i, id) in self.ids.iter().copied().enumerate() {
            s += &format!("OUT OF SYNCH DUMP:  Contangion Helper Unit ID for index {} is #{:08x}\n", i, id);
        }
        io.text(file, &s, sim_world);
        io.calamity_dump(self.calamity, file, sim_world);
    }

    pub fn save<W: ContagionIo>(&self, io: &mut W, file: FileHandle) -> i32 {
        helper_save(&mut HelperStream { io, file }, &self.ids, &self.fields)
    }
}

struct HelperStream<'a, W> {
    io: &'a mut W,
    file: FileHandle,
}

impl<W: ContagionIo> ContagionFile for HelperStream<'_, W> {
    fn number(&mut self, number: ContagionNumber<'_>) -> i32 {
        self.io.number(self.file, number)
    }
}

/// The manager being loaded owns the live helpers until they are released.
struct ManagerStream<'a, 'session, W: ContagionIo> {
    manager: &'a mut EeContagionManager,
    world: &'a mut ContagionSession<'session, W>,
    file: FileHandle,
    major: u32,
    minor: u32,
}

impl<W: ContagionIo> ContagionFile for ManagerStream<'_, '_, W> {
    fn number(&mut self, number: ContagionNumber<'_>) -> i32 {
        self.world.io.number(self.file, number)
    }
}

impl<W: ContagionIo> ManagerLoad for ManagerStream<'_, '_, W> {
    fn clear(&mut self, sim_world: &mut crate::World) {
        self.manager.delete_helpers(self.world, sim_world);
        self.manager.calamity_indexes.clear();
    }
    fn load_helper(&mut self, calamity_index: u32) {
        let mut helper = EeContagionHelper::default();
        helper.load(self.world, self.file, self.major, self.minor);
        self.manager.helpers.push(helper);
        self.manager.calamity_indexes.push(calamity_index);
    }
}

struct ArchiveStream<'a, W> {
    active: &'a [CastHandle],
    archive: &'a ContagionArchive,
    io: &'a mut W,
    file: FileHandle,
}

impl<W: ContagionIo> ContagionFile for ArchiveStream<'_, W> {
    fn number(&mut self, number: ContagionNumber<'_>) -> i32 {
        self.io.number(self.file, number)
    }
}

impl<W: ContagionIo> ManagerSave for ArchiveStream<'_, W> {
    fn helper_count(&mut self) -> u32 {
        self.archive.helpers.len() as u32
    }
    fn helper_calamity(&mut self, index: u32) -> Option<u32> {
        let handle = self.archive.helpers[index as usize].calamity?;
        self.active.iter().position(|&c| c == handle).and_then(|i| u32::try_from(i).ok())
    }
    fn save_helper(&mut self, index: u32) -> i32 {
        self.archive.helpers[index as usize].save(self.io, self.file)
    }
}

impl EeContagionManager {
    /// Reconnect a checkpoint to already validated local records. The
    /// caller publishes all unit holders together after the entire list
    /// has been resolved. Never apply infection or advance either timer.
    pub(super) fn stage_helper(
        &mut self,
        fields: EeContagionHelperFields,
        class: &super::calamity_class::ClassSnapshot,
        calamity: CastHandle,
        units: Vec<UnitHandle>,
    ) {
        self.helpers.push(EeContagionHelper {
            fields,
            units,
            unit_ids: Vec::new(),
            functor: class.functor_handle,
            calamity: Some(calamity),
            class_flags: class.class_flags,
        });
    }

    /// The helpers, in the list's order.
    pub fn helpers(&self) -> impl ExactSizeIterator<Item = &EeContagionHelper> {
        self.helpers.iter()
    }

    /// The helpers, in the list's order (mutable).
    pub fn helpers_mut(&mut self) -> impl ExactSizeIterator<Item = &mut EeContagionHelper> {
        self.helpers.iter_mut()
    }

    /// Leave the slot visible while callbacks operate on its held units.
    pub fn begin_update(&mut self, id: i32) -> Option<ActiveHelper> {
        Origin::Existing(id).take(self)
    }

    /// `GetContagionHelper`: the helper of the id.
    pub fn helper(&self, id: i32) -> Option<&EeContagionHelper> {
        self.helpers().find(|h| h.fields.mHelperID == id)
    }

    /// `GetContagionHelper`: the helper of the id (mutable).
    pub fn helper_mut(&mut self, id: i32) -> Option<&mut EeContagionHelper> {
        self.helpers_mut().find(|h| h.fields.mHelperID == id)
    }

    /// Every helper deleted (`delete theHelper`: its units cured and released).
    pub fn delete_helpers<W: ContagionRuntime>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        sim_world: &mut crate::World,
    ) {
        for mut helper in std::mem::take(&mut self.helpers) {
            helper.release(w, sim_world);
        }
    }

    /// Targetless casts have no initial infection or reference callbacks.
    /// Publish their helper before sampling the launch geometry.
    pub(super) fn install_empty(&mut self, source: InfectionSource, flags: u32) -> i32 {
        let helper = self.new_helper(source, flags);
        let id = helper.fields.mHelperID;
        self.helpers.push(helper);
        id
    }

    fn new_helper(&mut self, source: InfectionSource, class_flags: u32) -> EeContagionHelper {
        let mut helper = EeContagionHelper::new(source.functor, source.calamity);
        self.next_id = self.next_id.wrapping_add(1);
        helper.fields.mHelperID = self.next_id;
        helper.class_flags = class_flags;
        helper
    }

    #[cfg(test)]
    fn create<W: ContagionRuntime>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        functor: Option<ContagionFunctorHandle>,
        calamity: Option<CastHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> i32 {
        let mut helper = self.new_helper(InfectionSource { functor, calamity }, w.io.class_flags(calamity));
        if let Some(target) = target {
            helper.add_unit(w, target, true, sim_world);
        }
        self.helpers.push(helper);
        self.next_id
    }

    fn remove(&mut self, id: i32) -> Option<EeContagionHelper> {
        if !self.calamity_indexes.is_empty() {
            return None;
        }
        let index = self.helpers.iter().position(|h| h.fields.mHelperID == id)?;
        Some(self.helpers.remove(index))
    }

    pub fn destroy<W: ContagionRuntime>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        id: i32,
        sim_world: &mut crate::World,
    ) -> bool {
        if let Some(mut helper) = self.remove(id) {
            helper.release(w, sim_world);
        }
        true
    }

    /// Resolve every helper in manager order before any file or checksum callbacks.
    pub fn archive(&self, units: &crate::world::unit::Units) -> ContagionArchive {
        let helpers = self.helpers.iter().map(|h| h.archive(units)).collect();
        ContagionArchive { helpers, next_id: self.next_id }
    }

    /// The queue pins both generations, so replacing a helper's reference
    /// can never cause final teardown. A swap neither cures nor infects.
    pub(crate) fn swap_unit(&mut self, units: &mut crate::world::unit::Units, pair: crate::world::outputs::UnitSwap) {
        let old = units.key_of(pair.old).expect("held original");
        let new = units.key_of(pair.new).expect("held replacement");
        for helper in &mut self.helpers {
            let Some(index) = helper.units.iter().position(|&unit| unit == old) else { continue };
            mark(units, old, helper.class_flags, false);
            assert!(units.release_holder(pair.old).is_some_and(|n| n > 0), "swap queue holds the original");
            helper.units.remove(index);
            helper.add_in(units, new);
        }
    }

    /// `Load`: the helpers deleted and read with their calamity indexes, the last id (0.273 on); the first error.
    pub fn load<W: ContagionIo>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        file: FileHandle,
        major: u32,
        minor: u32,
        counter: bool,
        sim_world: &mut crate::World,
    ) -> i32 {
        let mut next_id = self.next_id;
        let result = manager_load(
            &mut ManagerStream { manager: self, world: w, file, major, minor },
            &mut next_id,
            counter,
            sim_world,
        );
        self.next_id = next_id;
        result
    }

    /// `RestorePointers`: each loaded helper on its calamity (by index), its functor and units; the helpers
    /// without one destroyed; ids go on after the highest.
    pub fn restore<W: ContagionIo>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        calamities: &[Option<HelperSource>],
        sim_world: &mut crate::World,
    ) {
        let mut dead = Vec::new();
        for (h, &index) in self.helpers.iter_mut().zip(&self.calamity_indexes) {
            if let Some(source) = calamities.get(index as usize).copied().flatten() {
                h.calamity = source.calamity;
                h.functor = source.functor;
                h.class_flags = source.class_flags;
                w.owner.update_in(sim_world, |world| h.restore_units(world));
                self.next_id = self.next_id.max(h.fields.mHelperID);
            } else {
                dead.push(h.fields.mHelperID);
            }
        }
        self.calamity_indexes.clear();
        for id in dead {
            self.destroy(w, id, sim_world);
        }
    }
}

/// Save, checksum and diagnostics share one consistent manager snapshot.
pub struct ContagionArchive {
    helpers: Vec<HelperArchive>,
    next_id: i32,
}

impl ContagionArchive {
    pub fn helpers(&self) -> impl ExactSizeIterator<Item = &HelperArchive> {
        self.helpers.iter()
    }

    /// `GetOutOfSynchChecksum`: the helpers' checksums plus the last id.
    pub fn checksum<W: ContagionIo>(&self, io: &mut W, sim_world: &crate::World) -> i32 {
        let sum = self.helpers().fold(0, |sum: i32, h| sum.wrapping_add(h.checksum(io, sim_world)));
        self.next_id.wrapping_add(sum)
    }

    /// `DumpOutOfSynch`.
    pub fn dump<W: ContagionIo>(&self, io: &mut W, file: FileHandle, sim_world: &mut crate::World) {
        io.text(
            file,
            &format!(
                "\nOUT OF SYNCH DUMP:  Contangion Manager Dump\n\nOUT OF SYNCH DUMP:  Contangion Manager Help list size {}\n",
                self.helpers.len()
            ), sim_world
        );
        for h in self.helpers() {
            h.dump(io, file, sim_world);
        }
        io.text(
            file,
            &format!("OUT OF SYNCH DUMP:  EEContagionManager-Unique Number is {}\n", self.next_id),
            sim_world,
        );
    }

    /// Keep the original active-calamity ordering, counter version and first error.
    pub fn save<W: ContagionIo>(&self, io: &mut W, file: FileHandle, counter: bool, active: &[CastHandle]) -> i32 {
        manager_save(&mut ArchiveStream { active, archive: self, io, file }, self.next_id, counter)
    }
}

#[cfg(test)]
#[path = "contagion_store_tests.rs"]
mod tests;
