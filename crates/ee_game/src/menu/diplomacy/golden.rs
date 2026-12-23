//! The diplomacy form against the real C++: a scratch driver (`build/sc9/diplomacy_driver.cpp`) ran the unmodified
//! `EEUIEDiplomacyEvents.cpp` over fake controls (the icons' bitmaps, labels, check boxes, buttons with their texts
//! and fonts), up to 17 players (status, names, civilizations, colours, resources, stances, chat choices, tribute
//! fee), the keyboard's Shift, the communications, the user interface thread and the resource strings: one session
//! of 1,000 cases, each perturbing the players (printed; at times the texts redrawn and check boxes flipped), then
//! opening the form or firing a stored trigger on its control (`golden_diplomacy.txt`). The replay keeps the same
//! controls and prints what the driver's fakes print for each host call. The driver relinked over `EEScreens.cpp`
//! and this crate prints the same file, and the same on seeds 2-4 at 10,000 cases.

use std::collections::BTreeMap;

use super::*;

const GOLDEN: &[u8] = include_bytes!("../golden_diplomacy.txt");

fn event_of(name: &str) -> DiplomacyEvent {
    match name {
        "class EEUIEDSOpen" => DiplomacyEvent::Open,
        "class EEUIEDSAlliedCheckBox" => DiplomacyEvent::Allied,
        "class EEUIEDSCustomChatCheckBox" => DiplomacyEvent::CustomChat,
        "class EEUIEDSTributeLClick" => DiplomacyEvent::TributeRaise,
        "class EEUIEDSTributeRClick" => DiplomacyEvent::TributeLower,
        "class EEUIEDSOKButton" => DiplomacyEvent::Accept,
        "class EEUIEDSClearTribute" => DiplomacyEvent::Clear,
        "class EEUIEDSCancel" => DiplomacyEvent::Cancel,
        other => panic!("no event {other}"),
    }
}
fn name_of(event: DiplomacyEvent) -> &'static str {
    match event {
        DiplomacyEvent::Open => "class EEUIEDSOpen",
        DiplomacyEvent::Allied => "class EEUIEDSAlliedCheckBox",
        DiplomacyEvent::CustomChat => "class EEUIEDSCustomChatCheckBox",
        DiplomacyEvent::TributeRaise => "class EEUIEDSTributeLClick",
        DiplomacyEvent::TributeLower => "class EEUIEDSTributeRClick",
        DiplomacyEvent::Accept => "class EEUIEDSOKButton",
        DiplomacyEvent::Clear => "class EEUIEDSClearTribute",
        DiplomacyEvent::Cancel => "class EEUIEDSCancel",
    }
}

