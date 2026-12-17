//! Two of EEWheel.cpp's unit helpers (the units' lane, round 5): a flying unit's landing point
//! (`EEFindLandingPoint`: a target the unit can't reach is replaced with its position when that is reachable, else
//! with a reachable spot up to 9 tiles away, halved toward the target to within half a tile; the unit's position when
//! none is found; the reach test is the continent manager's `CanGetTo`, the AI lane's C++ through the unit utilities'
//! host) and a fleeing unit's point ahead (`EEGetRandomPointAhead`: 4..12 tiles from the unit along its
//! goal-to-unit heading, +-20 degrees, on its land continent, up to 13 tries).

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

/// What `EEGetRandomPointAhead` asks of the world, in the original's order.
pub trait AheadWorld {
    /// `EEHeadingBetween(from, to)` then `EEJitterHeading(heading, -20, 20)` (the unit utilities', noted)
    fn heading(&mut self, from: [f32; 3], to: [f32; 3]) -> f32;
    /// `gContinentManager.GetContinent(tile, kAIPathLandMass)`
    fn land_mass(&mut self, tile: AheadTile) -> Option<u16>;
    /// `gPhysics->GetRandom(4.0f, 12.0f)`
    fn radius(&mut self) -> f32;
}

/// `kAIPathLandMass`
pub const LAND_MASS: i32 = 2;

/// `EEGetRandomPointAhead(unit, outPoint)`: the unit's goal location (None: no goal), position and tile -> whether
/// found and the point (its position when not; the zero point without a goal).
pub fn point_ahead(
    w: &mut dyn AheadWorld,
    goal: Option<[f32; 3]>,
    position: [f32; 3],
    tile: (i32, i32),
) -> (bool, [f32; 2]) {
    let Some(goal) = goal else { return (false, [0.0, 0.0]) };
    let angle = w.heading(goal, position);
    let continent = w.land_mass(AheadTile::Origin(tile.0, tile.1)).expect("the origin tile");
    let mut out = [0.0f32; 2];
    for _ in 0..13 {
        let radius = w.radius();
        out[0] = um_cos(angle) * radius + position[0];
        out[1] = um_cos(1.570_796_4 - angle) * radius + position[1];
        let (x, y) = (out[0] as i32, out[1] as i32);
        if w.land_mass(AheadTile::Candidate(x, y)) == Some(continent) {
            return (true, out);
        }
    }
    (false, [position[0], position[1]])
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
        find_landing_point(
            &mut |x, y| crate::astar::cm_unit::ReachCheck::in_world(self.world, unit, (x, y)),
            [x, y],
            target,
        );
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

#[cfg(not(test))]
struct Ahead<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    shared: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
}

#[cfg(not(test))]
impl AheadWorld for Ahead<'_> {
    fn heading(&mut self, from: [f32; 3], to: [f32; 3]) -> f32 {
        use crate::units::uu_ffi::{ee_units_uu_jitter_heading, heading_between};
        ee_units_uu_jitter_heading(&self.shared, heading_between(&self.shared.recording, from, to), -20.0, 20.0)
    }
    fn land_mass(&mut self, tile: AheadTile) -> Option<u16> {
        super::uu_cases::read_records_in(self.owner, |view| tile.read(view.0))
    }
    fn radius(&mut self) -> f32 {
        self.shared.random.generate() * 8.0 + 4.0
    }
}

/// `EEGetRandomPointAhead(unit, outPoint)` in `owner` -> found.
#[cfg(not(test))]
pub fn random_point_ahead_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, out: &mut [f32; 2]) -> bool {
    let (goal, position, tile, shared) = crate::units::unit_geom::geometry_for(owner, unit, |world, u| {
        let handle = u.goal_handle();
        let goal = (handle != 0).then(|| {
            super::goal_obj::GoalRecord::in_world(world, handle)
                .prepare(handle, super::rust_goal::GoalAction::Location)
                .2
        });
        let (x, y) = u.tile_xy();
        Some((goal, crate::units::unit_geom::position(u), (x as i32, y as i32), world.shared.clone()))
    })
    .expect("a live unit");
    let location = goal.map(|call| call.location_for_owner(owner));
    let (found, p) =
        point_ahead(&mut Ahead { owner, shared }, location, if location.is_some() { position } else { [0.0; 3] }, tile);
    *out = p;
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
        heading: f32,
        radii: Vec<f32>,
        land: Vec<((i32, i32), u16)>,
        asked: Vec<(i32, i32)>,
    }

    impl AheadWorld for Ahead {
        fn heading(&mut self, _from: [f32; 3], _to: [f32; 3]) -> f32 {
            self.heading
        }
        fn land_mass(&mut self, tile: AheadTile) -> Option<u16> {
            tile.resolve(64, 64, |x, y| {
                self.asked.push((x, y));
                self.land.iter().find(|l| l.0 == (x, y)).map_or(0, |l| l.1)
            })
        }
        fn radius(&mut self) -> f32 {
            self.radii.remove(0)
        }
    }

    #[test]
    fn off_map_candidates_never_match_a_zero_land_mass() {
        let mut w = Ahead { heading: 0.0, radii: vec![5.0, 4.0], land: vec![], asked: vec![] };
        let (found, p) = point_ahead(&mut w, Some([0.0; 3]), [59.0, 1.5, 0.0], (59, 1));
        assert!(found);
        assert_eq!(p[0], 63.0);
        assert_eq!(w.asked, [(59, 1), (63, 1)]);
        assert_eq!(AheadTile::Candidate(-1, 0).resolve(64, 64, |_, _| panic!("off map")), None);
    }

    #[test]
    fn the_point_ahead_is_on_the_units_land() {
        // heading 0: along x; the unit at (10, 10) on land 3; the first try lands on land 4, the second on 3
        let mut w = Ahead {
            heading: 0.0,
            radii: vec![5.0, 8.0],
            land: vec![((10, 10), 3), ((15, 10), 4), ((18, 10), 3)],
            asked: Vec::new(),
        };
        let (found, p) = point_ahead(&mut w, Some([0.0; 3]), [10.5, 10.5, 0.0], (10, 10));
        assert!(found);
        assert_eq!(p[0], um_cos(0.0) * 8.0 + 10.5);
        assert_eq!(w.asked, vec![(10, 10), (15, 10), (18, 10)]);
    }

    #[test]
    fn no_goal_and_no_land_give_the_fallbacks() {
        let mut w = Ahead { heading: 0.0, radii: vec![], land: vec![], asked: Vec::new() };
        assert_eq!(point_ahead(&mut w, None, [3.0, 4.0, 0.0], (3, 4)), (false, [0.0, 0.0]));
        let mut w = Ahead { heading: 0.0, radii: vec![100.0; 13], land: vec![((3, 4), 1)], asked: Vec::new() };
        assert_eq!(point_ahead(&mut w, Some([0.0; 3]), [3.0, 4.0, 0.0], (3, 4)), (false, [3.0, 4.0]));
        assert_eq!(w.asked.len(), 1, "off the map: no land asked");
    }

    #[test]
    fn no_spot_leaves_the_position() {
        let mut t = [8.0, 5.0, 1.0];
        find_landing_point(&mut |_, _| false, [4.5, 5.0], &mut t);
        assert_eq!(t, [4.5, 5.0, 1.0]);
    }
}
