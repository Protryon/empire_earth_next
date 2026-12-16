//! The contagion manager and its helpers whole (`EEContagionManager`, `EEContagionHelper`; calamities lane, round 4):
//! the helpers' ids, timers, held units (by handle, each referenced), loaded unit ids, functors and calamities; the
//! manager's helper list, next id and loaded calamity indexes; every member function: creating, finding, destroying
//! and swapping, a unit's infection and cure bookkeeping, the update and spread, the checksums, the out-of-sync dump, `Load`, `Save` and `RestorePointers`.
//!
//! The game implements [`ContagionIo`] directly for its records and files.
//! Plain unit and player reads use the simulation arena.
//!
//! The manager owns its helpers by value. Dropping it frees them without the world's release (no cure, no unit
//! dereferenced), as the original's destructor left them; `DestroyContagionHelper` and `Load`'s clear release them.

// the record keeps the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::tech::contagion::{
    self, EeContagionParams, InfectAsk, EE_CONTAGION_ALLIES_ONLY, EE_CONTAGION_BLOCKED_BY_IMMUNITY,
    EE_CONTAGION_SKIPS_SPREAD,
};
use crate::tech::contagion_save::{
    helper_checksum, helper_load, helper_save, manager_load, manager_save, ContagionFile, ContagionNumber,
    EeContagionHelperFields, HelperIo, ManagerIo,
};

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
    /// `mComplexUnit` (0 for none).
    pub complex: u64,
    /// `mUnitID`.
    pub id: u32,
    /// `mPlayer`.
    pub player: u64,
}

/// Read the arena once. The snapshot contains no references, so later
/// operations may move or destroy either unit.
pub fn unit_in(world: &crate::World, unit: u64) -> ContagionUnit {
    let Some(u) = world.units().get_by_handle(unit) else { return ContagionUnit::default() };
    ContagionUnit {
        alive: u.unit.mHitPoints > 0,
        complex: world.units().handle_of_opt(u.unit.mComplexUnit),
        id: u.rts.mUnitID,
        player: crate::units::rec::player_handle_in(world, u.rts.mPlayer),
    }
}

/// Read the near player's relation to the held unit's player.
pub fn enemies_in(world: &crate::World, player: u64, other_player: u64) -> bool {
    let (Some(pid), Some(oid)) =
        (world.player_id_of_addr(player as usize), world.player_id_of_addr(other_player as usize))
    else {
        return false;
    };
    let (Some(p), Some(o)) = (world.player(pid), world.player(oid)) else { return false };
    p.saved.mEnemies.get(o.rts.mPlayerID as usize).copied().unwrap_or(0) != 0
}

