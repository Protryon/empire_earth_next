//! Replays `tests/util/util_golden.cpp`'s trace of the original `UGraph.cpp` and `U2DFractal.cpp` over the C interface
//! of the Rust objects: every operation line is applied, and the state lines the driver printed after it must be
//! what the Rust objects print. `golden_util.txt` is the head of the trace (checked in);
//! `EE_UTIL_GOLDEN=<file> cargo test -p ee_util --lib golden -- --nocapture` replays a whole one.

use crate::util::*;

fn series_state(s: &EeUtilSeries) -> String {
    let c = s.color();
    let r = s.range();
    let pts = s.points();
    let mut o = format!(
        "n{} c{:08x},{:08x},{:08x} e{} r{},{},{},{} p",
        pts.len(),
        c.red.to_bits(),
        c.green.to_bits(),
        c.blue.to_bits(),
        s.enabled() as i32,
        r.min_x,
        r.max_x,
        r.min_y,
        r.max_y
    );
    for p in pts {
        o += &format!(" {},{}", p.x, p.y);
    }
    o
}

#[derive(Default, Clone)]
struct Graph {
    graph: EeUtilGraph,
    strings: [String; 3],
}

fn graph_state(slot: usize, g: &Graph, out: &mut Vec<String>) {
    let r = g.graph.range();
    let n = g.graph.len();
    out.push(format!(
        "G{} n{} r{},{},{},{} t{}|{}|{}",
        slot, n, r.min_x, r.max_x, r.min_y, r.max_y, g.strings[0], g.strings[1], g.strings[2]
    ));
    for i in 0..n {
        out.push(format!(" {}", series_state(g.graph.series(i))));
    }
}

fn fractal_rows(f: &EeUtilFractal, d: u32, out: &mut Vec<String>) {
    for x in 0..d {
        let mut row = String::from(" ");
        for y in 0..d {
            row += &format!("{:08x}", f.value(x, y).to_bits());
        }
        out.push(row);
    }
}

/// Replays a trace; returns the number of operations checked.
fn replay(text: &str) -> usize {
    let lines: Vec<&str> = text.lines().collect();
    let mut series: Vec<EeUtilSeries> = Vec::new();
    let mut graphs: Vec<Graph> = Vec::new();
    let mut fractal: Option<(EeUtilFractal, u32)> = None;
    let mut checked = 0;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        at += 1;
        let w: Vec<&str> = line.split(' ').collect();
        let n = |k: usize| -> i64 { w[k].parse().unwrap_or_else(|_| panic!("line {at}: {line}")) };
        let u = |k: usize| n(k) as usize;
        let hex = |k: usize| f32::from_bits(u32::from_str_radix(w[k], 16).unwrap());
        let mut out = Vec::new();
        let mut series_slot = None;
        match w[0] {
            "seq" => {
                series = vec![EeUtilSeries::default(); 6];
                graphs = vec![Graph::default(); 4];
                continue;
            }
            "snew" => {
                series[u(1)] = EeUtilSeries::default();
                series_slot = Some(u(1));
            }
            "scopy" | "sasg" => {
                let copy = series[u(2)].clone();
                series[u(1)] = copy;
                series_slot = Some(u(1));
            }
            "sadd" => {
                series[u(1)].add_point(EeUtilPoint { x: n(2) as _, y: n(3) as _ });
                series_slot = Some(u(1));
            }
            "sclr" => {
                series[u(1)].clear();
                series_slot = Some(u(1));
            }
            "srem" => {
                series[u(1)].remove_point(n(2) as usize);
                series_slot = Some(u(1));
            }
            "scol" => {
                let c = EeUtilColor { red: hex(2), green: hex(3), blue: hex(4) };
                series[u(1)].set_color(c);
                series_slot = Some(u(1));
            }
            "sen" => {
                series[u(1)].set_enabled(n(2) != 0);
                series_slot = Some(u(1));
            }
            "sfromg" => {
                let copy = graphs[u(2)].graph.series(n(3) as usize).clone();
                series[u(1)] = copy;
                series_slot = Some(u(1));
            }
            "gnew" => {
                graphs[u(1)] = Graph::default();
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "gcopy" => {
                let copy = graphs[u(2)].clone();
                graphs[u(1)] = copy;
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "gasg" => {
                let copy = graphs[u(2)].clone();
                graphs[u(1)].graph.assign(&copy.graph);
                graphs[u(1)].strings = copy.strings;
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "gadd" => {
                graphs[u(1)].graph.add_series(&series[u(2)]);
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "gclr" => {
                graphs[u(1)].graph.clear();
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "gprune" => {
                graphs[u(1)].graph.prune();
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "grem" => {
                graphs[u(1)].graph.remove_series(n(2) as usize);
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "gen" => {
                graphs[u(1)].graph.set_enabled(n(2) as usize, n(3) != 0);
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "gtitle" => {
                let k = n(2);
                graphs[u(1)].strings = [format!("title {k}"), format!("x {}", k + 1), format!("y {}", k + 2)];
                graph_state(u(1), &graphs[u(1)], &mut out);
            }
            "gcomb" => {
                let a = graphs[u(1)].graph.clone();
                let b = graphs[u(2)].graph.clone();
                a.combine(&b, &mut graphs[u(3)].graph);
                graph_state(u(3), &graphs[u(3)], &mut out);
            }
            "frac" => {
                let d = n(1) as u32;
                let mut f = EeUtilFractal::new(d);
                f.compute(hex(2), hex(3), n(4) as u32);
                fractal_rows(&f, d, &mut out);
                fractal = Some((f, d));
            }
            "frecomp" => {
                let (f, d) = fractal.as_mut().expect("frecomp after frac");
                f.compute(hex(1), hex(2), n(3) as u32);
                let d = *d;
                fractal_rows(f, d, &mut out);
            }
            "progress" | "register" | "shutdown" | "end" => continue,
            other => panic!("line {at}: unexpected {other:?}: {line}"),
        }
        if let Some(slot) = series_slot {
            out.push(format!("S{} {}", slot, series_state(&series[slot])));
        }
        for expected in out {
            assert_eq!(lines.get(at).copied(), Some(expected.as_str()), "after line {at}: {line}");
            at += 1;
        }
        checked += 1;
    }
    checked
}

#[test]
fn golden_util() {
    let n = replay(include_str!("golden_util.txt"));
    assert!(n > 1000, "{n} operations");
    if let Ok(file) = std::env::var("EE_UTIL_GOLDEN") {
        let text = std::fs::read_to_string(file).expect("the golden file");
        let n = replay(&text);
        println!("{n} operations replayed");
    }
}
