"""Audit Classic extra-draw trials and score each map at a single shared cutoff."""
import argparse
import csv
from dataclasses import dataclass
from functools import cache
from hashlib import sha256
from itertools import zip_longest
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_orders
import copper_roll
import hospital_orders
import local_bank as bank
import territory_rows as territory
import extension_rows
import sim_oracle

LOG = bank.duel.game_log
ROLL = re.compile(r"EE-AI (\d+) p([12]) next next.print classic_lua rng.copper time=(\d+) count=(\d+) draws=([\d,]*) \|")
CMD = re.compile(r"EE-AI (\d+) p([12]) next next.cmd (.+?) \|")
MINE = re.compile(r"supply.mines kind=(iron|gold) .*?sites=(\S+)")
METRICS = """
epoch workers army strength buildings towers lost_land land_combat_deaths lost_army lost_buildings
gathered military_cost worker_cost raids_sent deposited deposited_gold deposited_iron
""".split()


@dataclass
class Run:
    path: Path
    seat: int
    seed: int
    arm: str
    offset: int
    seconds: int
    roll_ms: int | None
    draws: tuple
    game: tuple
    rolled: str
    used: str


def parse_probe(lines, seat, offset):
    receipts = [ROLL.match(line) for line in lines if "rng.copper " in line]
    if len(receipts) != 1 or not receipts[0]:
        raise ValueError("expected one Copper transition and draw receipt")
    ms, player, time, count, values = receipts[0].groups()
    draws = tuple(map(int, values.split(","))) if values else ()
    if (ms != time or int(player) != seat or int(count) != offset or len(draws) != offset
            or any(not 0 <= d < 65536 for d in draws)):
        raise ValueError("inconsistent draw receipt")
    return int(ms), draws


def world_probe(log, offset, transition):
    """Validate the test simulator's single receipt against ee_base::random::URandom."""
    hits = re.findall(r"EE-STUDY WORLD ms=(\d+) count=(\d+) before=(\d+) after=(\d+)", log)
    if len(hits) != 1:
        raise ValueError("expected one world advance")
    ms, count, before, after = map(int, hits[0])
    if count != offset or not transition <= ms < transition + 1000:
        raise ValueError("wrong world advance count or time")
    draws = []
    value = before
    for _ in range(offset):
        value = (value * 0x343FD + 0x269EC3) % (1 << 31)
        draws.append(value)
    if value != after:
        raise ValueError("wrong final world draw")
    return ms, before, tuple(draws)


def same(seen, key, value, path):
    if seen.setdefault(key, value) != value:
        raise ValueError(f"{key} differs in {path}")


def favorite(lines, focus, roll_ms, seat, seed, offset, seen, path):
    """Validate the selected favorite and the shared suffix following two favorite rolls."""
    messages, costs = [], []
    for line in lines:
        if "rng.land " in line or "rng.align " in line:
            messages.append(line)
        if "rng.price " in line:
            costs.append(line)
    prefix = rf"EE-AI {roll_ms} p{seat} next next.print classic_lua rng\."
    if len(messages) != (2 if focus == "land" else 1):
        raise ValueError(f"missing favorite receipt in {path}")
    landed = re.match(prefix+r"land rolled=(\w+) used=(\w+) choices=([\w,]+) \|", messages[0])
    if not landed:
        raise ValueError(f"wrong land selection time in {path}")
    rolled, used, choices = landed.groups()
    options = choices.split(",")
    desired = focus if focus in options else rolled
    if focus == "sparegold" and rolled == "inf03_maceman" and "cav03_horseman" in options:
        stock = copper_orders.STOCK.search(messages[0])
        price = re.match(prefix+r"price iron=(\d+) food=(\d+) gold=(\d+) \|", costs.pop()) if costs else None
        if not price or not stock:
            raise ValueError(f"missing price or stock for the metal decision in {path}")
        iron, food, gold = map(int, price.groups())
        f, _, _, g, i = map(int, stock.groups())
        if i < iron and f >= food and g >= gold:
            desired = "cav03_horseman"
    if costs or rolled not in options or used != desired:
        raise ValueError(f"invalid land substitution in {path}")
    same(seen, (seed, "choices"), sorted(options), path)
    same(seen, (seed, "natural selection", offset), rolled, path)
    if focus == "land":
        receipt = re.match(prefix+rf"align land={used} count=(\d+) draws=([\d,]*) \|", messages[1])
        if not receipt or int(receipt[1]) != 10-offset:
            raise ValueError(f"missing or wrong alignment in {path}")
        pad = list(map(int, receipt[2].split(","))) if receipt[2] else []
        if len(pad) != 10-offset or any(not 0 <= d < 65536 for d in pad):
            raise ValueError(f"wrong padding in {path}")
        for i, draw in enumerate(pad, offset+2):
            same(seen, (seed, "draw", i), draw, path)
    return rolled, used


