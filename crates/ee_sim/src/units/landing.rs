//! Two of EEWheel.cpp's unit helpers (the units' lane, round 5): a flying unit's landing point
//! (`EEFindLandingPoint`: a target the unit can't reach is replaced with its position when that is reachable, else
//! with a reachable spot up to 9 tiles away, halved toward the target to within half a tile; the unit's position when
//! none is found; the reach test is the continent manager's `CanGetTo`, the AI lane's C++ through the unit utilities'
//! host) and a fleeing unit's point ahead (`EEGetRandomPointAhead`: 4..12 tiles from the unit along its
//! goal-to-unit heading, +-20 degrees, on its land continent, up to 13 tries).

use crate::world::game_hooks::{GameWorld, PendingDraw};
use ee_base::math::um::{floor as um_floor, um_cos};

/// `EEFindLandingPoint(unit, ioTarget)` from the unit's location `at`; `can` is `CanGetTo(unit, x, y)`.
pub fn find_landing_point(can: &mut dyn FnMut(i32, i32) -> bool, at: [f32; 2], target: &mut [f32; 3]) {
    // (the casts are the C++'s (long) truncations; the candidates' are UMFloor)
    if can(target[0] as i32, target[1] as i32) {
        return;
    }
    fallback_landing(can, at, target)
}

/// Keep the location from the first reach check. Every fallback query runs
/// after the previous check has published its note.
fn fallback_landing(can: &mut dyn FnMut(i32, i32) -> bool, at: [f32; 2], target: &mut [f32; 3]) {
    let (mut x, mut y) = (at[0], at[1]);
    let (mut tx, mut ty) = (target[0], target[1]);
    let mut found = false;
    if !can(um_floor(x), um_floor(y)) {
        let mut radius = 1.0f32;
        while radius < 10.0 && !found {
            'around: for dx in -1i32..=1 {
                for dy in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let cy = dy as f32 * radius + y;
                    let cx = dx as f32 * radius + x;
                    if !can(um_floor(cx), um_floor(cy)) {
                        continue;
                    }
                    found = true;
                    x = cx;
                    y = cy;
                    break 'around;
                }
            }
            radius += 1.0;
        }
        if found {
            while !(abs(ty - y) < 0.5 && abs(tx - x) < 0.5) {
                let mx = (tx + x) * 0.5;
                let my = (ty + y) * 0.5;
                if can(mx as i32, my as i32) {
                    x = mx;
                    y = my;
                } else {
                    tx = mx;
                    ty = my;
                }
            }
        }
    }
    target[0] = x;
    target[1] = y;
}

/// The original tile is queried unconditionally. Candidates are tested
/// against the same continent grid that supplies their land mass.
#[derive(Clone, Copy)]
pub enum AheadTile {
    Origin(i32, i32),
    Candidate(i32, i32),
}

impl AheadTile {
    pub(crate) fn read(self, world: &crate::World) -> Option<u16> {
        let grid = crate::astar::cm_unit::RegionGrid::in_world(world).expect("the continent manager's record");
        let (width, height) = grid.dimensions();
        self.resolve(width, height, |x, y| grid.region((x, y), LAND_MASS))
    }

    fn resolve(self, width: u32, height: u32, land: impl FnOnce(i32, i32) -> u16) -> Option<u16> {
        match self {
            Self::Origin(x, y) => Some(land(x, y)),
            Self::Candidate(x, y) if (x as u32) < width && (y as u32) < height => Some(land(x, y)),
            Self::Candidate(..) => None,
        }
    }
}

/// `kAIPathLandMass`
pub const LAND_MASS: i32 = 2;

trait AheadWorld {
    fn land_mass(&mut self, tile: AheadTile) -> Option<u16>;
    fn radius(&mut self) -> Result<f32, PendingDraw>;
}

impl AheadWorld for crate::World {
    fn land_mass(&mut self, tile: AheadTile) -> Option<u16> {
        tile.read(self)
    }
    fn radius(&mut self) -> Result<f32, PendingDraw> {
        self.try_gameplay_draw().map(radius)
    }
}

fn radius(draw: f32) -> f32 {
    draw * 8.0 + 4.0
}

/// Keep the original continent across radius observations, but check each
/// candidate against the live grid after the draw.
struct Search {
    angle: f32,
    position: [f32; 3],
    origin: AheadTile,
    continent: Option<u16>,
    remaining: usize,
}

impl Search {
    fn new(angle: f32, position: [f32; 3], tile: (i32, i32)) -> Self {
        Self { angle, position, origin: AheadTile::Origin(tile.0, tile.1), continent: None, remaining: 13 }
    }

    fn advance(
        &mut self,
        world: &mut impl AheadWorld,
        mut resumed: Option<f32>,
    ) -> Result<(bool, [f32; 2]), PendingDraw> {
        let continent = *self.continent.get_or_insert_with(|| world.land_mass(self.origin).expect("the origin tile"));
        let [x, y, _] = self.position;
        while self.remaining != 0 {
            let distance = match resumed.take() {
                Some(distance) => distance,
                None => world.radius()?,
            };
            self.remaining -= 1;
            let point = [um_cos(self.angle) * distance + x, um_cos(1.570_796_4 - self.angle) * distance + y];
            if world.land_mass(AheadTile::Candidate(point[0] as i32, point[1] as i32)) == Some(continent) {
                return Ok((true, point));
            }
        }
        Ok((false, [x, y]))
    }

