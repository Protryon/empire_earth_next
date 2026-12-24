"""Compare wood assignments in two complete matches, including the first refused trip."""
import argparse
import csv
import re
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_foundation as foundation
import copper_pursuit as pursuit
import copper_structures as structures

audit, panel = foundation.audit, foundation.panel
RULES = {"home": ("pausehome", ()), "postgoal": ("pausepost", ("army.lua",)),
         "jobpay": ("pausejob", ("units.lua",)),
         "paymine": ("pausemine", ("research.lua",)),
         "farmguard": ("pausefarm", ("army.lua",))}
VERBS = {"gather", "move", "garrison", "stop", "build", "repair", "explore", "attack"}


def signals(lines, seat):
    last = None
    for ms, kind, data in pursuit.events(lines, seat, ("cutters.offer", "cutters.pause")):
        key = ms, data["worker"], data["tree"]
        if kind == "cutters.offer":
            last = key if data["dest"] == "0" else None
            continue
        if (last != key or int(data["until_ms"]) <= ms or
                int(data["wood"]) <= int(data["surplus"])):
            raise ValueError(f"invalid refusal at {ms}")
        last = None
        yield dict(ms=ms, **data)


def construction(lines, seat, stop, names):
    """Map a later repair target back to its original construction order, if known."""
    sites = {}
    key = f" p{seat} next next.cmd build "
    for line in lines:
        if key not in line or " result=ok " not in line:
            continue
        ms = int(line.split()[1])
        if ms >= stop:
            break
        fields = audit.LOG.kv(line.partition(" | ")[0])
        site = fields["b"]
        if site != "0" and fields["a"] in names:
            sites.setdefault(site, (ms, names[fields["a"]]))
    return sites


def repair_site(job, sites):
    if job.get("cmd") != "repair":
        return None
    entry = sites.get(job["target"])
    if entry and entry[0] <= job["order"]:
        return entry[1]
    return "unknown"


def building_losses(lines, seat, stop):
    """Offline cross-check for repair targets without a matching construction order."""
    records = {}
    key = f" p{seat} cp building.lost "
    for line in lines:
        if key not in line or not line.startswith("EE-AI "):
            continue
        ms = int(line.split()[1])
        if ms >= stop:
            break
        fields = audit.LOG.kv(line.partition(" | ")[0])
        records[fields["id"]] = (ms, fields["unit"])
    return records


def repair_evidence(job, sites, losses):
    name = repair_site(job, sites)
    if name == "unknown":
        later = losses.get(job["target"])
        if later and job["order"] <= later[0]:
            return dict(repair_site=later[1], repair_kind=structures.kind(later[1]), evidence="loss")
    known = name and name != "unknown"
    return dict(repair_site=name, repair_kind=structures.kind(name) if known else name,
                evidence="order" if known else name)


def deaths(lines, seat, start, stop):
    """Last accepted individual command. Group orders and engine reassignment can intervene."""
    prefix = f" p{seat} next "
    latest = {}
    for line in lines:
        if prefix not in line or not line.startswith("EE-AI "):
            continue
        head, _, body = line.partition(prefix)
        ms = int(head.split()[1])
        if ms >= stop:
            break
        if body.startswith("next.cmd ") and " result=ok " in body:
            verb = body.split()[1]
            if verb not in VERBS:
                continue
            row = audit.LOG.kv(body.partition(" | ")[0])
            if row["n"] == "1":
                latest[row["first"]] = dict(cmd=verb, target=row["a"], order=ms)
        elif ms >= start and body.startswith("next.death ") and f" killer={3-seat}:" in body:
            if audit.LOG.off_map_citizen(body):
                continue
            fields = audit.LOG.kv(body.partition(" | ")[0])
            if (fields.get("unit") not in foundation.frontier.pressure.CITIZENS
                    or min(int(fields[k]) for k in ("x", "y")) < 0):
                continue
            yield dict(ms=ms, worker=fields["id"], **{k:fields.get(k) for k in (
                "x", "y", "d", "killer", "own", "foes", "doing", "now", "tower")}) | latest.get(
                    fields["id"], dict(cmd=None, target=None, order=None))


def late_window(stop, first):
    """Last 50 minutes played by both sides, clipped at the intervention."""
    if not stop > 0 or first is not None and not 0 <= first < stop:
        raise ValueError("no shared combat window")
    return max(first or 0, stop - 3_000_000)


def repair_totals(deaths):
    """Count later casualties by the last individual repair order, once per game and site class."""
    buckets = {}
    for event in deaths:
        if event["cmd"] != "repair":
            continue
        key = tuple(event[name] for name in ("seed", "seat", "offset", "trial", "policy", "repair_kind"))
        buckets.setdefault(key, []).append(event)
    for (seed, seat, offset, trial, policy, kind), events in sorted(buckets.items()):
        sites = {}
        for event in events:
            target = event["target"]
            sites[target] = sites.get(target, 0) + 1
        yield dict(seed=seed, seat=seat, offset=offset, trial=trial, policy=policy, kind=kind,
                   deaths=len(events), sites=len(sites), most_at_one=max(sites.values()),
                   by_build=sum(e["evidence"] == "order" for e in events),
                   by_loss=sum(e["evidence"] == "loss" for e in events),
                   within_30s=sum(e["ms"] - e["order"] <= 30_000 for e in events),
                   building_at_death=sum(e["now"] == "build" for e in events))


