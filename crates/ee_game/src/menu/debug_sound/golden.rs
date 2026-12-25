//! The debug sound panel against the real C++: a scratch driver (`build/sc10/dsu_driver.cpp`) ran the unmodified
//! `EEDSUIEvents.cpp` over a fake first selected unit (its complex unit, its class's and model's ten sounds among four
//! sound objects or none), the event's entity (a slider and its value, another control or none), the panel's value
//! labels by id (a label, another control or none) and the manager's Pop: one session of 2,000 cases, each drawing
//! that state (printed) and firing one of the 11 events (`golden_debug_sound.txt`). The replay prints what the
//! driver's fakes print for each host call. The driver relinked over `EEScreens.cpp` and this crate prints the same
//! file, and the same on seeds 2-4 at 20,000 cases.

use std::collections::BTreeMap;

use super::*;

const GOLDEN: &[u8] = include_bytes!("../golden_debug_sound.txt");

const DSU_VALUE_LABELS: [u32; 10] = [0x25e, 0x245, 0x248, 0x24b, 0x24e, 0x251, 0x254, 0x257, 0x25a, 0x25d];

#[derive(Default)]
struct World {
    out: Vec<String>,
    selection: bool,
    complex: bool,
    entity: u32,
    range: i32,
    sounds: [i32; 10],
    ids: BTreeMap<u32, u32>,
}

impl DebugSoundHost for World {
    fn selected_sound(&mut self, slider: Slider, _sim_world: &mut ee_sim::World) -> Option<SoundObjectHandle> {
        self.out.push(format!("  firstselected -> {}", self.selection as u32));
        if !self.selection || !self.complex {
            return None;
        }
        // (the driver counts its sounds from 0, and a handle of 0 is none)
        let sound = self.sounds[slider as usize];
        (sound >= 0).then(|| SoundObjectHandle::from_raw(sound as usize + 1)).flatten()
    }
    fn set_volume(&mut self, sound: SoundObjectHandle, volume: f32, _sim_world: &mut ee_sim::World) {
        self.out.push(format!("  volume {} {:08x}", sound.raw() - 1, volume.to_bits()));
    }
    fn show_value(&mut self, slider: Slider, value: i32) {
        let id = DSU_VALUE_LABELS[slider as usize];
        let kind = self.ids[&id];
        self.out.push(format!("  controlbyid 22 {id} -> {kind}"));
        if kind == 1 {
            self.out.push(format!("  text 1 '{value}' 1"));
        }
    }
    fn close(&mut self, _sim_world: &mut ee_sim::World) {
        self.out.push("  pop".into());
    }
}

#[test]
fn golden_debug_sound() {
    let sim_world = &mut ee_sim::World::new();
    let text = String::from_utf8(GOLDEN.to_vec()).unwrap().replace("\r\n", "\n");
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 2000);
    let mut sorted_ids: Vec<u32> = DSU_VALUE_LABELS.to_vec();
    sorted_ids.sort();
    let mut events = std::collections::BTreeSet::new();
    let mut volumes = 0;
    for (n, case) in cases.iter().enumerate() {
        let id: u32 = case[0].split(' ').nth(3).unwrap().parse().unwrap();
        events.insert(id);
        // state selection S complex C entity E range R sounds x10 ids x10
        let t: Vec<&str> = case[1].split_whitespace().collect();
        let mut w = World {
            selection: t[2] == "1",
            complex: t[4] == "1",
            entity: t[6].parse().unwrap(),
            range: t[8].parse::<i64>().unwrap() as i32,
            ..Default::default()
        };
        for k in 0..10 {
            w.sounds[k] = t[10 + k].parse().unwrap();
            w.ids.insert(sorted_ids[k], t[21 + k].parse().unwrap());
        }
        let range = (w.entity == 1).then_some(w.range);
        execute(&mut w, Command::of_control(id, range).unwrap(), sim_world);
        volumes += w.out.iter().filter(|l| l.starts_with("  volume")).count();
        // (an event has no result)
        let expected: Vec<_> = case[2..].iter().copied().filter(|line| !line.starts_with("  result ")).collect();
        assert_eq!(w.out, expected, "case {n} ({})", case[0]);
    }
    assert_eq!(events.len(), 11);
    assert!(volumes > 200);
}
