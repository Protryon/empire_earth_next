"""Track raid participants through a home recall, even after the party disbands."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import march_panel
import raid_parties as raid

WINDOW = 60_000
RADIUS = 12


class Response:
    def __init__(self, ms, alert, members):
        self.start = ms
        self.alert = alert
        self.ids = {key: key for key in members}
        self.strikers = set()
        self.first = None
        self.hits = Counter()
        self.losses = Counter(), Counter()

    def swap(self, old, new):
        if old in self.ids:
            self.ids[new] = self.ids.pop(old)

    def near(self, h):
        x, y = self.alert["site"]
        return (int(h["x"]) - x)**2 + (int(h["y"]) - y)**2 <= RADIUS**2

    def death(self, seat, player, h):
        # Count both sides' costs in this fight, even if the defenders
        # came from somewhere else. Restrict kills to the two combatants.
        if player not in (1, 2) or not h["killer"].startswith(f"{3 - player}:") or not self.near(h):
            return
        name = h["unit"]
        side = self.losses[0 if player == seat else 1]
        raid.exchange.charge(side, name, raid.prices())
        if name == "citizen":
            side["citizens"] += 1

    def hit(self, ms, seat, player, h):
        near = self.near(h)
        if player == seat and int(h["owner"]) not in (seat, 0):
            if h["source"] in self.ids:
                self.hits["anywhere"] += 1
                if near:
                    if self.first is None:
                        self.first = ms - self.start
                    self.hits["near"] += 1
                    self.strikers.add(self.ids[h["source"]])
            elif near:
                self.hits["others"] += 1
        elif near and int(h["owner"]) == seat and player > 0 and player != seat:
            self.hits["enemy"] += 1

    def fields(self, end):
        clear = self.alert.get("clear")
        return dict(alert_ms=self.alert["start"], alarm=self.alert["why"], site=self.alert["at"],
                    clear_delay_ms=clear - self.start if clear is not None else None,
                    watch_ms=min(end - self.start, WINDOW), first_near_ms=self.first,
                    near_strikers=len(self.strikers), near_hits=self.hits["near"],
                    all_hits=self.hits["anywhere"], other_hits=self.hits["others"],
                    enemy_hits=self.hits["enemy"],
                    near_citizens_lost=self.losses[0]["citizens"], near_enemy_citizens_lost=self.losses[1]["citizens"],
                    near_military_cost=self.losses[0]["military"], near_enemy_military_cost=self.losses[1]["military"])


def returns(lines, seat, end):
    """Use log order on the recall tick. Windows can overlap and cover different sites."""
    lines = list(lines)
    rows = list(raid.measure(lines, seat, end, participation=True))
    groups = {r["group"]: r for r in rows}
    if len(groups) != len(rows):
        raise ValueError("reused raid id")
    alert = None
    rosters, recalled = {}, {}
    windows = []
    for line in lines:
        event = raid.worker_orders.EVENT.match(line)
        if not event:
            continue
        ms, player, verb = int(event[1]), int(event[2]), event[4]
        if ms > end:
            break
        if windows and ms > windows[0].start + WINDOW:
            windows = [w for w in windows if ms <= w.start + WINDOW]
        if windows and verb == "hit" and event[3] == "combat":
            fields = raid.game_log.kv(event[5])
            for w in windows:
                w.hit(ms, seat, player, fields)
        if windows and (event[3], verb) in (("cp", "unit.death"), ("next", "next.death")):
            fields = raid.game_log.kv(event[5])
            for w in windows:
                w.death(seat, player, fields)
        if player != seat or verb != "next.print":
            continue
        body = event[5].partition(" | ")[0].removeprefix("classic_lua ")
        if not body.startswith(("dispatch.", "party.sent ", "party.swap ", "push.swap ", "army.swap ")):
            continue
        d = raid.game_log.kv(body)
        key = d.get("id")
        if body.startswith("dispatch.defend "):
            if alert:
                raise ValueError("overlapping home alerts")
            alert = dict(start=ms, why=d["why"], at=d["at"], site=tuple(map(int, d["at"].split(","))))
        elif body == "dispatch.clear":
            if not alert:
                raise ValueError("missing home alert")
            alert["clear"] = ms
            alert = None
        elif body.startswith("party.sent "):
            rosters.setdefault(key, set()).update(d["members"].split(","))
        elif body.startswith(("party.swap ", "push.swap ", "army.swap ")):
            if body.startswith("party.swap ") and key in rosters:
                rosters[key].discard(d["old"])
                rosters[key].add(d["new"])
            for w in windows:
                w.swap(d["old"], d["new"])
        elif body.startswith("dispatch.release ") and d["task"] == "raid":
            # Only departures from Copper onward have a party.sent roster.
            row = groups.get(key)
            if row is None and not rosters:
                continue
            if not row or key in recalled or not row["at_ms"] <= ms <= row["at_ms"] + row["duration_ms"]:
                raise ValueError(f"unmatched raid release at {ms}")
            if d["why"] not in ("stalled", "home"):
                raise ValueError(f"unexpected release at {ms}")
            watch = None
            if d["why"] == "home":
                if not alert:
                    raise ValueError(f"home recall outside alert at {ms}")
                watch = Response(ms, alert, rosters[key])
                windows.append(watch)
            recalled[key] = (ms, d["why"], watch)

    for row in rows:
        ms, why, watch = recalled.get(row["group"], (None, None, None))
        yield dict(recall_ms=ms, recall=why, exchange=row["killed_value"] - row["lost_value"],
                   **row, **(watch.fields(end) if watch else {}))


def observe(root, panel):
    for record in panel:
        seed, seat = record["seed"], int(record["seat"])
        policy, end = record["policy"], int(record["sample_ms"])
        path = root / seed / f"{seat}-{policy}" / "game.log"
        lines = march_panel.before_sample(raid.game_log.path_lines(path), seat, end)
        for row in returns(lines, seat, end):
            yield dict(seed=seed, seat=seat, policy=policy, sample_ms=end, **row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.panel.open(newline="") as stream:
        rows = list(observe(args.runs, csv.DictReader(stream)))
    if not rows:
        parser.error("no recorded raids")
    with args.output.open("x", newline="") as output:
        columns = dict.fromkeys(key for row in rows for key in row)
        writer = csv.DictWriter(output, fieldnames=list(columns))
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
