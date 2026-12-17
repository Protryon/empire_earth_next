//! The area effects' running state in a saved game (port, save version 0.256; `EEAEManager.cpp`'s
//! `EEAESaveRunningState` / `EEAELoadRunningState`): per unit that owns or is affected by an effect, its own effects'
//! locations (and the morale from buildings' recount flag and count), then the effects acting on it, each as its
//! owner unit's id and its index in the owner's own list; then the active list the same way.
//!
//! The archive carries saved IDs and owner-list indices. At the first tick
//! the receiving simulation resolves those references against its own roster.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case)]

#[path = "area_restore.rs"]
mod restore;
pub(crate) use restore::AreaRestore;

use crate::tech::calamity_record::{
    read_bool, read_f32, read_long, read_ulong, write_bool, write_f32, write_long, write_ulong, CalamityIo,
};

use crate::ids::AreaEffectHandle;
use crate::tech::area_effect::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS;
use crate::tech::area_records::AreaRecords;
use crate::world::{PlayerView, WorldView};
use ee_base::fs::{field_io::FileFieldIo, FileIo, ResultCode};

impl<F: FileIo> CalamityIo for FileFieldIo<F> {
    fn read_ulong(&mut self, value: &mut u32) -> i32 {
        self.0.read_u32().store_in(value)
    }
    fn read_long(&mut self, value: &mut i32) -> i32 {
        self.0.read_i32().store_in(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.0.read_f32().store_in(value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        self.0.read_bool().store_in(value)
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        self.0.write_u32(value).code()
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.0.write_i32(value).code()
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.0.write_f32(value).code()
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.0.write_bool(value).code()
    }
}

impl AreaRecords {
    fn saved_reference(&self, world: &crate::World, effect: AreaEffectHandle) -> EeAreaEffectSavedRef {
        let Some(handle) = world.area_effects.fields(effect.raw()).mUnit else { return Default::default() };
        let Some(owner) = world.units().get_by_handle(handle.raw() as u64) else {
            return EeAreaEffectSavedRef { mOwner: 0, mIndex: -1 };
        };
        // The original scan kept the last occurrence when a list contained duplicates.
        let index = owner.complex.mAreaEffects.items().iter().rposition(|&item| item == effect);
        EeAreaEffectSavedRef { mOwner: owner.rts.mUnitID, mIndex: index.map_or(-1, |i| i as i32) }
    }

    /// Snapshot each part's complex owner in player and unit list order. Only
    /// saved IDs and list positions cross into the receiving simulation.
    pub fn running(&self, world: &crate::World) -> EeAreaEffectRunning {
        let mut state = EeAreaEffectRunning::default();
        let mut visit = |player: PlayerView<'_>| {
            for part in player.units_in(world) {
                let Some(unit) = part.complex_unit_id().and_then(|id| world.units().get(id)) else { continue };
                let own = unit.complex.mAreaEffects.items();
                let affecting = unit.complex.mAffectingAreaEffects.items();
                if own.is_empty() && affecting.is_empty() {
                    continue;
                }
                state.add_unit(unit.rts.mUnitID);
                for effect in own {
                    let fields = world.area_effects.fields(effect.raw());
                    state.add_own(EeAreaEffectSavedOwn::capture(&fields));
                }
                for &effect in affecting {
                    state.add_affecting(self.saved_reference(world, effect));
                }
            }
        };
        if let Some(view) = WorldView::from_world(world) {
            for slot in 1..view.num_players() as usize {
                if let Some(player) = view.player(slot) {
                    visit(player);
                }
            }
        } else {
            for (slot, player) in world.players() {
                if slot.raw() != 0 {
                    visit(PlayerView::from_player(player));
                }
            }
        }
        for &effect in world.active_area_effects.items() {
            state.add_active(self.saved_reference(world, effect));
        }
        state
    }
}

/// An effect as its owner unit's id (`-1`: none) and its index in the owner's own list (`-1`: not there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeAreaEffectSavedRef {
    pub mOwner: u32,
    pub mIndex: i32,
}

