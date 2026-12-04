//! `RTSTile`'s bodies (LLE round 8, from `src/RTS Engine/Map/RTSTile.cpp`; RTSTile is folded into `EETile` since the
//! scenario/RTS lane's round 4): a tile's checksum, its saved height and visibility words, its dump and its unit
//! list's removals and search. Simulation code (the oracle and the saves).
//!
//! The class stays C++ (`ee/EEMap.h` `EETile`, no virtuals). Its members and its unit list's nodes (`EETUnitList`)
//! are read at the world layout's offsets (ee_sim world layout.rs, `EEWorldLayoutRegister`), the file through
//! ee_base's [`CppFile`], the dump through the C library; [`TileCpp`] keeps those calls a trait so the tests can
//! stand in for them. Only the node's free is C++ (`ee_rtstcpp_free_node`: the node goes back to EETile's pool).

use core::ffi::{c_char, c_long, c_ulong};

ee_base::cpp_shims! {
    trait TileCpp;
    fn terrain_type(tile: usize) -> c_long = rust::terrain_type;
    fn visibility(tile: usize) -> *const u32 = rust::visibility;
    fn height_slot(tile: usize) -> *mut f32 = rust::height_slot;
    fn units_slot(tile: usize) -> *mut usize = rust::units_slot;
    fn node_unit(node: usize) -> usize = rust::node_unit;
    fn node_next_slot(node: usize) -> *mut usize = rust::node_next_slot;
    fn free_node(node: usize) = rust::free_node;
    fn read_float(file: usize, out: ee_base::shim::ShimOut<f32>) -> c_long = rust::read_float;
    fn write_float(file: usize, value: f32) -> c_long = rust::write_float;
    fn read_bytes(file: usize, data: *mut u8, length: c_ulong, done: *mut c_ulong) -> c_long = rust::read_bytes;
    fn write_bytes(file: usize, data: *const u8, length: c_ulong, done: *mut c_ulong) -> c_long = rust::write_bytes;
    fn puts(file: usize, text: *const c_char) = rust::puts;
}

/// The calls [`TileCpp`] answers in Rust: the members at the world layout's offsets, the C++ file through
/// [`CppFile`] (the `char*` overloads the original's Load and Save made), the dump's lines through `fputs`.
#[cfg(not(test))]
mod rust {
    use core::ffi::{c_char, c_int, c_long, c_ulong, c_void};
    use ee_base::fs::cppfile::CppFile;
    use ee_base::shim::ShimOut;
    use ee_sim::world::layout::layout;

    fn at<T>(object: usize, offset: u64) -> *mut T {
        (object + offset as usize) as *mut T
    }
    pub fn terrain_type(tile: usize) -> c_long {
        // SAFETY: a live tile's `mTerrainType`
        unsafe { *at::<c_long>(tile, layout().tile_terrain_type) }
    }
    pub fn visibility(tile: usize) -> *const u32 {
        // SAFETY: a live tile's `mVisibility`
        unsafe { *at::<*const u32>(tile, layout().tile_visibility) }
    }
    pub fn height_slot(tile: usize) -> *mut f32 {
        at(tile, layout().tile_height)
    }
    pub fn units_slot(tile: usize) -> *mut usize {
        at(tile, layout().tile_units)
    }
    pub fn node_unit(node: usize) -> usize {
        // SAFETY: a live node's `mUnit`
        unsafe { *at::<usize>(node, layout().unit_node_unit) }
    }
    pub fn node_next_slot(node: usize) -> *mut usize {
        at(node, layout().unit_node_next)
    }
    #[repr(C)]
    pub(crate) struct TileUnitNode {
        pub unit: usize,
        pub next: usize,
    }
    static NODE_POOL: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

    pub fn add_unit(unit: usize, next: usize) -> usize {
        if unit != 0 {
            ee_sim::units::unit_calls::shims::reference(unit);
        }
        let node = NODE_POOL
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop()
            .unwrap_or_else(|| Box::into_raw(Box::new(TileUnitNode { unit: 0, next: 0 })) as usize);
        // SAFETY: freshly popped or allocated `TileUnitNode`
        unsafe {
            let n = &mut *(node as *mut TileUnitNode);
            n.unit = unit;
            n.next = next;
        }
        node
    }

