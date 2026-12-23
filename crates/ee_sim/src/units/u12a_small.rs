//! `EEComplexUnit`'s last small bodies (the units' lane, round 12; were EEComplexUnit.cpp, ee/EEUnit.h and
//! EEWorld.cpp): the pool's `Create`s, `SetPoolSize`, `ReleasePool` and `EEReportLeakingUnits`, the location setters
//! (`SetLocationXY`, `SetLocation`, `SetTransformation`), `SetScaledModel`, `IsInReach` with its CBQR record,
//! `SetOwner` and `ClearHolder`. The record functions also cover garrison, collision and squared distances.

#[cfg(not(test))]
use super::{
    dop_records::RecordUpdate,
    pm::{PushMove, PushResult},
};
use crate::combat::cg_query::CaptureScope;
use crate::units::cu_body::CuHost;
use crate::units::cu_records::{Link, LinkedUnit};
use crate::world::unit_fields::EeUnitsComplexUnitFields;

fn move_to<H: CuHost + ?Sized>(h: &mut H, unit: u64, x: f32, y: f32, update_tiles: bool, sim_world: &mut crate::World) {
    h.move_to_location(crate::ids::UnitHandle::from_u64(unit), update_tiles, [x, y], sim_world);
}

/// `SetLocationXY(x, y, update tiles)`: the unit moved, then its model's 2D location.
pub fn set_location_xy<H: CuHost + ?Sized>(
    h: &mut H,
    unit: u64,
    x: f32,
    y: f32,
    update_tiles: bool,
    sim_world: &mut crate::World,
) {
    move_to(h, unit, x, y, update_tiles, sim_world);
    commit_position(h, unit, x, y, None, sim_world);
}

/// `SetLocation(point, update tiles)`: the unit moved, then its model's 3D location.
pub fn set_location<H: CuHost + ?Sized>(
    h: &mut H,
    unit: u64,
    p: [f32; 3],
    update_tiles: bool,
    sim_world: &mut crate::World,
) {
    move_to(h, unit, p[0], p[1], update_tiles, sim_world);
    commit_position(h, unit, p[0], p[1], Some(p[2]), sim_world);
}

/// Tile movement can change contacts and animation. Update the physical model
/// only after those callbacks finish.
fn commit_position<H: CuHost + ?Sized>(
    _h: &mut H,
    unit: u64,
    x: f32,
    y: f32,
    z: Option<f32>,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    _h.edit_unit(crate::ids::UnitHandle::from_u64(unit), crate::units::uc_body::UnitEdit::Position(x, y, z), sim_world);
    #[cfg(not(test))]
    Position::Point([x, y], z).place(_h, unit, sim_world);
}

#[cfg(not(test))]
pub(super) fn push_to<H: CuHost + ?Sized>(
    h: &mut H,
    unit: u64,
    push: PushMove,
    sim_world: &mut crate::World,
) -> PushResult {
    move_to(h, unit, push.xy[0], push.xy[1], true, sim_world);
    Position::Contact(push).place(h, unit, sim_world)
}

/// Keep the position and the post-contact push state together.
/// Starting a shuffle can replace the model. Resume only the frame/time
/// update in that case, without overwriting a pose changed by the callback.
#[cfg(not(test))]
enum Position {
    Point([f32; 2], Option<f32>),
    Contact(PushMove),
    Shuffled(PushMove),
}

#[cfg(not(test))]
impl RecordUpdate for &mut Position {
    type Output = Option<PushResult>;

    fn apply(self, world: &mut crate::World, unit: u64) -> Self::Output {
        use super::uc_body::UnitEdit;
        let mut step = super::step::UnitStep::for_tick(world, unit);
        match self {
            Position::Point([x, y], z) => {
                UnitEdit::Position(*x, *y, *z).apply_in(step.world, unit);
                Some(PushResult::default())
            }
            Position::Contact(push) => {
                UnitEdit::Position(push.xy[0], push.xy[1], None).apply_in(step.world, unit);
                let result = step.apply_push(*push, false);
                if result.is_none() {
                    *self = Position::Shuffled(*push);
                }
                result
            }
            Position::Shuffled(push) => step.apply_push(*push, true),
        }
    }
}

