"""Compare a fleet trial with its mirrored control at the same in-game time."""
import argparse
from contextlib import redirect_stdout
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duel
import exchange
import hospital
import scorecard


def key(run):
    return run["map"], run["size"], run["seed"], run["engine"]


def matched(controls, trials):
    baseline = {key(r): r for r in controls if r["repeat"] == 0}
    if not baseline or set(baseline) != {key(r) for r in trials}:
        raise ValueError("control and candidate need identical maps, sizes, seeds and seat orders")
    for trial in trials:
        control = baseline[key(trial)]
        if control["report"]["setup"] != trial["report"]["setup"]:
            raise ValueError(f"mismatched settings for {key(trial)}")
        seat = trial["engine"].split(",").index("classic_alt") + 2
        yield control, trial, seat, min(r["report"]["game_ms"] for r in (control, trial))


def measure(folder, run, seat, cutoff, prices):
    path = folder / "runs" / (run["id"] + ".trace.txt")
    lines = path.read_text(errors="replace").splitlines()
    sides = exchange.inspect(lines, cutoff, prices)
    report = run["report"]
    winner = duel.classic_review.decisive_winner(report)
    row = dict(map=run["map"], seed=run["seed"], seat=seat, cutoff_ms=cutoff,
               result="cap" if winner is None else "win" if winner == seat else "loss",
               **exchange.balance(sides[seat], sides[5 - seat]))
    for prefix, player in (("", seat), ("enemy_", 5 - seat)):
        snapshot = scorecard.snapshots(report["samples"], 0, cutoff, player)
        final = next(p for p in report["players"] if p["index"] == player)
        snapshot.update({"end_" + k: final[k] for k in ("citizens", "army", "strength", "naval")})
        snapshot["end_economy"] = final["value"] + sum(final["resources"].values())
        events = hospital.inspect(lines, player, cutoff)
        stats = dict(snapshot, lost_citizens=events["lost_citizens"], lost_buildings=events["lost_buildings"],
                     **{k: sides[player][k] for k in scorecard.COSTS})
        for action in ("join", "retreat"):
            stats[action] = sum(1 for line in lines if (m := hospital.EVENT.match(line))
                                and int(m[1]) <= cutoff and int(m[2]) == player
                                and f"trial.fleet {action} " in m[3])
        row.update({prefix + k: v for k, v in stats.items()})
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("control", type=Path)
    parser.add_argument("trial", type=Path)
    args = parser.parse_args()
    prices = exchange.prices()
    writer = None
    with redirect_stdout(sys.stderr):
        controls = duel.read_duels(args.control, control=True)
    for base, trial, seat, end in matched(controls, duel.read_duels(args.trial)):
        reference = measure(args.control, base, seat, end, prices)
        candidate = measure(args.trial, trial, seat, end, prices)
        for policy, row in (("control", reference), ("fleet", candidate)):
            row["policy"] = policy
            row["change_vs_control"] = row["net_advantage"] - reference["net_advantage"]
            if writer is None:
                writer = csv.DictWriter(sys.stdout, row.keys(), lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)


if __name__ == "__main__":
    main()
