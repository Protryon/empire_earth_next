"""Replay with raid rosters or a gold order trace and verify parity with the control."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import copper
import pair


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("overlays", type=Path)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--data", default="open")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--gold", nargs=2, type=int, metavar=("SEED", "SEAT"),
                        help="instead observe gold orders for a single player")
    args = parser.parse_args()
    root = args.bank.resolve()
    args.exe = args.exe.resolve()
    config = json.loads((root / "config.json").read_text())
    base = args.overlays / "incumbent/classic_lua" if "incumbent" in config else None
    if config != copper.configuration(args.exe, args.data, config["seconds"], config["seeds"], incumbent=base):
        raise ValueError("probe needs the same executable, data, AI settings and baseline as the control")
    bank = json.loads((root / "bank.json").read_text())
    if args.gold:
        seed, seat = args.gold
        bank = [row for row in bank if row["seed"] == seed]
        if not bank or seat not in copper.SEATS:
            parser.error("choose a checkpoint seed and seat 2 or 3")
        out = root / f"gold-{seed}-p{seat}"
        pair.prepare(out / "scripts", args.overlays / "gold/classic_lua", copper.duel.ENGINES[seat - 2],
                     common=base)
    else:
        out = root / "probe"
        pair.prepare(out / "scripts", None, common=args.overlays / "probe/classic_lua")

    def replay(row):
        seed = row["seed"]
        src = root / str(seed)
        dest = out / str(seed)
        save = src / "copper.sav"
        if copper.digest(save) != row["sha256"]:
            raise ValueError(f"changed checkpoint for {seed}")
        copper.play(args, seed, dest, out / "scripts", config["seconds"], save)
        copper.check_load(src, dest, row["copper_ms"])
        ticks = copper.compare(src, dest)
        print(seed, ticks, flush=True)
        return dict(seed=seed, ticks=ticks, sha256=row["sha256"])

    with ThreadPoolExecutor(args.jobs) as pool:
        copper.write(out / "checked.json", list(pool.map(replay, bank)))


if __name__ == "__main__":
    main()
