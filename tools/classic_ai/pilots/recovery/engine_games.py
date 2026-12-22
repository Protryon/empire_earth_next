"""Compare full Classic games where only the executable changes for both sides."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import extension_rows as checks
import local_bank as bank
import territory_rows as territory


def inputs(folder, exe):
    config = json.loads((folder / "config.json").read_text())
    if config.pop("exe") != exe:
        raise ValueError(f"unexpected executable in {folder}")
    seed, = config["seeds"]
    meta = json.loads((folder / "economy.json").read_text())
    if int(meta["map"]["seed"]) != seed:
        raise ValueError(f"wrong seed in {folder}")
    for requested in config.pop("verify_at_ms", []):
        replay = folder / f"resume-{requested}"
        record = json.loads((replay / "verified.json").read_text())
        bank.duel.copper.check_load(folder, replay, record["at_ms"], seats=(1, 2), engines=bank.duel.ENGINES)
        ticks = bank.duel.copper.compare(folder, replay)
        if record != bank.duel.checkpoint_record(folder, replay, folder / f"checkpoint-{requested}.sav",
                                                 record["at_ms"], ticks):
            raise ValueError(f"changed checkpoint in {folder}")
    scripts = folder / "scripts"
    hashes = bank.duel.pair.fingerprint(scripts)
    if not hashes or not all(territory.modules(folder, seat) for seat in (1, 2)):
        raise ValueError(f"missing scripts in {folder}")
    inputs = (config, hashes, (scripts / "ais.json").read_bytes(), (scripts / "sources.json").read_bytes(),
              {k: meta[k] for k in ("map", "towns", "local_civ", "upgrades", "enemy_civ", "enemy_upgrades")})
    count = checks.checked_ticks(folder, bank.duel.copper.read_result(folder), config["seconds"])
    return inputs, meta["last_seconds"] // 30, count


def compare(folders, exes, prices):
    (a, stop, before), (b, end, after) = [inputs(f, e) for f, e in zip(folders, exes, strict=True)]
    if a != b:
        raise ValueError(f"changed opening, scripts or settings in {folders}")
    seed, = a[0]["seeds"]
    until = min(stop, end)
    if until < 1:
        raise ValueError(f"seed {seed} has no common interval")
    pair = [bank.row(f, seed, name, until, prices) for f, name in zip(folders, bank.POLICIES, strict=True)]
    if any(pair[0][k] != pair[1][k] for k in ("first_sample_ms", "last_sample_ms")):
        raise ValueError(f"seed {seed} has unequal sample times")
    print(f"seed {seed} checked {before} + {after} ticks", file=sys.stderr)
    for seat in (1, 2):
        for row, folder, label in zip(pair, folders, ("control", "living"), strict=True):
            yield territory.describe(row, folder / "game.log", seat, label, withdrawals=True,
                                     metal=True, fishing=True, supply=True, deposits=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--control-exe", required=True, type=Path)
    parser.add_argument("--exe", required=True, type=Path)
    parser.add_argument("--pair", action="append", type=Path, required=True, nargs=2, metavar=("OLD", "NEW"))
    args = parser.parse_args()
    exes = [bank.duel.copper.digest(f) for f in (args.control_exe, args.exe)]
    if exes[0] == exes[1]:
        parser.error("expected different executables")
    prices = bank.exchange.prices()
    records = [r for pair in args.pair for r in compare(pair, exes, prices)]
    if len({(r["seed"], r["seat"], r["policy"]) for r in records}) != len(records):
        parser.error("duplicate seed")
    writer = csv.DictWriter(sys.stdout, fieldnames=records[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
