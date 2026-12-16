//! Lazy impact reads and ordered ground and water captures.
//! Placement, goals and decals happen after the decision has been recorded.
use crate::combat::captured::FormulaTrace;
use crate::combat::impact::*;
use crate::units::uc_create::*;
#[cfg(test)]
use crate::units::ucs_shots::on_target_tiles;
use crate::units::ucs_shots::ShotHost;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::floor;

/// Resolve the attack order again for each lazy impact query. A location
/// request between these reads may have changed the current goal.
struct ImpactTarget<'a> {
    world: &'a crate::World,
    unit: u64,
    target: u64,
}

impl<'a> ImpactTarget<'a> {
    fn read(world: &'a crate::World, unit: u64) -> Self {
        let goal = super::rec::unit_in(world, unit).and_then(|u| u.complex.mGoalState);
        let target = match goal.and_then(|id| world.goals().kind_state(id.to_raw())) {
            Some(crate::world::GoalKind::AttackUnit(attack)) => attack.target,
            _ => 0,
        };
        Self { world, unit, target }
    }

    fn summary(&self) -> EeCombatImpactTarget {
        let origin = |handle| super::rec::unit_in(self.world, handle).map_or([0, 0], |u| [u.rts.mTileX, u.rts.mTileY]);
        let class = super::rec::unit_and_class_in(self.world, self.target).and_then(|(_, class)| class);
        let building = class
            .is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.mCategory as usize) || c.fields.mIsWall);
        EeCombatImpactTarget {
            building: i32::from(building),
            tile: origin(self.target),
            size: class.map_or(0, |c| c.fields.mTileSize),
            unit_tile: origin(self.unit),
        }
    }

    fn contains_projectile(&self) -> bool {
        use super::rec::{self, MapSource};
        let tile = |id| rec::tile_handle_in(self.world, rec::unit_in(self.world, id).and_then(|u| u.rts.mTile));
        let projectile = tile(self.unit);
        if rec::complex_handle_in(self.world, self.target) == 0 {
            return projectile == tile(self.target);
        }
        let handle = MapSource::Published.select(self.world).map_or(0, |m| m.as_handle());
        let map = MapSource::Active(handle).select(self.world);
        super::uc_rest::linked_parts(self.world, self.target).any(|part| {
            let size = part.unit.mUnitClass.and_then(|id| self.world.class(id)).map_or(0, |c| c.fields.mTileSize);
            if size == 1 {
                return projectile == rec::tile_handle_in(self.world, part.rts.mTile);
            }
            // Preserve the unsigned bounds, including empty wrapped ranges.
            let x = part.rts.mTileX as u32;
            let y = part.rts.mTileY as u32;
            (x..x.wrapping_add(size as u32)).any(|i| {
                (y..y.wrapping_add(size as u32)).any(|j| {
                    let at = map.and_then(|m| m.tile(i64::from(i as i32), i64::from(j as i32)));
                    projectile == at.map_or(0, |t| t.as_handle())
                })
            })
        })
    }
}

pub(crate) trait ImpactReads: ShotHost {
    fn ground_z(&mut self, p: [f32; 3]) -> f32;
    fn tile_height(&mut self, unit: u64) -> f32;
    #[cfg(test)]
    fn attack_target(&mut self, unit: u64) -> u64;
    #[cfg(test)]
    fn building(&mut self, unit: u64) -> bool;
    #[cfg(not(test))]
    fn impact_target(&mut self, unit: u64) -> EeCombatImpactTarget;
    #[cfg(not(test))]
    fn on_target(&mut self, unit: u64) -> bool;
    #[cfg(test)]
    fn impact_target(&mut self, unit: u64) -> EeCombatImpactTarget {
        let target = self.attack_target(unit);
        let building = i32::from(self.building(target));
        let super::ucs_shots::Footprint { origin: tile, size, .. } = self.footprint(target);
        let unit_tile = self.footprint(unit).origin;
        EeCombatImpactTarget { building, tile, size, unit_tile }
    }
    #[cfg(test)]
    fn on_target(&mut self, unit: u64) -> bool {
        let target = self.attack_target(unit);
        on_target_tiles(self, unit, target)
    }
    fn goal_location(&mut self, unit: u64) -> [f32; 3];
    fn same_tile(&mut self, unit: u64, x: f32, y: f32) -> bool;
    fn can_move(&mut self, class: u64, unit: u64) -> bool;
    fn bomb(&mut self, class: u64) -> bool;
    fn position(&mut self, unit: u64) -> ([f32; 3], FormulaTrace);
    fn missile_state(&mut self, unit: u64) -> ([f32; 3], i32, FormulaTrace);
    fn projectile_site(&mut self, unit: u64) -> ([f32; 3], bool, FormulaTrace);
    fn shell_hole(&mut self, unit: u64) -> bool;
    fn attack_ground(&mut self, unit: u64, point: [f32; 3]);
    fn decal(&mut self, unit: u64, point: [f32; 3]);
    fn place(&mut self, unit: u64, point: [f32; 3]);
}

