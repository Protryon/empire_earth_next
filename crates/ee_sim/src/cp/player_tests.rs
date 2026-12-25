use super::*;

fn player(difficulty: u32) -> EeCpFields {
    EeCpFields {
        difficulty,
        attack_delay_modifier_easy: 150,
        attack_delay_modifier_hard: 50,
        attack_frequency_modifier_easy: 200,
        attack_frequency_modifier_hard: 75,
        unit_cost_reduction_easy: 120,
        unit_cost_reduction_hard: 80,
        unit_cost_medium: 100.0,
        dm_attack_frequency_modifier_easy: 1.5,
        dm_attack_frequency_modifier_medium: 1.25,
        dm_attack_frequency_modifier_hard: 0.5,
        dm_initial_attack_modifier_easy: 2.0,
        dm_initial_attack_modifier_medium: 1.0,
        dm_initial_attack_modifier_hard: 0.25,
        pop_limit_adjustment_easy: 90,
        pop_limit_adjustment_medium: 100,
        pop_limit_adjustment_hard: 140,
        island_expansion_timer_easy: 3,
        island_expansion_timer_medium: 2,
        island_expansion_timer_hard: 1,
        initial_attack_delay_min: 10,
        initial_attack_delay_max: 20,
        initial_attack_delay_per_epoch: 2,
        attack_delay_floor: 5,
        attack_delay_ceiling: 30,
        attack_frequency_min: 4,
        attack_frequency_max: 8,
        attack_frequency_per_epoch: 0.5,
        attack_frequency_floor: 3,
        attack_frequency_ceiling: 12,
        ..Default::default()
    }
}

#[test]
fn the_scales_follow_the_difficulty() {
    let (e, m, h, other) = (player(EASY), player(MEDIUM), player(HARD), player(7));
    assert_eq!(
        (e.attack_delay_modifier(), m.attack_delay_modifier(), h.attack_delay_modifier()),
        (150.0 * 0.01, 1.0, 50.0 * 0.01)
    );
    assert_eq!(
        (e.attack_frequency_modifier(), m.attack_frequency_modifier(), h.attack_frequency_modifier()),
        (2.0, 1.0, 75.0 * 0.01)
    );
    assert_eq!(
        (e.unit_cost_modifier(), m.unit_cost_modifier(), h.unit_cost_modifier()),
        (120.0 * 0.01, 1.0, 80.0 * 0.01)
    );
    assert_eq!(other.unit_cost_modifier(), 1.0, "medium's for any other");
    assert_eq!(
        (e.dm_attack_frequency_modifier(), m.dm_attack_frequency_modifier(), h.dm_attack_frequency_modifier()),
        (1.5, 1.25, 0.5)
    );
    assert_eq!(other.dm_attack_frequency_modifier(), 1.0);
    assert_eq!((e.dm_initial_attack_modifier(), other.dm_initial_attack_modifier()), (2.0, 1.0));
    assert_eq!(
        (e.pop_limit_adjustment(), m.pop_limit_adjustment(), h.pop_limit_adjustment()),
        (90.0 * 0.01, 1.0, 140.0 * 0.01)
    );
    assert_eq!(
        (
            e.island_expansion_timer(),
            m.island_expansion_timer(),
            h.island_expansion_timer(),
            other.island_expansion_timer()
        ),
        (3, 2, 1, 60000)
    );
}

#[test]
fn scale_cost_only_while_cheating_and_never_below_zero() {
    let mut p = player(EASY);
    assert_eq!(p.scale_cost(101), 101);
    assert_eq!(p.scale_cost(-5), 0);
    p.is_cheating = true;
    assert_eq!(p.scale_cost(101), 121); // 121.2 rounded
    assert_eq!(p.scale_cost(-5), 0);
    let prepared = p.cost_scale();
    p.difficulty = HARD;
    assert_eq!(p.scale_cost(5), 4);
    assert_eq!(prepared.apply(5), 6);
}

