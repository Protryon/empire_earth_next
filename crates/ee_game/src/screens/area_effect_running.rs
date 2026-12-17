//! Save area effects by owner ID and index, and stage decoded records for the simulation.
//! Database templates are installed at startup, before the running state is loaded.

use ee_sim::tech::area_effect::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS;
use ee_sim::tech::area_effect_save::*;
use ee_sim::tech::calamity_record::CalamityIo;

use crate::screens::game_cpp::AreaCpp;

/// An effect as its owner unit's id and its (last) index in the owner's own list; `(-1, -1)` without an owner.
fn reference<C: AreaCpp + ?Sized>(c: &mut C, effect: usize) -> EeAreaEffectSavedRef {
    let owner = c.aeh_owner(effect);
    if owner == 0 {
        return EeAreaEffectSavedRef { mOwner: u32::MAX, mIndex: -1 };
    }
    let mut r = EeAreaEffectSavedRef { mOwner: c.aes_unit_id(owner) as u32, mIndex: -1 };
    let own = c.aes_own_count(owner);
    for i in 0..own {
        if c.aes_own_at(owner, i) == effect {
            r.mIndex = i as i32;
        }
    }
    r
}

/// `EEAESaveRunningState`: the record built from the players' units and the active list, written through `io`.
pub(crate) fn save<C: AreaCpp + ?Sized, H: CalamityIo>(c: &mut C, io: &mut H) {
    let mut state = EeAreaEffectRunning::default();
    let players = c.cbh_num_players();
    for p in 1..players {
        let mut unit = c.civh_first_unit(p as i32);
        while unit != 0 {
            let u = c.aes_unit_complex(unit);
            if u != 0 && !(c.aes_own_count(u) == 0 && c.aes_affecting_count(u) == 0) {
                state.add_unit(c.aes_unit_id(u) as u32);
                for i in 0..c.aes_own_count(u) {
                    let e = c.aes_own_at(u, i);
                    let f = super::area_effect_obj::fields(c.records(), e);
                    let morale = f.mKind == EE_AREA_EFFECT_MORALE_FROM_BUILDINGS;
                    let (dirty, count) = (f.mDirty, f.mCount);
                    let own = EeAreaEffectSavedOwn {
                        mX: c.aes_effect_x(e),
                        mY: c.aes_effect_y(e),
                        mIsMorale: morale,
                        mDirty: morale && dirty,
                        mCount: if morale { count } else { 0 },
                    };
                    state.add_own(own);
                }
                for i in 0..c.aes_affecting_count(u) {
                    let e = c.aes_affecting_at(u, i);
                    let r = reference(c, e);
                    state.add_affecting(r);
                }
            }
            unit = c.civh_next_unit(unit);
        }
    }
    let manager = c.aem_manager();
    for i in 0..c.aem_effects_count(manager) {
        let e = c.aem_effects_at(manager, i);
        let r = reference(c, e);
        state.add_active(r);
    }
    state.save_to(io);
}

/// A byte buffer implementing [`CalamityIo`] (each value as 4 bytes; a bool as 1).
#[derive(Default)]
struct SaveBuffer {
    bytes: Vec<u8>,
    at: usize,
}

impl SaveBuffer {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let v = self.bytes.get(self.at..self.at + n)?;
        self.at += n;
        Some(v)
    }
}

impl CalamityIo for SaveBuffer {
    fn read_ulong(&mut self, out: &mut u32) -> i32 {
        let Some(v) = self.take(4) else { return 1 };
        *out = u32::from_le_bytes([v[0], v[1], v[2], v[3]]);
        0
    }
    fn read_long(&mut self, out: &mut i32) -> i32 {
        let Some(v) = self.take(4) else { return 1 };
        *out = i32::from_le_bytes([v[0], v[1], v[2], v[3]]);
        0
    }
    fn read_f32(&mut self, out: &mut f32) -> i32 {
        let Some(v) = self.take(4) else { return 1 };
        *out = f32::from_le_bytes([v[0], v[1], v[2], v[3]]);
        0
    }
    fn read_bool(&mut self, out: &mut bool) -> i32 {
        let Some(v) = self.take(1) else { return 1 };
        *out = v[0] != 0;
        0
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        0
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        0
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        0
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.bytes.push(value as u8);
        0
    }
}

