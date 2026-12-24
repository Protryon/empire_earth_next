"""How much did each army lose to towers it attacked, removed or left alone?"""
import argparse
from bisect import bisect_left, bisect_right
from collections import Counter, defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_battle_losses as battles
import copper_structures as structures

panel = battles.panel
exchange = battles.exchange
PAST, FUTURE = 30_000, 120_000
ATTACKS = ("same", "other", "earlier", "none")
OUTCOMES = ("fell", "hit", "untouched", "short", "removed", "unknown")
KEYS = ("seed", "seat", "offset", "policy", "sample_ms")
CREDITS = ("military", "citizens", "buildings")


def credit(body, fields, seat, prices):
    """Only the actual finishing hit can earn credit, excluding support and unfinished buildings."""
    if body.startswith("cp building.lost "):
        if (int(fields["last_owner"]) == 3-seat and int(fields["built"]) == 1
                and int(fields["cls"]) in structures.BANK.building_classes()
                and structures.kind(fields["unit"]) != "barrier"):
            return "buildings", 1
    elif fields["killer"].startswith(f"{3-seat}:"):
        if body.startswith("next next.death "):
            if fields["unit"] == "citizen" and not panel.audit.LOG.off_map_citizen(body):
                return "citizens", 1
        else:
            prices_paid = Counter()
            exchange.charge(prices_paid, fields["unit"], prices)
            if prices_paid["military"]:
                return "military", prices_paid["military"]
    return None


def scan(lines, limit, prices):
    """Build per-player histories from actual HP reductions and building removals."""
    outgoing, incoming = defaultdict(list), defaultdict(list)
    removed, victims = {}, []
    last_hit, kills = {}, defaultdict(list)
    for line in lines:
        if not any(tag in line for tag in (" combat hit ", " cp building.lost ", ".death unit=")):
            continue
        event = panel.audit.bank.TRACE.match(line)
        if not event or int(event[1]) > limit:
            continue
        ms, seat, body = int(event[1]), int(event[2]), event[3]
        if seat not in (1, 2):
            continue
        fields = panel.audit.LOG.kv(body.split(" | ", 1)[0])
        if body.startswith("combat hit "):
            target = int(fields["owner"])
            source, unit = int(fields["source"]), int(fields["victim"])
            if target != 3-seat or int(fields["hp"]) <= 0:
                continue
            if source > 0:
                outgoing[seat, source].append((ms, unit))
            if unit > 0:
                incoming[target, unit].append(ms)
                last_hit[target, unit] = ms, source
            continue
        if not body.startswith(("cp building.lost ", "cp unit.death ", "next next.death ")):
            continue
        key = seat, int(fields["id"])
        hit = last_hit.pop(key, None)
        if hit and hit[0] == ms and hit[1] > 0 and int(fields.get("last", hit[1])) == hit[1]:
            if earned := credit(body, fields, seat, prices):
                kills[3-seat, hit[1]].append((ms, *earned))
        if body.startswith("cp building.lost "):
            if key[1] <= 0:
                continue
            if key in removed:
                raise ValueError(f"duplicate building removal {key}")
            removed[key] = ms, int(fields["last_owner"]), int(fields["built"])
        elif body.startswith("cp unit.death "):
            owner, name, cause = fields["killer"].split(":")
            if cause != "t" or int(owner) != 3-seat:
                continue
            cost = Counter()
            exchange.charge(cost, fields["unit"], prices)
            if cost["military"]:
                victims.append((ms, seat, int(fields["id"]), fields["unit"], cost["military"],
                                int(fields.get("last", 0)), name))
    for events in (*outgoing.values(), *incoming.values()):
        events.sort()
    return victims, outgoing, incoming, removed, kills


