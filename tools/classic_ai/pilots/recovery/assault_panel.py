"""Match town attack quotes and simultaneous raids to actual combat by the departing soldiers."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import march_panel
import raid_parties


def departures(lines, seat, end):
    """Follow a town column until it disbands, including its retreat. Ignore nearby allies."""
    orders, quotes, support, recalls = {}, {}, {}, {}
    tags = ("army.push sent=", "army.push look ", "strategy.reinforce ", "dispatch.release ")
    for at, body, fields in march_panel.battery.march.decisions(lines, seat, prefixes=tags):
        if at > end:
            continue
        if body.startswith("dispatch.release "):
            if fields["task"] == "push":
                group = fields["id"]
                if group in recalls:
                    raise ValueError(f"duplicate recall for push {group}")
                recalls[group] = (at, fields["why"])
            continue
        if body.startswith("strategy.reinforce "):
            table = support
        elif body.startswith("army.push look "):
            table = quotes
        else:
            table = orders
        if at in table:
            raise ValueError(f"ambiguous push decision at {at}")
        table[at] = fields
    for column in raid_parties.measure(lines, seat, end, pushes=True, returns=True, participation=True):
        at, n = column["at_ms"], column["members"]
        order = orders.pop(at)
        recalled, reason = recalls.pop(column["group"], (None, None))
        if recalled is not None and not at <= recalled <= at + column["duration_ms"]:
            raise ValueError("recall outside the active attack")
        quote = quotes.get(at, {})
        raid = support.pop(at, None)
        if raid and (raid["enemy"] != order["enemy"] or int(raid["send"]) != n):
            raise ValueError(f"reinforcement differs from send at {at}")
        guns = int(order["guns"]) if "guns" in order else None
        if n != column["sent"] or guns is not None and not 0 <= guns <= n:
            raise ValueError(f"invalid departing force at {at}")
        yield dict(seat=seat, supporting=raid["raid"] if raid else None,
                   available=quote.get("n"), power=order.get("own"), enemy=order["enemy"],
                   army=order.get("army"), towers=order.get("towers"), guns=guns,
                   margin=quote.get("margin"), pay=quote.get("pay"), slow=quote.get("slow"),
                   recall=reason, recall_ms=recalled, complete=int(column["why"] != "cutoff"),
                   exchange=column["killed_value"]-column["lost_value"], **column)
    if orders or support or recalls:
        raise ValueError("unmatched order, reinforcement or recall")


def observe(root, panel):
    for record in panel:
        seed, seat = record["seed"], int(record["seat"])
        policy, end = record["policy"], int(record["sample_ms"])
        path = root / seed / f"{seat}-{policy}" / "game.log"
        lines = list(march_panel.before_sample(raid_parties.game_log.path_lines(path), seat, end))
        for column in departures(lines, seat, end):
            yield dict(seed=seed, policy=policy, sample_ms=end, **column)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.panel.open(newline="") as stream:
        rows = list(observe(args.runs, csv.DictReader(stream)))
    if not rows:
        parser.error("no recorded town assaults")
    with args.output.open("x", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