def verified_modules(script, seat):
    """Check the saved script copy itself, after restoring the original seat namespace."""
    folder = script / bank.duel.ENGINES[seat-1]
    actual = {}
    for path in folder.glob("*.lua"):
        source = path.read_bytes().replace(folder.name.encode()+b".", b"classic_lua.")
        actual[path.name] = sha256(source).hexdigest()
    if not actual or actual != territory.modules(script.parent, seat):
        raise ValueError(f"staged scripts disagree with the manifest in {folder}")
    return actual


def check_missed(report, lines, seat):
    """A missing callback must reflect a real pre-Copper finish, never missing telemetry."""
    epochs = report["epoch_ms"][str(seat)]
    final = [p["epoch"] for p in report["players"] if p["index"] == seat]
    if (len(epochs) not in (1, 2) or final != [len(epochs)-1]
            or any("classic_lua rng." in line for line in lines)):
        raise ValueError("inconsistent pre-Copper finish")


def overlay_files(candidate, modules):
    """pair.prepare installs the private groups library under the candidate seat."""
    files = set(candidate)
    if "lib/groups.lua" in files:
        if ("trial_groups.lua" in files or
                modules.get("trial_groups.lua") != candidate["lib/groups.lua"]):
            raise ValueError("private groups script does not match its overlay")
        files.remove("lib/groups.lua")
        files.add("trial_groups.lua")
    return files


def private_imports(text):
    """pair.prepare redirects every Classic consumer on a seat with a private groups script."""
    return text.replace(b'require("lib.groups")', b'require("classic_lua.trial_groups")')


def private_reference(folder, other):
    """Compare to the exact incumbent after the same namespace rewrite, without running it."""
    expected = {}
    for name in other:
        old = (folder/name).read_bytes().replace(folder.name.encode()+b".", b"classic_lua.")
        expected[name] = sha256(private_imports(old)).hexdigest()
    return expected