pub fn held_distance_in(world: &crate::World, unit: u64, other: u64) -> f32 {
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

/// Files and game-owned calamity records. Unit access is through
/// the session's explicit arena, including during save repair.
pub trait ContagionIo {
    /// Class flags are fixed at creation or pointer repair, before live swaps.
    fn class_flags(&mut self, calamity: u64) -> u32;
    fn functor(&self, id: u64) -> super::contagion_functor::ContagionFunctor;
    #[cfg(not(test))]
    fn cast(&self, calamity: u64) -> super::contagion_functor::Cast;
    /// The class timer and the individual cast timer are updated together.
    #[cfg(not(test))]
    fn timers(
        &mut self,
        functor: u64,
        calamity: u64,
    ) -> (&mut super::contagion_functor::ContagionFunctor, &mut super::calamity_record::EeCalamityFields);
    #[cfg(test)]
    fn log(&mut self) -> &mut Vec<String>;
    /// The calamity's `GetOutOfSynchChecksum`.
    fn calamity_checksum(&mut self, calamity: u64) -> i32;
    /// The calamity's class's contagion functor.
    fn calamity_functor(&mut self, calamity: u64) -> u64;
    /// The calamity's `DumpOutOfSynch` to the file.
    fn calamity_dump(&mut self, calamity: u64, file: u64);
    /// The text written to the out-of-sync dump file.
    fn text(&mut self, file: u64, text: &str);
    /// A number read from or written to the file; the `FSFile` result.
    fn number(&mut self, file: u64, number: ContagionNumber<'_>) -> i32;
}

pub struct ContagionSession<'a, W> {
    owner: &'a dyn GameWorld,
    io: W,
    #[cfg(test)]
    nearby: Vec<u64>,
}

// Copy the class data before entering gameplay. Only the timer update
// borrows the backing records, and that arithmetic cannot reenter.
#[cfg(not(test))]
impl<W: ContagionIo> ContagionSession<'_, W> {
    fn infect(&self, functor: u64, unit: u64, calamity: u64) {
        self.io.functor(functor).infect(self.owner, unit, self.io.cast(calamity));
    }
    fn cure(&self, functor: u64, unit: u64) {
        self.io.functor(functor).cure(self.owner, unit);
    }
    fn apply(&self, functor: u64, unit: u64, calamity: u64, _elapsed: f32) {
        self.io.functor(functor).apply(self.owner, unit, self.io.cast(calamity));
    }
    fn functor_update(&mut self, functor: u64, calamity: u64, elapsed: f32) {
        let (class, cast) = self.io.timers(functor, calamity);
        class.update(elapsed, cast);
    }
}

fn near_area(x: f32, y: f32, radius: f32) -> (i32, i32, i32, i32) {
    use ee_base::math::um::floor;
    (floor(x - radius), floor(y - radius), floor(x + radius), floor(y + radius))
}

impl<'a, W: ContagionIo> ContagionSession<'a, W> {
    pub fn new(owner: &'a dyn GameWorld, io: W) -> Self {
        Self {
            owner,
            io,
            #[cfg(test)]
            nearby: Vec::new(),
        }
    }

    /// Decide and record a single step against the same arena. Delivery can
    /// reenter, so subsequent candidates always resolve their own live units.
    fn record<R>(&mut self, step: impl FnOnce(&crate::World) -> (R, ContagionEvent)) -> R {
        let recorded = self.owner.update(|world| {
            let (result, event) = step(world);
            #[cfg(not(test))]
            world.contagion_event(crate::world::outputs::ContagionEvent::Helper(event));
            (result, event)
        });
        #[cfg(test)]
        {
            let event = recorded.1;
            self.io.log().push(format!("event {} {} {}", event.tag, event.unit, event.result));
        }
        recorded.0
    }

    fn capture(&mut self, event: ContagionEvent) {
        self.record(|_| ((), event));
    }

    fn unit(&self, unit: u64) -> ContagionUnit {
        self.owner.inspect(|world| unit_in(world, unit))
    }

    fn release(&self, unit: u64) {
        #[cfg(not(test))]
        crate::units::cu_fwd_view::release_unit_ref_in(self.owner, unit);
        #[cfg(test)]
        self.owner.update(|world| {
            let id = world.units().id_of_handle(unit).unwrap();
            assert!(world.units_mut().release_holder(id).unwrap() > 0);
        });
    }

    fn near(&self, unit: u64, radius: f32, out: &mut Vec<u64>) {
        let Some(rect) = self.owner.inspect(|world| {
            let held = world.units().get_by_handle(unit)?;
            let complex = world.units().get(held.unit.mComplexUnit?)?;
            if complex.complex.mContainer.is_some() {
                return None;
            }
            let at = complex.physical_model.location;
            Some(near_area(at.x(), at.y(), radius))
        }) else {
            return;
        };
        #[cfg(not(test))]
        crate::units::uu_ffi::collect_units_in(self.owner, rect, out);
        #[cfg(test)]
        {
            let _ = rect;
            out.extend_from_slice(&self.nearby);
        }
    }

