//! Where a herd goes: the chase, the hunt, and the ground it grazes.

use super::*;

impl<'h, H: HerdHost + ?Sized> Herd<'h, H> {
    /// `Chase`: on a water continent, a random moving ship when the target is lost; the herd circles it or heads for
    /// one of its next waypoints. Whether there is a live moving target.
    pub fn chase(&mut self, sim_world: &mut crate::World) -> bool
    where
        H: HerdTickHost,
    {
        if let Targets::Ships(targets) = self.h.targets(TargetQuery::Ships(ShipSearch::Chase), self.f, sim_world) {
            self.f.target = NO_UNIT;
            if !targets.is_empty() {
                let i = self.h.random_long(0, (targets.len() as i32).wrapping_sub(1), sim_world);
                let t = targets[i as usize];
                let handle = self.h.unit(Some(t), sim_world).handle;
                self.f().target = handle;
                self.h.reference(t, sim_world);
                let u = self.h.unit(Some(t), sim_world);
                self.f().center = u.tile;
            }
        }
        if self.target_moving(sim_world) {
            let plan = Formation::Chase { target_id: self.f.target };
            let (mut units, slots) = self.h.formation(plan, &self.f.lists.units, sim_world);
            while let Some(&u) = units.last() {
                let info = self.h.unit(u, sim_world);
                if info.tile.on_map() && !info.disabled {
                    let mut heading = 0.0;
                    let mut face = false;
                    let location;
                    let target = self.target(sim_world).handle;
                    if self.h.distance_squared(u, target, sim_world) > 9.0 && !slots.is_empty() {
                        let i = self.h.random_long(0, (slots.len() as i32).wrapping_sub(1), sim_world) as usize;
                        location = slots[i].position;
                        face = true;
                        heading = slots[i].heading;
                    } else {
                        let waypoint = self.h.random_long(1, 7, sim_world);
                        // An out-of-range draw reads the zero location. Look up
                        // the waypoint after the draw from the retained ship.
                        location = self.h.waypoint(target, waypoint as usize, sim_world);
                    }
                    self.h.goal_move(u, location, MoveGoal { forced: true, face, heading, keep: false }, sim_world);
                }
                units.pop();
            }
            true
        } else {
            self.release_target(sim_world);
            false
        }
    }

    /// `MoveTo`: every animal walks through all the slots of a ring of `radius` round the tile (on the herd's
    /// continent). Whether any animal was ordered.
    pub fn move_to(&mut self, x: i32, y: i32, radius: u32, sim_world: &mut crate::World) -> bool
    where
        H: HerdTickHost,
    {
        let mut result = false;
        let plan = Formation::MoveTo { tile: [x, y], continent: self.f.continent, radius: radius as f32 };
        let (mut units, slots) = self.h.formation(plan, &self.f.lists.units, sim_world);
        while let Some(&u) = units.last() {
            let info = self.h.unit(u, sim_world);
            if info.tile.on_map() && !info.disabled {
                result = true;
                for slot in slots.iter().rev() {
                    self.h.goal_move(
                        u,
                        slot.position,
                        MoveGoal { forced: false, face: true, heading: slot.heading, keep: true },
                        sim_world,
                    );
                }
            }
            units.pop();
        }
        result
    }

    /// `Hunt`: on a water continent, a random fishing boat to circle. Whether the herd was ordered.
    pub fn hunt(&mut self, sim_world: &mut crate::World) -> bool
    where
        H: HerdTickHost,
    {
        let Targets::Ships(units) = self.h.targets(TargetQuery::Ships(ShipSearch::Hunt), self.f, sim_world) else {
            return false;
        };
        self.f.target = NO_UNIT;
        if units.is_empty() {
            return false;
        }
        let i = self.h.random_long(0, (units.len() as i32).wrapping_sub(1), sim_world);
        let t = units[i as usize];
        let info = self.h.unit(Some(t), sim_world);
        self.f().target = info.handle;
        self.h.reference(t, sim_world);
        let info = self.h.unit(Some(t), sim_world);
        self.f().center = info.tile;
        let radius = self.h.random_long(2, 5, sim_world);
        self.move_to(info.tile.x, info.tile.y, radius as u32, sim_world)
    }
}

impl<'h, H: HerdHost + ?Sized> Herd<'h, H> {
    pub(super) fn finish_area(&mut self, bounds: EeHerdRect, sim_world: &mut crate::World) {
        let (loading, _) = self.h.flags();
        if loading && self.lists().loaded_tiles.is_some() {
            return;
        }
        let b = self.f().bounds2;
        let big = b.right.wrapping_sub(b.left) > 4 || b.bottom.wrapping_sub(b.top) > 4;
        if !(loading && big) {
            self.f().bounds2 = bounds;
            let a = self.animal();
            let margin = self.h.random_long(
                a.max_territory_margin.wrapping_sub(a.min_territory_margin) / 2,
                a.max_territory_margin,
                sim_world,
            );
            let b = self.f().bounds2;
            let y = b.top.wrapping_sub(margin).max(0);
            let x = b.left.wrapping_sub(margin).max(0);
            self.f().bounds2.extend(x, y);
            let b = self.f().bounds2;
            self.f().bounds2.extend(b.right.wrapping_add(margin), b.bottom.wrapping_add(margin));
        }
        self.pick_leader(sim_world);
    }

