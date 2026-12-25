//! The golden replay of the game's actions (`golden_game_actions.txt`): the host ops the new side made in the
//! actions round's golden driver (`build/ga/drv`, the original units against `EEARust` over one fake world), replayed
//! against `game_actions.rs`: each call's record loaded, the call made, every op and record message checked in order
//! and answered from the log, the record compared after it; the destructor's ops after the last call. The log has the
//! original's numbers (`game_actions_numbers.rs`), less what the game never read of them ([`read_arguments`])
//! and the joins of a detected game, of the WON lobby and by a Sierra id, which nothing begins.

use std::collections::HashMap;

use ee_base::math::types::GeRectangle;
use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::{CalamityClassHandle, ClassId, NetSlot, PlayerId, TechnologyId, UnitHandle};
use ee_sim::message_ids::GameMessageKind;

use crate::commands::game_actions::*;
use crate::commands::game_actions_numbers::*;
use crate::gamecpp::game_actions_cpp_host::GameAction;

pub(crate) const GOLDEN: &str = include_str!("golden_game_actions.txt");

/// The log's pointers by name (`u3`, `t0`, `m12`, `cal`, `rect`, `file`) as stand-in values, both ways.
#[derive(Default)]
struct Handles {
    by_name: HashMap<String, usize>,
    by_value: HashMap<usize, String>,
}

impl Handles {
    fn value(&mut self, token: &str) -> i64 {
        if let Ok(v) = token.parse::<i64>() {
            return v;
        }
        let next = 0x7000_0000 + self.by_name.len() * 0x100;
        let v = *self.by_name.entry(token.to_string()).or_insert(next);
        self.by_value.insert(v, token.to_string());
        v as i64
    }
    fn name(&self, v: i64) -> String {
        match self.by_value.get(&(v as usize)) {
            Some(n) if v != 0 => n.clone(),
            _ => v.to_string(),
        }
    }
}

fn hex(t: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(t, 16).unwrap())
}

fn ints(h: &Handles, i: &[i64]) -> String {
    let mut n = i.len();
    while n > 0 && i[n - 1] == 0 {
        n -= 1;
    }
    i[..n].iter().map(|v| h.name(*v)).collect::<Vec<_>>().join(" ")
}

fn floats(f: &[f32]) -> String {
    let mut n = f.len();
    while n > 0 && f[n - 1].to_bits() == 0 {
        n -= 1;
    }
    f[..n].iter().map(|v| format!("{:08x}", v.to_bits())).collect::<Vec<_>>().join(" ")
}

/// The host: the expected lines of one call, answered in order.
struct Replay<'a> {
    lines: Vec<String>,
    next: usize,
    handles: &'a mut Handles,
    case: String,
    pointed: Pointed,
    posted: Option<GameAction>,
}

impl<'a> Replay<'a> {
    fn new(lines: &[&str], handles: &'a mut Handles, case: String) -> Self {
        let mut firewall = None;
        let lines = lines
            .iter()
            .filter_map(|l| if l.starts_with("o ") { read_arguments(l, &mut firewall) } else { Some(l.to_string()) })
            .collect();
        Self { lines, next: 0, handles, case, pointed: Pointed::default(), posted: None }
    }

    fn take(&mut self) -> &str {
        assert!(self.next < self.lines.len(), "{}: an op more than the log's", self.case);
        let l = &self.lines[self.next];
        self.next += 1;
        l
    }
}

