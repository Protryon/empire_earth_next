"""TEST ONLY: the simulation oracle for the Rust port (docs/RUST_PLAN.md 2.1, 3): seeded EE-SIM games and their AI traces.

  python -I tools/sim_oracle.py run NAME [--exe EXE] [--seeds 2-7] [--jobs 3] [--data open] [--checksums] [--input-tape]
                                       [--autosave-ms N]                              -> build/rust_oracle/NAME/
  python -I tools/sim_oracle.py compare BASE NAME [--root DIR]
  python -I tools/sim_oracle.py ticks BASE NAME [--root DIR]
  python -I tools/sim_oracle.py saveload NAME [--exe EXE] [--seeds 2-7] [--at 600,1350,2100] [--jobs 3] [--data open]
                                        [--compare-only] [--settings oracle,islands,...|all] [--clean] [--input-tape]
                                        [--expect FILE] [--write-expect FILE] [--play N] [--load-exe EXE]
  python -I tools/sim_oracle.py reload NAME [--exe EXE] [--seeds 2-7] [--engines classic_lua,boom,ageofai]
                                       [--game-seconds 2700] [--jobs 3] [--data open]
  python -I tools/sim_oracle.py native NAME [--root DIR] [--data-root DIR] [--batches N | --through-end] [--require-tape] [--release]
                                      [--setting oracle|late|space|next] [--at 1000|1900]
  python -I tools/sim_oracle.py crossings NAME [--exe EXE] [--base-exe EXE] [--maps space,sea] [--seed 2] [--data open]
                                          [--dump-every SECONDS]
  python -I tools/sim_oracle.py noweather NAME [--exe EXE] [--seed 2] [--data open]
  python -I tools/sim_oracle.py selftest

`run` plays a 2-AI Hard game of 2700 game seconds per seed (no cheats) and keeps its EE-AI trace. `compare` checks the
decision lines (EE-AI, not EE-AIPROF's timings) of two runs seed by seed and names the first difference. A port must
leave every seed identical; a deliberate change is a rebaseline in its own commit. --root reads BASE from another
checkout's build/rust_oracle (e.g. the main checkout's reference run `ref`).

--input-tape records the continued game's ordered batches and save markers in inputs-SEED.eeib.
native --require-tape checks that each save resumes from its recorded input marker, even on packet-free ticks.
The default eight archives use oracle, late, space and next. With --setting calamity the replay driver also
performs EE-SIM's five-minute casts, which happen outside the recorded command stream. The larger plains game
can be checked separately with --setting plains-medium-3ai.
--checksums also writes EE-SIM's per-communications-tick checksum lines (--checksum-trace, ct-SEED.txt: the tick, the
physics random seed, the out-of-synch checksum, units, AI; docs/RUST_PLAN.md R5a.1). Reading them changes nothing, so
the EE-AI trace of such a run equals one without. `ticks` compares two runs' checksum lines and names the first
divergent communications tick and the fields that differ there: it pins a divergence to one 350 ms tick where
`compare` pins it to a decision. --autosave-ms runs the game's autosave (EE-SIM's default is none): a save must not
change the game (R5a.2), so such a run must trace like one without. `selftest` checks the tick comparison on made-up
traces (no game).

`saveload` is the "load equals continue" test (R5a.2): per seed, one game to the end with the checksum lines and a save
at each --at game second (EE-SIM --save-at: save-SEED-T.ees); then, per save, a fresh process loads it (EE-SIM
--load-save, the game's Load Game screen) and plays to the same end with the checksum lines (ct-SEED-load-T.txt). From
the loaded game's first tick on, its lines must equal the continued game's at the same game ms (the CT number aside:
EE-SIM counts it from the process's first tick). It names the first divergent tick per save. --compare-only compares
the files of an earlier run.

--settings plays the test in other games than the oracle's (SETTINGS: map types and sizes, 3-4 computer players,
other difficulties, the capture profiles' later start epochs, the calamity casts, the next engine), each into
build/rust_oracle/NAME-SETTING, and ends with a table of the saves that continue identically per setting. The loaded
game gets the same options as the continued one. Every game's stage slot is deleted when it ends; --clean also deletes
the saves, AI traces and reports once compared (the checksum lines, logs and saveload.txt stay).

--load-exe loads the saves with another program than the one that wrote them: run it both ways round to show that a
version reads the saves of the one before it, and the other way.

Many saves of one game find most for the time: --at 300-2600:50 --play 60 loads each of its 47 saves for 60 game seconds.

`reload` finds what the computer players' scripts keep outside their memory, without a save: per engine and seed it
plays the game twice, the second time with EE_AI_RELOAD=1 (a new script host at every turn, restored from the memory a
save would hold), and compares the checksum lines. The two must be identical.

`crossings` plays what the computer players' own games never reach, in two games of six minutes, one with
space between the towns and one with the sea (tests/ai_units/crossings.lua): troops loaded into transports of the
space, the sea and the air, carried to the enemy's shore and unloaded there, twice; the big ships' battle; and the
units' powers, all but the flaming arrows and the pilum. It fails when a game reached less than CROSSINGS lists. With
--base-exe it plays them with that program too, on the same data, and every checksum line must be the same.

`noweather` loads a save that holds no weather (older files may hold none), saves that game and loads it again: the new
file must hold none either and continue identically. About a minute.

--write-expect FILE writes each save's outcome (SETTING SEED T, then END when it continues identically or the ticks it
ran equal); --expect FILE makes the exit code that of a gate: it fails only when a save does worse than its line (fewer
equal ticks, or not END where END was expected) and names saves that did better (tools/saveload_expect.txt: the merge
chain's expectations).
"""
import argparse
import concurrent.futures
import hashlib
import io
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "build" / "rust_oracle"
STAGES = ROOT / "build" / "sim" / "stage"   # tools/sim.py's stage slots

GAME_SECONDS = 2700   # the oracle game's cap

# saveload --settings: the games beyond the oracle's (EE-SIM options after the oracle's, which they override). The
# map types are the Random Map Scripts' (the lobby's lines), the sizes and difficulties the lobby's; late and space are
# tools/sim_capture.py's profiles of those names, calamity its calamity game.
SETTINGS = {
    "oracle": [],
    "plains-medium-3ai": ["--map-type", "Plains", "--map-size", "Medium", "--ai", "3"],
    "islands": ["--map-type", "Large Islands"],
    "highlands-large-4ai": ["--map-type", "Highlands", "--map-size", "Large", "--ai", "4"],
    "mediterranean-easy": ["--map-type", "Mediterranean", "--difficulty", "Easy"],
    "medium-difficulty": ["--difficulty", "#1"],   # the middle of the three (gameoptions difficulties)
    "late": ["--cheats", "all", "--ai", "3", "--lobby", "183=#5"],
    "space": ["--cheats", "all", "--ai", "3", "--lobby", "183=#9"],
    "calamity": ["--calamities"],
    "next": ["--engine", "next"],
}


def seeds(text):
    out = []
    for part in text.split(","):
        a, _, b = part.partition("-")
        out += list(range(int(a), int(b or a) + 1))
    return out