    /// Try the supplied sample before drawing another. A failed search
    /// still passes the final tile through the live continent check.
    pub(super) fn graze_tile(
        &mut self,
        unit: UnitHandle,
        area: Option<AreaRef>,
        mut tile: EeHerdPoint,
        sim_world: &mut crate::World,
    ) -> EeHerdPoint
    where
        H: HerdTickHost,
    {
        let mut found = false;
        if let Some(area) = area {
            for attempt in 0..15 {
                if attempt != 0 {
                    tile = self.h.area_point(area, sim_world);
                }
                if self.stand(unit, tile.x, tile.y, sim_world) {
                    found = true;
                    break;
                }
            }
        }
        let mut j = 0;
        while j < 15 && !found {
            tile = self.random_tile(sim_world);
            found = self.stand(unit, tile.x, tile.y, sim_world);
            j += 1;
        }
        tile
    }

    pub(super) fn graze(
        &mut self,
        walk: &GrazingWalk,
        unit: UnitHandle,
        mut tile: EeHerdPoint,
        side: i32,
        sim_world: &mut crate::World,
    ) {
        let time = walk.time;
        let mut tried = Vec::new();
        let mut location = Ge3DPoint::default();
        location.x = tile.x as f32 + self.random_float(HEIGHT_EPSILON, 0.99, sim_world);
        location.y = tile.y as f32 + self.random_float(HEIGHT_EPSILON, 0.99, sim_world);
        let a = self.animal();
        let moved = self.h.goal_move(
            Some(unit),
            location,
            MoveGoal { forced: !a.is_predator, face: false, heading: 0.0, keep: false },
            sim_world,
        );
        let r = self.h.random_long(a.min_graze_time, a.max_graze_time, sim_world);
        self.h.set_graze(GrazeTimers::Set { units: &[Some(unit)], time: (r as u32).wrapping_add(time) }, sim_world);
        let held = if moved { self.h.unit(Some(unit), sim_world).held } else { 0 };
        if held == 0 {
            return;
        }
        let start = tile;
        let top = start.y.wrapping_sub(1).max(0);
        let left = start.x.wrapping_sub(1).max(0);
        let limit = side.wrapping_sub(1);
        let right = start.x.wrapping_add(1).min(limit);
        let bottom = start.y.wrapping_add(1).min(limit);
        for k in (0..held).rev() {
            let child = self.h.held(unit, k as usize, sim_world);
            let young = child.map(|(young, _)| young);
            tile = start;
            if let Some((young, _)) = child.filter(|&(_, growth)| growth > 0.79) {
                let mut found = false;
                let mut other = EeHerdPoint::default();
                let mut m = 0;
                while !found && m < 5 {
                    other.x = self.h.random_long(0, right.wrapping_sub(left), sim_world).wrapping_add(left);
                    other.y = self.h.random_long(0, bottom.wrapping_sub(top), sim_world).wrapping_add(top);
                    if !tried.contains(&other) {
                        found = self.stand(young, other.x, other.y, sim_world);
                    }
                    m += 1;
                }
                if found {
                    tried.push(other);
                    tile = other;
                }
            }
            location.x = tile.x as f32 + self.random_float(HEIGHT_EPSILON, 0.99, sim_world);
            location.y = tile.y as f32 + self.random_float(HEIGHT_EPSILON, 0.99, sim_world);
            self.h.goal_move(
                young,
                location,
                MoveGoal { forced: !a.is_predator, face: false, heading: 0.0, keep: false },
                sim_world,
            );
            let r = self.h.random_long(a.min_graze_time, a.max_graze_time, sim_world);
            self.h.set_graze(GrazeTimers::Set { units: &[young], time: (r as u32).wrapping_add(time) }, sim_world);
        }
    }

    /// `GetRandomTile`: a random tile of the territory.
    fn random_tile(&mut self, sim_world: &mut crate::World) -> EeHerdPoint {
        let b = self.f().bounds2;
        let x = self.h.random_long(0, b.right.wrapping_sub(b.left), sim_world);
        let px = b.left.wrapping_add(x);
        let b = self.f().bounds2;
        let y = self.h.random_long(0, b.bottom.wrapping_sub(b.top), sim_world);
        EeHerdPoint::new(px, b.top.wrapping_add(y))
    }

    /// `FollowNearestHerd`: the herd surrounds the animal nearest its leader in the nearest other herd of another,
    /// harmless animal on its continent. Whether the herd has a target.
    pub(super) fn follow_nearest_herd(&mut self, sim_world: &mut crate::World) -> bool
    where
        H: HerdTickHost,
    {
        let Targets::Prey(target) = self.h.targets(TargetQuery::Prey, self.f, sim_world) else { return false };
        self.f.target = NO_UNIT;
        if let Some(target) = target {
            self.surround(target, sim_world);
        }
        self.target(sim_world).handle.is_some()
    }
}
