//! `EEUnitClass`'s kind dispatchers that were a switch of calls (the units' lane, round 9; were
//! EEUnitClassKinds.cpp): `AddToRegion`, `AddToTile`, `BadlyHurt`, `CallParatroopPlane`, `CargoAdded`,
//! `CargoRemoved`, `CargoUnloaded`, `CheckGroundImpact`, `CheckWaterImpact`, `CreateUnit`, `CreateUnitAt`,
//! `FliesOver`, `GateReplaced`, `GetSoundParameters`, `GetUnloadFailedTextID`, `GroundLocation`, `HasSunk`,
//! `IsLandBuilding`, `IsPartLeftOut`, `IsPickable`, `IsSelectable`, `LaunchProjectile`, `LoadMedia`,
//! `LocationToTile`, `RemoveFromRegion`, `RemoveFromTile`, `SimpleUnitCreated`, `UnitCreated`, `UnloadAt`,
//! `UnloadMedia`. The class's row of the dispatch table (cls_dispatch.rs, `EEClassBody`) chooses the body, as the
//! vtables did; a C++ body is one `EE_UNITS_UCK_D_*` case of `ee_units_uck_host`, a Rust one (the footprints, the
//! base tile, unit creation and sounds, the priests' media and creation) is called here.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::cls_dispatch::*;
use crate::units::uc_body::UcHost;
use crate::units::uc_create::S;
use crate::units::uc_rest::{self, SoundOuts};
use crate::units::uck_kinds::EE_UNITS_UCK_BODY;

// ---- the statements (3500..3599)
/// `class->TorpedoCheckGroundImpact(unit)`
pub const EE_UNITS_UCK_D_TORPEDO_GROUND_IMPACT: i32 = 3509;
/// `class->MissileCheckGroundImpact(unit)`
pub const EE_UNITS_UCK_D_MISSILE_GROUND_IMPACT: i32 = 3510;
/// `class->ProjectileCheckGroundImpact(unit)`
pub const EE_UNITS_UCK_D_PROJECTILE_GROUND_IMPACT: i32 = 3511;
/// `class->MissileCheckWaterImpact(unit)`
pub const EE_UNITS_UCK_D_MISSILE_WATER_IMPACT: i32 = 3512;
/// `class->ProjectileCheckWaterImpact(unit)`
pub const EE_UNITS_UCK_D_PROJECTILE_WATER_IMPACT: i32 = 3513;
/// `class->MiningBuildingCreateUnit(b's x, b's y, c >> 1, c & 1, creator a)` (the next four likewise)
pub const EE_UNITS_UCK_D_MINING_CREATE_UNIT: i32 = 3514;
pub const EE_UNITS_UCK_D_NAVAL_CITIZEN_CREATE_UNIT: i32 = 3515;
pub const EE_UNITS_UCK_D_SPACE_BUILDING_CREATE_UNIT: i32 = 3516;
pub const EE_UNITS_UCK_D_BUILDING_CREATE_UNIT: i32 = 3517;
pub const EE_UNITS_UCK_D_SUBMERGED_CREATE_UNIT: i32 = 3518;
pub const EE_UNITS_UCK_D_BASE_CREATE_UNIT: i32 = 3519;
/// `class->MiningBuildingCreateUnitAt(the transformation at b, c >> 1, c & 1, creator a)` (the next five likewise)
pub const EE_UNITS_UCK_D_MINING_CREATE_UNIT_AT: i32 = 3520;
pub const EE_UNITS_UCK_D_NAVAL_PRIEST_CREATE_UNIT_AT: i32 = 3521;
pub const EE_UNITS_UCK_D_SPACE_BUILDING_CREATE_UNIT_AT: i32 = 3522;
pub const EE_UNITS_UCK_D_BUILDING_CREATE_UNIT_AT: i32 = 3523;
pub const EE_UNITS_UCK_D_SUBMERGED_CREATE_UNIT_AT: i32 = 3524;
pub const EE_UNITS_UCK_D_BASE_CREATE_UNIT_AT: i32 = 3525;
/// `class->AirGetSoundParameters(unit a, sound b, the three borrowed outputs)`
pub const EE_UNITS_UCK_D_AIR_SOUND: i32 = 3528;
/// `class->BuildingGroundLocation(f[0..3])`
pub const EE_UNITS_UCK_D_BUILDING_GROUND_LOCATION: i32 = 3530;
/// `class->SubmergedNavalGroundLocation(f[0..3])`
pub const EE_UNITS_UCK_D_SUBMERGED_GROUND_LOCATION: i32 = 3531;
/// `class->BombLaunchProjectile(unit, the point at a)` (the next two likewise)
pub const EE_UNITS_UCK_D_BOMB_LAUNCH: i32 = 3537;
pub const EE_UNITS_UCK_D_MISSILE_LAUNCH: i32 = 3538;
pub const EE_UNITS_UCK_D_PROJECTILE_LAUNCH: i32 = 3539;
/// `class->NavalCitizenLocationToTile(the point at a, the long at b, the long at c)` (the next three likewise)
pub const EE_UNITS_UCK_D_NAVAL_CITIZEN_TO_TILE: i32 = 3540;
pub const EE_UNITS_UCK_D_SPACE_BUILDING_TO_TILE: i32 = 3541;
pub const EE_UNITS_UCK_D_AMBIENT_TO_TILE: i32 = 3542;
pub const EE_UNITS_UCK_D_SUBMERGED_TO_TILE: i32 = 3543;
const UNIT_TYPE_AMB_CATTAILS_1: i64 = 0x234;
fn body<H: UcHost + ?Sized>(s: &mut S<'_, H>, row: usize) -> i64 {
    s.b(EE_UNITS_UCK_BODY, row as i64)
}

