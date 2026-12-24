"""Check first departures under pressure and follow soldiers left in a mixed fight."""
import argparse
from collections import Counter
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as casualties
import copper_decisions as decisions
import copper_sorties as sorties
import copper_weapon_targets as weapons
from copper_decisions import confirm, panel

audit = panel.audit
LABEL = {"holdline": "raid.line", "nearhalf": "raid.guard", "stopmarch": "siege.wait",
         "townclash": "raid.contact", "jobclash": "raid.contact",
         "jobline": "raid.line", "keepback": "raid.siege", "breach": "raid.breach"}
SIEGE = {"inf02_sampson", "siege04_ram", "siege06_heavy_ram", "x_ram_me"}
MODULES = {"home": (), "holdline": ("army.lua",), "nearhalf": ("army.lua",),
           "townclash": ("army.lua",), "jobclash": ("units.lua", "army.lua"),
           "jobline": ("units.lua", "army.lua"), "jobpay": ("units.lua",),
           "keepback": ("lib/groups.lua", "army.lua")}
LEFT = re.compile(r"kept=(\d+) first=(\d+) want=(\d+) sent=(\d+) pool=(\d+)")
BREACH = re.compile(r"unit=(\d+) class=(\w+) target=(\d+) site=(\w+) x=(-?\d+) y=(-?\d+)")
GUARD = re.compile(r"sent=(\d+) keep=(\d+)")
CONTACT = re.compile(r"want=(\d+) pool=(\d+) x=(-?\d+) y=(-?\d+) target=(\d+)")
LINE = re.compile(r"defender=(\d+) target=(\d+) want=(\d+) free=(\d+) pool=(\d+)")
WAIT = re.compile(r"id=(\d+) class=(\w+) x=(-?\d+) y=(-?\d+) action=(\w+|-) target=(-?\d+)"
                  r" group=(\d+) count=(\d+) cx=(-?\d+) cy=(-?\d+) goal=(-?\d+),(-?\d+) fighters=(\d+)")


def choices(lines, seat, policy):
    label = LABEL[policy]
    marker = " next.print classic_lua "+label+" "
    for line in lines:
        if marker not in line:
            continue
        prefix, body = line.split(marker, 1)
        channel, when, who, phase = prefix.split()
        body = body.split(" |", 1)[0].strip()
        if (channel, who, phase) != ("EE-AI", f"p{seat}", "next"):
            raise ValueError(f"bad {label} player")
        info = dict(time=int(when), kind=label)
        if policy == "stopmarch":
            match = WAIT.fullmatch(body)
            if (not match or match[2] not in SIEGE or not 0 < int(match[13]) < int(match[8])):
                raise ValueError(f"bad mixed group {body}")
            if match[5] != "move":
                continue
            yield info | dict(unit=int(match[1]), kind=match[2], x=int(match[3]), y=int(match[4]),
                              site=int(match[7]), members=int(match[8]), fighting=int(match[13]),
                              action=match[5], goal_x=int(match[11]), goal_y=int(match[12]))
        elif policy == "breach":
            match = BREACH.fullmatch(body)
            if not match or match[2] not in SIEGE:
                raise ValueError(f"bad building target {body}")
            yield info | dict(unit=int(match[1]), kind=match[2], site=int(match[3]),
                              target=match[4], x=int(match[5]), y=int(match[6]))
        elif policy == "keepback":
            match = LEFT.fullmatch(body)
            if not match:
                raise ValueError(f"bad siege roster {body}")
            kept, unit, want, sent, pool = map(int, match.groups())
            if not (pool >= 16 and 0 < kept and sent == min(want, pool-kept) and want == min(40, pool-2)):
                raise ValueError(f"inconsistent siege roster {body}")
            yield info | dict(unit=unit, site=None, want=want, sent=sent if sent >= 7 else 0, pool=pool,
                              kept=kept)
        elif policy in ("townclash", "jobclash"):
            match = CONTACT.fullmatch(body)
            if not match:
                raise ValueError(f"bad contact {body}")
            want, pool, x, y, target = map(int, match.groups())
            if pool < 16 or want != min(40, pool-2) or min(x, y) < 0 or target == 0:
                raise ValueError(f"inconsistent contact {body}")
            yield info | dict(unit=None, site=target, want=want, sent=0, pool=pool, x=x, y=y)
        elif policy in ("holdline", "jobline"):
            match = LINE.fullmatch(body)
            if not match:
                raise ValueError(f"bad line {body}")
            unit, target, want, free, pool = map(int, match.groups())
            if not (pool >= 16 and 0 <= free <= want == min(40, pool-2)) or unit == target:
                raise ValueError(f"bad guard roster {body}")
            yield info | dict(unit=unit, site=target, want=want, sent=free if free == want else 0, pool=pool)
        else:
            match = GUARD.fullmatch(body)
            if not match:
                raise ValueError(f"bad split {body}")
            sent, keep = map(int, match.groups())
            pool = sent + keep
            want = min(40, pool-2)
            if pool < 16 or sent != want//2:
                raise ValueError(f"inconsistent split {body}")
            yield info | dict(unit=None, site=None, want=want, sent=sent, pool=pool)


