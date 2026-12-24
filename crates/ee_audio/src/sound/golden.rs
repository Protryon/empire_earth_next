//! The golden scenarios: `golden_sound.txt` holds, for each script, what the real C++ `SESoundManager` did (every
//! call into the fake mixer, the results, state dumps), printed by a throwaway driver compiled from the C++ source
//! before it was replaced, over the same fake mixer as `fake.rs`. Here the same script runs against the Rust manager
//! the way the C++ facade calls it, and must print the same.
//!
//! Script ops (one per space-separated group, see `run`): `new`, `file`, `load`, `play`, `playn`, `rel`, `ref`,
//! `stop`, `stopn`, `vol`/`pan`/`pitch`/`params` (by id) and their `...n` forms (by held node), `get`, `getn`,
//! `total`, `ends`, `rem`, `failset`, `scav`, `upd`, `oneshot`, `stopos`, `unload`, `maxch`, `pct`, `prio`,
//! `dump`, `end`.

use crate::sound::codes::{result_code, OK};
use crate::sound::fake::{hex, signed, Fake};
use crate::sound::manager::{CategoryId, Host, InstanceId, Node, Place, SampleId, SoundManager};

/// The original's answer: a sound on the first channel, 0, was not playing.
fn original_is_playing(h: &Fake, n: Node) -> bool {
    let channel = h.node(n).sample.and_then(|s| h.sample_channel(s));
    assert_eq!(SoundManager::node_is_playing(h, n), channel.is_some());
    channel.is_some_and(|channel| channel != 0)
}

struct Run {
    h: Fake,
    m: Option<SoundManager>,
    slots: [Option<Node>; 16],
    out: Vec<String>,
}

fn arg<T: std::str::FromStr>(t: &[&str], i: usize) -> T
where
    T::Err: std::fmt::Debug,
{
    t[i].parse().unwrap_or_else(|e| panic!("{:?}: arg {i}: {e:?}", t))
}

fn u(t: &[&str], i: usize) -> u32 {
    arg::<i64>(t, i) as u32
}

fn category(t: &[&str], i: usize) -> CategoryId {
    CategoryId(u(t, i))
}

fn sample(t: &[&str]) -> SampleId {
    SampleId::from_raw(u(t, 1)).expect("a sample's id")
}

fn instance(t: &[&str]) -> InstanceId {
    InstanceId::from_raw(u(t, 1)).expect("an instance's id")
}

/// An instance as the C++ printed its id (none: -1).
fn instance_text(h: &Fake, n: Option<Node>) -> String {
    signed(n.and_then(|n| h.node(n).instance_id).map(InstanceId::raw)).to_string()
}

impl Run {
    fn node_text(&self, n: Node) -> String {
        let d = self.h.node(n);
        let channel = match d.place {
            Place::Off => -1,
            Place::On(channel) => i64::from(channel),
            Place::Paused => -2,
        };
        let s = d.sample.map_or("-".to_string(), Fake::label);
        format!(
            "{}.{}.{}.{}.{}.{}.{}.{}.{}.{}.{}",
            signed(d.instance_id.map(InstanceId::raw)),
            signed(d.sample_id.map(SampleId::raw)),
            d.instance_index.map_or(-1, |i| i as i64),
            channel,
            signed(d.category.map(|c| c.0)),
            d.max_instances,
            s,
            hex(d.volume),
            hex(d.pan),
            hex(d.pitch),
            self.h.refs(n)
        )
    }

    fn dump(&self) -> String {
        let m = self.m.as_ref().unwrap();
        let ch: Vec<String> = m.channels.iter().map(|c| c.map_or("-".to_string(), |n| self.node_text(n))).collect();
        let pq: Vec<String> = m.paused.iter().map(|&n| self.node_text(n)).collect();
        let pm: Vec<String> = m.paused_instances.keys().map(|k| k.raw().to_string()).collect();
        let cat: Vec<String> = m
            .categories
            .iter()
            .map(|c| {
                c.map_or("-".to_string(), |c| {
                    format!("{}/{}/{}", c.max_instances, c.number_of_instances, c.priority as i32)
                })
            })
            .collect();
        let snd: Vec<String> = m
            .sounds
            .iter()
            .map(|s| {
                let insts = s.instances.as_ref().map_or("-".to_string(), |i| {
                    format!("[{}]", i.iter().map(|&n| self.node_text(n)).collect::<Vec<_>>().join(","))
                });
                format!("{}:{}:{}", String::from_utf8_lossy(&s.name), s.load_count, insts)
            })
            .collect();
        let os: Vec<String> = m
            .one_shots
            .iter()
            .map(|o| format!("{}/{}/{}", Fake::label(o.sample), o.sample_id.raw(), o.instance_id.raw()))
            .collect();
        format!(
            "ch=[{}] pq=[{}] pm=[{}] cat=[{}] snd=[{}] os=[{}] next={} avail={} live={}",
            ch.join(","),
            pq.join(","),
            pm.join(","),
            cat.join(","),
            snd.join(","),
            os.join(","),
            m.next_instance_id.raw(),
            m.available_channels,
            self.h.live_nodes()
        )
    }