#[derive(Debug, PartialEq, Eq)]
enum TilePlacement {
    Footprint,
    OwnTile,
    Ambient,
    Resource,
    Submerged,
    Base,
}
fn tile_placement(kinds: u64, add: bool) -> TilePlacement {
    use crate::units::kinds::*;
    if kinds & (EE_CLASS_KIND_FORTRESS | EE_CLASS_KIND_BUILDING) != 0 {
        TilePlacement::Footprint
    } else if kinds
        & (EE_CLASS_KIND_HELICOPTER_PRIEST
            | EE_CLASS_KIND_HELICOPTER_TRANSPORT
            | EE_CLASS_KIND_NAVAL_TRANSPORT
            | EE_CLASS_KIND_SPACE_TRANSPORT
            | EE_CLASS_KIND_HELICOPTER
            | EE_CLASS_KIND_LANDABLE
            | EE_CLASS_KIND_NAVAL
            | EE_CLASS_KIND_SPACESHIP)
        != 0
    {
        TilePlacement::OwnTile
    } else if kinds & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        if add {
            TilePlacement::Submerged
        } else {
            TilePlacement::OwnTile
        }
    } else if add && kinds & EE_CLASS_KIND_RESOURCE != 0 {
        TilePlacement::Resource
    } else if kinds & (EE_CLASS_KIND_AMBIENT | EE_CLASS_KIND_RESOURCE) != 0 {
        TilePlacement::Ambient
    } else {
        TilePlacement::Base
    }
}

fn priest_media(kinds: u64) -> bool {
    use crate::units::kinds::*;
    kinds & (EE_CLASS_KIND_BUILDING_PRIEST | EE_CLASS_KIND_BASIC_PRIEST) != 0
}

