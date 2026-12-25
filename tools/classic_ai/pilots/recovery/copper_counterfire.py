"""Replay complete Classic games with a second change on top of a siege policy."""
import argparse
from collections import Counter
import csv
from pathlib import Path
from statistics import mean, median
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_escort as escort
import copper_confirm as confirm
import copper_winners as winners

play = escort.play
panel = confirm.panel
audit = panel.audit
BASELINES = {"home": (), "livegun": ("units.lua",), "keepaim": ("lib/groups.lua",),
             "scopepost": ("units.lua", "siege.lua"), "safeplant": ("units.lua", "siege.lua"),
             "catSight": ("units.lua", "siege.lua"), "wideStep": ("units.lua", "siege.lua"),
             "fieldPost": ("siege.lua",), "fieldShelter": ("siege.lua", "lib/groups.lua"),
             "holdLine": ("siege.lua", "lib/groups.lua"),
             "standoff": ("units.lua", "siege.lua", "lib/groups.lua"),
             "bothorders": ("units.lua", "siege.lua", "lib/groups.lua")}


def plan(lines, seat):
    """Eligibility comes only from the reference game. Do not select on the new orders."""
    targets = [v for v in play.volleys(lines) if v["seat"] == seat]
    return dict(contacts=len(targets), first_ms=targets[0]["ms"] if targets else None,
                guard_towers=sum(v["type"].startswith("b_guard_tower_") for v in targets))


def replacements(lines, seat, end):
    """Find a move after a matching attack selection at the same game time."""
    previous, found = set(), Counter()
    stamp = None
    for line in lines:
        if f" p{seat} next next.cmd " not in line:
            continue
        event = play.pressure.EVENT.match(line)
        ms = int(event[1])
        if ms >= end:
            break
        if stamp != ms:
            previous.clear()
            stamp = ms
        body = event[5]
        if not body.startswith(("attack ", "move ")):
            continue
        d = play.KV(body)
        if d["result"] != "ok":
            continue
        ids = (d["first"], d["ids"], int(d["n"]))
        if body.startswith("attack "):
            previous.add(ids)
        elif ids in previous:
            previous.remove(ids)
            found.update(events=1, members=ids[-1])
    return dict(attack_then_move=found["events"], moved_members=found["members"])


def first_move(lines, seat, original, start, end):
    """Follow only the first named member in a changed move, in either game."""
    out = dict(member=None, selected=None, lead_move=0, lead_attack=0, lead_target=None,
               lead_overwrite=0, follow_ms=0, first_hit=None, dealt=0, to_target=0, received=0, died=0)
    if not original or not original.startswith("move "):
        return out
    fields = play.KV(original)
    if fields["result"] != "ok" or start is None or end <= start:
        return out
    unit = fields["first"]
    stop = min(start+60_000, end)
    out.update(member=unit, selected=int(fields["n"]), follow_ms=stop-start)
    for line in lines:
        if " combat hit " not in line and " cp unit.death " not in line and " next next.cmd " not in line:
            continue
        e = play.pressure.EVENT.match(line)
        if not e or int(e[1]) < start:
            continue
        ms, player = int(e[1]), int(e[2])
        if ms >= stop:
            break
        if unit not in line:
            continue
        body = e[5].partition(" |")[0]
        d = play.KV(body)
        if ms == start:
            if (player == seat and e[4] == "next.cmd" and body.startswith(("move ", "attack "))
                    and d["result"] == "ok" and d["first"] == unit):
                if body.startswith("attack "):
                    out["lead_attack"] += 1
                    out["lead_target"] = d["a"]
                else:
                    out["lead_move"] += 1
                    if out["lead_target"] is not None:
                        out["lead_overwrite"] += 1
        elif e[4] == "hit":
            if player == seat and d["source"] == unit and int(d["owner"]) == 3-seat:
                if out["first_hit"] is None:
                    out["first_hit"] = ms-start
                out["dealt"] += int(d["hp"])
                if out["lead_target"] == d["victim"]:
                    out["to_target"] += int(d["hp"])
            elif player == 3-seat and d["victim"] == unit and int(d["owner"]) == seat:
                out["received"] += int(d["hp"])
        elif player == seat and e[4] == "unit.death" and d["id"] == unit:
            out["died"] = 1
    return out


