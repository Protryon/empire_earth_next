"""A deterministic wall, tower and escort fixture for Classic's actual group orders."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import csv
import hashlib
import json
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]))
import local_duel as duel

WALL = "b_wall_bronze"
TOWER = "b_guard_tower_bronze"
OBJECTIVE = "b_settlement"
GUN = "gun_siege04_catapult"
FOOT = "inf02_spearman"
# Catapults, Spearmen, tower depth toward attackers, group task,
# tower count, settlement behind the wall, Horsemen after 40 seconds,
# optional split party order (0 means no split), layout, tower range improvement.
CASES = {
    "outside": (3, 14, 4, "attack", 1, 0, 0),
    "inside": (3, 14, -4, "attack", 1, 0, 0),
    "two": (3, 14, 4, "attack", 2, 1, 0),
    "raid": (3, 14, 4, "raid", 2, 1, 0),
    "push": (3, 14, 4, "push", 2, 1, 0),
    "pair": (2, 14, 4, "attack", 1, 1, 0),
    "one": (1, 14, 4, "attack", 1, 1, 0),
    "foot": (0, 14, 4, "attack", 1, 1, 0),
    "solo": (3, 0, 4, "attack", 1, 1, 0),
    "open": (3, 14, 4, "attack", 0, 1, 0),
    "sortie": (3, 14, 4, "attack", 1, 1, 4),
    "cover_cross": (3, 14, 4, "attack", 2, 1, 4),
    "cover_cross_axis": (1, 14, 4, "attack", 2, 1, 4, 0, "axis", 1),
    "cover_cross_rush": (3, 14, 4, "attack", 2, 1, 4, 0, "rush", 1),
    "pursuit": (3, 14, 4, "attack", 2, 1, 6, 0, "pursuit", 1),
    "pursuit_one": (1, 14, 4, "attack", 2, 1, 6, 0, "pursuit", 1),
    "lead": (3, 14, 4, "attack", 2, 1, 0, 1),
    "follow": (3, 14, 4, "attack", 2, 1, 0, 2),
    "rush": (3, 14, 4, "attack", 1, 1, 0, 0, "rush"),
    "layer": (3, 14, 4, "attack", 2, 1, 0, 1, "layer"),
    "second": (3, 14, 4, "attack", 2, 1, 0, 2, "layer"),
    "double": (3, 14, 4, "attack", 2, 1, 0, 1, "double"),
    "range": (3, 14, 4, "attack", 1, 1, 0, 0, "plain", 1),
    "range_one": (1, 14, 4, "attack", 1, 1, 0, 0, "plain", 1),
    "range_axis": (1, 14, 4, "attack", 1, 1, 0, 0, "axis", 1),
    "range_cover": (1, 14, 4, "attack", 1, 1, 4, 0, "axis", 1),
    "range_cross": (1, 14, 4, "attack", 2, 1, 0, 0, "axis", 1),
    "range_two": (3, 14, 4, "attack", 2, 1, 0, 0, "plain", 1),
    "range_rush": (3, 14, 4, "attack", 2, 1, 0, 0, "rush", 1),
    "range_sortie": (3, 14, 4, "attack", 1, 1, 4, 0, "plain", 1),
    "range_layer": (3, 14, 4, "attack", 2, 1, 0, 2, "layer", 1),
    "range_double": (3, 14, 4, "attack", 2, 1, 0, 1, "double", 1),
    "range_raid": (3, 14, 4, "raid", 2, 1, 0, 0, "plain", 1),
}
SEEDS = (1716, 1724, 1778, 1627443)


def settings(case):
    return ", ".join(f'"{x}"' if isinstance(x, str) else str(x) for x in CASES[case])


def run(args, seed, case):
    path = args.out / case / str(seed)
    path.mkdir(parents=True)
    common = path / "probe"
    common.mkdir()
    code = HERE.joinpath("breach_lane.lua").read_text().replace("PROBE_SETTING", settings(case))
    code = code.replace("PROBE_CONTROLLER", 'require("classic_lua.siege")' if args.siege else "nil")
    (common / "main.lua").write_text(code)
    (common / "lib").mkdir()
    shutil.copyfile(args.groups or duel.pair.AI / "lib/groups.lua", common / "lib/groups.lua")
    if args.siege_script:
        shutil.copyfile(args.siege_script, common / "siege.lua")
    duel.pair.prepare(path / "scripts", None, common=common, restrict_alt=True)
    config = argparse.Namespace(seed=seed, seconds=args.seconds, resources="high", civ=duel.DEFAULT_CIV,
                                opponent_civ="Byzantine Rome", exe=args.exe, data=args.data)
    saves = [(ms, path/f"checkpoint-{ms}.sav") for ms in args.verify_save_at_ms]
    if saves:
        meta = duel.copper.configuration(args.exe, args.data, args.seconds, [seed])
        meta.update(case=case, scripts=duel.pair.fingerprint(path/"scripts"), verify_at_ms=args.verify_save_at_ms)
        duel.copper.write(path/"config.json", meta)
    report = duel.simulate(config, path, path / "scripts", start_epoch=3, test_spawn=True, checkpoints=saves)
    if saves:
        duel.verify_checkpoints(config, path, report, saves)
    return path


def point(text):
    x, y = text.split(",")
    return int(x), int(y)


def fields(event):
    return dict(part.split("=", 1) for part in event.split(" | ")[0].split() if "=" in part)


def passage(crossed, holes, half):
    """The first sample past the line can be one tile to the side of the actual crossing."""
    return {i for i, (ms, x) in crossed.items() if abs(x) < half
            and any(when <= ms and abs(x-hx) <= 1 for when, hx in holes)}


def measure(lines, case):
    guns, foot, depth, task, guards, goal, riders, *split = CASES[case]
    layout = split[1] if len(split) > 1 else None
    wounded = None
    home = retry = sortie_ms = reform = None
    other = None
    members, sites, lost, crossed, through = {}, {}, {}, {}, {}
    formation = geometry = sample = sortie = None
    hits = Counter()
    struck = set()
    passed, fled, fires, moves = None, None, 0, 0
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, stamp, seat, event = line.split(" ", 3)
        ms = int(stamp)
        if "next.error" in event or "budget exceeded" in event:
            raise ValueError("Lua failure in fixture")
        if event.startswith("next next.print breach."):
            name = event.split()[2][7:]
            if (name in ("site", "sortie")) != (seat == "p2"):
                raise ValueError("unexpected probe seat")
            d = fields(event)
            if name == "geometry":
                geometry = int(d["x"]), int(d["y"]), int(d["half"])
            elif name == "home":
                if home or layout != "pursuit":
                    raise ValueError("unexpected retreat point")
                home = point(d["at"])
            elif name == "retry":
                if retry or not reform or ms-reform < 30000 or int(d["n"]) < 1:
                    raise ValueError("attack resumed without regrouping")
                retry = ms
            elif name in ("member", "site"):
                table = members if name == "member" else sites
                if d["id"] in table or int(d["hp"]) <= 0:
                    raise ValueError("bad starting entity")
                table[d["id"]] = d
            elif name == "support":
                other = int(d["group"]), int(d["foot"])
            elif name == "formed":
                if formation or d["task"] != task or int(d["n"]) != guns+foot:
                    raise ValueError("unexpected group")
                formation = ms
            elif name in ("cross", "through"):
                i = d["id"]
                if i not in members or i in lost or not formation:
                    raise ValueError("invalid group member")
                if name == "cross":
                    if i in crossed:
                        raise ValueError("duplicate crossing")
                    crossed[i] = (ms, int(d["across"]))
                else:
                    x, y = point(d["at"])
                    if i not in crossed or i in through or abs(x-geometry[0]) > 6 or y > geometry[1]-6:
                        raise ValueError("invalid arrival")
                    through[i] = ms
            elif name == "sample":
                sample = d
            elif name == "wounded":
                if wounded or members[d["id"]]["class"] != FOOT or d["id"] not in struck:
                    raise ValueError("missing initial tower hit")
                wounded = ms
            elif name == "sortie":
                if sortie:
                    raise ValueError("duplicate sortie")
                sortie = int(d["n"]), d["target"]
                sortie_ms = ms
        if event.startswith("next next.print classic_lua fort.reform "):
            if seat != "p1" or (home and point(fields(event)["back"]) != home):
                raise ValueError("wrong retreat point")
            reform = reform or ms
        if event.startswith("next next.print group flee "):
            fled = fled or ms
        if event.startswith("next next.print classic_lua fort.passage "):
            passed = passed or ms
        if event.startswith("next next.print classic_lua fort.volley "):
            fires += 1
        if seat == "p1" and event.startswith("next next.cmd move "):
            moves += 1
        if event.startswith(("cp unit.death ", "cp building.lost ")):
            d = fields(event)
            i = d["id"]
            if i in members or i in sites:
                if i in lost or (i in members) != (seat == "p1"):
                    raise ValueError("unexpected casualty")
                lost[i] = ms
        if event.startswith("combat hit "):
            d = fields(event)
            src, dst = d["source"], d["victim"]
            if src in sites and dst in members and sites[src]["class"] == TOWER:
                struck.add(dst)
                hits["tower", members[dst]["class"]] += 1
                hits["hp", members[dst]["class"]] += int(d["hp"])
            if src in members and dst in sites:
                hits[members[src]["class"], sites[dst]["class"]] += 1
    improved = len(split) > 2
    if not formation or not geometry or not sample or formation < (138000 if improved else 18000):
        raise ValueError("missing group")
    if bool(wounded) != (layout in ("rush", "pursuit")):
        raise ValueError("missing or unexpected wounded soldier")
    if improved and any(int(d["range"]) != 600 for d in sites.values() if d["class"] == TOWER):
        raise ValueError("tower did not receive the range upgrade")
    if other != ((split[0], 7) if split and split[0] else None):
        raise ValueError("unexpected supporting party")
    if riders != (sortie[0] if sortie else 0) or (sortie and sortie[1] != "0" and
                                                members.get(sortie[1], {}).get("class") != GUN):
        raise ValueError("missing or misdirected sortie")
    x, y, half = geometry
    if layout == "pursuit":
        if not home or abs(x-home[0]) > 3 or not 19 <= home[1]-y <= 22:
            raise ValueError("missing or exposed retreat point")
        if sortie_ms < wounded or (reform and reform < wounded):
            raise ValueError("sortie or retreat before tower contact")
    expected = [(WALL, x+i, y) for i in range(-half, half+1)]
    if layout == "double":
        expected.extend((WALL, x+i, y-7) for i in range(-half, half+1))
    for i in (2, -2)[:guards]:
        back = layout in ("double", "layer") and i == -2
        expected.append((TOWER, x+i, y+(-depth if back else depth)))
    if goal:
        expected.append((OBJECTIVE, x, y-10))
    if half != 7 or sorted((d["class"], *point(d["at"])) for d in sites.values()) != sorted(expected):
        raise ValueError("unexpected fort layout")
    offset = 2 if improved else 0
    expected = [(GUN, x+i-guns//2, y+offset+13) for i in range(guns)]
    if layout == "axis":
        expected = [(GUN, x+2, y+12)]
        offset += 1
    expected.extend((FOOT, x+i%7-3, y+offset+10+i//7) for i in range(foot))
    if sorted((d["class"], *point(d["at"])) for d in members.values()) != sorted(expected):
        raise ValueError("unexpected starting positions")
    holes = [(lost[i], point(d["at"])[0]-x) for i, d in sites.items()
             if d["class"] == WALL and i in lost and point(d["at"])[1] == y]
    rear = sum(d["class"] == WALL and i in lost and point(d["at"])[1] == y-7 for i, d in sites.items())
    broken = sorted(lost[i] for i, d in sites.items() if d["class"] == TOWER and i in lost)
    breach = passage(crossed, holes, half)
    arrived = sorted(through[i] for i in breach if i in through)
    dead = Counter(members[i]["class"] for i in lost if i in members)
    roster = hashlib.sha256(repr((members, sites)).encode()).hexdigest()
    return dict(x=x, y=y, members=guns+foot, towers=len(broken), walls=len(holes), rear=rear, wounded_ms=wounded,
                last_tower_ms=broken[-1] if guards and len(broken) == guards else None,
                wall_ms=min((h[0] for h in holes), default=None),
                settlement_ms=next((lost[i] for i, d in sites.items() if d["class"] == OBJECTIVE and i in lost), None),
                shots_at_foot=hits["tower", FOOT], shots_at_guns=hits["tower", GUN],
                hp_foot=hits["hp", FOOT], hp_guns=hits["hp", GUN],
                dead_foot=dead[FOOT], dead_guns=dead[GUN], siege_vs_tower=hits[GUN, TOWER],
                siege_vs_wall=hits[GUN, WALL], foot_vs_tower=hits[FOOT, TOWER], foot_vs_wall=hits[FOOT, WALL],
                started_ms=formation, fled_ms=fled, salvos=fires, passage_ms=passed, moves=moves,
                crossed=len(crossed), breach=len(breach), deep=len(arrived),
                deep_foot=sum(i in through and members[i]["class"] == FOOT for i in breach),
                first_deep_ms=arrived[0] if arrived else None,
                half_deep_ms=arrived[(guns+foot-1)//2] if len(arrived)*2 >= guns+foot else None,
                last_deep=int(sample["arrived"]), last_beyond=int(sample["beyond"]), roster=roster,
                home=home, sortie_ms=sortie_ms, reform_ms=reform, retry_ms=retry)


def staged(path):
    root = path / "scripts"
    data = json.loads((root / "sources.json").read_text())
    actual = duel.pair.fingerprint(root)
    group = actual.get("classic_lua/trial_groups.lua")
    if (not group or data["changed"] or set(actual) != set(data["hashes"]) or
            any(group != actual[f"{seat}/trial_groups.lua"] for seat in duel.ENGINES)):
        raise ValueError("expected the same private group script for both probe seats")
    for name, expected in data["hashes"].items():
        raw = (root / name).read_bytes()
        if name.startswith("classic_alt/"):
            raw = raw.replace(b"classic_alt.", b"classic_lua.")
        if hashlib.sha256(raw).hexdigest() != expected:
            raise ValueError(f"changed probe source {name}")
    rest = {k: v for k, v in actual.items() if not k.endswith("/trial_groups.lua")}
    rest["ais.json"] = duel.copper.digest(root / "ais.json")
    return group, rest


def siege_version(folder, files):
    """Compare the two canonical modules, including the private groups binding."""
    sources = []
    for seat in duel.ENGINES:
        name = f"{seat}/siege.lua"
        data = (folder / "scripts" / name).read_bytes()
        if hashlib.sha256(data).hexdigest() != files.pop(name, None):
            raise ValueError("missing or altered siege orders")
        sources.append(data.replace(seat.encode()+b".", b"classic_lua."))
    if sources[0] != sources[1]:
        raise ValueError("the two probe seats have different siege orders")
    return sources[0]


def check_pair(left, right, initial, candidate, case, siege_script=None):
    expected, files = staged(left)
    actual, changed = staged(right)
    versions = {}
    if siege_script:
        before = siege_version(left, files)
        after = siege_version(right, changed)
        declared = siege_script.read_bytes().replace(b"\r\n", b"\n")
        if after != declared.replace(b'require("lib.groups")', b'require("classic_lua.trial_groups")'):
            raise ValueError("wrong siege script for this comparison")
        versions = dict(control_siege=hashlib.sha256(before).hexdigest(),
                        trial_siege=hashlib.sha256(after).hexdigest())
    if (files != changed or initial.get("home") != candidate.get("home")
            or any(initial[k] != candidate[k] for k in ("x", "y", "started_ms", "roster", "wounded_ms"))):
        raise ValueError("probe script, site or formation mismatch")
    ticks = duel.copper.compare(left, right, allow_drift=True)
    if isinstance(ticks, dict):
        same_orders = expected == actual and versions.get("control_siege") == versions.get("trial_siege")
        if case in ("foot", "solo") or same_orders:
            raise ValueError(f"unchanged orders diverged for {case}")
        n = ticks["equal_ticks"]
        first_ms = int(duel.copper.sim_oracle.tick_lines(left/"ticks")[n][1]["ms"])
        if first_ms < (initial["wounded_ms"] or initial["started_ms"]):
            raise ValueError("different game before the group received orders")
    else:
        n, first_ms = ticks, None
    return dict(control_group=expected, trial_group=actual, equal_ticks=n, first_difference_ms=first_ms, **versions)


def verified_extension(earlier, current):
    """Require a longer play of the same case with every prior tick and event intact."""
    a, b = [duel.copper.read_result(path) for path in (earlier, current)]
    old = a["setup"]["game_seconds"]
    if (b["setup"]["game_seconds"] <= old or a["game_ms"] < old*1000
            or b["game_ms"] < b["setup"]["game_seconds"]*1000
            or a["setup"] != dict(b["setup"], game_seconds=old)
            or staged(earlier) != staged(current)):
        raise ValueError("different or incomplete extension of the assault")
    short = (earlier/"game.log").read_bytes()
    if not short or not (current/"game.log").read_bytes().startswith(short):
        raise ValueError("different assault events before the earlier cutoff")
    ticks = duel.copper.compare(current, earlier, allow_drift=True, trial_end_ms=a["game_ms"])
    if not isinstance(ticks, int) or ticks <= 0:
        raise ValueError("different assault ticks before the earlier cutoff")
    return ticks


def record(args, job):
    case, seed = job
    path = args.out / case / str(seed) if args.score else run(args, seed, case)
    report = duel.copper.read_result(path)
    if report["setup"]["seed"] != seed or report["game_ms"] < args.seconds*1000 or report["setup"]["game_seconds"] != args.seconds:
        raise ValueError(f"incomplete or wrong game in {path}")
    result = measure(duel.game_log.path_lines(path / "game.log"), case)
    if args.reference:
        left = args.reference / case / str(seed)
        if duel.copper.read_result(left)["setup"] != report["setup"]:
            raise ValueError("different game setup")
        control = measure(duel.game_log.path_lines(left / "game.log"), case)
        result.update(check_pair(left, path, control, result, case, args.siege_script))
    if getattr(args, "earlier", None):
        result["earlier_ticks"] = verified_extension(args.earlier / case / str(seed), path)
    print(case, seed, "through", result["deep"], "foot lost", result["dead_foot"], flush=True)
    return dict(case=case, seed=seed, seconds=args.seconds, **result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--seeds", type=int, nargs="+", default=SEEDS)
    parser.add_argument("--cases", nargs="+", choices=CASES, default=["outside"])
    parser.add_argument("--exe", type=Path)
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--groups", type=Path, help="optional test version of lib/groups.lua")
    parser.add_argument("--siege", action="store_true", help="also supply Classic's siege controller to G.step")
    parser.add_argument("--siege-script", type=Path, help="compare a declared replacement for Classic's siege orders")
    parser.add_argument("--verify-save-at-ms", type=int, nargs="+", default=[], metavar="MS",
                        help="check exact continuation after the scripted setup and sortie")
    parser.add_argument("--reference", type=Path, help="check every game against a matching control directory")
    parser.add_argument("--earlier", type=Path, help="verify each game's shorter prefix with unchanged scripts")
    parser.add_argument("--seconds", type=int, default=330)
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--score", action="store_true", help="measure existing games in place")
    args = parser.parse_args()
    if args.siege_script and (not args.siege or not args.reference):
        parser.error("--siege-script requires --siege and --reference")
    ready = 165000 if any(len(CASES[c]) > 9 for c in args.cases) else 45000
    if args.verify_save_at_ms and (args.score or sorted(set(args.verify_save_at_ms)) != args.verify_save_at_ms
                                   or not all(ready <= ms < args.seconds*1000 for ms in args.verify_save_at_ms)):
        parser.error(f"use distinct increasing checkpoints after setup ({ready}ms) and before the cap on a new run")
    jobs = [(c, s) for c in args.cases for s in args.seeds]
    if len(set(jobs)) != len(jobs) or args.seconds < 60 or args.jobs < 1 or not (args.exe or args.score):
        parser.error("use distinct jobs, at least one worker, at least 60s and --exe unless scoring")
    with ThreadPoolExecutor(args.jobs) as pool:
        records = list(pool.map(lambda job: record(args, job), jobs))
    with (args.out / "lanes.csv").open("w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=records[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(records)


if __name__ == "__main__":
    main()