def first_worker(lines, seat, offer, stop):
    """Follow the same citizen in both games for five minutes after the first disputed job."""
    start, worker, tree = offer["ms"], offer["worker"], offer["tree"]
    prefix = f" p{seat} next "
    end = min(stop, start + 300_000)
    out = dict(first=start, worker=worker, tree=tree, until_ms=int(offer["until_ms"]), end=end,
               origin=None, site=None, cmd=None, target=None, order=None, accepted=None,
               death=None, killer=None, removed=None)
    for line in lines:
        if prefix not in line or not line.startswith("EE-AI "):
            continue
        head, _, body = line.partition(prefix)
        ms = int(head.split()[1])
        if ms < start:
            continue
        if ms >= end:
            break
        if out["origin"] is None:
            if ms != start or not body.startswith("next.print classic_lua cutters.offer "):
                continue
            fields = audit.LOG.kv(body.partition(" | ")[0])
            if (fields["worker"], fields["tree"], fields["dest"]) == (worker, tree, "0"):
                out.update(origin=fields["start"], site=fields["site"])
            continue
        if body.startswith("next.cmd ") and " result=ok " in body:
            row = audit.LOG.kv(body.partition(" | ")[0])
            cmd = body.split()[1]
            if cmd in VERBS and row["first"] == worker and row["n"] == "1":
                if out["order"] is None:
                    out.update(cmd=cmd, target=row["a"], order=ms)
                if out["accepted"] is None and cmd == "gather" and row["a"] == tree:
                    out.update(accepted=ms)
        elif body.startswith("next.death "):
            row = audit.LOG.kv(body.partition(" | ")[0])
            if row["id"] == worker:
                if audit.LOG.off_map_citizen(body) or min(int(row[k]) for k in ("x", "y")) < 0:
                    out.update(removed=ms)
                else:
                    out.update(death=ms, killer=row.get("killer"))
                break
    if out["origin"] is None:
        raise ValueError("first offer missing for this worker")
    return out


def compare(bank, seed, base, seconds=18000, offset=0, expected=None):
    trial, modules = RULES[base]
    seen = {}
    runs = [audit.load(bank, seed, name, mods, offset, seen, keep_openings=True)
            for name, mods in [(base, modules), (trial, (*modules, "resource.lua", "econ.lua"))]]
    a, b = runs
    if (a.seconds != seconds or b.seconds != seconds or a.seat != b.seat
            or a.roll_ms != b.roll_ms or a.draws != b.draws):
        raise ValueError("different settings or Copper opening")
    observations = list(signals(audit.LOG.path_lines(b.path/"game.log"), b.seat))
    if not observations:
        audit.check_replay(b, a.path)
    end = min(max(g.game[2][g.seat]) for g in runs)
    rows = [audit.position(g, end) for g in runs]
    if rows[0]["sample_ms"] != rows[1]["sample_ms"]:
        raise ValueError("unequal clocks")
    stop = min(r["end_ms"] for r in rows)
    first = observations[0]["ms"] if observations else None
    if expected is not None and first != expected:
        raise ValueError("missed expected first wood trip")
    delta = audit.compare(b, a, earliest=first or stop)
    if delta["order_ms"] is None and observations:
        audit.check_replay(b, a.path, observation="cutters.pause")
    rows[1].update(delta)
    key = dict(seed=seed, seat=b.seat, offset=offset, trial=trial)
    for event in observations:
        yield "pauses", key | event
    location = {}
    for g, r in zip(runs, rows, strict=True):
        raw = list(audit.LOG.path_lines(g.path/"game.log"))
        sites = construction(raw, g.seat, stop, audit.prices()[1])
        losses = building_losses(raw, g.seat, stop)
        if observations:
            trip = first_worker(raw, b.seat, observations[0], stop)
            for k in ("origin", "site"):
                audit.same(location, k, trip[k], g.path)
            yield "trips", key | dict(policy=g.arm) | trip | repair_evidence(trip, sites, losses)
        start = late_window(stop, first)
        turns = set()
        for ms, _, d in pursuit.events(raw, b.seat, ("cutters.offer",)):
            if start <= ms < stop and d["dest"] == "0":
                # Multiple passes over idle labor can retry the same job in a tick.
                turns.add((ms, d["worker"], d["tree"]))
        last = list(deaths(raw, g.seat, start, stop))
        for death in last:
            yield "deaths", key | dict(policy=g.arm) | death | repair_evidence(death, sites, losses)
        yield "games", key | r | dict(first=first, late_start=start, late_stop=stop, late_offers=len(turns),
                                      late_deaths=len(last), late_gather=sum(d["cmd"] == "gather" for d in last),
                                      late_repair=sum(d["cmd"] == "repair" for d in last))
    if delta["order_ms"] is None:
        return
    after, forces = foundation.after, foundation.forces
    classes = after.battles.classes(after.battles.exchange.TREE.with_name("dbobjects.csv"))
    prices = after.battles.exchange.prices()
    names = foundation.frontier.pressure.priority.units()
    minutes = [2, 10, 20, 50]
    windows = [after.measure(bank, r, delta["order_ms"], stop, minutes, prices, classes, names) for r in rows]
    for pair in zip(*windows, strict=True):
        for w in pair:
            yield "after", key | w
    for w in forces.summary(bank, rows, minutes, names):
        yield "forces", key | w