#[cfg(not(test))]
impl Position {
    fn place(mut self, h: &mut (impl CuHost + ?Sized), unit: u64, sim_world: &mut crate::World) -> PushResult {
        loop {
            if let Some(result) = self.commit_in(h.world_owner(), unit, sim_world) {
                return result;
            }
            super::cu_body::set_animation(h, crate::ids::UnitHandle::from_u64(unit), 0xd, -1, true, sim_world);
        }
    }
}

/// Move to the matrix translation before applying the model transform.
pub fn set_transformation<H: CuHost + ?Sized>(
    h: &mut H,
    unit: u64,
    m: &[[f32; 4]; 4],
    update: bool,
    sim_world: &mut crate::World,
) {
    place_transform(h, unit, m, update, sim_world);
}

/// Movement may retire the unit. Return the matrix that was actually
/// installed, or the missing-model capture value if the unit went away.
pub(super) fn place_transform<H: CuHost + ?Sized>(
    h: &mut H,
    unit: u64,
    m: &[[f32; 4]; 4],
    update: bool,
    sim_world: &mut crate::World,
) -> [[f32; 4]; 4] {
    move_to(h, unit, m[0][3], m[1][3], update, sim_world);
    if h.pm_set_location(crate::ids::UnitHandle::from_u64(unit), m, sim_world) {
        *m
    } else {
        [[0.; 4]; 4]
    }
}

/// `SetScaledModel(model)`: the model, scaled by the class's tile size.
pub fn set_scaled_model<H: CuHost + ?Sized>(h: &mut H, unit: u64, model: u64, sim_world: &mut crate::World) {
    h.set_scaled_model(crate::ids::UnitHandle::from_u64(unit), model, sim_world);
}

/// `EEComplexUnit::Create()`: a pool unit reset to its defaults.
pub fn create<H: CuHost + ?Sized>(h: &mut H, sim_world: &mut crate::World) -> u64 {
    #[cfg(not(test))]
    {
        crate::ids::UnitHandle::opt_u64(super::cu_life::UnitReset::Create.allocate(h.world_owner(), sim_world))
    }
    #[cfg(test)]
    {
        let unit = crate::units::eu_more::allocate_unit(true, sim_world);
        h.reset_rts(crate::ids::UnitHandle::from_u64(unit), sim_world);
        h.reset_unit(crate::ids::UnitHandle::from_u64(unit), sim_world);
        h.reset_complex(crate::ids::UnitHandle::from_u64(unit), sim_world);
        unit
    }
}

/// Initialize only after publishing the new unit to its arena.
fn create_init(unit: u64, init: impl FnOnce(u64)) -> u64 {
    init(unit);
    unit
}

/// `IsInReach(target)`: the combat reach inside a host-read scope; the outermost read is recorded with the weapon
/// tag point before and after.
pub(crate) fn is_in_reach<H: CuHost + ?Sized>(
    scope: CaptureScope,
    h: &mut H,
    unit: u64,
    target: u64,
    sim_world: &mut crate::World,
) -> bool {
    #[cfg(not(test))]
    {
        crate::combat::cg_query::cgq_in_reach(
            h.world_owner(),
            crate::ids::UnitHandle::from_u64(unit),
            crate::ids::UnitHandle::from_u64(target),
            scope,
            sim_world,
        )
    }
    #[cfg(test)]
    {
        let tag_before =
            h.read_record(crate::ids::UnitHandle::from_u64(unit), super::cu_records::Query::WeaponTag, sim_world);
        let reach =
            h.in_reach(crate::ids::UnitHandle::from_u64(unit), crate::ids::UnitHandle::from_u64(target), sim_world);
        if !scope.query {
            h.capture_in_reach(
                crate::ids::UnitHandle::from_u64(unit),
                crate::ids::UnitHandle::from_u64(target),
                (reach, tag_before),
                sim_world,
            );
        }
        reach
    }
}

/// `SetOwner(owner)`: a different owner replaces the old one (dereferenced) and is referenced.
pub fn set_owner<H: CuHost + ?Sized>(h: &mut H, unit: u64, owner: u64, sim_world: &mut crate::World) {
    super::cu_world::set_link(
        h,
        crate::ids::UnitHandle::from_u64(unit),
        crate::ids::UnitHandle::from_u64(owner),
        LinkedUnit::Owner,
        Link::Owner,
        sim_world,
    );
}

