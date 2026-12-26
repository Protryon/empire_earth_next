"""Test one local Classic tactic from a verified local_duel.py checkpoint."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import local_bank as bank
import local_duel as duel


def checkpoint(src, requested, exe, data, *, incumbent=None, baseline=None, seat=1):
    config = json.loads((src / "config.json").read_text())
    if requested not in config.get("verify_at_ms", []):
        raise ValueError(f"no checkpoint requested at {requested} ms")
    if config.get("common") != duel.pair.fingerprint(incumbent):
        raise ValueError("use the same --incumbent as the checkpoint")
    if config.get("candidate") != duel.pair.fingerprint(baseline):
        raise ValueError("use the checkpoint's original --candidate as --control")
    if baseline is not None and config.get("candidate_seat", 1) != seat:
        raise ValueError("the control seat must match the checkpoint's original --candidate-seat")
    current = duel.copper.configuration(exe, data, config["seconds"], config["seeds"])
    for key in sorted(current.keys() | {"switches"}):
        if current.get(key) != config.get(key):
            raise ValueError(f"checkpoint mismatch in {key}")
    save = src / f"checkpoint-{requested}.sav"
    control = src / f"resume-{requested}"
    if not (control / "verified.json").is_file():
        raise ValueError("capture a verified checkpoint with local_duel.py --verify-save-at-ms")
    record = json.loads((control / "verified.json").read_text())
    at = record["at_ms"]
    duel.copper.check_load(src, control, at, seats=(1, 2), engines=duel.ENGINES)
    ticks = duel.copper.compare(src, control)
    if record != duel.checkpoint_record(src, control, save, at, ticks):
        raise ValueError("checkpoint or control changed since verification")
    reports = [duel.copper.read_result(folder) for folder in (src, control)]
    for key in ("game_ms", "outcome", "winners"):
        if reports[0][key] != reports[1][key]:
            raise ValueError(f"control replay changed {key}")
    return config, control, save, record


def stage(src, scripts, candidate, limits, seat=1, *, incumbent=None, baseline=None, control_seat=None):
    engine = duel.ENGINES[seat - 1]
    duel.pair.prepare(scripts, candidate, candidate_engine=engine, restrict_alt=limits,
                      common=incumbent, control=baseline,
                      control_engine=duel.ENGINES[control_seat-1] if control_seat is not None else None)
    if (scripts / "ais.json").read_bytes() != (src / "ais.json").read_bytes():
        raise ValueError("AI manifest changed")
    for who in duel.ENGINES:
        changed = duel.pair.fingerprint(src / who) != duel.pair.fingerprint(scripts / who)
        if changed != (who == engine):
            raise ValueError(f"expected only a seat {seat} script change, check {who}")


def score(control, trial, seed, prices):
    folders = control, trial
    logs = [duel.read(folder / "game.log", resumed=True) for folder in folders]
    if logs[0][:2] != logs[1][:2] or int(logs[0][0]["seed"]) != seed:
        raise ValueError("mismatched replay map or players")
    until = min(max(series[1]) for _, _, series, _ in logs)
    stamps = [[row["ms"] for i, row in series[1].items() if i <= until] for _, _, series, _ in logs]
    if stamps[0] != stamps[1] or len(stamps[0]) < 2:
        raise ValueError("need a common replay interval with matching sample times")
    for folder, label, (_, players, series, epochs) in zip(folders, bank.POLICIES, logs, strict=True):
        row = bank.position(folder, seed, label, until, prices, players, series, epochs)
        row.update(first_sample_ms=stamps[0][0], last_sample_ms=stamps[0][-1])
        yield row


def trial_seconds(config, record, until):
    if until is None:
        return config["seconds"]
    if until * 1000 <= record["at_ms"] or until > config["seconds"]:
        raise ValueError("--until-seconds must be after the actual checkpoint and within the original time limit")
    return until


def run(args):
    src, out = args.source, args.out.resolve()
    if args.control_seat is not None and args.control is None:
        raise ValueError("--control-seat requires --control")
    control_seat = args.control_seat or args.candidate_seat
    config, control, save, record = checkpoint(src, args.at_ms, args.exe, args.data,
                                               incumbent=args.incumbent, baseline=args.control, seat=control_seat)
    args.seed, = config["seeds"]
    args.seconds = trial_seconds(config, record, args.until_seconds)
    args.resources = config.get("resources", "low")
    scripts = out / "scripts"
    out.mkdir(parents=True)
    stage(src / "scripts", scripts, args.candidate, config["local_player_limits"], args.candidate_seat,
          incumbent=args.incumbent, baseline=args.control, control_seat=control_seat)
    duel.copper.write(out / "config.json", dict(source=str(src.resolve()), checkpoint=record, seconds=args.seconds,
                                                candidate_seat=args.candidate_seat,
                                                control_seat=control_seat,
                                                candidate=duel.pair.fingerprint(args.candidate)))
    report = duel.simulate(args, out, scripts, load=save)
    duel.verify_load(src, out, record["at_ms"])
    end = None
    if args.seconds < config["seconds"] and report["outcome"] == "time-cap":
        end = report["game_ms"]
        if end < args.seconds * 1000:
            raise ValueError("trial stopped before the requested time limit")
    comparison = duel.copper.compare(src, out, allow_drift=True, trial_end_ms=end)
    print("Trial ticks", comparison)
    rows = list(score(control, out, args.seed, bank.exchange.prices()))
    with (out / "positions.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    for row in rows:
        print(row["policy"], "p1", row["result"], *(f"{k}={row[k]}" for k in (
            "gathered", "economy", "lost_land", "lost_boats", "lost_army", "strength",
            "military_exchange", "net_advantage")))
        print(row["policy"], "p2", *(f"{k}={row['enemy_' + k]}" for k in (
            "gathered", "economy", "lost_land", "lost_boats", "lost_army", "strength")))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--source", type=Path, required=True, help="verified local duel directory")
    parser.add_argument("--at-ms", type=int, required=True, help="requested checkpoint time")
    parser.add_argument("--until-seconds", type=int, help="stop at this absolute game second for a shorter trial")
    parser.add_argument("--candidate", type=Path, required=True, help="replacement Classic modules")
    parser.add_argument("--control", type=Path, help="the original --candidate directory used to make the save")
    parser.add_argument("--control-seat", type=int, choices=(1, 2),
                        help="seat with the original overlay, defaults to --candidate-seat")
    duel.add_incumbent(parser)
    duel.add_candidate_seat(parser)
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    run(parser.parse_args())
