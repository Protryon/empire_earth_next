"""Replay complete Classic games with a second change on top of a siege policy."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_escort as escort
import copper_confirm as confirm

play = escort.play
panel = confirm.panel
audit = panel.audit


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
        out[k] = stats[k]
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


def compare(root, seed, seat, offset, trial, baseline, modules, seen, require_contact, from_start=False):
    original = ("units.lua",) if baseline == "livegun" else ()
    if trial == baseline or set(modules) & set(original):
        raise ValueError("expected a separate treatment on top of the reference policy")
    if from_start and (baseline != "home" or tuple(modules) != ("lib/groups.lua",)):
        raise ValueError("only test general group orders from the opening")
    runs = [audit.load(root, seed, arm, files, offset, seen, keep_openings=True, from_start=from_start)
            for arm, files in ((baseline, original), (trial, original + tuple(modules)))]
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
    if baseline == "livegun" and anchor["units.lua"] != pilot["units.lua"]:
        raise ValueError("purchase policy changed")
    prices = escort.exchange.prices()
    ships = confirm.battles.classes(escort.exchange.TREE.with_name("dbobjects.csv"))
    for run, row, lines in zip(runs, rows, logs, strict=True):
        losses = confirm.military(lines, row, prices, ships)
        yield row | activity | losses | recent(run, row, lines) | combat(lines, seat, row["sample_ms"])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path, nargs=2, help="first and second seat banks containing both policies")
    p.add_argument("pairs", type=Path, help="CSV with seed, seat, offset")
    p.add_argument("output", type=Path)
    p.add_argument("--trial", required=True)
    p.add_argument("--baseline", choices=("livegun", "home"), default="livegun")
    p.add_argument("--modules", nargs="+", choices=("siege.lua", "army.lua", "lib/groups.lua"), required=True)
    p.add_argument("--require-contact", action="store_true")
    p.add_argument("--from-start", action="store_true", help="test a groups change from Prehistoric at zero extra draws")
    a = p.parse_args()
    seen = {1:{}, 2:{}}
    with a.pairs.open(newline="") as source:
        rows = [r for n, s, i in cases(csv.DictReader(source))
                for r in compare(a.root[s-1], n, s, i, a.trial, a.baseline, a.modules, seen[s],
                                 a.require_contact, a.from_start)]
    panel.write(a.output, rows)
    print(len(rows)//2, "verified pairs")


if __name__ == "__main__":
    main()
