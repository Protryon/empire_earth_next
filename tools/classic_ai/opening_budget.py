"""Trace what happened to iron in both seats of a scored Classic comparison."""

import argparse
from collections import Counter
from hashlib import sha256
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_panel as panel


PURPOSES = ("citizens", "soldiers", "buildings", "techs", "epochs", "boats", "improve", "other")
MINUTES = (45, 60, 75, 90)


def iron(vector):
    _, _, _, _, ore = vector.split("/")
    return int(ore)


def observe(lines, end):
    """Use the first census at each boundary and only earlier cash flows."""
    totals = {(seat, minute): Counter() for seat in (1, 2) for minute in MINUTES}
    stocks, records = {}, {}
    limit = MINUTES[-1] * 60000
    for line in lines:
        if " sample epoch=" not in line and " - deposit " not in line and " cp spend " not in line:
            continue
        channel, at, player, body = line.split(maxsplit=3)
        if player not in ("p1", "p2") or channel not in ("EE-GAME", "EE-AI"):
            continue
        seat, at = int(player[1:]), int(at)
        if at >= end or at >= limit + 1000:
            break
        minute, offset = divmod(at, 60000)
        if body.startswith("sample epoch="):
            if offset >= 1000 or minute not in (0, *MINUTES):
                continue
            data = panel.duel.game_log.kv(body)
            stock = iron(data["stock"])
            if minute == 0:
                stocks[seat] = stock
                continue
            if (seat, minute) in records:
                raise ValueError(f"duplicate census for player {seat} at minute {minute}")
            ledger = totals[seat, minute]
            if seat not in stocks or not ledger["reports"]:
                raise ValueError(f"missing opening stock or spending trace for player {seat}")
            payments = {kind: ledger[kind] for kind in PURPOSES}
            spent = sum(payments.values())
            growth = stock - stocks[seat]
            records[seat, minute] = dict(
                epoch=int(data["epoch"]), workers=int(data["citizens"]) - int(data["boats"]),
                army=int(data["army"]), iron_crew=iron(data["gather"]), stock=stock,
                growth=growth, delivered=ledger["iron"], **payments, spent=spent,
                residual=ledger["iron"] - spent - growth)
        elif body.startswith("- deposit "):
            data = panel.duel.game_log.kv(body)
            if data["res"] == "6":
                for stop in MINUTES:
                    if minute < stop:
                        totals[seat, stop]["iron"] += int(data["amount"])
        elif body.startswith("cp spend "):
            data = panel.duel.game_log.kv(body.partition(" |")[0])
            paid = {kind: iron(data[kind]) for kind in PURPOSES}
            for stop in MINUTES:
                if minute < stop:
                    totals[seat, stop].update(paid, reports=1)
    return records


def paired(seed, seat, previous, current):
    """Omit a boundary from both sides when either game has ended."""
    for minute in MINUTES:
        key = seat, minute
        if key not in previous or key not in current:
            continue
        for policy, data in (("previous", previous), ("current", current)):
            yield dict(seed=seed, seat=seat, minute=minute, policy=policy, **data[key])


def collect(root, games):
    """Use the same slots and trajectory hashes as the scored comparison."""
    rows = []
    for seed in sorted({game["seed"] for game in games}):
        selected = [game for game in games if game["seed"] == seed and game["opponent"] != "anchor"]
        slots = {(row["seat"], row["opponent"]): row for row in selected}
        if len(slots) != len(selected) or set(slots) != set(panel.PRIOR_SLOTS):
            raise ValueError(f"missing or duplicate comparison on map {seed}")
        with panel.map_folder(root / "games" / str(seed), prior_only=True) as folder:
            results = {}
            for (seat, role), row in slots.items():
                directory = folder / f"{seat}-{role}"
                ticks = (directory / "ticks").read_bytes()
                if row["result"] == "error" or sha256(ticks).hexdigest() != row["trajectory"]:
                    raise ValueError(f"failed or mismatched game on map {seed}, seat {seat} vs {role}")
                results[seat, role] = observe(panel.duel.game_log.path_lines(directory / "game.log"), row["end_ms"])
            for seat in (1, 2):
                rows.extend(paired(seed, seat, results[1, "mirror"], results[seat, "prior"]))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="same directory as release_panel.py")
    parser.add_argument("games", type=Path, help="scored games.csv")
    parser.add_argument("output", type=Path, help="new CSV for both seats at each shared minute")
    args = parser.parse_args()
    rows = collect(args.root, panel.read_games(args.games))
    if not rows:
        parser.error("no shared opening censuses")
    panel.write(args.output, rows)


if __name__ == "__main__":
    main()
