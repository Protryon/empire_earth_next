//! The statements of `ee_screenscpp_seax` (`Scenario Editor Actions/EESEARust.cpp`) that only read a Rust record or
//! call a Rust export, answered here (scenario/RTS round 5, fork G; were the C++ host's cases): the map's paints and
//! cliffs, the mini map's redraws, the ghosts, the units', classes' and players' members and the units' calls.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::editor::editor_actions as a;
use crate::editor::editor_place as pl;
use crate::editor::editor_seax::*;
use crate::editor::editor_whole as w;
use crate::gamecpp::records::{
    complex_of_in, current_player_in, player_at, try_with_class_in, try_with_unit_class_in, uc_at_in, unit_class_in,
    unit_handle_opt_in, unit_player_in,
};
use ee_base::math::types::GeTransformation;

/// cbindgen:ignore
mod sys {

    pub(crate) use crate::gamecpp::camera_io::ee_screenscpp_camera_set_location;
    pub(crate) use ee_sim::units::cls_level::LevelSite;
    pub(crate) use ee_sim::units::player_rest::CloakChange;
    pub(crate) use ee_sim::units::ucn_noted::facing_quarter_in;
}

/// `kUnitTypePathPoint`, `kUnitCategoryResource` (rust/sim/unit_ids.h)
const PATH_POINT: u32 = 223;
const CATEGORY_RESOURCE: u32 = 1;

static SEAX_RMAP: std::sync::Mutex<(Vec<usize>, [f32; 3])> = std::sync::Mutex::new((Vec::new(), [0.0; 3]));

