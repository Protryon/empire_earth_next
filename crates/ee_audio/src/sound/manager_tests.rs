use super::*;
use crate::sound::fake::Fake;

fn loaded(h: &mut Fake, m: &mut SoundManager, name: &str, cat: u32, max: u32, len: u32) -> SampleId {
    h.add_file(name, len, 1000);
    m.load(h, name.as_bytes(), CategoryId(cat), max).expect("a file of the fake's")
}

#[test]
fn new_gives_every_category_every_channel() {
    let m = SoundManager::new(3, 8);
    assert_eq!(m.channels.len(), 8);
    for c in &m.categories {
        let c = c.unwrap();
        assert_eq!((c.max_instances, c.number_of_instances, c.priority, c.percentage), (8, 0, LOWEST_PRIORITY, 1.0));
    }
}

#[test]
fn category_percentage_rounds_half_even_and_keeps_one_channel() {
    let mut m = SoundManager::new(1, 5);
    assert_eq!(m.set_category_percentage(CategoryId(0), 0.5), 2); // 2.5 -> 2
    assert_eq!(m.set_category_percentage(CategoryId(0), 0.7), 4); // 3.5 -> 4
    assert_eq!(m.set_category_percentage(CategoryId(0), 0.0), 1);
    assert_eq!(m.set_category_priority(CategoryId(0), 3), Ok(()));
    assert_eq!(m.set_category_priority(CategoryId(7), 3), Err(SoundError::NoCategory));
    assert_eq!(m.category_priority(Some(CategoryId(0))), 3);
    assert_eq!(m.category_priority(Some(CategoryId(9))), LOWEST_PRIORITY);
}

#[test]
fn load_refuses_bad_arguments_and_missing_files() {
    let mut h = Fake::default();
    let mut m = SoundManager::new(2, 4);
    assert_eq!(m.load(&mut h, b"none.wav", CategoryId(0), 1), None);
    h.add_file("a.wav", 100, 1000);
    assert_eq!(m.load(&mut h, b"a.wav", CategoryId(2), 1), None);
    assert_eq!(m.load(&mut h, b"a.wav", CategoryId(0), 0), None);
    assert_eq!(m.load(&mut h, b"a.wav", CategoryId(0), 9), Some(SampleId(0)));
    // at most one instance per channel; a reload adds a load, not a sound
    assert_eq!(m.sounds[0].instances.as_ref().unwrap().len(), 4);
    assert_eq!(m.load(&mut h, b"a.wav", CategoryId(0), 1), Some(SampleId(0)));
    assert_eq!(m.sounds[0].load_count, 2);
    assert_eq!(h.live_nodes(), 4);
}

#[test]
fn a_sound_on_the_first_channel_is_playing() {
    let mut h = Fake::default();
    let mut m = SoundManager::new(1, 4);
    let s = loaded(&mut h, &mut m, "a.wav", 0, 1, 100);
    let n = m.play(&mut h, s, 0.5, 0.0, 1.0, false).unwrap();
    assert_eq!(h.node(n).place, Place::On(0));
    assert!(SoundManager::node_is_playing(&h, n));
    let id = h.node(n).instance_id.unwrap();
    m.stop(&mut h, id, false);
    assert!(!SoundManager::node_is_playing(&h, n));
}

#[test]
fn play_takes_free_channels_then_replaces_the_quietest_one_shot() {
    let mut h = Fake::default();
    let mut m = SoundManager::new(1, 4);
    let s = loaded(&mut h, &mut m, "a.wav", 0, 2, 100);
    let a = m.play(&mut h, s, 0.005, 0.0, 1.0, false).unwrap();
    let b = m.play(&mut h, s, 0.002, 0.0, 1.0, false).unwrap();
    h.node_dereference(a);
    h.node_dereference(b);
    assert_eq!(m.channels.iter().flatten().count(), 2);
    // both instances in use: the quieter one (b, channel 1) is dumped and replayed
    let c = m.play(&mut h, s, 0.5, 0.0, 1.0, false).unwrap();
    assert_eq!(h.node(c).place, Place::On(1));
    assert_eq!(h.node(c).instance_id, Some(InstanceId(2)));
    h.node_dereference(c);
    // a silent one-shot is not played at all
    assert!(m.play(&mut h, s, 0.0, 0.0, 1.0, false).is_none());
    assert!(m.play(&mut h, SampleId(9), 1.0, 0.0, 1.0, false).is_none());
    let counts = PlayCounts { asked: 3, played: 2, replaced: 1, paused: 0, dropped: 0 };
    assert_eq!(m.play_counts().collect::<Vec<_>>(), [(s, counts)]);
}