struct Lazy<'s, 'h, H: ImpactReads + ?Sized>(&'s mut UnitContext<'h, H>);

impl<H: ImpactReads + ?Sized> ImpactHost for Lazy<'_, '_, H> {
    fn ground_z(&mut self, p: [f32; 3]) -> f32 {
        self.0.h.ground_z(p)
    }
    fn tile_height(&mut self) -> f32 {
        self.0.h.tile_height(self.0.unit)
    }
    fn target(&mut self) -> EeCombatImpactTarget {
        self.0.h.impact_target(self.0.unit)
    }
    fn goal_location(&mut self) -> [f32; 3] {
        self.0.h.goal_location(self.0.unit)
    }
    fn on_target_tiles(&mut self) -> bool {
        self.0.h.on_target(self.0.unit)
    }
    fn same_tile(&mut self, x: f32, y: f32) -> bool {
        self.0.h.same_tile(self.0.unit, x, y)
    }
    fn can_move(&mut self) -> bool {
        self.0.h.can_move(self.0.class, self.0.unit)
    }
}

/// `EECombatImpact(class, unit, in)`: the test of `input.kind` over the shot's lazy reads, captured as CBGI or CBWI.
fn test<H: ImpactReads + ?Sized>(
    s: &mut UnitContext<'_, H>,
    input: &mut EeCombatImpactIn,
    trace: FormulaTrace,
) -> EeCombatImpactOut {
    let out = impact(input, &mut Lazy(s));
    let water = input.kind == EE_COMBAT_IMPACT_PROJECTILE_WATER || input.kind == EE_COMBAT_IMPACT_MISSILE_WATER;
    s.h.capture_formula(trace, crate::combat::captured::UnitCapture::Impact { water, input, output: &out });
    out
}

fn goal_kind<H: ImpactReads + ?Sized>(s: &mut UnitContext<'_, H>, goal: u64) -> i32 {
    if goal != 0 {
        i32::from(s.h.goal_type(goal))
    } else {
        0
    }
}

/// `ProjectileCheckGroundImpact(unit)`: whether a projectile hit the ground (bombs, low launches, after 1 s of
/// flight): it attacks the ground there unless it came down on its target building or wall, and leaves a shell hole
/// on land.
pub(crate) fn projectile_ground<H: ImpactReads + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = UnitContext { h, class, unit };
    let goal = s.h.current_goal(unit);
    let bomb = i32::from(s.h.bomb(class));
    let (flight_time, start_z) = s.h.flight(unit);
    let mut input =
        EeCombatImpactIn { kind: EE_COMBAT_IMPACT_PROJECTILE_GROUND, bomb, flight_time, start_z, ..Default::default() };
    let (position, present, trace) = s.h.projectile_site(unit);
    input.position = position;
    input.tile_present = i32::from(present);
    input.has_goal = i32::from(goal != 0);
    input.goal_kind = goal_kind(&mut s, goal);
    input.shell_hole = i32::from(s.h.shell_hole(unit));
    let out = test(&mut s, &mut input, trace);
    if out.result == 0 {
        return false;
    }
    // the ground point: the position at the ground's height (the unit's tile's off the map)
    let ground = [position[0], position[1], if input.ground_read != 0 { input.ground_z } else { input.tile_height }];
    if out.goal == EE_COMBAT_IMPACT_GOAL_GROUND {
        s.h.attack_ground(s.unit, ground);
    }
    if out.decal != 0 {
        s.h.decal(s.unit, ground);
    }
    true
}

/// A water test (`kind`) at `position`: an attack on the ground at its point when it says so.
fn water<H: ImpactReads + ?Sized>(
    s: &mut UnitContext<'_, H>,
    trace: FormulaTrace,
    mut input: EeCombatImpactIn,
) -> bool {
    let out = test(s, &mut input, trace);
    if out.goal == EE_COMBAT_IMPACT_GOAL_WATER {
        let p = out.goal_point;
        s.h.attack_ground(s.unit, p);
    }
    out.result != 0
}