    fn immune(&mut self, record: ContagionUnit) -> bool {
        let Some(effect) = crate::units::cu_world::immunity_graphic(self.owner, record.complex) else { return false };
        self.capture(ContagionEvent {
            tag: EE_CONTAGION_EVENT_NEW,
            unit: record.id as i32,
            result: 2,
            ..Default::default()
        });
        if effect != 0 {
            use crate::world::effects::{EffectPlace, EffectRequest};
            self.owner.emit_effect(EffectRequest {
                graphic_effect: effect as u64,
                place: EffectPlace::Unit { unit: record.complex, keeps_unit: false, tag_point: 0, goal_index: 0 },
            });
        }
        true
    }
}

/// Apply a contagion to the complex part, if the held unit has one.
pub fn mark(units: &mut crate::world::unit::Units, handle: u64, flags: u32, on: bool) {
    let Some(cx) = units.get_by_handle(handle).and_then(|unit| unit.unit.mComplexUnit) else { return };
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
    pub calamity: u64,
    pub functor: u64,
}

/// Reserve the ID before infecting the target. As in the original, the helper
/// becomes visible only after the infection callbacks have returned.
pub fn create<W: ContagionIo>(w: &mut ContagionSession<'_, W>, source: InfectionSource, target: u64) -> i32 {
    let flags = w.io.class_flags(source.calamity);
    let (helper, added) = w.owner.update(|world| {
        let mut helper = world.contagions.new_helper(source, flags);
        let added = target != 0 && helper.add_in(world.units_mut(), target);
        (helper, added)
    });
    let id = helper.fields.mHelperID;
    if added {
        w.infect(source.functor, target, source.calamity);
    }
    w.owner.update(|world| world.contagions.helpers.push(helper));
    id
}

/// A cure may reenter unit management. Remove the helper before running it.
pub fn destroy<W: ContagionIo>(w: &mut ContagionSession<'_, W>, id: i32) -> bool {
    if let Some(mut helper) = w.owner.update(|world| world.contagions.remove(id)) {
        helper.release(w);
    }
    true
}

/// A helper update calls into unit and media code. Keep its position in the
/// list while lending its contents to the operation outside the arena.
pub fn with_helper<R>(owner: &dyn GameWorld, id: i32, run: impl FnOnce(Option<&mut EeContagionHelper>) -> R) -> R {
    let mut taken = owner.update(|world| {
        let slot = world.contagions.helper_mut(id)?;
        let reserved = EeContagionHelper {
            fields: slot.fields,
            functor: slot.functor,
            calamity: slot.calamity,
            class_flags: slot.class_flags,
            ..Default::default()
        };
        Some(std::mem::replace(slot, reserved))
    });
    let result = run(taken.as_mut());
    if let Some(helper) = taken {
        owner.update(|world| {
            let slot = world.contagions.helper_mut(id).expect("active contagion helper");
            *slot = helper;
        });
    }
    result
}

/// One contagion helper (`EEContagionHelper`).
#[derive(Clone, Debug, Default)]
pub struct EeContagionHelper {
    pub fields: EeContagionHelperFields,
    /// The held units (`mUnits`, each referenced).
    pub units: Vec<u64>,
    /// The loaded unit ids (`mUnitIDs`, until `RestorePointers`).
    pub unit_ids: Vec<u32>,
    /// `mFunctor`.
    pub functor: u64,
    /// `mCalamity`.
    pub calamity: u64,
    class_flags: u32,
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

impl EeContagionHelper {
    /// `EEContagionHelper(inFunctor, inCalamity)`: no units, no id, both timers 0.
    pub fn new(functor: u64, calamity: u64) -> Self {
        EeContagionHelper {
            fields: EeContagionHelperFields { mHelperID: -1, mTimeSinceLastSpread: 0.0, mTimeSinceLastUpdate: 0.0 },
            functor,
            calamity,
            ..Default::default()
        }
    }