def fights(lines, limit, prices):
    victims, outgoing, incoming, removed, kills = scan(lines, limit, prices)
    seen = set()
    for ms, seat, unit, name, cost, tower, kind in victims:
        victim, target = (seat, unit), (3-seat, tower)
        if unit <= 0 or victim in seen:
            raise ValueError(f"missing or duplicate military victim {victim}")
        seen.add(victim)
        attacks = outgoing.get(victim, ())
        start = bisect_left(attacks, (ms-PAST,))
        end = bisect_left(attacks, (ms+1,))
        if tower > 0 and any(other == tower for _, other in attacks[start:end]):
            attack = "same"
        elif end > start:
            attack = "other"
        else:
            attack = "earlier" if end else "none"

        when, killer, built = removed.get(target, (None, None, None))
        hits = incoming.get(target, ())
        if tower <= 0:
            outcome = "unknown"
        elif when is not None and when < ms:
            outcome = "removed"
        elif ms+FUTURE > limit:
            outcome = "short"
        elif when is not None and when <= ms+FUTURE:
            outcome = "fell" if killer == seat and built == 1 else "removed"
        elif bisect_left(hits, ms-PAST) < bisect_right(hits, ms+FUTURE):
            outcome = "hit"
        else:
            outcome = "untouched"
        earned = Counter()
        for at, group, value in kills.get(victim, ()):
            if ms-PAST <= at <= ms:
                earned[group] += value
        yield dict(owner=seat, ms=ms, unit_id=unit, unit=name, cost=cost, tower=tower,
                   tower_type=kind, attack=attack, outcome=outcome, removal_ms=when,
                   **{c: earned[c] for c in CREDITS})


def totals(rows, expected):
    """The four damage classes and the six tower outcomes each allocate the full cost."""
    cells = Counter()
    for r in rows:
        cells[r["attack"], r["outcome"]] += r["cost"]
    by_attack = {a: sum(cells[a, b] for b in OUTCOMES) for a in ATTACKS}
    by_fate = {b: sum(cells[a, b] for a in ATTACKS) for b in OUTCOMES}
    if sum(by_attack.values()) != expected or sum(by_fate.values()) != expected:
        raise ValueError("tower ledger and military losses disagree")
    return dict(units=len(rows), cost=expected, firing=len({r["tower"] for r in rows if r["tower"] > 0}),
                fallen=len({r["tower"] for r in rows if r["outcome"] == "fell"}),
                **by_attack, **by_fate,
                **{f"{a}_{b}": cells[a, b] for a in ATTACKS for b in OUTCOMES},
                **{c: sum(r[c] for r in rows) for c in CREDITS},
                **{"untouched_"+c: sum(r[c] for r in rows if r["outcome"] == "untouched") for c in CREDITS})


def analyze(root, games, other=None):
    prices = exchange.prices()
    seen = set()
    for game in games:
        who = {k: game[k] for k in KEYS}
        key = tuple(who[k] for k in KEYS[:-1])
        if key in seen:
            raise ValueError(f"duplicate game {key}")
        seen.add(key)
        folder = panel.folder_for(root, game, other)
        rows = list(fights(panel.audit.LOG.path_lines(folder/"game.log"), int(game["sample_ms"]), prices))
        seat = int(game["seat"])
        for owner, prefix in ((seat, ""), (3-seat, "enemy_")):
            losses = [r for r in rows if r["owner"] == owner]
            ledger = totals(losses, int(game[prefix+"military_to_tower"]))
            target = "enemy_" if owner == seat else ""
            for c, limit in zip(CREDITS, ("military_cost", "land_combat_deaths", "completed_non_barriers"), strict=True):
                if ledger[c] > int(game[target+limit]):
                    raise ValueError(f"too many {c} credited to seat {owner} in {folder}")
            yield who | dict(side=prefix.rstrip("_") or "own") | ledger


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("games", type=Path, nargs="+")
    parser.add_argument("--second", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    games = panel.stats.read(args.games)
    panel.write(args.out, list(analyze(args.root, games, args.second)))