/// The original passed these to a host that never read them, or asked for what is gone. What the log's line asks
/// without them (`None`: nothing).
fn read_arguments(line: &str, firewall: &mut Option<String>) -> Option<String> {
    let mut parts: Vec<String> = line.split('|').map(str::to_string).collect();
    let mut head: Vec<String> = parts[0].split_whitespace().map(str::to_string).collect();
    let op: u32 = head[1].parse().unwrap();
    head.resize(11, "0".to_string());
    let (object, i) = head[2..].split_first_mut().unwrap();
    let field: i64 = i[0].parse().unwrap_or(-1);
    match (op, field) {
        // the EE1 lobby's room; its answer about a firewall came back in the connection request
        (NET, N_LOBBY_REJOIN) => return None,
        // a message ends with its last holder ([`replay`] compares who that is)
        (MESSAGE_RELEASE, _) => return None,
        (NET, N_FIREWALL) => {
            *firewall = Some(parts[2].clone());
            return None;
        }
        (NET, N_REQUEST) => {
            assert_eq!(Some(&i[1]), firewall.as_ref(), "{line}");
            i[1] = "0".into();
        }
        // a new client, "after a server"
        (NET, N_NEW_CLIENT) => i[1] = "0".into(),
        // the players' list is the action's own (`reset_players`)
        (EDITOR, E_RESET_COUNT) => return None,
        // whether the object is the complex unit, for a member that is the same of both
        (UNIT, field) if ![U_BUILT, U_CONTAINER, U_POSITION].contains(&field) => i[1] = "0".into(),
        (CLASS, _) => i[1] = "0".into(),
        // one id read in two ways
        (PLAYER, P_CURRENT_ID) => i[0] = P_ID.to_string(),
        // what the tile, the unit and the place were before the call
        (FIRST_SELECTED, _) => i[0] = "0".into(),
        (POINT_TILE, _) => i[1..].fill("0".into()),
        // the world point is every class's
        (CALAMITY, A_WORLD_POINT) => *object = "0".into(),
        _ => {}
    }
    while head.len() > 3 && head.last().is_some_and(|v| v == "0") {
        head.pop();
    }
    let object = head[2].clone();
    parts[0] = format!("o {op} {object} {}", head[3..].join(" "));
    Some(parts.join("|"))
}

impl Numbered for Replay<'_> {
    fn view(&mut self, command: ViewCommand) {
        let (field, unit, f) = match command {
            ViewCommand::SetLocation(position) => (0, 0, position),
            ViewCommand::PreserveZoom => (1, 0, [0.0; 3]),
            ViewCommand::MarkChanged => (2, 0, [0.0; 3]),
            ViewCommand::Follow(unit) => (3, unit.raw(), [0.0; 3]),
            ViewCommand::Scroll { dx, dy } => (5, 0, [dx, dy, 0.0]),
            ViewCommand::StopFollowing => (6, 0, [0.0; 3]),
        };
        self.call(CAMERA, unit, &[field], &f);
    }
    fn zoom(&mut self) -> f32 {
        self.call(CAMERA, 0, &[4], &[]).2[0]
    }
    fn select(&mut self, _: GeRectangle, class: Option<ClassId>, kind: GameMessageKind) -> usize {
        // The recorded host logged the input rectangle by its symbolic address.
        let rect = self.handles.value("rect") as usize;
        self.ask(SELECT_UNITS, rect, &[kind as i64, class.map_or(0, |class| class.raw().into())]) as usize
    }
    fn editor(&mut self, call: EditorCall) -> i64 {
        unreachable!("the log has no {call:?}")
    }
    fn pointed(&mut self) -> &mut Pointed {
        &mut self.pointed
    }
    fn posted(&mut self, action: GameAction) {
        assert!(self.posted.replace(action).is_none(), "{}: two posts", self.case);
    }

    fn op(&mut self, op: u32, object: usize, i: &mut [i64; 8], f: &mut [f32; 8]) -> i64 {
        let got = format!("o {op} {} {}|{}", self.handles.name(object as i64), ints(self.handles, i), floats(f));
        let case = self.case.clone();
        let line = self.take().to_string();
        let parts: Vec<&str> = line.split('|').collect();
        let want = format!("{}|{}", parts[0], parts[1]);
        assert_eq!(got, want, "{case}");
        let ret = self.handles.value(parts[2]);
        *i = [0; 8];
        for (k, t) in parts[3].split_whitespace().enumerate() {
            i[k] = self.handles.value(t);
        }
        *f = [0.0; 8];
        for (k, t) in parts[4].split_whitespace().enumerate() {
            f[k] = hex(t);
        }
        ret
    }
    fn message(&mut self, kind: u32, values: &[ActionValue]) -> usize {
        let mut got = format!("R {kind} {}", values.len());
        for v in values {
            let (kind, i, [x, y]) = match *v {
                ActionValue::Int(v) => (0, v, [0.0; 2]),
                ActionValue::Float(v) => (1, 0, [v, 0.0]),
                ActionValue::Point(at) => (2, 0, at),
            };
            got += &format!(" {kind}:{i}:{:08x}:{:08x}", x.to_bits(), y.to_bits());
        }
        let case = self.case.clone();
        let line = self.take().to_string();
        let (want, ret) = line.split_once('|').unwrap();
        assert_eq!(got, want, "{case}");
        self.handles.value(ret) as usize
    }
}

