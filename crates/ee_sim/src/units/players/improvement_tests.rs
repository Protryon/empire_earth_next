//! The improvement record's bodies over a mock `ChangeLevel` and file.

use super::*;
use crate::game_ids::EEImprovementKind::*;
use std::collections::VecDeque;

#[test]
fn replacement_uses_the_original_fraction_and_runtime_rounding() {
    let change = |old, new| StatChange { old, new };
    // Rounding the fraction to f32 gives a product just above 28.5.
    // Multiplying before dividing would give exactly 28.5 and round to 28.
    assert_eq!(change(10, 95).copied(3), 29);
    assert_eq!(change(2, 5).copied(-1), -2);
    assert_eq!(change(0, 10).copied(0), 0);
    assert_eq!(change(0, 10).copied(1), 0);
    assert_eq!(change(1, i32::MAX).copied(1), i32::MIN);
    assert_eq!(change(1, i32::MAX).copied(2), 0);
}

#[test]
fn scenario_effects_and_class_improvements_keep_distinct_rounding_rules() {
    use crate::tech::effects::MaximumChange;
    let signed = |old, new| StatChange { old, new };
    let effect = |old, new| MaximumChange { old, new };
    // The same bits represent a negative divisor for an improvement and
    // a large positive one for an effect.
    assert_eq!(signed(-1, 25).rounded_up(20), -500.0);
    assert_eq!(effect(u32::MAX, 25).rescale(20), 1.0);
    assert_eq!(effect(3, -7).rescale(2), -4.0);
    // On conversion overflow the improvement uses the x86 indefinite
    // integer and the effect uses the Windows runtime. At exactly 2^31
    // the latter wraps, too. Both paths store a float after rounding.
    let indefinite = i32::MIN as f32;
    for value in [1, 2] {
        assert_eq!(signed(1, i32::MAX).rounded_up(value), indefinite);
        assert_eq!(signed(1, i32::MAX).positive(value), None);
    }
    assert_eq!(effect(1, i32::MAX).rescale(1), indefinite);
    assert_eq!(effect(1, i32::MAX).rescale(2), 1.0);
    // The capture reader can encounter zero even when live effects
    // skip rescaling an empty stat.
    assert_eq!(effect(0, 1).rescale(1), 1.0);
    assert_eq!(effect(0, 1).rescale(0), 0.0);
    assert_eq!(signed(0, 1).rounded_up(1), indefinite);
}

/// ChangeLevel raises the level and the points (one point a level); the file is a list of words.
struct Mock {
    levels: [i32; 16],
    total: i32,
    calls: Vec<(EEImprovementKind, i32)>,
    file: VecDeque<i32>,
    written: Vec<i32>,
    fail_at: Option<usize>,
    reads: usize,
    name: i32,
}

impl Mock {
    fn new() -> Mock {
        Mock {
            levels: [1; 16],
            total: 0,
            calls: Vec::new(),
            file: VecDeque::new(),
            written: Vec::new(),
            fail_at: None,
            reads: 0,
            name: 0,
        }
    }
}

impl LevelHost for Mock {
    fn levels(&self) -> &[i32; LEVELS] {
        &self.levels
    }
    fn levels_mut(&mut self) -> &mut [i32; LEVELS] {
        &mut self.levels
    }
    fn total(&self) -> i32 {
        self.total
    }
    fn set_total(&mut self, v: i32) {
        self.total = v;
    }
    fn change_level(&mut self, kind: EEImprovementKind, delta: i32) {
        self.calls.push((kind, delta));
        self.levels[kind as usize] += delta;
        self.total += delta;
    }
}
impl ImprovementHost for Mock {
    fn read_levels(&mut self, out: &mut [i32; LEVELS]) -> i32 {
        self.reads += 1;
        if self.fail_at == Some(self.reads) {
            return 7;
        }
        for slot in out.iter_mut() {
            *slot = self.file.pop_front().unwrap_or(0);
        }
        0
    }
    fn write_levels(&mut self, levels: &[i32; LEVELS]) -> i32 {
        self.written.extend_from_slice(levels);
        0
    }
    fn read_long(&mut self, value: &mut i32) -> i32 {
        *value = self.file.pop_front().unwrap_or(0);
        0
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.written.push(value);
        0
    }
    fn name_load(&mut self) -> ee_base::fs::Result<()> {
        ee_base::fs::Error::check(self.name)
    }
    fn name_save(&mut self) -> ee_base::fs::Result<()> {
        ee_base::fs::Error::check(self.name)
    }
}

