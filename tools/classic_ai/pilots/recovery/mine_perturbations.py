"""Check matched withdrawals, including the original crew, clocks, draw point and changed script."""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_rolls as rolls
import mine_returns as mines

check = mines.stops.town.joined_fights


def verified(root, plain, replay, count):
    seed, seat, at = plain["seed"], int(plain["seat"]), int(plain["at_ms"])
    before, after = [root / seed / f"{seat}-{row['policy']}" for row in (plain, replay)]
    ticks = [(folder / "ticks").read_bytes().splitlines() for folder in (before, after)]
    check.verify_ticks(*ticks, at)
    if not before.samefile(after):
        source, active = [json.loads((folder / "config.json").read_text()) for folder in (before, after)]
        expected = dict(source["candidate"] or source["common"])
        file, hook = rolls.HOOKS["flee"]
        payload = rolls.source(before, seat, file, "lib/groups.lua" in expected)
        if sha256(payload).hexdigest() != expected[file]:
            raise ValueError("inconsistent original script")
        changed = rolls.alter(payload, hook, at, count)
        expected[file] = sha256(changed).hexdigest()
        if active["candidate"] != expected or rolls.source(after, seat, file, "lib/groups.lua" in expected) != changed:
            raise ValueError("wrong draw point or other script changes")
        for key in ("candidate", "seconds"):
            source.pop(key)
            active.pop(key)
        if source != active:
            raise ValueError("different simulator settings or common policy")
    elif count:
        raise ValueError("expected an extra draw")
    return list(mines.stops.game_log.path_lines(after / "game.log"))


def rows(root, baseline, panel, count, prices):
    pairs = mines.stops.town.town_traffic.paired(panel)
    expected = set(baseline)
    for a, b in zip(pairs, pairs, strict=True):
        key = a["seed"], a["seat"]
        expected.remove(key)
        originals = baseline[key]
        at = int(originals[1]["at_ms"])
        logs = [verified(root, orig, row, count) for orig, row in zip(originals, (a, b), strict=True)]
        draws = check.draws(logs, int(a["seat"]), at, count) if count else ()
        for row in mines.measure(root, a, b, prices, (600, 1200, 2400)):
            if row["at_ms"] != at or row["crew"] != originals[1]["crew"] or row["site"] != originals[1]["site"]:
                raise ValueError("different withdrawal time, site or crew")
            yield dict(extra=count, draws=" ".join(map(str, draws)), **row)
    if expected:
        raise ValueError("missing withdrawal pair")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("reference", type=Path, help="original paired mine_returns report")
    p.add_argument("output", type=Path)
    p.add_argument("--panel", nargs=2, metavar=("EXTRA", "CSV"), required=True, action="append")
    args = p.parse_args()
    with args.reference.open() as f:
        original = list(csv.DictReader(f))
    baseline = {}
    for a, b in zip(original[::2], original[1::2], strict=True):
        if b["at_ms"]:
            key = b["seed"], b["seat"]
            if key in baseline or a["policy"] != b["control"] or b["policy"] != b["trial"]:
                p.error("expected one control and trial per seed")
            baseline[key] = a, b
    prices = mines.stops.town.exchange.prices()
    results, seen = [], set()
    for n, path in args.panel:
        count = int(n)
        if count in seen or not 0 <= count <= 10:
            p.error("expected a distinct draw count from zero to ten")
        seen.add(count)
        with Path(path).open() as f:
            panel = [r for r in csv.DictReader(f) if (r["seed"], r["seat"]) in baseline]
        results.extend(rows(args.root, baseline, panel, count, prices))
    if not results:
        p.error("no withdrawals")
    with args.output.open("x", newline="") as out:
        fields = dict.fromkeys(k for row in results for k in row)
        w = csv.DictWriter(out, fieldnames=fields, lineterminator="\n")
        w.writeheader()
        w.writerows(results)


if __name__ == "__main__":
    main()