impl Default for EeAreaEffectSavedRef {
    fn default() -> Self {
        EeAreaEffectSavedRef { mOwner: u32::MAX, mIndex: -1 }
    }
}

/// One of a unit's own effects: its location and, for a morale from buildings, its recount flag and count.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAreaEffectSavedOwn {
    pub mX: f32,
    pub mY: f32,
    pub mIsMorale: bool,
    pub mDirty: bool,
    pub mCount: i32,
}

impl EeAreaEffectSavedOwn {
    pub(super) fn capture(fields: &super::area_effect::EeAreaEffectFields) -> Self {
        let morale = fields.mKind == EE_AREA_EFFECT_MORALE_FROM_BUILDINGS;
        Self {
            mX: fields.mLocation.x,
            mY: fields.mLocation.y,
            mIsMorale: morale,
            mDirty: morale && fields.mDirty,
            mCount: if morale { fields.mCount } else { 0 },
        }
    }

    pub(super) fn write(self, h: &mut impl CalamityIo) {
        write_f32(h, self.mX);
        write_f32(h, self.mY);
        write_bool(h, self.mIsMorale);
        if self.mIsMorale {
            write_bool(h, self.mDirty);
            write_long(h, self.mCount);
        }
    }

    pub(super) fn read(&mut self, h: &mut impl CalamityIo) -> i32 {
        let mut result = read_f32(h, &mut self.mX);
        if result == 0 {
            result = read_f32(h, &mut self.mY);
        }
        if result == 0 {
            result = read_bool(h, &mut self.mIsMorale);
        }
        if result == 0 && self.mIsMorale {
            result = read_bool(h, &mut self.mDirty);
            if result == 0 {
                result = read_long(h, &mut self.mCount);
            }
        }
        result
    }
}

/// One unit's saved effects.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedUnit {
    pub id: u32,
    pub own: Vec<EeAreaEffectSavedOwn>,
    pub affecting: Vec<EeAreaEffectSavedRef>,
}

/// The running state: the units' effects and the active list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeAreaEffectRunning {
    pub units: Vec<SavedUnit>,
    pub active: Vec<EeAreaEffectSavedRef>,
}

fn write_refs<H: CalamityIo>(h: &mut H, refs: &[EeAreaEffectSavedRef]) {
    write_ulong(h, refs.len() as u32);
    for r in refs {
        write_ulong(h, r.mOwner);
        write_long(h, r.mIndex);
    }
}

/// `EEAESaveRunningState`'s writes (their results unread, as the C++'s).
pub fn save<H: CalamityIo>(h: &mut H, r: &EeAreaEffectRunning) {
    write_ulong(h, r.units.len() as u32);
    for u in &r.units {
        write_ulong(h, u.id);
        write_ulong(h, u.own.len() as u32);
        for o in &u.own {
            o.write(h);
        }
        write_refs(h, &u.affecting);
    }
    write_refs(h, &r.active);
}

/// A count and its refs; a ref whose read failed is kept (as read so far), and the reads stop.
fn read_refs<H: CalamityIo>(h: &mut H, out: &mut Vec<EeAreaEffectSavedRef>) -> i32 {
    let mut count: u32 = 0;
    let mut result = read_ulong(h, &mut count);
    let mut i: u32 = 0;
    while i < count && result == 0 {
        let mut r = EeAreaEffectSavedRef::default();
        result = read_ulong(h, &mut r.mOwner);
        if result == 0 {
            result = read_long(h, &mut r.mIndex);
        }
        out.push(r);
        i += 1;
    }
    result
}