#[test]
fn looping_without_a_channel_waits_paused_and_the_scavenger_starts_it() {
    let mut h = Fake::default();
    let mut m = SoundManager::new(1, 1);
    let s = loaded(&mut h, &mut m, "a.wav", 0, 1, 100);
    let t = loaded(&mut h, &mut m, "b.wav", 0, 1, 100);
    let a = m.play(&mut h, s, 0.5, 0.0, 1.0, false).unwrap();
    let b = m.play(&mut h, t, 0.5, 0.0, 1.0, true).unwrap();
    assert_eq!(h.node(b).place, Place::Paused);
    assert!(h.node(b).sample.is_some());
    assert_eq!(m.paused, vec![b]);
    assert_eq!(m.paused_instances.get(&h.node(b).instance_id.unwrap()), Some(&b));
    let counts = PlayCounts { asked: 1, paused: 1, ..Default::default() };
    assert!(m.play_counts().any(|of| of == (t, counts)));
    // the one-shot ends: the scavenger frees its channel and starts the looping sound there
    h.set_state(h.channel_of(h.node(a).sample.unwrap()).unwrap(), ChannelState::Idle);
    m.scavenge(&mut h, false);
    assert_eq!(h.node(b).place, Place::On(0));
    assert!(m.paused.is_empty() && m.paused_instances.is_empty());
    assert_eq!(m.channels[0], Some(b));
    // muted: the looping sound goes back to the queue and stays there
    m.scavenge(&mut h, true);
    assert_eq!(m.paused, vec![b]);
    m.scavenge(&mut h, true);
    assert_eq!(m.paused, vec![b]);
    h.node_dereference(a);
    h.node_dereference(b);
}

#[test]
fn stop_and_unload_release_every_reference() {
    let mut h = Fake::default();
    let mut m = SoundManager::new(1, 2);
    let s = loaded(&mut h, &mut m, "a.wav", 0, 2, 100);
    let a = m.play(&mut h, s, 0.5, 0.0, 1.0, true).unwrap();
    let id = h.node(a).instance_id.unwrap();
    assert!(m.is_looping(&h, id));
    m.stop(&mut h, id, false);
    assert!(m.channels.iter().all(|c| c.is_none()));
    assert_eq!(m.categories[0].unwrap().number_of_instances, 0);
    h.node_dereference(a);
    assert_eq!(m.unload(&mut h, s), Ok(()));
    assert_eq!(h.live_nodes(), 0);
    assert_eq!(h.live_samples(), 0);
    assert_eq!(m.unload(&mut h, s), Err(SoundError::Failed));
    assert_eq!(m.unload(&mut h, SampleId(5)), Err(SoundError::Failed));
}

#[test]
fn queries_without_an_instance_give_the_defaults() {
    let mut h = Fake::default();
    let m = SoundManager::new(1, 2);
    let id = InstanceId(3);
    assert!(!m.is_looping(&h, id) && !m.is_playing(&h, id));
    assert_eq!((m.pan(&h, id), m.pitch(&h, id), m.volume(&h, id)), (0.0, 1.0, 1.0));
    assert_eq!((m.sample_id(&h, id), m.sample_rate(&h, id)), (None, 0));
    let nothing = PlayTime::Milliseconds(0);
    assert_eq!((m.time_left_of(&mut h, id), m.total_play_time_of(&mut h, SampleId(3))), (nothing, nothing));
    assert_eq!(m.set_volume(&mut h, id, 0.5), Ok(()));
}

#[test]
fn the_engine_s_none_is_no_id() {
    assert_eq!((SampleId::from_raw(u32::MAX), InstanceId::from_raw(u32::MAX)), (None, None));
    assert_eq!(SampleId::from_raw(0).map(SampleId::raw), Some(0));
    assert_eq!(InstanceId::from_raw(7).map(InstanceId::raw), Some(7));
    let mut m = SoundManager::new(1, 1);
    m.next_instance_id = InstanceId(u32::MAX - 1);
    let ids: Vec<u32> = (0..3).map(|_| m.take_instance_id().raw()).collect();
    assert_eq!(ids, [u32::MAX - 1, 0, 1], "never the engine's none");
}

#[test]
fn set_max_channels_rebuilds_the_channels() {
    let mut h = Fake::default();
    let mut m = SoundManager::new(2, 4);
    m.set_category_percentage(CategoryId(1), 0.5);
    assert_eq!(m.set_max_channels(&mut h, 0), Err(SoundError::Failed));
    assert_eq!(m.set_max_channels(&mut h, 4), Ok(()));
    assert_eq!(m.set_max_channels(&mut h, 10), Ok(()));
    assert_eq!(m.channels.len(), 10);
    assert_eq!(m.categories[0].unwrap().max_instances, 10);
    assert_eq!(m.categories[1].unwrap().max_instances, 5);
}

#[test]
fn random_offsets_follow_the_manager_s_own_series() {
    // URandom(0) -> seed 1, the generator's first value times the length, rounded half to even
    let mut h = Fake::default();
    let mut m = SoundManager::new(1, 1);
    let s = loaded(&mut h, &mut m, "a.wav", 0, 1, 1000);
    let n = m.play(&mut h, s, 1.0, 0.0, 1.0, true).unwrap();
    let mut r = URandom::new(0);
    let want = float_to_long(r.generate() * 1000.0) as u32;
    assert_eq!(h.offset_of(h.node(n).sample.unwrap()), Some(want));
    h.node_dereference(n);
}
