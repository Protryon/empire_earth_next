"""Compare playtest and simulated towns on the same 30-second census clock."""

import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import local_bank

game_log = local_bank.duel.game_log
RESOURCES = ("food", "wood", "stone", "gold", "iron")
STEP = 30_000
WINDOW = 300_000


def observations(lines, seat, through, fish):
    """Return cumulative receipts, 15-minute mean crews and point-in-time censuses.

    Keep missing AI-only measurements blank. Count each paying boat and
    boosted store once in the preceding five minutes, even if now gone.
    A boosted receipt includes the base load. It isn't the bonus alone.
    """
    player = f"p{seat}"
    snapshot = 0
    credits = Counter()
    deliveries = Counter()
    known_boats = True
    boats = {}
    stores = {"gold": {}, "iron": {}}
    last_fields = None
    granaries = 0
    losses = 0
    gatherers = []
    for line in lines:
        if not line.startswith(("EE-AI ", "EE-GAME ")):
            continue
        parts = line.split(None, 3)
        if len(parts) != 4 or parts[2] != player:
            continue
        channel, at, _, msg = parts
        if channel == "EE-AI":
            if msg.startswith("- deposit "):
                d = game_log.kv(msg.partition(" |")[0])
                resource = int(d["res"])
                if not 2 <= resource <= 6:
                    continue
                kind = RESOURCES[resource - 2]
                amount = int(d["amount"])
                deliveries[kind] += amount
                if amount > 0 and kind == "food" and "cls" not in d:
                    known_boats = False
                if amount > 0 and kind == "food" and d.get("cls") in fish:
                    boats[d["unit"]] = int(at)
                    deliveries["fish"] += amount
                if amount > 0 and kind in stores:
                    deliveries[kind + "_carried"] += int(d["carried"])
                    if float(d["bonus"]) >= 0.25:
                        stores[kind][d["store"]] = int(at)
                        deliveries[kind + "_boosted"] += amount
            elif msg.startswith("next next.print classic_lua supply.fields "):
                fields = game_log.kv(msg)
                built = sum(int(fields[k]) for k in ("staffed", "free", "recent", "enemy"))
                last_fields = int(at), built, int(fields["staffed"]), int(fields["unfinished"])
            elif msg.startswith("next next.print classic_lua build.start b_granary "):
                granaries += 1
            continue
        if not msg.startswith("sample epoch="):
            continue
        at = int(at)
        if at // STEP != snapshot:
            raise ValueError(f"expected census {snapshot} for {player}, got {at} ms")
        snapshot += 1
        d = game_log.kv(msg)
        loads = [int(x) for x in d["got"].split("/")]
        credits.update(dict(zip(RESOURCES, loads, strict=True)))
        losses += int(d["lost"].split("/")[0])
        minute = at // 60_000
        if minute > through:
            break
        if minute and minute % 15 == 0 and at % 60_000 < STEP:
            jobs = dict(plots=None, staffed=None, unfinished=None, field_age_ms=None)
            if last_fields and 0 <= at - last_fields[0] < STEP + 2000:
                when, plots, staffed, unfinished = last_fields
                jobs.update(plots=plots, staffed=staffed, unfinished=unfinished, field_age_ms=at-when)
            traces = dict(fish=None, boats_paid_5=None)
            if deliveries and known_boats:
                traces.update(fish=deliveries["fish"],
                              boats_paid_5=sum(at-WINDOW < t <= at for t in boats.values()))
            for kind in stores:
                for key in (kind, kind + "_carried", kind + "_boosted"):
                    traces[key] = deliveries[key] if deliveries else None
                traces[kind + "_stores_5"] = (sum(at-WINDOW < t <= at for t in stores[kind].values())
                                             if deliveries else None)
            totals = {key + "_credits": credits[key] for key in RESOURCES}
            crew = {key + "_crew": round(sum(v[i] for v in gatherers) / len(gatherers), 2)
                    for i, key in enumerate(RESOURCES)}
            yield dict(seat=seat, minute=minute, sample_ms=at, epoch=int(d["epoch"]),
                       land=int(d["citizens"])-int(d["boats"]), boats=int(d["boats"]),
                       army=int(d["army"]), towers=int(d["towers"]), worker_losses=losses,
                       stock=d["stock"], **totals, **crew, **traces, **jobs,
                       granaries_started=granaries if last_fields else None)
            gatherers.clear()
            if minute == through:
                break
        gatherers.append([int(x) for x in d["gather"].split("/")])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--seat", type=int, default=1)
    parser.add_argument("--through", type=int, default=90, help="last 15-minute boundary")
    args = parser.parse_args()
    if args.through < 15 or args.through % 15:
        parser.error("choose a positive multiple of 15 minutes")
    rows = observations(game_log.path_lines(args.log), args.seat, args.through, local_bank.fishing_classes())
    writer = None
    for row in rows:
        if writer is None:
            writer = csv.DictWriter(sys.stdout, row, lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)
    if not writer:
        parser.error("no complete 15-minute window")


if __name__ == "__main__":
    main()
