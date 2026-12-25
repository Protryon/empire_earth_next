//! The camera, scroll and zoom events and the formation change against the real C++: a scratch driver
//! (`build/sc9/view_driver.cpp`) ran the unmodified `EEUIECameraEvents.cpp`, `EEUIEScrollZoomEvents.cpp`,
//! `EEUIEWheelZoom.cpp` and `EEUIEFormationChange.cpp` over a fake camera (its mode and zoom; Revolve, Rotate,
//! Scroll, SetMode, SetZoom, ResetZoom, SetChanged), the mouse's axes, middle button and wheel (at times absent), the
//! game mouse's freeze, the settings, the two forms the grab scroll hangs on (their mouse move events), the selected
//! unit's commands, the formation, the selected group and the formation buttons: one session of 2,000 cases, each
//! perturbing the state (printed), then firing one event, a grab on its form, a form's mouse move event, or making a
//! form's grab anew (`golden_camera.txt`; `UMCos` a stand-in the replay computes the same). The replay keeps the same
//! world and prints what the driver's fakes print for each host call. The driver relinked over `EEScreens.cpp` and
//! this crate prints the same file, and the same on seeds 2-4 at 20,000 cases.

use super::*;
use crate::hud::main_game::{
    self, Numbered, EE_SCREENS_GAME_MG_COPY_BITMAPS, EE_SCREENS_GAME_MG_SELECTED_COMMAND,
    EE_SCREENS_GAME_MG_SET_FORMATION,
};
use ee_sim::formations::FormationKind;

const GOLDEN: &[u8] = include_bytes!("../golden_camera.txt");

const GRAB_NAMES: [&str; 2] = ["class EEUIEGrabScroll(main)", "class EEUIEGrabScroll(editor)"];
const FORMS: [&str; 2] = ["main", "editor"];

#[derive(Default)]
struct World {
    out: Vec<String>,
    values: [i32; 4],
    normalized: [i32; 4],
    present: [bool; 4],
    mode: i32,
    zoom: u32,
    speed: u32,
    zoom_on: bool,
    wheel_on: bool,
    cinema: bool,
    free: bool,
    max: u32,
    unit: [bool; 3],
    commands: [u32; 9],
    frozen: bool,
    moves: [String; 2],
    buttons: [(i32, i32); 9],
    /// The form the event runs on (0 main, 1 editor).
    form: usize,
}

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

impl CameraHost for World {
    fn revolve(&mut self, x: f32, y: f32, _sim_world: &ee_sim::World) {
        self.out.push(format!("  revolve {:08x} {:08x} 00000000", x.to_bits(), y.to_bits()));
    }
    fn rotate(&mut self, x: f32, y: f32, _sim_world: &ee_sim::World) {
        self.out.push(format!("  rotate {:08x} {:08x} 00000000", x.to_bits(), y.to_bits()));
    }
    fn scroll(&mut self, x: f32, y: f32, _sim_world: &mut ee_sim::World) {
        self.out.push(format!("  scroll {:08x} {:08x}", x.to_bits(), y.to_bits()));
    }
    fn reset_zoom(&mut self, _sim_world: &mut ee_sim::World) {
        self.out.push("  resetzoom".into());
        self.zoom = 1.0f32.to_bits();
    }
    fn set_zoom(&mut self, zoom: f32, _sim_world: &mut ee_sim::World) {
        self.zoom = zoom.to_bits();
        self.out.push(format!("  setzoom {:08x}", self.zoom));
    }
    fn set_changed(&mut self) {
        self.out.push("  camchanged".into());
    }

    fn freeze(&mut self, frozen: bool) {
        self.frozen = frozen;
    }
    fn present(&self, axis: Axis) -> bool {
        self.present[axis as usize]
    }
    fn value(&self, axis: Axis) -> i32 {
        self.values[axis as usize]
    }
    fn wheel_delta(&self) -> i32 {
        self.normalized[Axis::Wheel as usize]
    }
    fn free(&self) -> bool {
        self.free
    }
    fn zoom(&self) -> f32 {
        f(self.zoom)
    }
    fn grab_speed(&self) -> f32 {
        f(self.speed)
    }
    fn max_zoom(&self) -> f32 {
        f(self.max)
    }
    fn zoom_enabled(&self, source: ZoomSource) -> bool {
        match source {
            ZoomSource::Wheel => self.wheel_on,
            ZoomSource::Keys => self.zoom_on,
        }
    }
    fn cinematic(&self, _: &ee_sim::World) -> bool {
        self.cinema
    }
    // The trace driver substitutes this polynomial for UMCos.
    fn cosine(&self, angle: f32) -> f32 {
        1.0 - angle * angle * 0.5
    }
    fn mode(&self, _: &ee_sim::World) -> CameraMode {
        CameraMode::from_number(self.mode)
    }
    fn reset_mode(&mut self, _: &mut ee_sim::World) {
        self.out.push("  setmode 0".into());
        self.mode = 0;
    }
    fn record_grab(&mut self, form: usize, grabbing: bool) {
        assert_eq!(form, self.form, "a grab runs on its own form");
        if grabbing {
            self.out.push(format!("  mousemove {} {}", FORMS[form], GRAB_NAMES[form]));
            self.moves[form] = format!("saved:{}", self.moves[form]);
        } else {
            let saved = self.moves[form].strip_prefix("saved:").expect("a held grab").to_string();
            self.out.push(format!("  mousemove {} {saved}", FORMS[form]));
            self.moves[form] = saved;
        }
    }
}