    fn add_in(&mut self, units: &mut crate::world::unit::Units, unit: u64) -> bool {
        let Some(id) = units.id_of_handle(unit) else { return false };
        if self.units.contains(&unit) || units.get(id).is_none_or(|u| u.unit.mHitPoints <= 0) {
            return false;
        }
        units.add_holder(id).expect("live contagion target");
        mark(units, unit, self.class_flags, true);
        self.units.push(unit);
        true
    }

    /// `AddUnit`: a live unit not yet held is referenced, marked and infected if asked; whether it was added.
    pub fn add_unit<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>, unit: u64, notify: bool) -> bool {
        if !w.owner.update(|world| self.add_in(world.units_mut(), unit)) {
            return false;
        }
        if notify {
            w.infect(self.functor, unit, self.calamity);
        }
        true
    }

    /// `RemoveUnit(iterator)`: the held unit at `index` unmarked, cured if asked, released and erased.
    pub fn remove_at<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>, index: usize, notify: bool) {
        let unit = self.units[index];
        w.owner.update(|world| mark(world.units_mut(), unit, self.class_flags, false));
        if notify {
            w.cure(self.functor, unit);
        }
        w.release(unit);
        self.units.remove(index);
    }

    /// `RemoveUnit(inUnit)`: whether it was held.
    pub fn remove_unit<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>, unit: u64, notify: bool) -> bool {
        match self.units.iter().position(|&u| u == unit) {
            Some(i) => {
                self.remove_at(w, i, notify);
                true
            }
            None => false,
        }
    }

    /// `~EEContagionHelper`: every held unit removed and cured.
    pub fn release<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>) {
        while !self.units.is_empty() {
            self.remove_at(w, 0, true);
        }
        self.calamity = 0;
    }

    /// `GetOutOfSynchChecksum`.
    pub fn checksum<W: ContagionIo>(&self, w: &mut ContagionSession<'_, W>) -> i32 {
        let mut ids: i32 = 0;
        for &u in &self.units {
            ids = ids.wrapping_add(w.unit(u).id as i32);
        }
        let calamity = w.io.calamity_checksum(self.calamity);
        helper_checksum(&self.fields, ids, calamity)
    }

    /// `DumpOutOfSynch`.
    pub fn dump<W: ContagionIo>(&self, w: &mut ContagionSession<'_, W>, file: u64) {
        let mut s = format!(
            "\nOUT OF SYNCH DUMP:  Contangion Helper id is {}\nOUT OF SYNCH DUMP:  Contangion Helper time since last \
             spread: {:.6}\nOUT OF SYNCH DUMP:  Contangion Helper unit list size is {}\n",
            self.fields.mHelperID,
            self.fields.mTimeSinceLastSpread,
            self.units.len()
        );
        for (i, &u) in self.units.iter().enumerate() {
            s += &format!("OUT OF SYNCH DUMP:  Contangion Helper Unit ID for index {} is #{:08x}\n", i, w.unit(u).id);
        }
        w.io.text(file, &s);
        w.io.calamity_dump(self.calamity, file);
    }

    /// `RestorePointers`: the loaded ids that still name units, marked and referenced; the ids cleared.
    pub fn restore<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>) {
        w.owner.update(|world| {
            for id in std::mem::take(&mut self.unit_ids) {
                let unit = crate::units::uu_cases::world_unit_in(world, id);
                // Unlike admission, pointer repair also holds dead units and duplicate IDs.
                let Some(key) = world.units().id_of_handle(unit) else { continue };
                mark(world.units_mut(), unit, self.class_flags, true);
                world.units_mut().add_holder(key);
                self.units.push(unit);
            }
        });
    }

    /// Timers remain local until every callback has returned. A spread uses
    /// the previous update timer, without this tick's elapsed time.
    pub fn update<W: ContagionIo>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        params: &EeContagionParams,
        elapsed: f32,
        random: &ee_base::random::RandomStream,
    ) {
        let mut since_spread = self.fields.mTimeSinceLastSpread + elapsed;
        let mut since_update = self.fields.mTimeSinceLastUpdate;
        if params.spread_time == 0 || since_spread > params.spread_time as f32 {
            since_spread -= params.spread_time as f32;
            if params.flags & EE_CONTAGION_SKIPS_SPREAD == 0 {
                self.spread(w, params, since_update, random);
            } else {
                w.capture(ContagionEvent { tag: EE_CONTAGION_EVENT_UPDATE_UNITS, ..Default::default() });
            }
            since_update = 0.;
        } else {
            since_update += elapsed;
        }
        w.capture(ContagionEvent { tag: EE_CONTAGION_EVENT_FUNCTOR_UPDATE, ..Default::default() });
        w.functor_update(self.functor, self.calamity, elapsed);

        // Apply can kill another held unit. Recheck each one after the last
        // operation and revisit the same index after erasing a dead unit.
        let mut index = 0;
        while let Some(&unit) = self.units.get(index) {
            let alive = w.record(|world| {
                let row = unit_in(world, unit);
                let tag = if row.alive { EE_CONTAGION_EVENT_APPLY } else { EE_CONTAGION_EVENT_REMOVE };
                (row.alive, ContagionEvent { tag, unit: row.id as i32, ..Default::default() })
            });
            if alive {
                w.apply(self.functor, unit, self.calamity, elapsed);
                index += 1;
            } else {
                self.remove_at(w, index, true);
            }
        }
        self.fields.mTimeSinceLastSpread = since_spread;
        self.fields.mTimeSinceLastUpdate = since_update;
    }

    fn spread<W: ContagionIo>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        params: &EeContagionParams,
        elapsed: f32,
        random: &ee_base::random::RandomStream,
    ) {
        let chance = params.chance * (elapsed * 0.001);
        let radius_squared = params.radius * params.radius;
        let allies_only = params.flags & EE_CONTAGION_ALLIES_ONLY != 0;
        w.capture(ContagionEvent { tag: EVENT_SPREAD, x: elapsed, y: chance, ..Default::default() });

        // Collect in walk order, including duplicates. No new infection can
        // participate in this spread, but every accepted one can act this tick.
        let mut nearby = Vec::new();
        let mut pending = Vec::new();
        for &held in &self.units {
            nearby.clear();
            w.near(held, params.radius, &mut nearby);
            for &near in &nearby {
                if near == 0 {
                    continue;
                }
                let functor = w.io.functor(self.functor);
                let takes = w.record(|world| {
                    let complex = unit_in(world, held).complex;
                    let source = unit_in(world, complex);
                    let target = unit_in(world, near);
                    let type_ok = functor.can_infect_in(world, near);
                    let allowed = !allies_only
                        || source.player == target.player
                        || !enemies_in(world, target.player, source.player);
                    let test = contagion::infects(type_ok, allowed, chance, radius_squared, |ask| match ask {
                        InfectAsk::Draw => random.generate(),
                        InfectAsk::Distance => held_distance_in(world, held, near),
                    });
                    let result =
                        i32::from(test.type_ok) | (i32::from(test.ally_ok) << 1) | (i32::from(test.takes) << 2);
                    (
                        test.takes,
                        ContagionEvent {
                            tag: EVENT_CANDIDATE,
                            unit: target.id as i32,
                            result,
                            x: test.draw,
                            y: test.distance,
                        },
                    )
                });
                if takes {
                    pending.push(near);
                }
            }
        }
        for unit in pending {
            let record = w.unit(unit);
            if record.complex == 0 || self.units.contains(&record.complex) {
                w.capture(ContagionEvent {
                    tag: EE_CONTAGION_EVENT_NEW,
                    unit: record.id as i32,
                    result: 3,
                    ..Default::default()
                });
                continue;
            }
            if params.flags & EE_CONTAGION_BLOCKED_BY_IMMUNITY != 0 && w.immune(record) {
                continue;
            }
            w.capture(ContagionEvent {
                tag: EE_CONTAGION_EVENT_NEW,
                unit: record.id as i32,
                result: 1,
                ..Default::default()
            });
            self.add_unit(w, unit, true);
        }
    }

    /// `Load`: the unit ids, the id, the timers (the update timer from 0.231 on); the first read error.
    pub fn load<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>, file: u64, major: u32, minor: u32) -> i32 {
        let mut fields = self.fields;
        let result = helper_load(&mut HelperStream { helper: self, world: w, file }, &mut fields, major, minor);
        self.fields = fields;
        result
    }

    /// `Save`: the unit ids, the id, both timers; the first write error.
    pub fn save<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>, file: u64) -> i32 {
        let fields = self.fields;
        helper_save(&mut HelperStream { helper: self, world: w, file }, &fields)
    }
}

