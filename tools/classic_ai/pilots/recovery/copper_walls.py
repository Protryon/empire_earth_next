"""Match delayed repairs to the control order, workers and structure at the first decision."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_scores as audit
import copper_structures as structures
import wall_orders as walls


def first_window(lines, seat, end, start):
    """Charge a crew death only if the accepted trip began in this window."""
    stop = min(start + 600_000, end)
    accepted, _, _, _ = walls.dispatch(lines, seat, end)
    active = {k for k in accepted if start <= k[0] < stop}
    deaths = linked = 0
    for event in walls.casualties(lines, seat):
        if start <= event["ms"] < stop:
            deaths += 1
            job, _ = walls.before_contact(event)
            if job and job["action"] == "repair" and (job["ms"], event["worker"], job["a"]) in active:
                linked += 1
    window = (line for line in lines if line.startswith(f"EE-GAME {end} p{seat} sample ")
              or (f" p{seat} cp building.lost " in line and start <= int(line.split()[1]) < stop))
    buildings = structures.losses(window, seat, end)
    return dict(span_ms=stop-start, early_orders=len(active), early_dead=deaths, early_linked=linked,
                early_other=deaths-linked, early_completed=buildings["attributed"] - buildings["unfinished"],
                early_non_barriers=buildings["completed_non_barriers"])


def records(root, data, trial="hold", observer="watch", reference="home", *, early=False):
    seen = {}
    cases = {}
    for row in data:
        key = int(row["seed"]), int(row["offset"])
        arm = row["policy"]
        if arm not in (trial, reference):
            continue
        match = cases.setdefault(key, {})
        if arm in match:
            raise ValueError(f"duplicate {arm} on {key}")
        match[arm] = row
    for (seed, offset), pair in sorted(cases.items()):
        if set(pair) != {reference, trial}:
            raise ValueError(f"incomplete comparison on {seed}/{offset}")
        plain, watched, changed = [
            audit.load(root, seed, name, () if name == reference else ("civ.lua",), offset, seen)
            for name in (reference, observer, trial)]
        audit.check_replay(watched, plain.path, observation="repair.wall")
        seat = plain.seat
        end = int(pair[trial]["sample_ms"])
        for who, run in ((reference, plain), (trial, changed)):
            row = pair[who]
            if (int(row["seat"]) != seat or int(row["sample_ms"]) != end
                    or int(row["roll_ms"]) != run.roll_ms or row["draws"] != "/".join(map(str, run.draws))
                    or end not in {v["ms"] for v in run.game[2][seat].values()}):
                raise ValueError(f"sample or draw mismatch on {run.path}")

        def read(g):
            return list(audit.LOG.path_lines(g.path / "game.log"))
        original, proposed = read(watched), read(changed)
        accepted, ignored, *_ = walls.dispatch(original, seat, end)
        _, delayed, *_ = walls.dispatch(proposed, seat, end)
        if ignored or len(delayed) != int(pair[trial]["holds"]):
            raise ValueError(f"unexpected repair decision on {seed}/{offset}")
        first = accepted.get(delayed[0]) if delayed else None
        if early and (not first or delayed[0][0] != int(pair[trial]["order_ms"])):
            raise ValueError(f"first withheld order not verified for {seed}/{offset}")
        for key, lines in ((reference, original), (trial, proposed)):
            details = walls.trip_metrics(lines, seat, end, delayed)
            if early:
                details.update(first_window(lines, seat, end, delayed[0][0]))
            deaths = int(pair[key]["land_combat_deaths"])
            yield dict(seed=seed, seat=seat, offset=offset, policy=key, sample_ms=end,
                       first_accepted=int(first is not None) if delayed else None,
                       attacker=first["enemy"] if first else None, building=first["cls"] if first else None,
                       citizen_deaths=deaths, other_deaths=deaths-details["deaths"], **details)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("scores", type=Path)
    p.add_argument("--trial", default="hold")
    p.add_argument("--observer", default="watch")
    p.add_argument("--reference", default="home")
    p.add_argument("--early", action="store_true", help="include the first ten minutes after a withheld repair")
    args = p.parse_args()
    with args.scores.open(newline="") as stream:
        results = list(records(args.root, csv.DictReader(stream), args.trial, args.observer, args.reference,
                               early=args.early))
    if not results:
        p.error("no matched wall trials")
    writer = csv.DictWriter(sys.stdout, fieldnames=list(results[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(results)
