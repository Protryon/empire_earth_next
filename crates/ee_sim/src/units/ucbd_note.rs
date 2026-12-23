//! TEST ONLY: the unit classes' bodies' record (UCBD; ee/EEUnitClassKinds.h `EEUCNote`; the units' lane, round 9:
//! its state and fold in Rust, the notes' words still gathered by the C++ wrappers). The outermost note
//! folds its words into the physics tick's FNV-1a 64; the record (the tick, the calls, the digest) is written when a
//! later tick's first note ends. Every 20,000 ticks the kinds' counts go to stderr (`EE-UCBD-COUNT`). Nothing is
//! noted unless the capture runs.

use super::notes::{Call, CallNotes, Output};
use crate::ids::{UnitClassHandle, UnitHandle};

/// "UCBD"
pub const UCBD: u32 = 0x4442_4355;
#[cfg(test)]
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
#[cfg(test)]
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// What a note reads of the world: the units' ids, the classes' types, a unit's path, location and goal, the C++
/// vectors' elements (the game: the views; the tests: a mock).
pub trait NoteWorld {
    /// `((const RTSUnit*)unit)->mUnitID` of a live unit
    fn unit_id(&self, unit: Option<UnitHandle>) -> u32;
    /// `class->mUnitType` of a live class
    fn class_type(&self, class: Option<UnitClassHandle>) -> u32;
    /// the complex unit's waypoints: location x, y, z, distance, start distance
    fn path(&self, unit: Option<UnitHandle>) -> Vec<[f32; 5]>;
    /// `mPhysicalModel.GetLocation()`'s x, y, z
    fn location(&self, unit: Option<UnitHandle>) -> [f32; 3];
    /// `mGoalState`: its kind and, a location (or heal) goal's, its point
    fn goal(&self, unit: Option<UnitHandle>) -> Option<(u8, Option<[f32; 3]>)>;
    /// the unit's `mHomeBase` (0: none)
    fn home_base(&self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    /// the unit's `mResourceAmount` and `mResourceType`
    fn resource(&self, unit: Option<UnitHandle>) -> (i32, u32);
}

/// Resolve all words for one phase from a single arena borrow. The caller
/// discards this view before executing the body and borrows again afterwards.
impl NoteWorld for crate::World {
    fn unit_id(&self, unit: Option<UnitHandle>) -> u32 {
        self.units().get_by_handle(unit).map_or(0, |u| u.rts.mUnitID)
    }
    fn class_type(&self, class: Option<UnitClassHandle>) -> u32 {
        self.unit_classes().by_handle(class).map_or(0, |c| c.fields.mUnitType)
    }
    fn path(&self, unit: Option<UnitHandle>) -> Vec<[f32; 5]> {
        let Some(list) = self.units().get_by_handle(unit).and_then(|u| u.waypoints.as_deref()) else {
            return Vec::new();
        };
        (0..list.len())
            .filter_map(|i| list.get(i))
            .map(|w| [w.location[0], w.location[1], w.location[2], w.distance, w.start_distance])
            .collect()
    }
    fn location(&self, unit: Option<UnitHandle>) -> [f32; 3] {
        crate::world::UnitView::from_world_handle(self, unit).map_or([0.0; 3], |u| u.location())
    }
    fn goal(&self, unit: Option<UnitHandle>) -> Option<(u8, Option<[f32; 3]>)> {
        let view = crate::world::UnitView::from_world_handle(self, unit)?;
        let goal = view.goal_id()?;
        let kind = view.goal_in(self).map_or(0, |g| g.0);
        let point = matches!(kind, crate::units::location::GOAL_LOCATION | crate::combat::goal_heal::GOAL_HEAL_UNIT)
            .then(|| crate::units::location::movement_in(self, goal).location);
        Some((kind, point))
    }
    fn home_base(&self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        UnitHandle::from_u64(
            self.units()
                .get_by_handle(unit)
                .and_then(|u| u.complex.mHomeBase)
                .and_then(|id| self.units().handle_of(id))
                .unwrap_or(0),
        )
    }
    fn resource(&self, unit: Option<UnitHandle>) -> (i32, u32) {
        crate::world::UnitView::from_world_handle(self, unit)
            .map_or((0, 0), |u| (u.resource_amount() as i32, u.resource_type() as u32))
    }
}

/// A note (`EEUCNote`): its words gathered while it is on (the outermost note with the capture running), in
/// the order the C++ wrote them; [`Note::end`] folds them.
pub struct Note {
    call: Option<Call>,
    words: Vec<u32>,
}

impl Note {
    /// `EEUCNote theNote(kind)`.
    pub(super) fn begin(notes: Option<&CallNotes<64>>, kind: u32) -> Note {
        let mut n = Note { call: notes.and_then(CallNotes::enter), words: Vec::new() };
        n.i(i64::from(kind));
        n
    }
    pub fn is_on(&self) -> bool {
        self.call.is_some()
    }
    pub fn words(&self) -> &[u32] {
        &self.words
    }
    /// `I`: a value (its low 32 bits)
    pub fn i(&mut self, v: i64) -> &mut Self {
        if self.call.is_some() {
            self.words.push(v as u32);
        }
        self
    }
    /// `F`: a float's bits
    pub fn f(&mut self, v: f32) -> &mut Self {
        self.i(i64::from(v.to_bits()))
    }
    /// `P`: a point
    pub fn p(&mut self, p: [f32; 3]) -> &mut Self {
        self.f(p[0]).f(p[1]).f(p[2])
    }
    /// `T`: a tile
    pub fn t(&mut self, t: [i32; 2]) -> &mut Self {
        self.i(i64::from(t[0])).i(i64::from(t[1]))
    }
    /// `U`: a unit's id (-2: none)
    pub fn u<N: NoteWorld + ?Sized>(&mut self, n: &N, unit: Option<UnitHandle>) -> &mut Self {
        if self.call.is_none() {
            return self;
        }
        let v = if unit.is_none() { -2 } else { i64::from(n.unit_id(unit)) };
        self.i(v)
    }
    /// `C`: a class's unit type (-2: none)
    pub fn c<N: NoteWorld + ?Sized>(&mut self, n: &N, class: Option<UnitClassHandle>) -> &mut Self {
        if self.call.is_none() {
            return self;
        }
        let v = if class.is_none() { -2 } else { i64::from(n.class_type(class)) };
        self.i(v)
    }
    /// `Ts`: a tile vector's length and tiles
    pub fn ts(&mut self, tiles: &[[i32; 2]]) -> &mut Self {
        if self.call.is_none() {
            return self;
        }
        self.i(tiles.len() as i64);
        for &t in tiles {
            self.t(t);
        }
        self
    }
    /// `Us` of a Rust list
    pub fn ul<N: NoteWorld + ?Sized>(&mut self, n: &N, units: &[impl Copy + Into<Option<UnitHandle>>]) -> &mut Self {
        if self.call.is_none() {
            return self;
        }
        self.i(units.len() as i64);
        for &u in units {
            self.u(n, u.into());
        }
        self
    }
    /// `S`: a unit's path, location, goal kind (-1: none) and a location goal's point (-2: no unit)
    pub fn s<N: NoteWorld + ?Sized>(&mut self, n: &N, unit: Option<UnitHandle>) -> &mut Self {
        if self.call.is_none() || unit.is_none() {
            return self.i(-2);
        }
        let path = n.path(unit);
        self.i(path.len() as i64);
        for w in path {
            self.f(w[0]).f(w[1]).f(w[2]).f(w[3]).f(w[4]);
        }
        let at = n.location(unit);
        self.p(at);
        match n.goal(unit) {
            None => {
                self.i(-1);
            }
            Some((kind, point)) => {
                self.i(i64::from(kind));
                if let Some(p) = point {
                    self.p(p);
                }
            }
        }
        self
    }
    /// `U` of the unit's home base
    pub fn home<N: NoteWorld + ?Sized>(&mut self, n: &N, unit: Option<UnitHandle>) -> &mut Self {
        if self.call.is_none() {
            return self;
        }
        let base = n.home_base(unit);
        self.u(n, base)
    }
    /// `I(mResourceAmount).I((long)mResourceType)`
    pub fn resource<N: NoteWorld + ?Sized>(&mut self, n: &N, unit: Option<UnitHandle>) -> &mut Self {
        if self.call.is_none() {
            return self;
        }
        let (amount, kind) = n.resource(unit);
        self.i(i64::from(amount)).i(i64::from(kind))
    }
    /// Fold only after the body and its nested callbacks return.
    fn end(self, notes: &CallNotes<64>, tick: u32) -> Option<Output<64>> {
        Some(notes.finish(self.call?, tick, &self.words))
    }

    pub(crate) fn of(world: &crate::World, kind: u32) -> Note {
        let notes = &world.unit_diagnostics.class_bodies;
        Note::begin(world.shared.recording.active().then_some(notes), kind)
    }

    pub(crate) fn commit(self, world: &crate::World) {
        let recording = &world.shared.recording;
        let tick = recording.unit_step.sample();
        let Some(output) = self.end(&world.unit_diagnostics.class_bodies, tick) else { return };
        if let Some((previous, calls, digest)) = output.record {
            let mut r = crate::app::capture_record::Record::for_recording(UCBD, recording.clone());
            r.u32(previous);
            r.u32(calls);
            r.u32(digest as u32);
            r.u32((digest >> 32) as u32);
            r.commit();
        }
        if let Some(counts) = output.counts {
            let mut line = format!("EE-UCBD-COUNT {tick}");
            for (i, n) in counts.iter().enumerate().take(50).skip(1) {
                line.push_str(&format!(" {i}:{n}"));
            }
            eprintln!("{line}");
        }
    }
}

#[cfg(test)]
#[path = "ucbd_note_tests.rs"]
mod tests;