/// Class-specific initialization after allocation. Specialized transport and
/// building kinds must take precedence over their shared base classes.
#[derive(Debug, PartialEq, Eq)]
enum Initializer {
    Base,
    AirAnimal,
    Fortress,
    Gate,
    Helicopter,
    HelicopterTransport,
    SpaceBuilding,
    SpaceTransport,
    Building,
    Land,
    Landable,
    Missile,
    Naval,
    Projectile,
    Transport,
}
fn initializer(kinds: u64) -> Initializer {
    use crate::units::kinds::*;
    if kinds & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        Initializer::AirAnimal
    } else if kinds & EE_CLASS_KIND_FORTRESS != 0 {
        Initializer::Fortress
    } else if kinds & EE_CLASS_KIND_GATE != 0 {
        Initializer::Gate
    } else if kinds & (EE_CLASS_KIND_HELICOPTER_PRIEST | EE_CLASS_KIND_HELICOPTER | EE_CLASS_KIND_SPACESHIP) != 0 {
        Initializer::Helicopter
    } else if kinds & EE_CLASS_KIND_HELICOPTER_TRANSPORT != 0 {
        Initializer::HelicopterTransport
    } else if kinds & (EE_CLASS_KIND_NAVAL_BUILDING | EE_CLASS_KIND_SPACE_BUILDING) != 0 {
        Initializer::SpaceBuilding
    } else if kinds & EE_CLASS_KIND_SPACE_TRANSPORT != 0 {
        Initializer::SpaceTransport
    } else if kinds & EE_CLASS_KIND_BUILDING != 0 {
        Initializer::Building
    } else if kinds & EE_CLASS_KIND_LAND != 0 {
        Initializer::Land
    } else if kinds & EE_CLASS_KIND_LANDABLE != 0 {
        Initializer::Landable
    } else if kinds & EE_CLASS_KIND_MISSILE != 0 {
        Initializer::Missile
    } else if kinds & EE_CLASS_KIND_NAVAL != 0 {
        Initializer::Naval
    } else if kinds & EE_CLASS_KIND_PROJECTILE != 0 {
        Initializer::Projectile
    } else if kinds & EE_CLASS_KIND_TRANSPORT != 0 {
        Initializer::Transport
    } else {
        Initializer::Base
    }
}

/// The dispatcher `row` (`EE_UNITS_BODY_*`) of `class` on `unit`: `a` its object, `b` and `c` its values, `f` its
/// point; the answer (a bool, a unit, a text id), or 0.
///
/// # Safety
/// Dispatches virtual class body `row` (`EE_UNITS_BODY_*`) of `class` on `unit` over `h`.
#[allow(clippy::too_many_arguments)]
pub fn dispatch<H: UcHost + ?Sized>(
    h: &mut H,
    row: usize,
    class: u64,
    unit: u64,
    a: u64,
    b: i64,
    c: i64,
    f: Option<&mut [f32; 3]>,
) -> i64 {
    let mut s = S { h: &mut *h, class, unit };
    let chosen = body(&mut s, row);
    match row {
        EE_UNITS_BODY_CHECK_GROUND_IMPACT => {
            return match chosen {
                1 => s.s(EE_UNITS_UCK_D_TORPEDO_GROUND_IMPACT),
                2 => s.s(EE_UNITS_UCK_D_MISSILE_GROUND_IMPACT),
                3 => s.s(EE_UNITS_UCK_D_PROJECTILE_GROUND_IMPACT),
                _ => 0,
            }
        }
        EE_UNITS_BODY_CHECK_WATER_IMPACT => {
            return match chosen {
                2 => s.s(EE_UNITS_UCK_D_MISSILE_WATER_IMPACT),
                3 => s.s(EE_UNITS_UCK_D_PROJECTILE_WATER_IMPACT),
                _ => 0,
            }
        }
        EE_UNITS_BODY_CREATE_UNIT => {
            let op = match chosen {
                1 => EE_UNITS_UCK_D_MINING_CREATE_UNIT,
                2 => EE_UNITS_UCK_D_NAVAL_CITIZEN_CREATE_UNIT,
                3 => EE_UNITS_UCK_D_SPACE_BUILDING_CREATE_UNIT,
                4 => EE_UNITS_UCK_D_BUILDING_CREATE_UNIT,
                5 => EE_UNITS_UCK_D_SUBMERGED_CREATE_UNIT,
                _ => EE_UNITS_UCK_D_BASE_CREATE_UNIT,
            };
            return s.abc(op, a, b, c);
        }
        EE_UNITS_BODY_CREATE_UNIT_AT => {
            let op = match chosen {
                1 => EE_UNITS_UCK_D_MINING_CREATE_UNIT_AT,
                2 => EE_UNITS_UCK_D_NAVAL_PRIEST_CREATE_UNIT_AT,
                3 => EE_UNITS_UCK_D_SPACE_BUILDING_CREATE_UNIT_AT,
                4 => EE_UNITS_UCK_D_BUILDING_CREATE_UNIT_AT,
                5 => EE_UNITS_UCK_D_SUBMERGED_CREATE_UNIT_AT,
                _ => EE_UNITS_UCK_D_BASE_CREATE_UNIT_AT,
            };
            return s.abc(op, a, b, c);
        }
        EE_UNITS_BODY_GROUND_LOCATION => {
            let Some(p) = f else { return 0 };
            match chosen {
                1 => p[2] = 0.0,
                2 => {
                    if p[2] < 0.0 {
                        p[2] = 0.0;
                    }
                }
                3 => p[2] = s.h.class_profile(s.class).cruise,
                4 => {
                    if s.h.class_profile(s.class).unit_type == UNIT_TYPE_AMB_CATTAILS_1 {
                        p[2] = 0.0;
                    }
                }
                5 => {
                    s.point(EE_UNITS_UCK_D_BUILDING_GROUND_LOCATION, 0, 0, 0, p);
                }
                6 => {
                    s.point(EE_UNITS_UCK_D_SUBMERGED_GROUND_LOCATION, 0, 0, 0, p);
                }
                _ => {}
            }
        }
        EE_UNITS_BODY_LAUNCH_PROJECTILE => {
            return match chosen {
                1 => s.a(EE_UNITS_UCK_D_BOMB_LAUNCH, a),
                2 => s.a(EE_UNITS_UCK_D_MISSILE_LAUNCH, a),
                3 => match f {
                    Some(pt) => s.point(EE_UNITS_UCK_D_PROJECTILE_LAUNCH, 1, 0, 0, pt),
                    None => s.a(EE_UNITS_UCK_D_PROJECTILE_LAUNCH, 0),
                },
                _ => 0,
            }
        }
        EE_UNITS_BODY_LOCATION_TO_TILE => {
            let op = match chosen {
                1 => EE_UNITS_UCK_D_NAVAL_CITIZEN_TO_TILE,
                2 => EE_UNITS_UCK_D_SPACE_BUILDING_TO_TILE,
                3 => EE_UNITS_UCK_D_AMBIENT_TO_TILE,
                4 => EE_UNITS_UCK_D_SUBMERGED_TO_TILE,
                _ => return 0,
            };
            s.abc(op, a, b, c);
        }
        _ => {}
    }
    0
}