/// A helper's file and lists for `helper_load` and `helper_save`.
struct HelperStream<'a, 'session, W: ContagionIo> {
    helper: &'a mut EeContagionHelper,
    world: &'a mut ContagionSession<'session, W>,
    file: u64,
}

impl<W: ContagionIo> ContagionFile for HelperStream<'_, '_, W> {
    fn number(&mut self, number: ContagionNumber<'_>) -> i32 {
        self.world.io.number(self.file, number)
    }
}

impl<W: ContagionIo> HelperIo for HelperStream<'_, '_, W> {
    fn push_unit_id(&mut self, id: u32) {
        self.helper.unit_ids.push(id);
    }
    fn unit_count(&mut self) -> u32 {
        self.helper.units.len() as u32
    }
    fn unit_id(&mut self, index: u32) -> u32 {
        self.world.unit(self.helper.units[index as usize]).id
    }
}

/// The manager's file and lists for `manager_load` and `manager_save`.
struct ManagerStream<'a, 'session, W: ContagionIo> {
    active: &'a [usize],
    manager: &'a mut EeContagionManager,
    world: &'a mut ContagionSession<'session, W>,
    file: u64,
    major: u32,
    minor: u32,
}

impl<W: ContagionIo> ContagionFile for ManagerStream<'_, '_, W> {
    fn number(&mut self, number: ContagionNumber<'_>) -> i32 {
        self.world.io.number(self.file, number)
    }
}

