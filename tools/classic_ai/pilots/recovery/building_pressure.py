"""Pair Classic construction starts with destroyed buildings and workers lost after an order."""
import argparse
from bisect import bisect_left
from collections import Counter, defaultdict
import csv
from functools import cache
from itertools import chain, zip_longest
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import crew_losses
import exchange
import game_log
import granary_pairs
import territory_rows
import worker_orders

TRIGGERS = {"repair.fire": "civ.lua", "build.contested": "build.lua",
            "build.alternate": "build.lua", "militia.relief": "militia.lua"}
PRODUCTION = {"b_barracks", "b_archery_range", "b_siege_factory", "b_stable",
              "b_tank_factory", "b_cyber_factory", "b_cyber_laboratory"}
SUPPORT = {"b_temple", "b_hospital", "b_university"}


@cache
def production_ids():
    """Build receipts name the object row, train receipts the tech ID."""
    with exchange.TREE.with_name("dbobjects.csv").open() as stream:
        buildings = {r["row"]: r["id"] for r in csv.DictReader(line for line in stream if not line.startswith("#"))}
    with exchange.TREE.open() as stream:
        # The default can be a scenario building, e.g. a Pagoda for a
        # Spearman trained at a Barracks. Check the full producer list.
        techs = csv.DictReader(line for line in stream if not line.startswith("#"))
        parents = [k for k in techs.fieldnames if k.startswith("parents[")]
        trains = {r["mID"] for r in techs if r["mMakesUnit"] == "1" and any(r[k] in PRODUCTION for k in parents)}
    return buildings, trains


def recent(site, start, losses):
    """Only count a replacement if the first site was lost before the build order."""
    for previous in reversed(losses):
        age = start - previous["ms"]
        if age > 90_000:
            break
        if age > 0 and (site["x"] - previous["x"]) ** 2 + (site["y"] - previous["y"]) ** 2 <= 25:
            return True
    return False


