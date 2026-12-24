"""TEST ONLY: what a drawn frame costs the processor and, on macOS, the GPU, at one place of a saved game.

  python -I tools/sim.py -- --seed 2 --ai 7 --game-seconds 2700 --save-at 2400000=C:/x/b.ees --dump-at 2400000=C:/x/b.txt
  python -I tools/frame_bench.py --find C:/x/b.txt                     # the most crowded places
  python -I tools/harness/slot.py run --owner me -- python -I tools/frame_bench.py --save C:/x/b.ees --at 62,110

The test-profile game (tools/build_game.py --test-profile) loads the save, the camera goes to --at, and every frame's
times are read from the game's own timer (EE_RENDER_STATS=1, tools/render_profile.py). Each --zoom (100: the original's
farthest) is measured three times:

  held     the simulation halted and the graphics clock frozen: the same frame again and again, for comparing builds
  running  the game runs at its own speed: units move, animate and fight, and the simulation competes for the world
  moving   the same with the camera scrolling to and fro (--pan): what a player's scrolling costs. The camera moves
           at the physics ticks, so only the first frame after each has a new view: read the mean and the p95

By default wgpu's empty backend draws (EE_WGPU_BACKEND=noop): the game does all its own work for a frame, and wgpu
checks and records it, but there is no driver and no GPU. The times say nothing about the GPU, and leave out the
driver's share of the processor time. --gpu draws with the machine's adapter; --shots with it saves each view's picture.

--profile writes stacks-<zoom>-<state>.txt (flamegraph.pl, speedscope) from the .pdb beside the exe.

"cpu" is a frame without its waits: scene (the world read and recorded), ui (the interface) and, with --gpu, acquire,
submit and swap. "lock" is the wait for the world, which the simulation holds while it ticks.

"frame" is a frame with its waits: without v-sync and with a busy GPU, the GPU's time. --hud (macOS, with --gpu) adds
Metal's own, "gpu_us", from the log of the performance HUD, which is then drawn over the window. Compare it only between
runs without v-sync: a GPU that waits for the display lowers its clock and takes longer.

"render_passes" and "submits" are what the renderer hands the GPU in a frame (the median; the present's with them, the
interface's own, made by iced, without). On a tile-based GPU every pass loads and stores the whole frame.
"""
import argparse
import collections
import csv
import functools
import json
import os
import pathlib
import re
import shutil
import statistics
import sys
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path[:0] = [str(ROOT / "tools"), str(ROOT / "tools" / "harness")]

RADIUS = 8   # tiles: about what the view shows at zoom 100 (twice that at 200)


def movers():
    """the rows of the unit table that can move (the rest: buildings, resources, markers)"""
    text = (ROOT / "data" / "db" / "dbobjects.csv").read_text(encoding="utf-8-sig")
    rows = csv.DictReader(line for line in text.splitlines() if not line.startswith("#"))
    return {int(r["row"]) for r in rows if float(r["mMaxVelocity"] or 0) > 0}