def combat(lines, seat, end):
    volleys = [v for v in play.volleys(lines, before=end) if v["seat"] == seat]
    targeted = {v["target"] for v in volleys if v["hits"] and v["type"].startswith("b_guard_tower_")}
    guns = {str(v["gun"]) for v in volleys}
    losses = [v for v in play.gun_losses(lines) if v["seat"] == seat and v["loss_ms"] < end]
    stats = Counter()
    for _, who, verb, body, d in escort.events(lines, end):
        if who == seat:
            if verb == "next.print" and body.startswith("fort.withdraw "):
                stats.update(withdrawals=1, withdrawn=int(d["n"]))
            if (verb in ("unit.death", "next.death") and d["unit"] != "pathpoint"
                    and d["killer"].startswith(f"{3-seat}:b_guard_tower_")):
                stats.update(fallen=1, fallen_workers=d["unit"] in play.pressure.CITIZENS)
        elif (who == 3-seat and verb == "building.lost" and d["last_owner"] == str(seat)
              and d["built"] == "1" and d["unit"].startswith("b_guard_tower_")):
            stats.update(towers_taken=1, attacked_taken=d["id"] in targeted, last_by_gun=d["last"] in guns)
    out = dict(salvos=len(volleys), guns_dead=len(losses), towers_hit=len(targeted),
               gun_on_tower=sum(v["damage"] for v in volleys if v["type"].startswith("b_guard_tower_")),
               gun_received=sum(v["received"] for v in volleys),
               passages=sum(v["passage_ms"] is not None for v in volleys))
    for k in ("withdrawals", "withdrawn", "fallen", "fallen_workers", "towers_taken", "attacked_taken", "last_by_gun"):
        # A single update may leave a bool in a Counter. Keep CSV counts numeric.
        out[k] = int(stats[k])
    return out | replacements(lines, seat, end)


def cases(reader):
    seen = set()
    for r in reader:
        key = tuple(int(r[k]) for k in ("seed", "seat", "offset"))
        if key in seen or key[1] not in (1, 2) or key[2] not in confirm.OFFSETS:
            raise ValueError("duplicate or invalid comparison")
        seen.add(key)
        yield key
    if not seen:
        raise ValueError("no comparisons")


def recent(run, row, lines):
    """Measure metal delivered during the last ten shared minutes, including drop bonuses."""
    series, seat = run.game[2], run.seat
    end, = (i for i, snap in series[seat].items() if snap["ms"] == row["sample_ms"])
    if end < 20:
        return dict(recent_metal=None, enemy_recent_metal=None, metal_gap=None)
    a, b = (series[k][end-20] for k in (seat, 3-seat))
    if a["ms"] != b["ms"] or abs(row["sample_ms"]-a["ms"]-600000) >= 1000:
        raise ValueError("unmatched metal window")
    past = audit.territory.deliveries(lines, seat, a["ms"], dict(
        gathered=a["gathered"], enemy_gathered=b["gathered"], net_advantage=0))
    totals = {}
    for prefix in ("", "enemy_"):
        totals[prefix+"recent_metal"] = sum(row[prefix+k]-past[prefix+k]
                                            for k in ("deposited_gold", "deposited_iron"))
    totals["metal_gap"] = totals["recent_metal"] - totals["enemy_recent_metal"]
    return totals


def opening_rows(runs):
    """A change to group orders can affect the game before anyone reaches Copper."""
    base, trial = runs
    end = min(max(g.game[2][g.seat]) for g in runs)
    rows = [audit.position(g, end) | audit.compare(g, base, earliest=0) for g in runs]
    if rows[0]["sample_ms"] != rows[1]["sample_ms"]:
        raise ValueError("unmatched game clocks")
    first = rows[1]["order_ms"]
    if first is not None and any(rows[1][k] is not None and rows[1][k] < first
                                 for k in ("tick_ms", "opponent_ms")):
        raise ValueError("simulation changed before the first group order")
    return rows


