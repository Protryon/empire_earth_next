"""Follow the exact soldiers at the first combined attack in both matched games."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_transfers as transfers
import town_traffic


def identity(control, observed, seat, end):
    join = next(transfers.march.decisions(observed, seat, prefixes=("strategy.join ",)), None)
    if not join:
        return None
    at, _, note = join
    if at > end:
        raise ValueError("first combined attack lies beyond the common sample")
    group, raiders = transfers.party(control, seat, at)
    party = note["id"]
    held, joined, guns, near = (int(note[k]) for k in ("held", "joined", "guns", "near"))
    original = transfers.observed_team(observed, seat, at, party)
    # G.add appends to the original battery. Verify both sides of that boundary.
    old = list(original)[:held]
    if (not 2 <= near <= guns <= held or not 0 < joined <= len(raiders)
            or len(original) != held + joined or set(old) & raiders
            or not set(original).difference(old) <= raiders
            or guns != sum(original[u] in transfers.march.GUNS for u in old)):
        raise ValueError("handoff differs from the waiting group or original raid")
    sent = [(ms, team) for (ms, gid), team in transfers.copper_batteries.teams(observed, seat).items()
            if gid == int(party) and at <= ms <= end]
    if len(sent) > 1:
        raise ValueError("ambiguous combined attack departure")
    march_ms, marching = sent[0] if sent else (None, {})
    # Death, recall or personnel changes can intervene before the march.
    # Score everyone recorded at the join, including any who never departed.
    return dict(at_ms=at, raid=group, available=len(raiders), group=party, held=held, guns=guns,
                near=near, joined=joined, cancelled=int(note["cancelled"]), pool=int(note["pool"]),
                march_ms=march_ms, marched=len(set(marching) & set(original))), original


def verify_ticks(original, trial, at):
    if not original or not trial:
        raise ValueError("empty simulation recording")
    if at is None:
        if original != trial:
            raise ValueError("unexplained change without a combined attack")
        return
    for a, b in zip(original, trial):
        stamp = int(a.partition(b" ms=")[2].split()[0])
        if stamp >= at:
            return
        if a != b:
            raise ValueError("recordings differ before the first combined attack")
    raise ValueError("recording ends before the intervention")


def draws(logs, seat, at, count):
    """Reject a shared draw that happened on another map's decision clock."""
    found = []
    for lines in logs:
        records = list(transfers.march.decisions(lines, seat, prefixes=("decision.roll ",)))
        if len(records) != 1 or records[0][0] != at:
            raise ValueError("expected exactly one draw marker on the first handoff step")
        values = tuple(int(x) for x in records[0][2]["draws"].split(","))
        if len(values) != count or any(x < 0 or x > 65535 for x in values):
            raise ValueError("incorrect random draw sequence")
        found.append(values)
    if len(found) != 2 or found[0] != found[1]:
        raise ValueError("policies consumed different draws")
    return found[0]


def measure(root, a, b, prices, reference=None, count=None):
    folder = root / a["seed"]
    end, seat = int(a["sample_ms"]), int(a["seat"])
    paths = [folder / f"{seat}-{r['policy']}" for r in (a, b)]
    logs = [(p / "game.log").read_text().splitlines() for p in paths]
    order = identity(*logs, seat, end)
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    verify_ticks(*ticks, order[0]["at_ms"] if order else None)
    if reference:
        base = [folder / f"{seat}-{row['policy']}" for row in reference]
        ordinary = identity(*[(p / "game.log").read_text().splitlines() for p in base], seat, end)
        if not ordinary or not order or ordinary[0]["at_ms"] != order[0]["at_ms"] or ordinary[1] != order[1]:
            raise ValueError("repeat changed the first decision or its roster")
        start = order[0]["at_ms"]
        for p, recording in zip(base, ticks, strict=True):
            verify_ticks((p / "ticks").read_bytes().splitlines(), recording, start)
        verified = draws(logs, seat, start, count)
        order[0].update(count=count, draws=" ".join(map(str, verified)))
    if not order:
        return
    detail, team = order
    at = detail["at_ms"]
    for seconds in (300, 600):
        stop = at + seconds * 1000
        if stop > end:
            continue
        for report, lines in zip((a, b), logs, strict=True):
            walls = transfers.wall_targets(lines, seat, at, stop)
            metrics = transfers.march.fight(lines, seat, team, at, stop, prices, follow=True,
                                           walls=walls, structures=True)
            yield dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                       policy=report["policy"], seconds=seconds, **detail, **metrics)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--reference", type=Path, help="unperturbed paired scores")
    parser.add_argument("--draws", type=int, choices=range(1, 11))
    args = parser.parse_args()
    if bool(args.reference) != bool(args.draws):
        parser.error("a repeat needs both --reference and --draws")
    reference = {}
    if args.reference:
        with args.reference.open() as stream:
            pairs = town_traffic.paired(list(csv.DictReader(stream)))
            for a, b in zip(pairs, pairs, strict=True):
                key = a["seed"], a["seat"]
                if key in reference:
                    raise ValueError("ambiguous unperturbed pair")
                reference[key] = a, b
    prices = transfers.march.escort.exchange.prices()
    rows = []
    with args.panel.open() as stream:
        it = town_traffic.paired(list(csv.DictReader(stream)))
        for a, b in zip(it, it, strict=True):
            base = reference[a["seed"], a["seat"]] if args.reference else None
            rows.extend(measure(args.root, a, b, prices, base, args.draws))
    if not rows:
        raise ValueError("no combined attack with a complete scoring interval")
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