    fn op(&mut self, t: &[&str]) -> String {
        let h = &mut self.h;
        let r: String = match t[0] {
            "new" => {
                let mut n = u(t, 2);
                if n == 0 {
                    h.log.push("chcount".to_string());
                    n = 8;
                }
                self.m = Some(SoundManager::new(u(t, 1), n));
                String::new()
            }
            "file" => {
                h.add_file(t[1], u(t, 2), u(t, 3));
                String::new()
            }
            "ends" => {
                h.end_channel(u(t, 1));
                String::new()
            }
            "rem" => {
                h.remaining.insert(arg::<usize>(t, 1) - 1, arg(t, 2));
                String::new()
            }
            "failset" => {
                h.fail_channels.push(u(t, 1));
                String::new()
            }
            "rel" => {
                if let Some(n) = self.slots[arg::<usize>(t, 1)].take() {
                    h.node_dereference(n);
                }
                String::new()
            }
            "dump" => return self.dump(),
            "end" => {
                let mut m = self.m.take().unwrap();
                m.destroy(h);
                format!("live={} samples={}", h.live_nodes(), h.live_samples())
            }
            _ => {
                let m = self.m.as_mut().unwrap();
                match t[0] {
                    "load" => {
                        signed(m.load(h, t[1].as_bytes(), category(t, 2), u(t, 3)).map(SampleId::raw)).to_string()
                    }
                    "play" => {
                        let play = |id| m.play(h, id, arg(t, 2), arg(t, 3), arg(t, 4), arg::<u8>(t, 5) != 0);
                        let n = SampleId::from_raw(u(t, 1)).and_then(play);
                        let text = instance_text(h, n);
                        if let Some(n) = n {
                            h.node_dereference(n);
                        }
                        text
                    }
                    "playn" => {
                        let play = |id| m.play(h, id, arg(t, 3), arg(t, 4), arg(t, 5), arg::<u8>(t, 6) != 0);
                        let n = SampleId::from_raw(u(t, 2)).and_then(play);
                        self.slots[arg::<usize>(t, 1)] = n;
                        instance_text(h, n)
                    }
                    "ref" => {
                        let n = InstanceId::from_raw(u(t, 2)).and_then(|id| m.find_instance(h, id));
                        if let Some(n) = n {
                            h.node_reference(n);
                        }
                        self.slots[arg::<usize>(t, 1)] = n;
                        instance_text(h, n)
                    }
                    "stop" => {
                        if let Some(id) = InstanceId::from_raw(u(t, 1)) {
                            m.stop(h, id, arg::<u8>(t, 2) != 0);
                        }
                        OK.to_string()
                    }
                    "stopn" => {
                        // Stop(node): the node's id, then Stop(id)
                        let id = self.slots[arg::<usize>(t, 1)].and_then(|n| h.node(n).instance_id);
                        if let Some(id) = id {
                            m.stop(h, id, arg::<u8>(t, 2) != 0);
                        }
                        OK.to_string()
                    }
                    "vol" => result_code(m.set_volume(h, instance(t), arg(t, 2))).to_string(),
                    "pan" => result_code(m.set_pan(h, instance(t), arg(t, 2))).to_string(),
                    "pitch" => result_code(m.set_pitch(h, instance(t), arg(t, 2))).to_string(),
                    "params" => {
                        result_code(m.set_parameters(h, instance(t), arg(t, 2), arg(t, 3), arg(t, 4))).to_string()
                    }
                    "voln" | "pann" | "pitchn" | "paramsn" => {
                        // the C++ node setters do nothing for a null node
                        let Some(n) = self.slots[arg::<usize>(t, 1)] else { return format!("{}=0", t[0]) };
                        result_code(match t[0] {
                            "voln" => SoundManager::node_set_volume(h, n, arg(t, 2)),
                            "pann" => SoundManager::node_set_pan(h, n, arg(t, 2)),
                            "pitchn" => SoundManager::node_set_pitch(h, n, arg(t, 2)),
                            _ => SoundManager::node_set_parameters(h, n, arg(t, 2), arg(t, 3), arg(t, 4)),
                        })
                        .to_string()
                    }
                    "get" => {
                        let id = instance(t);
                        let a = m.is_looping(h, id) as u8;
                        let node = m.find_instance(h, id);
                        let b = node.is_some_and(|n| original_is_playing(h, n)) as u8;
                        let (pan, pitch, vol) = (m.pan(h, id), m.pitch(h, id), m.volume(h, id));
                        let (sid, rate) = (m.sample_id(h, id), m.sample_rate(h, id));
                        let left = m.time_left_of(h, id).raw();
                        format!(
                            "{a},{b},{},{},{},{},{rate},{left}",
                            hex(pan),
                            hex(pitch),
                            hex(vol),
                            signed(sid.map(SampleId::raw))
                        )
                    }
                    "getn" => match self.slots[arg::<usize>(t, 1)] {
                        Some(n) => format!(
                            "{},{},{},{},{},{}",
                            SoundManager::node_is_looping(h, n) as u8,
                            original_is_playing(h, n) as u8,
                            hex(SoundManager::node_pan(h, n)),
                            hex(SoundManager::node_pitch(h, n)),
                            signed(h.node(n).sample_id.map(SampleId::raw)),
                            instance_text(h, Some(n))
                        ),
                        None => format!("0,0,{},{},-1,-1", hex(0.0), hex(0.0)),
                    },
                    "total" => m.total_play_time_of(h, sample(t)).raw().to_string(),
                    "scav" => {
                        let muted = arg::<u8>(t, 1) != 0;
                        m.update_one_shots(h);
                        m.scavenge(h, muted);
                        m.update_one_shots(h);
                        String::new()
                    }
                    "upd" => {
                        m.update_one_shots(h);
                        String::new()
                    }
                    "oneshot" => {
                        if let Some(id) = InstanceId::from_raw(u(t, 2)) {
                            m.register_one_shot(h, sample(t), id);
                        }
                        OK.to_string()
                    }
                    "stopos" => {
                        m.stop_all_one_shots(h);
                        OK.to_string()
                    }
                    "unload" => result_code(m.unload(h, sample(t))).to_string(),
                    "maxch" => result_code(m.set_max_channels(h, u(t, 1))).to_string(),
                    "pct" => m.set_category_percentage(category(t, 1), arg(t, 2)).to_string(),
                    "prio" => result_code(m.set_category_priority(category(t, 1), u(t, 2))).to_string(),
                    other => panic!("unknown op {other}"),
                }
            }
        };
        let calls = std::mem::take(&mut self.h.log);
        let mut s = t[0].to_string();
        if !calls.is_empty() {
            s += &format!("{{{}}}", calls.join(" "));
        }
        if !r.is_empty() {
            s += "=";
            s += &r;
        }
        s
    }
}