def save_times(text):
    """--at: seconds and FROM-TO:STEP ranges, both ends included ("600,1000-1200:100" -> 600, 1000, 1100, 1200)."""
    out = []
    for part in filter(None, text.split(",")):
        span, _, step = part.partition(":")
        first, _, last = span.partition("-")
        out += range(int(first), int(last or first) + 1, int(step or 1))
    return sorted(set(out))


def one(name, exe, seed, data, checksums=False, autosave_ms=0, extra=(), suffix="", settings=(), unstage=False,
        game_seconds=GAME_SECONDS, out=None, input_tape=False, env=None):
    """One EE-SIM game -> (seed, exit code, trace size). suffix names a variant's files (e.g. "-load-600"); settings
    are EE-SIM options after the oracle's (SETTINGS); unstage deletes the game's stage slot when it ends. out (default
    OUT/name) is the folder of its files (tools/sim_xplat.py's); game_seconds the cap (the oracle's: 2700); env adds variables."""
    d = pathlib.Path(out) if out else OUT / name
    d.mkdir(parents=True, exist_ok=True)
    tag = f"{seed}{suffix}"
    trace, report = d / f"trace-{tag}.txt", d / f"report-{tag}.json"
    extra = (["--checksum-trace", str(d / f"ct-{tag}.txt")] if checksums else []) + list(extra)
    # Never pair fresh saves with a recording left by an older run of the same name.
    tape = d / f"inputs-{tag}.eeib"
    tape.unlink(missing_ok=True)
    if input_tape:
        extra += ["--input-tape", str(tape)]
    if autosave_ms:
        extra += ["--autosave-ms", str(autosave_ms)]
    slot = f"oracle-{name}-{tag}"
    r = subprocess.run([sys.executable, "-I", str(ROOT / "tools" / "sim.py"), "--data", data, "--slot",
                        slot, "--exe", str(exe), "--", "--seed", str(seed), "--difficulty", "Hard",
                        "--game-seconds", str(game_seconds), "--cheats", "none", *settings, "--report", str(report), "--ai-trace",
                        "--trace", str(trace), *extra], cwd=ROOT, capture_output=True, text=True,
                       env={**os.environ, **(env or {})})
    (d / f"log-{tag}.txt").write_text(r.stdout + r.stderr)
    if unstage:
        shutil.rmtree(STAGES / slot, ignore_errors=True)
    return seed, r.returncode, trace.stat().st_size if trace.exists() else -1


def decisions(p):
    return [l.rstrip("\r\n") for l in p.read_text(errors="replace").splitlines() if " EE-AI " in l]


def tick_lines(p):
    """A checksum trace's lines (EESim.cpp ChecksumLine: "CT <n> key=value ...") -> [(ct, {key: value})]."""
    out = []
    for line in p.read_text(errors="replace").splitlines():
        parts = line.split()
        if len(parts) < 2 or parts[0] != "CT":
            continue
        out.append((int(parts[1]), dict(kv.split("=", 1) for kv in parts[2:] if "=" in kv)))
    return out


def tick_gap(path, lines):
    """Each file starts numbering at one, even when loading a saved game."""
    for expected, (actual, _) in enumerate(lines, 1):
        if actual != expected:
            return f"INCOMPLETE checksum trace {path}: expected CT {expected}, found CT {actual}"
    return None


def first_tick_difference(la, lb):
    """Two checksum traces -> None when equal, else (index, the fields that differ, why). A run that stops earlier
    (a shorter trace whose lines all agree) differs at the first tick it lacks."""
    for i, ((ca, fa), (cb, fb)) in enumerate(zip(la, lb)):
        if ca != cb or fa != fb:
            keys = (["ct"] if ca != cb else []) + [k for k in dict.fromkeys([*fa, *fb]) if fa.get(k) != fb.get(k)]
            return i, keys, "differs"
    if len(la) != len(lb):
        return min(len(la), len(lb)), [], "ends"
    return None


def show_tick(line):
    return f"CT {line[0]} " + " ".join(f"{k}={v}" for k, v in line[1].items()) if line else "(none)"


def compare_ticks(base_dir, name_dir, seed_list, out=sys.stdout):
    """Seed by seed, the first divergent communications tick of two runs' checksum traces -> the failure count."""
    bad = 0
    for seed in seed_list:
        pa, pb = base_dir / f"ct-{seed}.txt", name_dir / f"ct-{seed}.txt"
        if not pa.exists() or not pb.exists():
            print(f"seed {seed}: MISSING {pa if not pa.exists() else pb} (run with --checksums)", file=out)
            bad += 1
            continue
        la, lb = tick_lines(pa), tick_lines(pb)
        if not la:
            print(f"seed {seed}: EMPTY baseline", file=out)
            bad += 1
            continue
        gap = tick_gap(pa, la) or tick_gap(pb, lb)
        if gap:
            print(f"seed {seed}: {gap}", file=out)
            bad += 1
            continue
        diff = first_tick_difference(la, lb)
        if diff is None:
            last = la[-1][1]
            print(f"seed {seed}: identical ({len(la)} ticks, to PT {last.get('pt')}, game ms {last.get('ms')})",
                  file=out)
            continue
        bad += 1
        i, keys, _ = diff
        a, b = (la[i] if i < len(la) else None), (lb[i] if i < len(lb) else None)
        ct, ms = (a or b)[0], (a or b)[1].get("ms")
        print(f"seed {seed}: FIRST DIVERGENT TICK CT {ct} (game ms {ms}, line {i} of {len(la)}/{len(lb)}): "
              + (", ".join(keys) if keys else "one run ends there"), file=out)
        if i > 0:
            print(f"  last equal {show_tick(la[i - 1])}", file=out)
        print(f"  {base_dir.name:>10} {show_tick(a)}\n  {name_dir.name:>10} {show_tick(b)}", file=out)
    print("ticks:", "PASS" if not bad else f"FAIL ({bad})", file=out)
    return bad


# EE-SIM's line number (it counts from the process's first tick) and the session's user-input count (gU531CF0: reset
# by every load, as in the original; the multiplayer checksum sums it, nothing plays by it). "oos" is compared without
# that count (load_fields).
LOAD_IGNORED = ("ct", "inputs")


def load_fields(fields):
    """A checksum line's fields as the load comparison sees them: oos less the input count it sums
    (EEPhysics::GetOutOfSynchChecksum adds gU531CF0)."""
    out = dict(fields)
    if "oos" in out and "inputs" in out:
        out["oos"] = f"{(int(out['oos'], 16) - int(out['inputs'])) & 0xffffffff:08x}"
    return out


