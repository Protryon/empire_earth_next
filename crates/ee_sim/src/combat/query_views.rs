//! Combat callbacks and fixture queries. Live code reads plain fields in borrowed phases.

use super::reads::{EeCombatQueryHost, QueryHost, Stored};
#[cfg(test)]
use super::store;
use super::world::EeCombatWorldHost;
#[cfg(test)]
#[cfg(test)]
use crate::ids::ClassId;
use crate::ids::PlayerHandle;
use crate::ids::UnitHandle;
#[cfg(test)]
use crate::unit_ids::{EEUnitActionID, EEUnitCategory, EEUnitGoalKind};

/// A class's category, None without a class. The macro below takes a type of one word.
#[cfg(test)]
type OptCategory = Option<EEUnitCategory>;
#[cfg(test)]
type OptClass = Option<ClassId>;
#[cfg(test)]
type OptGoalKind = Option<EEUnitGoalKind>;

// Keep the store fallback, world-host forwarding and test recorder tied to
// the same method signatures. No operation tags are passed at runtime.
macro_rules! query_reads {
    (stored { $($key:ident $method:ident ($($arg:ident:$arg_ty:ident $(<$of:ident>)?),*) -> $ret:ident |$world:ident| $select:expr;)* }
     direct { $($(#[$attr:meta])* $direct_key:ident $direct:ident ($($d:ident:$dt:ident $(<$dof:ident>)?),*) -> $out:ident;)* }) => {
        pub trait QueryReads {
            $(#[cfg(test)] fn $method(&mut self,$($arg:$arg_ty $(<$of>)?),*)->$ret;)*
            $($(#[$attr])* fn $direct(&mut self,sim_world: &mut crate::World,$($d:$dt $(<$dof>)?),*)->$out;)*
        }

        impl<H:QueryHost> QueryReads for Stored<'_,H> {
            $(#[cfg(test)] fn $method(&mut self,$($arg:$arg_ty $(<$of>)?),*)->$ret {
                self.fixture_records(|$world| $select).unwrap_or_else(||self.host.$method($($arg),*))
            })*
            $($(#[$attr])* fn $direct(&mut self,sim_world: &mut crate::World,$($d:$dt $(<$dof>)?),*)->$out {
                self.host.$direct(sim_world,$($d),*)
            })*
        }

        impl QueryReads for EeCombatWorldHost<'_> {
            $(#[cfg(test)] fn $method(&mut self,$($arg:$arg_ty $(<$of>)?),*)->$ret {
                self.query.$method($($arg),*)
            })*
            $($(#[$attr])* fn $direct(&mut self,sim_world: &mut crate::World,$($d:$dt $(<$dof>)?),*)->$out {
                self.query.$direct(sim_world,$($d),*)
            })*
        }

        #[cfg(not(test))]
        impl QueryReads for EeCombatQueryHost<'_> {
            $($(#[$attr])* fn $direct(&mut self,sim_world: &mut crate::World,$($d:$dt $(<$dof>)?),*)->$out { live::$direct(self,$($d),*,sim_world) })*
        }

        #[cfg(test)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub(crate) enum Field { $($key,)* $($direct_key,)* }

        #[cfg(test)]
        impl<T:FixtureReads> QueryReads for T {
            $(#[cfg(test)] fn $method(&mut self,$($arg:$arg_ty $(<$of>)?),*)->$ret {
                fixture_value!($ret,self.sample(Field::$key, fixture_object!($($arg),*), fixture_arg!($($arg:$arg_ty $(<$of>)?),*)))
            })*
            $($(#[$attr])* fn $direct(&mut self,_sim_world: &mut crate::World,$($d:$dt $(<$dof>)?),*)->$out {
                fixture_value!($out,self.sample(Field::$direct_key,fixture_object!($($d),*),fixture_arg!($($d:$dt $(<$dof>)?),*)))
            })*
        }
    }
}

/// What a test world files a read under: the number of the object that is read about.
#[cfg(test)]
pub(crate) trait ReadKey: Copy {
    fn number(self) -> u64;
}
#[cfg(test)]
impl ReadKey for Option<UnitHandle> {
    fn number(self) -> u64 {
        UnitHandle::opt_u64(self)
    }
}
#[cfg(test)]
impl ReadKey for Option<PlayerHandle> {
    fn number(self) -> u64 {
        PlayerHandle::opt_u64(self)
    }
}
/// A read of the world itself.
#[cfg(test)]
impl ReadKey for () {
    fn number(self) -> u64 {
        0
    }
}

#[cfg(test)]
pub(crate) trait FixtureReads {
    fn sample(&mut self, field: Field, object: u64, arg: i32) -> u32;
}

#[cfg(test)]
impl FixtureReads for EeCombatQueryHost<'_> {
    fn sample(&mut self, field: Field, object: u64, arg: i32) -> u32 {
        self.ctx.unwrap().borrow_mut().fixture.as_deref_mut().unwrap().sample(field, object, arg)
    }
}

#[cfg(test)]
macro_rules! fixture_object {
    () => {
        0
    };
    ($unit:ident $(,$arg:ident)?) => {
        $unit.number()
    };
}
#[cfg(test)]
macro_rules! fixture_arg {
    ($u:ident:Option<$h:ident>,$x:ident:f32) => {
        $x.to_bits() as i32
    };
    ($u:ident:Option<$h:ident>,$x:ident:$t:ident) => {
        $x as i32
    };
    ($($u:ident:Option<$h:ident>)?) => {
        0
    };
}
#[cfg(test)]
macro_rules! fixture_value {
    (bool,$x:expr) => {
        $x != 0
    };
    (i32,$x:expr) => {
        $x as i32
    };
    (u32,$x:expr) => {
        $x
    };
    (f32,$x:expr) => {
        f32::from_bits($x)
    };
    (OptCategory,$x:expr) => {
        EEUnitCategory::from_id($x)
    };
    (OptGoalKind,$x:expr) => {
        EEUnitGoalKind::from_id($x)
    };
    (OptClass,$x:expr) => {
        ClassId::from_record($x as i32)
    };
    (EEUnitActionID,$x:expr) => {
        EEUnitActionID::from_id($x).unwrap_or_default()
    };
}

query_reads! {
    stored {
        GameTime game_time() -> u32 |w| game_time(w);
        MapSize map_size() -> i32 |w| w.map().map(|map|map.size() as i32);
        Id unit_id(object:Option<UnitHandle>) -> u32 |w| store::unit_of_in(w,object).map(|r|r.id);
        TileX tile_x(object:Option<UnitHandle>) -> i32 |w| store::unit_of_in(w,object).map(|r|r.tile_x);
        TileY tile_y(object:Option<UnitHandle>) -> i32 |w| store::unit_of_in(w,object).map(|r|r.tile_y);
        HitPoints hit_points(object:Option<UnitHandle>) -> i32 |w| store::unit_of_in(w,object).map(|r|r.hit_points);
        UnitType unit_type(object:Option<UnitHandle>) -> OptClass |w| store::unit_of_in(w,object).map(|r|r.unit_type);
        Category category(object:Option<UnitHandle>) -> OptCategory |w| store::unit_of_in(w,object).map(|r|r.category);
        Wall is_wall(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.wall);
        Melee is_melee(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.melee);
        Built built(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.built!=0);
        Command command_type(object:Option<UnitHandle>) -> EEUnitActionID |w| store::unit_of_in(w,object).map(|r|r.command);
        Domains domains(object:Option<UnitHandle>) -> u32 |w| store::unit_of_in(w,object).map(|r|u32::from(r.domains.bits()));
        Container has_container(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.container!=0);
        GoalKind goal_kind(object:Option<UnitHandle>) -> OptGoalKind |w| store::unit_of_in(w,object).map(|r|r.goal_kind);
        LandBuilding land_building(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.land_building!=0);
        ReloadTimer reload_timer(object:Option<UnitHandle>) -> i32 |w| store::unit_of_in(w,object).map(|r|r.reload_timer);
        ResourceAmount resource_amount(object:Option<UnitHandle>) -> i32 |w| store::unit_of_in(w,object).map(|r|r.resource_amount);
        Herd has_herd(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.herd!=0);
        CloakTimer cloak_timer(object:Option<UnitHandle>) -> u32 |w| store::unit_of_in(w,object).map(|r|r.cloak_timer);
        Crusader is_crusader(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.crusader!=0);
        Cloakable cloakable(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.cloakable!=0);
        Cloaked cloaked(object:Option<UnitHandle>) -> bool |w| store::unit_of_in(w,object).map(|r|r.cloaked!=0);
        MaxHitPoints max_hit_points(object:Option<UnitHandle>) -> i32 |w| Some(store::stats_of_in(w,store::unit_of_in(w,object)?.stats).map_or(0,|s|s.max_hit_points));
        StatsScale stats_scale(object:Option<UnitHandle>) -> f32 |w| Some(store::stats_of_in(w,store::unit_of_in(w,object)?.stats).map_or(0.0,|s|f32::from_bits(s.scale)));
        FireOverWalls fire_over_walls(object:Option<UnitHandle>) -> bool |w| Some(store::stats_of_in(w,store::unit_of_in(w,object)?.stats).is_some_and(|s|s.can_fire_over_walls!=0));
        Range range(object:Option<UnitHandle>) -> f32 |w| Some(store::stats_of_in(w,store::unit_of_in(w,object)?.stats).map_or(0.0,|s|f32::from_bits(s.range)));
        StatsMaxVelocity stats_max_velocity(object:Option<UnitHandle>) -> f32 |w| Some(store::stats_of_in(w,store::unit_of_in(w,object)?.stats).map_or(0.0,|s|f32::from_bits(s.max_velocity)));
        Attack attack_strength(object:Option<UnitHandle>) -> f32 |w| Some(store::stats_of_in(w,store::unit_of_in(w,object)?.stats).map_or(0.0,|s|f32::from_bits(s.attack)));
        ReloadTime reload_time(object:Option<UnitHandle>) -> i32 |w| Some(store::stats_of_in(w,store::unit_of_in(w,object)?.stats).map_or(0,|s|s.reload_time));
        Armor armor(object:Option<UnitHandle>, weapon:i32) -> f32 |w| Some(store::stats_of_in(w,store::unit_of_in(w,object)?.stats).map_or(0.0,|s|f32::from_bits(s.armor.get(weapon as usize).copied().unwrap_or(0))));
        PlayerId player_id(player:Option<PlayerHandle>) -> u32 |w| store::player_of_in(w,player).map(|p|p.id);
        Enemy is_enemy(player:Option<PlayerHandle>, other:u32) -> bool |w| store::player_of_in(w,player)?.enemies.get(other as usize).map(|&v|v!=0);
    }
    direct {
        #[cfg(test)] Model has_model(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] Targetable class_targetable(object:Option<UnitHandle>, include_attacker:bool) -> bool;
        #[cfg(test)] FiringHigh firing_high(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] Passable passable(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] UnitSet in_unit_set(object:Option<UnitHandle>, set:i32) -> bool;
        #[cfg(test)] Scale model_scale(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] PathAttempts path_attempts(object:Option<UnitHandle>) -> u32;
        #[cfg(test)] CanReachUnit can_reach_unit(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] AttackReachable attack_reachable(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] Ignored target_ignored(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] LineOfSight line_of_sight(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] SpecialAttack special_attack(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] HealRange heal_range(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] ProjectileCategory projectile_category(object:Option<UnitHandle>) -> OptCategory;
        #[cfg(test)] CollisionRadius collision_radius(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] HitDistanceSquared hit_distance_squared(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] TagCount weapon_tag_count(object:Option<UnitHandle>) -> u32;
        #[cfg(test)] WeaponTag weapon_tag(object:Option<UnitHandle>) -> u32;
        #[cfg(test)] InRangeToHit in_range_to_hit(object:Option<UnitHandle>) -> bool;
        BallisticHit ballistic_hit(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] ContactRange in_contact_range(object:Option<UnitHandle>, distance_squared:f32) -> bool;
        #[cfg(test)] AttackGoal has_attack_goal(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] ContactX contact_x(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] ContactY contact_y(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] ContactZ contact_z(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] TileSize tile_size(object:Option<UnitHandle>) -> i32;
        #[cfg(test)] ClassMaxVelocity class_max_velocity(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] DistanceSquared distance_squared(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] HighTechTools high_tech_tools(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] ResourceType resource_type(object:Option<UnitHandle>) -> u32;
        #[cfg(test)] InnerSphere inner_sphere(object:Option<UnitHandle>) -> f32;
        #[cfg(test)] ShootsHigh shoots_high(object:Option<UnitHandle>) -> bool;
        #[cfg(test)] Tower is_tower(object:Option<UnitHandle>) -> bool;
    }
}

/// Unit-class fields are available only for a live EEUnit with a class.
/// Check the complex kind before reading a complex member.
pub(super) fn class_value<T>(
    w: &crate::World,
    object: Option<UnitHandle>,
    complex: bool,
    f: impl FnOnce(crate::world::UnitView<'_>, crate::world::view::ClassView<'_>) -> T,
) -> Option<T> {
    let u = crate::world::UnitView::from_world_handle(w, object)?;
    class_field(w, u, complex, f)
}
fn class_field<T>(
    w: &crate::World,
    u: crate::world::UnitView<'_>,
    complex: bool,
    f: impl FnOnce(crate::world::UnitView<'_>, crate::world::view::ClassView<'_>) -> T,
) -> Option<T> {
    if !u.is_unit() || (complex && !u.is_complex()) {
        return None;
    }
    let class = u.class_in(w)?;
    Some(f(u, class))
}

#[cfg(test)]
fn game_time(w: &crate::World) -> Option<u32> {
    Some(crate::world::WorldView::from_world(w)?.game_time() as u32)
}

pub(super) fn distance_squared_in(world: &crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) -> f32 {
    use crate::world::UnitView;
    let position = |unit| {
        let m = UnitView::from_world_handle(world, unit)?.transform_in(world);
        Some([m[0][3], m[1][3]])
    };
    match (position(unit), position(other)) {
        (Some(from), Some(to)) => crate::units::u12a_small::distance_squared(from, to),
        _ => 0.,
    }
}

pub(super) fn sight_range(w: &crate::World, u: &crate::world::UnitView) -> f32 {
    super::world_views::stats_in(w, u).map_or(0., |s| s.upgrade().fields.line_of_sight + u.sight())
}

#[cfg(not(test))]
mod live {
    use super::{EeCombatQueryHost, UnitHandle};
    type Host<'a> = EeCombatQueryHost<'a>;

    pub(super) fn ballistic_hit(h: &Host<'_>, object: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        // Copy the context's unit before the nested query.
        let Some(unit) = h.ctx.map(|ctx| ctx.borrow().unit) else { return false };
        let [unit, object] = [unit, object].map(UnitHandle::opt_u64);
        crate::units::uu_body::game::can_ballistic_hit(
            h.owner,
            UnitHandle::from_u64(unit),
            UnitHandle::from_u64(object),
            sim_world,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::UnitHandle;
    #[test]
    fn explicit_arena_supplies_class_without_registration() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.max_velocity = 4.25;
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.unit_class = Some(id);
        unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (_, handle) = world.units_mut().insert(unit, false);
        assert_eq!(
            super::class_value(&world, Some(handle), true, |_, c| c.unit_class().fields.max_velocity),
            Some(4.25)
        );
        assert!(super::class_value(&crate::World::new(), Some(handle), true, |_, _| ()).is_none());
    }

    #[test]
    fn absent_world_has_no_class_or_clock() {
        let w = crate::World::new();
        assert_eq!(super::game_time(&w), None);
        assert_eq!(
            super::class_value(&w, Some(UnitHandle::fixture(0x1000)), true, |u, _| u.complex_fields().is_firing_high),
            None
        );
    }
}
