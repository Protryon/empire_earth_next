"""Compare armed land forces alongside the broader army totals in Classic duels."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log


def forces(lines, seed, seat, cutoff):
    """Keep the separately timed game and AI samples. Never look beyond the comparison cutoff."""
    player = f"p{seat}"
    started = False
    samples, views = {}, {}
    for line in lines:
        if line.startswith("EE-GAME 0 p0 start "):
            if started or int(game_log.kv(line)["seed"]) != seed:
                raise ValueError(f"expected one duel on seed {seed}")
            started = True
        elif line.startswith("EE-GAME ") and f" {player} sample " in line:
            t = int(line.split(maxsplit=2)[1])
            if t <= cutoff:
                fields = game_log.kv(line)
                samples[t] = int(fields["army"]), int(fields["strength"])
        elif line.startswith("EE-AI ") and f" {player} next next.view " in line:
            t = int(line.split(maxsplit=2)[1])
            if t <= cutoff:
                # next.view counts armed land and hero classes. Ships,
                # aircraft and unarmed support can count in the game sample.
                count, power = game_log.kv(line)["army"].split("/")
                views[t] = int(count), int(power)
    if not started or cutoff not in samples:
        raise ValueError(f"missing game or cutoff on {seed} p{seat} at {cutoff}")
    return samples, views


def compare(pair, logs):
    """Pair exact AI timestamps across policies and use a nearby game sample for context."""
    a, b = pair
    seed, seat, cutoff = (int(a[k]) for k in ("seed", "seat", "last_sample_ms"))
    if (seat not in (1, 2) or a["policy"] != "control" or b["policy"] in ("control", "")
            or any(a[k] != b[k] for k in ("seed", "seat", "first_sample_ms", "last_sample_ms"))):
        raise ValueError("expected a control and one challenger for the same seed, seat and interval")
    readings = [forces(lines, seed, seat, cutoff) for lines in logs]
    (samples, views), (other, reverse) = readings
    for r, (game, _) in zip(pair, readings, strict=True):
        if game[cutoff] != (int(r["army"]), int(r["strength"])):
            raise ValueError(f"army totals disagree with the score on {seed} p{seat} {r['policy']}")
    # Classic normally traces one view per 30-second interval. Either
    # script can skip an update, including the final one before the cap.
    nearby = {t // 30_000: t for t in sorted(samples.keys() & other.keys())}
    shared = []
    for t in sorted(views.keys() & reverse.keys()):
        game_ms = nearby.get(t // 30_000)
        if game_ms is not None and min(game_ms, t) >= int(a["first_sample_ms"]) and abs(t - game_ms) <= 1_100:
            shared.append((game_ms, t))
    if not shared or cutoff - shared[-1][1] > 60_000:
        raise ValueError(f"no recent matching Classic views on {seed} p{seat}")
    sample_ms, view_ms = shared[-1]
    for r, (game, ai) in zip(pair, readings, strict=True):
        n, strength = game[sample_ms]
        land, power = ai[view_ms]
        yield dict(seed=seed, seat=seat, policy=r["policy"], cutoff_ms=cutoff, sample_ms=sample_ms,
                   view_ms=view_ms, army=n, strength=strength, armed_land=land, land_strength=power)


def rows(scores, bank, swap):
    groups = {}
    for row in scores:
        groups.setdefault((row["seed"], row["seat"]), []).append(row)
    for (seed, seat), pair in groups.items():
        if len(pair) != 2:
            raise ValueError(f"expected one paired comparison on {seed} p{seat}")
        pair.sort(key=lambda r: r["policy"] != "control")
        base = bank / seed / "control"
        trial = bank / seed / "candidate" if seat == "1" else swap / seed
        logs = (game_log.path_lines(path / "game.log") for path in (base, trial))
        yield from compare(pair, logs)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scores", type=Path, help="territory_rows.py CSV with one policy and both seats")
    parser.add_argument("--bank", type=Path, required=True, help="bank with control and first-seat runs by seed")
    parser.add_argument("--swap", type=Path, required=True, help="second-seat runs by seed")
    args = parser.parse_args()
    with args.scores.open(newline="") as stream:
        result = list(rows(csv.DictReader(stream), args.bank, args.swap))
    if not result:
        parser.error("empty score table")
    writer = csv.DictWriter(sys.stdout, fieldnames=result[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(result)
