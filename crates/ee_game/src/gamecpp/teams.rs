//! Team membership in world save chunks. The chunk owns the team list until
//! a successful load transfers it to the corresponding game launch.

use ee_base::fs::{FsFile as _, FsWrite as _, GameFile, Result};
use ee_sim::app::teams::Teams;

/// LoadTeams: the team count and that many teams (`EETeam::Load`: its player count, the players, then the victory
/// condition's old wonder list); the first read error (a failed count resizes nothing; the teams after a failure
/// stay empty, a failed team keeps the players read so far, the rest 0).
pub(super) fn load(teams: &mut Teams, major: u32, minor: u32, file: &mut GameFile) -> Result<()> {
    let count = file.read_u32()?;
    let mut loaded: Teams = vec![Vec::new(); count as usize];
    let result = loaded.iter_mut().try_for_each(|players| load_team(players, major, minor, file));
    *teams = loaded;
    result
}

fn load_team(players: &mut Vec<u32>, major: u32, minor: u32, file: &mut GameFile) -> Result<()> {
    let count = file.read_u32()?;
    players.resize(count as usize, 0);
    for player in players {
        *player = file.read_u32()?;
    }
    crate::civilization::wonder_load(major, minor, file)
}

/// SaveTeams: the team count and each team (`EETeam::Save`: its count and players); the first write error.
pub(super) fn save(saved: &Teams, file: &mut GameFile) -> Result<()> {
    file.write_u32(saved.len() as u32)?;
    for players in saved {
        file.write_u32(players.len() as u32)?;
        for &player in players {
            file.write_u32(player)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::persistent::MemFile;
    use super::*;

    #[test]
    fn team_membership_preserves_order_and_empty_teams() {
        let mut file = MemFile::new(64, 1);
        let saved = vec![vec![1, 2], vec![], vec![4, 3]];
        assert_eq!(save(&saved, file.file()), Ok(()));
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut loaded = Teams::new();
        assert_eq!(load(&mut loaded, 0, 286, file.file()), Ok(()));
        assert_eq!(saved, loaded);
    }

    #[test]
    fn truncated_team_leaves_unread_members_zero_and_later_teams_empty() {
        let mut file = MemFile::new(64, 1);
        for word in [2, 3, 7] {
            assert_eq!(file.file().write_u32(word), Ok(()));
        }
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut loaded = Teams::new();
        assert_eq!(load(&mut loaded, 0, 286, file.file()), Err(ee_base::fs::Error::EndOfFile));
        assert_eq!(loaded, [vec![7, 0, 0], vec![]]);
    }
}