impl<W: ContagionIo> ManagerIo for ManagerStream<'_, '_, W> {
    fn clear(&mut self) {
        self.manager.delete_helpers(self.world);
        self.manager.calamity_indexes.clear();
    }
    fn load_helper(&mut self, calamity_index: u32) {
        let mut helper = EeContagionHelper::default();
        helper.load(self.world, self.file, self.major, self.minor);
        self.manager.helpers.push(helper);
        self.manager.calamity_indexes.push(calamity_index);
    }
    fn helper_count(&mut self) -> u32 {
        self.manager.helpers.len() as u32
    }
    fn helper_calamity(&mut self, index: u32) -> Option<u32> {
        let handle = usize::try_from(self.manager.helpers[index as usize].calamity).ok()?;
        self.active.iter().position(|&c| c == handle).and_then(|i| u32::try_from(i).ok())
    }
    fn save_helper(&mut self, index: u32) -> i32 {
        self.manager.helpers[index as usize].save(self.world, self.file)
    }
}

impl EeContagionManager {
    /// The helpers, in the list's order.
    pub fn helpers(&self) -> impl ExactSizeIterator<Item = &EeContagionHelper> {
        self.helpers.iter()
    }

    /// The helpers, in the list's order (mutable).
    pub fn helpers_mut(&mut self) -> impl ExactSizeIterator<Item = &mut EeContagionHelper> {
        self.helpers.iter_mut()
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
    pub fn delete_helpers<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>) {
        for mut helper in std::mem::take(&mut self.helpers) {
            helper.release(w);
        }
    }

