"""Compare purchases, losses and surviving armies for two Classic trials on the same maps."""

import argparse
from contextlib import ExitStack
import csv
from hashlib import file_digest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_panel as release
import stockpiles

FIELDS = (
    "seed", "seat", "policy", "sample_ms", "end_ms", "result", "epoch", "workers", "army", "strength",
    "lost_army", "lost_buildings", "land_combat_deaths", "military_cost", "enemy_military_cost",
    "military_exchange", "relative_military_exchange", "deposited_food", "deposited_wood",
    "deposited_gold", "deposited_iron", "deposited_stone", "stored", "stored_wood", "net_less_stored",
)


def after_losses(row, citizen_price):
    """Subtract the listed cost of casualties. This does not price remaining assets."""
    used = sum(row["deposited_" + key] for key in release.duel.RESOURCES) - row["stored"]
    deaths = row["land_combat_deaths"]
    if min(used, deaths, row["military_cost"]) < 0 or citizen_price <= 0:
        raise ValueError("invalid price, loss count or stock adjustment")
    return dict(used=used, citizen_cost=deaths * citizen_price,
                after_losses=used - row["military_cost"] - deaths * citizen_price)


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").digest()


def check_controls(first, second):
    """Require exact scripts, tick history and event history for the unchanged opponents."""
    scripts = release.manifest(first / "scripts")
    if not scripts or scripts != release.manifest(second / "scripts"):
        raise ValueError("reference scripts differ")
    for name in ("ticks", "game.log"):
        if not (first / name).stat().st_size or digest(first / name) != digest(second / name):
            raise ValueError(f"reference {name} differs or is empty")


def settings(root):
    return {(seat, role): release.expected(root, role, seat) for seat, role in release.PRIOR_SLOTS}


def check_map(folder, seed, specs):
    configs = [release.settings(folder / f"{seat}-{role}", seed, seat, specs[seat, role])
               for seat, role in release.PRIOR_SLOTS]
    config = configs[0]
    if any(other != config for other in configs[1:]):
        raise ValueError(f"{seed} inconsistent settings")
    # The checkout hash includes the candidate. The manifest for
    # each staged player has already been checked against its source.
    overlay = dict(pair.split("=", 1) for pair in config["overlay"].split())
    del overlay["ai"]
    return dict(config, overlay=overlay)


def purchases(folder, row, seat, label, prices):
    panel = release.panel
    score = panel.exchange_row(row, folder, seat, label, prices)
    score.update(stockpiles.score(score, folder))
    book = stockpiles.Spending(score["sample_ms"])
    for _ in book.observe(release.duel.game_log.path_lines(folder / "game.log")):
        pass
    result = {key: score[key] for key in FIELDS}
    result.update(book.purchases(seat))
    result.update(after_losses(result, prices["citizen"]))
    return result


def compare(first, second, seed, prices, *, seconds=None):
    """Read the two mirror games and both matched replacements on a common clock per seat."""
    check_controls(first / "1-mirror", second / "1-mirror")
    for seat in (1, 2):
        folders = [(root / "1-mirror", root / f"{seat}-prior") for root in (first, second)]
        limit = min(release.read(path / "economy.json")["last_seconds"] for pair in folders for path in pair)
        if seconds is not None:
            limit = min(limit, seconds)
        pairs = [release.bank.paired_folders(*pair, seed, prices, at_seconds=limit, candidate_seat=seat)
                 for pair in folders]
        clocks = {row["last_sample_ms"] for pair in pairs for row in pair}
        if len(clocks) != 1:
            raise ValueError(f"{seed} seat {seat} inconsistent sample clocks")
        for label, which, changed in (("reference", 0, 0), ("first", 0, 1), ("second", 1, 1)):
            yield purchases(folders[which][changed], pairs[which][changed], seat, label, prices)


def games(roots, seeds, *, seconds=None):
    prices = release.bank.exchange.prices()
    expected = [settings(root) for root in roots]
    for seed in seeds:
        with ExitStack() as stack:
            folders = [stack.enter_context(release.map_folder(root / "games" / str(seed), prior_only=True))
                       for root in roots]
            a, b = (check_map(folder, seed, spec) for folder, spec in zip(folders, expected, strict=True))
            if a != b:
                raise ValueError(f"{seed} experiments used different settings")
            yield from compare(*folders, seed, prices, seconds=seconds)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trials", type=Path, nargs=2, help="frozen release comparison directories")
    parser.add_argument("--seeds", type=int, nargs="+", required=True)
    parser.add_argument("--minutes", type=int, help="optional earlier common cutoff")
    args = parser.parse_args()
    if args.minutes is not None and args.minutes < 1:
        parser.error("a minute or more is required")
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("repeated seed")
    try:
        result = list(games(args.trials, args.seeds, seconds=args.minutes and args.minutes * 60))
    except (OSError, ValueError, KeyError) as exc:
        parser.error(str(exc))
    writer = csv.DictWriter(sys.stdout, result[0].keys(), lineterminator="\n")
    writer.writeheader()
    writer.writerows(result)


if __name__ == "__main__":
    main()