def load(root, seed, arm, changes, offset, seen, *, repeat=False, world=False, focus="all",
         keep_openings=False, from_start=False):
    if from_start and (offset or world or focus != "all"):
        raise ValueError("opening tests cannot add or realign random draws")
    transition = (seed, arm, "transition") if from_start else (seed, "transition")
    tag = "rng" + arm + ("again" if repeat else f"{offset:02d}")
    path = root / tag / str(seed)
    cfg = json.loads((path / "config.json").read_text())
    seat = cfg.get("candidate_seat", 1)
    if cfg["seeds"] != [seed] or seat not in (1, 2):
        raise ValueError(f"wrong seed or seat in {path}")
    candidate = cfg.pop("candidate")
    same(seen, (seed, "configuration"), cfg, path)
    same(seen, "settings", {k: v for k, v in cfg.items() if k not in ("seeds", "candidate_seat")}, path)
    same(seen, "manifest", (path / "scripts/ais.json").read_bytes(), path)
    owner = bank.duel.ENGINES[seat-1].encode()
    script = path / "scripts"
    modules, other = (verified_modules(script, i) for i in (seat, 3-seat))
    same(seen, "opponent", other, path)
    opponent = script / bank.duel.ENGINES[2-seat]
    source = opponent / ("strategy.lua" if "strategy.lua" in other else "main.lua")
    probes = copper_roll.probe_modules(source, 0 if world else offset, focus, opponent.name.encode())
    if set(candidate or ()) != {*probes, *changes}:
        raise ValueError(f"unexpected overlay in {path}")
    private = "lib/groups.lua" in candidate and "trial_groups.lua" not in other
    if private:
        other = private_reference(script / bank.duel.ENGINES[2-seat], other)
    changed = {k for k in set(modules) | set(other) if modules.get(k) != other.get(k)}
    if changed != overlay_files(candidate, modules):
        raise ValueError(f"wrong staged modules in {path}")
    # Exclude only byte-verified probes from the across-offset policy check.
    for name, generated in probes.items():
        if private:
            generated = private_imports(generated)
        if generated.replace(b"classic_lua.", owner+b".") != (script / owner.decode() / name).read_bytes():
            raise ValueError(f"expected only the declared extra draws in {path}/{name}")
        if sha256(generated).hexdigest() != modules[name]:
            raise ValueError(f"wrong {name} source in {path}")
    same(seen, (arm, "policy"), {k: v for k, v in modules.items() if k not in probes}, path)
    meta = json.loads((path / "economy.json").read_text())
    for k in ("map", "towns", "local_civ", "upgrades", "enemy_civ", "enemy_upgrades"):
        same(seen, (seed, k), meta[k], path)
    report = bank.duel.copper.read_result(path)
    extension_rows.checked_ticks(path, report, cfg["seconds"])
    game = bank.duel.read(path / "game.log")
    copper = game[3][seat].get(2)
    log = path / "game.log"
    if copper is None:
        if not keep_openings or world:
            raise ValueError(f"seat did not reach Copper in {path}")
        check_missed(report, LOG.path_lines(log), seat)
        same(seen, transition, None, path)
        return Run(path, seat, seed, arm, offset, cfg["seconds"], None, (), game, "", "")
    ms, draws = parse_probe(LOG.path_lines(log), seat, skip)
    if not 0 <= ms - copper < 2000:
        raise ValueError(f"unexpected delay after reaching Copper in {path}")
    same(seen, transition, (copper, ms), path)
    if world:
        ms, before, draws = world_probe((path / "log").read_text(errors="replace"), offset, ms)
        same(seen, (seed, "world"), (ms, before), path)
    for i, draw in enumerate(draws):
        same(seen, (seed, "draw", i), draw, path)
    rolled = used = ""
    if focus != "all":
        rolled, used = favorite(LOG.path_lines(log), focus, ms, seat, seed, offset, seen, path)
    run = Run(path, seat, seed, arm, offset, cfg["seconds"], ms, draws, game, rolled, used)
    if focus == "land":
        first = seen.setdefault((seed, arm, "aligned", used), path)
        if first != path:
            check_replay(run, first)
    return run


def orders(lines, seat):
    for line in lines:
        if "next.cmd " in line and (match := CMD.match(line)) and int(match[2]) == seat:
            yield int(match[1]), match[3]


def first_order(a, b):
    for x, y in zip_longest(a, b):
        if x != y:
            return min(v[0] for v in (x, y) if v), x[1] if x else "", y[1] if y else ""
    return None, "", ""


def first_ticks(left, right):
    first = dict.fromkeys(("tick", "ai", "units", "rng"))
    for one, two in zip(left, right):
        if one == two:
            continue
        i, x = one
        j, y = two
        if i != j or x["ms"] != y["ms"]:
            raise ValueError("different tick clocks")
        ms = int(x["ms"])
        for key in first:
            if first[key] is None and (key == "tick" or x[key] != y[key]):
                first[key] = ms
        if all(first.values()):
            break
    if first["tick"] is None and len(left) != len(right):
        raise ValueError("one run stopped without a trace divergence")
    return {k+"_ms": v for k, v in first.items()}


