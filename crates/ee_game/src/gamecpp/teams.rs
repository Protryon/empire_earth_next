//! Team membership in world save chunks. The chunk owns the team list until
//! a successful load transfers it to the corresponding game launch.

use super::persistent::{Pf, PF_OK};
use ee_sim::app::teams::Teams;

/// LoadTeams: the team count and that many teams (`EETeam::Load`: its player count, the players, then the victory
/// condition's old wonder list); the first read error (a failed count resizes nothing; the teams after a failure
/// stay empty, a failed team keeps the players read so far, the rest 0).
pub(super) fn load(teams: &mut Teams, major: u32, minor: u32, file: &mut Pf<'_>) -> i64 {
    let mut count: u32 = 0;
    let mut r = file.read_ulong(&mut count);
    if r != PF_OK {
        return r;
    }
    let mut loaded: Teams = vec![Vec::new(); count as usize];
    for players in loaded.iter_mut() {
        if r != PF_OK {
            break;
        }
        r = load_team(players, major, minor, file);
    }
    *teams = loaded;
    r
}

fn load_team(players: &mut Vec<u32>, major: u32, minor: u32, file: &mut Pf<'_>) -> i64 {
    let mut n: u32 = 0;
    let r = file.read_ulong(&mut n);
    if r != PF_OK {
        return r;
    }
    players.resize(n as usize, 0);
    for p in players.iter_mut() {
        let r = file.read_ulong(p);
        if r != PF_OK {
            return r;
        }
    }
    crate::civilization::wonder_load(major, minor, file)
}

/// SaveTeams: the team count and each team (`EETeam::Save`: its count and players); the first write error.
pub(super) fn save(saved: &Teams, file: &mut Pf<'_>) -> i64 {
    let mut r = file.write_ulong(saved.len() as u32);
    for players in saved {
        if r != PF_OK {
            break;
        }
        r = file.write_ulong(players.len() as u32);
        for &p in players {
            if r == PF_OK {
                r = file.write_ulong(p);
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::super::persistent::MemFile;
    use super::*;

    #[test]
    fn team_membership_preserves_order_and_empty_teams() {
        let mut file = MemFile::new(64, 1);
        let saved = vec![vec![1, 2], vec![], vec![4, 3]];
        assert_eq!(save(&saved, &mut Pf(file.file())), PF_OK);
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut loaded = Teams::new();
        assert_eq!(load(&mut loaded, 0, 286, &mut Pf(file.file())), PF_OK);
        assert_eq!(saved, loaded);
    }

    #[test]
    fn truncated_team_leaves_unread_members_zero_and_later_teams_empty() {
        let mut file = MemFile::new(64, 1);
        for word in [2, 3, 7] {
            assert_eq!(Pf(file.file()).write_ulong(word), PF_OK);
        }
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut loaded = Teams::new();
        assert_ne!(load(&mut loaded, 0, 286, &mut Pf(file.file())), PF_OK);
        assert_eq!(loaded, [vec![7, 0, 0], vec![]]);
    }
}
