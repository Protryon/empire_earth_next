//! The game's world under the contagion manager and its helpers (contagion_store.rs): the host's
//! `ee_contagion_world` (`EEContagionManager.cpp`'s) and the world views. The game holds its manager and calls its
//! methods with [`CppWorld`].
#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;

use crate::tech::contagion_save::ContagionNumber;
use crate::tech::contagion_store::*;

/// The game's world: the C++'s `ee_contagion_world`, the world views.
pub struct CppWorld;

fn call(op: u32, a: u64, b: u64, c: u64, x: f32, io: *mut c_void) -> i64 {
    // SAFETY: the C++ host's contract: every op answers on live objects of the running game
    unsafe { (crate::host::game().ee_contagion_world)(op, a, b, c, x, io) }
}

/// Reads [`ContagionUnit`] fields for typed [`crate::ids::UnitId`] from `world`'s `Units` arena.
pub fn unit_id_in(world: &crate::World, id: crate::ids::UnitId) -> ContagionUnit {
    match world.units().get(id) {
        Some(u) => ContagionUnit {
            alive: u.unit.mHitPoints > 0,
            complex: world.units().handle_of_opt(u.unit.mComplexUnit),
            id: u.rts.mUnitID,
            player: crate::units::rec::player_handle_in(world, u.rts.mPlayer),
        },
        None => ContagionUnit::default(),
    }
}

/// Reads [`ContagionUnit`] fields for `unit` from `world`'s `Units` arena.
pub fn unit_in(world: &crate::World, unit: u64) -> ContagionUnit {
    match crate::scenario::world_views::unit_id_in(world, unit) {
        Some(id) => unit_id_in(world, id),
        None => ContagionUnit::default(),
    }
}

