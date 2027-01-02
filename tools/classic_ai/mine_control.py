"""Measure metal vacancies and changes of crew at known deposits in Classic games."""

import argparse
from bisect import bisect_right
import csv
import math
import sys
from collections import defaultdict
from itertools import groupby
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_deliveries
import supply
import tower_history

# The game reports jobs about every 30 seconds. Require positive
# observations from both players. A missing patch has unknown staffing.
GAP = 45_000
STABLE = 90_000
RECENT = 20 * 60_000
FIELDS = ("kind", "patch", "x", "y", "previous", "current", "previous_ms",
          "start_ms", "confirmed_ms", "workers", "remaining")
ACCESS = ("ms", "kind", "sample_ms", "epoch", "stock", "wood_stock", "cutters",
          "orders", "wanted", "reported", "omitted", "vacancies", "open", "enemy",
          "enemy_sites", "rival_crew", "rival_unknown")


def control(series, players):
    """Require observations spanning the change on both players' clocks."""
    latest = {}
    holding = {}
    replacing = {}
    incumbent = last = None
    for ms, reports in groupby(sorted(series), key=lambda r: r[0]):
        now = {p: n for _, p, n in reports}
        for p, n in now.items():
            if p in latest and ms - latest[p][0] > GAP:
                holding.pop(p, None)
                replacing.clear()
            latest[p] = ms, n
            if n < 3:
                holding.pop(p, None)
            else:
                holding.setdefault(p, ms)
        live = {p: n for p, (at, n) in latest.items() if ms - at <= GAP}
        working = [p for p, n in live.items() if n >= 3]
        if len(working) != 1:
            replacing.clear()
            continue
        player = working[0]
        other = players[1] if player == players[0] else players[0]
        replacing.pop(other, None)
        peer = live.get(other)
        if peer is None or peer > 1:
            replacing.clear()
        else:
            replacing.setdefault(player, ms)
        staffed_ms = latest[player][0]
        if staffed_ms - holding[player] < STABLE:
            continue
        if incumbent is None or incumbent == player:
            incumbent, last = player, staffed_ms
        elif player in replacing and min(staffed_ms, latest[other][0]) - replacing[player] >= STABLE:
            # Either player's report can close the window. Never extend
            # one player's last observation to the end of the other's.
            start = replacing[player]
            if last < start <= last + RECENT:
                yield dict(previous=incumbent, current=player, previous_ms=last,
                           start_ms=start, confirmed_ms=ms, workers=live[player], remaining=peer)
            incumbent, last = player, staffed_ms


def switches(lines, players=(1, 2), stop=None):
    """Read one duel once. Keep only supply reports needed by this comparison."""
    if len(players) != 2 or players[0] == players[1]:
        raise ValueError("provide two different seats")
    logs = [line for line in lines if "supply.mines " in line]
    sites = defaultdict(list)
    for p in players:
        count = 0
        for v in supply.mines(supply.records(logs, p, stop=stop)):
            if v["kind"] in ("gold", "iron"):
                key = v["kind"], v["patch"], v["x"], v["y"]
                sites[key].append((v["ms"], p, v["workers"]))
                count += 1
        if not count:
            raise ValueError(f"no metal site reports for player {p}")
    rows = []
    for (kind, patch, x, y), series in sorted(sites.items()):
        for change in control(series, players):
            rows.append(dict(kind=kind, patch=patch, x=x, y=y, **change))
    return sorted(rows, key=lambda v: v["confirmed_ms"])