def selected(rows, policies):
    seen = set()
    for row in rows:
        if row["arm"] not in policies or not row["first_ms"]:
            continue
        key = int(row["seed"]), int(row["seat"]), row["arm"], int(row["offset"])
        if key in seen or key[1] not in (1, 2) or key[3] not in (0, 1, 5, 10):
            raise ValueError("duplicate or invalid case")
        seen.add(key)
        yield (*key, int(row["first_ms"]))
    if not seen:
        raise ValueError("empty selection")


def qualifying(lines, seat, surplus):
    """Identify the opportunity from control messages alone, before inspecting follow-up results."""
    marker = f" p{seat} next next.print classic_lua cutters.offer "
    for line in lines:
        if marker not in line:
            continue
        head, _, tail = line.partition(marker)
        body, _, stock = tail.partition(" | ")
        if audit.LOG.kv(body)["dest"] != "0":
            continue
        wood = re.search(r"\bw=(\d+)\b", stock)
        if not wood:
            raise ValueError("missing wood at refusal")
        if int(wood[1]) > surplus:
            yield int(head.split()[1]), int(wood[1])


def double_timeouts(catalog, policies):
    with catalog.open() as f:
        keys = [(int(r["seed"]), int(r["seat"]), r["policy"], int(r["offset"]))
                for r in csv.DictReader(f) if r["double"] == "1" and r["policy"] in policies]
    if not keys or len(set(keys)) != len(keys):
        raise ValueError("expected distinct double timeouts")
    return set(keys)


def screen(bank, policies, surplus, wanted=None):
    found = set()
    for seat in (1, 2):
        for arm in policies:
            part = Path(f"{bank}{seat}")
            for log in sorted(part.glob(f"rng{arm}??/*/game.log")):
                offset = int(log.parent.parent.name[-2:])
                key = (int(log.parent.name), seat, arm, offset)
                if wanted is not None and key not in wanted:
                    continue
                if key in found or offset not in (0, 1, 5, 10):
                    raise ValueError("duplicate game or wrong draw count")
                found.add(key)
                items = list(qualifying(audit.LOG.path_lines(log), seat, surplus))
                first, stock = items[0] if items else (None, None)
                yield dict(seed=int(log.parent.name), seat=seat, arm=arm, offset=offset,
                           events=len(items), first_ms=first, first_wood=stock)
    if wanted is not None and found != wanted:
        raise ValueError(f"missing {len(wanted - found)} control logs")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path, help="game folder, or the shared prefix of the two seat banks")
    parser.add_argument("out", type=Path)
    parser.add_argument("seeds", type=int, nargs="*")
    parser.add_argument("--selected", type=Path,
                        help="CSV of qualifying controls by seed, seat, arm, offset and first_ms")
    parser.add_argument("--screen", action="store_true",
                        help="find first opportunities in the original 150-minute mining games")
    parser.add_argument("--surplus", type=int, default=1000)
    parser.add_argument("--catalog", type=Path, help="screen only pairs in which both games hit the original limit")
    parser.add_argument("--base", action="append", choices=RULES, required=True)
    parser.add_argument("--seconds", type=int, default=18000)
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or len(set(args.base)) != len(args.base):
        parser.error("duplicate seed or policy")
    if sum(map(bool, (args.seeds, args.selected, args.screen))) != 1:
        parser.error("choose seeds, a CSV of selected cases or an initial screen")
    if args.catalog and not args.screen:
        parser.error("use --catalog with --screen")
    if args.screen:
        wanted = double_timeouts(args.catalog, args.base) if args.catalog else None
        panel.write(args.out, list(screen(args.bank, args.base, args.surplus, wanted)))
        sys.exit(0)
    tables = {name:[] for name in ("games", "trips", "pauses", "deaths", "after", "forces")}
    if args.selected:
        with args.selected.open() as f:
            cases = list(selected(csv.DictReader(f), args.base))
    else:
        cases = [(seed, None, control, 0, None) for seed in args.seeds for control in args.base]
    for seed, seat, control, extra, first in cases:
        bank = Path(f"{args.bank}{seat}_end") if seat else args.bank
        for name, row in compare(bank, seed, control, args.seconds, extra, first):
            if seat and row["seat"] != seat:
                raise ValueError("wrong seat")
            tables[name].append(row)
    args.out.mkdir(exist_ok=True, parents=True)
    tables["repairs"] = list(repair_totals(tables["deaths"]))
    for name, rows in tables.items():
        panel.write(args.out/(name+".csv"), rows, ["seed", "seat", "trial"])
        print(name, len(rows))