/// `GetSoundParameters(unit, sound, outs)`: the class's body (the air animal's and the landable's are the C++
/// `AirGetSoundParameters`; the priests' and the spaceships' and the base body are uc_rest.rs's).
///
pub fn sound<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64, sound: u64, outs: &mut SoundOuts<'_>) {
    let chosen = body(&mut S { h: &mut *h, class, unit: 0 }, EE_UNITS_BODY_GET_SOUND_PARAMETERS);
    match chosen {
        1 | 6 => {
            h.uc_typed(crate::units::uc_body::UcTypedOp::AirSound {
                class,
                unit,
                sound,
                volume: outs.volume,
                pan: outs.pan,
                pitch: outs.pitch,
            });
        }
        2 => uc_rest::helicopter_priest_sound(h, class, unit, sound, outs),
        3 | 5 => uc_rest::moving_sound(h, class, unit, sound, outs),
        4 => uc_rest::land_priest_sound(h, class, unit, sound, outs),
        _ => uc_rest::base_sound(h, class, unit, sound, outs),
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use std::os::raw::c_void;

    /// The kinds' host (`ee_units_uck_host`, through uck_kinds.rs's; the class host's statements pass through it)
    #[derive(Default)]
    struct GameD(crate::units::uck_kinds::GameK);

    impl UcHost for GameD {
        #[allow(clippy::too_many_arguments)]
        fn uc(&mut self, op: i32, class: u64, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64 {
            self.0.uc(op, class, unit, a, b, c, f)
        }
        fn uc_typed(&mut self, op: crate::units::uc_body::UcTypedOp<'_>) -> i64 {
            crate::units::uc_scratch_view::run_typed(&mut self.0.scratch, op)
        }
    }

    /// Looks up `EE_UNIT_CLASS_BODIES[row][class->mCategory]`, or `0` when absent / out of range.
    fn body_of(class: u64, row: usize) -> u8 {
        let Some(category) = crate::units::rec::with_class(class, |k| k.category()) else {
            return 0;
        };
        if category < 256 {
            crate::units::cls_dispatch::EE_UNIT_CLASS_BODIES[row][category as usize]
        } else {
            0
        }
    }

    fn kinds(class: u64) -> u64 {
        crate::units::rec::with_class(class, |c| crate::units::kinds::class_kinds_of(c.category() as u32)).unwrap_or(0)
    }

    pub(crate) fn tile_membership(class: u64, unit: u64, add: bool) {
        use crate::units::{uc_body::game::Game, ucg_ground, ucg_sea, ucx_transports, uu_ffi};
        match tile_placement(kinds(class), add) {
            TilePlacement::Footprint => uu_ffi::ee_units_uu_footprint(if add { 0 } else { 1 }, unit),
            TilePlacement::OwnTile => ucx_transports::space_tile(&mut Game::default(), class, unit, add),
            TilePlacement::Ambient => ucg_ground::ambient_tiles(&mut Game::default(), class, unit, add),
            TilePlacement::Resource => ucg_ground::resource_add(&mut Game::default(), class, unit),
            TilePlacement::Submerged => ucg_sea::submerged_add_to_tile(&mut Game::default(), class, unit),
            TilePlacement::Base => uc_rest::base_tile(&mut GameD::default(), class, unit, add),
        }
    }
    pub(crate) fn region_membership(class: u64, unit: u64, add: bool) {
        use crate::units::kinds::*;
        let kinds = kinds(class);
        if kinds & (EE_CLASS_KIND_FORTRESS | EE_CLASS_KIND_BUILDING) != 0 {
            crate::units::uu_ffi::ee_units_uu_footprint(if add { 2 } else { 3 }, unit);
        } else if kinds & (EE_CLASS_KIND_MISSILE | EE_CLASS_KIND_PROJECTILE) == 0 {
            crate::units::uc_anim::region(&mut crate::units::uc_body::game::Game::default(), class, unit, add);
        }
    }
    pub(crate) fn unload_at(class: u64, unit: u64, x: i64, y: i64) {
        use crate::units::{kinds::*, uc_body::game::Game, ucx_transports};
        let kinds = kinds(class);
        if kinds & EE_CLASS_KIND_FORTRESS != 0 {
            ucx_transports::fortress_unload_at(&mut Game::default(), class, unit, x, y);
        } else if kinds & EE_CLASS_KIND_TRANSPORT != 0 {
            ucx_transports::unload_at(&mut Game::default(), class, unit, x, y);
        }
    }
    pub(crate) fn class_media(class: u64, player: u64, load: bool) {
        crate::units::uc_media::base_media(class, player, load, priest_media(kinds(class)));
    }
    pub(crate) fn call_paratroop_plane(class: u64, unit: u64) {
        use crate::units::{ucg_ground, unit_queries::UnitQueries};
        if kinds(class) & crate::units::kinds::EE_CLASS_KIND_LAND == 0 {
            return;
        }
        let Some(start) = (UnitQueries { unit, class }).inspect_link(|world, u| {
            let rts = &u?.rts;
            Some(ucg_ground::approach_tile([rts.mTileX, rts.mTileY], |i, j| {
                world.map().is_some_and(|m| m.tile(i64::from(i), i64::from(j)).is_some())
            }))
        }) else {
            return;
        };
        ucg_ground::call_paratroop_plane(&mut crate::units::uc_body::game::Game::default(), class, unit, start);
    }
    pub(crate) fn cargo_population(unit: u64, cargo: u64, add: bool) {
        use crate::units::{kinds::*, rec, unit_queries::UnitQueries};
        // Only fortress cargo leaves the player's population total while aboard.
        let Some((player, cost)) = (UnitQueries { unit, class: 0 }).inspect_link(|world, u| {
            let unit = u?;
            let category = world.class(unit.unit.mUnitClass?)?.fields.mCategory;
            if class_kinds_of(category) & EE_CLASS_KIND_FORTRESS == 0 {
                return None;
            }
            let carried = rec::unit_in(world, cargo)?;
            let cost = world.class(carried.unit.mUnitClass?)?.fields.mWeight;
            Some((rec::player_handle_in(world, unit.rts.mPlayer), cost))
        }) else {
            return;
        };
        rec::with_player_mut(player, |p| {
            if add {
                p.saved.mPopulationCount += cost;
            } else {
                p.saved.mPopulationCount -= cost;
            }
        });
    }

    pub(crate) fn part_left_out(class: u64, unit: u64) -> bool {
        if kinds(class) & crate::units::kinds::EE_CLASS_KIND_GATE == 0
            || crate::combat::cg_context::side_part(unit) == Some(true)
        {
            return false;
        }
        let first = crate::units::uc_rest::first_part(&mut crate::units::uc_body::game::Game::default(), unit);
        const ACTION_CLOSED: u32 = 15001;
        crate::units::unit_geom::with_unit(first, |u| u.command_type() != ACTION_CLOSED).unwrap_or(true)
    }

    pub(crate) fn has_sunk(class: u64, unit: u64) -> bool {
        use crate::units::kinds::{EE_CLASS_KIND_NAVAL_BUILDING, EE_CLASS_KIND_SPACE_BUILDING};
        let kinds = kinds(class);
        if kinds & EE_CLASS_KIND_NAVAL_BUILDING != 0 {
            crate::units::cls_host::has_sunk(unit)
        } else {
            kinds & EE_CLASS_KIND_SPACE_BUILDING != 0
        }
    }
    pub fn simple_unit_created(class: u64, unit: u64) {
        if kinds(class) & crate::units::kinds::EE_CLASS_KIND_RESOURCE != 0 {
            crate::units::ucg_ground::resource_created(&mut crate::units::uc_body::game::Game::default(), class, unit);
        } else if let Some(max) = crate::units::rec::with_unit_stats(unit, |stats| i64::from(stats.mMaxHitPoints)) {
            crate::units::eu_body::game::set_hit_points(unit, max);
        }
    }
    pub fn unit_created(class: u64, unit: u64) {
        use crate::units::{
            uc_body::game::Game, uc_create, uca_air, ucb_gate, ucb_gate::game::GameG, ucb_release, ucg_ground,
            ucs_shots, ucs_shots::game::GameS, ucx_transports,
        };
        match initializer(kinds(class)) {
            Initializer::AirAnimal => uca_air::air_animal_created(&mut Game::default(), class, unit),
            Initializer::Fortress => ucx_transports::fortress_created(&mut Game::default(), class, unit),
            Initializer::Gate => ucb_gate::gate_unit_created(&mut GameG, class, unit),
            Initializer::Helicopter => uc_rest::helicopter_priest_created(&mut GameD::default(), class, unit),
            Initializer::HelicopterTransport => ucx_transports::helicopter_created(&mut Game::default(), class, unit),
            Initializer::SpaceBuilding => ucb_gate::space_unit_created(&mut GameG, class, unit),
            Initializer::SpaceTransport => ucx_transports::space_created(&mut Game::default(), class, unit),
            Initializer::Building => ucb_release::unit_created(&mut Game::default(), class, unit),
            Initializer::Land => ucg_ground::land_created(&mut Game::default(), class, unit),
            Initializer::Landable => uca_air::landable_created(&mut Game::default(), class, unit),
            Initializer::Missile => ucs_shots::missile_created(&mut GameS::default(), class, unit),
            Initializer::Naval => ucg_ground::naval_created(&mut Game::default(), class, unit),
            Initializer::Projectile => ucs_shots::projectile_created(&mut GameS::default(), class, unit),
            Initializer::Transport => ucx_transports::transport_created(&mut Game::default(), class, unit),
            Initializer::Base => uc_create::base_unit_created(&mut GameD::default(), class, unit),
        }
    }

    /// Typed `CreateUnitAt` dispatch: passes `mat` by value instead of packing a raw matrix pointer into `b`.
    pub fn create_unit_at(class: u64, creator: u64, mat: Option<[[f32; 4]; 4]>, player: i64, found: i64) -> i64 {
        use crate::units::uc_body::game::Game;
        use crate::units::ucb_release;
        use crate::units::ucg_sea;
        use ee_base::math::types::GeTransformation;
        let m = mat.unwrap_or(GeTransformation::IDENTITY.m);
        match body_of(class, EE_UNITS_BODY_CREATE_UNIT_AT) {
            1 => ucb_release::mining_create_unit_at(&mut Game::default(), class, m, player, found != 0, creator) as i64,
            2 => ucg_sea::naval_priest_create_unit_at(&mut Game::default(), class, &m, player, found != 0, creator)
                as i64,
            3 => ucb_release::space_create_unit(
                &mut Game::default(),
                class,
                &mut GeTransformation { m },
                player,
                found != 0,
                creator,
            ) as i64,
            4 => ucb_release::create_unit_at(&mut Game::default(), class, m, player, found != 0, creator) as i64,
            5 => ucg_sea::submerged_create_unit_at(&mut Game::default(), class, &m, player, found != 0, creator) as i64,
            _ => crate::units::uc_create::base_create_unit_at(
                &mut crate::units::uc_body::game::Game::default(),
                class,
                mat.unwrap_or(ee_base::math::types::GeTransformation::IDENTITY.m),
                player,
                found & 1 != 0,
                creator,
            ) as i64,
        }
    }

    /// Typed `LocationToTile` dispatch: passes `point` by value and writes `(x, y)` through typed references.
    pub fn location_to_tile(class: u64, point: [f32; 3], x: &mut i32, y: &mut i32) {
        use crate::units::{uc_body::game::Game, ucg_sea};
        let out = ucg_sea::OutTile { x, y };
        let h = &mut Game::default();
        match body_of(class, EE_UNITS_BODY_LOCATION_TO_TILE) {
            1 => ucg_sea::location_to_tile_at(h, class, point, out, false),
            2 => ucg_sea::location_to_tile_at(h, class, point, out, true),
            3 => ucg_sea::ambient_location_to_tile(h, class, point, out),
            4 => ucg_sea::submerged_location_to_tile(h, class, point, out),
            _ => {}
        }
    }

    /// Safe handle-based entry point for [`dispatch`].
    pub fn call(row: usize, objs: [u64; 3], args: [i64; 2], f: Option<&mut [f32; 3]>) -> i64 {
        dispatch(&mut GameD::default(), row, objs[0], objs[1], objs[2], args[0], args[1], f)
    }

    /// Safe handle-based entry point for `GetSoundParameters`.
    pub(crate) fn sound_params(objs: [u64; 3], outs: &mut SoundOuts<'_>) {
        super::sound(&mut GameD::default(), objs[0], objs[1], objs[2], outs);
    }

    /// The kind dispatcher `row` (`EE_UNITS_BODY_*`) of `class` on `unit` (see [`dispatch`]).
    ///
    /// # Safety
    /// `class` is a live `EEUnitClass`, `unit` a live `EEComplexUnit` (or NULL), `a`, `b`, `c` the dispatcher's
    /// objects and values, `f` its point (or NULL), on the simulation thread.
    pub unsafe fn ee_units_uck_dispatch(
        row: usize,
        class: *mut c_void,
        unit: *mut c_void,
        a: u64,
        b: i64,
        c: i64,
        f: *mut f32,
    ) -> i64 {
        let f = if f.is_null() { None } else { Some(&mut *f.cast::<[f32; 3]>()) };
        dispatch(&mut GameD::default(), row, class as usize as u64, unit as usize as u64, a, b, c, f)
    }

    /// Safe internal dispatch for unit-class body `row`.
    pub(crate) fn run_dispatch(row: usize, objs: (u64, u64), args: (u64, i64, i64), f: Option<&mut [f32; 3]>) -> i64 {
        dispatch(&mut GameD::default(), row, objs.0, objs.1, args.0, args.1, args.2, f)
    }

    /// `GetSoundParameters(unit, sound, outs)` of `class`.
    pub fn ee_units_uck_sound(
        class: *mut c_void,
        unit: *mut c_void,
        sound: *mut c_void,
        volume: &mut f32,
        pan: &mut f32,
        pitch: &mut f32,
    ) {
        let mut outs = SoundOuts { volume, pan, pitch };
        super::sound(
            &mut GameD::default(),
            class as usize as u64,
            unit as usize as u64,
            sound as usize as u64,
            &mut outs,
        );
    }
}

#[cfg(test)]
#[path = "uck_dispatch_tests.rs"]
mod tests;