def access(lines, players=(1, 2), stop=None):
    """Explain each metal report from the first seat. The rival can be human."""
    if len(players) != 2 or players[0] == players[1]:
        raise ValueError("provide two different seats")
    player, rival = players
    logs = [line for line in lines if "supply.mines " in line or " sample " in line]
    other = defaultdict(list)
    for site in supply.mines(supply.records(logs, rival, stop=stop)):
        key = site["kind"], site["patch"], site["x"], site["y"]
        other[key].append((site["ms"], site["workers"]))

    # Use the last sample at or before this report. A future sample
    # could already include a purchase made after the staffing decision.
    sample = None
    rows = []
    for ms, event, data in supply.records(logs, player, stop=stop):
        if event == "sample":
            sample = ms, data
            continue
        if event != "supply.mines" or data["kind"] not in ("gold", "iron"):
            continue
        kind = data["kind"]
        sites = list(supply.mines([(ms, event, data)]))
        row = dict.fromkeys(ACCESS)
        row.update(ms=ms, kind=kind, wanted=int(data["want"]), reported=len(sites),
                   omitted=int(data.get("omitted", 0)), vacancies=0, open=0, enemy=0,
                   enemy_sites=0, rival_crew=0, rival_unknown=0)
        if sites:
            row["orders"] = sites[0]["orders"]
        elif "orders" in data:
            row["orders"] = int(data["orders"])
        if sample and 0 <= ms - sample[0] <= 2 * supply.SAMPLE_MS:
            at, s = sample
            stocks = dict(zip(supply.RESOURCES, map(int, s["stock"].split("/")), strict=True))
            row.update(sample_ms=at, epoch=int(s["epoch"]), stock=stocks[kind],
                       wood_stock=stocks["wood"], cutters=int(s["gather"].split("/")[1]))
        for site in sites:
            free = site["limit"] - site["workers"]
            if free <= 0 or site["status"] in ("empty", "full"):
                continue
            row["vacancies"] += free
            if site["status"] == "open":
                row["open"] += free
            if site["status"] != "enemy":
                continue
            row["enemy"] += free
            row["enemy_sites"] += 1
            series = other.get((kind, site["patch"], site["x"], site["y"]), ())
            i = bisect_right(series, ms, key=lambda entry: entry[0]) - 1
            if i < 0 or ms - series[i][0] > GAP:
                row["rival_unknown"] += 1
            elif series[i][1] >= 3:
                row["rival_crew"] += 1
        rows.append(row)
    if not rows:
        raise ValueError(f"no metal site reports for player {player}")
    return rows


CLAIMS = ("kind", "patch", "x", "y", "player", "distance", "rival_distance", "reported_ms",
          "ordered_ms", "first_ms", "repeat_ms", "workers", "loads", "credited", "later_credited")


def claims(lines, players=(1, 2), stop=None):
    """Attribute orders and loads before the cutoff, even if a patch is named later.

    The first supply record gives the town origin. A patch may have
    been visible to a scout long before the first report that names it.
    A worker's first load may have come from a previous job. Keep it
    separate from subsequent deliveries to the same assignment.
    """
    if len(players) != 2 or players[0] == players[1]:
        raise ValueError("provide two different seats")
    sites, origins, reports = {}, {}, {}
    commands, supply_lines = [], []
    for line in lines:
        if "supply.mines " in line:
            supply_lines.append(line)
        elif "next.members " in line or "next.cmd " in line or " - deposit " in line:
            commands.append(line)
    for p in players:
        events = list(supply.records(supply_lines, p))
        for _, event, data in events:
            if event == "supply.mines":
                origins[p] = tuple(map(int, data["from"].split(",")))
                break
        if p not in origins:
            raise ValueError(f"no town origin for player {p}")
        for site in supply.mines(events):
            if site["kind"] not in ("gold", "iron"):
                continue
            patch = site["patch"]
            point = site["kind"], site["x"], site["y"]
            if sites.setdefault(patch, point) != point:
                raise ValueError(f"conflicting reports for deposit {patch}")
            reports.setdefault((p, patch), site["ms"])

    result = []
    for p, rival in (players, players[::-1]):
        mines, traced = mine_deliveries.read(commands, p, through_ms=stop, known=sites)
        for patch, mine in sorted(mines.items()):
            totals = mine.totals(traced=traced)
            point = mine.x, mine.y
            result.append(dict(kind=mine.kind, patch=patch, x=mine.x, y=mine.y, player=p,
                               distance=math.dist(point, origins[p]), rival_distance=math.dist(point, origins[rival]),
                               reported_ms=reports.get((p, patch)), ordered_ms=mine.orders[0][0] if mine.orders else None,
                               first_ms=totals.get("first_ms"),
                               repeat_ms=next((ms for ms, _, _, repeat in mine.drops if repeat), None),
                               workers=totals.get("workers_delivering"), loads=totals.get("loads"),
                               credited=totals.get("credited"), later_credited=totals.get("later_credited")))
    return result