    pub fn free_node(node: usize) {
        // SAFETY: a live `TileUnitNode` from `add_unit`
        unsafe {
            let n = &mut *(node as *mut TileUnitNode);
            let unit = n.unit;
            n.unit = 0;
            n.next = 0;
            if unit != 0 {
                ee_sim::units::unit_calls::shims::dereference(unit);
            }
        }
        NODE_POOL.lock().unwrap_or_else(|e| e.into_inner()).push(node);
    }

    pub fn release_pool() {
        let nodes = std::mem::take(&mut *NODE_POOL.lock().unwrap_or_else(|e| e.into_inner()));
        for node in nodes {
            // SAFETY: each entry was allocated by `Box::into_raw` in `add_unit`
            unsafe { drop(Box::from_raw(node as *mut TileUnitNode)) };
        }
    }

    pub fn set_pool_size(chunk_size: c_ulong, _max_chunks: c_ulong) {
        NODE_POOL.lock().unwrap_or_else(|e| e.into_inner()).reserve(chunk_size as usize);
    }
    pub fn read_float(file: usize, out: ShimOut<f32>) -> c_long {
        // SAFETY: the tile's height slot
        CppFile(file as *mut c_void).read_f32(unsafe { &mut *out.0 }) as c_long
    }
    pub fn write_float(file: usize, value: f32) -> c_long {
        CppFile(file as *mut c_void).write_f32(value) as c_long
    }
    pub fn read_bytes(file: usize, data: *mut u8, length: c_ulong, done: *mut c_ulong) -> c_long {
        // SAFETY: the tile's visibility words cover `length` bytes
        let out = unsafe { core::slice::from_raw_parts_mut(data, length as usize) };
        let (status, read) = CppFile(file as *mut c_void).read_text(out);
        // SAFETY: the caller's count
        unsafe { *done = read };
        status as c_long
    }
    pub fn write_bytes(file: usize, data: *const u8, length: c_ulong, done: *mut c_ulong) -> c_long {
        // SAFETY: as `read_bytes`
        let bytes = unsafe { core::slice::from_raw_parts(data, length as usize) };
        let (status, written) = CppFile(file as *mut c_void).write_text(bytes);
        // SAFETY: the caller's count
        unsafe { *done = written };
        status as c_long
    }
    extern "C" {
        fn fputs(text: *const c_char, file: *mut c_void) -> c_int;
    }
    pub fn puts(file: usize, text: *const c_char) {
        // SAFETY: the dump's C stream and a NUL-terminated line
        unsafe { fputs(text, file as *mut c_void) };
    }
}

const OK: c_long = 0;

/// `GetVisibility`: player `id`'s count, two 16-bit entries a word, its low byte.
fn visibility_of(words: *const u32, id: c_ulong) -> c_ulong {
    // SAFETY: the tile's words cover every player
    let w = unsafe { *words.add((id >> 1) as usize) };
    ((w >> ((id & 1) << 4)) & 0xff) as c_ulong
}

/// The visibility words' bytes for `players` (two players a word).
fn visibility_bytes(players: c_ulong) -> c_ulong {
    ((players >> 1) + (players & 1)) * 4
}

/// `RTSTile::GetChecksum`: the terrain type plus every player's visibility count.
pub fn checksum<C: TileCpp>(c: &mut C, tile: usize, players: c_ulong) -> c_long {
    let words = c.visibility(tile);
    let mut count: c_long = 0;
    for i in 0..players {
        count = count.wrapping_add(visibility_of(words, i) as c_long);
    }
    c.terrain_type(tile).wrapping_add(count)
}