/// `ProjectileCheckWaterImpact(unit)`: whether a bomb, or a projectile after 1 s of flight, hit water it cannot cross;
/// if so, it attacks the ground.
pub(crate) fn projectile_water<H: ImpactReads + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = UnitContext { h, class, unit };
    let mut input = EeCombatImpactIn {
        kind: EE_COMBAT_IMPACT_PROJECTILE_WATER,
        bomb: i32::from(s.h.bomb(class)),
        flight_time: s.h.flight(unit).0,
        ..Default::default()
    };
    let (position, trace) = s.h.position(unit);
    input.position = position;
    water(&mut s, trace, input)
}

/// `MissileCheckWaterImpact(unit)`: whether the missile hit water (z 0 or below on terrain it cannot cross); if so,
/// it attacks the ground there.
pub(crate) fn missile_water<H: ImpactReads + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = UnitContext { h, class, unit };
    let (position, _, trace) = s.h.missile_state(unit);
    water(&mut s, trace, EeCombatImpactIn { kind: EE_COMBAT_IMPACT_MISSILE_WATER, position, ..Default::default() })
}

/// `TorpedoCheckGroundImpact(unit)`: at ground at or above sea level, an attack on the ground there; true.
pub(crate) fn torpedo_ground<H: ImpactReads + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = UnitContext { h, class, unit };
    let mut input = EeCombatImpactIn { kind: EE_COMBAT_IMPACT_TORPEDO_GROUND, ..Default::default() };
    let (position, trace) = s.h.position(unit);
    input.position = position;
    let out = test(&mut s, &mut input, trace);
    if out.goal == EE_COMBAT_IMPACT_GOAL_GROUND {
        let p = out.goal_point;
        s.h.attack_ground(s.unit, p);
    }
    out.result != 0
}

/// `MissileCheckGroundImpact(unit)`: whether the missile hit the ground after its flight time (0.3 higher over its
/// target): set down there and, for an attack-ground goal, a shell hole (never for a missile base's missiles).
pub(crate) fn missile_ground<H: ImpactReads + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = UnitContext { h, class, unit };
    let goal = s.h.current_goal(unit);
    let (position, flight_time, trace) = s.h.missile_state(unit);
    let mut input = EeCombatImpactIn {
        kind: EE_COMBAT_IMPACT_MISSILE_GROUND,
        flight_time,
        has_goal: i32::from(goal != 0),
        ..Default::default()
    };
    input.goal_kind = goal_kind(&mut s, goal);
    let launcher = s.h.launcher(unit).unit_type;
    input.launcher_cp_base = i32::from(launcher == 749);
    input.launcher_missile_base = i32::from(launcher == 67);
    input.shell_hole = i32::from(s.h.shell_hole(unit));
    input.position = position;
    let out = test(&mut s, &mut input, trace);
    if out.place != 0 {
        s.h.place(s.unit, position);
        let mut t = GeTransformation::IDENTITY;
        let unit = s.unit;
        s.h.read_transform(unit, &mut t.m);
        t.m[2][3] += out.offset;
        s.h.update_unit_tile(unit, &t.m);
    }
    if out.decal != 0 {
        s.h.decal(s.unit, position);
    }
    out.result != 0
}

/// Ground queries must use the published map, which can lag behind
/// installation. The unit's own position still uses its active tile.
struct ImpactSite<'a> {
    unit: crate::world::UnitView<'a>,
    map: Option<crate::world::MapView<'a>>,
}

impl<'a> ImpactSite<'a> {
    #[cfg(not(test))]
    fn published(world: &'a crate::World, unit: u64) -> Option<Self> {
        let published =
            crate::world::WorldView::from_world(world).and_then(|view| view.map()).map_or(0, |map| map.handle());
        Self::new(world, unit, published)
    }

    fn new(world: &'a crate::World, unit: u64, published: u64) -> Option<Self> {
        let unit = crate::world::UnitView::from_world_handle(world, unit)?;
        let map = crate::world::MapView::from_world_handle(world, published);
        Some(Self { unit, map })
    }

    fn projectile(&self) -> ([f32; 3], bool) {
        let at = crate::units::unit_geom::position(&self.unit);
        let present = self
            .map
            .as_ref()
            .is_some_and(|map| map.tile(floor(at[0]) as i32 as i64, floor(at[1]) as i32 as i64).is_some());
        (at, present)
    }