def load_difference(cont, load, until_ms=None):
    """A continued game's checksum lines and those of the game loaded from its save -> (status, detail): "ok" when the
    loaded lines equal the continued ones from the loaded game's first tick on (aligned by game ms, LOAD_IGNORED
    aside), "differs" with (index into cont, index into load, the fields), "unaligned" when the continued game has no
    line at the loaded game's first ms, "empty" when the loaded game wrote none, "ends" when one stops first. A loaded
    game told to stop at until_ms (saveload --play) may stop there before the continued one."""
    if not load:
        return "empty", None
    ms0 = load[0][1].get("ms")
    start = next((j for j, (_, f) in enumerate(cont) if f.get("ms") == ms0), None)
    if start is None:
        return "unaligned", ms0
    for i, ((_, fc), (_, fl)) in enumerate(zip(cont[start:], load)):
        fc, fl = load_fields(fc), load_fields(fl)
        keys = [k for k in dict.fromkeys([*fc, *fl]) if k not in LOAD_IGNORED and fc.get(k) != fl.get(k)]
        if keys:
            return "differs", (start, i, keys)
    stopped = until_ms is not None and load[-1][1].get("ms", "").isdigit() and int(load[-1][1]["ms"]) >= until_ms
    if len(cont) - start != len(load) and not (stopped and len(load) < len(cont) - start):
        return "ends", (start, min(len(cont) - start, len(load)))
    return "ok", (start, len(load))


def play_end(t, play):
    """The game second at which a game loaded from the save of second t stops (--play; the oracle's cap without it)."""
    return min(GAME_SECONDS, t + play) if play else GAME_SECONDS


def compare_loads(d, seed_list, at, out=sys.stdout, results=None, play=0):
    """Every save of a saveload run against its continued game -> the failure count. results (a dict) gets each save's
    outcome by (seed, t): "END" when it continues identically, else the ticks it ran equal,
    "-" when missing or "INVALID" for gaps. play: the seconds each loaded game was played (--play; 0: to the end)."""
    bad = 0
    results = {} if results is None else results
    for seed in seed_list:
        pc = d / f"ct-{seed}.txt"
        cont = tick_lines(pc) if pc.exists() else []
        for t in at:
            pl = d / f"ct-{seed}-load-{t}.txt"
            what = f"seed {seed} save {t} s"
            if not cont or not pl.exists():
                print(f"{what}: MISSING {pc if not cont else pl}", file=out)
                bad += 1
                results[(seed, t)] = "-"
                continue
            load = tick_lines(pl)
            gap = tick_gap(pc, cont) or tick_gap(pl, load)
            if gap:
                print(f"{what}: {gap}", file=out)
                bad += 1
                results[(seed, t)] = "INVALID"
                continue
            # the last line is that of the last whole communications tick (350 ms) before the stop
            status, detail = load_difference(cont, load, play_end(t, play) * 1000 - 350 if play else None)
            results[(seed, t)] = ("END" if status == "ok" else str(detail[1]) if status in ("differs", "ends")
                                  else "0")
            if status == "ok":
                start, n = detail
                print(f"{what}: identical (loaded at game ms {cont[start][1].get('ms')}, {n} ticks to game ms "
                      f"{load[-1][1].get('ms')})", file=out)
                continue
            bad += 1
            if status == "differs":
                start, i, keys = detail
                print(f"{what}: FIRST DIVERGENT TICK game ms {load[i][1].get('ms')} ({i} ticks after the load at "
                      f"game ms {load[0][1].get('ms')}): {', '.join(keys)}", file=out)
                if i > 0:
                    print(f"  last equal {show_tick(load[i - 1])}", file=out)
                print(f"  continued {show_tick(cont[start + i])}\n     loaded {show_tick(load[i])}", file=out)
            elif status == "unaligned":
                print(f"{what}: the loaded game starts at game ms {detail}, which the continued game never reached "
                      f"on a tick", file=out)
            elif status == "ends":
                start, n = detail
                print(f"{what}: equal for {n} ticks, then one game ends (continued {len(cont) - start}, loaded "
                      f"{len(load)})", file=out)
            else:
                print(f"{what}: the loaded game wrote no tick (log-{seed}-load-{t}.txt)", file=out)
    print("saveload:", "PASS" if not bad else f"FAIL ({bad})", file=out)
    return bad


def native_trace(trace, continued, reload):
    """Check the standalone post-repair sample and every subsequent batch against both game traces."""
    def parse(path, loaded):
        rows = []
        lines = path.read_text().splitlines()
        # The original run can itself start by loading a campaign scenario.
        has_header = loaded or (bool(lines) and lines[0].startswith("LOADED "))
        for i, line in enumerate(lines, 0 if has_header else 1):
            label = f"CT {i}" if i else "LOADED"
            if not line.startswith(label + " "):
                raise ValueError(f"{path}: expected {label}")
            fields = line[len(label) + 1:].split()
            data = dict(field.split("=", 1) for field in fields)
            if len(data) != len(fields) or data.keys() != {"pt", "tick", "ms", "rng", "oos", "units", "ai", "inputs"}:
                raise ValueError(f"{path}: incomplete or duplicate fields at {label}")
            rows.append(data)
        if not rows or (has_header and len(rows) == 1):
            raise ValueError(f"{path}: missing tick data")
        return rows

    run = parse(trace, True)
    game = parse(reload, True)
    original = parse(continued, False)
    pt = game[0]["pt"]
    matches = [i for i, row in enumerate(original) if row["pt"] == pt]
    if len(matches) != 1:
        raise ValueError(f"{continued}: expected a unique save tick at PT {pt}")
    start = matches[0]
    if len(run) != len(game) or len(run) != len(original) - start:
        raise ValueError(f"trace lengths differ from PT {pt}: {len(run)}, {len(game)}, {len(original) - start}")
    base = int(original[start]["inputs"])
    for i, row in enumerate(run):
        # The standalone load includes repairs. EE-SIM emits its header before them.
        expected = original[start + i].copy()
        expected["inputs"] = str(int(expected["inputs"]) - base)
        expected["oos"] = f"{(int(expected['oos'], 16) - base) & 0xffffffff:08x}"
        references = [(continued, expected)]
        if i:
            references.append((reload, game[i]))
        for path, reference in references:
            if row != reference:
                key = next(k for k in row if row[k] != reference[k])
                raise ValueError(f"{path} at CT {i}: expected {key}={reference[key]}, got {row[key]}")
    return len(run) - 1