/// `EEAELoadRunningState`'s reads: the first error stops them (the unit or effect being read is kept as read so
/// far); the state is put back only when the result is 0.
pub fn load<H: CalamityIo>(h: &mut H) -> (i32, EeAreaEffectRunning) {
    let mut r = EeAreaEffectRunning::default();
    let mut count: u32 = 0;
    let mut result = read_ulong(h, &mut count);
    let mut u: u32 = 0;
    while u < count && result == 0 {
        let mut unit = SavedUnit::default();
        let mut own: u32 = 0;
        result = read_ulong(h, &mut unit.id);
        if result == 0 {
            result = read_ulong(h, &mut own);
        }
        let mut i: u32 = 0;
        while i < own && result == 0 {
            let mut o = EeAreaEffectSavedOwn::default();
            result = o.read(h);
            unit.own.push(o);
            i += 1;
        }
        if result == 0 {
            result = read_refs(h, &mut unit.affecting);
        }
        r.units.push(unit);
        u += 1;
    }
    if result == 0 {
        result = read_refs(h, &mut r.active);
    }
    (result, r)
}

// ---- the running state as the game builds and reads it (`EEAEManager.cpp`) -------------------------------------

impl EeAreaEffectRunning {
    /// Reject a short read before registering any first-tick work.
    pub fn load_queued(file: &mut impl CalamityIo, owner: &dyn crate::world::game_hooks::GameWorld) -> i32 {
        match Self::load_from(file) {
            Ok(state) => {
                owner.update(|world| world.fixups.restore_areas(state));
                0
            }
            Err(code) => code,
        }
    }

    /// A unit appended (its effects follow).
    pub fn add_unit(&mut self, id: u32) {
        self.units.push(SavedUnit { id, ..SavedUnit::default() });
    }
    /// One of the last unit's own effects appended (none without a unit).
    pub fn add_own(&mut self, own: EeAreaEffectSavedOwn) {
        if let Some(u) = self.units.last_mut() {
            u.own.push(own);
        }
    }
    /// An effect acting on the last unit appended (none without a unit).
    pub fn add_affecting(&mut self, reference: EeAreaEffectSavedRef) {
        if let Some(u) = self.units.last_mut() {
            u.affecting.push(reference);
        }
    }
    /// An effect of the active list appended.
    pub fn add_active(&mut self, reference: EeAreaEffectSavedRef) {
        self.active.push(reference);
    }
    /// [`save`] over the game's file (`FSFile`'s typed writes).
    pub fn save_to<H: CalamityIo>(&self, io: &mut H) {
        save(io, self);
    }
    /// [`load`] over the game's file: the state read, or the read's error.
    pub fn load_from<H: CalamityIo>(io: &mut H) -> Result<Self, i32> {
        match load(io) {
            (0, r) => Ok(r),
            (code, _) => Err(code),
        }
    }
}

#[cfg(test)]
// c_long/c_ulong are i32/u32 on Windows only: the casts are needed elsewhere
#[allow(clippy::unnecessary_cast)]
mod tests {
    use super::*;

    /// An in-memory file in the FSFile encodings (4-byte little-endian numbers, 1-byte bools); reads fail past
    /// `limit` bytes.
    #[derive(Default)]
    struct Mem {
        bytes: Vec<u8>,
        at: usize,
        limit: Option<usize>,
    }

    impl Mem {
        fn read_bytes(&mut self, n: usize) -> Option<&[u8]> {
            if self.at + n > self.limit.unwrap_or(self.bytes.len()) {
                return None;
            }
            let b = &self.bytes[self.at..self.at + n];
            self.at += n;
            Some(b)
        }
    }

    impl CalamityIo for Mem {
        fn read_ulong(&mut self, out: &mut u32) -> i32 {
            let Some(b) = self.read_bytes(4) else { return 5 };
            *out = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            0
        }
        fn read_long(&mut self, out: &mut i32) -> i32 {
            let Some(b) = self.read_bytes(4) else { return 5 };
            *out = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            0
        }
        fn read_f32(&mut self, out: &mut f32) -> i32 {
            let Some(b) = self.read_bytes(4) else { return 5 };
            *out = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            0
        }
        fn read_bool(&mut self, out: &mut bool) -> i32 {
            let Some(b) = self.read_bytes(1) else { return 5 };
            *out = b[0] != 0;
            0
        }
        fn write_ulong(&mut self, value: u32) -> i32 {
            self.bytes.extend(value.to_le_bytes());
            0
        }
        fn write_long(&mut self, value: i32) -> i32 {
            self.bytes.extend(value.to_le_bytes());
            0
        }
        fn write_f32(&mut self, value: f32) -> i32 {
            self.bytes.extend(value.to_le_bytes());
            0
        }
        fn write_bool(&mut self, value: bool) -> i32 {
            self.bytes.push(value as u8);
            0
        }
    }

