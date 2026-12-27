"""Follow the first matched Classic assault given more time by strategy."""
import argparse
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_parties as parties


def decision(left, right, seat, end):
    """Require the complete prefix, including every roster and intervening order."""
    for i, (a, b) in enumerate(zip_longest(left, right, fillvalue="")):
        if a == b:
            if a.startswith(f"EE-GAME {end} p{seat} sample "):
                return None
            continue
        fields = b.split()
        if len(fields) >= 3 and fields[0] == "EE-AI" and fields[1].isdecimal():
            ms = int(fields[1])
            prefix = f"EE-AI {ms} p{seat} next next.print classic_lua "
            if ms <= end and a.startswith(prefix+"army.push back why=bled ") and b.startswith(prefix+"army.press "):
                before, after = (parties.game_log.kv(line) for line in (a, b))
                if (before["own"], before["foe"], before["alive"]) != (after["power"], after["foe"], after["n"]):
                    raise ValueError(f"unequal forces at {ms}")
                return dict(prefix_lines=i, decision_ms=ms, group=after["id"], floor=int(after["floor"]),
                            army=int(after["army"]), at_risk=int(after["n"]), power=int(after["power"]),
                            resistance=int(after["foe"]))
        raise ValueError(f"unexpected earlier difference at line {i+1}")
    raise ValueError("missing sample or decision")


def column(lines, seat, end, choice):
    rows = parties.measure(lines, seat, end, pushes=True, returns=True, recent_work=True, participation=True)
    for row in rows:
        if row["group"] == choice["group"]:
            if row["sent"] != row["members"] or row["at_ms"] > choice["decision_ms"]:
                raise ValueError("incomplete assault roster")
            if row["why"] == "cutoff" or row["by_tile"]:
                raise ValueError("unresolved assault or ambiguous victims")
            return dict(row, raw_trade=row["killed_value"] - row["lost_value"])
    raise ValueError("no record of chosen assault")


def paired(root, before, after):
    if any(before[k] != after[k] for k in ("seed", "seat", "sample_ms")):
        raise ValueError("unpaired map, seat or observation time")
    seat, end = int(before["seat"]), int(before["sample_ms"])

    def lines(r):
        path = root / r["seed"] / f'{seat}-{r["policy"]}' / "game.log"
        return parties.game_log.path_lines(path)

    choice = decision(lines(before), lines(after), seat, end)
    if choice is None:
        return
    a, b = (column(lines(r), seat, end, choice) for r in (before, after))
    if (a["at_ms"] != b["at_ms"] or a["sent"] != b["sent"] or a["retreat"] != "bled"
            or a["at_ms"] + a["flee_ms"] != choice["decision_ms"]):
        raise ValueError("wrong return order")
    for r, party in ((before, a), (after, b)):
        yield dict(seed=r["seed"], seat=seat, policy=r["policy"], **choice) | party


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("panel", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.panel.open(newline="") as source:
        panel = list(csv.DictReader(source))
    rows = [r for a, b in zip(panel[::2], panel[1::2], strict=True) for r in paired(args.runs, a, b)]
    if not rows:
        parser.error("no changed withdrawals")
    with args.output.open("x", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
