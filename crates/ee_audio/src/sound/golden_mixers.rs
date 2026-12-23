//! The mixers' golden scenarios: `golden_mixers.txt` is what the real C++ `SEMixer.cpp` and `Sound Engine.cpp`
//! (as they were before the move) printed over a fake plug-in table of up to four sound modules (each with its own
//! validity and SPIM results) and a fake conductor: the start, `UseMixer`, `GetMixer`, deleting a mixer and the
//! shutdown. Here the same ops run against [`mixers`] with a fake host printing what the fake plug-ins and the
//! C++ constructor and destructor print, and the whole text must come out the same.

use std::fmt::Write;

use crate::sound::mixers::{self, EngineHost, Host, MixerId, ModuleStep};

#[derive(Default)]
struct Fake {
    out: String,
    /// The mixers in creation order.
    mixers: Vec<MixerId>,
    active: Option<MixerId>,
    modules: usize,
    next: usize,
    current: usize,
    valid: [bool; 4],
    act: [i32; 4],
    deact: [i32; 4],
    cs: [i32; 4],
}

/// A mixer handle is its module's index plus one (mixers of one module never coexist here).
fn label(m: MixerId) -> usize {
    m.raw() - 1
}

impl Host for Fake {
    fn active(&self) -> Option<MixerId> {
        self.active
    }
    fn set_active(&mut self, m: Option<MixerId>) {
        self.active = m;
    }
    fn stop_music(&mut self, m: MixerId) -> bool {
        let k = label(m);
        writeln!(self.out, "conductor_state {k} 0 -> {}", self.cs[k]).unwrap();
        self.cs[k] == mixers::OK
    }
    fn activate(&mut self, m: MixerId) -> bool {
        let k = label(m);
        writeln!(self.out, "activate {k} -> {}", self.act[k]).unwrap();
        self.act[k] == mixers::OK
    }
    fn deactivate(&mut self, m: MixerId) -> bool {
        let k = label(m);
        writeln!(self.out, "deactivate {k} -> {}", self.deact[k]).unwrap();
        self.deact[k] == mixers::OK
    }
}

impl Fake {
    fn mixer(&self, index: usize) -> Option<MixerId> {
        self.mixers.get(index).copied()
    }
    fn module(&mut self, first: bool) -> ModuleStep {
        if first {
            self.next = 0;
        }
        if self.next >= self.modules {
            self.out.push_str("module -> none\n");
            return ModuleStep::End;
        }
        self.current = self.next;
        self.next += 1;
        writeln!(self.out, "module -> {}", self.current).unwrap();
        ModuleStep::Found
    }
}

impl EngineHost for Fake {
    fn first_module(&mut self) -> ModuleStep {
        self.module(true)
    }
    fn next_module(&mut self) -> ModuleStep {
        self.module(false)
    }
    fn create_mixer(&mut self) -> MixerId {
        // the constructor: registered, then the plug-in initialised
        let m = MixerId::from_raw(self.current + 1).unwrap();
        self.mixers.push(m);
        writeln!(self.out, "initialize {}", self.current).unwrap();
        m
    }
    fn is_valid(&mut self, m: MixerId) -> bool {
        let k = label(m);
        writeln!(self.out, "is_valid {k} -> {}", self.valid[k] as i32).unwrap();
        self.valid[k]
    }
    fn delete_mixer(&mut self, m: MixerId) {
        // the destructor: the decisions, out of the registry, the module unloaded
        mixers::on_destroy(self, m);
        self.mixers.retain(|&x| x != m);
        writeln!(self.out, "unload {}", label(m)).unwrap();
    }
    fn count(&mut self) -> u32 {
        self.mixers.len() as u32
    }
    fn first(&mut self) -> Option<MixerId> {
        self.mixers.first().copied()
    }
}

fn dump(f: &mut Fake) {
    let list: String = f.mixers.iter().map(|&m| format!(" {}", label(m))).collect();
    let active = f.active.map_or(-1, |m| label(m) as i64);
    writeln!(f.out, "= count {} [{list} ] active {active}", f.mixers.len()).unwrap();
}

fn ints<const N: usize>(t: &[&str]) -> [i32; N] {
    let mut a = [0; N];
    for (i, w) in t.iter().take(N).enumerate() {
        a[i] = w.parse().unwrap();
    }
    a
}

#[test]
fn mixers_equal_the_cpp() {
    let text = include_str!("golden_mixers.txt");
    // the C++ registered its shutdown itself; here the game's start-up does, so the mixers have no such call to compare
    let golden: Vec<&str> = text.lines().filter(|&line| line != "register_shutdown").collect();
    let mut f = Fake::default();
    let mut scenarios = 0;
    for (i, line) in golden.iter().enumerate() {
        let Some(op) = line.strip_prefix("> ") else {
            continue;
        };
        writeln!(f.out, "{line}").unwrap();
        let t: Vec<&str> = op.split(' ').collect();
        match t[0] {
            "scenario" => {
                scenarios += 1;
                f.modules = t[3].parse().unwrap();
                for k in 0..4 {
                    f.valid[k] = t[5 + k] == "1";
                }
                let r = mixers::initialize_mixers(&mut f);
                writeln!(f.out, "< init {}", mixers::result_code(r)).unwrap();
                dump(&mut f);
            }
            "results" => {
                f.act = ints(&t[2..6]);
                f.deact = ints(&t[7..11]);
                f.cs = ints(&t[12..16]);
                // a delete of a missing index printed nothing but the state
                if golden[i + 1].starts_with("= count") {
                    dump(&mut f);
                }
            }
            "use" => {
                let m = if t[1] == "-" || t[1] == "-1" { None } else { f.mixer(t[1].parse().unwrap()) };
                let r = mixers::use_mixer(&mut f, m);
                writeln!(f.out, "< {}", mixers::result_code(r)).unwrap();
                dump(&mut f);
            }
            "get" => {
                let r = f.mixer(t[1].parse().unwrap());
                match r {
                    Some(m) => writeln!(f.out, "< {} {}", mixers::OK, label(m)).unwrap(),
                    None => writeln!(f.out, "< {} -1", mixers::BEYOND_END).unwrap(),
                }
                dump(&mut f);
            }
            "delete" => {
                let m = f.mixer(t[1].parse().unwrap()).unwrap();
                f.delete_mixer(m);
                dump(&mut f);
            }
            "shutdown" => {
                mixers::delete_mixers(&mut f);
                dump(&mut f);
                f.active = None;
            }
            k => panic!("op {k}"),
        }
    }
    assert_eq!(scenarios, 60);
    let got: Vec<&str> = f.out.lines().collect();
    for (i, (w, g)) in golden.iter().zip(&got).enumerate() {
        assert_eq!(w, g, "line {} without the register_shutdown lines", i + 1);
    }
    assert_eq!(golden.len(), got.len());
}