def selftest():
    """The tick comparison on made-up traces: equal, a field change, an early end, a missing file, the parse."""
    line = "CT {} pt={} tick={} ms={} rng=0000abcd oos={} units=10/00000001 ai=00000002 inputs=3\n"
    checks = []
    with tempfile.TemporaryDirectory() as tmp:
        a, b = pathlib.Path(tmp, "a"), pathlib.Path(tmp, "b")
        a.mkdir()
        b.mkdir()
        script = pathlib.Path(tmp, "data", "ai", "main.lua")
        script.parent.mkdir(parents=True)
        digests = []
        for text in ("return 1", "return 2", "return 1"):
            script.write_text(text)
            digests.append(data_digest(pathlib.Path(tmp, "data")))
        checks.append(("changed data", digests[0] == digests[2] != digests[1]))
        rows = [line.format(k, 14 * k, 14 * k, 350 * k, "00000000") for k in range(1, 6)]
        trace, full_run, reload = (a / name for name in ("native", "full", "reload"))
        full_run.write_text("".join(rows))
        after = "LOADED " + rows[3].split(" ", 2)[2] + rows[4].replace("CT 5 ", "CT 1 ")
        after = after.replace("inputs=3", "inputs=0").replace("oos=00000000", "oos=fffffffd")
        trace.write_text(after)
        reload.write_text(after.replace("rng=0000abcd", "rng=00000000", 1))
        checks.append(("native repair", native_trace(trace, full_run, reload) == 1))
        initial = line.format(0, 0, 45, 0, "00000000").replace("CT 0 ", "LOADED ")
        full_run.write_text(initial + "".join(rows))
        checks.append(("campaign header", native_trace(trace, full_run, reload) == 1))
        full_run.write_text("".join(rows))
        for case, text in [("header", after.replace("inputs=0", "inputs=1", 1)),
                           ("gap", after.replace("CT 1", "CT 2")),
                           ("short", after.splitlines()[0]),
                           ("drift", after.replace("pt=70", "pt=71"))]:
            trace.write_text(text)
            try:
                native_trace(trace, full_run, reload)
            except ValueError:
                continue
            checks.append((f"native {case}", False))
        for seed in (1, 2, 3, 4):
            (a / f"ct-{seed}.txt").write_text("".join(rows))
        (b / "ct-1.txt").write_text("".join(rows))
        (b / "ct-2.txt").write_text("".join(rows[:3]) + rows[3].replace("oos=00000000", "oos=0000beef") + rows[4])
        (b / "ct-3.txt").write_text("".join(rows[:2]))

        def run(seed):
            out = io.StringIO()
            return compare_ticks(a, b, [seed], out), out.getvalue()

        bad, text = run(1)
        checks.append(("equal", bad == 0 and "identical (5 ticks, to PT 70, game ms 1750)" in text))
        bad, text = run(2)
        checks.append(("field", bad == 1 and "FIRST DIVERGENT TICK CT 4 (game ms 1400, line 3 of 5/5): oos" in text
                       and "last equal CT 3 " in text and "oos=0000beef" in text))
        bad, text = run(3)
        checks.append(("ends", bad == 1
                       and "FIRST DIVERGENT TICK CT 3 (game ms 1050, line 2 of 5/2): one run ends there" in text))
        bad, text = run(4)
        checks.append(("missing", bad == 1 and "MISSING" in text and "ticks: FAIL (1)" in text))
        checks.append(("parse", tick_lines(a / "ct-1.txt")[1] == (2, dict(
            pt="28", tick="28", ms="700", rng="0000abcd", oos="00000000", units="10/00000001", ai="00000002",
            inputs="3"))))
        checks.append(("ct", first_tick_difference([(1, {}), (2, {})], [(1, {}), (3, {})]) == (1, ["ct"], "differs")))
        # load equals continue: the loaded game's lines from the save on, renumbered (ct ignored)
        cont = tick_lines(a / "ct-1.txt")
        load = [(k - 2, f) for k, f in cont[2:]]
        checks.append(("load ok", load_difference(cont, load) == ("ok", (2, 3))))
        changed = [(k, dict(f, rng="00000bad") if k == 2 else f) for k, f in load]
        checks.append(("load differs", load_difference(cont, changed) == ("differs", (2, 1, ["rng"]))))
        checks.append(("load ends", load_difference(cont, load[:2]) == ("ends", (2, 2))))
        checks.append(("load unaligned", load_difference(cont, [(1, dict(ms="1"))]) == ("unaligned", "1")))
        checks.append(("load stopped", load_difference(cont, load[:2], 1400) == ("ok", (2, 2))))
        checks.append(("load stopped early", load_difference(cont, load[:2], 1750) == ("ends", (2, 2))))
        checks.append(("save times", save_times("1900,600,1000-1200:100") == [600, 1000, 1100, 1200, 1900]))
        sl = pathlib.Path(tmp, "sl")
        sl.mkdir()
        (sl / "ct-1.txt").write_text("".join(rows))

        def loaded_rows(start):
            return "".join(row.replace(f"CT {i + start} ", f"CT {i} ", 1)
                           for i, row in enumerate(rows[start:], 1))

        (sl / "ct-1-load-1.txt").write_text(loaded_rows(2))
        (sl / "ct-1-load-2.txt").write_text(loaded_rows(1).replace("inputs=3", "inputs=4", 1))
        out = io.StringIO()
        bad = compare_loads(sl, [1], [1, 2, 3], out)
        text = out.getvalue()
        checks.append(("saveload", bad == 2 and "seed 1 save 1 s: identical (loaded at game ms 1050, 3 ticks" in text
                       and "seed 1 save 2 s: FIRST DIVERGENT TICK game ms 700 (0 ticks after" in text
                       and "inputs" in text and "seed 1 save 3 s: MISSING" in text))
        (sl / "ct-1.txt").write_text("".join(rows[:3] + rows[4:]))
        out = io.StringIO()
        results = {}
        bad = compare_loads(sl, [1], [1], out, results)
        checks.append(("trace gap", bad == 1 and results[(1, 1)] == "INVALID"
                       and "expected CT 4, found CT 5" in out.getvalue()
                       and "DIVERGENT" not in out.getvalue()))
        # the gate's expectation file: worse fails, equal and better pass
        exp = pathlib.Path(tmp, "expect.txt")
        exp.write_text("# a comment\nx 1 1 END\nx 1 2 10\nx 1 3 5\n")
        out = io.StringIO()
        bad = expect_check(exp, {"x": {(1, 1): "END", (1, 2): "12", (1, 3): "4"}}, out)
        text = out.getvalue()
        checks.append(("expect", bad == 1 and "x seed 1 3 s: 5 -> 4 WORSE" in text and "10 -> 12 (better" in text))
        out = io.StringIO()
        checks.append(("expect end", expect_check(exp, {"x": {(1, 1): "40"}}, out) == 1))
        saves = [a / "save-2-1000.ees", b / "save-2-1000.ees", a / "save-2-1900.ees"]
        (a / "inputs-2.eeib").touch()
        full = native_saves(b, "trial")
        checks.append(("eight native saves", len(full) == len(set(full)) == 8))
        checks.append(("focused native save", native_saves(b, "trial", "late", 1900)
                       == [b / "rust_oracle" / "trial-late" / "save-2-1900.ees"] == [full[5]]))
        checks.append(("one profile", native_saves(b, "trial", "next") == [full[3], full[7]]))
        checks.append(("one time", native_saves(b, "trial", at=1000) == full[:4]))
        for profile in ("calamity", "plains-medium-3ai"):
            checks.append((profile, native_saves(b, "trial", profile) ==
                           [b / "rust_oracle" / f"trial-{profile}" / f"save-2-{n}.ees" for n in NATIVE_TIMES]))
        checks.append(("optional tapes", not missing_native_tapes(saves, False)))
        checks.append(("missing required tape", missing_native_tapes(saves, True) == [b / "inputs-2.eeib"]))
        (b / "inputs-2.eeib").touch()
        checks.append(("shared per-seed tapes", not missing_native_tapes(saves, True)))
    for what, ok in checks:
        print(f"selftest {what}: {'ok' if ok else 'FAILED'}")
    return 0 if all(ok for _, ok in checks) else 1