/// Runs a script (ops separated by `;`) and returns its output (one entry per op, separated by ` | `).
pub fn run(script: &str) -> String {
    let mut r = Run { h: Fake::default(), m: None, slots: [None; 16], out: Vec::new() };
    for op in script.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let t: Vec<&str> = op.split(' ').collect();
        let s = r.op(&t);
        r.out.push(s);
    }
    r.out.join(" | ")
}

#[test]
fn scenarios_equal_the_cpp_sound_manager() {
    let golden = include_str!("golden_sound.txt");
    let mut n = 0;
    for l in golden.lines().filter(|l| l.starts_with("sm\t")) {
        let f: Vec<&str> = l.split('\t').collect();
        let got = run(f[2]);
        if got != f[3] {
            let g: Vec<&str> = got.split(" | ").collect();
            let w: Vec<&str> = f[3].split(" | ").collect();
            let at = g.iter().zip(&w).position(|(a, b)| a != b).unwrap_or(g.len().min(w.len()));
            panic!(
                "scenario {}: first difference at op {at}\n rust: {}\n c++:  {}",
                f[1],
                g.get(at).unwrap_or(&"<end>"),
                w.get(at).unwrap_or(&"<end>")
            );
        }
        n += 1;
    }
    assert!(n >= 10, "only {n} scenarios");
}
