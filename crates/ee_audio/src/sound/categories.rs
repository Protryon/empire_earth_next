//! The game's sound categories (`dbsounds.csv`'s `mCategory`, and 0x31 for the interface's own sounds) and how
//! they share the voices.
//!
//! The original set a priority for 0x31 alone: every unit sound had the same priority, so when the channels were
//! full a citizen's mining or chopping took the channel of a selection or acknowledgement sound about to end (cutting
//! it short), and a short selection click found no channel it was allowed to take (it did not play). The policy
//! below ranks the categories, so a work sound can never take the channel of a unit's voice, and caps the work sounds
//! (each also limited per sound by its `max_instances`) to a share of the channels.

use crate::sound::manager::CategoryId;

/// The interface's, the scenarios' and the sessions' own sounds (`EELoadSound(..., 0x31, ...)`).
pub const INTERFACE: CategoryId = CategoryId(0x31);
/// Birds, wind, the night and the jungle.
pub const AMBIENT: CategoryId = CategoryId(1);
/// Citizens at work: chopping, mining, building, farming, foraging.
pub const WORK: CategoryId = CategoryId(2);
/// Unit voices: selection, acknowledgement, the buildings' selection sounds, the buttons and the heroes.
pub const UNIT: CategoryId = CategoryId(3);
/// Engines, footfalls and other movement.
pub const MOVEMENT: CategoryId = CategoryId(4);
/// Explosions, sinking ships and collapsing buildings.
pub const IMPACT: CategoryId = CategoryId(5);
/// Weapons.
pub const WEAPON: CategoryId = CategoryId(6);

/// A category's priority (a larger value is a lower priority) and its share of the channels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CategoryPolicy {
    pub category: CategoryId,
    pub priority: u32,
    pub share: f32,
}

const fn policy(category: CategoryId, priority: u32, share: f32) -> CategoryPolicy {
    CategoryPolicy { category, priority, share }
}

/// The game's categories, most important first.
pub const GAME_CATEGORIES: [CategoryPolicy; 7] = [
    policy(INTERFACE, 0, 1.0),
    policy(UNIT, 1, 1.0),
    policy(WEAPON, 2, 1.0),
    policy(IMPACT, 2, 1.0),
    policy(MOVEMENT, 3, 1.0),
    policy(AMBIENT, 3, 1.0),
    // a quarter of the channels: 8 of 32 (two dozen citizens at work have more than 20 instances to play)
    policy(WORK, 4, 0.25),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::fake::Fake;
    use crate::sound::fake::FakeChannel;
    use crate::sound::manager::{Host, Node, SampleId, SoundManager};

    const CHANNELS: u32 = 32;

    fn fake(channels: u32) -> Fake {
        Fake { channels: vec![FakeChannel::default(); channels as usize], ..Fake::default() }
    }

    fn manager() -> SoundManager {
        let mut m = SoundManager::new(50, CHANNELS);
        for p in GAME_CATEGORIES {
            assert!(m.set_category_priority(p.category, p.priority).is_ok());
            m.set_category_percentage(p.category, p.share);
        }
        m
    }

    /// Loads `name` (`ms` long at 22,050 Hz) in `category` with `instances` instances.
    fn load(m: &mut SoundManager, h: &mut Fake, name: &str, ms: u32, category: CategoryId, instances: u32) -> SampleId {
        h.add_file(name, ms * 22_050 / 1000, 22_050);
        m.load(h, name.as_bytes(), category, instances).expect("a free sample id")
    }

    fn playing_in(m: &SoundManager, h: &Fake, sample_id: SampleId) -> usize {
        m.channels.iter().flatten().filter(|&&n| h.node(n).sample_id == Some(sample_id)).count()
    }

    /// Two dozen citizens at work fill what the work sounds may have, and keep asking for more.
    fn citizens_at_work(m: &mut SoundManager, h: &mut Fake, work: &[SampleId], rounds: u32) {
        for _ in 0..rounds {
            for &w in work {
                m.play(h, w, 0.3, 0.0, 1.0, false);
            }
        }
    }

    fn work_sounds(m: &mut SoundManager, h: &mut Fake) -> Vec<SampleId> {
        ["mining", "mining2", "chop", "chop2", "build", "build2", "forage"]
            .iter()
            .map(|name| load(m, h, name, 2000, WORK, 3))
            .collect()
    }

    #[test]
    fn work_sounds_keep_to_their_share_and_their_instance_limits() {
        let (mut m, mut h) = (manager(), fake(CHANNELS));
        let work = work_sounds(&mut m, &mut h);
        citizens_at_work(&mut m, &mut h, &work, 10);
        let busy = m.busy_channels();
        assert_eq!(busy, 8, "a quarter of 32 channels");
        for &w in &work {
            assert!(playing_in(&m, &h, w) <= 3, "each sound's own limit");
        }
        let stats = m.take_stats();
        assert_eq!(stats.started + stats.dropped, 70);
        assert_eq!(stats.took_channel, 0, "work never took another category's channel");
    }

    #[test]
    fn a_selection_sound_plays_and_is_not_cut_short_by_work_or_movement() {
        let (mut m, mut h) = (manager(), fake(CHANNELS));
        let work = work_sounds(&mut m, &mut h);
        // engines fill every other channel
        let engines: Vec<SampleId> =
            (0..8).map(|i| load(&mut m, &mut h, &format!("engine{i}"), 3000, MOVEMENT, 3)).collect();
        for _ in 0..3 {
            for &e in &engines {
                m.play(&mut h, e, 0.4, 0.0, 1.0, false);
            }
        }
        citizens_at_work(&mut m, &mut h, &work, 4);
        assert_eq!(m.busy_channels(), CHANNELS, "every channel is busy");
        let click = load(&mut m, &mut h, "barracks_select", 150, UNIT, 1);
        let node: Option<Node> = m.play(&mut h, click, 0.5, 0.0, 1.0, false);
        assert!(node.is_some(), "the selection sound takes a lower-priority channel");
        assert_eq!(playing_in(&m, &h, click), 1);
        // more work and movement for as long as it plays: none of it takes its channel
        citizens_at_work(&mut m, &mut h, &work, 10);
        for &e in &engines {
            m.play(&mut h, e, 0.4, 0.0, 1.0, false);
        }
        assert_eq!(playing_in(&m, &h, click), 1, "still playing");
    }

    #[test]
    fn without_priorities_the_selection_sound_was_lost() {
        // the original's policy (equal priorities, no share) on the 8 channels the port gave the game
        let (mut m, mut h) = (SoundManager::new(50, 8), fake(8));
        let work = work_sounds(&mut m, &mut h);
        citizens_at_work(&mut m, &mut h, &work, 2);
        assert_eq!(m.busy_channels(), 8);
        let click = load(&mut m, &mut h, "barracks_select", 150, UNIT, 1);
        assert!(m.play(&mut h, click, 0.5, 0.0, 1.0, false).is_none(), "a short sound found no channel");
        // and the policy's manager on the same 8 channels: it plays
        let (mut m, mut h) = (SoundManager::new(50, 8), fake(8));
        for p in GAME_CATEGORIES {
            let _ = m.set_category_priority(p.category, p.priority);
            m.set_category_percentage(p.category, p.share);
        }
        let work = work_sounds(&mut m, &mut h);
        citizens_at_work(&mut m, &mut h, &work, 2);
        assert_eq!(m.busy_channels(), 2, "a quarter of 8");
        let click = load(&mut m, &mut h, "barracks_select", 150, UNIT, 1);
        assert!(m.play(&mut h, click, 0.5, 0.0, 1.0, false).is_some());
    }
}
