//! Damage controller child lifetimes. A tick can create or destroy several
//! primary/secondary pairs. Deliver each action before obtaining the next.

use ee_base::math::um;

/// The damage controller's child effects: the handles of the graphic's linked effect 1 and 2 (`mPrimaryEffects`,
/// `mSecondaryEffects`), in creation order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Children {
    pub primary: Vec<u32>,
    pub secondary: Vec<u32>,
}

/// What the damage controller's tick reads (the C++ fills it from the unit, the head part of a multi-part one).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DamageTick {
    /// the effect has a unit
    pub has_unit: bool,
    /// the damage tag points of linked effect 1's kind (1 without a list)
    pub tag_count: u32,
    /// the unit's hit points and its stats' maximum
    pub hit_points: i32,
    pub max_hit_points: i32,
    /// the graphic effect's: the health share below which the damage shows, and whether it has a linked effect 2
    pub health_limit: f32,
    pub has_linked2: bool,
    /// the unit is on the map, cloaked, and the current player is not its ally: no child effects
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Child {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Create(Child, u32),
    Destroy(u32),
}

pub struct Changes {
    count: usize,
    adding: bool,
    paired: bool,
    next_child: Child,
    pub expired: bool,
}

impl DamageTick {
    fn wanted(&self) -> u32 {
        let ratio = self.hit_points as f32 / self.max_hit_points as f32;
        if ratio <= self.health_limit && self.hit_points > 0 {
            let amount = (1.0 - ratio * (1.0 / self.health_limit)) * self.tag_count as f32;
            let rounded = um::lrintf(amount) as u32;
            rounded.wrapping_add(u32::from((rounded as f32) < amount))
        } else {
            0
        }
    }

    /// Healing marks the controller finished this tick, with expiry
    /// deferred until the next tick. Hiding removes children temporarily.
    pub fn step(&self, finished: &mut bool, children: &Children) -> Changes {
        let count = children.primary.len();
        let mut changes = Changes {
            count: 0,
            adding: false,
            paired: self.has_linked2,
            next_child: Child::Primary,
            expired: *finished,
        };
        if *finished {
            changes.count = count;
        } else if self.has_unit {
            let wanted = self.wanted();
            if wanted == 0 && self.health_limit < 1.0 {
                *finished = true;
            }
            if self.hidden {
                changes.count = count;
            } else {
                let delta = (wanted as i32).wrapping_sub(count as i32);
                changes.count = delta.unsigned_abs() as usize;
                changes.adding = delta > 0;
            }
        }
        changes
    }
}

impl Children {
    fn handles(&mut self, child: Child) -> &mut Vec<u32> {
        match child {
            Child::Primary => &mut self.primary,
            Child::Secondary => &mut self.secondary,
        }
    }
    pub fn created(&mut self, child: Child, handle: u32) {
        self.handles(child).push(handle);
    }
}

impl Changes {
    pub fn next_action(&mut self, children: &mut Children) -> Option<Action> {
        if self.count == 0 {
            return None;
        }
        let child = self.next_child;
        if child == Child::Primary && self.paired {
            self.next_child = Child::Secondary;
        } else {
            self.next_child = Child::Primary;
            self.count -= 1;
        }
        let handles = children.handles(child);
        Some(if self.adding {
            Action::Create(child, handles.len() as u32)
        } else {
            Action::Destroy(handles.pop().unwrap_or(0))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn healing_destroys_pairs_backwards_then_expires_next_tick() {
        let tick = DamageTick {
            has_unit: true,
            hit_points: 100,
            max_hit_points: 100,
            health_limit: 0.5,
            has_linked2: true,
            ..Default::default()
        };
        let mut children = Children { primary: vec![1, 3], secondary: vec![2, 4] };
        let mut finished = false;
        let mut changes = tick.step(&mut finished, &children);
        assert!(finished);
        assert!(!changes.expired);
        for handle in [3, 4, 1, 2] {
            assert_eq!(changes.next_action(&mut children), Some(Action::Destroy(handle)));
        }
        assert_eq!(changes.next_action(&mut children), None);
        assert!(tick.step(&mut finished, &children).expired);
    }
    #[test]
    fn damage_rounds_up_and_hiding_is_temporary() {
        let tick = DamageTick {
            has_unit: true,
            tag_count: 4,
            hit_points: 45,
            max_hit_points: 100,
            health_limit: 0.5,
            ..Default::default()
        };
        let mut children = Children::default();
        let mut finished = false;
        let mut changes = tick.step(&mut finished, &children);
        assert_eq!(changes.next_action(&mut children), Some(Action::Create(Child::Primary, 0)));
        children.created(Child::Primary, 9);
        assert_eq!(changes.next_action(&mut children), None);
        let hidden = DamageTick { hidden: true, ..tick };
        let mut changes = hidden.step(&mut finished, &children);
        assert_eq!(changes.next_action(&mut children), Some(Action::Destroy(9)));
        assert!(!finished);
    }
}
