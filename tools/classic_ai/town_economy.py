"""Compare playtest and simulated towns on the same 30-second census clock."""

import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import local_bank

game_log = local_bank.duel.game_log
RESOURCES = ("food", "wood", "stone", "gold", "iron")
STEP = 30_000
WINDOW = 300_000


def observations(lines, seat, through, fish, opponents=()):
    """Return stock credits, collection, mean crews and point-in-time censuses.

    The interval counter got includes refunds. Keep it for old logs
    alongside the separate cumulative collection series. Deposit
    traces identify individual workers and stores, but can be absent
    and do not cover every automatic source.

    Keep missing AI-only measurements blank. Count each paying boat and
    boosted store once in the preceding five minutes, even if now gone.
    A boosted receipt includes the base load. It isn't the bonus alone.
    """
    player = f"p{seat}"
    if seat in opponents or any(p <= 0 for p in opponents):
        raise ValueError("choose opponents other than the measured seat or Gaia")
    rivals = tuple(f"{p}:" for p in opponents)
    starting_stock = None
    kills = mine_deaths = 0
    has_orders = False
    snapshot = 0
    credits = Counter()
    deliveries = Counter()
    known_boats = True
    boats = {}
    stores = {"gold": {}, "iron": {}}
    pending = None
    losses = 0
    gatherers = []
    for line in lines:
        if not line.startswith(("EE-AI ", "EE-GAME ")):
            continue
        parts = line.split(None, 3)
        if len(parts) != 4 or parts[2] != player:
            continue
        channel, at, _, msg = parts
        if pending:
            # The census writes the field census immediately afterwards,
            # if available. Use that exact observation for either player.
            if channel == "EE-GAME" and int(at) == pending["sample_ms"] and msg.startswith("fields "):
                fields = game_log.kv(msg)
                pending.update(granaries=int(fields["granaries"]), plots=int(fields["built"]),
                               staffed=int(fields["staffed"]), unfinished=int(fields["unfinished"]))
            yield pending
            if pending["minute"] == through:
                return
            pending = None
        if channel == "EE-AI":
            if rivals and msg.startswith("next next."):
                has_orders = True
                if msg.startswith("next next.death ") and not game_log.off_map_citizen(msg):
                    death = game_log.kv(msg.partition(" |")[0])
                    if (death["unit"] in ("citizen", "female_citizen")
                            and death["killer"].startswith(rivals)):
                        kills += 1
                        mine_deaths += death["doing"] in ("gold", "iron", "stone")
            if msg.startswith("- deposit "):
                d = game_log.kv(msg.partition(" |")[0])
                resource = int(d["res"])
                if not 2 <= resource <= 6:
                    continue
                kind = RESOURCES[resource - 2]
                amount = int(d["amount"])
                deliveries[kind] += amount
                if amount > 0 and kind == "food" and "cls" not in d:
                    known_boats = False
                if amount > 0 and kind == "food" and d.get("cls") in fish:
                    boats[d["unit"]] = int(at)
                    deliveries["fish"] += amount
                if amount > 0 and kind in stores:
                    deliveries[kind + "_carried"] += int(d["carried"])
                    if float(d["bonus"]) >= 0.25:
                        stores[kind][d["store"]] = int(at)
                        deliveries[kind + "_boosted"] += amount
            continue
        if not msg.startswith("sample epoch="):
            continue
        at = int(at)
        if not 0 <= at - STEP * snapshot < 1000:
            raise ValueError(f"expected census {snapshot} for {player}, got {at} ms")
        snapshot += 1
        d = game_log.kv(msg)
        if rivals and starting_stock is None:
            starting_stock = [int(x) for x in d["stock"].split("/")]
        loads = [int(x) for x in d["got"].split("/")]
        credits.update(dict(zip(RESOURCES, loads, strict=True)))
        losses += int(d["lost"].split("/")[0])
        minute = at // 60_000
        if minute > through:
            break
        if minute and minute % 15 == 0 and at % 60_000 < STEP:
            traces = dict(fish=None, boats_paid_5=None)
            if deliveries and known_boats:
                traces.update(fish=deliveries["fish"],
                              boats_paid_5=sum(at-WINDOW < t <= at for t in boats.values()))
            for kind in stores:
                for key in (kind, kind + "_carried", kind + "_boosted"):
                    traces[key] = deliveries[key] if deliveries else None
                traces[kind + "_stores_5"] = (sum(at-WINDOW < t <= at for t in stores[kind].values())
                                             if deliveries else None)
            totals = {key + "_credits": credits[key] for key in RESOURCES}
            raw = d.get("collected_total")
            collected = [int(n) for n in raw.split("/")] if raw is not None else [None] * len(RESOURCES)
            totals.update((key + "_collected", n) for key, n in zip(RESOURCES, collected, strict=True))
            total = sum(collected) if raw is not None else None
            totals.update(total_credits=sum(credits.values()), total_collected=total)
            crew = {key + "_crew": round(sum(v[i] for v in gatherers) / len(gatherers), 2)
                    for i, key in enumerate(RESOURCES)}
            pending = dict(seat=seat, minute=minute, sample_ms=at, epoch=int(d["epoch"]),
                           land=int(d["citizens"]) - int(d["boats"]), boats=int(d["boats"]),
                           army=int(d["army"]), towers=int(d["towers"]), worker_losses=losses,
                           strength=int(d["strength"]), stock=d["stock"], **totals, **crew, **traces,
                           granaries=None, plots=None, staffed=None, unfinished=None)
            if rivals:
                current = map(int, d["stock"].split("/"))
                growth = sum(max(0, x - y) for x, y in zip(current, starting_stock, strict=True))
                # Discount growth resource by resource. A shrinking
                # food stock cannot make unspent wood productive.
                pending.update(credits_less_growth=sum(credits.values()) - growth,
                               used=total - growth if total is not None else None,
                               workers_killed=kills if has_orders else None,
                               mine_deaths=mine_deaths if has_orders else None)
            gatherers.clear()
        gatherers.append([int(x) for x in d["gather"].split("/")])
    if pending:
        yield pending


