"""Check the fishing upgrade trials and report the changed Classic seat."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import extension_rows
import game_log
import local_bank
import recovery
import territory_rows

FISHING = {2000, 4005, 8090, 11090, 13098}
IMPERIAL = 7


def orders(lines, start, end):
    """Keep accepted queue increases and check surplus deletions against actual losses."""
    boats = Counter()
    surplus, deleted, deaths = (Counter() for _ in range(3))
    hired = off_map = wood = enemy = 0
    for line in lines:
        if not line.startswith("EE-AI ") or " p2 next " not in line:
            continue
        ms = int(line.split()[1])
        if not start <= ms <= end:
            continue
        order = recovery.accepted_train(line, 2)
        if order:
            _, tech, n = order
            if tech in FISHING:
                boats[tech] += n
            elif tech == 1074:
                hired += n
        elif " army.kill citizens=" in line:
            surplus[ms] += int(game_log.kv(line)["citizens"])
        elif " next.cmd delete " in line:
            fields = game_log.kv(line)
            if fields["result"] == "ok":
                deleted[ms] += int(fields["n"])
        elif " next.death unit=citizen " in line:
            if game_log.off_map_citizen(line):
                off_map += 1
                continue
            fields = game_log.kv(line)
            deaths[ms] += 1
            wood += fields["now"] == "wood"
            enemy += fields["killer"].startswith("1:")
    for ms, count in surplus.items():
        if deleted[ms] != count or deaths[ms] != count:
            raise ValueError(f"cannot confirm {count} surplus deaths at {ms} ms")
    return dict(tech=next(iter(boats), None), ordered=sum(boats.values()), citizens_ordered=hired,
                batches=len(surplus), deleted=sum(surplus.values()), on_map_loss=sum(deaths.values()),
                on_wood=wood, enemy_credit=enemy, off_map=off_map)


def pair(control, fleet, seconds, epoch=None):
    """Check the map, starting epochs, civilizations, scripts and full sample interval."""
    prices = local_bank.exchange.prices()
    setup = None
    for path, policy in ((control, "control"), (fleet, "fleet")):
        report = local_bank.duel.copper.read_result(path)
        ticks = extension_rows.checked_ticks(path, report, seconds)
        head, players, samples, epochs = local_bank.duel.read(path / "game.log")
        seed = int(head["seed"])
        last = seconds // 30
        start_epoch = 0 if epoch is None else epoch
        if (report["setup"]["game_seconds"] != seconds or seed != report["setup"]["seed"]
                or any(s[0]["epoch"] != start_epoch or max(s) != last for s in samples.values())):
            raise ValueError(f"unexpected opening or duration in {path}")
        start = epochs[2][IMPERIAL] if epoch is None else 0
        row = territory_rows.orient(local_bank.row(path, seed, policy, last, prices), 2)
        end = row["last_sample_ms"]
        opponent = territory_rows.modules(path, 1)
        scripts = territory_rows.modules(path, 2)
        match = report["setup"], head, players, opponent, start, end
        if policy == "control":
            setup, original = match, scripts
        elif setup != match or scripts == original or not (opponent and scripts and original):
            raise ValueError(f"expected a matched change to seat two in {path}")
        audit = orders(extension_rows.events(path), start, end)
        if epoch is not None:
            same = (path / "ticks").read_bytes() == (control / "ticks").read_bytes()
            yield dict(epoch_start=epoch, seat=2, seed=seed, policy=policy, ticks=ticks,
                       control_match=int(same), tech=audit["tech"], ordered=audit["ordered"],
                       peak_boats=max(r["boats"] for r in samples[2].values()),
                       **{k: row[k] for k in ("boats", "fishing_food", "food", "gathered", "workers",
                                             "lost_land", "lost_boats", "army", "epoch", "last_sample_ms")})
        else:
            yield dict(seed=seed, seat=2, policy=policy, imperial_ms=start, last_sample_ms=end,
                       **audit, food_left=samples[2][last]["stock_food"],
                       **{k: row[k] for k in ("lost_land", "land_combat_deaths", "lost_boats", "lost_buildings",
                                             "lost_army", "workers", "boats", "army", "strength", "gathered",
                                             "food", "wood", "military_exchange", "net_advantage",
                                             "enemy_workers", "enemy_army")})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--epochs", type=Path, help="root containing 0..14/{control,fleet} for 30-minute starts")
    mode.add_argument("--imperial", type=Path, nargs=2, metavar=("CONTROL", "FLEET"),
                      help="150-minute Prehistoric starts that reach Imperial together in seat two")
    args = parser.parse_args()
    if args.epochs:
        rows = []
        for age in range(15):
            folder = args.epochs / str(age)
            rows.extend(pair(folder / "control", folder / "fleet", 1800, age))
        if len({r["seed"] for r in rows}) != 1:
            parser.error("use the same map seed for every starting epoch")
    else:
        rows = list(pair(*args.imperial, 9000))
    writer = csv.DictWriter(sys.stdout, list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