/// `ClearHolder()`: the holder dereferenced and forgotten.
pub fn clear_holder<H: CuHost + ?Sized>(h: &mut H, unit: u64, sim_world: &mut crate::World) {
    super::cu_body::release_links(
        h,
        crate::ids::UnitHandle::from_u64(unit),
        &[super::cu_body::LinkSlot::Holder],
        sim_world,
    );
}

/// `HasEffect(kind)`: whether an area effect of a kind acts on the unit (`GetEffect` into a dummy).
pub fn has_effect<H: CuHost + ?Sized>(h: &mut H, unit: u64, kind: i64, sim_world: &mut crate::World) -> bool {
    crate::units::cu_world::get_effect(h, crate::ids::UnitHandle::from_u64(unit), kind, sim_world).is_some()
}

/// `ClearGarrison()`.
pub fn clear_garrison(fields: &mut EeUnitsComplexUnitFields) {
    fields.mGarrisonPopulation = 0;
    fields.mGarrisonCount = 0;
}

/// `ClearCollisionState()`: the state, the collision tile (off the map) and the resolution count.
pub fn clear_collision_state(fields: &mut EeUnitsComplexUnitFields) {
    fields.mCollisionState = 0;
    fields.mCollisionTile.mX = -10000;
    fields.mCollisionTile.mY = fields.mCollisionTile.mX;
    fields.mCollisionResolutionCount = 0.0;
}

/// `DistanceSquaredTo(unit)`: between two locations' x and y (the original's order: dy first, dx squared first).
pub fn distance_squared(from: [f32; 2], to: [f32; 2]) -> f32 {
    let dy = from[1] - to[1];
    let dx = from[0] - to[0];
    dx * dx + dy * dy
}