    fn new_helper(&mut self, source: InfectionSource, class_flags: u32) -> EeContagionHelper {
        let mut helper = EeContagionHelper::new(source.functor, source.calamity);
        self.next_id = self.next_id.wrapping_add(1);
        helper.fields.mHelperID = self.next_id;
        helper.class_flags = class_flags;
        helper
    }

    #[cfg(test)]
    fn create<W: ContagionIo>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        functor: u64,
        calamity: u64,
        target: u64,
    ) -> i32 {
        let mut helper = self.new_helper(InfectionSource { functor, calamity }, w.io.class_flags(calamity));
        if target != 0 {
            helper.add_unit(w, target, true);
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

    pub fn destroy<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>, id: i32) -> bool {
        if let Some(mut helper) = self.remove(id) {
            helper.release(w);
        }
        true
    }

    /// `GetOutOfSynchChecksum`: the helpers' checksums plus the last id.
    pub fn checksum<W: ContagionIo>(&self, w: &mut ContagionSession<'_, W>) -> i32 {
        let sum = self.helpers().fold(0, |sum: i32, h| sum.wrapping_add(h.checksum(w)));
        self.next_id.wrapping_add(sum)
    }

    /// `DumpOutOfSynch`.
    pub fn dump<W: ContagionIo>(&self, w: &mut ContagionSession<'_, W>, file: u64) {
        w.io.text(
            file,
            &format!(
                "\nOUT OF SYNCH DUMP:  Contangion Manager Dump\n\nOUT OF SYNCH DUMP:  Contangion Manager Help list size {}\n",
                self.helpers.len()
            ),
        );
        for h in self.helpers() {
            h.dump(w, file);
        }
        w.io.text(file, &format!("OUT OF SYNCH DUMP:  EEContagionManager-Unique Number is {}\n", self.next_id));
    }

    /// The queue pins both generations, so replacing a helper's reference
    /// can never cause final teardown. A swap neither cures nor infects.
    pub(crate) fn swap_unit(&mut self, units: &mut crate::world::unit::Units, pair: crate::world::outputs::UnitSwap) {
        let old = units.handle_of(pair.old).expect("held original");
        let new = units.handle_of(pair.new).expect("held replacement");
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
        file: u64,
        major: u32,
        minor: u32,
        counter: bool,
    ) -> i32 {
        let mut next_id = self.next_id;
        let result = manager_load(
            &mut ManagerStream { active: &[], manager: self, world: w, file, major, minor },
            &mut next_id,
            counter,
        );
        self.next_id = next_id;
        result
    }

    /// `Save`: each helper with its calamity's index (9 if one is not active), the last id (0.273 on).
    pub fn save<W: ContagionIo>(
        &mut self,
        w: &mut ContagionSession<'_, W>,
        file: u64,
        counter: bool,
        active: &[usize],
    ) -> i32 {
        let next_id = self.next_id;
        manager_save(&mut ManagerStream { active, manager: self, world: w, file, major: 0, minor: 0 }, next_id, counter)
    }

    /// `RestorePointers`: each loaded helper on its calamity (by index), its functor and units; the helpers
    /// without one destroyed; ids go on after the highest.
    pub fn restore<W: ContagionIo>(&mut self, w: &mut ContagionSession<'_, W>, calamities: &[u64]) {
        let mut dead = Vec::new();
        for (h, &index) in self.helpers.iter_mut().zip(&self.calamity_indexes) {
            let calamity = calamities.get(index as usize).copied().unwrap_or(0);
            if calamity != 0 {
                h.calamity = calamity;
                h.functor = w.io.calamity_functor(calamity);
                h.class_flags = w.io.class_flags(calamity);
                h.restore(w);
                self.next_id = self.next_id.max(h.fields.mHelperID);
            } else {
                dead.push(h.fields.mHelperID);
            }
        }
        self.calamity_indexes.clear();
        for id in dead {
            self.destroy(w, id);
        }
    }
}

#[cfg(test)]
#[path = "contagion_store_tests.rs"]
mod tests;
