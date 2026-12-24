//! Lazy impact reads and ordered ground and water captures.
//! Placement, goals and decals happen after the decision has been recorded.
use crate::combat::captured::FormulaTrace;
use crate::combat::impact::*;
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::units::rec;
use crate::units::uc_body::PlacementHost;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::floor;

/// Resolve the attack order again for each lazy impact query. A location
/// request between these reads may have changed the current goal.
struct ImpactTarget<'a> {
    world: &'a crate::World,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
}

impl<'a> ImpactTarget<'a> {
    fn read(world: &'a crate::World, unit: Option<UnitHandle>) -> Self {
        let goal = super::rec::unit_in(world, unit).and_then(|u| u.complex.goal_state);
        let target = match world.goals().kind_state(goal) {
            Some(crate::world::GoalKind::AttackUnit(attack)) => attack.target,
            _ => None,
        };
        Self { world, unit, target }
    }

    fn summary(&self) -> EeCombatImpactTarget {
        let origin = |handle| super::rec::unit_in(self.world, handle).map_or([0, 0], |u| [u.rts.tile_x, u.rts.tile_y]);
        let class = super::rec::unit_and_class_in(self.world, self.target).and_then(|(_, class)| class);
        let building =
            class.is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.category) || c.fields.is_wall);
        EeCombatImpactTarget {
            building: i32::from(building),
            tile: origin(self.target),
            size: class.map_or(0, |c| c.fields.tile_size),
            unit_tile: origin(self.unit),
        }
    }

    fn contains_projectile(&self) -> bool {
        use super::rec::{self, MapSource};
        let tile = |id| rec::tile_of(self.world, rec::unit_in(self.world, id).and_then(|u| u.rts.tile));
        let projectile = tile(self.unit);
        if rec::complex_of(self.world, self.target).is_none() {
            return projectile == tile(self.target);
        }
        let handle = MapSource::Published.select(self.world).and_then(|m| m.key());
        let map = MapSource::Active(handle).select(self.world);
        super::uc_rest::linked_parts(self.world, self.target).any(|part| {
            let size = part.unit.unit_class.and_then(|id| self.world.class(id)).map_or(0, |c| c.fields.tile_size);
            if size == 1 {
                return projectile == rec::tile_of(self.world, part.rts.tile);
            }
            // Preserve the unsigned bounds, including empty wrapped ranges.
            let x = part.rts.tile_x as u32;
            let y = part.rts.tile_y as u32;
            (x..x.wrapping_add(size as u32)).any(|i| {
                (y..y.wrapping_add(size as u32)).any(|j| {
                    let at = map.and_then(|m| m.tile(i64::from(i as i32), i64::from(j as i32)));
                    projectile == at.and_then(|t| t.key())
                })
            })
        })
    }
}

/// Only these operations run after the formula has been recorded.
pub(crate) trait ImpactActions: PlacementHost {
    fn attack_ground(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World);
    fn decal(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World);
    fn place(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World);
}

struct Terrain<'w> {
    world: &'w crate::World,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    location: Option<[f32; 3]>,
}

impl ImpactHost for Terrain<'_> {
    fn ground(&mut self, p: [f32; 3], goal: Option<[f32; 2]>) -> GroundSample {
        let same_tile = goal.is_some_and(|[x, y]| {
            let (tx, ty) = (ee_base::random::float_to_long(x), ee_base::random::float_to_long(y));
            ImpactSite::for_order(self.world, self.unit).is_some_and(|site| site.same_tile(tx, ty))
        });
        GroundSample { height: crate::terrain::ground::project_in(self.world, None, p)[2], same_tile }
    }
    fn tile_height(&mut self) -> f32 {
        crate::world::UnitView::from_world_handle(self.world, self.unit)
            .and_then(|u| u.tile().map(|t| t.height()))
            .unwrap_or_default()
    }
    fn target(&mut self) -> EeCombatImpactTarget {
        ImpactTarget::read(self.world, self.unit).summary()
    }
    fn goal_location(&mut self) -> [f32; 3] {
        self.location.expect("missile resumed with goal location")
    }
    fn on_target_tiles(&mut self) -> bool {
        ImpactTarget::read(self.world, self.unit).contains_projectile()
    }
    fn can_move(&mut self) -> bool {
        let Some(me) = crate::world::UnitView::from_world_handle(self.world, self.unit) else { return false };
        let Some(tile) = me.tile() else { return false };
        let Some(class) = crate::world::ClassView::from_world_handle(self.world, self.class) else { return false };
        crate::units::cls_answers::class_can_move_on_terrain(
            class.fields().get(),
            me.stats().map(|s| s.fields().get()),
            tile.terrain_type(),
        ) != 0
    }
}