    fn run(mut self, owner: &dyn GameWorld) -> Option<(bool, [f32; 2])> {
        use std::ops::ControlFlow::Continue;
        let mut resumed: Option<crate::world::game_hooks::DeliveredDraw> = None;
        loop {
            let search = &mut self;
            let progress = owner.prepare_update(|world| {
                let distance = match resumed.take() {
                    Some(draw) => Some(radius(draw.resume(world)?)),
                    None => None,
                };
                Continue(move |world: &mut crate::World| Some(search.advance(world, distance)))
            })?;
            match progress {
                Ok(result) => return Some(result),
                Err(wait) => resumed = Some(wait.deliver(owner)?),
            }
        }
    }
}

/// `UMAbs`
fn abs(v: f32) -> f32 {
    if v < 0.0 {
        -v
    } else {
        v
    }
}

/// Keep the starting location while checking every fallback against this unit.
#[cfg(not(test))]
impl super::step::UnitStep<'_> {
    pub(super) fn landing_point(&mut self, target: &mut [f32; 3]) {
        let unit = self.handle;
        let [x, y, _] = crate::world::UnitView::from_world_handle(self.world, unit).expect("a live unit").location();
        find_landing_point(&mut |x, y| crate::astar::cm_unit::can_get_to_in(self.world, unit, (x, y)), [x, y], target);
    }
}

/// Re-read the retained goal and the dispatch class after the destination
/// callback. A new order on the aircraft must not replace that goal.
pub(super) enum Altitude {
    Cruise,
    Explore(u64),
}

impl Altitude {
    pub(super) fn apply(self, world: &crate::World, class: u64, target: &mut [f32; 3]) {
        if let Self::Explore(goal) = self {
            let kind = crate::unit_ids::EEUnitGoalKind::kGoalExplore as u8;
            if super::goal_obj::goal_kind_at_in(world, goal as usize) != kind {
                return;
            }
        }
        target[2] = world.unit_classes().by_handle(class).map_or(0., |c| c.fields.mCruiseAltitude);
    }

    #[cfg(not(test))]
    pub(super) fn land(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: u64,
        unit: u64,
        target: &mut [f32; 3],
    ) {
        super::step::UnitStep::for_owner(owner, unit, |mut step| {
            self.apply(step.world, class, target);
            step.landing_point(target);
        });
    }
}

/// Keep the heading and jitter UUTL records in order around the draw.
fn heading(
    owner: &dyn GameWorld,
    recording: &crate::app::capture::Recording,
    wait: PendingDraw,
    from: [f32; 3],
    to: [f32; 3],
) -> Option<f32> {
    use super::uu_note::{Note, Session};
    let angle = super::uu_note::heading_between(recording, from, to);
    let note = Note::for_session(48, Some(Session::borrowed(recording)));
    note.f(angle).f(-20.).f(20.);
    let angle = super::uu::jitter(owner, wait, angle, -20., 20.)?;
    note.f(angle);
    Some(angle)
}

