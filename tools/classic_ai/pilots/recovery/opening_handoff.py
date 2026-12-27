"""Compare two Classic openings with both follow-up policies at one common game time."""
import argparse
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import local_bank
import territory_rows

duel = local_bank.duel
TOTALS = ("deposited", "military_cost", "worker_cost", "support_cost", "land_combat_deaths",
          "lost_buildings", "raids_sent")
SNAPSHOT = ("workers", "boats", "army", "epoch", "towers")
SIDES = ("", "enemy_")


def combine(opening, later, continuous, resumed, changed):
    """Add the inherited bill once. Count live units only in the branch being evaluated."""
    if len({row["sample_ms"] for row in (continuous, resumed, changed)}) != 1:
        raise ValueError("mismatched scoring times")
    answer = dict(opening=opening, later=later, sample_ms=changed["sample_ms"],
                  end_ms=changed["end_ms"], result=changed["result"])
    net = []
    for prefix in SIDES:
        for key in TOTALS:
            field = prefix + key
            inherited = continuous[field] - resumed[field]
            if inherited < 0:
                raise ValueError(f"negative inherited {field}")
            answer[field] = inherited + changed[field]
        for key in SNAPSHOT:
            field = prefix + key
            if continuous[field] != resumed[field]:
                raise ValueError(f"unchanged replay differs in {field}")
            answer[field] = changed[field]
        net.append(answer[prefix + "deposited"] - sum(
            answer[prefix + kind + "_cost"] for kind in ("military", "worker", "support")))
    answer["deposit_net_advantage"] = net[0] - net[1]
    # An income-adjusted exchange must be recomputed from the combined totals.
    answer.update(local_bank.exchange.strategic_exchange(
        answer["deposited"], answer["enemy_deposited"], answer["military_cost"], answer["enemy_military_cost"]))
    return answer


def account(folder, seed, seat, end, prices, *, resumed):
    path = folder / "game.log"
    head, players, series, epochs = duel.read(path, resumed=resumed)
    index = end // 30000
    if int(head["seed"]) != seed or series[1].get(index, {}).get("ms") != end:
        raise ValueError(f"missing common sample in {folder}")
    row = local_bank.position(folder, seed, "trial", index, prices, players, series, epochs)
    row = territory_rows.orient(row, seat)
    row.update(territory_rows.deliveries(duel.game_log.path_lines(path), seat, end, row))
    return dict(row, sample_ms=end)


def details(trial):
    config, seed, first, last = arrivals.source(trial)
    seat = config["candidate_seat"]
    if seat not in (1, 2) or config.get("control_seat", seat) != seat:
        raise ValueError(f"changed seats in {trial}")
    original = Path(config["source"])
    control = territory_rows.control_folder(config)
    setup = json.loads((original / "config.json").read_text())
    if setup["seeds"] != [seed] or setup.get("candidate_seat", 1) != seat:
        raise ValueError(f"wrong source for {trial}")
    setup.pop("candidate")
    return dict(seed=seed, seat=seat, at=config["checkpoint"]["at_ms"], first=first, last=last,
                setup=setup, original=original, control=control, trial=trial)


def validate(left, right):
    for key in ("seed", "seat", "at", "first", "setup"):
        if left[key] != right[key]:
            raise ValueError(f"unmatched handoff {key}")
    seat = left["seat"]
    for a, b in ((left, right), (right, left)):
        for player in (seat, 3 - seat):
            if territory_rows.modules(a["original"], player) != territory_rows.modules(b["trial"], player):
                raise ValueError("expected opposite policies on the same seat")
    for player in (seat, 3 - seat):
        same = territory_rows.modules(left["original"], player) == territory_rows.modules(right["original"], player)
        if same == (player == seat):
            raise ValueError("expected one changed policy and a fixed opponent")


def crossover(forward, reverse, labels, prices):
    left, right = details(forward), details(reverse)
    validate(left, right)
    seed, seat = left["seed"], left["seat"]
    end = min(left["last"], right["last"])
    for item, opening, alternative in ((left, *labels), (right, *reversed(labels))):
        continuous, control, trial = [account(item[key], seed, seat, end, prices, resumed=key != "original")
                                      for key in ("original", "control", "trial")]
        if any(continuous[k] != control[k] for k in ("end_ms", "result")):
            raise ValueError(f"wrong reference replay in {item['control']}")
        for later, branch in ((opening, control), (alternative, trial)):
            row = combine(opening, later, continuous, control, branch)
            yield dict(seed=seed, seat=seat, switch_ms=item["at"], **row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--labels", nargs=2, required=True, metavar=("A", "B"))
    parser.add_argument("--pair", type=Path, nargs=2, action="append", required=True, metavar=("A_TO_B", "B_TO_A"))
    args = parser.parse_args()
    if len(set(args.labels)) != 2 or not all(args.labels):
        parser.error("two distinct policy labels required")
    output, seen = [], set()
    prices = local_bank.exchange.prices()
    for forward, reverse in args.pair:
        group = list(crossover(forward, reverse, args.labels, prices))
        seed = group[0]["seed"]
        if seed in seen:
            parser.error(f"repeated seed {seed}")
        seen.add(seed)
        output.extend(group)
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=output[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(output)


if __name__ == "__main__":
    main()