def places(dump, radius=RADIUS, count=5):
    """the places of a --dump-at file with the most units that can move: [(units, buildings, x, y, {player: units})],
    no two in one view"""
    can_move, grid = movers(), collections.defaultdict(list)
    for m in re.finditer(r"^U \d+ type=(\d+) player=(\d+) hp=(\S+) tile=(\d+),(\d+)", dump.read_text(errors="replace"), re.M):
        if int(m[2]) > 0 and float.fromhex(m[3]) > 0:   # (player 0 owns the trees and animals)
            x, y = int(m[4]), int(m[5])
            grid[x // 2, y // 2].append((int(m[1]) in can_move, int(m[2]), x, y))
    found, reach = [], radius // 2 + 1
    for gx, gy in grid:
        cx, cy = gx * 2 + 1, gy * 2 + 1
        near = [(moves, player) for ax in range(gx - reach, gx + reach + 1) for ay in range(gy - reach, gy + reach + 1)
                for moves, player, x, y in grid.get((ax, ay), ()) if abs(x - cx) <= radius and abs(y - cy) <= radius]
        units = collections.Counter(player for moves, player in near if moves)
        found.append((sum(units.values()), len(near) - sum(units.values()), cx, cy, dict(units)))
    out = []
    for row in sorted(found, key=lambda r: -r[0]):
        if all(max(abs(row[2] - o[2]), abs(row[3] - o[3])) > radius for o in out):
            out.append(row)
    return out[:count]


def frames(text):
    """the timer's rows of the frames that drew the world"""
    rows = [{k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", line.split("frame_us ", 1)[1])}
            for line in text.splitlines() if "frame_us " in line]
    return [r for r in rows if r.get("model_bytes")]


def hud_gpu(text):
    # "metal-HUD: <first frame>,<MB>,<MB>,<interval ms>,<GPU ms>,<interval ms>,<GPU ms>,..."
    times = []
    for line in re.findall(r"metal-HUD: ([\d.,]+)", text):
        times += [float(v) for v in line.strip(",").split(",")][4::2]
    return [t for t in times if t > 0]


def summary(text):
    rows = frames(text)
    if not rows:
        raise RuntimeError("no frame was timed (a test-profile build? the window minimized?)")
    for r in rows:
        r["lock"] = r["world"] + r["graphics"]
        r["frame"] = r["total"]
        r["cpu"] = r["scene"] + r["ui"] + r.get("acquire", 0) + r.get("submit", 0) + r.get("swap", 0)
    out = dict(frames=len(rows))
    for key in ("frame", "cpu", "scene", "ui", "lock"):
        values = sorted(r[key] for r in rows)
        out[key] = round(statistics.median(values))
        out[key + "_mean"] = round(statistics.mean(values))
        out[key + "_p95"] = values[int(len(values) * .95)]
        out[key + "_max"] = values[-1]
    counts = [tuple(map(int, m)) for m in re.findall(r"(\d+) draws, (\d+) instances, (\d+) static, (\d+) dynamic", text)]
    if counts:
        out.update(zip(("draws", "instances", "static", "dynamic"), (round(statistics.median(c)) for c in zip(*counts))))
    hud = sorted(hud_gpu(text))
    if hud:
        out.update(gpu_us=round(statistics.median(hud) * 1000), gpu_us_p95=round(hud[int(len(hud) * .95)] * 1000))
    gpu = [tuple(map(int, m)) for m in re.findall(r"(\d+) render_passes, (\d+) submits", text)]
    if gpu:
        out.update(zip(("render_passes", "submits"), (round(statistics.median(c)) for c in zip(*gpu))))
    return out


@functools.lru_cache(1)
def symbols(exe):
    """(once: the debug library loads a .pdb a single time in a process)"""
    import sim_profile
    return sim_profile.Pdb(exe.with_suffix(".pdb").resolve(strict=True), sim_profile.image_size(exe))


def profile(process, exe, seconds, path):
    """samples the drawing thread's stacks for `seconds` -> path: collapsed stacks ("a;b;c count"); the inclusive shares"""
    import sim_profile
    pdb = symbols(exe)
    sampler = sim_profile.Sampler(process, 500)
    thread = threading.Thread(target=sampler.run, daemon=True)
    thread.start()
    time.sleep(seconds)
    sampler.stop.set()
    thread.join()
    base, size, names = sampler.image_base or 0, sim_profile.image_size(exe), {}

    def at(address):
        if address not in names:
            found = pdb.names(address - base) if base <= address < base + size else []
            names[address] = found or [sampler.sym(address) or f"0x{address:x}"]
        return names[address]

    stacks = collections.Counter()
    for _, _, pcs in sampler.samples:
        # a caller's address is the one it returns to: the call is the instruction before
        functions = [f for k, pc in enumerate(pcs) for f in at(pc - 1 if k else pc)]
        root = next((k for k, f in enumerate(functions) if f.startswith("ee_game::rts::graphics::render")), None)
        if root is not None:
            stacks[";".join(reversed(functions[:root + 1]))] += 1
    path.write_text("".join(f"{stack} {n}\n" for stack, n in stacks.most_common()), encoding="utf-8")
    print(f"{sum(stacks.values())} samples -> {path}", flush=True)


def measure(a):
    import fixture_driver
    import fixture_game
    import slot as harness_slot
    fixture_game.use_slot(a)
    out = pathlib.Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    fixture_game.stage(a, fixture_game.data_tree(a))
    stage = fixture_game.STAGE
    folder = next((d for d in (stage / "Data").iterdir() if d.name.lower() == "saved games"), stage / "Data" / "Saved Games")
    folder.mkdir(exist_ok=True)
    for old in folder.glob("*.ees"):   # (the stage's own copies)
        old.unlink()
    shutil.copy(a.save, folder / "framebench.ees")
    env = harness_slot.game_env(os.environ, a.slot, None)
    for name in ("EE_TEST_TIME_FACTOR", "EE_GX_NULL3D", "EE_CONFIG", "EE_DATA_ROOT"):
        env.pop(name, None)
    # EE_SIM_CAPTURE set but empty: the ground's colours from a fixed seed (fixture_game.Game)
    env.update(EE_RENDER_STATS="1", EE_GX_NOVSYNC="1", EE_SIM_CAPTURE="")
    if not a.gpu:
        env["EE_WGPU_BACKEND"] = "noop"
    if a.hud:
        env.update(MTL_HUD_ENABLED="1", MTL_HUD_LOG_ENABLED="1")
    if not fixture_game.WINDOWS:
        env["EE_DATA_ROOT"] = str(stage)
    g = fixture_driver.Game(out, [str(stage / fixture_game.EXE)], env, cwd=str(stage), deadline=time.monotonic() + a.timeout)
    form, results = fixture_game.GAME, []

    def command(text, verdict):
        fixture_driver._command(g, text, (verdict,), text, 60)

    def timed():
        start = (out / "game.log").stat().st_size
        time.sleep(a.seconds)
        g.check_alive()
        return summary((out / "game.log").read_bytes()[start:].decode("latin-1"))

    try:
        fixture_game.press(g, None, fixture_game.MAIN, "single_player", (fixture_game.SINGLE,), "single player", 180)
        fixture_game.press(g, None, fixture_game.SINGLE, "load_game", (fixture_game.SP_LOAD,), "the load screen")
        # the save is the only line of the list
        g.wait(lambda s: "framebench" in g.raw(), "the list of saves")
        listing = fixture_game.iced_listing(g, fixture_game.SP_LOAD, ("file_list",))
        left, top = next(w["rect"] for w in listing.values() if w["key"] == "file_list")[:2]
        fixture_driver._command(g, f"lclick {fixture_game.SP_LOAD} {int(left) + 100} {int(top) + 12}", ("clicked",), "the save's line")
        g.wait(lambda s: "list 4 sel 0" in g.raw(), "the save selected")
        fixture_game.click_widget(g, None, fixture_game.SP_LOAD, "load", "Load")
        g.wait(lambda s: s["form"] == form and s["telemetry"].get("map"), "the loaded game", 600)
        fixture_driver.wait_running(g)
        begin = g.state()["telemetry"]["ticks"]
        x, y = a.at
        for zoom in a.zoom:
            now = g.state()["telemetry"]["ticks"]
            if a.halt and a.halt <= now:
                raise RuntimeError(f"--halt {a.halt}: the game is at tick {now} already")
            command(f"halt {form} 0 {a.halt or now + 5}", "halted")
            if a.halt:
                g.wait(lambda s: s["telemetry"]["ticks"] >= a.halt, f"tick {a.halt}", 60)
            time.sleep(1)
            command(f"zoom {form} 0 {zoom}", "zoomed")
            command(f"camera {form} {round(x * 100)} {round(y * 100)}", "camera-moved")
            command(f"freeze {form} 1 4000000000", "frozen")
            time.sleep(a.settle)
            if a.shots and a.gpu:
                fixture_driver.capture_frame(g, f"zoom-{zoom}")
            for state in a.states:
                if state == "running":
                    command(f"freeze {form} 0 0", "frozen")
                    command(f"halt {form} 0 0", "halted")
                    time.sleep(1)
                if state == "moving":
                    command(f"pan {form} {round(a.pan[0] * 100)} {round(a.pan[1])}", "panning")
                    time.sleep(1)
                row = dict(zoom=zoom, state=state, pt=g.state()["telemetry"]["ticks"], **timed())
                results.append(row)
                print("  ".join(f"{k} {v}" for k, v in row.items()), flush=True)
                if a.profile:
                    profile(g.proc, pathlib.Path(a.exe), a.seconds, out / f"stacks-{zoom}-{state}.txt")
            if "moving" in a.states:
                command(f"pan {form} 0 0", "panning")
        ran = g.state()["telemetry"]["ticks"] - begin
    finally:
        g.stop()
    result = dict(save=str(a.save), at=a.at, exe=str(a.exe), backend="gpu" if a.gpu else "noop", ticks=ran, views=results)
    (out / "frames.json").write_text(json.dumps(result, indent=1) + "\n")
    print(f"-> {out / 'frames.json'}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--find", type=pathlib.Path, metavar="DUMP", help="print the most crowded places of an EE-SIM --dump-at file")
    ap.add_argument("--save", type=pathlib.Path, help="the saved game")
    ap.add_argument("--at", type=lambda t: tuple(float(v) for v in t.split(",")), help="the camera's focus: X,Y in tiles")
    ap.add_argument("--zoom", type=lambda t: [int(v) for v in t.split(",")], default=[70, 100], help="default 70,100")
    ap.add_argument("--seconds", type=float, default=10, help="how long each view is timed (default 10)")
    ap.add_argument("--states", type=lambda t: t.split(","), default=["held", "running", "moving"], help="default held,running,moving")
    ap.add_argument("--pan", type=lambda t: tuple(float(v) for v in t.split(",")), default=(.25, 40), metavar="TILES,TICKS",
                    help="moving: the scroll at each camera update, and the updates before it turns back (default 0.25,40)")
    ap.add_argument("--settle", type=float, default=3, help="seconds between moving the camera and timing (default 3)")
    ap.add_argument("--halt", type=int, metavar="TICK", help="hold the simulation at this tick, for the same picture in "
                    "two runs (with one --zoom; default: five ticks on)")
    ap.add_argument("--gpu", action="store_true", help="draw with the machine's adapter")
    ap.add_argument("--hud", action="store_true", help="macOS, with --gpu: the GPU's time from Metal's performance HUD")
    ap.add_argument("--profile", action="store_true", help="after timing a view, sample the drawing thread's stacks")
    ap.add_argument("--shots", action="store_true", help="with --gpu: save each view's picture")
    ap.add_argument("--exe", type=pathlib.Path, default=ROOT / "build" / "game-test" / "EE-AOC.exe")
    ap.add_argument("--data", help="the data tree (default build/open_data/tree)")
    ap.add_argument("--out", help="the evidence directory (default build/frame_bench/<time>)")
    ap.add_argument("--slot", type=int, help="the harness slot (default EE_HARNESS_SLOT; tools/harness/slot.py)")
    ap.add_argument("--timeout", type=float, default=1800)
    ap.add_argument("--config", action="append", default=[], metavar="block.key=VALUE")
    a = ap.parse_args()
    if a.find:
        for units, buildings, x, y, players in places(a.find):
            print(f"{units} units and {buildings} buildings at {x},{y}: " + ", ".join(f"player {p}: {n}" for p, n in sorted(players.items())))
        return
    if a.halt and len(a.zoom) > 1:
        ap.error("--halt: one --zoom")
    if not a.save or not a.at:
        ap.error("--save and --at, or --find")
    a.out_kind, a.pt_rate = "frame_bench", None
    measure(a)


if __name__ == "__main__":
    main()
