//! The units' questions of a map and its terrain mesh (sim round 1): the unit hosts' cases that read
//! `gWorld.mMap->mTerrainMesh` or called `EEMap`'s geometry (EEComplexUnit.cpp, EEUnitAI.cpp, EEUnitClass.cpp,
//! EEFOFindNewTargetNearOldTarget.cpp) are answered from ee_sim (units host_fwd.rs) through these exports. `map` is
//! an `EEMap*`; 0 names the world's (`gWorld.mMap`).

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

use ee_base::math::types::Ge3DPoint;
use ee_render::ge::tmobj::{
    ee_ge_tm_closest_tile_point, ee_ge_tm_get, ee_ge_tm_is_space_tile, ee_ge_tm_is_valid, ee_ge_tm_mesh_z,
    ee_ge_tm_point, ee_ge_tm_point_edit, ee_ge_tm_tile_edit, EeGeTerrainMesh, EeGeTmVal,
};

/// The map's mesh (`mTerrainMesh`'s Rust object); the world's map for 0.
fn mesh(map: u64) -> *mut EeGeTerrainMesh {
    let m = if map == 0 { super::map::world_map() } else { map as usize };
    super::rast::mesh_of(m) as *mut EeGeTerrainMesh
}

/// `GetIsSpaceMap()`.
pub const EE_UNITS_MAP_Q_SPACE_MAP: u32 = 0;
/// `GetIsValidTile(x, y)`.
pub const EE_UNITS_MAP_Q_VALID_TILE: u32 = 1;
/// `GetIsSpaceTile(x, y)`.
pub const EE_UNITS_MAP_Q_SPACE_TILE: u32 = 2;
/// `ReferenceTile(x, y)`.
pub const EE_UNITS_MAP_Q_REFERENCE_TILE: u32 = 3;
/// `DereferenceTile(x, y)`.
pub const EE_UNITS_MAP_Q_DEREFERENCE_TILE: u32 = 4;
/// `GetZ(x, y)`, as float bits.
pub const EE_UNITS_MAP_Q_Z_BITS: u32 = 5;

/// One of the mesh's inline members (`EE_UNITS_MAP_Q_*`), as GETerrainMesh.h forwards it.
#[no_mangle]
pub extern "C" fn ee_units_map_mesh_q(map: u64, what: u32, x: c_ulong, y: c_ulong) -> i64 {
    let m = mesh(map);
    // SAFETY: a live map's mesh, the coordinates as the C++ statement passed them
    unsafe {
        match what {
            EE_UNITS_MAP_Q_SPACE_MAP => i64::from(ee_ge_tm_get(m, EeGeTmVal::SpaceTileCount) > 0),
            EE_UNITS_MAP_Q_VALID_TILE => i64::from(ee_ge_tm_is_valid(m, x, y, true)),
            EE_UNITS_MAP_Q_SPACE_TILE => i64::from(ee_ge_tm_is_space_tile(m, x, y)),
            EE_UNITS_MAP_Q_REFERENCE_TILE => {
                ee_ge_tm_tile_edit(m, x, y, 0, 0);
                0
            }
            EE_UNITS_MAP_Q_DEREFERENCE_TILE => {
                ee_ge_tm_tile_edit(m, x, y, 1, 0);
                0
            }
            _ => i64::from((*ee_ge_tm_point(m, x, y)).z.to_bits()),
        }
    }
}

/// `mTerrainMesh->GetMeshZ(x, y)` (`EEMap::GetHeight` of the point).
#[no_mangle]
pub extern "C" fn ee_units_map_mesh_z(map: u64, x: f32, y: f32) -> f32 {
    // SAFETY: a live map's mesh
    unsafe { ee_ge_tm_mesh_z(mesh(map), x, y) }
}

/// `EEMap::GetGroundPoint(point, out)` (`out` may be `point`).
///
/// # Safety
/// `point` and `out` are three floats each.
#[no_mangle]
pub unsafe extern "C" fn ee_units_map_ground_point(map: u64, point: *const f32, out: *mut f32) {
    // SAFETY: the caller's points (a Ge3DPoint is its three floats)
    unsafe {
        super::map::ee_gamecpp_map_ground_point(mesh(map) as *const c_void, point.cast::<Ge3DPoint>(), out.cast())
    }
}

