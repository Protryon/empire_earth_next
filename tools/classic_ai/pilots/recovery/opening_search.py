"""Check short trips by idle opening workers and compare food supply on the same clock."""
import argparse
from collections import defaultdict, deque
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import joined_fights
import local_bank
import stone_profile as stone

START = 480_000


def trips(lines, seat, end, *, opening=False):
    """A marker needs a distinct successful move by one unit on that tick."""
    commands = defaultdict(deque)
    sent, returned, killed = set(), set(), set()
    moves = []
    food = 0
    first_food = None
    first_wave = set()
    start = 0 if opening else START
    for line in lines:
        event = stone.worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb = int(event[1]), event[4]
        if not start <= ms <= end:
            continue
        body = event[5].partition(" |")[0]
        if opening and verb == "deposit" and first_food is None:
            fields = stone.local_duel.game_log.kv(body)
            if fields["res"] == "2" and int(fields["amount"]) > 0:
                first_food = ms
        if verb == "next.cmd" and body.startswith("move "):
            fields = stone.local_duel.game_log.kv(body)
            if fields["n"] == "1" and fields["result"] == "ok":
                commands[ms, fields["a"], fields["b"]].append(fields["first"])
        elif verb == "next.print" and body.startswith("classic_lua home.scout "):
            fields = stone.local_duel.game_log.kv(body)
            key = ms, fields["x"], fields["y"]
            if not commands[key]:
                raise ValueError(f"missing accepted scout movement at {key}")
            worker = commands[key].popleft()
            if opening and (not moves or moves[0] == ms):
                if worker in first_wave:
                    raise ValueError(f"duplicate opening order for {worker} at {ms}")
                first_wave.add(worker)
            moves.append(ms)
            sent.add(worker)
        elif sent and verb == "deposit":
            fields = stone.local_duel.game_log.kv(body)
            if fields["unit"] in sent and int(fields["amount"]) > 0:
                returned.add(fields["unit"])
                if fields["res"] == "2":
                    food += int(fields["amount"])
        elif sent and verb in ("unit.death", "next.death") and body.startswith("unit=citizen "):
            fields = stone.local_duel.game_log.kv(body)
            if (fields["id"] in sent and fields["killer"].startswith(f"{3-seat}:")
                    and not stone.local_duel.game_log.off_map_citizen(body)):
                killed.add(fields["id"])
    details = dict(first_food_ms=first_food, first_wave=len(first_wave)) if opening else {}
    return dict(**details, first_trip=min(moves, default=None), trips=len(moves), scouts=len(sent),
                deposited_after=len(returned), scout_food=food, scouts_lost=len(killed))


def supply(samples):
    """Use the first half-hour even when the panel runs longer."""
    if not all(i in samples for i in range(16, 61)):
        raise ValueError("missing half-minute opening observations")
    first = next((samples[i]["ms"] for i in range(16, 61) if samples[i]["gather_food"] > 12), None)
    return dict(more_than_twelve=first, **{
        f"{name}_{minute}": samples[2*minute][name]
        for minute in (10, 15, 20, 30)
        for name in ("food", "gather_food", "stock_wood", "workers", "boats", "army")
    })


def deliveries(lines, seat, samples, end, classes, minutes=(30, 40, 60, 80)):
    """Split actual food credits at sample boundaries. Other income can include refunds."""
    fish, citizens = classes
    cutoffs, result = {}, {}
    counts = ("workers", "army", "boats", "iron", "gold")
    for m in minutes:
        if m * 60000 > end:
            # A decisive game can finish before the scheduled comparison.
            # Keep absent windows blank on both sides, including the survivor.
            for name in ("fish", "land", "other_food", *counts):
                result[f"{name}_{m}"] = None
            continue
        if 2*m not in samples:
            raise ValueError("missing food sample within common cutoff")
        row = samples[2*m]
        if row["ms"] > end:
            raise ValueError("food window past the common cutoff")
        cutoffs[row["ms"]] = m
    if not cutoffs:
        return result
    land = sea = 0
    for line in lines:
        if line.startswith("EE-GAME ") and f" p{seat} sample " in line:
            m = cutoffs.pop(int(line.split()[1]), None)
            if m is None:
                continue
            sample = samples[2*m]
            result[f"fish_{m}"] = sea
            result[f"land_{m}"] = land
            result[f"other_food_{m}"] = sample["food"] - land - sea
            if result[f"other_food_{m}"] < 0:
                raise ValueError("more food delivered than credited")
            for name in counts:
                result[f"{name}_{m}"] = sample[name]
            if not cutoffs:
                return result
        elif f" p{seat} - deposit " in line:
            fields = stone.local_duel.game_log.kv(line)
            if fields["res"] != "2":
                continue
            if fields.get("cls") in fish:
                sea += int(fields["amount"])
            elif fields.get("cls") in citizens:
                land += int(fields["amount"])
            else:
                raise ValueError("unknown carrier for a food deposit")
    raise ValueError("missing food samples")


