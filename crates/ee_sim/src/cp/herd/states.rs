//! What a herd does in each of its states.

use super::*;

impl<'h, H: HerdHost + ?Sized> Herd<'h, H> {
    /// `Surround`: the herd on a ring round the target (the nearest animal to each slot, from the last); it becomes
    /// the target.
    pub(super) fn surround(&mut self, target: UnitHandle, sim_world: &mut crate::World)
    where
        H: HerdTickHost,
    {
        let (mut units, mut slots) = self.h.formation(Formation::Surround { target }, &self.f.lists.units, sim_world);
        while !units.is_empty() && !slots.is_empty() {
            let mut best = None;
            let mut best_index = 0usize;
            let mut best_distance = -1.0f32;
            let slot = *slots.last().unwrap();
            for i in (0..units.len()).rev() {
                let p = self.h.position(units[i], sim_world);
                let d = slot.position.distance_to_squared(p);
                if best_distance != -1.0 && !(d < best_distance) {
                    continue;
                }
                best = units[i];
                best_index = i;
                best_distance = d;
            }
            units.remove(best_index);
            self.h.goal_move(
                best,
                slot.position,
                MoveGoal { forced: false, face: true, heading: slot.heading, keep: false },
                sim_world,
            );
            slots.pop();
        }
        self.h.reference(target, sim_world);
        self.release_target(sim_world);
        let u = self.h.unit(Some(target), sim_world);
        self.f().target = u.handle;
        self.f().center = u.tile;
    }

    /// `UpdateSurrounding` (state 2): the herd follows the moving target and attacks once the follow timer runs out;
    /// it rests again when the target is gone.
    pub(super) fn update_surrounding(&mut self, time: u32, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        let t = self.target(sim_world);
        if let Some(target) = t.alive() {
            if t.tile != self.f().center {
                self.surround(target, sim_world);
            }
            if self.f().follow_time <= time {
                let t = self.target(sim_world);
                self.attack_all(t.handle, sim_world);
                self.f().state = 3;
            }
        } else {
            self.reset_graze_times(None, sim_world);
            self.f().state = 0;
        }
        2000
    }

    /// `UpdateChasing` (state 7).
    pub(super) fn update_chasing(&mut self, time: u32, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        let mut following = true;
        let t = self.target(sim_world);
        if t.alive().is_some() && self.f().chase_time > time {
            let tile = t.tile;
            if distance_squared_f(tile, self.f().center) > 9.0 {
                following = self.chase(sim_world);
                self.f().center = tile;
            }
        } else {
            following = false;
        }
        if following {
            return 1000;
        }
        self.reset_graze_times(None, sim_world);
        self.f().state = 0;
        let a = self.animal();
        let r = self.h.random_long(a.min_hunt_interval, a.max_hunt_interval, sim_world);
        self.f().chase_time = (r as u32).wrapping_add(time);
        1000
    }

    /// `UpdateHunting` (state 9).
    pub(super) fn update_hunting(&mut self, time: u32, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        let t = self.target(sim_world);
        if t.alive().is_some() && self.f().hunt_time > time {
            let tile = t.tile;
            if tile == self.f().center {
                return 1000;
            }
            let radius = self.h.random_long(2, 5, sim_world);
            let following = self.move_to(tile.x, tile.y, radius as u32, sim_world);
            self.f().center = tile;
            if following {
                return 1000;
            }
        }
        self.reset_graze_times(None, sim_world);
        self.f().state = 0;
        let a = self.animal();
        let r = self.h.random_long(a.min_hunt_interval, a.max_hunt_interval, sim_world);
        self.f().hunt_time = (r as u32).wrapping_add(time);
        1000
    }

