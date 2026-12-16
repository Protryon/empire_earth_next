//! AI chat lines in the current game, ordered by arrival and kept in the game's codepage.

use std::collections::VecDeque;

const CAP: usize = 32;
type Line = (i32, Vec<u8>);

#[derive(Debug, Default)]
pub(crate) struct Inbox(VecDeque<Line>);

/// Append one incoming line to this match, dropping the oldest if full.
pub fn push(world: &mut crate::World, player: i32, text: &[u8]) {
    if text.is_empty() {
        return;
    }
    let lines = &mut world.ai_inbox.0;
    if lines.len() == CAP {
        lines.pop_front();
    }
    lines.push_back((player, text.to_vec()));
}

/// The Lua binding must finish its budget check before consuming a line.
pub(super) struct Poll;
impl crate::units::player::PlayerMutation for Poll {
    type Output = Option<Line>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        world.ai_inbox.0.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::player::PlayerMutation;

    #[test]
    fn bounded_inbox_belongs_to_the_world_and_resets_between_games() {
        let mut a = crate::World::new();
        let mut b = crate::World::new();
        for i in 0..=CAP {
            push(&mut a, i as i32, &[i as u8, 0xff]);
        }
        push(&mut a, -1, b"");
        assert_eq!(Poll.apply_in(&mut b), None);
        assert_eq!(Poll.apply_in(&mut a), Some((1, vec![1, 0xff])));
        a.clear();
        assert_eq!(Poll.apply_in(&mut a), None);
    }

    #[test]
    fn chat_polls_in_arrival_order() {
        let mut world = crate::World::new();
        push(&mut world, 7, b"hello");
        push(&mut world, 1, b"next");
        assert_eq!(Poll.apply_in(&mut world), Some((7, b"hello".to_vec())));
        assert_eq!(Poll.apply_in(&mut world), Some((1, b"next".to_vec())));
        assert_eq!(Poll.apply_in(&mut world), None);
    }
}