def check_reference(original, anchor, pilot):
    """Ensure the pilot actually keeps every private module already in the baseline."""
    for name in original:
        file = "trial_groups.lua" if name == "lib/groups.lua" else name
        if anchor[file] != pilot[file]:
            raise ValueError(f"reference module changed: {name}")


def policies(baseline, trial, modules, offset, from_start, replace_siege):
    original = BASELINES[baseline]
    if replace_siege:
        # An escort policy can add a private group controller at
        # the same time as it replaces an existing siege policy.
        extra = tuple(modules[1:])
        if (baseline == trial or "siege.lua" not in original or not modules or modules[0] != "siege.lua"
                or extra not in ((), ("lib/groups.lua",)) or set(extra) & set(original) or from_start):
            raise ValueError("only replace an existing siege module after Copper")
        return original, original + extra
    if trial == baseline or set(modules) & set(original) or len(set(modules)) != len(modules):
        raise ValueError("expected a separate treatment on top of the reference policy")
    if from_start and (offset or set(modules) - {"siege.lua"} != {"lib/groups.lua"}):
        raise ValueError("only test general group orders from the opening")
    return original, original + tuple(modules)


def compare(root, seed, seat, offset, trial, baseline, modules, seen, require_contact, from_start=False,
            replace_siege=False):
    original, changed = policies(baseline, trial, modules, offset, from_start, replace_siege)
    runs = [audit.load(root, seed, arm, files, offset, seen, keep_openings=True, from_start=from_start)
            for arm, files in ((baseline, original), (trial, changed))]
    if any(g.seat != seat or g.seconds != 9000 for g in runs):
        raise ValueError("wrong seat or game duration")
    logs = [list(audit.LOG.path_lines(g.path/"game.log")) for g in runs]
    activity = plan(logs[0], seat)
    if require_contact and not activity["contacts"]:
        raise ValueError("selected a game without a reference volley")
    rows = opening_rows(runs) if from_start else list(audit.score(runs, versus=baseline))
    if rows[1].get("order_ms") is None:
        audit.check_replay(runs[1], runs[0].path)
    anchor, pilot = [audit.verified_modules(g.path/"scripts", seat) for g in runs]
    if "lib/groups.lua" in modules:
        anchor = audit.private_reference(runs[0].path/"scripts"/audit.bank.duel.ENGINES[seat-1], anchor)
    if replace_siege:
        if anchor["siege.lua"] == pilot["siege.lua"]:
            raise ValueError("the siege module did not change")
        original = tuple(name for name in original if name != "siege.lua")
    check_reference(original, anchor, pilot)
    prices = escort.exchange.prices()
    ships = confirm.battles.classes(escort.exchange.TREE.with_name("dbobjects.csv"))
    for run, row, lines in zip(runs, rows, logs, strict=True):
        losses = confirm.military(lines, row, prices, ships)
        # If neither player reached Copper the scorer supplies a
        # replay-checked position without order difference fields.
        lead = first_move(lines, seat, rows[1].get("original"), rows[1].get("order_ms"), row["sample_ms"])
        yield row | activity | losses | recent(run, row, lines) | combat(lines, seat, row["sample_ms"]) | lead


def map_effects(rows, baseline, trial, metrics):
    """Each map votes once after averaging the same draws in both seats."""
    games, layout = {}, {}
    for r in rows:
        n, s, i = (int(r[key]) for key in ("seed", "seat", "offset"))
        key = (n, s, i, r["policy"])
        if key in games or s not in (1, 2) or i < 0 or r["policy"] not in (baseline, trial):
            raise ValueError(f"unexpected game {key}")
        games[key] = r
        layout.setdefault(n, set()).add((s, i))
    draws = {i for pairs in layout.values() for s, i in pairs}
    expected = {(s, i) for s in (1, 2) for i in draws}
    if (len(layout) < 2 or 0 not in draws or any(pairs != expected for pairs in layout.values())
            or len(games) != 2 * len(expected) * len(layout)):
        raise ValueError("need a complete set of matched games in both seats for every map")
    pairs = [(games[n, s, i, baseline], games[n, s, i, trial])
             for n in sorted(layout) for s, i in sorted(expected)]
    if any(a["sample_ms"] != b["sample_ms"] for a, b in pairs):
        raise ValueError("unequal clocks")
    for metric in metrics:
        totals = [sum(int(pair[j][metric]) for pair in pairs) for j in (0, 1)]
        changes = [int(b[metric]) - int(a[metric]) for a, b in pairs]
        size = len(expected)
        maps = [mean(changes[k:k+size]) for k in range(0, len(pairs), size)]
        dropped = [(sum(maps) - v) / (len(maps) - 1) for v in maps]
        yield dict(metric=metric, pairs=len(pairs), maps=len(maps), base=totals[0], trial=totals[1],
                   average=round(mean(maps), 3), median_pair=round(median(changes), 3),
                   median_map=round(median(maps), 3), min_without_one=round(min(dropped), 3),
                   max_without_one=round(max(dropped), 3), higher=sum(v > 0 for v in maps),
                   lower=sum(v < 0 for v in maps))


