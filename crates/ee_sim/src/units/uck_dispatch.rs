//! Unit-class behavior selected from the category's inherited kinds.

use crate::units::kinds::*;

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

pub(super) fn priest_media(kinds: u64) -> bool {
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

#[derive(Debug, PartialEq, Eq)]
enum Creation {
    Mining,
    Naval,
    Space,
    Building,
    Submerged,
    Base,
}

fn creation_for_class(class: &crate::world::UnitClass) -> (u64, Creation) {
    (class.as_handle(), creation(class_kinds_of(class.fields.mCategory)))
}

fn creation(k: u64) -> Creation {
    if k & EE_CLASS_KIND_MINING_BUILDING != 0 {
        Creation::Mining
    } else if k
        & (EE_CLASS_KIND_NAVAL_BUILDING
            | EE_CLASS_KIND_NAVAL_CITIZEN
            | EE_CLASS_KIND_NAVAL_PRIEST
            | EE_CLASS_KIND_NAVAL_TRANSPORT
            | EE_CLASS_KIND_NAVAL)
        != 0
    {
        Creation::Naval
    } else if k & EE_CLASS_KIND_SPACE_BUILDING != 0 {
        Creation::Space
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        Creation::Building
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        Creation::Submerged
    } else {
        Creation::Base
    }
}

pub(super) const SURFACE_SHIPS: u64 = EE_CLASS_KIND_NAVAL_CITIZEN | EE_CLASS_KIND_NAVAL_TRANSPORT | EE_CLASS_KIND_NAVAL;

/// Apply the ground rules to a resolved class. Both the renderer and simulation
/// provide a terrain sampler, used only for submerged objects.
pub fn project_ground(
    category: u32,
    unit_type: u32,
    cruise: f32,
    p: &mut [f32; 3],
    mesh_z: impl FnOnce(f32, f32) -> f32,
) {
    let k = class_kinds_of(category);
    if k & EE_CLASS_KIND_NAVAL_BUILDING != 0 {
        p[2] = 0.;
    } else if k & SURFACE_SHIPS != 0 {
        if p[2] < 0. {
            p[2] = 0.;
        }
    } else if k & EE_CLASS_KIND_SPACE_BUILDING != 0 {
        p[2] = cruise;
    } else if k & EE_CLASS_KIND_AMBIENT != 0 {
        if unit_type == 0x234 {
            p[2] = 0.;
        }
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        if matches!(unit_type, 0x24 | 0x41) {
            p[2] = 0.;
        } else {
            p[2] += 0.001;
        }
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        let z = mesh_z(p[0], p[1]);
        if z >= p[2] {
            p[2] = z;
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum SoundKind {
    Air,
    HelicopterPriest,
    Moving,
    LandPriest,
    Base,
}
fn sound_kind(k: u64) -> SoundKind {
    if k & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        SoundKind::Air
    } else if k & EE_CLASS_KIND_HELICOPTER_PRIEST != 0 {
        SoundKind::HelicopterPriest
    } else if k & (EE_CLASS_KIND_HELICOPTER_TRANSPORT | EE_CLASS_KIND_HELICOPTER | EE_CLASS_KIND_SPACESHIP) != 0 {
        SoundKind::Moving
    } else if k & EE_CLASS_KIND_LAND_PRIEST != 0 {
        SoundKind::LandPriest
    } else if k & EE_CLASS_KIND_SPACE_TRANSPORT != 0 {
        SoundKind::Moving
    } else if k & EE_CLASS_KIND_LANDABLE != 0 {
        SoundKind::Air
    } else {
        SoundKind::Base
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::uc_rest::{self, SoundOuts};
    use std::os::raw::c_void;

    pub(crate) fn kinds_in(owner: &dyn crate::world::game_hooks::GameWorld, class: u64) -> u64 {
        owner.inspect(|world| {
            crate::units::rec::ClassRef::Handle(class)
                .resolve(world)
                .map_or(0, |c| crate::units::kinds::class_kinds_of(c.fields.mCategory))
        })
    }
    pub(crate) fn kinds(class: u64) -> u64 {
        crate::units::rec::with_class(class, |c| crate::units::kinds::class_kinds_of(c.category() as u32)).unwrap_or(0)
    }

    pub(crate) fn tile_membership(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64, add: bool) {
        use crate::units::{uc_body::game::Game, ucg_ground, ucg_sea, ucx_transports, uu_ffi};
        let kinds = owner.inspect(|world| {
            crate::units::rec::ClassRef::Handle(class)
                .resolve(world)
                .map_or(0, |c| crate::units::kinds::class_kinds_of(c.fields.mCategory))
        });
        let h = &mut Game::for_owner(owner);
        match tile_placement(kinds, add) {
            TilePlacement::Footprint => uu_ffi::footprint_link_in(owner, unit, add),
            TilePlacement::OwnTile => ucx_transports::space_tile(h, class, unit, add),
            TilePlacement::Ambient => ucg_ground::ambient_tiles(h, class, unit, add),
            TilePlacement::Resource => ucg_ground::resource_add(h, class, unit),
            TilePlacement::Submerged => ucg_sea::submerged_add_to_tile(h, class, unit),
            TilePlacement::Base => uc_rest::base_tile(h, unit, add),
        }
    }
    pub(crate) fn region_membership(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64, add: bool) {
        use crate::units::kinds::*;
        let kinds = kinds_in(owner, class);
        if kinds & (EE_CLASS_KIND_FORTRESS | EE_CLASS_KIND_BUILDING) != 0 {
            crate::units::uu_ffi::building_region_in(owner, unit, add);
        } else if kinds & (EE_CLASS_KIND_MISSILE | EE_CLASS_KIND_PROJECTILE) == 0 {
            crate::units::uc_anim::region(&mut crate::units::uc_body::game::Game::for_owner(owner), class, unit, add);
        }
    }
    pub(crate) fn unload_at(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64, x: i64, y: i64) {
        use crate::units::{kinds::*, uc_body::game::Game, ucx_transports};
        let kinds = kinds_in(owner, class);
        if kinds & EE_CLASS_KIND_FORTRESS != 0 {
            ucx_transports::fortress_unload_at(&mut Game::for_owner(owner), class, unit, x, y);
        } else if kinds & EE_CLASS_KIND_TRANSPORT != 0 {
            ucx_transports::unload_at(&mut Game::for_owner(owner), class, unit, x, y);
        }
    }
    pub(crate) fn call_paratroop_plane(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
        use crate::units::{ucg_ground, unit_queries::UnitQueries};
        if kinds_in(owner, class) & crate::units::kinds::EE_CLASS_KIND_LAND == 0 {
            return;
        }
        let Some(start) = (UnitQueries { unit, class }).inspect_link_for(owner, |world, u| {
            let rts = &u?.rts;
            Some(ucg_ground::approach_tile([rts.mTileX, rts.mTileY], |i, j| {
                world.map().is_some_and(|m| m.tile(i64::from(i), i64::from(j)).is_some())
            }))
        }) else {
            return;
        };
        ucg_ground::call_paratroop_plane(&mut crate::units::uc_body::game::Game::for_owner(owner), class, unit, start);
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
        crate::units::player::with_player_mut(crate::units::player::PlayerLookup::SlotOf(player), |p| {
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

    pub(crate) fn has_sunk(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) -> bool {
        use crate::units::kinds::{EE_CLASS_KIND_NAVAL_BUILDING, EE_CLASS_KIND_SPACE_BUILDING};
        let kinds = kinds_in(owner, class);
        if kinds & EE_CLASS_KIND_NAVAL_BUILDING != 0 {
            crate::units::cls_host::has_sunk(owner, unit)
        } else {
            kinds & EE_CLASS_KIND_SPACE_BUILDING != 0
        }
    }
    pub(in crate::units) fn simple_unit_created<R: crate::units::eu_more::UnitRecords>(
        host: &mut crate::units::uc_body::game::ClassGame<R>,
        class: u64,
        unit: u64,
    ) {
        let (resource, maximum) = host.records.records(|world| {
            let target = (crate::units::unit_queries::UnitQueries { unit, class }).resolve(world);
            let resource = target.world.unit_classes().by_handle(class).is_some_and(|c| {
                crate::units::kinds::class_kinds_of(c.fields.mCategory) & crate::units::kinds::EE_CLASS_KIND_RESOURCE
                    != 0
            });
            (resource, target.stats().map(|stats| stats.mMaxHitPoints))
        });
        if resource {
            crate::units::ucg_ground::resource_created(&mut crate::units::uc_body::game::Game::default(), class, unit);
        } else if let Some(max) = maximum {
            crate::units::uc_body::UcHost::set_unit_hit_points(host, unit, max);
        }
    }
    pub(in crate::units) fn unit_created<R: crate::units::eu_more::UnitRecords>(
        host: &mut crate::units::uc_body::game::ClassGame<R>,
        class: u64,
        unit: u64,
    ) {
        use crate::units::{
            uc_body::game::Game, uc_create, uca_air, ucb_gate, ucb_gate::game::OwnedGate, ucb_release, ucg_ground,
            ucs_shots, ucx_transports,
        };
        let flags = host.records.records(|world| {
            world.unit_classes().by_handle(class).map_or(0, |c| crate::units::kinds::class_kinds_of(c.fields.mCategory))
        });
        match initializer(flags) {
            Initializer::AirAnimal => uca_air::air_animal_created(host, class, unit),
            Initializer::Fortress => ucx_transports::fortress_created(&mut Game::default(), class, unit),
            Initializer::Gate => ucb_gate::gate_unit_created(
                &mut OwnedGate(host.records.session_owner().expect("building placement requires a session")),
                class,
                unit,
            ),
            Initializer::Helicopter => uc_rest::helicopter_priest_created(host, class, unit),
            Initializer::HelicopterTransport => ucx_transports::helicopter_created(&mut Game::default(), class, unit),
            Initializer::SpaceBuilding => ucb_gate::space_unit_created(
                &mut OwnedGate(host.records.session_owner().expect("building placement requires a session")),
                class,
                unit,
            ),
            Initializer::SpaceTransport => ucx_transports::space_created(&mut Game::default(), class, unit),
            Initializer::Building => ucb_release::unit_created(host, class, unit),
            Initializer::Land => ucg_ground::land_created(host, class, unit),
            Initializer::Landable => uca_air::landable_created(host, class, unit),
            Initializer::Missile => ucs_shots::missile_created(host, class, unit),
            Initializer::Naval => ucg_ground::naval_created(host, class, unit),
            Initializer::Projectile => ucs_shots::projectile_created(host, class, unit),
            Initializer::Transport => ucx_transports::transport_created(host, class, unit),
            Initializer::Base => uc_create::base_unit_created(host, class, unit),
        }
    }

    enum Site {
        Tile([i32; 2]),
        Matrix([[f32; 4]; 4]),
    }
    /// Resolve the placement and class in one session, then release the lookup before
    /// creation can re-enter the table. A missing slot can be reported to the caller.
    fn create_resolved(
        owner: Option<&dyn crate::world::game_hooks::GameWorld>,
        class: crate::units::rec::ClassRef,
        creator: u64,
        site: Site,
        player: i64,
        found: i64,
    ) -> Option<i64> {
        use crate::units::{uc_body::game::Game, uc_create, ucb_release, ucg_sea};
        use ee_base::math::types::GeTransformation;
        let owner = owner.unwrap_or(&crate::astar::world_view::RegisteredWorld);
        let (class, kind) = match class {
            crate::units::rec::ClassRef::Handle(h) => (h, creation(kinds_in(owner, h))),
            crate::units::rec::ClassRef::Slot(_) => {
                let resolved = owner.inspect(|world| class.resolve(world).map(creation_for_class));
                match site {
                    Site::Tile(_) => resolved?,
                    Site::Matrix(_) => resolved.unwrap_or((0, Creation::Base)),
                }
            }
        };
        let h = &mut Game::for_owner(owner);
        let foundation = found != 0;
        let unit = match site {
            Site::Tile([x, y]) => {
                match kind {
                    Creation::Mining => ucb_release::mining_create_unit(
                        h,
                        class,
                        i64::from(x),
                        i64::from(y),
                        player,
                        foundation,
                        creator,
                    ),
                    Creation::Naval => ucg_sea::naval_citizen_create_unit(h, class, x, y, player, foundation, creator),
                    Creation::Space => {
                        let mut t = ee_base::math::types::GeTransformation::IDENTITY;
                        t.m[0][3] = x as f32;
                        t.m[1][3] = y as f32;
                        ucb_release::space_create_unit(h, class, &mut t, player, foundation, creator)
                    }
                    Creation::Building => {
                        ucb_release::create_unit(h, class, i64::from(x), i64::from(y), player, foundation, creator)
                    }
                    Creation::Submerged => {
                        // Use the published terrain even during map generation.
                        let z = owner
                            .inspect(|w| {
                                crate::units::rec::MapSource::Published
                                    .select(w)
                                    .map(|map| map.terrain.z(x as u32, y as u32))
                            })
                            .unwrap_or(0.);
                        ucg_sea::submerged_create_unit(h, class, [x as f32, y as f32, z], player, foundation, creator)
                    }
                    Creation::Base => {
                        uc_create::base_create_unit(h, class, i64::from(x), i64::from(y), player, foundation, creator)
                    }
                }
            }
            Site::Matrix(m) => match kind {
                Creation::Mining => ucb_release::mining_create_unit_at(h, class, m, player, foundation, creator),
                Creation::Naval => ucg_sea::naval_priest_create_unit_at(h, class, &m, player, foundation, creator),
                Creation::Space => {
                    ucb_release::space_create_unit(h, class, &mut GeTransformation { m }, player, foundation, creator)
                }
                Creation::Building => ucb_release::create_unit_at(h, class, m, player, foundation, creator),
                Creation::Submerged => ucg_sea::submerged_create_unit_at(h, class, &m, player, foundation, creator),
                Creation::Base => {
                    crate::units::uc_create::base_create_unit_at(h, class, m, player, found & 1 != 0, creator)
                }
            },
        };
        Some(unit as i64)
    }

    pub(crate) fn create_from_slot(
        owner: Option<&dyn crate::world::game_hooks::GameWorld>,
        id: crate::ids::ClassId,
        tile: [i32; 2],
        player: i32,
    ) -> Option<i64> {
        create_resolved(owner, crate::units::rec::ClassRef::Slot(id), 0, Site::Tile(tile), i64::from(player), 0)
    }

    pub fn create_unit(
        owner: Option<&dyn crate::world::game_hooks::GameWorld>,
        class: u64,
        creator: u64,
        tile: [i32; 2],
        player: i32,
        foundation: bool,
    ) -> i64 {
        create_resolved(owner, class.into(), creator, Site::Tile(tile), i64::from(player), i64::from(foundation))
            .expect("creation by handle")
    }

    pub fn create_unit_at(
        owner: Option<&dyn crate::world::game_hooks::GameWorld>,
        class: impl Into<crate::units::rec::ClassRef>,
        creator: u64,
        mat: Option<[[f32; 4]; 4]>,
        player: i64,
        found: i64,
    ) -> i64 {
        let site = Site::Matrix(mat.unwrap_or(ee_base::math::types::GeTransformation::IDENTITY.m));
        create_resolved(owner, class.into(), creator, site, player, found)
            .expect("matrix placement resolves missing classes as base units")
    }
    pub fn ground_location(class: u64, point: &mut [f32; 3]) {
        if let Some((category, ty, cruise)) = crate::units::rec::with_class(class, |c| {
            let f = &c.unit_class().fields;
            (f.mCategory, f.mUnitType, f.mCruiseAltitude)
        }) {
            project_ground(category, ty, cruise, point, crate::terrain::ground::mesh_z);
        }
    }

    pub fn launch_projectile(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: u64,
        unit: u64,
        location: [f32; 3],
    ) -> bool {
        use crate::units::{uc_body::game::Game, ucs_shots};
        let h = &mut Game::for_owner(owner);
        let k = kinds_in(owner, class);
        if k & EE_CLASS_KIND_BOMB != 0 {
            ucs_shots::bomb_launch(h, class, unit)
        } else if k & EE_CLASS_KIND_MISSILE != 0 {
            ucs_shots::missile_launch(h, class, unit)
        } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
            ucs_shots::projectile_launch(h, class, unit, location)
        } else {
            false
        }
    }

    pub fn check_impact(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64, water: bool) -> bool {
        use crate::units::{uc_body::game::Game, ucs_impact};
        let h = &mut Game::for_owner(owner);
        let k = kinds_in(owner, class);
        if k & EE_CLASS_KIND_TORPEDO != 0 {
            !water && ucs_impact::torpedo_ground(h, class, unit)
        } else if k & EE_CLASS_KIND_MISSILE != 0 {
            if water {
                ucs_impact::missile_water(h, class, unit)
            } else {
                ucs_impact::missile_ground(h, class, unit)
            }
        } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
            if water {
                ucs_impact::projectile_water(h, class, unit)
            } else {
                ucs_impact::projectile_ground(h, class, unit)
            }
        } else {
            false
        }
    }

    pub(crate) fn sound_params([class, unit, sound]: [u64; 3], outs: &mut SoundOuts<'_>) {
        let h = &mut crate::units::uc_body::game::Game::default();
        match sound_kind(kinds(class)) {
            SoundKind::Air => crate::units::uc_host_fwd::air_sound(class, unit, sound, outs),
            SoundKind::HelicopterPriest => uc_rest::helicopter_priest_sound(h, class, unit, sound, outs),
            SoundKind::Moving => uc_rest::moving_sound(h, class, unit, sound, outs),
            SoundKind::LandPriest => uc_rest::land_priest_sound(h, class, unit, sound, outs),
            SoundKind::Base => uc_rest::base_sound(h, class, unit, sound, outs),
        }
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
        sound_params([class as usize as u64, unit as usize as u64, sound as usize as u64], &mut outs);
    }
}

#[cfg(test)]
#[path = "uck_dispatch_tests.rs"]
mod tests;