def measure(lines, seat, end=None, *, offers=None):
    totals = Counter()
    starts, strikes, losses = {}, defaultdict(list), []
    flags = defaultdict(list)
    confirmed, walls = set(), set()
    home, exposed = set(), set()
    buildings, trains = production_ids()
    factories, recruiting, recent_recruits = set(), set(), set()

    def command(ms, body):
        d = game_log.kv(body)
        if d["result"] != "ok":
            return
        if body.startswith("train "):
            if d["a"] in trains:
                recruiting.add(int(d["first"]))
                totals["recruits"] += int(d["n"])
                if end is not None and end - ms < 600_000:
                    recent_recruits.add(int(d["first"]))
                    totals["recruits_last_10m"] += int(d["n"])
        elif body.startswith("build "):
            target = int(d["b"])
            totals["builds"] += 1
            if (ms, int(d["first"])) in home:
                totals["home_starts"] += 1
            if target > 0:
                unit = buildings[d["a"]]
                starts.setdefault(target, (ms, int(d["first"]), unit))
                if unit in PRODUCTION:
                    factories.add(target)
                totals["support_starts"] += unit in SUPPORT
        else:
            totals["repairs"] += 1
            unit, target = int(d["first"]), int(d["a"])
            hits = strikes[target]
            i = bisect_left(hits, ms)
            if i and ms - hits[i - 1] <= 10_000:
                totals["repairs_after_hit"] += 1
            if flags[unit] and flags[unit][-1] == (ms, target):
                confirmed.add((unit, ms, target))

    def loss(ms, body):
        d = game_log.kv(body)
        totals["lost"] += 1
        if int(d["last_owner"]) != 3 - seat:
            return
        foundation = not int(d["built"])
        totals["enemy_lost"] += 1
        totals["unfinished"] += foundation
        totals["unfinished_farms"] += foundation and d["unit"] in ("b_farm", "b_robotic_farm")
        site = dict(ms=ms, x=int(d["x"]), y=int(d["y"]))
        target = int(d["id"])
        if target in starts:
            start = starts[target][0]
            totals["unfinished_exposed"] += foundation and target in exposed
            totals["unfinished_builds"] += foundation
            totals["unfinished_production"] += foundation and target in factories
            totals["unfinished_support"] += foundation and d["unit"] in SUPPORT
            if recent(site, start, losses):
                totals["repeat_lost"] += 1
                totals["repeat_unfinished"] += foundation
                totals["repeat_support"] += foundation and d["unit"] in ("b_hospital", "b_university")
        losses.append(site)

    def note(ms, body):
        if body.startswith("classic_lua repair.fire "):
            totals["repair_flags"] += 1
            d = game_log.kv(body)
            unit, target = int(d["worker"]), int(d["id"])
            flags[unit].append((ms, target))
            if offers is not None:
                key = unit, ms, target
                if key in offers:
                    raise ValueError(f"duplicate repair flag for {unit} at {ms}")
                x, y = map(int, d["pos"].split(","))
                a, b = map(int, d["from"].split(","))
                offers[key] = dict(ms=ms, worker=unit, site=target, building=d["class"], built=d["built"],
                                   enemy=d["enemy"], distance_squared=(a - x)**2 + (b - y)**2, death_ms=None)
            if crew_losses.wall(d["class"]):
                walls.add((unit, ms, target))
        elif body.startswith("classic_lua build.site "):
            d = game_log.kv(body)
            target = int(d["id"])
            if starts.get(target) != (ms, int(d["worker"]), d["class"]):
                raise ValueError(f"placement without a matching build at {ms}")
            if d["class"] in PRODUCTION or d["class"] in SUPPORT:
                totals["tracked_sites"] += 1
                if int(d["threat"]) > 0:
                    exposed.add(target)
        elif body.startswith("classic_lua build.contested "):
            totals["build_flags"] += 1
        elif body.startswith("classic_lua build.home "):
            home.add((ms, int(game_log.kv(body)["worker"])))
        elif body.startswith("classic_lua build.alternate "):
            totals["alternate_skips"] += 1
        elif body.startswith("classic_lua militia.relief "):
            totals["relief"] += 1
            totals["sent"] += int(game_log.kv(body)["sent"])

    # Use the same interval for building losses and the existing worker
    # order decoder, including the opponent's hit records.
    def selected():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event:
                continue
            ms, player = int(event[1]), int(event[2])
            if end is not None and ms > end:
                continue
            manager, verb, body = event.group(3, 4, 5)
            if player != seat:
                if (manager, verb) == ("combat", "hit"):
                    d = game_log.kv(body)
                    if int(d["owner"]) == seat:
                        strikes[int(d["victim"])].append(ms)
            elif (manager, verb) == ("next", "next.cmd") and body.startswith(("build ", "repair ", "train ")):
                command(ms, body)
            elif (manager, verb) == ("cp", "building.lost"):
                loss(ms, body)
            elif verb == "next.print":
                note(ms, body)
            yield line

    jobs = worker_orders.order_summary(selected(), seat, per_death=True)
    totals.update(exposed_sites=len(exposed), production_starts=len(factories), production_used=len(factories & recruiting),
                  producers=len(recruiting), producers_last_10m=len(recent_recruits))
    totals["flagged_repairs"] = len(confirmed)
    totals["flagged_walls"] = len(walls)
    for row in jobs.get("casualties", ()):
        totals["identified"] += 1
        job = row["before_recall"] or row["before_contact"] or {}
        action = job.get("action")
        # Count a worker once even if multiple repairs were considered.
        # Exclude offers after contact and orders preceding the offer.
        unit, contact = row["worker"], row["contact_ms"]
        if contact is not None and any(0 <= contact - ms <= 60_000 and job.get("ms", -1) >= ms
                                       for ms, _ in flags[unit]):
            totals["after_flag"] += 1
            totals["gather_after_flag"] += action == "gather"
        if action not in ("repair", "build", "attack", "gather"):
            continue
        totals["after_" + action] += 1
        if action in ("repair", "build") and row["contact_ms"] - job["ms"] <= 60_000:
            totals["recent_" + action] += 1
        if action == "repair":
            key = unit, job["ms"], job["a"]
            if key in confirmed:
                totals["after_flagged_repair"] += 1
                totals["after_flagged_wall"] += key in walls
                if offers is not None:
                    offers[key]["death_ms"] = row["ms"]
            site = (row["site_before_recall"] if row["before_recall"] else row["site"]) or {}
            age = site.get("previous_hit_age_ms")
            if age is not None and age <= 10_000:
                totals["after_hit_repair"] += 1
            if crew_losses.wall(site.get("unit", "")):
                totals["after_wall_repair"] += 1

    if offers is not None and offers.keys() != confirmed:
        raise ValueError("not all observed repair orders were accepted")
    keys = ("builds", "repairs", "repairs_after_hit", "lost", "enemy_lost", "unfinished",
            "unfinished_farms", "unfinished_builds", "repeat_lost", "repeat_unfinished", "repeat_support",
            "identified", "after_gather", "after_attack", "after_build", "after_repair", "recent_build",
            "recent_repair", "after_hit_repair", "after_wall_repair", "build_flags", "home_starts", "alternate_skips",
            "repair_flags", "flagged_repairs", "flagged_walls", "after_flagged_repair", "after_flagged_wall",
            "after_flag", "gather_after_flag", "relief", "sent", "production_starts", "production_used",
            "unfinished_production", "support_starts", "unfinished_support", "producers", "producers_last_10m",
            "recruits", "recruits_last_10m", "tracked_sites", "exposed_sites", "unfinished_exposed")
    return {key: totals[key] for key in keys}