/// A statement answered here, None for the C++'s. `i` and `f` the statement's integers and floats, `p` and `q` its
/// objects.
#[allow(clippy::too_many_arguments)]
pub(crate) fn native(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    p: usize,
    q: usize,
    t: Option<&mut GeTransformation>,
    integers: &[i32],
    f: &mut [f32],
    sim_world: &mut ee_sim::World,
) -> Option<isize> {
    const SEW: u32 = EE_SCREENS_SEAX_SEW;
    const SEP: u32 = EE_SCREENS_SEAX_SEP;
    const SEU: u32 = EE_SCREENS_SEAX_SEU;
    const ROTATE: u32 = SEW + w::EE_SCREENS_SEW_OP_ROTATE;
    const PLAYER_COUNT: u32 = SEW + w::EE_SCREENS_SEW_OP_PLAYER_COUNT;
    const PAINT_TERRAIN: u32 = SEW + w::EE_SCREENS_SEW_OP_PAINT_TERRAIN;
    const SEW_CLIFFS: u32 = SEW + w::EE_SCREENS_SEW_OP_UPDATE_CLIFFS;
    const LOCAL_PLAYER: u32 = SEW + w::EE_SCREENS_SEW_OP_LOCAL_PLAYER;
    const SEP_PITCHES: u32 = SEP + pl::EE_SCREENS_SEP_PITCHES;
    const HAS_COMPLEX: u32 = SEU + a::EE_SCREENS_SEU_HAS_COMPLEX;
    const TURNS: u32 = SEU + a::EE_SCREENS_SEU_TURNS;
    const SEU_PATH_POINT: u32 = SEU + a::EE_SCREENS_SEU_PATH_POINT;
    const OFF_MAP: u32 = SEU + a::EE_SCREENS_SEU_OFF_MAP;
    const ON_TILE: u32 = SEU + a::EE_SCREENS_SEU_ON_TILE;
    const SEU_PLAYER: u32 = SEU + a::EE_SCREENS_SEU_PLAYER;
    const CARGO_COUNT: u32 = SEU + a::EE_SCREENS_SEU_CARGO_COUNT;
    const KILL_CARGO: u32 = SEU + a::EE_SCREENS_SEU_KILL_CARGO;
    const CARGO: u32 = SEU + a::EE_SCREENS_SEU_CARGO;
    const SEU_UNIT: u32 = SEU + a::EE_SCREENS_SEU_UNIT;
    const PREPARE_SAVE: u32 = SEW + w::EE_SCREENS_SEW_OP_PREPARE_SAVE;
    const DEFAULT_TERRAIN: u32 = SEW + w::EE_SCREENS_SEW_OP_DEFAULT_TERRAIN;
    const SEU_PLAYER_UNIT: u32 = SEU + a::EE_SCREENS_SEU_PLAYER_UNIT;
    const SEP_TERRAIN_PITCH: u32 = SEP + pl::EE_SCREENS_SEP_TERRAIN_PITCH;
    const POINT: u32 = SEW + w::EE_SCREENS_SEW_OP_POINT;
    const TILE: u32 = SEW + w::EE_SCREENS_SEW_OP_TILE;
    const GET_Z: u32 = SEW + w::EE_SCREENS_SEW_OP_GET_Z;
    const SET_Z: u32 = SEW + w::EE_SCREENS_SEW_OP_SET_Z;
    const NORMAL: u32 = SEW + w::EE_SCREENS_SEW_OP_NORMAL;
    const SHORELINES: u32 = SEW + w::EE_SCREENS_SEW_OP_SHORELINES;
    const WATER_COLOR: u32 = SEW + w::EE_SCREENS_SEW_OP_WATER_COLOR;
    const SEW_CAM: u32 = SEW + w::EE_SCREENS_SEW_OP_CAMERA;
    const SEP_LEVEL: u32 = SEP + pl::EE_SCREENS_SEP_LEVEL;
    let i = |k: usize| integers[k];
    // the C++'s (long)i[k] (and its conversion to unsigned long)
    let l = |k: usize| i(k) as i32;
    let u = |k: usize| i(k) as i32 as u32;
    let map = || crate::gamecpp::records::world_rts(&sim_world.shared).mMap as usize;
    // `EEUnitClass::IsLandBuilding()` (its class body)
    let land = |class: usize, sim_world: &ee_sim::World| {
        ee_sim::units::cls_dispatch::class_is_land_building(ee_sim::ids::UnitClassHandle::from_raw(class), sim_world)
    };
    // `gWorld.mMap->mTerrainMesh`'s Rust object, `gWorld.mMap->GetTile(x, y)` (0 off the map)

    let unit = |handle: usize| sim_world.units().get_by_handle(handle as u64).expect("live editor unit");
    let class_fields = |handle: usize| {
        &sim_world
            .unit_classes()
            .by_handle(ee_sim::ids::UnitClassHandle::from_raw(handle))
            .expect("live editor class")
            .fields
    };
    let class_at = |idx: usize| uc_at_in(sim_world, idx);
    let u_class = |u: usize, sim_world: &ee_sim::World| unit_class_in(u, sim_world);
    let u_player = |u: usize, sim_world: &mut ee_sim::World| unit_player_in(u, sim_world);
    let u_complex = |u: usize, sim_world: &ee_sim::World| complex_of_in(u, sim_world);

    Some(match op {
        SEW_CLIFFS => {
            crate::gamecpp::map_more::update_cliffs(owner?, map(), [l(0), l(1), l(2), l(3)], sim_world);
            0
        }
        PAINT_TERRAIN => {
            crate::gamecpp::map_more::paint(owner?, map(), [l(0), l(1)], l(2), sim_world);
            0
        }
        EE_SCREENS_SEAX_MINIMAP_REFRESH => {
            crate::gamecpp::minimap::ee_gamecpp_minimap_refresh(sim_world);
            0
        }
        EE_SCREENS_SEAX_MINIMAP_SET_MAP => {
            crate::gamecpp::minimap::ee_gamecpp_minimap_set_map(map(), sim_world);
            0
        }
        EE_SCREENS_SEAX_MINIMAP_REDRAW_ALL => {
            crate::gamecpp::minimap::ee_gamecpp_minimap_redraw_all(sim_world);
            0
        }
        EE_SCREENS_SEAX_MINIMAP_REDRAW => {
            crate::gamecpp::minimap::ee_gamecpp_minimap_redraw(sim_world);
            0
        }
        ROTATE => {
            a::rotate_selection(
                &mut crate::editor::editor_actions_ffi::Selection(owner.expect("editor rotation requires a world")),
                f[0],
                sim_world,
            );
            0
        }
        PLAYER_COUNT => crate::gamecpp::records::world_rts(&sim_world.shared).mNumPlayers as i32 as isize,
        LOCAL_PLAYER => crate::gamecpp::player_id(current_player_in(&sim_world.shared), sim_world) as i32 as isize,
        SEP_PITCHES => class_fields(class_at(i(0) as usize)).mPitchesWithTerrain as isize,
        HAS_COMPLEX => unit(p).unit.mComplexUnit.is_some() as isize,
        TURNS => (class_fields(u_class(p, sim_world)).mAngularAcceleration > 0.0) as isize,
        SEU_PATH_POINT | EE_SCREENS_SEAX_UNIT_PATH_POINT => {
            (class_fields(u_class(p, sim_world)).mUnitType == PATH_POINT) as isize
        }
        EE_SCREENS_SEAX_UNIT_RESOURCE => (class_fields(u_class(p, sim_world)).mCategory == CATEGORY_RESOURCE) as isize,
        OFF_MAP => (unit(p).rts.mTileX == -10000 && unit(p).rts.mTileY == -10000) as isize,
        ON_TILE | EE_SCREENS_SEAX_UNIT_ON_TILE => unit(p).rts.mTileNode.is_some() as isize,
        SEU_PLAYER | EE_SCREENS_SEAX_UNIT_PLAYER => u_player(p, sim_world) as isize,
        EE_SCREENS_SEAX_COMPLEX_PLAYER_IS => (u_player(p, sim_world) == q) as isize,
        CARGO_COUNT => unit(p).complex.mCargo.len() as u32 as isize,
        CARGO => unit_handle_opt_in(unit(p).complex.mCargo[q as u32 as usize], sim_world) as isize,
        KILL_CARGO => {
            ee_sim::units::cu_cargo::kill_cargo(
                &mut ee_sim::units::cu_body::game::Game::for_owner(owner?),
                p as u64,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_UNIT_KILL | EE_SCREENS_SEAX_COMPLEX_KILL => {
            ee_sim::units::unit_calls::game::kill_for(owner?, p as u64, false, false, false, sim_world);
            0
        }
        EE_SCREENS_SEAX_UNIT_PLAYER_KILL => {
            ee_sim::units::player_units::kill_unit(owner?, u_player(p, sim_world) as u64, p as u64, false, sim_world);
            0
        }
        EE_SCREENS_SEAX_PLAYER_KILL_COMPLEX => {
            ee_sim::units::player_units::kill_unit(owner?, p as u64, q as u64, false, sim_world);
            0
        }
        EE_SCREENS_SEAX_PLANT_CAN_PLACE => ee_sim::units::uu_ffi::can_build_at(
            owner?,
            player_at(&sim_world.shared, 0) as u64,
            i(0),
            [i(1), i(2)],
            false,
            sim_world,
        ) as isize,
        EE_SCREENS_SEAX_PLANT_CREATE => {
            let player = crate::gamecpp::player_id(player_at(&sim_world.shared, 0), sim_world);
            let class = class_at(i(0) as usize) as u64;
            ee_sim::units::uck_dispatch::game::create_unit(
                owner?,
                ee_sim::ids::UnitClassHandle::from_u64(class),
                0,
                [l(1), l(2)],
                player as i32,
                false,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_PAUSE_POST => {
            crate::gamecpp::gfx_resume_pause(false);
            0
        }
        EE_SCREENS_SEAX_PLAYER => player_at(&sim_world.shared, i(0) as usize) as isize,
        EE_SCREENS_SEAX_PLAYER_HUMAN => {
            (({
                let w = &*sim_world;
                ee_sim::units::player_kind::kind_of(w, p as u64)
            }) == ee_sim::units::player_kind::EeUnitsPlayerKindTag::Human) as isize
        }
        EE_SCREENS_SEAX_UNIT_LOAD_MEDIA => {
            let complex = unit(p).rts.mObjectKind.mValue == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let foundation = complex && unit(p).complex.mIsFoundation;
            ee_sim::units::unit_calls::game::load_media(owner?, p as u64, foundation, sim_world);
            0
        }
        EE_SCREENS_SEAX_CLASS => class_at(i(0) as usize) as isize,
        EE_SCREENS_SEAX_CLASS_FLIES => {
            ee_sim::units::cls_dispatch::class_flies_over(ee_sim::ids::UnitClassHandle::from_raw(p), sim_world) as isize
        }
        EE_SCREENS_SEAX_CLASS_CRUISE => {
            f[0] = class_fields(p).mCruiseAltitude;
            0
        }
        EE_SCREENS_SEAX_UNIT_TRANSPORTS => (class_fields(u_class(p, sim_world)).mTransportCapacity > 0) as isize,
        EE_SCREENS_SEAX_COMPLEX_ROOM_FOR => (unit(p).complex.mCargoRoom >= class_fields(q).mWeight) as isize,
        EE_SCREENS_SEAX_CLASS_CAN_ENTER => {
            let other = try_with_unit_class_in(q, |class| class.fields, sim_world);
            let Some(other) = other else {
                return Some(0);
            };
            let check = |class: &ee_sim::world::UnitClass| {
                (ee_sim::units::cls_answers::ee_units_cls_can_enter(&class.fields, &other) != 0) as isize
            };
            try_with_class_in(sim_world, p, check).unwrap_or(0)
        }
        EE_SCREENS_SEAX_CREATE_AT_WORLD => {
            let mat = crate::gamecpp::records::world_rts(&sim_world.shared).mTransformation.m;
            ee_sim::units::uck_dispatch::game::create_unit_at(
                owner?,
                ee_sim::ids::UnitClassHandle::from_raw(p),
                0,
                Some(mat),
                i(0) as i64,
                0,
                sim_world,
            ) as isize
        }
        EE_SCREENS_SEAX_UNIT_CLOAKABLE | EE_SCREENS_SEAX_UNIT_CLOAKED => {
            let change = if op == EE_SCREENS_SEAX_UNIT_CLOAKED {
                sys::CloakChange::Cloaked(true)
            } else {
                sys::CloakChange::Cloakable(true)
            };
            ({
                let world = &mut *sim_world;
                change.apply_to_complex(world, p as u64)
            });
            0
        }
        EE_SCREENS_SEAX_UNIT_SET_BUILT => {
            ee_sim::units::cu_body::game::set_built(
                owner?,
                u_complex(p, sim_world) as u64,
                true,
                false,
                true,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_UNIT_SET_ANIMATION => {
            let animation = i(0) as i32 as i64;
            ee_sim::units::cu_body::set_animation(
                &mut ee_sim::units::cu_body::game::Game::for_owner(owner?),
                u_complex(p, sim_world) as u64,
                animation,
                -1,
                false,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_UNIT_POWERED => {
            (unit(p).unit.mStats.and_then(|h| sim_world.upgrade(h.raw() as u64)).is_some_and(|u| u.fields.mPower > 0))
                as isize
        }
        EE_SCREENS_SEAX_COMPLEX_LOAD_UNIT | EE_SCREENS_SEAX_COMPLEX_LOAD_COMPLEX => {
            ee_sim::units::cu_cargo::load_cargo(
                &mut ee_sim::units::cu_body::game::Game::for_owner(owner?),
                p as u64,
                u_complex(q, sim_world) as u64,
                false,
                false,
                sim_world,
            );
            0
        }
        EE_SCREENS_SEAX_UNIT_CLASS | EE_SCREENS_SEAX_COMPLEX_CLASS => u_class(p, sim_world) as isize,
        EE_SCREENS_SEAX_LEVEL_GROUND | SEP_LEVEL => {
            let site = if op == SEP_LEVEL {
                if owner.is_none() {
                    return Some(0);
                }
                sys::LevelSite::Preview { id: i(0) as u32, tile: [i(1) as u64, i(2) as u64] }
            } else {
                sys::LevelSite::Placed(p as u64)
            };
            let mesh = map() as u64;
            ({
                let w = &mut *sim_world;
                site.level(w, mesh, &mut f[0])
            });
            0
        }
        // the terrain mesh's statements (GETerrainMesh's inline members over its Rust object)
        POINT | EE_SCREENS_SEAX_MESH_VALID_POINT => {
            crate::gamecpp::map::terrain_in(sim_world).is_valid_point(u(0), u(1)) as isize
        }
        TILE => crate::gamecpp::map::terrain_in(sim_world).is_valid_tile(u(0), u(1)) as isize,
        GET_Z | EE_SCREENS_SEAX_MESH_Z => {
            f[0] = crate::gamecpp::map::terrain_in(sim_world).z(u(0), u(1));
            0
        }
        SET_Z => {
            crate::gamecpp::map::terrain_mut_in(sim_world).set_z(u(0), u(1), f[0]);
            0
        }
        NORMAL => {
            crate::gamecpp::map::terrain_mut_in(sim_world).compute_vertex_normal(u(0), u(1));
            0
        }
        SHORELINES => {
            crate::gamecpp::map::terrain_mut_in(sim_world).compute_shorelines(u(0), u(1));
            0
        }
        WATER_COLOR => {
            crate::gamecpp::map::terrain_mut_in(sim_world).set_water_color_set(u(0), u(1));
            0
        }
        EE_SCREENS_SEAX_MESH_SET_WATER => {
            crate::gamecpp::map::terrain_mut_in(sim_world).set_is_water(u(0), u(1), i(2) != 0);
            0
        }
        // the map's tiles and their unit lists
        EE_SCREENS_SEAX_TILE_HEIGHT => {
            let Some(z) = sim_world
                .map_by_handle(crate::gamecpp::map::map_in(sim_world) as u64)
                .and_then(|map| map.tile(i(0).into(), i(1).into()))
                .map(|tile| tile.height())
            else {
                return Some(0);
            };
            f[0] = z;
            1
        }
        EE_SCREENS_SEAX_TILE_SET_HEIGHT => {
            if let Some(tile) = sim_world
                .map_by_handle_mut(crate::gamecpp::map::map_in(sim_world) as u64)
                .and_then(|map| map.tile_mut(i(0).into(), i(1).into()))
            {
                tile.set_height(f[0]);
            }
            0
        }
        SEP_TERRAIN_PITCH => {
            f[0] = ee_sim::terrain::ground::editor_pitch(owner?, t.expect("terrain pitch transformation"), sim_world);
            0
        }
        // `gWorld.GetUnit(id)`, `gWorld.GetPlayer(p)->GetUnit(id)`
        SEU_UNIT | EE_SCREENS_SEAX_UNIT_BY_ID => {
            let id = if op == SEU_UNIT { q as u32 } else { i(0) as u32 };
            crate::rts::world::unit(&crate::gamecpp::records::world_rts(&sim_world.shared), id, sim_world) as isize
        }
        SEU_PLAYER_UNIT => {
            let world = &*sim_world;
            let player = crate::gamecpp::records::player_at(&sim_world.shared, p as i32 as u32 as usize);
            ee_sim::units::player_units::player_unit_in(world, player as u64, q as u32)
                .map_or(0, |record| record.as_handle() as isize)
        }
        // `gWorld.mMap->PrepareSave()`
        PREPARE_SAVE => {
            crate::gamecpp::map::prepare_save(owner?, sim_world);
            0
        }
        DEFAULT_TERRAIN => crate::gamecpp::db_media::default_terrain() as isize,
        EE_SCREENS_SEAX_FOLLOW_529066 => {
            sim_world.shared.camera.set_scene_current(false);
            0
        }
        EE_SCREENS_SEAX_FOLLOW_529068 => {
            sim_world.shared.camera.set_lists_current(false);
            0
        }
        // `SetResourceAmount(0)` (it writes only a changed value: the same)
        EE_SCREENS_SEAX_UNIT_EMPTY => {
            crate::gamecpp::records::with_unit_mut_in(p, |u| u.unit.mResourceAmount = 0, sim_world);
            0
        }
        EE_SCREENS_SEAX_CLASS_SMALL => (class_fields(p).mTileSize <= 1 && !land(p, sim_world)) as isize,
        EE_SCREENS_SEAX_CLASS_LAND_BUILDING => land(p, sim_world) as isize,
        EE_SCREENS_SEAX_UNIT_BUILT_LAND_BUILDING => {
            (land(u_class(p, sim_world), sim_world) && unit(u_complex(p, sim_world)).complex.mIsBuilt) as isize
        }
        EE_SCREENS_SEAX_COMPLEX_ATC_AIRPORT => {
            let class = u_class(p, sim_world);
            (land(class, sim_world) && class_fields(class).mAirTrafficType != 0) as isize
        }
        EE_SCREENS_SEAX_CREATE_AT => {
            let mat = t.map(|transform| transform.m);
            ee_sim::units::uck_dispatch::game::create_unit_at(
                owner?,
                ee_sim::ids::UnitClassHandle::from_raw(p),
                0,
                mat,
                i(0) as i64,
                0,
                sim_world,
            ) as isize
        }
        EE_SCREENS_SEAX_PLAYERS_CLEAR => {
            SEAX_RMAP.lock().unwrap().0.clear();
            0
        }
        EE_SCREENS_SEAX_PLAYERS_PUSH => {
            SEAX_RMAP.lock().unwrap().0.push(player_at(&sim_world.shared, i(0) as usize));
            0
        }
        EE_SCREENS_SEAX_POINT_ZERO => {
            SEAX_RMAP.lock().unwrap().1 = [0.0; 3];
            0
        }
        EE_SCREENS_SEAX_RANDOM_MAP => {
            let players = SEAX_RMAP.lock().unwrap().0.clone();
            let (seed, catalog) = {
                let interface = crate::gamecpp::records::user_interface();
                (interface.seed(), interface.generators.clone())
            };
            let mut point = SEAX_RMAP.lock().unwrap().1;
            crate::gamecpp::rmap_host::create_random_map(
                owner.expect("creating editor random map"),
                i(2),
                &players,
                i(0) as u32,
                catalog.script_at(i(1) as u32),
                (seed, map()),
                &mut point,
                sim_world,
            );
            SEAX_RMAP.lock().unwrap().1 = point;
            0
        }
        EE_SCREENS_SEAX_POINT_X => {
            f[0] = SEAX_RMAP.lock().unwrap().1[0];
            0
        }
        EE_SCREENS_SEAX_POINT_Y => {
            f[0] = SEAX_RMAP.lock().unwrap().1[1];
            0
        }
        EE_SCREENS_SEAX_POINT_Z => {
            f[0] = SEAX_RMAP.lock().unwrap().1[2];
            0
        }
        SEW_CAM => {
            sys::ee_screenscpp_camera_set_location(f[0], f[1], f[2], true, true, sim_world, owner?);
            0
        }
        EE_SCREENS_SEAX_SLEEP => {
            ee_base::plat_core::time::sleep(1);
            0
        }
        EE_SCREENS_SEAX_GRAPHICS_RELEASE_SCENE => {
            // The editor has already paused drawing. Finish the pair in this
            // edit so that a following UI pause never waits on a scene command
            // queued behind the UI thread's own world writer.
            crate::gamecpp::render_object::release_scene(owner?, sim_world);
            0
        }
        EE_SCREENS_SEAX_GRAPHICS_INITIALISE_SCENE => {
            let camera = sim_world.shared.camera.clone();
            crate::gamecpp::render_object::initialise_scene(owner?, &camera);
            0
        }
        EE_SCREENS_SEAX_GRAPHICS_RESUME => {
            let _ = crate::rts::graphics::request_pause(false);
            0
        }
        EE_SCREENS_SEAX_SEP_UNIT | EE_SCREENS_SEAX_SEP_COMPLEX => owner.map_or(0, |_owner| {
            let w = &*sim_world;
            ee_sim::units::ffi::UnitLookup::Live.resolve_in(w, i(0) as u32)
        }) as isize,
        EE_SCREENS_SEAX_FACING_QUARTER => {
            let r = &unit(p).rts;
            ({
                let w = &*sim_world;
                sys::facing_quarter_in(w, r.mTileX as i32, r.mTileY as i32)
            }) as isize
        }
        EE_SCREENS_SEAX_EVENT_POST => {
            if let Some(event) = crate::ui_runtime::game_event::EventKey::from_raw(p) {
                crate::ui_runtime::ui_objects::ui_post_event(event);
            }
            0
        }
        EE_SCREENS_SEAX_MAP_VERIFY => {
            if p == 0 {
                ee_base::error::verify("EESEARust.cpp", 249, "static_cast<EEMap*>(p)");
            }
            0
        }
        _ => return crate::editor::editor_seax_more::more(op, p, q, integers, sim_world),
    })
}