def compare(run, base, *, earliest=None):
    """Compare to the specified reference, including both players' first different orders."""
    if earliest is None:
        earliest = run.roll_ms
    if earliest is None:
        raise ValueError("a comparison requires a recorded decision time")
    def trace(g):
        return sim_oracle.tick_lines(g.path / "ticks")

    def commands(g, seat):
        return orders(LOG.path_lines(g.path / "game.log"), seat)

    diff = first_ticks(trace(base), trace(run))
    if diff["tick_ms"] is not None and diff["tick_ms"] < earliest:
        raise ValueError(f"different tick before draw in {run.path}")
    for seat in (run.seat, 3-run.seat):
        ms, before, after = first_order(commands(base, seat), commands(run, seat))
        if ms is not None and ms < earliest:
            raise ValueError(f"different command before draw in {run.path}")
        if seat == run.seat:
            diff.update(order_ms=ms, original=before, changed=after)
        else:
            diff.update(opponent_ms=ms)
    return diff


def check_replay(run, other, *, observation=None):
    # Discard only the draw receipts and any explicitly named passive observer.
    names = observation or ()
    if isinstance(names, str):
        names = (names,)
    # A death callback can print between AI steps. The engine uses
    # '-' in the context slot then. Keep both the seat and label exact.
    markers = tuple(f" p{run.seat} {context} next.print classic_lua {name} "
                    for name in names for context in ("next", "-"))

    def diagnostic(line):
        if any(tag in line for tag in ("rng.copper ", "rng.land ", "rng.align ", "rng.price ")):
            return True
        return any(marker in line for marker in markers)

    def log(folder):
        return (line for line in extension_rows.events(folder) if not diagnostic(line))
    if ((run.path / "ticks").read_bytes() != (other / "ticks").read_bytes()
            or any(x != y for x, y in zip_longest(log(run.path), log(other)))):
        raise ValueError(f"control failed to repeat for {run.path} against {other}")


def milestones(lines, seat, begin, end):
    result = dict.fromkeys(("explore_ms", "survey_ms", "three_iron_ms", "three_gold_ms"))
    if begin is None:
        return dict(result, train_gap_ms=None, gap_start_ms=None)
    prefix = f"p{seat} next "
    accepted = [begin]
    for line in lines:
        if prefix not in line or not line.startswith("EE-AI "):
            continue
        _, ms, player, body = line.split(" ", 3)
        ms = int(ms)
        if player != f"p{seat}" or not begin <= ms <= end:
            continue
        if "next.cmd train " in body and " result=ok " in body:
            accepted.append(ms)
        if "next.cmd explore " in body and " result=ok " in body:
            result["explore_ms"] = result["explore_ms"] or ms
        if "scout.survey " in body:
            result["survey_ms"] = result["survey_ms"] or ms
        if "supply.mines " in body and (m := MINE.search(body)):
            key = "three_"+m[1]+"_ms"
            if result[key] is None and sum(site.endswith(":full") for site in m[2].split("/")) >= 3:
                result[key] = ms
    accepted.append(end)
    t, start = max((b-a, a) for a, b in zip(accepted, accepted[1:]))
    return dict(result, train_gap_ms=t, gap_start_ms=start)


@cache
def prices():
    return bank.exchange.prices(), hospital_orders.building_pressure.production_ids()[0]


