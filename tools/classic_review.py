"""Extract blind Classic economy decisions and a separate local answer key from development games."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
import statistics

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ai_scorecard


RES = ("food", "wood", "stone", "gold", "iron")
CHOICES = ("keep_citizen_exemption", "apply_epoch_reserve")


def snapshot(line):
    # Only the current Lua view and controller state belong in the review packet.
    fields = dict(re.findall(r"(\w+)=([^ ]+)", line.split(" | ", 1)[0]))
    idle, *workers = map(int, fields["gat"].split("/"))
    return dict(
        seconds=int(fields["t"]), epoch=int(fields["e"]), advancing=fields["adv"] == "true",
        citizens=int(fields["cit"].split("/")[0]), idle=idle,
        gatherers=dict(zip(RES, workers, strict=True)),
        stock=dict(zip(RES, map(int, fields["stock"].split("/")), strict=True)),
    )


def review(state):
    """Local comparator for a pending Stone advance. The input is a minute sample."""
    if (state["advancing"] and state["epoch"] == 0 and state["seconds"] >= 1200
            and 35 <= state["citizens"] < 50 and state["gatherers"]["food"] <= 10):
        return CHOICES[1]
    return CHOICES[0]


def decisive_winner(report):
    if report["outcome"] == "time-cap":
        return None
    if report["outcome"] == "last-computer-standing" and report["winner"] is not None:
        return report["winner"]
    if report["outcome"] == "game-end":
        winners = [p["index"] for p in report["players"] if not p["human"] and p["index"] in report["winners"]]
        if len(winners) == 1:
            return winners[0]
    raise ValueError(f'unresolved result {report["outcome"]} {report["winners"]}')


def extract(folder, run):
    report = run["report"]
    if run["rc"] or run["lua_errors"]:
        raise ValueError(run["id"])
    trace = folder / "runs" / (run["id"] + ".trace.txt")
    starts = ai_scorecard.start_fields(trace)
    seats = [p for p, fields in starts.items() if fields["engine"] == "classic_lua"]
    if len(seats) != 1 or len(starts) != 2:
        raise ValueError(f'expected one Classic and one opponent in {run["id"]}')
    seat = seats[0]
    players = {str(p["index"]): p for p in report["players"] if not p["human"]}
    classic = players.pop(seat)
    opponent, = players.values()
    if any("strength" not in p or "value" not in p for p in (classic, opponent)):
        raise ValueError("missing mixed score components")
    epochs = report["epoch_ms"][seat]
    opponent_name = starts[str(opponent["index"])]["engine"]
    winner = decisive_winner(report)
    mixed = ai_scorecard.mixed_share(classic, opponent)
    row = dict(map=run["map"], size=run["size"], seed=run["seed"], seat=int(seat),
               opponent=opponent_name, outcome=report["outcome"],
               citizens_lost=ai_scorecard.losses(trace).get(seat, (0, 0))[1],
               winner=winner, mixed=mixed, score=mixed if winner is None else float(winner == int(seat)),
               epoch_ms=epochs, army=classic["army"], strength=classic["strength"], citizens=classic["citizens"],
               low_food_samples=0, zero_iron_samples=0, triggered=False)
    events = []
    with trace.open() as lines:
        for line in lines:
            if f" p{seat} next next.print " not in line:
                continue
            if "food_test " in line:
                row["triggered"] = True
            if "classic_lua t=" not in line:
                continue
            state = snapshot(line)
            if not state["advancing"]:
                continue
            if state["epoch"] == 1 and state["gatherers"]["iron"] == 0:
                row["zero_iron_samples"] += 1
            if state["epoch"] != 0:
                continue
            if state["gatherers"]["food"] <= 10:
                row["low_food_samples"] += 1
            if state["seconds"] >= 1200 and 35 <= state["citizens"] < 50:
                events.append(state)
    # Keep one position per game. Prefer the first low-food decision if one occurs.
    if not events:
        return row, None
    state = next((v for v in events if review(v) == CHOICES[1]), events[0])
    packet = dict(state=state, choices=CHOICES)
    packet["id"] = hashlib.sha256(json.dumps(packet, sort_keys=True).encode()).hexdigest()
    row.update(packet_id=packet["id"], scripted_choice=review(state))
    return row, packet


def paired_scores(base, candidate):
    """Average the two seat differences per seed. Reject incomplete or duplicated games."""
    def index(rows):
        result = {}
        for row in rows:
            key = tuple(row[k] for k in ("map", "size", "opponent", "seed", "seat"))
            if key in result:
                raise ValueError(f"duplicate game {key}")
            result[key] = row["score"]
        return result

    old, new = index(base), index(candidate)
    if not old or old.keys() != new.keys():
        raise ValueError("unmatched candidate games")
    pairs = {}
    for key, score in new.items():
        pairs.setdefault(key[:-1], {})[key[-1]] = score - old[key]
    if any(set(seats) != {2, 3} for seats in pairs.values()):
        raise ValueError("both computer orders required")
    return {key: statistics.mean(seats.values()) for key, seats in pairs.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bench", type=Path)
    parser.add_argument("--baseline", type=Path, help="compare against another bench with the same settings")
    args = parser.parse_args()
    rows, packets = [], {}
    current = json.loads((args.bench / "results.json").read_text())["runs"]
    for run in current:
        row, packet = extract(args.bench, run)
        rows.append(row)
        if packet:
            packets[packet["id"]] = packet
        ages = " ".join(f"{ms/60000:.1f}" for ms in row["epoch_ms"][1:] if ms >= 0)
        print(f'{row["seed"]} p{row["seat"]} mixed={row["mixed"]:.3f} army={row["army"]} '
              f'lost={row["citizens_lost"]} low_food={row["low_food_samples"]} zero_iron={row["zero_iron_samples"]} '
              f'triggered={row["triggered"]} epochs={ages}')
    if not rows:
        raise ValueError("empty bench")
    (args.bench / "classic-key.json").write_text(json.dumps(rows, indent=2) + "\n")
    (args.bench / "classic-positions.json").write_text(json.dumps([packets[k] for k in sorted(packets)], indent=2) + "\n")
    print(f"{len(packets)} distinct positions from {len(rows)} games")
    wins = sum(r["winner"] == r["seat"] for r in rows)
    capped = sum(r["outcome"] == "time-cap" for r in rows)
    print(f"Classic wins={wins} losses={len(rows) - wins - capped} capped={capped} "
          f"mean score={statistics.mean(r['score'] for r in rows):.4f}")
    if args.baseline:
        baseline = json.loads((args.baseline / "results.json").read_text())["runs"]
        settings = ("map", "size", "seed", "engine", "difficulty", "ai", "cheats", "personality", "sets")
        def setup(run):
            return [run[k] for k in settings] + [run["report"]["setup"]]
        if sorted(map(setup, baseline), key=str) != sorted(map(setup, current), key=str):
            raise ValueError("game settings differ")
        scores = paired_scores([extract(args.baseline, run)[0] for run in baseline], rows)
        for key, delta in sorted(scores.items()):
            print(f"{key} delta={delta:+.4f}")
        print(f"Mean paired change {statistics.mean(scores.values()):+.4f}")


if __name__ == "__main__":
    main()
