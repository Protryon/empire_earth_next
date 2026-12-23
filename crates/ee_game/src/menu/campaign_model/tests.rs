use super::*;

/// The string ids equal the language table's (`ee_base::string_ids`).
#[test]
fn string_ids() {
    let id = |name: &str| -> u32 { ee_base::string_ids::by_name(name).unwrap_or_else(|| panic!("{name}")) };
    assert_eq!(id("string_ids::IDS_CAMPAIGN_MUST_HAVE_AT_LEAST"), string_ids::IDS_CAMPAIGN_MUST_HAVE_AT_LEAST);
    assert_eq!(
        id("string_ids::IDS_YOU_MUST_ENTER_NAME_FOR_YOUR_CAMPAIGN"),
        string_ids::IDS_YOU_MUST_ENTER_NAME_FOR_YOUR_CAMPAIGN
    );
    assert_eq!(id("string_ids::IDS_EECAMPAIGN"), string_ids::IDS_EECAMPAIGN);
    assert_eq!(id("string_ids::IDS_SETUP_NONE_PROVIDED"), string_ids::IDS_SETUP_NONE_PROVIDED);
    assert_eq!(id("string_ids::IDS_SETUP_NONE_PROVIDED_1BD3"), string_ids::IDS_SETUP_NONE_PROVIDED_1BD3);
    assert_eq!(id("string_ids::IDS_NO_DESCRIPTION_PROVIDED"), string_ids::IDS_NO_DESCRIPTION_PROVIDED);
    assert_eq!(id("string_ids::IDS_CAMPAIGN_COULDNT_BE_DELETED"), string_ids::IDS_CAMPAIGN_COULDNT_BE_DELETED);
}

#[test]
fn extension_boundaries_follow_characters_and_stop_at_the_first_nul() {
    assert_eq!(strip_extension("灯台.SSA\0backup".as_bytes(), b".ssa"), "灯台".as_bytes());
    assert_eq!(strip_extension("灯台.x\0.ssa".as_bytes(), b".ssa"), "灯台.x\0.ssa".as_bytes());
    assert_eq!(strip_extension("x.Été".as_bytes(), ".été".as_bytes()), b"x");
    assert_eq!(strip_extension(b"X.SSA", b".SSA"), b"X.SSA");
    assert_eq!(strip_extension(b"\xff.SSA", b".ssa"), b"\xff");
}

#[test]
fn extensions() {
    assert_eq!(strip_extension(b"Rome.ssa", b".ssa"), b"Rome");
    assert_eq!(strip_extension(b"Rome.SSA", b".ssa"), b"Rome");
    assert_eq!(strip_extension(b".ssa", b".ssa"), b".ssa"); // four characters: kept
    assert_eq!(strip_extension(b"ab", b".ssa"), b"ab");
    assert_eq!(strip_extension("été.SCN".as_bytes(), b".scn"), "été".as_bytes());
    assert_eq!(strip_extension("été.scnx".as_bytes(), b".scn"), "été.scnx".as_bytes());
    assert_eq!(strip_extension("ééé.x".as_bytes(), b".scn"), "ééé.x".as_bytes());
}

#[test]
fn lines() {
    let l = vec![b"a".to_vec(), Vec::new(), "é".as_bytes().to_vec()];
    assert_eq!(split_lines(&join_lines(&l)), l);
    assert!(split_lines(b"").is_empty());
    assert_eq!(split_lines(b"tail"), Vec::<Vec<u8>>::new());
}

/// A campaign kept in memory: scenarios and fields, the disk answering nothing.
#[derive(Default)]
struct Fake {
    scenarios: Vec<Vec<u8>>,
    fields: [Vec<u8>; 7],
}

impl CampaignModelHost for Fake {
    fn string(&mut self, _: u32) -> (i32, Vec<u8>) {
        (0, b"S".to_vec())
    }
    fn field(&mut self, field: Field) -> Vec<u8> {
        self.fields[field as usize].clone()
    }
    fn set_field(&mut self, field: Field, text: &[u8]) {
        self.fields[field as usize] = text.to_vec();
    }
    fn scenarios(&mut self) -> Vec<Vec<u8>> {
        self.scenarios.clone()
    }
    fn set_scenarios(&mut self, lines: &[Vec<u8>]) {
        self.scenarios = lines.to_vec();
    }
    fn delete(&mut self, _: &[u8]) -> bool {
        true
    }
    fn load(&mut self, _: &[u8], _: &mut ee_sim::World) -> (bool, Vec<u8>) {
        unreachable!()
    }
    fn save(&mut self, _: &mut ee_sim::World) -> (bool, Vec<u8>) {
        unreachable!()
    }
    fn list(&mut self, _: &mut ee_sim::World) -> (bool, Vec<u8>, Vec<Vec<u8>>) {
        unreachable!()
    }
    fn reset_begin(&mut self) {
        unreachable!()
    }
    fn files(&mut self, _: Directory) -> Vec<Vec<u8>> {
        unreachable!()
    }
    fn extension(&mut self, _: Directory) -> Vec<u8> {
        unreachable!()
    }
    fn built_in(&mut self, _: &[u8], _: &mut ee_sim::World) -> bool {
        unreachable!()
    }
    fn check(&mut self, _: bool, _: &[u8]) -> bool {
        unreachable!()
    }
    fn reset_end(&mut self) {
        unreachable!()
    }
}