def saveload(a):
    """saveload: per setting, the continued games with their saves, then a loaded game per save, then the comparison;
    every game's stage slot is deleted when it ends. -> the exit code (1 when any save differs)."""
    at = save_times(a.at)
    names = list(SETTINGS) if a.settings == "all" else [x for x in a.settings.split(",") if x]
    for n in names:
        if n not in SETTINGS:
            sys.exit(f"saveload: no setting {n} ({', '.join(SETTINGS)})")
    dirs = {n: a.name if names == ["oracle"] else f"{a.name}-{n}" for n in names}
    seed_list = seeds(a.seeds)
    started = time.monotonic()
    ticks = [int(ms) for ms in a.dump_tick.split(",") if ms]
    if not a.compare_only:
        def dumps(d, seed, suffix, after=0):
            """The dumps of one game: dump-SEED[-load-T]-MS.txt, or .world with every field (xtask world-diff)."""
            kind = "world" if a.world else "txt"
            name = f"dump-{seed}{suffix}"
            loaded = ["--dump-load", str(d / f"{name}.{kind}")] if ticks and suffix else []
            return loaded + [x for ms in ticks if ms >= after for x in ("--dump-tick", f"{ms}={d / f'{name}-{ms}.{kind}'}")]

        def cont(job):
            n, seed = job
            d = OUT / dirs[n]
            return n, *one(dirs[n], a.exe, seed, a.data, True, settings=SETTINGS[n], unstage=True,
                           input_tape=a.input_tape, extra=[
                               *(x for t in at for x in ("--save-at", f"{t * 1000}={d / f'save-{seed}-{t}.ees'}")),
                               *dumps(d, seed, "")])

        def load(job):
            n, seed, t = job
            save = OUT / dirs[n] / f"save-{seed}-{t}.ees"
            if not save.exists():
                return n, seed, t, -1, -1
            # the same options as the continued game: those the load does not replace (the cheats' environment,
            # --calamities' casts, the engines' scripts) must be the same
            _, code, size = one(dirs[n], a.load_exe or a.exe, seed, a.data, True,
                                extra=["--load-save", str(save), *dumps(OUT / dirs[n], seed, f"-load-{t}", t * 1000)],
                                suffix=f"-load-{t}", settings=SETTINGS[n], unstage=True,
                                game_seconds=play_end(t, a.play))
            return n, seed, t, code, size

        for n in names:
            (OUT / dirs[n]).mkdir(parents=True, exist_ok=True)
            for t in at:
                for seed in seed_list:
                    (OUT / dirs[n] / f"save-{seed}-{t}.ees").unlink(missing_ok=True)
        with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
            for n, seed, code, size in ex.map(cont, [(n, s) for n in names for s in seed_list]):
                print(f"{dirs[n]} seed {seed} (continued, saves at {a.at} s): exit {code}, trace {size} bytes",
                      flush=True)
            for n, seed, t, code, size in ex.map(load, [(n, s, t) for n in names for s in seed_list for t in at]):
                print(f"{dirs[n]} seed {seed} loaded at {t} s: exit {code}, trace {size} bytes", flush=True)
    results, outcomes = {}, {}
    for n in names:
        if len(names) > 1:
            print(f"== {n}: {' '.join(SETTINGS[n]) or '(the oracle game)'}")
        out = io.StringIO()
        outcomes[n] = {}
        results[n] = compare_loads(OUT / dirs[n], seed_list, at, out, outcomes[n], a.play)
        print(out.getvalue(), end="")
        (OUT / dirs[n] / "saveload.txt").write_text(out.getvalue())
        if a.clean:
            for pattern in ("save-*.ees", "trace-*.txt", "report-*.json"):
                for f in (OUT / dirs[n]).glob(pattern):
                    f.unlink()
    if len(names) > 1:
        print("== matrix (saves that continue identically):")
        for n in names:
            print(f"  {n:<22} {len(seed_list) * len(at) - results[n]}/{len(seed_list) * len(at)}")
    if not a.compare_only:
        print(f"saveload: {time.monotonic() - started:.0f} s wall")
    if any("INVALID" in row.values() for row in outcomes.values()):
        print("saveload: FAIL (incomplete checksum trace)")
        return 1
    if a.write_expect:
        pathlib.Path(a.write_expect).write_text("".join(
            f"{n} {seed} {t} {outcomes[n][(seed, t)]}\n" for n in names for seed in seed_list for t in at), newline="\n")
    if a.expect:
        return 1 if expect_check(pathlib.Path(a.expect), outcomes) else 0
    return 1 if any(results.values()) else 0


def reload(a):
    """reload: each engine's games with the script host kept and with a new one every turn. -> the exit code."""
    return compare_kinds(a, {"kept": {"EE_AI_RELOAD": "0"}, "new": {"EE_AI_RELOAD": "1"}})


# The crossings' games: the map, the start epoch, and what each must reach: how often its trace has a line
# "crossings.<start>" (tests/ai_units/crossings.lua; both players' together)
CROSSINGS = {
    "space": (["--map-type", "Planets Small", "--lobby", "183=#14"], {
        "landed sp15_space_transport trip=1": 2, "landed sp15_space_transport trip=2": 2, "fleet made=7": 2, "battle": 2,
        **{f"cast {power}": 2 for power in (
            "pulse_cannon", "shield_battery", "nano_virus", "time_warp", "teleport", "anti_matter_storm", "inferno",
            "mind_control", "logic_bomb", "meteor_storm", "capital_ship_weapon")}}),
    "sea": (["--map-type", "Small Islands", "--lobby", "183=#9"], {
        "landed s10_atomic_age_transport trip=1": 2, "landed s10_atomic_age_transport trip=2": 2,
        "landed a_helicopterxprt12_chinook_transport_12 trip=1": 2,
        "landed a_helicopterxprt12_chinook_transport_12 trip=2": 1, "fleet made=6": 2, "battle": 2,
        **{f"cast {power}": 2 for power in (
            "zzzvolcano", "zzzfire", "zzzplague", "conscription", "sas_explosive_bomb", "call_for_paratroopers",
            "zzzfamine", "zzzearthquake", "zzzhurricane")}}),
}
CROSSING_SECONDS = 360


def crossings_reached(trace):
    """The script's lines of a trace, without what comes before "crossings."."""
    return [line.split("crossings.", 1)[1] for line in trace.read_text(errors="replace").splitlines() if "crossings." in line]


