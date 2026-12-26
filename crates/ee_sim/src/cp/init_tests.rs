use super::*;
use crate::ids::ClassId;

/// A table whose record k has value1 k * 10 + 1, value2 k * 10 + 2 and the float k + 0.25.
fn table() -> Vec<EeCpBehavior> {
    (0..EE_CP_BEHAVIORS)
        .map(|k| EeCpBehavior {
            index: k as i32,
            int_value1: k as i32 * 10 + 1,
            int_value2: k as i32 * 10 + 2,
            float_value: k as f32 + 0.25,
            ..Default::default()
        })
        .collect()
}

fn run(difficulty: i32, player: u8, cheat: bool) -> EeCpFields {
    let t = table();
    let mut f = EeCpFields { lcc4: 77, ..Default::default() };
    init(&mut f, &t, difficulty, crate::ids::PlayerId::new(player).unwrap(), cheat);
    f
}

#[test]
fn the_values_are_the_cpp_lines_over_the_table() {
    let f = run(2, 13, true);
    // EEComputerPlayer::Init's lines, by hand
    assert_eq!(f.difficulty, 2);
    assert_eq!(f.seed, 3); // the player id % 10
    assert!(f.is_cheating && f.can_attack && f.active && f.can_build && f.is_citizen_percentage_set);
    assert!(!f.is_started && !f.ignore_others && !f.replace_on_load && !f.attack_started);
    assert_eq!(
        [f.favorite_land_type, f.favorite_sea_type, f.favorite_air_type, f.favorite_space_type],
        [20, 242, 72, 730].map(ClassId::new)
    );
    // record 4 (troops to assist allies): value1 * 60000, value2 * 60000, (long)float * 60000
    assert_eq!(
        (f.assist_allies_delay_easy, f.assist_allies_delay_medium, f.assist_allies_delay_hard),
        (41 * 60000, 42 * 60000, 4 * 60000)
    );
    // record 52 (carrier usage): value1, float, value2 * 0.01f
    assert_eq!(f.carrier_max_per_group, 521);
    assert_eq!(f.carrier_pop_percentage, 52.25);
    assert_eq!(f.carrier_chance, 522.0f32 * 0.01);
    // record 13 (attack group size): min value1, max value2
    assert_eq!((f.attack_group_size_min, f.attack_group_size_max), (131, 132));
    // the attack frequency's bounds read record 21 (Attack Frequency Boundary), the delay's record 19 (Attack
    // Frequency Boundaries)
    assert_eq!((f.attack_frequency_floor, f.attack_frequency_ceiling), (211, 212));
    assert_eq!((f.attack_delay_floor, f.attack_delay_ceiling), (191, 192));
    // records 17 and 16, 79 by number
    assert_eq!((f.ld78, f.ld7c), (171, 161));
    assert_eq!(f.fc38, 79.25);
    // (long)float times 60000 (record 1's float is 1.25: 1)
    assert_eq!(f.initial_attack_delay_min, 11);
    // the drop-off distance's root: record 14's value1 is 141, sqrt 11.87.. rounds to 12
    assert_eq!(f.drop_off_distance, 12);
    // a float field from value2 * 0.01f (record 12: the military count weight from value1, the workers' value2)
    assert_eq!((f.military_count_weight, f.worker_count_weight), (121.0f32 * 0.01, 122.0f32 * 0.01));
    // the constants
    assert_eq!((f.ld48, f.ld4c, f.ld50, f.ld54), (1, 1, 1, 1));
    assert_eq!((f.lf14, f.lf18, f.lf1c, f.lf20), (-1, -1, -1, -1));
    // a member Init does not set starts at 0
    assert_eq!(f.lcc4, 0);
}

#[test]
fn the_difficulty_and_the_cheat_are_the_caller_s() {
    let f = run(0, 10, false);
    assert_eq!((f.difficulty, f.seed), (0, 0));
    assert!(!f.is_cheating);
}