def read(folder, seat, end=None):
    return measure(game_log.path_lines(folder / "game.log"), seat, end)


def triggers(lines, seat):
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or event[4] != "next.print":
            continue
        prefix, _, rest = event[5].partition(" | ")[0].partition(" ")
        name, _, fields = rest.partition(" ")
        if prefix == "classic_lua" and name in TRIGGERS:
            # The soldiers' attack result is only available after acting.
            body = game_log.kv(fields)
            body.pop("sent", None)
            body.pop("result", None)
            yield int(event[1]), name, body


def commands(lines, seat):
    for line in lines:
        e = worker_orders.EVENT.match(line)
        if e and int(e[2]) == seat and e[4] == "next.cmd":
            yield int(e[1]), e[5].partition(" | ")[0]


def verify_repair(before, after, ms, offer):
    """A changed target can leave the sampled checksums equal until the worker arrives."""
    after = iter(after)
    for old, new in zip_longest(before, after):
        if old == new:
            continue
        if not old or old[0] != ms or not old[1].startswith("repair ") or (new and new[0] < ms):
            break
        d = game_log.kv(old[1])
        if (d["result"], d["first"], d["a"]) != ("ok", offer["worker"], offer["id"]):
            break
        effect = "withheld"
        for cmd in chain([new], after):
            if not cmd or cmd[0] > ms:
                break
            if cmd[1].startswith("repair "):
                other = game_log.kv(cmd[1])
                if other["result"] == "ok":
                    if other["a"] == offer["id"]:
                        raise ValueError(f"repair still ordered at {ms}")
                    if other["first"] == offer["worker"]:
                        effect = "redirected"
        return effect
    raise ValueError(f"first command change does not match repair at {ms}")


def check_effect(watch, trial, seat, seed, first, tick):
    if first and first[1] == "repair.fire":
        ms, _, offer = first
        effect = verify_repair(*(commands(game_log.path_lines(f / "game.log"), seat) for f in (watch, trial)),
                               ms, offer)
        if effect == "redirected" and tick and int(tick) >= ms:
            return effect
    else:
        effect = None
    granary_pairs.check_change(first[0] if first else None, tick, seed)
    return effect


def check_exempt(before, after, seat):
    """The observer can log a repair the trial exempts. Keep every command and stock reading."""
    def without_flags():
        for line in before:
            if f" p{seat} next next.print classic_lua repair.fire " in line and line.startswith("EE-AI "):
                continue
            yield line

    for old, new in zip_longest(without_flags(), after):
        if old != new:
            raise ValueError(f"unexpected change on identical ticks: {old!r} vs {new!r}")