impl Numbered for World {
    fn call(&mut self, op: u32, a: u32, b: u32) -> u32 {
        match op {
            EE_SCREENS_GAME_MG_SELECTED_COMMAND => {
                return if self.unit.iter().all(|&u| u) { self.commands[a as usize] } else { 0 };
            }
            EE_SCREENS_GAME_MG_SET_FORMATION => {
                self.out.push(format!("  formationcreate {a}"));
                self.out.push(format!("  local 120 255 formation {a} flag 1"));
                self.out.push("  groupdisable".into());
                self.out.push("  backgroundbyid main 152".into());
                self.out.push("  background 0".into());
                self.out.push("  setformation b5c 1 refs 1".into());
            }
            EE_SCREENS_GAME_MG_COPY_BITMAPS => {
                // the formation buttons' bitmaps: normal 0..7, pressed 10..17
                let f = (b - 236) as i32;
                self.buttons[(a - 0x4e) as usize] = (f, 10 + f);
                self.out.push(format!("  dirty {a} 1"));
                self.out.push(format!("  dirty {a} 1"));
            }
            other => panic!("unexpected op {other:#x}"),
        }
        0
    }
}

impl World {
    /// The form's mouse move events as the driver names them, the grab's saved one behind it while it holds.
    fn shown(&self, form: usize) -> String {
        if self.moves[form].starts_with("saved:") {
            GRAB_NAMES[form].to_string()
        } else {
            self.moves[form].clone()
        }
    }
}

fn split3(t: &str) -> (i32, i32, bool) {
    let p: Vec<&str> = t.split('/').collect();
    (p[0].parse().unwrap(), p[1].parse().unwrap(), p[2] == "1")
}

fn read_state(w: &mut World, line: &str) {
    let t: Vec<&str> = line.split_whitespace().collect();
    let at = |key: &str| t.iter().position(|x| *x == key).unwrap() + 1;
    for (k, key) in ["x", "y"].iter().enumerate() {
        let (v, n, p) = split3(t[at(key)]);
        w.values[k] = v;
        w.normalized[k] = n;
        w.present[k] = p;
    }
    let mid: Vec<&str> = t[at("mid")].split('/').collect();
    w.values[2] = mid[0].parse().unwrap();
    w.present[2] = mid[1] == "1";
    let (v, n, p) = split3(t[at("z")]);
    w.values[3] = v;
    w.normalized[3] = n;
    w.present[3] = p;
    w.mode = t[at("mode")].parse().unwrap();
    w.zoom = u32::from_str_radix(t[at("zoom")], 16).unwrap();
    w.speed = u32::from_str_radix(t[at("speed")], 16).unwrap();
    w.zoom_on = t[at("zoomon")] == "1";
    w.wheel_on = t[at("wheelon")] == "1";
    w.cinema = t[at("cinema")] == "1";
    w.free = t[at("free")] == "1";
    w.max = u32::from_str_radix(t[at("max")], 16).unwrap();
    let u = at("unit");
    for k in 0..3 {
        w.unit[k] = t[u + k] == "1";
    }
    let c = at("commands");
    for k in 0..9 {
        w.commands[k] = t[c + k].parse().unwrap();
    }
}

const VIEWS: [View; 2] = [View::Game, View::Editor];

/// A driver's kind: a camera event, or a formation button of the main game form.
enum Kind {
    Camera(CameraEvent),
    Formation(FormationKind),
}

fn event_of(kind: &str) -> Kind {
    use ScrollDirection::*;
    let number = |prefix: &str| kind.strip_prefix(prefix).map(|n| n.parse::<usize>().unwrap());
    if let Some(formation) = number("formation") {
        return Kind::Formation(FormationKind::from_id(formation as u32).unwrap());
    }
    Kind::Camera(match kind {
        "disable" => CameraEvent::Freeze(true),
        "enable" => CameraEvent::Freeze(false),
        "revolve" => CameraEvent::Revolve,
        "rotate" => CameraEvent::Rotate,
        "wheel" => CameraEvent::Wheel,
        "zoom0" => CameraEvent::Zoom { out: false },
        "zoom1" => CameraEvent::Zoom { out: true },
        _ => CameraEvent::Scroll([Up, Down, Left, Right][number("scroll").unwrap_or_else(|| panic!("no kind {kind}"))]),
    })
}

