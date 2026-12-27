"""Link Stone militia call-ups to accepted commands and subsequent land citizen deaths."""
import argparse
from collections import Counter
import csv
from dataclasses import dataclass, field
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import worker_orders as orders

COUNTS = (
    "militia", "volunteers", "held", "outmatched", "screens", "sent", "losing_screens", "losing_sent",
    "limited_visibility", "singles", "against_group", "called_killed", "against_many", "died_15s",
    "died_fighting", "stone_killed",
)


@dataclass
class Call:
    time: int
    assessed: int
    remaining: int
    soldiers: int
    parts: list = field(default_factory=list)
    units: set = field(default_factory=set)

    def admit(self, verb, body, data):
        if not body.startswith("attack "):
            raise ValueError(f"interrupted militia order at {self.time}")
        if verb == "next.members":
            ids = tuple(map(int, data["units"].split(",")))
            self.parts.append((self.time, "attack", data["ids"], ids))
            return
        if data["result"] != "ok":
            raise ValueError(f"rejected militia order at {self.time}")
        count = int(data["n"])
        if self.parts:
            selected = orders.selection(self.parts, self.time, "attack", data)
            self.parts.clear()
        elif count == 1:
            selected = [int(data["first"])]
        else:
            # The simulator lists a whole group only if it includes a citizen.
            self.soldiers -= count
            selected = []
        self.remaining -= count
        if count <= 0 or self.remaining < 0 or self.soldiers < 0 or self.units.intersection(selected):
            raise ValueError(f"inconsistent militia selection at {self.time}")
        self.units.update(selected)


def audit(lines, seat, start, end):
    """Link the latest accepted call by unit ID, following the last minute into Copper."""
    counts, called = Counter(), {}
    pending = screen = None
    for line in lines:
        event = orders.EVENT.match(line)
        if not event or int(event[2]) != seat or int(event[1]) < start:
            continue
        ms, verb, body = int(event[1]), event[4], event[5].partition(" |")[0]
        if ms > end + 60_000:
            break
        if (pending and ms != pending.time) or (screen and ms != screen[0]):
            raise ValueError("incomplete Stone militia report")
        if pending and verb in ("next.members", "next.cmd"):
            pending.admit(verb, body, orders.game_log.kv(body))
            if not pending.remaining:
                called.update(dict.fromkeys(pending.units, (ms, pending.assessed)))
                pending = None
        elif verb in ("unit.death", "next.death"):
            # A joint attack can include soldiers. Retire their IDs on
            # death before a newly trained citizen can reuse one.
            data = orders.game_log.kv(body)
            call = called.pop(int(data["id"]), None)
            if verb != "next.death" or data["unit"] not in ("citizen", "female_citizen"):
                continue
            if not data["killer"].startswith(f"{3 - seat}:"):
                continue
            counts["stone_killed"] += ms < end
            if call and call[0] < end and 0 <= ms - call[0] <= 60_000:
                counts["called_killed"] += 1
                counts["against_many"] += call[1] > 2
                counts["died_15s"] += ms - call[0] <= 15_000
                counts["died_fighting"] += data.get("now") == "fight"
        elif verb == "next.print" and body.startswith("classic_lua militia"):
            data = orders.game_log.kv(body)
            if body.startswith("classic_lua militia fight "):
                if pending:
                    raise ValueError("overlapping militia orders")
                citizens, soldiers, crowd = map(int, (data["citizens"], data["soldiers"], data["assessed"]))
                if ms < end:
                    counts["militia"] += 1
                    counts["volunteers"] += citizens
                    if crowd > 2:
                        counts["against_group"] += citizens
                if citizens:
                    pending = Call(ms, crowd, citizens + soldiers, soldiers)
            elif ms < end and body.startswith("classic_lua militia.screen "):
                if screen:
                    raise ValueError("overlapping militia screens")
                screen = ms, data["at"], int(data["sent"])
            elif ms < end and body.startswith("classic_lua militia.hold "):
                counts["held"] += 1
                assessed = int(data["assessed"])
                outnumbered = assessed > max(2, int(data["soldiers"]))
                counts["outmatched"] += outnumbered
                if screen:
                    if screen[1] != data["at"]:
                        raise ValueError("different alarm sites")
                    counts["screens"] += 1
                    counts["sent"] += screen[2]
                    if outnumbered:
                        counts["losing_screens"] += 1
                        counts["losing_sent"] += screen[2]
                        counts["limited_visibility"] += int(data["raiders"]) < assessed
                        counts["singles"] += screen[2] == 1
                    screen = None
    if pending or screen:
        raise ValueError("incomplete final Stone militia report")
    return {key: counts[key] for key in COUNTS}


def inspect(root, row):
    seed, seat = int(row["seed"]), int(row["seat"])
    folder = root / str(seed) / f"{seat}-{row['policy']}"
    report = json.loads((folder / "report.json").read_text())
    if seat != 1 + seed % 2 or report["exit_code"] != 0 or report["game_ms"] != int(row["end_ms"]):
        raise ValueError(f"mismatched match for {folder}")
    epochs = report["epoch_ms"][str(seat)]
    start = epochs[1]
    copper = epochs[2] if len(epochs) > 2 else None
    end = copper or report["game_ms"]
    result = dict(seed=seed, seat=seat, policy=row["policy"], stone=start, copper=copper, end_ms=end)
    result.update(audit(orders.game_log.path_lines(folder / "game.log"), seat, start, end))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("scores", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.scores.open() as stream:
        rows = [inspect(args.runs, row) for row in csv.DictReader(stream)]
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