def windows(lines, seat, start, end):
    """Deposits, worker casualties and completed structures during the engagement."""
    outcomes = Counter()
    for line in lines:
        if " - deposit " not in line and " cp building.lost " not in line:
            continue
        prefix, when, who, body = line.split(" ", 3)
        if prefix != "EE-AI" or not start <= int(when) < end:
            continue
        prefix = "" if who == f"p{seat}" else "enemy_"
        if who not in ("p1", "p2"):
            continue
        data = audit.LOG.kv(body)
        if body.startswith("- deposit "):
            outcomes[prefix+"deposits"] += int(data["amount"])
            if data["res"] in ("5", "6"):
                outcomes[prefix+"metal"] += int(data["amount"])
        elif body.startswith("cp building.lost ") and data["built"] == "1":
            outcomes[prefix+"lost_buildings"] += 1
    report = dict(start_ms=start, span_ms=end-start)
    for player, prefix in ((seat, ""), (3-seat, "enemy_")):
        report[prefix+"dead"] = sum(start <= d[0] < end for d in casualties.deaths(lines, player, end))
        for field in ("deposits", "metal", "lost_buildings"):
            report[prefix+field] = outcomes[prefix+field]
    return report


def measure(root, seeds, policy, offsets, reference):
    march = policy == "stopmarch"
    base = reference if march else {"jobline": "jobpay", "jobclash": "jobpay", "breach": "weapons",
                                    "keepback": "weapons"}.get(policy, "home")
    costs = confirm.battles.exchange.prices()
    ships = confirm.battles.classes(confirm.battles.exchange.TREE.with_name("dbobjects.csv"))
    sets = dict(games=[], fights=[], starts=[], units=[], parties=[], decisions=[])
    seen = {}
    for seed in seeds:
        for off in offsets:
            def load(name):
                return audit.load(root, seed, name, MODULES.get(name, ("lib/groups.lua",)), off,
                                  seen, keep_openings=True)
            pair = [load(base), load(policy)]
            if any(g.seconds != 9000 or g.seat != (2 if seed == 1323416794 else 1+seed%4//2) for g in pair):
                raise ValueError("unexpected duration or side")
            seat = pair[0].seat
            where = dict(seed=seed, seat=seat, offset=off)
            rows = list(audit.score(pair, versus=base))
            events = list(choices(audit.LOG.path_lines(pair[1].path/"game.log"), seat, policy))
            stops = []
            if march:
                watch = load("siegewatch")
                audit.check_replay(watch, pair[0].path, observation=LABEL[policy])
                stops = list(choices(audit.LOG.path_lines(watch.path/"game.log"), seat, policy))
                def first(items):
                    return [e for e in items if e["time"] == items[0]["time"]]
                if first(events) != first(stops):
                    raise ValueError(f"first moving soldiers changed in {watch.path}")
            if events and (pair[0].roll_ms is None or events[0]["time"] < pair[0].roll_ms):
                raise ValueError("unexpected pre-Copper selection")
            checks = decisions.check(rows[1], events)
            if rows[1].get("order_ms") is None:
                audit.check_replay(pair[1], pair[0].path, observation=LABEL[policy])
            sets["decisions"].extend(where | e for e in events)
            until = min(r["end_ms"] for r in rows)
            for g, row in zip(pair, rows, strict=True):
                lines = list(audit.LOG.path_lines(g.path/"game.log"))
                forces = confirm.military(lines, row, costs, ships)
                losses = confirm.structures.breakdown(lines, row, completed=True, both=True)
                sets["games"].append(row | {"trial_"+k:v for k,v in checks.items()} | forces | losses)
                identity = where | dict(policy=g.arm)
                if not events:
                    continue
                start = events[0]["time"]
                if until < start:
                    raise ValueError("opportunity after common finish")
                for minutes in (2, 10):
                    stop = min(start+minutes*60000, until)
                    sets["fights"].append(identity | dict(minutes=minutes) | windows(lines, seat, start, stop))
                if march:
                    for e in first(stops):
                        # This observer identifies the group, never an enemy target.
                        trace = weapons.activity(lines, seat, dict(e, site=-1), min(until, start+600000))
                        sets["units"].append(identity | e | {k:v for k,v in trace.items()
                                                             if k not in ("site_hits", "target_death", "repeat_first")})
                    continue
                if policy == "breach":
                    party = [p for p in sorties.parties(lines, seat, until, False)
                             if p["at_ms"] <= start <= p["at_ms"]+p["duration_ms"]]
                    if len(party) != 1:
                        raise ValueError(f"inactive party at {start} on {g.path}")
                    sets["parties"].append(identity | party[0])
                    for e in events:
                        if e["time"] != start:
                            break
                        trace = weapons.activity(lines, seat, e, min(until, start+600000))
                        sets["units"].append(identity | e | trace)
                    continue
                party = [p for p in sorties.parties(lines, seat, until, False) if p["at_ms"] >= start]
                lead = party[0] if party else None
                expected = events[0]["want" if g.arm == base else "sent"]
                if expected != (lead["sent"] if lead and lead["at_ms"] == start else 0):
                    raise ValueError(f"wrong first departure on {g.path}")
                if events[0]["unit"]:
                    prefix = f"EE-AI {start} p{seat} next next.print classic_lua party.sent "
                    roster = {int(i) for line in lines if line.startswith(prefix)
                              for i in audit.LOG.kv(line)["members"].split(",")}
                    # army.raid reports the requested count. G.add records distinct
                    # soldiers and party.sent reports that actual roster in chunks.
                    members = lead["members"] if expected else 0
                    if len(roster) != members or (events[0]["unit"] in roster) != (g.arm == base):
                        raise ValueError(f"wrong soldiers at {start} on {g.path}")
                sets["parties"].extend(identity | p for p in party)
                sets["starts"].append(identity | dict(start_ms=start, want=events[0]["want"],
                    delay_ms=lead["at_ms"]-start if lead else None, planned=expected, left=int(lead is not None))
                    | ({k: lead[k] for k in ("sent", "members", "hits", "lost", "killed", "citizens", "buildings",
                                             "killed_value", "lost_value", "duration_ms", "why")} if lead else {}))
    return sets


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("policy", choices=LABEL)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0])
    parser.add_argument("--reference", choices=("weapons", "standby"), default="weapons")
    args = parser.parse_args()
    result = measure(args.root, args.seeds, args.policy, args.offsets, args.reference)
    args.out.mkdir(exist_ok=True, parents=True)
    for name, rows in result.items():
        panel.write(args.out/(name+".csv"), rows, ["seed", "seat", "offset"])
    print(len(result["games"])//2, "pairs,", sum(r["trial_receipts"]>0 for r in result["games"])//2,
          "active,", sum(bool(r.get("order_ms")) for r in result["games"]), "changed")