fn load(h: &mut Handles, line: &str) -> EeScreensGaFields {
    let t: Vec<&str> = line.split_whitespace().skip(1).collect();
    assert_eq!(t.len(), 36, "{line}");
    let n = |k: usize| t[k].parse::<i64>().unwrap();
    let b = |k: usize| n(k) != 0;
    let kind = match n(0) {
        2 => ActionKind::Boot,
        3 => ActionKind::Build,
        4 => ActionKind::Calamity,
        5 => ActionKind::CenterCamera,
        6 => ActionKind::Join,
        7 => ActionKind::Lasso,
        8 => ActionKind::MiniMap,
        9 => ActionKind::MouseClick,
        10 => ActionKind::PlayerEvent,
        11 => ActionKind::RemovePlayer,
        12 => ActionKind::ResetPlayers,
        13 => ActionKind::SaveGame,
        14 => ActionKind::Scroll,
        15 => ActionKind::Migration,
        16 => ActionKind::Upgrade,
        17 => ActionKind::Pause,
        18 => ActionKind::Quick,
        19 => ActionKind::EditorQuick,
        20 => ActionKind::EditorClick,
        21 => ActionKind::EditorLasso,
        22 => ActionKind::TriggerClick,
        23 => ActionKind::TriggerLasso,
        24 => ActionKind::LoadText,
        25 => ActionKind::EditorPaint,
        26 => ActionKind::EditorWhole,
        other => panic!("unknown reference action {other}"),
    };
    let mut r = EeScreensGaFields::zeroed(kind);
    r.message = numbered(h.value(t[1]) as usize);
    r.calamity_class = CalamityClassHandle::from_raw(h.value(t[2]) as usize);
    r.saved = (h.value(t[3]) != 0).then(|| numbered_file(h.value(t[3])));
    // The driver let the player build "no technology" (100000), which no tree has. The number stands for one here, so
    // that these calls are still compared: the game's own actions hold none and do nothing.
    r.technology = Some(TechnologyId::new(n(4) as i32));
    r.target_id = n(5) as i32;
    r.caster_id = n(6) as i32;
    r.calamity_tile = [n(7) as i32, n(8) as i32];
    r.cast_feedback = CastFeedback::from_record(n(9) as i32);
    r.location = [hex(t[10]), hex(t[11]), hex(t[12])];
    r.unit_id = n(13) as i32;
    r.mode = n(14) as i32;
    r.modifiers = n(15) as u32;
    r.elapsed = n(16) as u32;
    r.string_id = n(17) as i32;
    r.improvement = EEImprovementKind::from_id(n(18) as u32);
    r.unit = n(19) as u32;
    r.join = match n(20) {
        0 => Join::Host,
        2 => Join::Address,
        other => panic!("unknown join {other}"),
    };
    r.is_queued = n(21) as u8;
    r.scroll_left = b(22);
    r.scroll_right = b(23);
    r.scroll_up = b(24);
    r.scroll_down = b(25);
    r.accelerate = b(26);
    r.slot = NetSlot::from_wire(n(27) as u8);
    r.b0d = b(28);
    r.is_exiting = b(29);
    r.no_pop = b(30);
    r.raise = b(31);
    r.is_in_game = b(32);
    r.flag = b(33);
    r.is_load = b(34);
    r.write_to_file = b(35);
    r
}

fn show(h: &Handles, r: &EeScreensGaFields) -> String {
    let p = |v: Option<CalamityClassHandle>| h.name(CalamityClassHandle::opt_raw(v) as i64);
    let f = |v: f32| format!("{:08x}", v.to_bits());
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
        r.kind as u32,
        h.name(r.message.as_ref().map_or(0, number_of) as i64),
        p(r.calamity_class),
        if r.saved.is_none() { "0".to_string() } else { "file".to_string() },
        TechnologyId::to_record(r.technology),
        r.target_id,
        r.caster_id,
        r.calamity_tile[0],
        r.calamity_tile[1],
        r.cast_feedback.number(),
        f(r.location[0]),
        f(r.location[1]),
        f(r.location[2]),
        r.unit_id,
        r.mode,
        r.modifiers,
        r.elapsed,
        r.string_id,
        r.improvement.map_or(0, |improvement| improvement as i32),
        r.unit,
        if r.join == Join::Host { 0 } else { 2 },
        r.is_queued,
        r.scroll_left as u8,
        r.scroll_right as u8,
        r.scroll_up as u8,
        r.scroll_down as u8,
        r.accelerate as u8,
        NetSlot::to_wire(r.slot),
        r.b0d as u8,
        r.is_exiting as u8,
        r.no_pop as u8,
        r.raise as u8,
        r.is_in_game as u8,
        r.flag as u8,
        r.is_load as u8,
        r.write_to_file as u8
    )
}