def crossings(a):
    env = {"EE_AI_SCRIPTS": str(ROOT / "tests" / "ai_units"), "EE_AI_NEXT_SCRIPT": "crossings", "EE_AI_TEST_SPAWN": "1"}
    maps = a.maps.split(",")
    sides = [(a.name, a.exe)] + ([(f"{a.name}-base", a.base_exe)] if a.base_exe else [])

    def play(job):
        (name, exe), kind = job
        start = time.time()
        # EE-SIM writes them in the order given: the earliest first
        last = CROSSING_SECONDS - 10
        dumps = [(t, f"dump-{a.seed}-{kind}-{t:03}.txt") for t in range(40, last, a.dump_every or last) if a.dump_every]
        dumps.append((last, f"dump-{a.seed}-{kind}.txt"))
        _, code, _ = one(name, exe, a.seed, a.data, True, suffix=f"-{kind}", unstage=True, env=env,
                         game_seconds=CROSSING_SECONDS, settings=["--engine", "next", *CROSSINGS[kind][0]],
                         extra=[arg for at, file in dumps for arg in ("--dump-at", f"{at * 1000}={OUT / name / file}")])
        return name, kind, code, time.time() - start

    bad = 0
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        for name, kind, code, seconds in ex.map(play, [(side, kind) for side in sides for kind in maps]):
            trace = OUT / name / f"trace-{a.seed}-{kind}.txt"
            lines = crossings_reached(trace) if trace.exists() else []
            missing = [f"{what} ({sum(line.startswith(what) for line in lines)} of {n})"
                       for what, n in CROSSINGS[kind][1].items() if sum(line.startswith(what) for line in lines) < n]
            print(f"{name} {kind}: exit {code}, {seconds:.0f} s, {len(lines)} lines of the script, "
                  + (f"NOT REACHED: {', '.join(missing)}" if missing else "everything reached"), flush=True)
            bad += code != 0 or not lines or bool(missing)
    if a.base_exe:
        bad += compare_ticks(OUT / f"{a.name}-base", OUT / a.name, [f"{a.seed}-{kind}" for kind in maps])
    print("crossings:", "PASS" if not bad else f"FAIL ({bad})")
    return 1 if bad else 0


WEATHER = 12  # its chunk's tag


def noweather(a):
    """noweather: a game loaded from a save without weather, saved and loaded again. -> the exit code."""
    sys.path.insert(0, str(ROOT / "tools" / "harness"))
    import savefile
    d = OUT / a.name
    d.mkdir(parents=True, exist_ok=True)
    whole, bare, again = (d / f"save-{a.seed}{kind}.ees" for kind in ("", "-bare", "-again"))
    for path in (whole, bare, again):
        path.unlink(missing_ok=True)

    def play(suffix, seconds, *extra):
        _, code, _ = one(a.name, a.exe, a.seed, a.data, True, suffix=suffix, unstage=True, game_seconds=seconds,
                         extra=[str(x) for x in extra])
        print(f"{a.name} seed {a.seed}{suffix}: exit {code}", flush=True)
        return code == 0

    def tags(path):
        return [chunk["tag"] for chunk in savefile.parse(path)["chunks"]]

    ok = play("", 90, "--save-at", f"60000={whole}") and WEATHER in tags(whole)
    if ok:
        bare.write_bytes(savefile.without(whole, WEATHER))
        ok = play("-bare", 240, "--load-save", bare, "--save-at", f"120000={again}") and again.exists()
    if ok and tags(again) != tags(bare):
        print(f"the save of the loaded game holds the chunks {tags(again)}, not {tags(bare)}")
        ok = False
    ok = ok and play("-again", 240, "--load-save", again)
    if ok:
        status, detail = load_difference(tick_lines(d / f"ct-{a.seed}-bare.txt"), tick_lines(d / f"ct-{a.seed}-again.txt"))
        print(f"the game loaded again: {status} {detail}")
        ok = status == "ok"
    print("noweather:", "PASS" if ok else "FAIL")
    return 0 if ok else 1


def scripts(a):
    """scripts: each engine's games with the scripts of the first folder and with those of each other. -> the exit
    code."""
    return compare_kinds(a, {folder.name: {"EE_AI_SCRIPTS": str(folder.resolve())} for folder in a.folders})


def data_digest(data=ROOT / "data"):
    """The tables and scripts that tools/sim.py copies from the checkout into every game's stage."""
    digest = hashlib.sha256()
    for path in sorted(p for part in ("ai", "db") for p in (data / part).rglob("*") if p.is_file()):
        digest.update(str(path.relative_to(data)).encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def with_steady_data(play, a):
    """The command's exit code; a failure if the data changed between its first game and its last (a merge, an edit)."""
    before = data_digest()
    code = play(a)
    if data_digest() == before:
        return code
    print(f"{a.cmd}: FAIL: data/ai or data/db changed during the run, so its games played different data")
    return 1


def compare_kinds(a, kinds):
    """Each engine's games once per kind (its environment); every kind must equal the first. -> the exit code."""
    engines, seed_list = [e for e in a.engines.split(",") if e], seeds(a.seeds)
    first, *others = kinds

    def play(job):
        engine, kind, seed = job
        return engine, kind, *one(f"{a.name}-{engine}-{kind}", a.exe, seed, a.data, True, settings=["--engine", engine],
                                  unstage=True, game_seconds=a.game_seconds, env=kinds[kind])

    failed = 0
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        for engine, kind, seed, code, _ in ex.map(play, [(e, k, s) for e in engines for s in seed_list for k in kinds]):
            if code != 0:
                print(f"{engine} seed {seed} ({kind}): exit {code}", flush=True)
                failed += 1
    for engine in engines:
        for kind in others:
            print(f"== {engine}: {first} and {kind}")
            failed += compare_ticks(*(OUT / f"{a.name}-{engine}-{k}" for k in (first, kind)), seed_list)
    print(f"{a.cmd}: {'FAIL' if failed else 'PASS'}")
    return 1 if failed else 0


def expect_check(path, outcomes, out=sys.stdout):
    """A saveload run's outcomes against an expectation file (SETTING SEED T TICKS|END per line, # comments): a save
    that ran fewer equal ticks than expected, or that was expected to END and did not, fails. -> the failure count."""
    bad = 0
    for line in path.read_text().splitlines():
        parts = line.split("#", 1)[0].split()
        if len(parts) != 4:
            continue
        n, seed, t, want = parts[0], int(parts[1]), int(parts[2]), parts[3]
        got = outcomes.get(n, {}).get((seed, t))
        if got is None:
            continue   # not in this run
        # "-": no save at that time (the game ended before it); a line that expects "-" accepts it
        worse = (got == "-" and want != "-") or (got not in ("END", "-") and want != "-"
                                                 and (want == "END" or int(got) < int(want)))
        better = got != want and not worse
        if worse or better:
            print(f"expect {n} seed {seed} {t} s: {want} -> {got}" + (" WORSE" if worse else " (better: update the file)"),
                  file=out)
        bad += worse
    print("saveload expect:", "PASS" if not bad else f"FAIL ({bad})", file=out)
    return bad


DEFAULT_NATIVE_SETTINGS = ("oracle", "late", "space", "next")
NATIVE_SETTINGS = (*DEFAULT_NATIVE_SETTINGS, "calamity", "plains-medium-3ai")
NATIVE_TIMES = (1000, 1900)


def native_saves(build, name, setting=None, at=None):
    profiles = DEFAULT_NATIVE_SETTINGS if setting is None else (setting,)
    return [build / "rust_oracle" / f"{name}-{profile}" / f"save-2-{second}.ees"
            for second in NATIVE_TIMES if at is None or second == at
            for profile in profiles if profile in NATIVE_SETTINGS]


def missing_native_tapes(saves, required):
    """A continued run shares one tape across both save times. Rust verifies its markers against the saved PTs."""
    if not required:
        return []
    tapes = dict.fromkeys(save.with_name("inputs-2.eeib") for save in saves)
    return [path for path in tapes if not path.is_file()]


def native(a):
    """Exercise native reconstruction on the selected seed-2 archives."""
    build = a.root.resolve() / "build"
    if a.data is not None:
        # Match sim.py's checkout overlay for saveload, including the AI
        # scripts. A private directory keeps concurrent checks independent.
        sys.path.insert(0, str(ROOT / "tools"))
        import sim
        tree = sim.data_tree(a.data)
        STAGES.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=STAGES, prefix="native-") as tmp:
            stage = sim.stage_tree(tree, pathlib.Path(tmp) / "stage")
            return replay_native(a, build, stage / "Data")
    data = a.data_root.resolve() if a.data_root else build / "data-root" / "Data"
    return replay_native(a, build, data)