#[test]
fn golden_camera() {
    let sim_world = &mut ee_sim::World::new();
    let text = String::from_utf8(GOLDEN.to_vec()).unwrap().replace("\r\n", "\n");
    let mut lines = text.lines();
    let start: Vec<&str> = lines.next().unwrap().split(' ').collect();
    assert_eq!(start[0], "start");
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in lines {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 2000);
    let grabs = CameraGrabs::default();
    let mut w = World { buttons: [(18, 19); 9], ..Default::default() };
    // the forms' mouse move events (names of the driver's; "null" none)
    let rest = start[1..].join(" ");
    let (main, editor) = rest.strip_prefix("main ").unwrap().split_once(" editor ").unwrap();
    w.moves = [main.to_string(), editor.to_string()];
    let mut kinds = std::collections::BTreeSet::new();
    for (n, case) in cases.iter().enumerate() {
        let head: Vec<&str> = case[0].splitn(4, ' ').collect();
        let kind = head[2];
        let what = head.get(3).copied().unwrap_or("");
        read_state(&mut w, case[1]);
        w.out.clear();
        let form = |name: &str| FORMS.iter().position(|f| name.starts_with(f)).unwrap();
        let mut event = None;
        match kind {
            "grab" => {
                w.form = form(what);
                event = Some(Kind::Camera(CameraEvent::Grab(VIEWS[w.form])));
            }
            "mousemove" => {
                w.form = form(what);
                let name = &what[FORMS[w.form].len() + 1..];
                assert_eq!(name, w.shown(w.form), "case {n}");
                if let Some(g) = GRAB_NAMES.iter().position(|g| *g == name) {
                    event = Some(Kind::Camera(CameraEvent::Grab(VIEWS[g])));
                } else if name != "null" {
                    w.out.push("  dummy run".into());
                    w.out.push("  result 0".into());
                }
            }
            "newgrab" => {
                let g = form(what);
                grabs.reset(VIEWS[g]);
                let move_name = what[FORMS[g].len() + 1..].strip_prefix(GRAB_NAMES[g]).unwrap().trim_start();
                w.moves[g] = move_name.to_string();
            }
            _ => {
                w.form = form(what);
                event = Some(event_of(kind));
            }
        }
        kinds.insert(kind.to_string());
        if let Some(event) = event {
            let result = match event {
                Kind::Formation(formation) => {
                    main_game::dispatch(&mut w, main_game::MainGameEvent::Formation(formation), sim_world)
                }
                Kind::Camera(event) => {
                    dispatch(&mut w, &grabs, event, sim_world);
                    0
                }
            };
            w.out.push(format!("  result {result}"));
        }
        let mut after = format!(
            "  after mode {} zoom {:08x} frozen {} move main {} editor {} buttons",
            w.mode,
            w.zoom,
            w.frozen as i32,
            w.shown(0),
            w.shown(1)
        );
        for (normal, pressed) in w.buttons {
            after += &format!(" {normal}/{pressed}");
        }
        w.out.push(after);
        let expected = &case[2..];
        for (k, e) in expected.iter().enumerate() {
            assert!(k < w.out.len(), "case {n} ({}): missing line {k}: {e}", case[0]);
            assert_eq!(w.out[k], *e, "case {n} ({}) line {k}", case[0]);
        }
        assert_eq!(w.out.len(), expected.len(), "case {n}: extra lines {:?}", &w.out[expected.len()..]);
    }
    assert_eq!(kinds.len(), 22);
}

#[test]
fn wheel_uses_signed_normalized_motion_and_its_own_enable_flag() {
    let world = &mut ee_sim::World::new();
    let mut h = World { zoom: 0.5f32.to_bits(), max: 1.0f32.to_bits(), wheel_on: true, ..Default::default() };
    let wheel = Axis::Wheel as usize;
    h.values[wheel] = 120;
    h.normalized[wheel] = -1;
    wheel_zoom(&mut h, world);
    assert!(h.out.is_empty(), "missing wheel must not adjust zoom");
    h.present[wheel] = true;
    hot_key_zoom(&mut h, true, world);
    assert!(h.out.is_empty(), "key zoom is disabled");
    wheel_zoom(&mut h, world);
    assert_eq!(h.zoom, 0.55f32.to_bits());
    h.normalized[wheel] = 20;
    wheel_zoom(&mut h, world);
    assert_eq!(h.zoom, 0.0f32.to_bits());
}

#[test]
fn leaving_the_free_camera_resets_before_applying_another_step() {
    let world = &mut ee_sim::World::new();
    let mut h = World {
        mode: ee_render::view::camera_math::MODE_FREE,
        zoom_on: true,
        zoom: 0.5f32.to_bits(),
        ..Default::default()
    };
    hot_key_zoom(&mut h, false, world);
    assert_eq!(h.out, ["  setmode 0", "  resetzoom", "  camchanged"]);
    assert_eq!(h.mode, 0);
    assert_eq!(h.zoom, 1.0f32.to_bits());
}