/// One call of the log on the record: the members it sets, then the call over the host.
fn call(
    rec: &mut EeScreensGaFields,
    host: &mut Replay<'_>,
    lookup: impl Fn(&str) -> usize,
    line: &str,
    sim_world: &mut ee_sim::World,
) {
    let a: Vec<&str> = line.split_whitespace().skip(1).collect();
    let n = |k: usize| a[k].parse::<i64>().unwrap();
    let x = |k: usize| hex(a[k]);
    let kind = rec.kind;
    match (kind, a[0]) {
        (ActionKind::MiniMap, "V") => {
            rec.mode = n(1) as i32;
            rec.modifiers = n(4) as u32;
        }
        (ActionKind::Build, "S") => {
            rec.technology = TechnologyId::from_record(n(1) as i32);
            rec.is_queued = n(2) as u8;
            return;
        }
        (ActionKind::Calamity, "S") => {
            rec.technology = TechnologyId::from_record(n(1) as i32);
            rec.calamity_class = CalamityClassHandle::from_raw(lookup("cal"));
            return;
        }
        (ActionKind::Calamity, "I") => {
            rec.caster_id = n(1) as i32;
            return;
        }
        (ActionKind::Quick | ActionKind::EditorQuick, "S") => {
            rec.is_load = n(1) != 0;
            rec.write_to_file = n(2) != 0;
            return;
        }
        _ => {}
    }
    // Historic replays read the class bound as their first lasso operation.
    let selection_type = if (kind, a[0]) == (ActionKind::Lasso, "L") {
        let count = host.ask(CLASS_COUNT, 0, &[]);
        ClassId::from_record(n(6) as i32).and_then(|class| lasso_type(class, count as usize))
    } else {
        None
    };
    if let Some(load) = QuickLoad::of(rec).filter(|_| a[0] == "V") {
        return load.run(host, &mut crate::sim_world::ReleasedWorld::new(crate::sim_world::cell()));
    }
    let mut g = Ga::new(rec, host);
    match (kind, a[0]) {
        (_, "V") => g.run(sim_world),
        (ActionKind::MouseClick, "X") => {
            let click = Click {
                at: [x(1), x(2)],
                moves: n(3) != 0,
                modifiers: n(4) as u32,
                rotating: n(5) != 0,
                facing: x(6),
                force: n(7) != 0,
            };
            g.click_execute(click, sim_world);
        }
        (ActionKind::MouseClick, "M") => g.select_at_mouse(n(1) as u32, sim_world),
        (ActionKind::Lasso, "L") => g.lasso_select(
            GeRectangle { left: x(1), top: x(2), right: x(3), bottom: x(4) },
            n(5) as i32,
            selection_type,
            n(7) as i32,
            sim_world,
        ),
        (ActionKind::Build, "B") => g.build(x(1), x(2), sim_world),
        (ActionKind::Build, "G") => g.build_gate(x(1), x(2), n(3) as i32, sim_world),
        (ActionKind::Build, "W") => g.build_wall(x(1), x(2), x(3), x(4), sim_world),
        (ActionKind::Calamity, "C") => g.cast([x(1), x(2)], sim_world),
        (ActionKind::Calamity, "K") => {
            // (the answer is valid, compared with the record)
            g.check([x(1), x(2)], sim_world);
        }
        (ActionKind::CenterCamera, "L") => g.set_location(n(1) as i32, n(2) as i32, sim_world),
        (ActionKind::CenterCamera, "U") => {
            let k = n(1);
            if (0..8).contains(&k) {
                g.set_unit(UnitHandle::from_raw(lookup(&format!("u{k}"))).unwrap(), sim_world);
            }
        }
        (ActionKind::Scroll, "U") => {
            // (the answer is the edge flags, compared with the record)
            g.scroll_update([x(5), x(6)]);
        }
        _ => panic!("an unknown call {line}"),
    }
}

/// The players a logged reset went over: the count it was answered, each by its place in the list.
fn reset_players(ops: &[&str]) -> Vec<PlayerId> {
    let asked = format!("o {EDITOR} 0 {E_RESET_COUNT}||");
    let count = ops.iter().find_map(|l| l.strip_prefix(&asked)).and_then(|answer| answer.split('|').next());
    (0..count.map_or(0, |count| count.parse().unwrap())).map(|slot| PlayerId::new(slot).unwrap()).collect()
}