#[test]
fn reapply_recounts_the_points_from_the_raised_levels() {
    let mut m = Mock::new();
    m.levels[3] = 4;
    m.levels[11] = 2;
    m.total = 99;
    reapply(&mut m);
    assert_eq!(m.calls, vec![(kImprovementGunArmor, 3), (kImprovementRange, 1)]);
    assert_eq!((m.levels[3], m.levels[11], m.total), (4, 2, 4));
}

#[test]
fn copy_levels_raises_the_target_one_level_at_a_time() {
    let mut source = Mock::new();
    source.levels[2] = 3;
    let mut target = Mock::new();
    copy_levels_to(&mut target, &source.levels);
    assert_eq!(target.calls, vec![(kImprovementArrowArmor, 1), (kImprovementArrowArmor, 1)]);
    assert_eq!(target.levels[2], 3);
}

#[test]
fn a_save_round_trips_the_levels_and_points() {
    let mut m = Mock::new();
    m.levels[5] = 3;
    m.total = 2;
    assert_eq!(upgrade_save(&mut m), 0);
    assert_eq!(m.written.len(), 17);
    let mut n = Mock::new();
    n.file = m.written.iter().copied().collect();
    reset(&mut n.levels, &mut n.total);
    // the current version: the levels and the points (read and cleared), then each raised level applied again
    assert_eq!(upgrade_load(&mut n, SaveVersion::minor(272)), 0);
    assert_eq!(n.calls, vec![(kImprovementMissileArmor, 2)]);
    assert_eq!((n.levels[5], n.total), (3, 2));
}

#[test]
fn old_saves_read_the_old_words_and_drop_leadership() {
    let mut m = Mock::new();
    let mut words: Vec<i32> = vec![1; 16];
    words[kImprovementLeadership as usize] = 5;
    words[1] = 2;
    m.file = words.iter().copied().chain(std::iter::repeat_n(9, 16)).collect();
    // 0x17 < minor <= 0x6a: the levels, then the 16 old words (that read's status); leadership back to 1
    assert_eq!(load(&mut m, SaveVersion::minor(80)), 0);
    assert_eq!(m.calls, vec![(kImprovementAttack, 1)]);
    assert_eq!(m.levels[kImprovementLeadership as usize], 1);
    assert!(m.file.is_empty());
    // up to 0xa0: the levels only, no points read
    let mut m = Mock::new();
    m.file = words.iter().copied().collect();
    m.file.push_back(42);
    assert_eq!(load(&mut m, SaveVersion::minor(144)), 0);
    assert_eq!(m.file, vec![42]);
    // a failed levels read skips the points and still applies what is there
    let mut m = Mock::new();
    m.fail_at = Some(1);
    m.levels[4] = 3;
    assert_eq!(load(&mut m, SaveVersion::minor(272)), 7);
    assert_eq!(m.calls, vec![(kImprovementLaserArmor, 2)]);
    // a failed name read stops the upgrade's load
    let mut m = Mock::new();
    m.name = 3;
    assert_eq!(upgrade_load(&mut m, SaveVersion::minor(272)), 3);
    assert_eq!(m.reads, 0);
}

#[test]
fn upgrade_boundaries_leave_the_next_record_intact() {
    for (version, extra, leadership) in [
        (SaveVersion::minor(23), 0, 1),
        (SaveVersion::minor(24), 16, 1),
        (SaveVersion::minor(106), 16, 1),
        (SaveVersion::minor(107), 0, 1),
        (SaveVersion::minor(160), 0, 1),
        (SaveVersion::minor(161), 1, 1),
        (SaveVersion::minor(216), 1, 1),
        (SaveVersion::minor(217), 1, 3),
        (SaveVersion::new(1, 0), 1, 3),
    ] {
        let mut m = Mock::new();
        m.file = std::iter::repeat_n(1, LEVELS + extra).collect();
        m.file[kImprovementLeadership as usize] = 3;
        m.file.push_back(71);
        assert_eq!(load(&mut m, version), 0, "{version:?}");
        assert_eq!(m.levels[kImprovementLeadership as usize], leadership, "{version:?}");
        assert_eq!(m.file, [71], "{version:?}");
    }
}
