"""Explain which weapons were available when a large land raid left town."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_transfers
import town_traffic

RESOURCES = ("food", "wood", "stone", "gold", "iron")


def supply(record, trip):
    """Describe the opportunity at departure. No purchase is inferred from an offer."""
    fields = ("n", "town", "threat", "fort", "army", "owned", "paid", "asked", "works",
              "idle", "ready", "afford", "advance")
    data = {k: int(record[k]) for k in fields}
    n = data.pop("n")
    if (n != int(trip["sent"]) or not 0 <= trip["guns"] <= data["owned"]
            or not 0 <= data["idle"] <= data["works"]
            or not 0 <= data["advance"] <= 1000
            or any(data[k] not in (0, 1) for k in ("town", "fort", "ready", "afford"))
            or any(x < 0 for x in data.values())):
        raise ValueError("inconsistent observed inventory or launched party")
    short, protected = [], []
    for res in RESOURCES:
        quote = record.get(res, "")
        data["offer_" + res] = quote
        if quote:
            stock, cost, income, goal = map(int, quote.split("/"))
            if cost <= 0 or min(stock, income, goal) < 0:
                raise ValueError("invalid resource quote")
            if stock < cost:
                short.append(res)
            elif stock - cost < goal * data["advance"] // 1000:
                protected.append(res)
    if trip["guns"]:
        state = "equipped"
    elif data["owned"]:
        state = "elsewhere"
    elif data["paid"]:
        state = "training"
    elif data["works"] == 0:
        state = "no_producer"
    elif data["idle"] == 0:
        state = "busy"
    elif not data["ready"]:
        state = "unavailable"
    elif short or not data["afford"]:
        state = "short"
    elif protected:
        state = "reserved"
    else:
        state = "available"
    return dict(data, weapon=record["name"], short=" ".join(short), protected=" ".join(protected), state=state)


def measure(lines, seat, end):
    """Require all large Bronze through Industrial raids in a stock game."""
    pending = {}

    def observe():
        for line in lines:
            if "strategy.battery " in line:
                m = raid_transfers.parties.worker_orders.EVENT.match(line)
                if (m and int(m[2]) == seat and m[4] == "next.print" and int(m[1]) <= end
                        and m[5].startswith("classic_lua strategy.battery ")):
                    stamp = int(m[1])
                    if stamp in pending:
                        raise ValueError("duplicate raid inventory")
                    pending[stamp] = raid_transfers.parties.game_log.kv(m[5].partition(" |")[0])
            yield line

    for trip in raid_transfers.measure(observe(), seat, end):
        if 3 <= trip["phase"] <= 8 and trip["sent"] >= 20:
            record = pending.pop(trip["at_ms"], None)
            if record is None:
                raise ValueError(f"no raid inventory at {trip['at_ms']}")
            yield trip | supply(record, trip)
    if pending:
        raise ValueError("inventory without a matching departure")


def report(root, panel):
    it = town_traffic.paired(panel)
    for control, observed in zip(it, it, strict=True):
        folder = root / control["seed"]
        ref, run = (folder / f"{r['seat']}-{r['policy']}" for r in (control, observed))
        ticks = (run / "ticks").read_bytes()
        if not ticks or ticks != (ref / "ticks").read_bytes():
            raise ValueError(f"inventory changed the recorded game on {run}")
        key = {k: control[k] for k in ("seed", "seat", "sample_ms")}
        key.update(control=control["policy"], observer=observed["policy"])
        log = raid_transfers.parties.game_log.path_lines(run / "game.log")
        for trip in measure(log, int(key["seat"]), int(key["sample_ms"])):
            yield key | trip


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.panel.open() as stream:
        rows = list(report(args.root, list(csv.DictReader(stream))))
    if not rows:
        raise ValueError("no eligible raids")
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
