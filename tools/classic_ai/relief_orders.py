"""Count paid emergency recruits and the fighting around their purchase in a duel."""

import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange
import production_bursts as production
from production_bursts import game_log

YARDS = {"b_barracks", "b_stable", "b_archery_range", "b_siege_factory"}
FIELDS = ("paid", "listed", "hires", "override", "urgent", "earmark",
          "lost", "yards", "barracks", "dead", "military", "citizens")


def events(lines, catalog, prices, start, stop):
    """Pair each relief decision with a successful train receipt on the same tick."""
    tickets = Counter()
    for line, deleted in game_log.with_deletions(lines):
        if deleted or not line.startswith(("EE-AI ", "EE-GAME ")):
            continue
        if not any(k in line for k in (".death unit=", "building.lost ", " relief.train ", "next.cmd train ")):
            continue
        parts = line.split(None, 3)
        if len(parts) != 4 or parts[2] not in ("p1", "p2"):
            continue
        seat, ms = int(parts[2][1:]), int(parts[1])
        if not start <= ms <= stop:
            continue
        body = parts[3].partition(" |")[0].strip().removeprefix("next next.print classic_lua ")
        a = dict(item.split("=", 1) for item in body.split() if "=" in item)
        if body.startswith("next next.cmd train ") and a.get("result") == "ok":
            tech = catalog[int(a["a"])]
            name, n = tech["mUnitClass"], int(a["n"])
            if n <= 0:
                raise ValueError(f"empty train receipt at {ms}")
            tickets[ms, seat, name] += n
            if tech["parents[0]"] in YARDS:
                yield ms, seat, dict(paid=n, listed=prices[name] * n)
            elif name in ("citizen", "female_citizen"):
                yield ms, seat, dict(hires=n)
        elif body.startswith("relief.train "):
            key = ms, seat, a["class"]
            if tickets[key] < 1:
                raise ValueError(f"missing train receipt for {key}")
            tickets[key] -= 1
            yield ms, seat, dict(override=1, urgent=int(a["slow"] == "defeat"), earmark=int(a["cost"]))
        elif body.startswith("cp building.lost ") and a.get("built") == "1" and a.get("last_owner") == str(3-seat):
            name = a["unit"]
            yield ms, seat, dict(lost=1, yards=int(name in YARDS), barracks=int(name == "b_barracks"))
        elif match := exchange.DEATH.match(body):
            name = match[1]
            if name in ("citizen", "female_citizen"):
                if not game_log.off_map_citizen(line) and a.get("killer", "").startswith(f"{3-seat}:"):
                    yield ms, seat, dict(citizens=1)
                continue
            cost = Counter()
            exchange.charge(cost, name, prices)
            if cost["military"]:
                yield ms, seat, dict(dead=1, military=cost["military"])


def windows(lines, seat, start, end, *, catalog=None, prices=None):
    """Use the same start and shared sample time in both replays. Include both endpoints."""
    if start < 0 or end < start or seat not in (1, 2):
        raise ValueError("invalid duel seat or time range")
    if catalog is None:
        catalog = production.catalog()
    if prices is None:
        prices = exchange.prices()
    entries = list(events(lines, catalog, prices, start, end))
    for minutes in (2, 5, 10, 20, 40, "end"):
        stop = start + minutes * 60_000 if minutes != "end" else end
        if stop > end:
            continue
        counts = {1: Counter(), 2: Counter()}
        for ms, who, values in entries:
            if ms <= stop:
                counts[who].update(values)
        row = dict(seat=seat, minutes=minutes, start=start, stop=stop)
        for prefix, who in (("", seat), ("enemy_", 3-seat)):
            row.update((prefix + k, counts[who][k]) for k in FIELDS)
        row["exchange"] = row["enemy_military"] - row["military"]
        yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path)
    parser.add_argument("--seat", type=int, required=True, choices=(1, 2))
    parser.add_argument("--change-ms", type=int, required=True, help="first changed order")
    parser.add_argument("--through-ms", type=int, required=True, help="last common sample")
    a = parser.parse_args()
    writer = None
    for label in ("previous", "current"):
        lines = game_log.path_lines(getattr(a, label))
        for row in windows(lines, a.seat, a.change_ms, a.through_ms):
            if writer is None:
                writer = csv.DictWriter(sys.stdout, ["policy", *row])
                writer.writeheader()
            writer.writerow(dict(policy=label, **row))


if __name__ == "__main__":
    main()