/// `EEMap::GetClosestTile(point, x, y)`: the mesh's closest tile into the coordinates, and the map's tile there (0:
/// none).
///
/// # Safety
/// `point` is three floats; `x` and `y` are valid.
#[no_mangle]
pub unsafe extern "C" fn ee_units_map_closest_tile(map: u64, point: *const f32, x: *mut c_long, y: *mut c_long) -> u64 {
    let m = if map == 0 { super::map::world_map() } else { map as usize };
    // SAFETY: the caller's point and coordinates
    unsafe {
        ee_ge_tm_closest_tile_point(mesh(map), point.cast::<Ge3DPoint>(), x, y);
        super::map::map_tile(m, i64::from(*x), i64::from(*y)) as u64
    }
}

/// The map's `mTerrainMesh` (its `GETerrainMesh*`: the levelling's mesh handle).
#[no_mangle]
pub extern "C" fn ee_units_map_mesh_handle(map: u64) -> u64 {
    let m = if map == 0 { super::map::world_map() } else { map as usize };
    // SAFETY: a live map's record
    unsafe { (*crate::rts::map::objects_of(m)).mTerrainMesh as u64 }
}

/// `GETerrainMesh::GetZ(x, y)` of the mesh handle, or `SetZ(x, y, z)` (`set`; the answer is then `z`).
#[no_mangle]
pub extern "C" fn ee_units_mesh_handle_z(mesh: u64, x: c_ulong, y: c_ulong, set: bool, z: f32) -> f32 {
    // SAFETY: a live GETerrainMesh (no vtable: its one member is the pointer to its Rust object); the point exists
    unsafe {
        let m = *(mesh as usize as *const *mut EeGeTerrainMesh);
        if set {
            ee_ge_tm_point_edit(m, x, y, 0, 0, z);
            z
        } else {
            (*ee_ge_tm_point(m, x, y)).z
        }
    }
}

// ---- the world's managers the unit hosts asked (sim round 1): the calamity manager, the weather

/// `USingleton<EECalamityManager>::GetInstance()`'s `IsCalamityActive(class_enum)` (false before the manager exists:
/// a new manager has no calamity).
#[no_mangle]
pub extern "C" fn ee_units_g_calamity_active(class_enum: c_long) -> bool {
    let m = super::calamity_objects::calamity_manager();
    m != 0 && super::calamity_objects::ee_gamecpp_calamity_is_active(m as *mut c_void, class_enum)
}

/// The manager's class of the enum (`ee_gamecpp_calamity_class_of`; NULL before the manager exists: a new manager has
/// no class).
#[no_mangle]
pub extern "C" fn ee_units_g_calamity_class(class_enum: c_ulong) -> *mut c_void {
    let m = super::calamity_objects::calamity_manager();
    if m == 0 {
        return std::ptr::null_mut();
    }
    super::calamity_objects::ee_gamecpp_calamity_class_of(m as *mut c_void, class_enum)
}

/// The manager's class's `LoadMedia` (`load`) or `UnloadMedia` for the player (`ee_gamecpp_calamity_class_media`).
#[no_mangle]
pub extern "C" fn ee_units_g_calamity_media(player: *mut c_void, class_enum: c_ulong, load: bool) {
    let m = super::calamity_objects::calamity_manager();
    if m != 0 {
        super::calamity_objects::ee_gamecpp_calamity_class_media(m as *mut c_void, player, class_enum, load);
    }
}

/// `EECalamityManager::GetInstance()->CreateCalamity(...)`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn ee_units_g_calamity_create(
    kind: i32,
    class_enum: c_ulong,
    caster_id: c_ulong,
    target_id: c_ulong,
    x: c_long,
    y: c_long,
    player: c_ulong,
) -> bool {
    let m = super::calamity_objects::calamity_manager();
    m != 0
        && super::calamity_objects::ee_gamecpp_calamity_create(
            m as *mut c_void,
            kind,
            class_enum,
            caster_id,
            target_id,
            x,
            y,
            player,
        )
}

/// `gWorld.mEnvironmentManager`'s `IsInStorm(tile (x, y), false, true)`.
#[no_mangle]
pub extern "C" fn ee_units_g_in_storm(x: c_long, y: c_long) -> bool {
    let tile: [c_long; 2] = [x, y];
    super::weather::ee_gamecpp_env_is_in_storm(
        super::records::g_fields().mEnvironmentManager as *mut c_void,
        tile.as_ptr().cast(),
        false,
        true,
    )
}
