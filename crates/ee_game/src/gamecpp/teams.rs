//! Team membership in world save chunks. The chunk owns the team list until
//! a successful load transfers it to the corresponding game launch.

use ee_base::fs::{FsFile as _, FsWrite as _, GameFile, Result};
use ee_sim::app::teams::Teams;
use ee_sim::ids::PlayerId;
use ee_sim::save_versions::SaveVersion;

/// LoadTeams: the team count and that many teams (`EETeam::Load`: its player count, the players, then the victory
/// condition's old wonder list); the first read error, with the teams and players read so far kept.
pub(super) fn load(teams: &mut Teams, version: SaveVersion, file: &mut GameFile) -> Result<()> {
    let count = file.read_u32()?;
    teams.clear();
    for _ in 0..count {
        let mut players = Vec::new();
        let result = load_team(&mut players, version, file);
        teams.push(players);
        result?;
    }
    Ok(())
}

fn load_team(players: &mut Vec<PlayerId>, version: SaveVersion, file: &mut GameFile) -> Result<()> {
    let count = file.read_u32()?;
    for _ in 0..count {
        // A number past the seats names nobody, and nothing ever took such a member out of its team.
        players.extend(PlayerId::from_index(file.read_u32()? as usize));
    }
    crate::civilization::wonder_load(version, file)
}

/// SaveTeams: the team count and each team (`EETeam::Save`: its count and players); the first write error.
pub(super) fn save(saved: &Teams, file: &mut GameFile) -> Result<()> {
    file.write_u32(saved.len() as u32)?;
    for players in saved {
        file.write_u32(players.len() as u32)?;
        for &player in players {
            file.write_u32(player.raw().into())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::persistent::MemFile;
    use super::*;

    fn seat(number: u8) -> PlayerId {
        PlayerId::new(number).unwrap()
    }

    #[test]
    fn only_teams_before_225_have_a_trailing_wonder_list() {
        use ee_base::fs::{FsFile as _, FsWrite as _};
        for (version, next) in
            [(SaveVersion::minor(224), 77), (SaveVersion::minor(225), 2), (SaveVersion::new(1, 0), 2)]
        {
            let mut file = crate::gamecpp::persistent::MemFile::new(64, 1);
            for value in [1, 0, 2, 11, 13, 77] {
                file.file().write_u32(value).unwrap();
            }
            file.with_state(|s| s.set_position(0, 0)).unwrap();
            let mut team = Teams::default();
            load(&mut team, version, file.file()).unwrap();
            assert_eq!(file.file().read_u32(), Ok(next), "{version:?}");
        }
    }

    #[test]
    fn team_membership_preserves_order_and_empty_teams() {
        let mut file = MemFile::new(64, 1);
        let saved = [&[1, 2][..], &[], &[4, 3]].map(|team| team.iter().map(|&n| seat(n)).collect()).to_vec();
        assert_eq!(save(&saved, file.file()), Ok(()));
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut loaded = Teams::new();
        assert_eq!(load(&mut loaded, SaveVersion::minor(286), file.file()), Ok(()));
        assert_eq!(saved, loaded);
    }

    #[test]
    fn a_truncated_team_keeps_only_what_the_file_holds() {
        let mut file = MemFile::new(64, 1);
        for word in [2, u32::MAX, 7] {
            assert_eq!(file.file().write_u32(word), Ok(()));
        }
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut loaded = Teams::new();
        assert_eq!(load(&mut loaded, SaveVersion::minor(286), file.file()), Err(ee_base::fs::Error::EndOfFile));
        assert_eq!(loaded, [vec![seat(7)]]);
    }

    #[test]
    fn a_member_past_the_seats_is_left_out_of_its_team() {
        let mut file = MemFile::new(64, 1);
        for word in [2, 3, 1, 17, 3, 1, u32::MAX] {
            assert_eq!(file.file().write_u32(word), Ok(()));
        }
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut loaded = Teams::new();
        assert_eq!(load(&mut loaded, SaveVersion::minor(286), file.file()), Ok(()));
        assert_eq!(loaded, [vec![seat(1), seat(3)], vec![]]);
    }
}