/// `DistanceSquaredToTileXY(tile x, tile y)`: from a location to a tile's corner (dx first, dy squared first).
pub fn distance_squared_to_tile(from: [f32; 2], tile_x: i32, tile_y: i32) -> f32 {
    let dx = from[0] - tile_x as f32;
    let dy = from[1] - tile_y as f32;
    dy * dy + dx * dx
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::cu_body::game::Game;
    /// Allocate a complex unit according to the pool debugging setting.
    pub fn create_unit(owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> u64 {
        create(&mut Game::for_owner(owner), sim_world)
    }

    /// `EEComplexUnit::SetTransformation(transformation, update tiles)`: the unit moved to the transformation's x and
    /// y (its row-major matrix's translation), then its model's transformation.
    pub fn set_transformation_of(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        m: &[[f32; 4]; 4],
        update_tiles: bool,
        sim_world: &mut crate::World,
    ) {
        set_transformation(&mut Game::for_owner(owner), unit, m, update_tiles, sim_world);
    }

    /// `EEComplexUnit::SetLocation(point, update tiles)`: the unit moved, then its model's 3D location.
    pub fn cu_set_location(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        x: f32,
        y: f32,
        z: f32,
        update_tiles: bool,
        sim_world: &mut crate::World,
    ) {
        set_location(&mut Game::for_owner(owner), unit, [x, y, z], update_tiles, sim_world);
    }

    /// `EEComplexUnit::Create(class, transformation, player, goal queue count)`: the new unit.
    pub fn cu_create_init(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<crate::ids::UnitClassHandle>,
        transformation: &[[f32; 4]; 4],
        player: u64,
        goal_queues: u32,
        sim_world: &mut crate::World,
    ) -> u64 {
        create_init(
            crate::ids::UnitHandle::opt_u64(crate::units::cu_life::UnitReset::Construct.allocate(owner, sim_world)),
            |unit| {
                crate::units::cu_life::init(
                    &mut Game::for_owner(owner),
                    crate::ids::UnitHandle::from_u64(unit),
                    class,
                    *transformation,
                    crate::ids::PlayerHandle::from_u64(player),
                    i64::from(goal_queues),
                    sim_world,
                );
            },
        )
    }

    /// `EEComplexUnit::DistanceSquaredTo`: between two transformations' positions (row-major 4 x 4: x and y are
    /// rows 0 and 1 of the last column).
    pub fn cu_distance_squared(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> f32 {
        distance_squared([a[0][3], a[1][3]], [b[0][3], b[1][3]])
    }

    /// `EEComplexUnit::DistanceSquaredToTileXY`: from a transformation's position to a tile.
    pub fn cu_distance_squared_to_tile(a: &[[f32; 4]; 4], tile_x: i32, tile_y: i32) -> f32 {
        distance_squared_to_tile([a[0][3], a[1][3]], tile_x, tile_y)
    }
}

#[cfg(test)]
mod tests {
    use crate::units::cu_records::{Link, LinkedUnit, Query, Trace};

    use super::*;

    #[derive(Default)]
    struct Rec {
        templates: Vec<usize>,
        log: Vec<(Trace, u64, u64, i64, i64, [f32; 3])>,
        answers: Vec<(Trace, i64)>,
    }

    impl CuHost for Rec {
        fn affecting_graphic(
            &mut self,
            _unit: Option<crate::ids::UnitHandle>,
            kind: i64,
            _sim_world: &mut crate::World,
        ) -> Option<usize> {
            crate::units::cu_world::matching_graphic(
                (1..=2).filter_map(crate::ids::AreaEffectHandle::from_raw),
                kind,
                |effect| {
                    self.templates.push(effect.raw());
                    (5, None)
                },
            )
        }

        fn record(
            &mut self,
            op: Trace,
            unit: Option<crate::ids::UnitHandle>,
            a: u64,
            b: i64,
            c: i64,
            f: &mut [f32; 4],
            _sim_world: &crate::World,
        ) -> i64 {
            self.log.push((op, crate::ids::UnitHandle::opt_u64(unit), a, b, c, [f[0], f[1], f[2]]));
            self.answers.iter().find(|e| e.0 == op).map_or(0, |e| e.1)
        }
    }

    fn ops(r: &Rec) -> Vec<Trace> {
        r.log.iter().map(|e| e.0).collect()
    }

    #[test]
    fn the_location_setters_move_the_unit_before_its_model() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec::default();
        set_location_xy(&mut r, 1, 2.5, 3.5, true, sim_world);
        assert_eq!(
            r.log,
            [(Trace::MoveToLocation, 1, 0, 1, 0, [2.5, 3.5, 0.0]), (Trace::SetModelXY, 1, 0, 0, 0, [2.5, 3.5, 0.0])]
        );
        let mut r = Rec::default();
        set_location(&mut r, 1, [4.0, 5.0, 6.0], false, sim_world);
        assert_eq!(
            r.log,
            [(Trace::MoveToLocation, 1, 0, 0, 0, [4.0, 5.0, 0.0]), (Trace::SetModelXYZ, 1, 0, 0, 0, [4.0, 5.0, 6.0])]
        );
        let mut r = Rec::default();
        let mut matrix = [[0.0; 4]; 4];
        matrix[0][3] = 7.0;
        matrix[1][3] = 8.0;
        assert_eq!(place_transform(&mut r, 1, &matrix, true, sim_world), matrix);
        assert_eq!(
            r.log,
            [
                (Trace::MoveToLocation, 1, 0, 1, 0, [7.0, 8.0, 0.0]),
                (Trace::TPmSetLocation, 1, 0, 0, 0, [7.0, 8.0, 0.0])
            ]
        );
        let mut r = Rec::default();
        set_scaled_model(&mut r, 1, 0x80, sim_world);
        assert_eq!(ops(&r), [Trace::SetPlacedModel, Trace::SetTileScale]);
        assert_eq!(r.log[0].2, 0x80);
    }

    #[test]
    fn the_pool_bodies_in_the_originals_order() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec::default();
        crate::units::rec::with_units_mut(|arena| arena.configure_diagnostics(true, false));
        let heap = create(&mut r, sim_world);
        crate::units::rec::with_units_mut(|arena| arena.configure_diagnostics(false, false));
        assert_eq!(ops(&r), [Trace::ResetRts, Trace::ResetUnit, Trace::ResetComplex]);
        assert!(r.log.iter().all(|e| e.1 == heap));
        let mut observed = None;
        let args = (0x90, 0x91, 0x92, 3);
        let pool = create_init(crate::units::eu_more::allocate_unit(true, sim_world), |unit| {
            assert!(crate::units::rec::with_unit(unit, |_| ()).is_some());
            observed = Some((unit, args));
        });
        assert_eq!(observed, Some((pool, args)));
        crate::units::rec::with_units_mut(|arena| {
            for (handle, pooled) in [(heap, false), (pool, true)] {
                let entry = arena.remove_by_handle(handle).unwrap();
                assert_eq!(entry.pooled, pooled);
                assert!(entry.unit.is_complex_alloc());
                assert!(entry.unit.waypoints.is_some());
                assert_eq!(entry.unit.rts.mUnitID, u32::MAX);
                assert_eq!((entry.unit.rts.mTileX, entry.unit.rts.mTileY), (-10000, -10000));
                assert!(entry.unit.rts.mIsNodeFreed);
            }
        });
    }

    #[test]
    fn the_reach_is_recorded_only_by_the_outermost_read() {
        let sim_world = &mut crate::World::new();
        let mut r =
            Rec { answers: vec![(Trace::Read(Query::WeaponTag), 3), (Trace::InReach, 1)], ..Default::default() };
        assert!(is_in_reach(CaptureScope::default(), &mut r, 1, 9, sim_world));
        assert_eq!(ops(&r), [Trace::Read(Query::WeaponTag), Trace::InReach, Trace::TCaptureInReach,]);
        assert_eq!(r.log[2], (Trace::TCaptureInReach, 1, 9, 1, 3, [0.0; 3]));
        let mut r = Rec::default();
        assert!(!is_in_reach(CaptureScope::default().in_query(), &mut r, 1, 9, sim_world));
        assert_eq!(ops(&r), [Trace::Read(Query::WeaponTag), Trace::InReach]);
    }

    #[test]
    fn the_owner_and_the_holder_are_released_before_they_change() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec { answers: vec![(Trace::Linked(LinkedUnit::Owner), 0x30)], ..Default::default() };
        set_owner(&mut r, 1, 0x40, sim_world);
        assert_eq!(
            r.log.iter().map(|e| (e.0, e.2)).collect::<Vec<_>>(),
            [
                (Trace::Linked(LinkedUnit::Owner), 0),
                (Trace::Dereference, 0x30),
                (Trace::Link(Link::Owner), 0x40),
                (Trace::ReferenceOther, 0x40)
            ]
        );
        let mut r = Rec { answers: vec![(Trace::Linked(LinkedUnit::Owner), 0x40)], ..Default::default() };
        set_owner(&mut r, 1, 0x40, sim_world);
        assert_eq!(ops(&r), [Trace::Linked(LinkedUnit::Owner)]);
        let mut r = Rec::default();
        set_owner(&mut r, 1, 0x40, sim_world);
        assert_eq!(ops(&r), [Trace::Linked(LinkedUnit::Owner), Trace::Link(Link::Owner), Trace::ReferenceOther]);
        let mut r = Rec { answers: vec![(Trace::Linked(LinkedUnit::Holder), 0x50)], ..Default::default() };
        clear_holder(&mut r, 1, sim_world);
        assert_eq!(ops(&r), [Trace::Linked(LinkedUnit::Holder), Trace::Dereference, Trace::Link(Link::Holder)]);
        assert_eq!(r.log[1].2, 0x50);
        let mut r = Rec::default();
        clear_holder(&mut r, 1, sim_world);
        assert_eq!(ops(&r), [Trace::Linked(LinkedUnit::Holder), Trace::Link(Link::Holder)]);
        let mut r = Rec::default();
        assert!(has_effect(&mut r, 1, 5, sim_world) && !has_effect(&mut r, 1, 6, sim_world));
        assert_eq!(r.templates, [1, 1, 2]);
    }

    #[test]
    fn the_record_bodies_and_the_distances() {
        let mut f = EeUnitsComplexUnitFields { mGarrisonCount: 3, mGarrisonPopulation: 4, ..Default::default() };
        clear_garrison(&mut f);
        assert_eq!((f.mGarrisonCount, f.mGarrisonPopulation), (0, 0));
        f.mCollisionState = 2;
        f.mCollisionResolutionCount = 1.5;
        clear_collision_state(&mut f);
        assert_eq!((f.mCollisionState, f.mCollisionTile.mX, f.mCollisionTile.mY), (0, -10000, -10000));
        assert_eq!(f.mCollisionResolutionCount, 0.0);
        assert_eq!(distance_squared([1.0, 2.0], [4.0, 6.0]), 25.0);
        assert_eq!(distance_squared_to_tile([1.5, 2.0], 4, 6), 22.25);
    }
}