    fn same_tile(&self, x: i32, y: i32) -> bool {
        let Some(map) = &self.map else { return false };
        // Two null tile pointers also compared equal in the off-map case.
        self.unit.tile().map(|t| t.handle()) == map.tile(x.into(), y.into()).map(|t| t.handle())
    }
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::units::{
        goal_obj, rec, rust_goal,
        uc_body::{game::SessionGame, UcHost},
    };
    impl ImpactReads for SessionGame<'_> {
        fn ground_z(&mut self, p: [f32; 3]) -> f32 {
            self.map_records(|world| crate::terrain::ground::project_in(world, 0, p)[2])
        }
        fn tile_height(&mut self, unit: u64) -> f32 {
            crate::world::RecordRead::scope_for(self.records.owner, |t| Some(rec::unit_view(t, unit)?.tile()?.height()))
                .unwrap_or_default()
        }
        fn impact_target(&mut self, unit: u64) -> EeCombatImpactTarget {
            self.map_records(|world| ImpactTarget::read(world, unit).summary())
        }
        fn on_target(&mut self, unit: u64) -> bool {
            self.map_records(|world| ImpactTarget::read(world, unit).contains_projectile())
        }
        fn goal_location(&mut self, unit: u64) -> [f32; 3] {
            let goal = self.current_goal(unit);
            let mut io = rust_goal::EeUnitsGoalIo::default();
            goal_obj::invoke_io_in(self.records.owner, goal, rust_goal::GoalAction::Location, (0, 0), &mut io);
            [io.f[0], io.f[1], io.f[2]]
        }
        fn same_tile(&mut self, unit: u64, x: f32, y: f32) -> bool {
            let (tx, ty) = (ee_base::random::float_to_long(x), ee_base::random::float_to_long(y));
            crate::units::player_units::UnitQuery::Unit(unit)
                .read_for(self.records.owner, |world, handle| {
                    ImpactSite::published(world, handle).is_some_and(|site| site.same_tile(tx, ty))
                })
                .unwrap_or(false)
        }
        fn can_move(&mut self, class: u64, unit: u64) -> bool {
            crate::world::RecordRead::scope_for(self.records.owner, |t| {
                let me = rec::unit_view(t, unit)?;
                let terrain = me.tile()?.terrain_type();
                let stats = me.stats();
                let classf = rec::class_view(t, class)?;
                Some(
                    crate::units::cls_answers::ee_units_cls_can_move_on_terrain(
                        classf.fields().get(),
                        stats.map(|s| s.fields().get()),
                        terrain as i32,
                    ) != 0,
                )
            })
            .unwrap_or(false)
        }
        fn bomb(&mut self, class: u64) -> bool {
            rec::with_class(class, |c| c.category() == 11).unwrap_or(false)
        }
        fn position(&mut self, unit: u64) -> ([f32; 3], FormulaTrace) {
            crate::units::unit_geom::geometry_for(self.records.owner, unit, |world, source| {
                Some((crate::units::unit_geom::position(source), FormulaTrace::for_session(&world.shared)))
            })
            .expect("a live unit")
        }
        fn missile_state(&mut self, unit: u64) -> ([f32; 3], i32, FormulaTrace) {
            (crate::units::unit_queries::UnitQueries { unit, class: 0 }).inspect_target_for(
                self.records.owner,
                |source| {
                    let trace = FormulaTrace::for_session(&source.world.shared);
                    let Some(u) = source.unit() else { return ([0.; 3], 0, trace) };
                    let m = &u.physical_model.location.m;
                    ([m[0][3], m[1][3], m[2][3]], u.complex.mFlightTime, trace)
                },
            )
        }
        fn projectile_site(&mut self, unit: u64) -> ([f32; 3], bool, FormulaTrace) {
            crate::units::player_units::UnitQuery::Unit(unit)
                .read_for(self.records.owner, |world, handle| {
                    let (position, present) = ImpactSite::published(world, handle).expect("a live unit").projectile();
                    (position, present, FormulaTrace::for_session(&world.shared))
                })
                .expect("installed world")
        }
        fn shell_hole(&mut self, unit: u64) -> bool {
            rec::with_unit_class_in(self.records.owner, unit, |_, c| !c.links.mShellHoleEffect.is_null())
                .unwrap_or(false)
        }
        fn attack_ground(&mut self, unit: u64, point: [f32; 3]) {
            crate::units::uc_host_fwd::erupt_at(self.records.owner, unit, point);
        }
        fn decal(&mut self, unit: u64, [x, y, z]: [f32; 3]) {
            crate::units::pm_host::impact_decal(self.records.owner, unit, ee_base::math::types::Ge3DPoint { x, y, z });
        }
        fn place(&mut self, unit: u64, point: [f32; 3]) {
            crate::units::cu_more::place_on_ground(
                &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                unit,
                point,
            );
        }
    }
}

#[cfg(test)]
#[path = "ucs_impact_tests.rs"]
mod tests;