def carrier_classes():
    with local_bank.exchange.TREE.with_name("dbobjects.csv").open() as stream:
        rows = csv.DictReader(line for line in stream if not line.startswith("#"))
        citizens = {row["row"] for row in rows if int(row["mCategory"]) == 6}
    return local_bank.fishing_classes(), citizens


def inspect(root, row, *, opening=False, carriers=None):
    seat, seed = row["seat"], row["seed"]
    log = root / str(seed) / f"{seat}-{row['policy']}" / "game.log"
    _, _, records, _ = stone.local_duel.read(log)
    data = supply(records[seat])
    end = records[seat][60]["ms"]
    if end > row["sample_ms"] or end // 30000 != 60:
        raise ValueError(f"opening outside common time for {log}")
    if opening:
        data.update(startup(records[seat]))
    if carriers:
        data.update(deliveries(stone.local_duel.game_log.path_lines(log), seat, records[seat],
                               row["sample_ms"], carriers))
    return data | trips(stone.local_duel.game_log.path_lines(log), seat, end, opening=opening)


def startup(samples):
    """First positive food assignment is a half-minute sample. Delivery is an event."""
    if not all(i in samples for i in range(1, 17)):
        raise ValueError("missing initial half-minute observations")
    first = next((samples[i]["ms"] for i in range(1, 61) if samples[i]["gather_food"] > 0), None)
    return dict(first_assignment_ms=first, food_6=samples[12]["food"])


def replay(root, reference, count, a, b):
    """Both scripts must advance the stream once at the original scout decision."""
    at, seat = a["first_trip"], a["seat"]
    if not at or at != b["first_trip"] or (a["seed"], seat) != (b["seed"], b["seat"]):
        raise ValueError("expected the same first scouting decision")
    folder = root / str(a["seed"])
    original = folder / f"{seat}-{reference}"
    recorded = (original / "ticks").read_bytes().splitlines()
    logs = []
    for row in (a, b):
        run = folder / f"{seat}-{row['policy']}"
        joined_fights.verify_ticks(recorded, (run / "ticks").read_bytes().splitlines(), at)
        logs.append(stone.local_duel.game_log.path_lines(run / "game.log"))
    original_trips = trips(stone.local_duel.game_log.path_lines(original / "game.log"), seat, at, opening=True)
    if original_trips["first_trip"] != at:
        raise ValueError("unperturbed opening first scouted at a different time")
    sequence = joined_fights.draws(logs, seat, at, count)
    return dict(count=count, draws=",".join(map(str, sequence)))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("scores", type=Path, nargs="+")
    p.add_argument("--opening", action="store_true", help="include trips from launch and first food timing")
    p.add_argument("--reference", help="label of the original unperturbed opening")
    p.add_argument("--draws", type=int, choices=range(1, 11))
    p.add_argument("--deliveries", action="store_true", help="measure land and fishing credits through minute 80")
    args = p.parse_args()
    if bool(args.reference) != bool(args.draws) or (args.draws and not args.opening):
        p.error("repeats need --reference, --draws and --opening")
    carriers = carrier_classes() if args.deliveries else None
    rows = [row | inspect(args.root, row, opening=args.opening, carriers=carriers)
            for row in stone.compare(args.root, args.scores)]
    if args.draws:
        for a, b in zip(rows[::2], rows[1::2], strict=True):
            details = replay(args.root, args.reference, args.draws, a, b)
            a.update(details)
            b.update(details)
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