POSTS = tower_history.FIELDS + ("collector", "first_repeat_ms", "last_repeat_ms",
                               "before", "during", "after")


def posts(lines, players=(1, 2), stop=None):
    """Repeat deliveries at each claimed mine while its tower stood.

    Each tower gets its own window. Rebuilds or overlapping claims at
    the same patch must not be summed. Keep the miner's previous load
    out of the total even if it happens to arrive after construction.
    """
    if len(players) != 2 or players[0] == players[1]:
        raise ValueError("provide two different seats")
    history, commands = [], []
    for line in lines:
        if "tower." in line or "combat hit " in line or "cp building.lost " in line:
            history.append(line)
        elif any(word in line for word in ("supply.mines ", "next.members ", "next.cmd ", " - deposit ")):
            commands.append(line)
    orders = [row for row in tower_history.towers(history, through_ms=stop)
              if row["player"] in players and row["order"] == "claim" and row["kind"] in ("gold", "iron")]
    sites = {}
    for post in orders:
        if post["mine"] is None or post["patch_xy"] is None:
            raise ValueError(f"incomplete claim for tower {post['foundation']}")
        patch = int(post["mine"])
        x, y = map(int, post["patch_xy"].split(","))
        point = post["kind"], x, y
        if sites.setdefault(patch, point) != point:
            raise ValueError(f"conflicting claims for deposit {patch}")
    if not orders:
        return []
    records = {p: mine_deliveries.read(commands, p, through_ms=stop, known=sites) for p in players}
    rows = []
    for post in orders:
        start, end = post["built_ms"], post["lost_ms"]
        for collector, (mines, traced) in records.items():
            row = dict(post, collector=collector, first_repeat_ms=None, last_repeat_ms=None,
                       before=None, during=None, after=None)
            rows.append(row)
            if not traced or start is None:
                continue
            row.update(before=0, during=0, after=0)
            for ms, _, amount, repeat in mines[int(post["mine"])].drops:
                if not repeat:
                    continue
                if ms < start:
                    row["before"] += amount
                elif end is not None and ms > end:
                    row["after"] += amount
                else:
                    row["during"] += amount
                    if row["first_repeat_ms"] is None:
                        row["first_repeat_ms"] = ms
                    row["last_repeat_ms"] = ms
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--players", type=int, nargs=2, default=(1, 2))
    parser.add_argument("--through-ms", type=int)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--access", action="store_true",
                      help="show vacancies, enemy influence and rival staffing from the first seat")
    mode.add_argument("--claims", action="store_true",
                      help="compare first orders and metal deliveries. Later reports can identify early jobs")
    mode.add_argument("--posts", action="store_true",
                      help="split repeat deliveries before, during and after each completed mine tower")
    args = parser.parse_args()
    read, fields = (access, ACCESS) if args.access else (switches, FIELDS)
    if args.claims:
        read, fields = claims, CLAIMS
    if args.posts:
        read, fields = posts, POSTS
    try:
        rows = read(supply.game_log.path_lines(args.log), args.players, args.through_ms)
    except ValueError as err:
        parser.error(str(err))
    out = csv.DictWriter(sys.stdout, fieldnames=fields)
    out.writeheader()
    out.writerows(rows)


if __name__ == "__main__":
    main()
