//! The game's world under the contagion manager and its helpers (contagion_store.rs): the host's
//! `ee_contagion_world` (`EEContagionManager.cpp`'s) and the world views. The game holds its manager and calls its
//! methods with [`CppWorld`].
#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

use crate::tech::contagion_save::ContagionNumber;
use crate::tech::contagion_store::*;
use crate::world::{PlayerView, UnitView, WorldRead};

/// The game's world: the C++'s `ee_contagion_world`, the world views.
pub struct CppWorld;

fn call(op: u32, a: u64, b: u64, c: u64, x: f32, io: *mut c_void) -> i64 {
    // SAFETY: the C++ host's contract: every op answers on live objects of the running game
    unsafe { (crate::host::game().ee_contagion_world)(op, a, b, c, x, io) }
}

impl ContagionWorld for CppWorld {
    fn unit(&mut self, unit: u64) -> ContagionUnit {
        // SAFETY: the simulation thread inside a call from C++; a held or listed unit is live (referenced)
        let t = unsafe { WorldRead::begin() };
        match unsafe { UnitView::of(&t, unit) } {
            Some(v) => ContagionUnit {
                alive: v.hit_points() > 0,
                complex: v.complex_unit_handle(),
                id: v.id() as c_ulong,
                player: v.player().map_or(0, |p| p.handle()),
            },
            None => ContagionUnit::default(),
        }
    }
    fn enemies(&mut self, player: u64, other_player: u64) -> bool {
        // SAFETY: as `unit`; units' players are live
        let t = unsafe { WorldRead::begin() };
        let (Some(p), Some(o)) = (unsafe { PlayerView::of(&t, player) }, unsafe { PlayerView::of(&t, other_player) })
        else {
            return false;
        };
        p.enemy(o.id() as usize) != 0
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
        call(EE_CONTAGION_WORLD_NEAR, unit, 0, 0, radius, &mut list as *mut EeContagionUnitList as *mut c_void);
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
    fn unit_by_id(&mut self, id: c_ulong) -> u64 {
        call(EE_CONTAGION_WORLD_UNIT, id as u64, 0, 0, 0.0, std::ptr::null_mut()) as u64
    }
    fn calamity_checksum(&mut self, calamity: u64) -> c_long {
        call(EE_CONTAGION_WORLD_CALAMITY_CHECKSUM, calamity, 0, 0, 0.0, std::ptr::null_mut()) as c_long
    }
    fn calamity_index(&mut self, calamity: u64) -> Option<c_ulong> {
        let index = call(EE_CONTAGION_WORLD_CALAMITY_INDEX, calamity, 0, 0, 0.0, std::ptr::null_mut());
        (index >= 0).then_some(index as c_ulong)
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
        call(EE_CONTAGION_WORLD_TEXT, 0, file, 0, 0.0, bytes.as_mut_ptr() as *mut c_void);
    }
    fn number(&mut self, file: u64, number: ContagionNumber<'_>) -> c_long {
        let op = number.op() as u64;
        let io = |value: *mut c_void| call(EE_CONTAGION_WORLD_FILE, op, file, 0, 0.0, value) as c_long;
        match number {
            ContagionNumber::ReadUlong(v) => io(v as *mut c_ulong as *mut c_void),
            ContagionNumber::ReadLong(v) => io(v as *mut c_long as *mut c_void),
            ContagionNumber::ReadFloat(v) => io(v as *mut f32 as *mut c_void),
            ContagionNumber::WriteUlong(mut v) => io(&mut v as *mut c_ulong as *mut c_void),
            ContagionNumber::WriteLong(mut v) => io(&mut v as *mut c_long as *mut c_void),
            ContagionNumber::WriteFloat(mut v) => io(&mut v as *mut f32 as *mut c_void),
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
            &mut y as *mut f32 as *mut c_void,
        );
    }
}