/// Resolve the goal before drawing jitter. The callback may have replaced
/// this session, in which case its successor must not supply any draws.
pub fn random_point_ahead_in(owner: &dyn GameWorld, unit: u64, out: &mut [f32; 2]) -> bool {
    *out = [0.; 2];
    let Some((goal, position, tile, recording, wait)) =
        crate::units::unit_geom::geometry_for(owner, unit, |world, u| {
            let handle = u.goal_handle();
            if handle == 0 {
                return None;
            }
            let goal = super::goal_obj::GoalRecord::in_world(world, handle)
                .prepare(handle, super::rust_goal::GoalAction::Location)
                .2;
            let (x, y) = u.tile_xy();
            Some((
                goal,
                crate::units::unit_geom::position(u),
                (x as i32, y as i32),
                world.shared.recording.clone(),
                world.defer_gameplay_draw(),
            ))
        })
    else {
        return false;
    };
    let location = goal.point_for_owner(owner, [0.; 3]);
    let Some(angle) = heading(owner, &recording, wait, location, position) else { return false };
    let Some((found, point)) = Search::new(angle, position, tile).run(owner) else { return false };
    *out = point;
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reachable_target_stays() {
        let mut t = [5.5, 6.5, 2.0];
        find_landing_point(&mut |_, _| true, [0.0, 0.0], &mut t);
        assert_eq!(t, [5.5, 6.5, 2.0]);
    }

    #[test]
    fn a_reachable_position_becomes_the_target() {
        // only the unit's own tile (1, 1) is reachable
        let mut t = [9.0, 9.0, 3.0];
        find_landing_point(&mut |x, y| (x, y) == (1, 1), [1.25, 1.75], &mut t);
        assert_eq!(t, [1.25, 1.75, 3.0]);
    }

    #[test]
    fn a_spot_nearby_is_halved_toward_the_target() {
        // x < 4 is reachable: the unit (x 4.5) and the target (x 8) are not; the first spot is at x 3.5
        let reach = |x: i32, _y: i32| x < 4;
        let mut t = [8.0, 5.0, 0.0];
        let mut calls = Vec::new();
        find_landing_point(
            &mut |x, y| {
                calls.push((x, y));
                reach(x, y)
            },
            [4.5, 5.0],
            &mut t,
        );
        // the first candidate: (-1, -1) at radius 1, x 3.5
        assert_eq!(calls[2], (3, 4));
        assert!((t[0] - 3.5).abs() < 0.5 + 1e-6 && t[0] < 4.0, "{t:?}");
        assert_eq!(t[2], 0.0);
    }

    struct Ahead {
        radii: Vec<f32>,
        land: Vec<((i32, i32), u16)>,
        asked: Vec<(i32, i32)>,
    }

    impl AheadWorld for Ahead {
        fn land_mass(&mut self, tile: AheadTile) -> Option<u16> {
            tile.resolve(64, 64, |x, y| {
                self.asked.push((x, y));
                self.land.iter().find(|l| l.0 == (x, y)).map_or(0, |l| l.1)
            })
        }
        fn radius(&mut self) -> Result<f32, PendingDraw> {
            Ok(self.radii.remove(0))
        }
    }

    #[test]
    fn off_map_candidates_never_match_a_zero_land_mass() {
        let mut w = Ahead { radii: vec![5.0, 4.0], land: vec![], asked: vec![] };
        let (found, p) = Search::new(0., [59.0, 1.5, 0.0], (59, 1))
            .advance(&mut w, None)
            .unwrap_or_else(|_| panic!("unexpected draw observer"));
        assert!(found);
        assert_eq!(p[0], 63.0);
        assert_eq!(w.asked, [(59, 1), (63, 1)]);
        assert_eq!(AheadTile::Candidate(-1, 0).resolve(64, 64, |_, _| panic!("off map")), None);
    }

    #[test]
    fn the_point_ahead_is_on_the_units_land() {
        // heading 0: along x; the unit at (10, 10) on land 3; the first try lands on land 4, the second on 3
        let mut w =
            Ahead { radii: vec![5.0, 8.0], land: vec![((10, 10), 3), ((15, 10), 4), ((18, 10), 3)], asked: Vec::new() };
        let (found, p) = Search::new(0., [10.5, 10.5, 0.0], (10, 10))
            .advance(&mut w, None)
            .unwrap_or_else(|_| panic!("unexpected draw observer"));
        assert!(found);
        assert_eq!(p[0], um_cos(0.0) * 8.0 + 10.5);
        assert_eq!(w.asked, vec![(10, 10), (15, 10), (18, 10)]);
    }

    #[test]
    fn no_goal_and_no_land_give_the_fallbacks() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (_, handle) = world.units_mut().insert(unit, false);
        let seed = world.gameplay_seed();
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let mut point = [1., 1.];
        assert!(!random_point_ahead_in(&owner, handle, &mut point));
        assert_eq!(point, [0., 0.]);
        assert_eq!(owner.0.lock().unwrap().gameplay_seed(), seed);
        let mut w = Ahead { radii: vec![100.0; 13], land: vec![((3, 4), 1)], asked: Vec::new() };
        assert_eq!(
            Search::new(0., [3.0, 4.0, 0.0], (3, 4))
                .advance(&mut w, None)
                .unwrap_or_else(|_| panic!("unexpected draw observer")),
            (false, [3.0, 4.0])
        );
        assert_eq!(w.asked.len(), 1, "off the map: no land asked");
    }

    #[test]
    fn radius_observer_reseeds_the_retry_without_repeating_the_first_draw() {
        use std::sync::{Arc, Mutex};
        let mut world = crate::World::new();
        let grid = crate::astar::world_view::install_manager(&mut world);
        grid.width = 64;
        grid.height = 64;
        world.restore_gameplay_seed(8000);
        let random = world.shared.random.clone();
        let owner = Arc::new(crate::world::game_hooks::TestOwner(Mutex::new(world)));
        let observer = owner.clone();
        random.set_trace(Some(Arc::new(move |stream, _| {
            stream.set_trace(None);
            observer.0.try_lock().unwrap().restore_gameplay_seed(1);
        })));
        let mut expected = ee_base::random::URandom::new(1);
        let result = Search::new(0., [59., 1.5, 0.], (59, 1)).run(owner.as_ref()).unwrap();
        assert!(result.0);
        assert_eq!(result.1[0], 59. + radius(expected.generate()));
        assert_eq!(random.seed(), expected.seed);
    }

    #[test]
    fn no_spot_leaves_the_position() {
        let mut t = [8.0, 5.0, 1.0];
        find_landing_point(&mut |_, _| false, [4.5, 5.0], &mut t);
        assert_eq!(t, [4.5, 5.0, 1.0]);
    }
}