def audit(watch, trial):
    """The observer must replay the save exactly and see the first changed decision."""
    (case, _), (changed, _) = arrivals.matched(watch, trial, observer=watch.parent.name, label=trial.parent.name)
    seat = case["seat"]
    first = next(triggers(game_log.path_lines(trial / "game.log"), seat), None)
    granary_pairs.check_modules(*(territory_rows.modules(f, 3 - seat) for f in (watch, trial)), [])
    if not first and any(name == "repair.fire" for _, name, _ in
                         triggers(game_log.path_lines(watch / "game.log"), seat)):
        if (watch / "ticks").read_bytes() != (trial / "ticks").read_bytes():
            raise ValueError(f"unexplained change on {case['seed']}")
        check_exempt(*(game_log.path_lines(f / "game.log") for f in (watch, trial)), seat)
        granary_pairs.check_modules(*(territory_rows.modules(f, seat) for f in (watch, trial)), ["civ.lua"])
        tick = None
    else:
        tick, _ = granary_pairs.first_change(watch, trial)
    effect = check_effect(watch, trial, seat, case["seed"], first, tick)
    if first:
        ms, verb, d = first
        seen = triggers(game_log.path_lines(watch / "game.log"), seat)
        if verb == "build.alternate":
            # The earlier check runs before choosing a builder.
            matches = any(t == ms and name == "build.contested" and d.items() <= other.items()
                          for t, name, other in seen)
        else:
            matches = first in seen
        if not matches:
            raise ValueError(f"no matching observer decision on {case['seed']} at {ms}")
        modules = [territory_rows.modules(f, seat) for f in (watch, trial)]
        granary_pairs.check_modules(*modules, [TRIGGERS[verb]])
    return changed | dict(observer=case["policy"], decision_ms=first[0] if first else None,
                          repair=effect, changed_ms=tick)


def full(games):
    for folder in games:
        seed, = json.loads((folder / "config.json").read_text())["seeds"]
        end = json.loads((folder / "report.json").read_text())["game_ms"]
        for seat in (1, 2):
            yield dict(seed=seed, seat=seat, through_ms=end, **read(folder, seat, end))


def observed(folders):
    for folder in folders:
        (case, _), = arrivals.matched(folder, None, observer=folder.parent.name, label=None)
        rows = {}
        measure(game_log.path_lines(folder / "game.log"), case["seat"], case["end_ms"], offers=rows)
        for row in rows.values():
            yield case | row


def paired(scores):
    for pair in granary_pairs.score_pairs(scores):
        (_, base), (changed, trial) = pair
        seat = int(changed["seat"])
        first = next(triggers(game_log.path_lines(trial), seat), None)
        effect = None
        if first:
            effect = check_effect(base.parent, trial.parent, seat, changed["seed"], first,
                                  changed["first_changed_tick_ms"])
        for position, log in pair:
            seed = position["seed"]
            end = int(position["last_sample_ms"])
            stats = read(log.parent, seat, end)
            if (stats["lost"], stats["identified"]) != (int(position["lost_buildings"]),
                                                         int(position["land_combat_deaths"])):
                raise ValueError(f"building or combat death accounting disagrees on {seed} p{seat}")
            yield dict(seed=seed, seat=seat, policy=position["policy"], through_ms=end,
                       decision_ms=first[0] if first else None, repair=effect, **stats)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--game", type=Path, action="append", help="both seats, full local_duel.py game")
    mode.add_argument("--trial", action="append", nargs=2, metavar=("LABEL", "FOLDER"))
    mode.add_argument("--scores", action="append", nargs=3, type=Path, metavar=("CSV", "CONTROL", "TRIAL"))
    mode.add_argument("--audit", action="append", nargs=2, type=Path, metavar=("OBSERVER", "TRIAL"))
    mode.add_argument("--offers", action="append", type=Path, metavar="OBSERVER")
    args = parser.parse_args()
    if args.game:
        data = list(full(args.game))
    elif args.trial:
        data = list(crew_losses.rows(args.trial, True, reader=read))
    elif args.audit:
        data = [audit(*pair) for pair in args.audit]
    elif args.offers:
        data = list(observed(args.offers))
        if not data:
            parser.error("no matching repair offers")
    else:
        data = list(paired(args.scores))
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