/// Capture the same little-endian record as the file writer, including each
/// single-byte bool, without retaining a memory-file pointer.
pub(super) fn save_bytes<C: AreaCpp + ?Sized>(c: &mut C) -> Vec<u8> {
    let mut buf = SaveBuffer::default();
    save(c, &mut buf);
    buf.bytes
}

/// Register a fixup only after reading the entire record. Ownership passes to
/// the queue so dropping a queued fixup also drops its saved state.
pub(crate) fn load<H: CalamityIo>(io: &mut H, register: impl FnOnce(EeAreaEffectRunning)) -> i32 {
    match EeAreaEffectRunning::load_from(io) {
        Ok(state) => {
            register(state);
            0
        }
        Err(result) => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::game_cpp::Fake;

    #[test]
    fn a_reference_is_the_owners_id_and_last_index() {
        let mut fake = Fake::default();
        fake.answer("aeh_owner", &[5]).answer("aes_unit_id", &[77]).answer("aes_own_count", &[3]);
        fake.answer("aes_own_at", &[40, 41, 40]);
        let r = reference(&mut fake, 40);
        assert_eq!((r.mOwner, r.mIndex), (77, 2));
        let mut fake = Fake::default();
        let r = reference(&mut fake, 40);
        assert_eq!((r.mOwner, r.mIndex), (u32::MAX, -1));
    }

    #[test]
    fn a_truncated_save_does_not_queue_a_partial_fixup() {
        let mut buf = SaveBuffer { bytes: vec![0; 7], at: 0 };
        assert_ne!(load(&mut buf, |_| panic!("partial state registered")), 0);
    }

    #[test]
    fn the_save_queues_morale_and_references_by_owner_and_index() {
        // the save: one player, one unit with one morale effect acting on itself, active too
        let mut fake = Fake::default();
        fake.answer("cbh_num_players", &[2]).answer("civh_first_unit", &[10]);
        use crate::screens::area_effect_store::fixture;
        use ee_sim::tech::area_effect::EeAreaEffectFields;
        let effect = fixture::effect(
            &fake.areas,
            EeAreaEffectFields {
                mKind: EE_AREA_EFFECT_MORALE_FROM_BUILDINGS,
                mCount: 4,
                mDirty: true,
                ..Default::default()
            },
        );
        let e = effect.id as i64;
        fake.answer("aes_unit_complex", &[11]).answer("aes_own_count", &[1; 6]).answer("aes_own_at", &[e; 4]);
        fake.answer("aes_effect_x", &[2]).answer("aes_effect_y", &[3]);
        fake.answer("aes_affecting_count", &[1, 1]).answer("aes_affecting_at", &[e]);
        fake.answer("aeh_owner", &[11, 11]).answer("aes_unit_id", &[77; 3]).answer("aem_manager", &[9]);
        fake.answer("aem_effects_count", &[1]).answer("aem_effects_at", &[e]);
        let bytes = save_bytes(&mut fake);
        assert!(!bytes.is_empty());
        let mut buf = SaveBuffer { bytes, at: 0 };
        let mut queued = None;
        assert_eq!(load(&mut buf, |state| queued = Some(state)), 0);
        assert_eq!(buf.at, buf.bytes.len());
        let state = queued.expect("the saved state");
        let reference = EeAreaEffectSavedRef { mOwner: 77, mIndex: 0 };
        assert_eq!(state.active, [reference]);
        assert_eq!(
            state.units,
            [SavedUnit {
                id: 77,
                own: vec![EeAreaEffectSavedOwn { mX: 2., mY: 3., mIsMorale: true, mDirty: true, mCount: 4 }],
                affecting: vec![reference],
            }]
        );
    }
}