/// `atoi` as the UCRT's: leading blanks, a sign, digits; out of range clamps.
fn atoi(text: &[u8]) -> i32 {
    let mut i = 0;
    while i < text.len() && (text[i] == b' ' || (b'\t'..=b'\r').contains(&text[i])) {
        i += 1;
    }
    let negative = i < text.len() && text[i] == b'-';
    if i < text.len() && (text[i] == b'-' || text[i] == b'+') {
        i += 1;
    }
    let mut value: i64 = 0;
    while i < text.len() && text[i].is_ascii_digit() {
        value = (value * 10 + (text[i] - b'0') as i64).min(1 << 40);
        i += 1;
    }
    let value = if negative { -value } else { value };
    value.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

#[derive(Clone)]
struct Player {
    record: EeScreensDiplomacyPlayer,
    name: Vec<u8>,
    civilization: Vec<u8>,
    colour: [u32; 3],
}

#[derive(Default)]
struct World {
    out: Vec<String>,
    players: Vec<Option<Player>>,
    current: Option<PlayerId>,
    locked: bool,
    shift: i64,
    close: i64,
    texts: BTreeMap<u32, Vec<u8>>,
    checks: BTreeMap<u32, bool>,
    fg: BTreeMap<u32, [u32; 3]>,
    entity: u32,
}

fn s(text: &[u8]) -> String {
    String::from_utf8(text.to_vec()).unwrap()
}

impl World {
    /// The toolkit's trigger codes (`lle/UIControl.h`): 0x3e9 checked, 0x3ea unchecked, 0x3f0 a click, 0x3f6 a right one.
    fn trigger(&mut self, control: u32, code: u32, event: DiplomacyEvent) {
        self.out.push(format!("  trigger {control} {code} {}", name_of(event)));
    }
}

impl DiplomacyHost for World {
    fn shift_down(&mut self) -> bool {
        self.out.push("  keyentity 225".into());
        self.shift as i32 > 0
    }

    fn close_screen(&mut self) {
        self.out.push(format!("  closeform 0 -> {}", self.close));
    }

    fn player_count(&mut self, _: &ee_sim::World) -> u32 {
        self.players.len() as u32
    }
    fn current_player(&mut self, _: &ee_sim::World) -> Option<PlayerId> {
        self.current
    }
    fn has_player(&mut self, _: &ee_sim::World) -> bool {
        self.current.is_some_and(|player| self.players.get(player.index()).is_some_and(|p| p.is_some()))
    }
    fn teams_locked(&mut self, _: &ee_sim::World) -> bool {
        self.locked
    }
    fn is_multiplayer(&mut self, _: &ee_sim::World) -> bool {
        unreachable!("only the snapshot asks")
    }
    fn is_server(&mut self, _: &ee_sim::World) -> bool {
        unreachable!("only the snapshot asks")
    }

    fn event_control(&mut self) -> Option<Control> {
        Control::in_rows(self.entity)
    }
    fn hide(&mut self, control: Control) {
        let control = control.number();
        self.out.push(format!("  mode {control} 0"));
    }
    fn checked(&mut self, control: Control) -> bool {
        let control = control.number();
        *self.checks.get(&control).unwrap_or(&false)
    }
    fn set_checked(&mut self, control: Control, checked: bool) {
        let control = control.number();
        self.out.push(format!("  set {control} {}", checked as u32));
        self.checks.insert(control, checked);
    }
    fn set_toggle_event(&mut self, control: Control, event: DiplomacyEvent) {
        let control = control.number();
        self.trigger(control, 0x3e9, event);
        self.trigger(control, 0x3ea, event);
    }
    fn set_click_event(&mut self, control: Control, event: DiplomacyEvent) {
        let control = control.number();
        self.trigger(control, 0x3f0, event);
    }
    fn set_right_click_event(&mut self, control: Control, event: DiplomacyEvent) {
        let control = control.number();
        self.trigger(control, 0x3f6, event);
    }

    fn change_resource(&mut self, player: PlayerId, resource: Resource, amount: u32, add: bool) {
        self.out.push(format!(
            "  local 155 255 player {} resource {} amount {amount} add {}",
            player.raw(),
            resource as i32,
            add as u32
        ));
    }
    fn send_stance(&mut self, player: PlayerId, hostile: bool) {
        self.out.push(format!("  local 153 255 player {} stance {}", player.raw(), hostile as u32));
    }
    fn send_custom_chat(&mut self, player: PlayerId, selected: bool) {
        self.out.push(format!("  local 162 255 player {} selected {}", player.raw(), selected as u32));
    }
    fn player(&mut self, player: PlayerId, _sim_world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer> {
        self.players.get(player.index()).cloned().flatten().map(|p| p.record)
    }
    fn player_name(&mut self, player: PlayerId, _: &mut ee_sim::World) -> Vec<u8> {
        self.players[player.index()].as_ref().unwrap().name.clone()
    }
    fn civilization_name(&mut self, player: PlayerId, _: &mut ee_sim::World) -> Vec<u8> {
        self.players[player.index()].as_ref().unwrap().civilization.clone()
    }
    fn status_icon(&mut self, a: Control, icon: (f32, f32)) {
        let a = a.number();
        let (b, c, d) = (icon.0.to_bits(), icon.1.to_bits(), 0.1875f32.to_bits());
        self.out.push(format!("  uv {a} {b:08x} {:08x} {c:08x} {:08x} {b:08x} {d:08x} {c:08x} {d:08x}", 0, 0));
    }
    fn background(&mut self, a: Control, colour: [f32; 3]) {
        let a = a.number();
        let [b, c, d] = colour.map(f32::to_bits);
        self.out.push(format!("  bg {a} {b:08x} {c:08x} {d:08x}"));
    }
    fn foreground(&mut self, control: Control, player: PlayerId, _button: bool) {
        let control = control.number();
        self.fg.insert(control, self.players[player.index()].as_ref().unwrap().colour);
    }
    fn disable(&mut self, control: Control) {
        let control = control.number();
        self.out.push(format!("  disabled {control} 1"));
    }
    fn set_label(&mut self, arg: Control, text: &[u8]) {
        let arg = arg.number();
        self.out.push(format!("  text {arg} '{}' 1", s(text)));
        self.texts.insert(arg, text.to_vec());
    }
    fn label_number(&mut self, a: Control) -> i32 {
        let a = a.number();
        atoi(self.texts.get(&a).map_or(&b""[..], |t| t))
    }
    fn tribute(&mut self, a: Control) -> i32 {
        self.label_number(a)
    }
    fn set_tribute(&mut self, arg: Control, amount: i32) {
        let arg = arg.number();
        self.out.push(format!("  btext {arg} '{amount}' font {}", arg % 3));
        self.texts.insert(arg, amount.to_string().into_bytes());
    }
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn pay_tribute(&mut self, to: PlayerId, a: [u32; 5]) {
        self.out.push(format!(
            "  local 68 255 to {} food {} wood {} gold {} stone {} iron {}",
            to.raw(),
            a[0],
            a[1],
            a[2],
            a[3],
            a[4]
        ));
    }
}

/// The tokens of a line: words, and `'...'` texts (quotes kept off) as one token each, `N='...'` as one.
fn tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '\'' => quoted = !quoted,
            ' ' if !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() || line.ends_with("''") {
        out.push(cur);
    }
    out
}

fn hex(t: &str) -> u32 {
    u32::from_str_radix(t, 16).unwrap()
}

fn read_player(line: &str) -> (usize, Option<Player>) {
    let t = tokens(line);
    let index: usize = t[1].parse().unwrap();
    if t[2] == "none" {
        return (index, None);
    }
    // player i id I result R observer O slot S human H name N civ C color r g b fee F res 5 enemies 17 chat bits
    // (an empty name or civilization is no token: find the fields by their keys)
    let at = |key: &str| t.iter().position(|x| x == key).unwrap();
    let name_at = at("name");
    let civ_at = at("civ");
    let color_at = at("color");
    let name = if civ_at == name_at + 2 { t[name_at + 1].clone() } else { String::new() };
    let civilization = if color_at == civ_at + 2 { t[civ_at + 1].clone() } else { String::new() };
    let mut record = EeScreensDiplomacyPlayer {
        game_result: t[at("result") + 1].parse().unwrap(),
        observer: t[at("observer") + 1] == "1",
        slot: t[at("slot") + 1].parse().unwrap(),
        human: t[at("human") + 1] == "1",
        tribute_fee: f32::from_bits(hex(&t[at("fee") + 1])),
        ..EeScreensDiplomacyPlayer::empty(PlayerId::new(t[at("id") + 1].parse().unwrap()).unwrap())
    };
    let res = at("res");
    for k in 0..5 {
        record.resources[k] = t[res + 1 + k].parse().unwrap();
    }
    let enemies = at("enemies");
    for q in 0..17 {
        record.enemies[q] = t[enemies + 1 + q].parse().unwrap();
    }
    let chat = t[at("chat") + 1].as_bytes();
    for (q, c) in record.send_chat.iter_mut().enumerate() {
        *c = chat[q] == b'1';
    }
    let colour = [hex(&t[color_at + 1]), hex(&t[color_at + 2]), hex(&t[color_at + 3])];
    (index, Some(Player { record, name: name.into_bytes(), civilization: civilization.into_bytes(), colour }))
}

/// `N='text'` or `N=v` pairs after the first word.
fn pairs(line: &str) -> Vec<(u32, String)> {
    let body = line.trim_start().split_once(' ').map_or("", |x| x.1);
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(eq) = rest.find('=') {
        let key: u32 = rest[..eq].trim().parse().unwrap();
        let after = &rest[eq + 1..];
        if let Some(text) = after.strip_prefix('\'') {
            let end = text.find('\'').unwrap();
            out.push((key, text[..end].to_string()));
            rest = &text[end + 1..];
        } else {
            let end = after.find(' ').unwrap_or(after.len());
            out.push((key, after[..end].to_string()));
            rest = &after[end..];
        }
    }
    out
}

#[test]
fn golden_diplomacy() {
    let sim_world = &mut ee_sim::World::new();
    let text = String::from_utf8(GOLDEN.to_vec()).unwrap().replace("\r\n", "\n");
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 1000);
    let mut w = World::default();
    let mut kinds = std::collections::BTreeSet::new();
    for (n, case) in cases.iter().enumerate() {
        let head: Vec<&str> = case[0].split(' ').collect();
        let (event, entity) = if head[2] == "open" {
            (event_of(&head[3..].join(" ")), 0)
        } else {
            (event_of(&head[5..].join(" ")), head[3].parse().unwrap())
        };
        kinds.insert(event.number());
        let mut i = 1;
        let st = tokens(case[i]);
        let players: usize = st[2].parse().unwrap();
        w.current = PlayerId::new(st[4].parse().unwrap());
        w.locked = st[6] == "1";
        w.shift = st[8].parse().unwrap();
        w.close = st[10].parse().unwrap();
        w.players = vec![None; players];
        i += 1;
        while case[i].starts_with("  player ") {
            let (index, p) = read_player(case[i]);
            w.players[index] = p;
            i += 1;
        }
        if case[i].starts_with("  redraw") {
            for (key, value) in pairs(case[i]) {
                w.texts.insert(key, value.into_bytes());
            }
            i += 1;
        }
        assert!(case[i].starts_with("  checks"), "case {n}: {}", case[i]);
        for (key, value) in pairs(case[i]) {
            w.checks.insert(key, value == "1");
        }
        i += 1;
        w.out.clear();
        w.fg.clear();
        w.entity = entity;
        dispatch(&mut w, event, sim_world);
        w.out.push("  result 0".into());
        let mut after = String::from("  after");
        for (control, c) in &w.fg {
            after += &format!(" fg{control}={:08x},{:08x},{:08x}", c[0], c[1], c[2]);
        }
        w.out.push(after);
        let expected = &case[i..];
        for (k, e) in expected.iter().enumerate() {
            assert!(k < w.out.len(), "case {n} ({}): missing line {k}: {e}", case[0]);
            assert_eq!(w.out[k], *e, "case {n} ({}) line {k}", case[0]);
        }
        assert_eq!(w.out.len(), expected.len(), "case {n}: extra lines {:?}", &w.out[expected.len()..]);
    }
    assert_eq!(kinds.len(), 8);
}