/// `RTSTile::Load`: the height, then the visibility words.
pub fn load<C: TileCpp>(c: &mut C, tile: usize, file: usize, players: c_ulong) -> c_long {
    let height = c.height_slot(tile);
    let r = c.read_float(file, ee_base::shim::ShimOut(height));
    if r != OK {
        return r;
    }
    let words = c.visibility(tile) as *mut u8;
    let mut done: c_ulong = 0;
    c.read_bytes(file, words, visibility_bytes(players), &mut done)
}

/// `RTSTile::Save`: the height, then the visibility words.
pub fn save<C: TileCpp>(c: &mut C, tile: usize, file: usize, players: c_ulong) -> c_long {
    // SAFETY: the tile's member
    let height = unsafe { *c.height_slot(tile) };
    let r = c.write_float(file, height);
    if r != OK {
        return r;
    }
    let words = c.visibility(tile) as *const u8;
    let mut done: c_ulong = 0;
    c.write_bytes(file, words, visibility_bytes(players), &mut done)
}

/// `RTSTile::Dump`: every player's visibility count, then the terrain type.
pub fn dump<C: TileCpp>(c: &mut C, tile: usize, file: usize, players: c_ulong) {
    let words = c.visibility(tile);
    for i in 0..players {
        let line = format!("Tile Vis Count For Player {} has a value of {}\n\0", i, visibility_of(words, i) as c_long);
        c.puts(file, line.as_ptr().cast());
    }
    let line = format!("Tile Terrain Type has value {}\n\0", c.terrain_type(tile));
    c.puts(file, line.as_ptr().cast());
}

/// `RTSTile::RemoveAllUnits`: every node freed (back to the pool), the list emptied.
///
/// # Safety
/// `tile` is a live tile.
pub unsafe fn remove_all_units<C: TileCpp>(c: &mut C, tile: usize) {
    let mut node = unsafe { *c.units_slot(tile) };
    while node != 0 {
        let next = unsafe { *c.node_next_slot(node) };
        c.free_node(node);
        node = next;
    }
    unsafe { *c.units_slot(tile) = 0 };
}

/// `RTSTile::RemoveUnit`: the unit's first node unlinked and freed.
///
/// # Safety
/// `tile` is a live tile.
pub unsafe fn remove_unit<C: TileCpp>(c: &mut C, tile: usize, unit: usize) {
    let mut previous = 0usize;
    let mut node = unsafe { *c.units_slot(tile) };
    while node != 0 {
        if c.node_unit(node) == unit {
            let next = unsafe { *c.node_next_slot(node) };
            unsafe {
                if previous != 0 {
                    *c.node_next_slot(previous) = next;
                } else {
                    *c.units_slot(tile) = next;
                }
            }
            c.free_node(node);
            return;
        }
        previous = node;
        node = unsafe { *c.node_next_slot(node) };
    }
}

/// `RTSTile::HasUnit`.
///
/// # Safety
/// `tile` is a live tile.
pub unsafe fn has_unit<C: TileCpp>(c: &mut C, tile: usize, unit: usize) -> bool {
    let mut node = unsafe { *c.units_slot(tile) };
    while node != 0 {
        if c.node_unit(node) == unit {
            return true;
        }
        node = unsafe { *c.node_next_slot(node) };
    }
    false
}

#[cfg(not(test))]
pub(crate) use rust::TileUnitNode;

#[cfg(not(test))]
pub(crate) mod ffi {
    use super::*;
    use core::ffi::c_void;
    use ee_base::shim::ShimFfi as Ffi;

    /// `RTSTile::RemoveAllUnits`.
    ///
    /// # Safety
    /// `tile` is a live tile.
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_tile_remove_all_units(tile: *mut c_void) {
        unsafe { remove_all_units(&mut Ffi, tile as usize) }
    }

    /// `RTSTile::RemoveUnit`.
    ///
    /// # Safety
    /// `tile` is a live tile.
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_tile_remove_unit(tile: *mut c_void, unit: *mut c_void) {
        unsafe { remove_unit(&mut Ffi, tile as usize, unit as usize) }
    }

    /// `RTSTile::HasUnit`.
    ///
    /// # Safety
    /// `tile` is a live tile.
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_tile_has_unit(tile: *mut c_void, unit: *mut c_void) -> bool {
        unsafe { has_unit(&mut Ffi, tile as usize, unit as usize) }
    }