def rematch_setup(lines):
    """Return the logged opening even when an AI replaces the local human."""
    start = {}
    towns, upgrades, caps = {}, {}, {}
    for line in lines:
        if not line.startswith(("EE-GAME ", "EE-AI ")):
            continue
        channel, at, who, msg = line.split(None, 3)
        if int(at) > STEP:
            break
        if channel == "EE-AI":
            if msg.startswith("cp stats ") and who not in caps:
                info = game_log.kv(msg)
                caps[who] = (int(info["limit"]), int(info["cap"]))
        elif who == "p0" and msg.startswith("start "):
            start = game_log.kv(msg)
        elif msg.startswith("sample ") and who not in towns:
            info = game_log.kv(msg)
            towns[who] = (info["epoch"], info["stock"])
        elif msg.startswith(("player ", "civ ")):
            traits = game_log.kv(msg).get("upgrades", "-")
            if traits != "-":
                upgrades[who] = sorted(traits.split(","))
    keys = ("map", "size", "difficulty", "players", "seed", "local")
    if not all(k in start for k in keys):
        raise ValueError("missing game setup")
    seats = {f"p{i}" for i in range(1, int(start["players"]))}
    local = "p" + start["local"]
    if local not in seats or len(seats) < 2 or towns.keys() != seats or upgrades.keys() != seats:
        raise ValueError("missing opening stock or civilization upgrades")
    # The local human has no cp stats. Match the opponents' actual
    # limits and working caps rather than inferring them from map size.
    caps.pop(local, None)
    if caps.keys() != seats - {local}:
        raise ValueError("missing opponent population limits")
    return {**{k: start[k] for k in keys}, "towns": towns, "upgrades": upgrades, "population": caps}


def check_rematch(reference, replay):
    before, after = rematch_setup(reference), rematch_setup(replay)
    for key, value in before.items():
        if after[key] != value:
            raise ValueError(f"rematch {key} mismatch: {value} vs {after[key]}")


def paired_rows(folder, through):
    """Read a scored panel. Only compare a seat at boundaries both games reached."""
    import release_panel

    fish = local_bank.fishing_classes()
    for game in sorted(folder.iterdir()):
        if not game.name.isdecimal() or not game.is_dir():
            continue
        with release_panel.map_folder(game, prior_only=True) as root:
            for seat in (1, 2):
                before = observations(game_log.path_lines(root / "1-mirror" / "game.log"), seat, through, fish)
                after = observations(game_log.path_lines(root / f"{seat}-prior" / "game.log"), seat, through, fish)
                for a, b in zip(before, after):
                    if a["minute"] != b["minute"]:
                        raise ValueError("misaligned town censuses")
                    if a["minute"] >= 45:
                        yield dict(seed=int(game.name), policy="previous", **a)
                        yield dict(seed=int(game.name), policy="current", **b)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path, help="game.log or a validated panel's games directory")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--panel", action="store_true", help="pair mirror and prior games from minute 45")
    mode.add_argument("--reference", type=Path, help="require a matching playtest opening and opponent limits")
    parser.add_argument("--opponent", type=int, action="append", default=[],
                        help="single log only, include stock-adjusted collection, credits and kills by the specified opponent. Repeat for multiple opponents")
    parser.add_argument("--seat", type=int, default=1)
    parser.add_argument("--through", type=int, default=90, help="last 15-minute boundary")
    args = parser.parse_args()
    if args.through < 15 or args.through % 15:
        parser.error("choose a positive multiple of 15 minutes")
    if args.panel:
        if args.opponent:
            parser.error("use --opponent with a single log")
        if args.through < 45:
            parser.error("panel reporting starts at 45 minutes")
        rows = paired_rows(args.path, args.through)
    else:
        if args.reference:
            check_rematch(game_log.path_lines(args.reference), game_log.path_lines(args.path))
        rows = observations(game_log.path_lines(args.path), args.seat, args.through,
                            local_bank.fishing_classes(), args.opponent)
    writer = None
    for row in rows:
        if writer is None:
            writer = csv.DictWriter(sys.stdout, row, lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)
    if not writer:
        parser.error("no complete 15-minute window")


if __name__ == "__main__":
    main()
