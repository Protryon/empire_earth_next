//! Local sweep tool: timed player orders from a file, sent through the local input, and a JSON-lines unit trace.
//! EE_PROBE=script file, EE_PROBE_OUT=trace file, EE_PROBE_STEP=ms between frames (500).
//! Lines: `<ms> label NAME CLASS X Y [PLAYER]` | `<ms> select NAME..` | `<ms> selclass CLASS X0 Y0 X1 Y1`
//! | `<ms> <GameMessageKind> args..` with args `12`, `1.5f`, `3.5,4.5` (point), `$NAME` (unit id).
use ee_sim::world::{GoalKind, PlayerView, UnitView};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;

pub(super) struct Probe {
    lines: Vec<(i32, Vec<String>)>,
    at: usize,
    labels: BTreeMap<String, u32>,
    goals: HashMap<u32, String>,
    out: std::io::BufWriter<std::fs::File>,
    next: i32,
    step: i32,
    first: bool,
}

impl Probe {
    pub fn open() -> Result<Option<Self>, String> {
        let Some(path) = std::env::var_os("EE_PROBE") else { return Ok(None) };
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut lines = Vec::new();
        for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            let mut words = line.split_whitespace().map(str::to_string);
            let ms = words.next().unwrap().parse().map_err(|e| format!("{line}: {e}"))?;
            lines.push((ms, words.collect()));
        }
        lines.sort_by_key(|l| l.0);
        let out = std::env::var_os("EE_PROBE_OUT").ok_or("EE_PROBE_OUT is not set")?;
        let out = std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?);
        let step = std::env::var("EE_PROBE_STEP").ok().and_then(|v| v.parse().ok()).unwrap_or(500);
        Ok(Some(Self { lines, at: 0, labels: BTreeMap::new(), goals: HashMap::new(), out, next: 0, step, first: true }))
    }

    pub fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }

    pub fn tick(&mut self, ms: i32, world: &ee_sim::World) {
        while self.at < self.lines.len() && self.lines[self.at].0 <= ms {
            let words = self.lines[self.at].1.clone();
            self.at += 1;
            let result = self.run(&words, world);
            let _ = writeln!(self.out, "{{\"ms\":{ms},\"order\":{:?},\"result\":{:?}}}", words.join(" "), result);
        }
        if ms >= self.next {
            self.next = ms + self.step;
            let line = self.frame(ms, world);
            let _ = self.out.write_all(line.as_bytes());
        }
    }

    fn units(world: &ee_sim::World) -> Vec<(u8, UnitView<'_>)> {
        let mut all = Vec::new();
        for (_, p) in world.players() {
            let p = PlayerView::from_player(p);
            all.extend(p.units_in(world).map(|u| (p.id() as u8, u)));
        }
        all
    }

    fn run(&mut self, w: &[String], world: &ee_sim::World) -> String {
        use crate::gamecpp::mrecord::action_record;
        use crate::gamecpp::msg_objs::{selection_packets, selection_record};
        use ee_sim::message_ids::GameMessageKind as M;
        let send = |m| match crate::gamecpp::net::global().local_input(m, None) {
            Ok(_) => "sent".to_string(),
            Err(_) => "REJECTED".to_string(),
        };
        let select = |mut ids: Vec<u32>| {
            ids.sort_unstable();
            let n = ids.len();
            for (kind, data) in selection_packets(&ids, 1, M::SelectUnits) {
                send(selection_record(kind, &data, None));
            }
            format!("selected {n}")
        };
        let num = |i: usize| w.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(-1.);
        match w[0].as_str() {
            "label" => {
                let (class, x, y, owner) = (num(2), num(3), num(4), if w.len() > 5 { num(5) as u8 } else { 1 });
                let best = Self::units(world)
                    .into_iter()
                    .filter(|(p, u)| {
                        *p == owner
                            && u.class_id().is_some_and(|c| class < 0. || c.raw() == class as u16)
                            && !self.labels.values().any(|&id| id == u.id())
                    })
                    .map(|(_, u)| {
                        let [a, b, _] = u.location_in(world);
                        (((a - x).powi(2) + (b - y).powi(2)).sqrt(), u.id())
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                match best {
                    Some((d, id)) => {
                        self.labels.insert(w[1].clone(), id);
                        format!("{id} at {d:.2}")
                    }
                    None => "NONE".into(),
                }
            }
            // the first object of a tile, whoever lists it (trees)
            "tlabel" => {
                let tile = world.map().and_then(|m| m.tile(num(2) as i64, num(3) as i64));
                let unit = tile.and_then(|t| t.units().iter().find_map(|&h| UnitView::from_world_handle(world, h)));
                match unit {
                    Some(u) => {
                        self.labels.insert(w[1].clone(), u.id());
                        format!("{} class {:?} at 0.0", u.id(), u.class_id())
                    }
                    None => "NONE".into(),
                }
            }
            "select" => {
                let ids: Vec<_> = w[1..].iter().filter_map(|n| self.labels.get(n).copied()).collect();
                select(ids)
            }
            "selclass" => {
                let ids = Self::units(world)
                    .into_iter()
                    .filter(|(p, u)| {
                        let [x, y, _] = u.location_in(world);
                        *p == 1
                            && u.class_id().is_some_and(|c| c.raw() == num(1) as u16)
                            && u.hit_points() > 0
                            && u.container_key().is_none()
                            && (w.len() < 6 || (x >= num(2) && y >= num(3) && x <= num(4) && y <= num(5)))
                    })
                    .map(|(_, u)| u.id())
                    .collect();
                select(ids)
            }
            name => {
                let Some(kind) = M::ALL.into_iter().find(|k| format!("{k:?}") == name) else {
                    return "UNKNOWN KIND".into();
                };
                use crate::commands::game_actions::ActionValue as V;
                let mut values = Vec::new();
                for v in &w[1..] {
                    values.push(if let Some(n) = v.strip_prefix('$') {
                        match self.labels.get(n) {
                            Some(&id) => V::Int(id.into()),
                            None => return format!("NO LABEL {n}"),
                        }
                    } else if let Some((a, b)) = v.split_once(',') {
                        V::Point([a.parse().unwrap(), b.parse().unwrap()])
                    } else if let Some(f) = v.strip_suffix('f') {
                        V::Float(f.parse().unwrap())
                    } else {
                        V::Int(v.parse().unwrap())
                    });
                }
                send(action_record(kind, &values))
            }
        }
    }

    fn frame(&mut self, ms: i32, world: &ee_sim::World) -> String {
        let mut s = format!("{{\"ms\":{ms},\"units\":[");
        let names: HashMap<u32, &str> = self.labels.iter().map(|(n, &id)| (id, n.as_str())).collect();
        let all = std::mem::take(&mut self.first);
        let mut first = true;
        for (p, u) in Self::units(world) {
            let id = u.id();
            if p == 0 && !all && !names.contains_key(&id) {
                continue;
            }
            let [x, y, z] = u.location_in(world);
            let name = names.get(&id).copied().unwrap_or("");
            if !std::mem::take(&mut first) {
                s.push(',');
            }
            let class = u.class_id().map_or(-1, |c| i32::from(c.raw()));
            let _ = write!(
                s,
                "{{\"id\":{id},\"n\":\"{name}\",\"p\":{p},\"c\":{class},\"x\":{x:.3},\"y\":{y:.3},\"z\":{z:.2},\"hp\":{},\"built\":{}",
                u.hit_points(),
                u.is_built()
            );
            if u.is_complex() {
                let cx = u.complex_fields();
                let t = u.transform_in(world);
                let _ = write!(
                    s,
                    ",\"cmd\":\"{:?}\",\"act\":{},\"v\":{:.3},\"dir\":[{:.2},{:.2}],\"in\":{},\"cargo\":{},\"power\":{},\"stance\":{:?},\"grp\":{},\"slot\":{},\"ag\":\"{:?}\",\"bq\":{:?},\"cbq\":{},\"shiftb\":{},\"res\":{:?}",
                    u.command_type(),
                    cx.current_physics_action,
                    cx.velocity,
                    t[0][0],
                    t[1][0],
                    u.container(). map_or(0, |c| c.id()),
                    u.cargo_len(),
                    u.power(),
                    u.behavior_id().map_or(-1, |b| i32::from(b.raw())),
                    u.active_group_id().map_or(0, |g| g.to_raw()),
                    u.formation_slot() as i64,
                    u.active_goal_in(world).and_then(|g| g.0),
                    u.build_queue(),
                    cx.citizen_build_queue.len(),
                    cx.has_shift_queued_build,
                    format!("{:?}/{}", u.resource_type(), u.resource_amount()),
                );
                let unit = world.units().get_by_handle(u.key());
                let queue = unit.and_then(|v| v.owned_goal_queue(0));
                let mut goals = String::new();
                let mut debug = String::new();
                for (i, g) in queue.map_or(&[][..], |q| &q.goals[..]).iter().enumerate() {
                    let state = world.goals().kind_state(*g);
                    if i > 0 {
                        goals.push(' ');
                    }
                    match state {
                        Some(GoalKind::Location(l)) => {
                            let _ = write!(
                                goals,
                                "Loc({:.2},{:.2}{})",
                                l.location[0],
                                l.location[1],
                                if l.auto_waypoint { ",auto" } else { "" }
                            );
                        }
                        Some(k) => {
                            let d = format!("{k:?}");
                            goals.push_str(d.split(['(', ' ']).next().unwrap_or(""));
                            debug.push_str(&d);
                        }
                        None => goals.push('?'),
                    }
                }
                let _ = write!(s, ",\"q\":\"{goals}\"");
                let held = unit.and_then(|v| v.owned_goal_queue(1)).map_or(0, |q| q.goals.len());
                if held > 0 {
                    let _ = write!(s, ",\"q1\":{held}");
                }
                let key = format!("{goals}{debug}");
                if !debug.is_empty() && self.goals.get(&id) != Some(&key) {
                    debug.truncate(900);
                    let _ = write!(s, ",\"dbg\":{:?}", debug.replace(['{', '}'], "|"));
                    self.goals.insert(id, key);
                }
            }
            s.push('}');
        }
        s.push(']');
        if all {
            if let Some(map) = world.map() {
                let _ = write!(s, ",\"size\":{},\"terrain\":[", map.size());
                for y in 0..map.size() {
                    for x in 0..map.size() {
                        let t = map.tile(x, y).map_or(-1, |t| t.terrain_type().raw() as i64);
                        let _ = write!(s, "{}{t}", if x + y > 0 { "," } else { "" });
                    }
                }
                s.push(']');
            }
        }
        s.push_str(",\"players\":{");
        for (i, (_, p)) in world.players().enumerate() {
            let p = PlayerView::from_player(p);
            let _ = write!(
                s,
                "{}\"{}\":{:?}",
                if i > 0 { "," } else { "" },
                p.id(),
                [&p.player().saved.resource_caps[..], &[p.player().saved.population_count]].concat()
            );
        }
        s.push_str("},\"sel\":[");
        let group = world
            .players()
            .map(|(_, p)| PlayerView::from_player(p))
            .find(|p| p.id() == 1)
            .and_then(|p| p.active_group_id())
            .and_then(|id| world.groups().get(id));
        for (i, &u) in group.map_or(&[][..], |g| &g.units[..]).iter().enumerate() {
            let id = UnitView::from_world_handle(world, u).map_or(0, |u| u.id());
            let _ = write!(s, "{}{id}", if i > 0 { "," } else { "" });
        }
        s.push_str("]}\n");
        s
    }
}
