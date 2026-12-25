//! port: a computer player's own difficulty: the LAN lobby gives each computer seat one (an index into gameoptions.yaml
//! `difficulties`). Its rules apply to that computer in place of the game's: its AI level (`difficulty`, the rule's
//! `ai_level`), its cheats (`ai_cheats`) and the damage table's scale between it and a human. None: the game's, as in the
//! original, where one difficulty held for every computer player. A scenario's difficulty effect still changes only the
//! AI level (`difficulty`), as the original's.

use crate::world::player::Player;

/// Player `player`'s own difficulty (a computer's; None: it has none, the game's applies).
pub fn own(player: &Player) -> Option<u8> {
    player.computer.as_deref().and_then(|cp| cp.objects.own_difficulty)
}

/// The difficulty that texts show for a computer player: its own, else the game's.
pub fn shown(world: &crate::World, player: &Player) -> u8 {
    own(player).unwrap_or_else(|| u8::try_from(world.lobby_options.fields.difficulty).unwrap_or(0))
}

/// The difficulty of the damage table's scale for a hit (`game` the game's; the attacker and the target: whether
/// human, their own difficulty): when exactly one side is human, the other side's own, else the game's.
pub fn of_hit(game: usize, attacker: (bool, Option<u8>), target: (bool, Option<u8>)) -> usize {
    let own = match (attacker.0, target.0) {
        (true, false) => target.1,
        (false, true) => attacker.1,
        _ => None,
    };
    own.map_or(game, usize::from)
}

/// Gives computer player `player` its own difficulty (None: the game's) with that difficulty's AI level and cost cheat
/// (`Init`'s `difficulty` and `is_cheating`).
#[cfg(not(test))]
pub fn set_in(world: &mut crate::World, player: crate::ids::PlayerHandle, difficulty: Option<u8>) {
    let rule = difficulty.map_or_else(|| super::player_game::lobby_difficulty(world), u32::from);
    let data = world.data().clone();
    let level = super::init::ai_level(&data.rules, rule) as u32;
    let Some(pl) = world.player_by_handle_mut(player) else { return };
    let id = pl.player_id();
    let session = pl.ai_session();
    let cheat_cost = session.switches_for(data).cheat_on(id, rule, crate::ai::switches::AiCheats::COST);
    if let Some(cp) = pl.computer_mut() {
        cp.objects.own_difficulty = difficulty;
        cp.fields.difficulty = level;
        cp.fields.is_cheating = cheat_cost;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_between_a_human_and_a_computer_scales_by_the_computer_s_own_difficulty() {
        let (human, computer) = ((true, None), |own| (false, own));
        assert_eq!(of_hit(1, human, computer(Some(2))), 2);
        assert_eq!(of_hit(1, computer(Some(0)), human), 0);
        assert_eq!(of_hit(1, human, computer(None)), 1, "no own difficulty: the game's");
        assert_eq!(of_hit(1, computer(Some(0)), computer(Some(2))), 1, "no human side: the game's");
        assert_eq!(of_hit(1, human, human), 1);
    }

    #[test]
    fn only_a_computer_has_its_own_difficulty() {
        let mut player = Player::default();
        assert_eq!(own(&player), None);
        let mut cp = crate::world::player::ComputerPlayer::new();
        cp.objects.own_difficulty = Some(2);
        player.computer = Some(Box::new(cp));
        assert_eq!(own(&player), Some(2));
    }
}
