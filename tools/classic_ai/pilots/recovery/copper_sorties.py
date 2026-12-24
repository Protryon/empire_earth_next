"""Link Copper-era Classic raid and town attack rosters to combat on the panel clock."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import raid_parties

KEYS = ("seed", "seat", "offset", "policy", "sample_ms")
SUMS = ("sent", "members", "hits", "incoming", "citizens", "metal_at_work_or_recent",
        "buildings", "lost", "killed", "lost_value", "killed_value", "after_lost",
        "after_lost_value", "after_killed_value", "after_citizens", "after_metal",
        "lost_10s", "lost_to_towers", "by_tile")


def parties(lines, seat, end, pushes):
    """Count the active roster only. Keep survivors at release separate from actual arrivals."""
    for party in raid_parties.measure(lines, seat, end, pushes=pushes, recent_work=True,
                                      returns=True, split_metal=True):
        party["released_alive"] = party.pop("back")
        yield party


def totals(rows):
    withdrawn = [r for r in rows if r["flee_ms"] != ""]
    ended = [r for r in withdrawn if r["released_alive"] != ""]
    return dict(parties=len(rows), contact=sum(r["hits"] > 0 for r in rows),
                hit_citizens=sum(r["citizens"] > 0 for r in rows),
                hit_miners=sum(r["metal_at_work_or_recent"] > 0 for r in rows),
                withdrawn=len(withdrawn), closed=len(ended),
                released_alive=sum(r["released_alive"] for r in ended),
                cutoff=sum(r["why"] == "cutoff" for r in rows),
                before_citizens=sum(r["citizens"] - r["after_citizens"] for r in withdrawn),
                before_metal=sum(r["metal_at_work_or_recent"] - r["after_metal"] for r in withdrawn),
                **{k: sum(r[k] for r in rows) for k in SUMS})


def analyze(root, games, second=None):
    seen = set()
    summary, detail = [], []
    for game in games:
        seat, offset, stop = map(int, (game["seat"], game["offset"], game["sample_ms"]))
        prefix = {k: game[k] for k in KEYS}
        key = game["seed"], seat, offset, game["policy"]
        if key in seen:
            raise ValueError(f"duplicate game {key}")
        seen.add(key)
        bank = second if second is not None and seat == 2 else root
        path = bank / f"rng{game['policy']}{offset:02d}" / game["seed"] / "game.log"
        for role in ("raid", "push"):
            rows = list(parties(panel.audit.LOG.path_lines(path), seat, stop, role == "push"))
            ident = prefix | dict(role=role)
            detail.extend(ident | r for r in rows)
            summary.append(ident | totals(rows))
    return summary, detail


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--second", type=Path, help="root for mirrored seat two games")
    args = parser.parse_args()
    summary, detail = analyze(args.root, panel.stats.read([args.folder/"games.csv"]), args.second)
    panel.write(args.folder/"sorties.csv", summary)
    if detail:
        panel.write(args.folder/"parties.csv", detail)