#[test]
fn the_setters_write_the_difficulty_s_slot() {
    let mut p = player(MEDIUM);
    p.set_dm_attack_frequency_modifier(9.0);
    p.set_dm_initial_attack_modifier(8.0);
    p.set_island_expansion_timer(7);
    assert_eq!(
        (p.dm_attack_frequency_modifier_medium, p.dm_initial_attack_modifier_medium, p.island_expansion_timer_medium),
        (9.0, 8.0, 7)
    );
    let mut q = player(5);
    let before = q.clone();
    q.set_dm_attack_frequency_modifier(9.0);
    q.set_island_expansion_timer(7);
    assert_eq!(q, before, "no slot for another difficulty");
}

#[test]
fn the_next_attack_time_clamps() {
    let mut p = player(EASY);
    assert_eq!(p.attack_interval(), (10, 20));
    // 15 + 2 * 3 epochs = 21, * 1.5 = 31.5 -> 32, clamped to 30
    p.apply_attack_time(1000, 3, false, 15);
    assert_eq!(p.next_attack_time, 30 * 60000 + 1000);
    assert!(!p.attack_started);
    // deathmatch, one epoch: 15 + 2 = 17, * 2.0 = 34 -> 30; three epochs on medium: 21 * 1.0
    p.apply_attack_time(0, 1, true, 15);
    assert_eq!(p.next_attack_time, 30 * 60000);
    p.difficulty = MEDIUM;
    p.apply_attack_time(0, 3, false, 15);
    assert_eq!(p.next_attack_time, 21 * 60000);
    // later ones: 5 + lrint(0.5 * 3 = 1.5) = 5 + 2 = 7, * 2.0 = 14 -> 12; started
    p.difficulty = EASY;
    p.is_started = true;
    assert_eq!(p.attack_interval(), (4, 8));
    p.apply_attack_time(500, 3, false, 5);
    assert_eq!(p.next_attack_time, 12 * 60000 + 500);
    assert!(p.attack_started);
    // the floor
    p.difficulty = HARD;
    p.apply_attack_time(0, 1, false, 0);
    assert_eq!(p.next_attack_time, 3 * 60000);
}

#[test]
fn restore_rebases_the_times_and_puts_the_bounds_in_order() {
    let mut p = player(EASY);
    p.next_attack_time = 100;
    p.next_expansion_time = u32::MAX; // -1 relative
    p.rebase_attack_time(5000);
    p.rebase_expansion_time(5000);
    assert_eq!((p.next_attack_time, p.next_expansion_time), (5100, 4999));
    p.attack_frequency_min = 9;
    p.attack_frequency_max = 4;
    p.attack_frequency_floor = 20;
    p.attack_frequency_ceiling = 10;
    p.drop_off_distance = 144;
    p.after_restore(false);
    assert_eq!((p.attack_frequency_min, p.attack_frequency_max), (4, 4), "min, then the max of the new min");
    assert_eq!((p.attack_frequency_floor, p.attack_frequency_ceiling), (10, 10));
    assert_eq!(p.drop_off_distance, 144, "kept after a failed restore");
    assert!(p.regroup_pending);
    p.after_restore(true);
    assert_eq!(p.drop_off_distance, 12);
    p.after_restore(true);
    assert_eq!(p.drop_off_distance, 12, "25 and below kept");
    p.expansion_timer_easy = 6;
    p.old_expansion_timers(SaveVersion::new(1, 0));
    assert_eq!(p.expansion_timer_medium, 0);
    p.old_expansion_timers(SaveVersion::minor(229));
    assert_eq!(p.expansion_timer_medium, 0);
    p.old_expansion_timers(SaveVersion::minor(228));
    assert_eq!((p.expansion_timer_medium, p.expansion_timer_hard), (6, 6));
}

#[test]
fn center_restore_samples_each_clock_and_leaves_a_failed_deadline_relative() {
    let mut p = player(EASY);
    p.lists = Some(Box::default());
    p.island_expansion_timer_easy = 2;
    assert!(p.begin_island_expansion(u32::MAX));
    assert_eq!(p.next_island_expansion_time, 119_999);
    p.next_attack_time = 5;
    p.next_expansion_time = 7;
    p.rebase_attack_time(100);
    p.finish_center_restore(150, true);
    assert_eq!((p.next_attack_time, p.next_expansion_time), (105, 157));
    p.finish_center_restore(200, false);
    assert_eq!(p.next_expansion_time, 157);
    assert!(p.regroup_pending);
}
