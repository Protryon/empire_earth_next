//! The loading screen against the real C++: a scratch driver (`build/sc11/ss_driver.cpp`) ran the unmodified
//! `EEUIESSEOpen.cpp` over a fake form 23 (labels, status bars with their vertex arrays, background 0x84), the lobby
//! options' 16 slots (type, colour, local flag, name) and read lock, the communications' human count, the decryption
//! (`D:` and the first six characters), the registered name and the player colours: one session of 2,000 cases, each
//! drawing that state (printed) and firing the open event (`golden_splash.txt`). The replay prints what the driver's
//! fakes print for each host call. The driver relinked over `EEScreens.cpp` and this crate prints the same file, and
//! the same on seeds 2-4 at 20,000 cases.

use super::*;

const GOLDEN: &[u8] = include_bytes!("../golden_splash.txt");

/// The decryption's input per text (the original's encrypted lines).
const TITLE: &str = "B7B2265DB7B2265D2C11B5F7AC114576B5A95DCC84F90596C4116DB6D6B115C626B327BEB7B274D5";
const COPYRIGHT: &str =
    "B7B227FDB7B227FD1CC12D1714F15D2EFC610D9EB419BD94242B2506FCD147BEA49B253E24C9BD96AC19859696B327BEB7B25FB5";

#[derive(Default)]
struct World {
    out: Vec<String>,
    humans: u32,
    slots: Vec<(u32, u32, bool, String)>,
    local: i64,
}

fn bits_of(colour: [f32; 3]) -> String {
    format!("{:08x} {:08x} {:08x}", colour[0].to_bits(), colour[1].to_bits(), colour[2].to_bits())
}

impl SplashHost for World {
    fn lock_options(&mut self, _: &mut ee_sim::World) {
        self.out.push("  readlock".into());
    }
    fn unlock_options(&mut self, _: &mut ee_sim::World) {
        self.out.push("  readunlock".into());
    }
    fn human_count(&mut self, _: &mut ee_sim::World) -> u32 {
        self.humans
    }
    fn slot(&mut self, index: u32, _: &mut ee_sim::World) -> SplashSlot {
        let (kind, _, local, _) = &self.slots[index as usize];
        SplashSlot { kind: PlayerKind::from_number(*kind as u32), local: *local }
    }
    fn set_local_row(&mut self, row: u32, _: &mut ee_sim::World) {
        self.local = row as i64;
    }
    fn show(&mut self, control: Control, _: &mut ee_sim::World) {
        let control = control.number();
        self.out.push(format!("  mode {control} 1"));
    }
    fn init_bar(&mut self, bar: Control, player_slot: Option<u32>, _: &mut ee_sim::World) {
        let bar = bar.number();
        self.out.push(format!("  opacity {bar} {:08x}", 1.0f32.to_bits()));
        if let Some(slot) = player_slot {
            let colour = self.slots[slot as usize].1;
            self.out.push(format!("  playercolor {colour}"));
            let i = (colour & 15) as f32;
            let rgb = [i * 0.0625, 1.0 - i * 0.0625, (colour & 15) as f32 % 3.0 * 0.5];
            self.out.push(format!("  color {bar} {}", bits_of(rgb)));
        } else {
            self.out.push(format!("  color {bar} {}", bits_of([1.0; 3])));
        }
        self.out.push(format!("  value {bar} 0"));
    }
    fn layout_rows(&mut self, rows: Option<u32>) {
        self.out.push("  background 84".into());
        if let Some(rows) = rows {
            // the number of the last row's name
            let label = rows + 3;
            let bottom = 10.25f32 * label as f32 + 7.75 + 3.0;
            self.out.push(format!(
                "  bgrect {:08x} {:08x} {:08x} {:08x}",
                5.0f32.to_bits(),
                6.0f32.to_bits(),
                300.0f32.to_bits(),
                bottom.to_bits()
            ));
        }
        self.out.push(format!("  bgvisible {}", u8::from(rows.is_some())));
    }
    fn text(&mut self, which: SplashText, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        let decrypt = |out: &mut Vec<String>, text: &str| {
            out.push(format!("  decrypt '{text}'"));
            format!("D:{}", &text[..6]).into_bytes()
        };
        match which {
            SplashText::Title => decrypt(&mut self.out, TITLE),
            SplashText::Copyright => decrypt(&mut self.out, COPYRIGHT),
            SplashText::RegisteredName => "Max \u{c9}".as_bytes().to_vec(),
            SplashText::SlotName(arg) => self.slots[arg as usize].3.clone().into_bytes(),
        }
    }
    fn label(&mut self, control: Control, text: &[u8], _sim_world: &mut ee_sim::World) {
        let arg = control.number();
        self.out.push(format!("  text {arg} '{}' 1", String::from_utf8(text.to_vec()).unwrap()));
    }
}

#[test]
fn golden_splash() {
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
    let mut rows = 0;
    for (n, case) in cases.iter().enumerate() {
        // state humans H slots type,colour,local,'name' x16
        let state = case[1];
        let humans: u32 = state.split(' ').nth(4).unwrap().parse().unwrap();
        let slots_text = &state[state.find(" slots ").unwrap() + 7..];
        let mut slots = Vec::new();
        for slot in slots_text.split(' ').fold(Vec::<String>::new(), |mut acc, t| {
            // names may hold spaces: a token without the closing quote continues the previous one
            match acc.last_mut() {
                Some(last) if last.matches('\'').count() == 1 => {
                    last.push(' ');
                    last.push_str(t);
                }
                _ => acc.push(t.to_string()),
            }
            acc
        }) {
            let mut parts = slot.splitn(4, ',');
            let kind: u32 = parts.next().unwrap().parse().unwrap();
            let colour: u32 = parts.next().unwrap().parse().unwrap();
            let local = parts.next().unwrap() == "1";
            let name = parts.next().unwrap().trim_matches('\'').to_string();
            slots.push((kind, colour, local, name));
        }
        assert_eq!(slots.len(), 16, "case {n}");
        let mut w = World { humans, slots, local: -7, ..Default::default() };
        open(&mut w, sim_world);
        rows += w.out.iter().filter(|l| l.starts_with("  value")).count();
        w.out.push(format!("  result 0 local {}", w.local));
        assert_eq!(w.out, &case[2..], "case {n}");
    }
    assert!(rows > 5000);
}

#[test]
fn observer_before_local_player_takes_a_row_and_no_player_colour() {
    let mut session = World { humans: 2, slots: vec![Default::default(); 16], local: -1, ..Default::default() };
    session.slots[1] = (2, 7, false, "watch".into());
    session.slots[4] = (1, 3, true, "local".into());
    open(&mut session, &mut ee_sim::World::new());
    assert_eq!(session.local, 1);
    assert_eq!(session.out.first().unwrap(), "  readlock");
    assert_eq!(session.out.last().unwrap(), "  readunlock");
    let colours: Vec<_> =
        session.out.iter().filter(|line| line.starts_with("  playercolor")).map(String::as_str).collect();
    assert_eq!(colours, ["  playercolor 3"]);
}