def position(run, end):
    _, players, series, epochs = run.game
    seat = run.seat
    ms = series[seat][end]["ms"]
    path, log = run.path, run.path / "game.log"
    costs, buildings = prices()
    raw = bank.position(path, run.seed, run.arm, end, costs, players, series, epochs)
    row = territory.orient(raw, seat)
    row.update(territory.deliveries(LOG.path_lines(log), seat, ms, row))
    result = dict(seed=run.seed, seat=seat, policy=run.arm, offset=run.offset, roll_ms=run.roll_ms,
                  draws="/".join(map(str, run.draws)), sample_ms=ms, end_ms=row["end_ms"], result=row["result"])
    for player, pre in ((seat, ""), (3-seat, "enemy_")):
        for k in METRICS:
            result[pre+k] = row[pre+k]
        for k in ("value", "stock", "gather_gold", "gather_iron"):
            result[pre+k] = series[player][end][k]
        for epoch, k in enumerate(("copper", "bronze", "dark", "middle", "renaissance"), 2):
            at = epochs[player].get(epoch)
            result[pre+k+"_ms"] = at if at and at <= ms else None
    for k in ("net_advantage", "deposit_net_advantage", "military_exchange"):
        result[k] = row[k]
    result["value_advantage"] = result["value"] - result["enemy_value"]
    visits = hospital_orders.count(LOG.path_lines(log), seat, ms, buildings)
    for name in ("starts", "visits", "well"):
        result["hospital_"+name] = visits[name]
    result.update(milestones(LOG.path_lines(log), seat, run.roll_ms, ms))
    for minute in (60, 75, 90, 105, 120):
        i = minute*2
        for k in ("workers", "army", "gather_gold", "gather_iron", "gathered"):
            result[f"{k}_{minute}"] = series[seat][i][k] if i <= end else None
        result[f"lead_{minute}"] = series[seat][i]["gathered"] - series[3-seat][i]["gathered"] if i <= end else None
    if run.rolled:
        result.update(rolled=run.rolled, used=run.used)
    return result


def follow(run, longer):
    """Use actual results from a longer game only if every earlier tick and event repeats."""
    path = longer / run.path.parent.name / str(run.seed)
    row = extension_rows.describe(run.path, path, run.seed, run.arm)
    outcome = row["result"]
    if run.seat == 2:
        outcome = {"win": "loss", "loss": "win"}.get(outcome, outcome)
    result = dict(final_result=outcome, final_ms=row["end_ms"], verified_ticks=row["verified_ticks"],
                  verified_events=row["verified_events"], final_sample_ms=row["last_sample_ms"])
    for source, target in (("", ""), ("enemy_", "enemy_")):
        if run.seat == 2:
            source = "" if source else "enemy_"
        for field in ("workers", "working", "army", "strength", "buildings", "epoch"):
            result["final_"+target+field] = row[source+field]
    return result


def check_choices(runs, reference):
    """The forced choice must reproduce the ordinary game whenever it matches the natural roll."""
    original = {g.offset: g for g in runs if g.arm == reference and not g.rolled}
    picks = [g for g in runs if g.rolled]
    if not picks or not original:
        raise ValueError("expected a natural policy and at least one forced favorite")
    for run in picks:
        if run.rolled == run.used:
            check_replay(run, original[run.offset].path)


def score(runs, *, until=None, longer=None, training=False, versus=None):
    # Never compare a survivor's extra play against a defeated seat.
    end = min(max(g.game[2][g.seat]) for g in runs)
    if until is not None:
        end = min(end, until*2)
    clocks = {g.game[2][g.seat][end]["ms"] for g in runs}
    if any(g.roll_ms is None for g in runs):
        if len(clocks) != 1 or any(g.roll_ms is not None for g in runs):
            raise ValueError("inconsistent pre-Copper comparison")
        # The intervention did not occur. Require exact equality even across
        # different nominal offsets, and leave Copper-only measurements empty.
        for run in runs[1:]:
            check_replay(run, runs[0].path)
        for run in runs:
            row = position(run, end)
            if longer:
                row.update(follow(run, longer))
            yield row
        return
    if len(clocks) != 1 or min(clocks) <= max(g.roll_ms for g in runs):
        raise ValueError("no common post-Copper sample")
    zero = {g.arm: g for g in runs if g.offset == 0}
    matched = {g.offset: g for g in runs if g.arm == versus}
    before = None
    for run in runs:
        prefix = [line for line in (run.path / "ticks").read_bytes().splitlines()
                  if int(line.split(b" ms=")[1].split()[0]) < run.roll_ms]
        if not prefix or (before is not None and prefix != before):
            raise ValueError(f"opening changed in {run.path}")
        before = prefix
        reference = matched[run.offset] if versus else zero[run.arm]
        row = position(run, end) | compare(run, reference)
        if training:
            row.update(copper_orders.count(LOG.path_lines(run.path / "game.log"), run.seat, run.roll_ms,
                                           row["sample_ms"], row["bronze_ms"]))
            if versus:
                row.update(copper_orders.window(
                    LOG.path_lines(run.path / "game.log"), LOG.path_lines(reference.path / "game.log"),
                    run.seat, run.roll_ms, row["sample_ms"], row["order_ms"]))
        if longer:
            row.update(follow(run, longer))
        yield row