def finishes(rows, banks, longer, *, all_caps=False):
    """Resolve one-sided limits or all unfinished games, requiring a verified replay in each case."""
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        if a["policy"] == b["policy"] or any(a[k] != b[k] for k in ("seat", "seed", "offset", "sample_ms")):
            raise ValueError("unmatched finish")
        if not all_caps and a["result"] == b["result"]:
            continue
        for row in (a, b):
            if row["result"] != "cap":
                continue
            seat = int(row["seat"])
            run = SimpleNamespace(arm=row["policy"], seed=int(row["seed"]), seat=seat,
                                  path=panel.folder_for(banks[0], row, banks[1]))
            yield dict(seed=run.seed, seat=seat, offset=row["offset"], policy=run.arm,
                       **winners.checked_finish(run, longer[seat-1]))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path, nargs=2, help="first and second seat banks containing both policies")
    p.add_argument("pairs", type=Path, help="CSV with seed, seat, offset")
    p.add_argument("output", type=Path)
    p.add_argument("--trial", required=True)
    p.add_argument("--baseline", choices=tuple(BASELINES), default="livegun")
    p.add_argument("--modules", nargs="+", choices=("siege.lua", "army.lua", "units.lua", "lib/groups.lua"), required=True)
    p.add_argument("--require-contact", action="store_true")
    p.add_argument("--from-start", action="store_true", help="test a groups change from Prehistoric at zero extra draws")
    p.add_argument("--replace-siege", action="store_true", help="replace siege.lua, optionally adding lib/groups.lua")
    p.add_argument("--effects", type=Path, help="summarize a balanced set of both seats by map")
    p.add_argument("--longer", nargs=2, type=Path, help="seat banks at 300 minutes for one-sided time limits")
    p.add_argument("--all-caps", action="store_true", help="also verify continuations of mutual time limits")
    a = p.parse_args()
    if a.all_caps and not a.longer:
        p.error("--all-caps needs --longer")
    seen = {1:{}, 2:{}}
    with a.pairs.open(newline="") as source:
        rows = [r for n, s, i in cases(csv.DictReader(source))
                for r in compare(a.root[s-1], n, s, i, a.trial, a.baseline, a.modules, seen[s],
                                 a.require_contact, a.from_start, a.replace_siege)]
    panel.write(a.output, rows)
    if a.longer:
        later = list(finishes(rows, a.root, a.longer, all_caps=a.all_caps))
        panel.write(a.output.with_suffix(".finishes.csv"), later,
                    ["seed", "seat", "offset", "policy", "final_result", "final_ms",
                     "verified_events", "verified_ticks"])
    if a.effects:
        metrics = ("attack_then_move", "moved_members", "withdrawals", "withdrawn", "fallen", "fallen_workers",
                   "gun_on_tower", "towers_taken", "last_by_gun", "guns_dead", "workers", "army",
                   "land_combat_deaths", "enemy_land_combat_deaths", "military_exchange", "metal_gap",
                   "deposit_net_advantage")
        panel.write(a.effects, list(map_effects(rows, a.baseline, a.trial, metrics)))
    print(len(rows)//2, "verified pairs")


if __name__ == "__main__":
    main()