/// Keep the launch and goal fields across a location callback. The
/// footprint and terrain are evaluated against the world after it returns.
struct ImpactRequest {
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    input: EeCombatImpactIn,
    trace: FormulaTrace,
}

enum ImpactPhase {
    Locate { goal: Option<crate::ids::GoalId>, request: ImpactRequest },
    Ready(ImpactResult),
}

struct ImpactResult {
    unit: Option<UnitHandle>,
    input: EeCombatImpactIn,
    output: EeCombatImpactOut,
    trace: FormulaTrace,
}

impl ImpactRequest {
    fn start(
        world: &crate::World,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        water: bool,
    ) -> Option<ImpactPhase> {
        use super::kinds::*;
        let kinds = super::uck_dispatch::class_kinds(world, class);
        let actor = rec::unit_in(world, unit);
        let mut input = EeCombatImpactIn::default();
        if kinds.is(ClassKinds::TORPEDO) {
            if water {
                return None;
            }
            input.kind = ImpactKind::TorpedoGround;
            input.position = super::unit_geom::position_of_in(world, unit);
        } else if kinds.is(ClassKinds::MISSILE) {
            input.kind = if water { ImpactKind::MissileWater } else { ImpactKind::MissileGround };
            if let Some(u) = actor {
                let m = &u.physical_model.location.m;
                input.position = [m[0][3], m[1][3], m[2][3]];
            }
            if !water {
                input.flight_time = actor.map_or(0, |u| u.complex.flight_time);
                let launcher = unit
                    .and_then(|unit| super::player_upgrades::launcher_in(world, unit))
                    .unwrap_or_default()
                    .unit_type;
                input.launcher_cp_base = i32::from(launcher == ClassId::new(749));
                input.launcher_missile_base = i32::from(launcher == ClassId::new(67));
            }
        } else if kinds.is(ClassKinds::PROJECTILE) {
            if water {
                input.kind = ImpactKind::ProjectileWater;
                input.flight_time = actor.map_or(0, |u| u.complex.flight_time);
                input.position = super::unit_geom::position_of_in(world, unit);
            } else {
                input = ImpactSite::for_order(world, unit).expect("a live unit").projectile();
                input.kind = ImpactKind::ProjectileGround;
            }
            input.bomb = i32::from(
                world
                    .unit_classes()
                    .by_handle(class)
                    .is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryBomb),
            );
        } else {
            return None;
        }
        let goal = actor.and_then(|u| u.complex.goal_state);
        if matches!(input.kind, ImpactKind::ProjectileGround | ImpactKind::MissileGround) {
            input.has_goal = i32::from(goal.is_some());
            input.goal_kind = i32::from(super::goal_obj::goal_kind_at_in(world, goal));
            input.shell_hole = i32::from(
                actor
                    .and_then(|u| world.class(u.unit.unit_class?))
                    .is_some_and(|c| c.links.shell_hole_effect.is_some()),
            );
        }
        let request = Self { class, unit, input, trace: FormulaTrace::for_session(&world.shared) };
        if input.kind == ImpactKind::MissileGround && goal.is_some() && missile_eligible(&input) {
            return Some(ImpactPhase::Locate { goal, request });
        }
        Some(ImpactPhase::Ready(request.resolve(world, None)))
    }

    fn resolve(mut self, world: &crate::World, location: Option<[f32; 3]>) -> ImpactResult {
        let output = impact(&mut self.input, &mut Terrain { world, class: self.class, unit: self.unit, location });
        ImpactResult { input: self.input, unit: self.unit, output, trace: self.trace }
    }
}

impl ImpactResult {
    fn apply(self, h: &mut impl ImpactActions, sim_world: &mut crate::World) -> bool {
        let Self { unit, input, output, trace } = self;
        let water = matches!(input.kind, ImpactKind::ProjectileWater | ImpactKind::MissileWater);
        h.capture_formula(
            trace,
            crate::combat::captured::UnitCapture::Impact { water, input: &input, output: &output },
        );
        if output.goal != ImpactGoal::None {
            h.attack_ground(unit, output.goal_point, sim_world);
        }
        if output.place != 0 {
            h.place(unit, input.position, sim_world);
            let mut t = GeTransformation::IDENTITY;
            h.read_transform(unit, &mut t.m, sim_world);
            t.m[2][3] += output.offset;
            h.update_unit_tile(unit, &t.m, sim_world);
        }
        if output.decal != 0 {
            let mut at = input.position;
            if input.kind == ImpactKind::ProjectileGround {
                at[2] = if input.ground_read != 0 { input.ground_z } else { input.tile_height };
            }
            h.decal(unit, at, sim_world);
        }
        output.result != 0
    }
}