def replay_native(a, build, data):
    saves = native_saves(build, a.name, a.setting, a.at)
    if not saves:
        sys.exit("native: no saves selected")
    if a.checkpoint_every is not None:
        if a.checkpoint_every < 1:
            sys.exit("native: --checkpoint-every must be positive")
        a.check_portable = True
        checkpoint_at = a.checkpoint_every
    else:
        if a.checkpoint_at is not None and not (a.check_portable or a.resume_portable):
            sys.exit("native: --checkpoint-at needs --check-portable or --resume-portable")
        checkpoint_at = 1 if a.checkpoint_at is None else a.checkpoint_at
    if checkpoint_at < 1 or (not a.through_end and checkpoint_at > a.batches and a.batches >= 1):
        sys.exit("native: checkpoint must be within the requested batches")
    if a.resume_portable:
        a.check_portable = True
        if not a.through_end and a.batches <= checkpoint_at:
            sys.exit("native: portable resume requires a subsequent batch")
    if a.through_end or a.check_portable:
        a.require_tape = True
    if a.batches < 1:
        sys.exit("native: --batches must be positive")
    for path in [data / "ai" / "ais.json", *saves, *(save.with_name("ct-2.txt") for save in saves)]:
        if not path.is_file():
            sys.exit(f"native: missing {path}")
    missing = missing_native_tapes(saves, a.require_tape)
    if missing:
        sys.exit("native: missing required input tapes: " + ", ".join(map(str, missing)))
    env = dict(os.environ, EE_SIM_TERRAIN_SAVE=os.pathsep.join(map(str, saves)), EE_SIM_DATA_ROOT=str(data),
               EE_SIM_NATIVE_BATCHES="end" if a.through_end else str(a.batches))
    if a.checkpoint_every is None:
        env.pop("EE_SIM_NATIVE_CHECKPOINT_EVERY", None)
        env["EE_SIM_NATIVE_CHECKPOINT_AT"] = str(checkpoint_at)
    else:
        env.pop("EE_SIM_NATIVE_CHECKPOINT_AT", None)
        env["EE_SIM_NATIVE_CHECKPOINT_EVERY"] = str(a.checkpoint_every)
    if a.setting == "calamity":
        env["EE_SIM_NATIVE_CALAMITIES"] = "1"
    else:
        env.pop("EE_SIM_NATIVE_CALAMITIES", None)
    if a.resume_portable:
        env["EE_SIM_NATIVE_RESUME_PORTABLE"] = "1"
    else:
        env.pop("EE_SIM_NATIVE_RESUME_PORTABLE", None)
    if a.check_portable:
        env["EE_SIM_NATIVE_CHECK_PORTABLE"] = "1"
    else:
        env.pop("EE_SIM_NATIVE_CHECK_PORTABLE", None)
    if a.require_tape:
        env["EE_SIM_NATIVE_REQUIRE_TAPE"] = "1"
    else:
        env.pop("EE_SIM_NATIVE_REQUIRE_TAPE", None)
    env.setdefault("CARGO_TARGET_DIR", str(ROOT / "build" / "rust"))
    cmd = ["cargo", "test", "--locked", "-p", "ee_sim", "--test", "standalone_native_terrain"]
    if a.release:
        cmd.append("--release")
    cmd.extend(["--", "--nocapture"])
    # A renamed, filtered or skipped fixture must never produce a green archive check.
    with subprocess.Popen(cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as run:
        seen = []
        checked = []
        checkpoint = b"Resumed portable session for " if a.resume_portable else b"Verified portable capture for "
        if a.checkpoint_every is not None:
            action = "Resumed" if a.resume_portable else "Checked"
            checkpoint = f"{action} portable sweep every {a.checkpoint_every} batches for ".encode()
        marker = b"Verified native input tape for " if a.require_tape else b"Checking native mesh and route from "
        for line in run.stdout:
            sys.stdout.buffer.write(line)
            sys.stdout.buffer.flush()
            if line.startswith(checkpoint):
                checked.append(line[len(checkpoint):].rstrip(b"\r\n"))
            if line.startswith(marker):
                seen.append(line[len(marker):].rstrip(b"\r\n"))
        if run.wait():
            return 1
    if seen != [str(path).encode() for path in saves]:
        sys.exit(f"native: expected all {len(saves)} saves in order, saw {len(seen)}")
    if a.check_portable and checked != seen:
        sys.exit(f"native: expected portable capture for all {len(saves)} saves in order, saw {len(checked)}")
    goal = "the reported final tick" if a.through_end else f"{a.batches} communications ticks per save"
    print(f"native: PASS ({len(saves)} saves) through {goal}")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("name")
    r.add_argument("--exe", default=str(ROOT / "build" / "game" / ("EE-SIM.exe" if sys.platform == "win32" else "ee-sim")))
    r.add_argument("--seeds", default="2-7")
    r.add_argument("--jobs", type=int, default=3)
    r.add_argument("--data", default="open")
    r.add_argument("--input-tape", action="store_true", help="record ordered batches in inputs-SEED.eeib")
    r.add_argument("--checksums", action="store_true", help="also the per-CT checksum lines (ct-SEED.txt)")
    r.add_argument("--autosave-ms", type=int, default=0, help="the game's autosave period (default 0: none)")
    for cmd in ("compare", "ticks"):
        c = sub.add_parser(cmd)
        c.add_argument("base")
        c.add_argument("name")
        c.add_argument("--root", help="the checkout holding BASE (default: this one)")
        c.add_argument("--seeds", default="2-7")
    t = sub.add_parser("native-trace", help="compare native_match output with continued and reloaded EE-SIM traces")
    for path in ("trace", "continued", "reload"):
        t.add_argument(path, type=pathlib.Path)
    n = sub.add_parser("native", help="check selected seed-2 saves with standalone ee_sim")
    n.add_argument("name", help="saveload name for saves at 1000 and 1900 seconds")
    n.add_argument("--root", type=pathlib.Path, default=ROOT, help="checkout holding the saves and staged Data")
    n.add_argument("--setting", choices=NATIVE_SETTINGS, help="select one profile (default: oracle, late, space and next)")
    n.add_argument("--at", choices=NATIVE_TIMES, type=int, help="limit replay to one save time in game seconds")
    length = n.add_mutually_exclusive_group()
    length.add_argument("--through-end", action="store_true", help="require tapes and replay to each reported final tick")
    length.add_argument("--batches", type=int, default=2, help="consecutive communications ticks per save")
    n.add_argument("--release", action="store_true", help="build an optimized standalone runner for long replays")
    points = n.add_mutually_exclusive_group()
    points.add_argument("--checkpoint-at", type=int,
                        help="save after this many advancing batches since the native load (default 1)")
    points.add_argument("--checkpoint-every", type=int, metavar="N",
                        help="check a portable save every N advancing batches and at the end. "
                             "With --resume-portable, reload and resave each checkpoint, including the last")
    n.add_argument("--resume-portable", action="store_true",
                   help="replace the session after the selected advancing batch and compare the remaining tape")
    n.add_argument("--check-portable", action="store_true",
                   help="capture and decode a portable checkpoint after the selected batch, then continue replay")
    n.add_argument("--require-tape", action="store_true", help="require recorded input batches for every save")
    source = n.add_mutually_exclusive_group()
    source.add_argument("--data", help="stage open or DIR with this checkout's scripts, tables and languages, as for saveload")
    source.add_argument("--data-root", type=pathlib.Path, help="use this already staged Data directory unchanged")
    s = sub.add_parser("saveload")
    s.add_argument("name")
    s.add_argument("--exe", default=str(ROOT / "build" / "game" / ("EE-SIM.exe" if sys.platform == "win32" else "ee-sim")))
    s.add_argument("--load-exe", help="load the saves with this program (default: --exe): what one version saved, the other reads")
    s.add_argument("--seeds", default="2-7")
    s.add_argument("--at", default="600,1350,2100", help="the save times in game seconds: a comma list of T or FROM-TO:STEP")
    s.add_argument("--play", type=int, default=0, metavar="N",
                   help="play each loaded game N game seconds, not to the end: for many saves of one game (END then "
                        "means equal for that long)")
    s.add_argument("--dump-tick", default="", metavar="MS,MS",
                   help="dump the world of the continued and the loaded games at these game milliseconds, such as those "
                        "of a FIRST DIVERGENT TICK (dump-SEED[-load-T]-MS.txt), and each loaded game before its first "
                        "tick (dump-SEED-load-T.txt)")
    s.add_argument("--world", action="store_true", help="every field of the world in the dumps (.world; compare two "
                                                        "with cargo run -p xtask -- world-diff A B)")
    s.add_argument("--jobs", type=int, default=3)
    s.add_argument("--data", default="open")
    s.add_argument("--input-tape", action="store_true", help="record continued batches in inputs-SEED.eeib")
    s.add_argument("--compare-only", action="store_true", help="compare the files of an earlier run")
    s.add_argument("--settings", default="oracle",
                   help=f"comma list of {', '.join(SETTINGS)} or all; each but a lone oracle goes to NAME-SETTING")
    s.add_argument("--expect", help="a file of SETTING SEED T TICKS|END lines: pass when no save does worse (the gate)")
    s.add_argument("--write-expect", help="write this run's outcomes to that file")
    s.add_argument("--clean", action="store_true",
                   help="after the comparison delete the saves, AI traces and reports (the checksum lines stay)")
    for cmd, text in [("reload", "play with a new script host every turn; must equal the usual game"),
                      ("scripts", "play one program with the scripts of several folders (each a data/ai)")]:
        e = sub.add_parser(cmd, help=text)
        e.add_argument("name")
        if cmd == "scripts":
            e.add_argument("folders", type=pathlib.Path, nargs="+", help="the first is the one to compare with")
        e.add_argument("--exe", default=r.get_default("exe"))
        e.add_argument("--seeds", default="2-7")
        e.add_argument("--engines", default="classic_lua,boom,ageofai",
                       help="the computer players' AI ids, one matrix each")
        e.add_argument("--game-seconds", type=int, default=GAME_SECONDS)
        e.add_argument("--jobs", type=int, default=3)
        e.add_argument("--data", default="open")
    x = sub.add_parser("crossings", help="transports, big ships and powers, which no other game reaches")
    x.add_argument("name")
    x.add_argument("--exe", default=r.get_default("exe"))
    x.add_argument("--base-exe", help="play them with this program too, and compare")
    x.add_argument("--maps", default=",".join(CROSSINGS))
    x.add_argument("--seed", type=int, default=2)
    x.add_argument("--jobs", type=int, default=2)
    x.add_argument("--data", default="open")
    x.add_argument("--dump-every", type=int, help="a state dump every so many seconds, dump-<seed>-<map>-<second>.txt")
    w = sub.add_parser("noweather", help="load a save without weather, save that game and load it again")
    w.add_argument("name")
    w.add_argument("--exe", default=r.get_default("exe"))
    w.add_argument("--seed", type=int, default=2)
    w.add_argument("--data", default="open")
    sub.add_parser("selftest")
    a = ap.parse_args()
    if a.cmd == "selftest":
        return selftest()
    if a.cmd == "native-trace":
        try:
            count = native_trace(a.trace, a.continued, a.reload)
        except (OSError, ValueError) as error:
            sys.exit(f"native trace: {error}")
        print(f"native trace: PASS ({count} communications ticks)")
        return 0
    if a.cmd == "native":
        return native(a)
    if a.cmd == "reload":
        return with_steady_data(reload, a)
    if a.cmd == "scripts":
        return with_steady_data(scripts, a)
    if a.cmd == "crossings":
        return with_steady_data(crossings, a)
    if a.cmd == "noweather":
        return with_steady_data(noweather, a)
    if a.cmd == "saveload":
        return with_steady_data(saveload, a)
    if a.cmd == "run":
        bad = 0
        with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
            for seed, code, size in ex.map(lambda s: one(a.name, a.exe, s, a.data, a.checksums, a.autosave_ms,
                                                          input_tape=a.input_tape),
                                           seeds(a.seeds)):
                print(f"{a.name} seed {seed}: exit {code}, trace {size} bytes", flush=True)
                bad += code != 0 or size <= 0
        return 1 if bad else 0
    base_dir = (pathlib.Path(a.root) / "build" / "rust_oracle" if a.root else OUT) / a.base
    if a.cmd == "ticks":
        return 1 if compare_ticks(base_dir, OUT / a.name, seeds(a.seeds)) else 0
    bad = 0
    for seed in seeds(a.seeds):
        la, lb = decisions(base_dir / f"trace-{seed}.txt"), decisions(OUT / a.name / f"trace-{seed}.txt")
        if not la:
            print(f"seed {seed}: EMPTY baseline")
            bad += 1
        elif la == lb:
            print(f"seed {seed}: identical ({len(la)} lines)")
        else:
            bad += 1
            i = next((i for i, (x, y) in enumerate(zip(la, lb)) if x != y), min(len(la), len(lb)))
            print(f"seed {seed}: DIFFERS at line {i} of {len(la)}/{len(lb)}\n  {la[i] if i < len(la) else ''}\n"
                  f"  {lb[i] if i < len(lb) else ''}")
    print("oracle:", "PASS" if not bad else f"FAIL ({bad})")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
