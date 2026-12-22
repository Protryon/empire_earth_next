"""Compare matched full games over short intervals after an audited first decision."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import granary_pairs
import worker_orders


def impacts(lines, seat, decision, end):
    """Exclude arrivals in the decision millisecond, before the units can act."""
    totals = Counter()
    for line in lines:
        event = worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms, verb, body = int(event[1]), event[4], event[5]
        if not decision < ms <= end:
            continue
        if verb == "deposit":
            totals["deposited"] += int(game_log.kv(body)["amount"])
        elif verb == "building.lost" and game_log.kv(body)["last_owner"] == str(3 - seat):
            totals["destroyed"] += 1
        elif (loss := game_log.CITIZEN_DEATH.match(line)) and not game_log.off_map_citizen(line):
            totals["combat"] += int(loss[3]) == 3 - seat
    return {k: totals[k] for k in ("combat", "destroyed", "deposited")}


def pairs(scores, audit, base, candidate):
    with audit.open(newline="") as stream:
        evidence = list(csv.DictReader(stream))
    if len(evidence) % 2:
        raise ValueError(f"incomplete decision pairs in {audit}")
    matches = granary_pairs.score_pairs([(scores, base, candidate)])
    for (old, new), a, b in zip(matches, evidence[::2], evidence[1::2], strict=True):
        row, _ = new
        seed, seat = row["seed"], int(row["seat"])
        end = int(row["last_sample_ms"])
        labels = (a["policy"], b["policy"])
        if "side" in a:
            expected = (row["policy"], row["policy"])
            if (a["side"], b["side"]) != ("from", "to"):
                raise ValueError(f"unexpected evidence order in {audit} for {seed}")
        else:
            expected = ("control", row["policy"])
        if labels != expected or any(
                r["seed"] != seed or int(r["seat"]) != seat or int(r.get("through_ms", r.get("end_ms"))) != end
                for r in (a, b)):
            raise ValueError(f"unmatched evidence in {audit} for {seed}")
        if not b["decision_ms"]:
            continue
        start = int(b["decision_ms"])
        windows = [s for s in (60, 300, 900) if start + 1000 * s <= end]
        for side, (_, log) in zip(("from", "to"), (old, new), strict=True):
            lines = [line for line in game_log.path_lines(log)
                     if " deposit " in line or ".death unit=citizen " in line or " building.lost " in line]
            for seconds in windows:
                result = impacts(lines, seat, start, start + 1000 * seconds)
                yield dict(seed=seed, seat=seat, policy=row["policy"], side=side,
                           decision_ms=start, seconds=seconds, **result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scores", type=Path)
    parser.add_argument("decisions", type=Path, help="paired repair or refuge audit")
    parser.add_argument("control", type=Path)
    parser.add_argument("trial", type=Path)
    args = parser.parse_args()
    rows = list(pairs(args.scores, args.decisions, args.control, args.trial))
    if not rows:
        parser.error("no matched changes followed for at least one minute")
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