    /// `EETile::AddUnit`: takes a unit list node from the pool for `unit` (referencing it) ahead of `next`.
    ///
    /// # Safety
    /// `unit` is a live `EEUnit*`; `next` is NULL or a live node.
    #[no_mangle]
    pub unsafe extern "C" fn ee_rts_tile_add_unit(unit: *mut c_void, next: *mut c_void) -> *mut c_void {
        rust::add_unit(unit as usize, next as usize) as *mut c_void
    }

    /// `EETile::ReleaseUnitListPool`: frees the tile unit list node pool.
    #[no_mangle]
    pub extern "C" fn ee_rts_tile_release_pool() {
        rust::release_pool();
    }

    /// `EETile::SetUnitListPoolSize`: reserves capacity in the tile unit list node pool.
    #[no_mangle]
    pub extern "C" fn ee_rts_tile_set_pool_size(chunk_size: c_ulong, max_chunks: c_ulong) {
        rust::set_pool_size(chunk_size, max_chunks);
    }
}

/// `EETile::AddUnit` for Rust callers.
pub(crate) fn add_unit_node(unit: usize, next: usize) -> usize {
    #[cfg(not(test))]
    return rust::add_unit(unit, next);
    #[cfg(test)]
    {
        let _ = (unit, next);
        0
    }
}

/// `EETile::ReleaseUnitListPool` for Rust callers (`app_direct_ops.rs`).
#[allow(dead_code)]
pub(crate) fn release_unit_list_pool() {
    #[cfg(not(test))]
    rust::release_pool();
}

/// `EETile::SetUnitListPoolSize` for Rust callers (`app_direct_ops.rs`).
#[allow(dead_code)]
pub(crate) fn set_unit_list_pool_size(chunk_size: c_ulong, max_chunks: c_ulong) {
    #[cfg(not(test))]
    rust::set_pool_size(chunk_size, max_chunks);
    #[cfg(test)]
    let _ = (chunk_size, max_chunks);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::shim::ShimFake;

    #[test]
    fn the_checksum_adds_each_players_low_byte() {
        let words = [0x0203_0105u32, 0x0000_0007];
        let mut c = ShimFake::default();
        c.answer("visibility", &[words.as_ptr() as i64]);
        c.answer("terrain_type", &[10]);
        // players 0..3: 5, 3, 7
        assert_eq!(checksum(&mut c, 1, 3), 10 + 5 + 3 + 7);
        assert_eq!(visibility_bytes(3), 8);
        assert_eq!(visibility_bytes(4), 8);
        assert_eq!(visibility_bytes(1), 4);
    }

    /// Nodes as (unit, next) pairs in a vector; the fake's node shims point into it.
    #[test]
    fn removing_a_unit_relinks_and_frees_its_node() {
        // nodes: [unit 7 -> 1], [unit 8 -> 2], [unit 9 -> end]
        let mut next = [0usize; 3];
        let base = next.as_mut_ptr() as usize;
        let node = |i: usize| 0x1000 + i;
        next[0] = node(1);
        next[1] = node(2);
        next[2] = 0;
        let mut head = node(0);
        let mut c = ShimFake::default();
        c.answer("units_slot", &[&mut head as *mut _ as i64; 8]);
        c.answer("node_unit", &[7, 8]);
        // node_next_slot(node(i)) -> &next[i]: answered in call order (the walk asks node 0, then node 1 twice)
        c.answer("node_next_slot", &[base as i64, (base + 8) as i64, base as i64]);
        unsafe { remove_unit(&mut c, 1, 8) };
        assert_eq!(next[0], node(2), "node 0 now links past node 1");
        assert!(c.calls().ends_with(&format!("free_node({})", node(1))));
        let mut c = ShimFake::default();
        c.answer("units_slot", &[&mut head as *mut _ as i64; 8]);
        c.answer("node_unit", &[7]);
        assert!(unsafe { has_unit(&mut c, 1, 7) });
    }
}
