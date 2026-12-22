"""Check longer reruns against time-limited Classic games and report each final position."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import local_bank
import recovery
import game_log
import sim_oracle


def events(folder):
    for line in game_log.path_lines(folder / "game.log"):
        if line.startswith(("EE-AI ", "EE-GAME ")) and " profile " not in line:
            yield line


def checked_ticks(root, result, limit):
    if local_bank.outcome(result) == "cap" and not 0 <= result["game_ms"] - limit * 1000 < 1000:
        raise ValueError(f"unexpected time limit in {root}")
    path = root / "ticks"
    ticks = sim_oracle.tick_lines(path)
    if (not ticks or sim_oracle.tick_gap(path, ticks)
            or not 0 <= result["game_ms"] - int(ticks[-1][1]["ms"]) < 1000):
        raise ValueError(f"incomplete ticks in {root}")
    return len(ticks)


def check_prefix(first, later):
    """The time budget may change. All earlier ticks and decisions must match."""
    a, b = [json.loads((root / "config.json").read_text()) for root in (first, later)]
    before, after = a.pop("seconds"), b.pop("seconds")
    if before >= after or a != b:
        raise ValueError(f"expected the same game with a longer time limit in {later}")
    for name in ("scripts/ais.json", "scripts/sources.json"):
        if (first / name).read_bytes() != (later / name).read_bytes():
            raise ValueError(f"changed {name} in {later}")
    original, extended = [local_bank.duel.copper.read_result(root) for root in (first, later)]
    if local_bank.outcome(original) != "cap" or original["game_ms"] >= extended["game_ms"]:
        raise ValueError(f"expected a time limit followed by more play in {later}")
    ticks = checked_ticks(first, original, before)
    checked_ticks(later, extended, after)
    prefix = (first / "ticks").read_bytes()
    if not prefix.endswith(b"\n") or not (later / "ticks").read_bytes().startswith(prefix):
        raise ValueError(f"earlier ticks differ in {later}")
    rerun = events(later)
    count = 0
    for count, event in enumerate(events(first), 1):
        if event != next(rerun, None):
            raise ValueError(f"event {count} changed in {later}")
    if not count:
        raise ValueError(f"missing events in {first}")
    return extended, ticks, count


def describe(first, later, seed, label):
    result, ticks, matched = check_prefix(first, later)
    head, _, samples, *_ = game_log.read(later / "game.log")
    end = samples[1][-1][0]
    if (int(head["seed"]) != seed or end != samples[2][-1][0]
            or not 0 <= result["game_ms"] - end < 31_000):
        raise ValueError(f"wrong map or final sample in {later}")
    row = dict(seed=seed, policy=label, result=local_bank.outcome(result), end_ms=result["game_ms"], last_sample_ms=end)
    for seat, prefix in ((1, ""), (2, "enemy_")):
        final = samples[seat][-1][1]
        for key in ("epoch", "boats", "army", "strength", "buildings", "idle"):
            row[prefix + key] = int(final[key])
        summary = recovery.summary(samples[seat], [], seat, [])
        row[prefix + "workers"] = summary["land_left"]
        row[prefix + "working"] = sum(game_log.five(final["gather"]))
        row[prefix + "tail_gathered"] = summary["tail_gathered"]
        row[prefix + "gathered"] = sum(sum(game_log.five(r["got"])) for _, r in samples[seat])
    return dict(row, verified_ticks=ticks, verified_events=matched)


def collect(banks, seeds):
    labels = {label for label, _, _ in banks}
    if len(labels) != len(banks) or "control" in labels or len(set(seeds)) != len(seeds):
        raise ValueError("expected distinct policy names and seeds")
    prices = local_bank.exchange.prices()
    for seed in seeds:
        control = None
        for label, earlier, later in banks:
            local_bank.paired(Path(later), seed, prices)
            first, last = (Path(root) / str(seed) for root in (earlier, later))
            base = describe(first / "control", last / "control", seed, "control")
            signature = (base, (last / "control/ticks").read_bytes(), (last / "control/config.json").read_bytes(),
                         (last / "control/scripts/sources.json").read_bytes())
            if control is None:
                control = signature
                yield base
            elif control != signature:
                raise ValueError(f"different controls on seed {seed}")
            yield describe(first / "candidate", last / "candidate", seed, label)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bank", action="append", nargs=3, required=True, metavar=("LABEL", "EARLIER", "LATER"))
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    args = parser.parse_args()
    rows = list(collect(args.bank, args.seeds))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