/// Every case of the log replayed; the number of calls.
pub(crate) fn replay(golden: &str, sim_world: &mut ee_sim::World) -> usize {
    let lines: Vec<&str> = golden.lines().collect();
    let mut k = 0;
    let mut calls = 0;
    // the recorded game had one velocity for all its scrolls
    let velocity = std::sync::Arc::<ScrollVelocity>::default();
    while k < lines.len() {
        let head = lines[k];
        assert!(head.starts_with("case "), "{head}");
        k += 1;
        let mut handles = Handles::default();
        // the constructor's ops (the improvement's begin: pinned by game_actions_tests)
        while !lines[k].starts_with("w ") && lines[k] != "end" {
            k += 1;
        }
        let mut last: Option<String> = None;
        while lines[k].starts_with("w ") {
            let mut r = load(&mut handles, lines[k]);
            r.velocity = Some(velocity.clone());
            let call_line = lines[k + 1];
            assert!(call_line.starts_with("> "), "{call_line}");
            k += 2;
            let start = k;
            while !lines[k].starts_with("r ") {
                k += 1;
            }
            let ops = &lines[start..k];
            r.data.players = reset_players(ops);
            let after = lines[k];
            k += 1;
            let case = format!("{head} {call_line}");
            let units: Vec<(String, usize)> = (0..8)
                .map(|u| format!("u{u}"))
                .chain(["rect".to_string(), "cal".to_string()])
                .map(|n| {
                    let v = handles.value(&n) as usize;
                    (n, v)
                })
                .collect();
            let lookup = |n: &str| units.iter().find(|(m, _)| m == n).unwrap().1;
            let mut host = Replay::new(ops, &mut handles, case.clone());
            call(&mut r, &mut host, lookup, call_line, sim_world);
            assert_eq!(host.next, host.lines.len(), "{case}: ops the log has and the call did not make");
            // a posted action has it all, the slot keeps all but the message
            let shown = host.posted.take();
            if let Some(posted) = &shown {
                assert!(r.message.is_none(), "{case}: the message left behind");
                r.message.clone_from(&posted.message);
                assert_eq!(show(&handles, &r), after[2..], "{case}: the slot after");
            }
            assert_eq!(show(&handles, shown.as_deref().unwrap_or(&r)), after[2..], "{case}: the record after");
            last = Some(after.to_string());
            calls += 1;
        }
        // the destructor's ops
        let start = k;
        while lines[k] != "end" {
            k += 1;
        }
        if let Some(after) = last {
            let mut r = load(&mut handles, &after);
            let released: Vec<_> = lines[start..k].iter().filter_map(|line| line.strip_prefix("o 3 ")).collect();
            let held = r.message.as_ref().map(|message| format!("{} ||0||", handles.name(number_of(message) as i64)));
            assert_eq!(released, held.iter().map(String::as_str).collect::<Vec<_>>(), "{head}: the message given back");
            let mut host = Replay::new(&lines[start..k], &mut handles, head.to_string());
            Ga::new(&mut r, &mut host).free(sim_world);
            assert_eq!(host.next, host.lines.len(), "{head}: the destructor's ops");
        }
        k += 1;
    }
    calls
}

/// The driver's map scales x by 1/4, y by 1/2 and translates by (-3,1). The HUD applies
/// this matrix directly. Compare all subsequent camera and order effects with the original log.
#[test]
fn hud_minimap_actions_replay_the_camera_and_order_effects() {
    let sim_world = &mut ee_sim::World::new();
    use crate::commands::queue::MinimapAction;
    use ee_base::math::types::Ge2DPoint;
    let mut checked = 0;
    let mut lines = GOLDEN.lines();
    while let Some(line) = lines.next() {
        if !line.starts_with("w 8 ") {
            continue;
        }
        let event = lines.next().unwrap();
        let args: Vec<_> = event.split_whitespace().collect();
        let point = Ge2DPoint { x: hex(args[3]), y: hex(args[4]) };
        let action = match args[2] {
            "0" => MinimapAction::Camera(point),
            "1" => MinimapAction::Order { point, modifiers: args[5].parse().unwrap() },
            _ => continue,
        };
        let mut effects: Vec<_> = lines.by_ref().take_while(|l| !l.starts_with("r ")).collect();
        let apply = effects.iter().position(|l| l.starts_with("o 28 0 ||")).unwrap();
        effects.remove(apply);
        let mut handles = Handles::default();
        let mut host = Replay::new(&effects, &mut handles, event.into());
        Ga::hud_minimap(&mut host, action, [0.25, 0.0, -3.0, 0.0, 0.5, 1.0], sim_world);
        assert_eq!(host.next, host.lines.len(), "{event}");
        checked += 1;
    }
    assert_eq!(checked, 149);
}