    /// `UpdateAttacking` (state 3).
    pub(super) fn update_attacking(&mut self, time: u32, sim_world: &mut crate::World) -> u32 {
        let t = self.target(sim_world);
        if t.alive().is_some() {
            for i in (0..self.unit_count()).rev() {
                let u = self.unit_at(i, sim_world);
                if u.has_goal {
                    continue;
                }
                let target = self.target(sim_world).handle;
                self.h.goal_attack(u.handle, target, sim_world);
            }
        } else {
            let n = (self.unit_count() as i32).wrapping_sub(1);
            let index = self.h.random_long(0, n, sim_world);
            self.reset_graze_times(Some(index), sim_world);
            let a = self.animal();
            let r = self.h.random_long(a.min_rest_interval, a.max_rest_interval, sim_world);
            self.f().follow_time = (r as u32).wrapping_add(time);
            self.f().state = 0;
        }
        1000
    }

    /// `UpdateResting` (state 0): idle animals graze, a birth when due, a chase (animal 0xb), a hunt (0xa) or a
    /// predator's following the nearest herd.
    pub(super) fn update_resting(&mut self, time: u32, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        if !self.f().is_active {
            return 1000;
        }
        let mut walk = GrazingWalk { remaining: self.unit_count(), time, check: None, prefer_young: None };
        while let Some(next) = self.h.next_grazing(&mut walk, self.f, sim_world) {
            match next {
                Grazing::Sample { unit, area, tile, continent } => {
                    let tile = self.graze_tile(unit, area, tile, sim_world);
                    walk.check = Some((unit, tile, continent));
                }
                Grazing::Move { unit, tile, side } => self.graze(&walk, unit, tile, side, sim_world),
                Grazing::ChooseMother => walk.prefer_young = Some(self.h.draw(sim_world) <= 0.065),
                Grazing::ResetBirthTimer => {
                    let a = self.animal();
                    let r = self.h.random_long(a.min_birth_interval, a.max_birth_interval, sim_world);
                    self.f.birth_timer = time.wrapping_add(r as u32);
                    break;
                }
            }
        }
        let a = self.animal();
        if self.f().state == 0 && a.animal_id == 0xb && self.f().chase_time <= time {
            if self.h.draw(sim_world) <= 0.45 && self.chase(sim_world) {
                let target = self.target(sim_world);
                if target.handle.is_some() {
                    self.f().center = target.tile;
                    self.f().state = 7;
                }
            }
            let a = self.animal();
            let r = self.h.random_long(a.min_hunt_interval, a.max_hunt_interval, sim_world);
            self.f().chase_time = (r as u32).wrapping_add(time);
        }
        let a = self.animal();
        if self.f().state == 0 && a.animal_id == 0xa && self.f().hunt_time <= time {
            if self.h.draw(sim_world) <= 0.45 && self.hunt(sim_world) {
                let target = self.target(sim_world);
                if target.handle.is_some() {
                    self.f().center = target.tile;
                    self.f().state = 9;
                }
            }
            let a = self.animal();
            let r = self.h.random_long(a.min_hunt_interval, a.max_hunt_interval, sim_world);
            self.f().hunt_time = (r as u32).wrapping_add(time);
        }
        let a = self.animal();
        if !a.is_predator || !(self.f().follow_time <= time) {
            return 1000;
        }
        if self.follow_nearest_herd(sim_world) {
            self.f().state = 2;
        }
        let a = self.animal();
        let r = self.h.random_long(a.min_follow_interval, a.max_follow_interval, sim_world);
        self.f().follow_time = (r as u32).wrapping_add(time);
        1000
    }

    /// `UpdateLeaving` (state 0xa): each animal still on the map heads for an off-map tile by a random map-edge
    /// area; state 0xb once all are off.
    pub(super) fn update_leaving(&mut self, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        let mut walk = ExitWalk::new(&self.f.lists.units);
        while let Some((u, exit)) = self.h.next_exit(&mut walk, sim_world) {
            let at = Ge3DPoint { x: exit.x as f32 + 0.5, y: exit.y as f32 + 0.5, z: 0.0 };
            self.h.goal_move(u, at, MoveGoal { forced: true, face: false, heading: 0.0, keep: false }, sim_world);
        }
        if walk.all_outside {
            self.f().state = 0xb;
        }
        1000
    }
}