    fn sample() -> EeAreaEffectRunning {
        EeAreaEffectRunning {
            units: vec![
                SavedUnit {
                    id: 17,
                    own: vec![
                        EeAreaEffectSavedOwn { mX: 1.5, mY: 2.5, ..Default::default() },
                        EeAreaEffectSavedOwn { mX: 3.0, mY: -1.0, mIsMorale: true, mDirty: true, mCount: 4 },
                    ],
                    affecting: vec![EeAreaEffectSavedRef { mOwner: 17, mIndex: 1 }],
                },
                SavedUnit { id: 30, own: vec![], affecting: vec![EeAreaEffectSavedRef::default()] },
            ],
            active: vec![
                EeAreaEffectSavedRef { mOwner: 17, mIndex: 0 },
                EeAreaEffectSavedRef { mOwner: 17, mIndex: 1 },
            ],
        }
    }

    #[test]
    fn the_saved_bytes_and_their_load() {
        let mut m = Mem::default();
        save(&mut m, &sample());
        let mut want = Vec::new();
        for w in [2u32, 17, 2] {
            want.extend(w.to_le_bytes());
        }
        want.extend(1.5f32.to_le_bytes());
        want.extend(2.5f32.to_le_bytes());
        want.push(0);
        want.extend(3.0f32.to_le_bytes());
        want.extend((-1.0f32).to_le_bytes());
        want.extend([1, 1]);
        want.extend(4u32.to_le_bytes());
        for w in [1u32, 17, 1, 30, 0, 1, u32::MAX, u32::MAX, 2, 17, 0, 17, 1] {
            want.extend(w.to_le_bytes());
        }
        assert_eq!(m.bytes, want);
        let (result, back) = load(&mut m);
        assert_eq!((result, back), (0, sample()));
    }

    #[test]
    fn a_failed_read_keeps_what_was_read_and_stops() {
        let mut full = Mem::default();
        save(&mut full, &sample());
        // the second own effect's y cut off: it is kept with x read, and nothing after it is read
        let mut m = Mem { bytes: full.bytes.clone(), limit: Some(12 + 9 + 4), ..Default::default() };
        let (result, r) = load(&mut m);
        assert_eq!(result, 5);
        assert_eq!(r.units.len(), 1);
        assert_eq!(r.units[0].own, [sample().units[0].own[0], EeAreaEffectSavedOwn { mX: 3.0, ..Default::default() }]);
        assert!(r.units[0].affecting.is_empty() && r.active.is_empty());
        // an empty file
        let (result, r) = load(&mut Mem::default());
        assert_eq!((result, r), (5, EeAreaEffectRunning::default()));
    }

    #[test]
    fn the_game_builds_a_state() {
        let mut r = EeAreaEffectRunning::default();
        r.add_active(EeAreaEffectSavedRef { mOwner: 5, mIndex: 0 });
        r.add_own(EeAreaEffectSavedOwn::default()); // no unit yet: dropped
        r.add_unit(9);
        r.add_own(EeAreaEffectSavedOwn { mX: 1.0, ..Default::default() });
        r.add_affecting(EeAreaEffectSavedRef { mOwner: 5, mIndex: 2 });
        assert_eq!(r.units.len(), 1);
        assert_eq!(r.units[0].id, 9);
        assert_eq!((r.units[0].own.len(), r.units[0].affecting.len()), (1, 1));
        assert_eq!(r.units[0].own[0].mX, 1.0);
        assert_eq!(r.units[0].affecting[0].mIndex, 2);
        assert_eq!(r.active, [EeAreaEffectSavedRef { mOwner: 5, mIndex: 0 }]);
    }
}