#[cfg(not(test))]
pub fn check_impact(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    water: bool,
    sim_world: &mut crate::World,
) -> bool {
    use super::uc_body::{game::Game, UcHost};
    let prepared =
        Game::for_owner(owner).map_records(|world| PreparedImpact::read(world, class, unit, water), sim_world);
    prepared.finish(owner, sim_world)
}

/// The simulation samples the surface in the goal condition's existing
/// borrow. The exercise driver can still request a single check directly.
#[cfg(not(test))]
pub(crate) struct PreparedImpact(Option<ImpactPhase>);

#[cfg(not(test))]
impl PreparedImpact {
    pub(crate) fn read(
        world: &crate::World,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        water: bool,
    ) -> Self {
        Self(ImpactRequest::start(world, class, unit, water))
    }

    pub(crate) fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> bool {
        use super::{
            goal_obj, rust_goal,
            uc_body::{game::Game, UcHost},
        };
        let Some(phase) = self.0 else { return false };
        let mut h = Game::for_owner(owner);
        let result = match phase {
            ImpactPhase::Ready(result) => result,
            ImpactPhase::Locate { goal, request } => {
                let mut io = rust_goal::EeUnitsGoalIo::default();
                goal_obj::invoke_io_in(
                    owner,
                    goal,
                    rust_goal::GoalAction::Location,
                    crate::units::rust_goal::GoalArgs::None,
                    &mut io,
                    sim_world,
                );
                h.map_records(|world| request.resolve(world, Some([io.f[0], io.f[1], io.f[2]])), sim_world)
            }
        };
        result.apply(&mut h, sim_world)
    }
}

/// Ground queries must use the published map, which can lag behind
/// installation. Standalone orders instead use their installed terrain.
struct ImpactSite<'a> {
    unit: crate::world::UnitView<'a>,
    motion: &'a crate::world::unit_fields::EeUnitsComplexUnitFields,
    map: Option<crate::world::MapView<'a>>,
}

impl<'a> ImpactSite<'a> {
    fn for_order(world: &'a crate::World, unit: Option<UnitHandle>) -> Option<Self> {
        let published = rec::order_map(world).and_then(|map| map.key());
        Self::new(world, unit, published)
    }

    fn new(
        world: &'a crate::World,
        unit: Option<UnitHandle>,
        published: Option<crate::ids::MapHandle>,
    ) -> Option<Self> {
        let id = world.units().id_of_handle(unit)?;
        let unit = crate::world::UnitView::from_world_id(world, id)?;
        let motion = &world.units().get(id)?.complex;
        let map = crate::world::MapView::from_world_handle(world, published);
        Some(Self { unit, motion, map })
    }

    fn projectile(&self) -> EeCombatImpactIn {
        let at = crate::units::unit_geom::position(&self.unit);
        let present =
            self.map.as_ref().is_some_and(|map| map.tile(i64::from(floor(at[0])), i64::from(floor(at[1]))).is_some());
        let cx = self.motion;
        EeCombatImpactIn {
            position: at,
            tile_present: i32::from(present),
            flight_time: cx.flight_time,
            start_z: cx.projectile_start.z,
            ..Default::default()
        }
    }

    fn same_tile(&self, x: i32, y: i32) -> bool {
        let Some(map) = &self.map else { return false };
        // Two null tile pointers also compared equal in the off-map case.
        self.unit.tile().map(|t| t.key()) == map.tile(x.into(), y.into()).map(|t| t.key())
    }
}

#[cfg(not(test))]
impl ImpactActions for super::uc_body::game::SessionGame<'_> {
    fn attack_ground(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World) {
        crate::units::uc_host_fwd::erupt_at(self.records.owner, unit, point, sim_world);
    }
    fn decal(&mut self, unit: Option<UnitHandle>, [x, y, z]: [f32; 3], sim_world: &mut crate::World) {
        if let Some(unit) = unit {
            crate::units::pm_host::SurfaceImpact::Decal(ee_base::math::types::Ge3DPoint { x, y, z }).apply(
                self.records.owner,
                unit,
                sim_world,
            );
        }
    }
    fn place(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World) {
        use super::eu_more::UnitRecords;
        self.records.records(|world| crate::units::cu_more::place_on_ground(world, unit, point), sim_world);
    }
}

#[cfg(test)]
#[path = "ucs_impact_tests.rs"]
mod tests;