fn names(v: &[&str]) -> Vec<Vec<u8>> {
    v.iter().map(|s| s.as_bytes().to_vec()).collect()
}

#[test]
fn scenario_moves() {
    let mut h = Fake { scenarios: names(&["a", "b", "c", "d"]), ..Fake::default() };
    let mut m = CampaignModel { available: names(&["x", "z"]), ..CampaignModel::default() };
    assert!(m.move_scenario(&mut h, b"a", 2));
    assert_eq!(h.scenarios, names(&["b", "a", "c", "d"]));
    assert!(m.move_scenario(&mut h, b"d", -3));
    assert_eq!(h.scenarios, names(&["d", "b", "a", "c"]));
    assert!(!m.move_scenario(&mut h, b"d", -1));
    assert!(!m.move_scenario(&mut h, b"c", 1));
    assert!(m.move_scenario(&mut h, b"b", 0));
    assert!(!m.move_scenario(&mut h, b"q", 1));
    assert!(m.remove_scenario(&mut h, b"b"));
    assert_eq!(m.available, names(&["b", "x", "z"]));
    assert!(m.add_scenario(&mut h, b"z"));
    assert_eq!(h.scenarios, names(&["d", "a", "c", "z"]));
    assert!(!m.add_scenario(&mut h, b"z"));
    assert!(m.password_entered);
    m.campaigns = names(&["Mine", "Other"]);
    assert!(m.delete(&mut h, b"Mine.ssa"));
    assert_eq!(m.campaigns, names(&["Other"]));
    assert!(!m.password_entered);
}

#[test]
fn locks() {
    let mut h = Fake::default();
    let mut m = CampaignModel::default();
    assert!(m.unlocked(&mut h));
    h.fields[6] = b"pw".to_vec();
    assert!(!m.unlocked(&mut h));
    m.set_field(&mut h, Field::Password, b"pw");
    assert!(m.unlocked(&mut h) && m.password_entered);
    assert_eq!(m.field(&mut h, Field::Password), b"pw");
    assert_eq!(m.new_campaign(&mut h), 0);
    assert!(m.is_new && !m.password_entered && m.password.is_empty());
    assert_eq!(h.fields[Field::Name as usize], b"S");
}

