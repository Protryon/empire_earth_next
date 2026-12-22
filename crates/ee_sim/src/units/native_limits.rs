//! Match rules shared by the staged player economy, production and AI.
use crate::{
    app::{options_fields::is_deathmatch, teams_ffi},
    ids::PlayerId,
    units::{player_econ::PopulationRules, player_units, players},
    World,
};

pub(super) fn install(
    world: &mut World,
    seats: &[usize],
    teams: &[Vec<u32>],
    population_limit: u32,
    wonders_to_win: u32,
) -> Result<(), &'static str> {
    let Some((&gaia, roster)) = seats.split_first() else { return Err("missing native Gaia") };
    if seats.len() > PlayerId::MAX_SLOTS || world.has_teams() || world.population_rules.is_some() {
        return Err("invalid native match roster");
    }
    for team in teams {
        let mut seen = [false; PlayerId::MAX_SLOTS];
        for &id in team {
            let slot = id as usize;
            if slot == 0 || slot >= seen.len() || seen[slot] {
                return Err("invalid native team member");
            }
            seen[slot] = true;
        }
    }

    // EEPWorldHelper restores the match values over the lobby options.
    // The roster is complete, but a recount before unit placement would
    // overwrite the saved ledger and invalidate the computer's saved cap.
    let mut options = world.standalone_options.ok_or("missing native match options")?;
    options.mUnitLimit = population_limit;
    options.mWondersForVictory = wonders_to_win;
    let roster: Vec<_> = roster.iter().map(|&handle| handle as u64).collect();
    let mut player_limit = 0;
    player_units::update_population_limit(world, &roster, population_limit as i32, &mut player_limit, false);
    world.population_rules = Some(PopulationRules {
        player_limit,
        deathmatch: is_deathmatch(&options),
        lobby_difficulty: options.mDifficulty,
        wonders_to_win,
    });
    world.standalone_options = Some(options);

    if teams.is_empty() {
        teams_ffi::rebuild_in(world, seats.len() as u32);
        // StartGame restores Gaia hostility only on the rebuild path.
        // The saved ally lists are installed after these writes.
        for slot in 1..seats.len() {
            players::set_stance(world, gaia as u64, slot, 1);
        }
        for player in roster {
            players::set_stance(world, player, 0, 1);
        }
    } else {
        teams_ffi::append_in(world, teams.to_vec());
        // Removing a departed slot can merge teams and change their order.
        for slot in seats.len()..PlayerId::MAX_SLOTS {
            teams_ffi::remove_player_in(world, slot as u32);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::options_fields::EeAppOptionsFields, world::Player};

    fn roster() -> (World, Vec<usize>) {
        let mut world = World::new();
        world.standalone_options = Some(EeAppOptionsFields {
            mUnitLimit: 800,
            mWondersForVictory: 1,
            mDifficulty: 2,
            mResources: 4,
            ..Default::default()
        });
        let mut seats = Vec::new();
        for raw in 0..4 {
            let mut p = Box::new(Player::new());
            p.rts.mPlayerID = raw;
            p.rts.mObserverMode = raw >= 2;
            p.saved.mGameResult = u32::from(raw == 3);
            p.saved.mPopulationCount = 73;
            p.saved.mPopLimit = 42;
            seats.push(world.name_player(&mut p) as usize);
            world.set_player(PlayerId::new(raw as u8).unwrap(), p);
        }
        (world, seats)
    }

    #[test]
    fn saved_teams_and_world_limits_override_lobby_defaults_without_recounting() {
        let (mut world, seats) = roster();
        let teams = vec![vec![3, 1], vec![], vec![2, 1]];
        install(&mut world, &seats, &teams, 1201, 5).unwrap();
        assert_eq!(teams_ffi::all_in(&world), &teams);
        assert_eq!(
            world.population_rules,
            Some(PopulationRules { player_limit: 600, deathmatch: true, lobby_difficulty: 2, wonders_to_win: 5 })
        );
        let options = world.standalone_options.unwrap();
        assert_eq!((options.mUnitLimit, options.mWondersForVictory), (1201, 5));
        let player = world.player(PlayerId::new(1).unwrap()).unwrap();
        assert_eq!((player.saved.mPopLimit, player.saved.mPopulationCount), (42, 73));
        assert_eq!(player.saved.mEnemies[0], 0);
    }

    #[test]
    fn empty_team_table_rebuilds_playing_seats_and_both_gaia_stances() {
        let (mut world, seats) = roster();
        world.standalone_options.as_mut().unwrap().mIsScenarioGame = true;
        install(&mut world, &seats, &[], 800, 0).unwrap();
        assert_eq!(teams_ffi::all_in(&world), &[vec![1]]);
        assert!(!world.population_rules.unwrap().deathmatch);
        assert_eq!(world.player(PlayerId::new(0).unwrap()).unwrap().saved.mEnemies[1..4], [1; 3]);
        for raw in 1..4 {
            assert_eq!(world.player(PlayerId::new(raw).unwrap()).unwrap().saved.mEnemies[0], 1);
        }
    }

    #[test]
    fn invalid_teams_do_not_publish_rules_and_departed_slots_use_live_team_removal() {
        let (mut world, seats) = roster();
        for bad in [vec![1, 1], vec![17], vec![0]] {
            assert!(install(&mut world, &seats, &[bad], 800, 0).is_err());
            assert!(!world.has_teams());
            assert!(world.population_rules.is_none());
        }
        install(&mut world, &seats, &[vec![1, 5]], 800, 0).unwrap();
        assert_eq!(teams_ffi::all_in(&world), &[vec![1]]);
    }
}