impl ContagionWorld for CppWorld {
    fn unit(&mut self, unit: u64) -> ContagionUnit {
        if unit == 0 {
            return ContagionUnit::default();
        }
        crate::scenario::world_views::read_world(|w| unit_in(w, unit))
    }
    fn enemies(&mut self, player: u64, other_player: u64) -> bool {
        if player == 0 || other_player == 0 {
            return false;
        }
        crate::scenario::world_views::read_world(|w| {
            let (Some(pid), Some(oid)) =
                (w.player_id_of_addr(player as usize), w.player_id_of_addr(other_player as usize))
            else {
                return false;
            };
            let (Some(p), Some(o)) = (w.player(pid), w.player(oid)) else {
                return false;
            };
            p.saved.mEnemies.get(o.rts.mPlayerID as usize).copied().unwrap_or(0) != 0
        })
    }
    fn reference(&mut self, unit: u64, on: bool) {
        call(EE_CONTAGION_WORLD_REFERENCE, unit, on as u64, 0, 0.0, std::ptr::null_mut());
    }
    fn mark(&mut self, unit: u64, calamity: u64, on: bool) {
        call(EE_CONTAGION_WORLD_MARK, unit, calamity, on as u64, 0.0, std::ptr::null_mut());
    }
    fn infect(&mut self, functor: u64, unit: u64, calamity: u64) {
        call(EE_CONTAGION_WORLD_INFECT, functor, unit, calamity, 0.0, std::ptr::null_mut());
    }
    fn cure(&mut self, functor: u64, unit: u64, calamity: u64) {
        call(EE_CONTAGION_WORLD_CURE, functor, unit, calamity, 0.0, std::ptr::null_mut());
    }
    fn apply(&mut self, functor: u64, unit: u64, calamity: u64, elapsed: f32) {
        call(EE_CONTAGION_WORLD_APPLY, functor, unit, calamity, elapsed, std::ptr::null_mut());
    }
    fn functor_update(&mut self, functor: u64, calamity: u64, elapsed: f32) {
        call(EE_CONTAGION_WORLD_FUNCTOR_UPDATE, functor, 0, calamity, elapsed, std::ptr::null_mut());
    }
    fn near(&mut self, unit: u64, radius: f32, out: &mut Vec<u64>) {
        let mut list = EeContagionUnitList(std::mem::take(out));
        call(EE_CONTAGION_WORLD_NEAR, unit, 0, 0, radius, core::ptr::from_mut(&mut list).cast());
        *out = list.0;
    }
    fn can_infect(&mut self, functor: u64, unit: u64) -> bool {
        call(EE_CONTAGION_WORLD_CAN_INFECT, functor, unit, 0, 0.0, std::ptr::null_mut()) != 0
    }
    fn immune(&mut self, unit: u64) -> bool {
        call(EE_CONTAGION_WORLD_IMMUNE, unit, 0, 0, 0.0, std::ptr::null_mut()) != 0
    }
    fn random(&mut self) -> f32 {
        f32::from_bits(call(EE_CONTAGION_WORLD_RANDOM, 0, 0, 0, 0.0, std::ptr::null_mut()) as u32)
    }
    fn distance_squared(&mut self, unit: u64, other: u64) -> f32 {
        f32::from_bits(call(EE_CONTAGION_WORLD_DISTANCE, unit, other, 0, 0.0, std::ptr::null_mut()) as u32)
    }
    fn unit_by_id(&mut self, id: u32) -> u64 {
        call(EE_CONTAGION_WORLD_UNIT, id as u64, 0, 0, 0.0, std::ptr::null_mut()) as u64
    }
    fn calamity_checksum(&mut self, calamity: u64) -> i32 {
        call(EE_CONTAGION_WORLD_CALAMITY_CHECKSUM, calamity, 0, 0, 0.0, std::ptr::null_mut()) as i32
    }
    fn calamity_index(&mut self, calamity: u64) -> Option<u32> {
        let index = call(EE_CONTAGION_WORLD_CALAMITY_INDEX, calamity, 0, 0, 0.0, std::ptr::null_mut());
        (index >= 0).then_some(index as u32)
    }
    fn calamity_functor(&mut self, calamity: u64) -> u64 {
        call(EE_CONTAGION_WORLD_CALAMITY_FUNCTOR, calamity, 0, 0, 0.0, std::ptr::null_mut()) as u64
    }
    fn calamity_dump(&mut self, calamity: u64, file: u64) {
        call(EE_CONTAGION_WORLD_CALAMITY_DUMP, calamity, file, 0, 0.0, std::ptr::null_mut());
    }
    fn text(&mut self, file: u64, text: &str) {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        call(EE_CONTAGION_WORLD_TEXT, 0, file, 0, 0.0, bytes.as_mut_ptr().cast());
    }
    fn number(&mut self, file: u64, number: ContagionNumber<'_>) -> i32 {
        let op = number.op() as u64;
        let io = |value: *mut c_void| call(EE_CONTAGION_WORLD_FILE, op, file, 0, 0.0, value) as i32;
        match number {
            ContagionNumber::ReadUlong(v) => io(core::ptr::from_mut(v).cast()),
            ContagionNumber::ReadLong(v) => io(core::ptr::from_mut(v).cast()),
            ContagionNumber::ReadFloat(v) => io(core::ptr::from_mut(v).cast()),
            ContagionNumber::WriteUlong(mut v) => io(core::ptr::from_mut(&mut v).cast()),
            ContagionNumber::WriteLong(mut v) => io(core::ptr::from_mut(&mut v).cast()),
            ContagionNumber::WriteFloat(mut v) => io(core::ptr::from_mut(&mut v).cast()),
        }
    }
    fn capture(&mut self, kind: i32, a: i32, b: i32, x: f32, y: f32) {
        let mut y = y;
        call(
            EE_CONTAGION_WORLD_CAPTURE,
            kind as u32 as u64,
            a as u32 as u64,
            b as u32 as u64,
            x,
            core::ptr::from_mut(&mut y).cast(),
        );
    }
}