/// A recorded session: the new driver's host log (`build/sb1/cem_driver.cpp` over the new `EEScreens.cpp`, whose
/// fakes printed the same as over the original model): each model op (`M kind which arg text`), the host calls it
/// made (`H op a text answer`, `T which arg bytes`) and its answer (`R`). Replayed from a fresh model: the same host
/// calls in the same order and the same answers.
#[test]
fn replays_the_golden() {
    let sim_world = &mut ee_sim::World::new();
    let golden = include_str!("golden.txt");
    let hex = |s: &str| -> Vec<u8> {
        let s = &s[1..];
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    };
    struct Replay<'a> {
        lines: std::iter::Peekable<std::slice::Iter<'a, Vec<&'a str>>>,
        hex: &'a dyn Fn(&str) -> Vec<u8>,
    }
    impl Replay<'_> {
        fn expect_call(&mut self, op: u32, a: u32, text: &[u8]) -> u32 {
            let l = self.lines.next().expect("a host call past the golden");
            assert_eq!(l[0], "H", "{l:?} for call {op} {a}");
            assert_eq!((l[1].parse::<u32>().unwrap(), l[2].parse::<u32>().unwrap()), (op, a), "{l:?}");
            assert_eq!((self.hex)(l[3]), text, "{l:?}");
            l[4].parse().unwrap()
        }
        fn expect_text(&mut self, which: u32, arg: u32) -> Vec<u8> {
            let l = self.lines.next().expect("a host text past the golden");
            assert_eq!(l[0], "T", "{l:?} for text {which} {arg}");
            assert_eq!((l[1].parse::<u32>().unwrap(), l[2].parse::<u32>().unwrap()), (which, arg), "{l:?}");
            (self.hex)(l[3])
        }
    }
    // The numeric IDs and packed lists belong only to the recorded fixture.
    impl CampaignModelHost for Replay<'_> {
        fn string(&mut self, id: u32) -> (i32, Vec<u8>) {
            (self.expect_call(0, id, b"") as i32, self.expect_text(2, 0))
        }
        fn field(&mut self, field: Field) -> Vec<u8> {
            self.expect_text(0, field as u32)
        }
        fn set_field(&mut self, field: Field, text: &[u8]) {
            self.expect_call(1, field as u32, text);
        }
        fn scenarios(&mut self) -> Vec<Vec<u8>> {
            split_lines(&self.expect_text(1, 0))
        }
        fn set_scenarios(&mut self, lines: &[Vec<u8>]) {
            self.expect_call(2, 0, &join_lines(lines));
        }
        fn delete(&mut self, name: &[u8]) -> bool {
            self.expect_call(6, 0, name) != 0
        }
        fn load(&mut self, name: &[u8], _: &mut ee_sim::World) -> (bool, Vec<u8>) {
            (self.expect_call(3, 0, name) != 0, self.expect_text(2, 0))
        }
        fn save(&mut self, _: &mut ee_sim::World) -> (bool, Vec<u8>) {
            (self.expect_call(4, 0, b"") != 0, self.expect_text(2, 0))
        }
        fn list(&mut self, _: &mut ee_sim::World) -> (bool, Vec<u8>, Vec<Vec<u8>>) {
            (self.expect_call(5, 0, b"") != 0, self.expect_text(2, 0), split_lines(&self.expect_text(3, 0)))
        }
        fn reset_begin(&mut self) {
            self.expect_call(7, 0, b"");
        }
        fn files(&mut self, dir: Directory) -> Vec<Vec<u8>> {
            self.expect_call(8, dir as u32, b"");
            split_lines(&self.expect_text(4, 0))
        }
        fn extension(&mut self, dir: Directory) -> Vec<u8> {
            self.expect_text(5, dir as u32)
        }
        fn built_in(&mut self, name: &[u8], _: &mut ee_sim::World) -> bool {
            self.expect_call(9, 0, name) != 0
        }
        fn check(&mut self, quiet: bool, name: &[u8]) -> bool {
            self.expect_call(10, quiet as u32, name) != 0
        }
        fn reset_end(&mut self) {
            self.expect_call(11, 0, b"");
        }
    }
    let rows: Vec<Vec<&str>> = golden.lines().map(|l| l.split(' ').collect()).collect();
    let mut replay = Replay { lines: rows.iter().peekable(), hex: &hex };
    let mut model = CampaignModel::default();
    let mut ops = 0;
    while let Some(l) = replay.lines.next() {
        assert_eq!(l[0], "M", "{l:?}");
        let (kind, which, arg) =
            (l[1].parse::<u32>().unwrap(), l[2].parse::<u32>().unwrap(), l[3].parse::<u32>().unwrap());
        let text = hex(l[4]);
        let field = match arg {
            0 => Field::Name,
            1 => Field::Author,
            2 => Field::Email,
            3 => Field::Background,
            4 => Field::Civilization,
            5 => Field::Description,
            _ => Field::Password,
        };
        let encode = |t: Vec<u8>| format!("x{}", t.iter().map(|b| format!("{b:02x}")).collect::<String>());
        let answer = if kind == 1 {
            encode(match which {
                768 => model.field(&mut replay, field),
                769 => {
                    let list = match arg {
                        0 => CampaignList::Campaigns,
                        1 => CampaignList::Available,
                        2 => CampaignList::Scenarios,
                        _ => CampaignList::ScenarioList,
                    };
                    join_lines(&model.list(&mut replay, list, sim_world))
                }
                770 => model.error.clone(),
                _ => panic!("unknown text {l:?}"),
            })
        } else {
            match (kind, which) {
                (0, 802) => {
                    model.reset(&mut replay, sim_world);
                    0u32
                }
                (0, 803) => model.new_campaign(&mut replay) as u32,
                (0, 804) => model.unlocked(&mut replay) as u32,
                (0, 805) => model.password_entered as u32,
                (0, 806) => model.save(&mut replay, sim_world) as u32,
                (0, 812) => model.list_ok as u32,
                (2, 772) => {
                    model.set_field(&mut replay, field, &text);
                    0
                }
                (2, 773) => model.add_scenario(&mut replay, &text) as u32,
                (2, 774) => model.remove_scenario(&mut replay, &text) as u32,
                (2, 775) => model.move_scenario(&mut replay, &text, arg as i32) as u32,
                (2, 776) => model.delete(&mut replay, &text) as u32,
                (2, 777) => model.load(&mut replay, &text, sim_world) as u32,
                _ => panic!("unexpected fixture {l:?}"),
            }
            .to_string()
        };
        let r = replay.lines.next().expect("the answer");
        assert_eq!(r[0], "R", "{r:?}");
        assert_eq!(answer, r[1], "op {ops}: {l:?}");
        ops += 1;
    }
    assert!(ops > 1000, "{ops} ops");
}
