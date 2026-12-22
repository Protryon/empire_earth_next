"""Replay a verified Classic save with one simulator change affecting both seats."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import extension_rows as checks
import local_trial as trial
import territory_rows as territory


def run(args):
    # Verify the original save against the original build. The new binary
    # gets the same save and the exact same staged scripts for both seats.
    config, control, save, checkpoint = trial.checkpoint(
        args.source, args.at_ms, args.control_exe, args.data,
        incumbent=args.incumbent, baseline=args.control, seat=args.candidate_seat)
    args.seed, = config["seeds"]
    args.seconds = config["seconds"]
    args.resources = config.get("resources", "low")
    engine = trial.duel.copper
    new = engine.configuration(args.exe, args.data, args.seconds, [args.seed])
    if new["exe"] == config["exe"]:
        raise ValueError("supply a different simulator for the trial")
    for key, value in new.items():
        if key != "exe" and config.get(key) != value:
            raise ValueError(f"changed input {key}")
    out = args.out
    out.mkdir(parents=True)
    engine.write(out / "engine.json", dict(source=str(args.source.resolve()), checkpoint=checkpoint,
                                           control_exe=config["exe"], trial=new))
    report = trial.duel.simulate(args, out, args.source / "scripts", load=save)
    engine.check_load(args.source, out, checkpoint["at_ms"], seats=(1, 2), engines=trial.duel.ENGINES)
    ticks = checks.checked_ticks(out, report, args.seconds)
    match = engine.compare(args.source, out, allow_drift=True)
    print(f"seed {args.seed} checked {ticks} ticks, common prefix {match}")
    pair = list(trial.score(control, out, args.seed, trial.bank.exchange.prices()))
    rows = []
    for seat in (1, 2):
        for row, folder, label in zip(pair, (control, out), ("control", "living"), strict=True):
            rows.append(territory.describe(row, folder / "game.log", seat, label, withdrawals=True,
                                           metal=True, supply=True, fishing=True, deposits=True))
    with (out / "positions.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--at-ms", type=int, required=True)
    parser.add_argument("--control-exe", type=Path, required=True)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--control", type=Path, help="seat-specific overlay used to create the source")
    parser.add_argument("--data", default="build/data-root")
    trial.duel.add_incumbent(parser)
    trial.duel.add_candidate_seat(parser)
    run(parser.parse_args())