def arm(text):
    name, _, modules = text.partition(":")
    fields, _, focus = modules.partition(":")
    return name, tuple(k+".lua" for k in fields.split(",") if k), focus or "all"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("seeds", nargs="+", type=int)
    parser.add_argument("--arm", action="append", required=True, type=arm, help="name[:module,module,...[:focus]]")
    parser.add_argument("--offsets", type=int, nargs="+", default=list(range(11)))
    parser.add_argument("--world", action="store_true", help="use the diagnostic simulator's draws")
    parser.add_argument("--keep-openings", action="store_true",
                        help="include verified identical games that ended before the tested seat reached Copper")
    parser.add_argument("--repeat", action="store_true", help="verify each zero-draw repetition")
    parser.add_argument("--original", type=Path, nargs="+", help="zero-draw originals by arm, without the probe")
    parser.add_argument("--longer", type=Path, help="verify each game against a longer rerun")
    parser.add_argument("--training", action="store_true",
                        help="report production and scouts, plus matched decision windows with --versus")
    parser.add_argument("--check-choices", metavar="ARM", help="verify unchanged favorites against this control")
    parser.add_argument("--versus", metavar="ARM", help="compare traces to this policy at the same offset")
    parser.add_argument("--until", type=int, help="optional minute ceiling on the common sample")
    args = parser.parse_args()
    names = [spec[0] for spec in args.arm]
    if args.versus and args.versus not in names:
        parser.error("reference arm missing")
    if args.world and args.keep_openings:
        parser.error("the world intervention requires a Copper transition")
    if args.world and any(f != "all" for _, _, f in args.arm):
        parser.error("the world intervention requires an unmodified favorite")
    if args.check_choices and any(f == "land" for _, _, f in args.arm):
        parser.error("aligned favorites change the subsequent draw")
    if (0 not in args.offsets or len(names) != len(set(names)) or len(args.seeds) != len(set(args.seeds))
            or len(args.offsets) != len(set(args.offsets)) or not set(args.offsets) <= set(range(11))
            or (args.original and len(args.original) != len(args.arm))):
        parser.error("expected unique seeds, arms and offsets 0..10 including zero, and one original per arm")
    seen = {}
    rows = []
    for seed in args.seeds:
        runs = []
        for i, (name, changes, focus) in enumerate(args.arm):
            for offset in args.offsets:
                run = load(args.root, seed, name, changes, offset, seen, world=args.world, focus=focus,
                           keep_openings=args.keep_openings)
                if offset == 0:
                    if args.repeat:
                        again = load(args.root, seed, name, changes, 0, seen, repeat=True, world=args.world,
                                     focus=focus, keep_openings=args.keep_openings)
                        check_replay(run, again.path)
                    if args.original:
                        check_replay(run, args.original[i] / str(seed))
                runs.append(run)
        if args.check_choices and runs[0].roll_ms is not None:
            check_choices(runs, args.check_choices)
        rows.extend(score(runs, until=args.until, longer=args.longer, training=args.training, versus=args.versus))
    # Derive the columns from a game that actually got a turn in Copper.
    fields = list(next((r for r in rows if r["roll_ms"] is not None), rows[0]))
    if any(f != "all" for _, _, f in args.arm) and "rolled" not in fields:
        fields += ["rolled", "used"]
    writer = csv.DictWriter(sys.stdout, fieldnames=fields, lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
