"""Revisit Classic raid targets with paired Copper rolls and actual metal receipts."""
import argparse
from collections import Counter
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import raid_parties

PARTY = re.compile(r"next next\.print classic_lua party\.mixed id=(\d+) miners=(\d+) workers=(\d+) ")
ATTACK = re.compile(r"next next\.cmd attack n=(\d+) a=(\d+) ")
KEY = ("seed", "seat", "policy", "offset", "sample_ms")


def targeting(lines, seat, start, end):
    """Compare the whole batch of attacks, since destinations can be sorted differently."""
    receipts = {}
    targets = Counter()
    opportunities, observed = [], []
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, at, player, body = line.split(" ", 3)
        ms = int(at)
        if player == f"p{seat}":
            if body.startswith("next next.print classic_lua party.mixed "):
                mixed = PARTY.match(body)
                if not mixed or not 0 < int(mixed[2]) < int(mixed[3]):
                    raise ValueError("invalid miner choice")
                opportunities.append(ms)
                if ms == start:
                    observed.append(f"{mixed[2]}/{mixed[3]}")
            if ms == start and " result=ok " in body and (attack := ATTACK.match(body)):
                targets[attack[2]] += int(attack[1])
        if player != f"p{3-seat}" or not body.startswith("- deposit "):
            continue
        data = panel.audit.LOG.kv(body)
        if start and start-300_000 <= ms < start and int(data["amount"]) > 0:
            receipts[data["unit"]] = data["res"]
    return dict(mixed=sum(ms <= end for ms in opportunities),
                first_mixed_ms=min(opportunities, default=None),
                at_change=opportunities.count(start), marked=" ".join(observed), attackers=sum(targets.values()),
                targets=len(targets),
                on_recent=sum(n for unit, n in targets.items() if receipts.get(unit) in ("5", "6")),
                recent_targets=sum(receipts.get(unit) in ("5", "6") for unit in targets),
                split="/".join(f"{k}={v}" for k, v in sorted(targets.items())))


def aftermath(lines, seat, start, end, split):
    """Follow these target IDs for two minutes, including hits from any friendly force."""
    targets = {item.split("=")[0] for item in split.split("/") if item}
    hits, killed = Counter(), set()
    stop = min(end, start + 120_000) if start is not None else end
    window = max(0, stop - start) if start is not None else 0
    metal = 0
    if window:
        for line in lines:
            if not line.startswith("EE-AI "):
                continue
            _, ms, player, body = line.split(" ", 3)
            if not start < int(ms) <= stop:
                continue
            if player == f"p{seat}" and body.startswith("combat hit "):
                data = panel.audit.LOG.kv(body)
                if data["victim"] in targets and int(data["owner"]) == 3-seat:
                    hits[data["victim"]] += 1
            if player != f"p{3-seat}":
                continue
            if body.startswith("next next.death unit=citizen "):
                data = panel.audit.LOG.kv(body)
                if data["id"] in targets and data["killer"].startswith(f"{seat}:"):
                    killed.add(data["id"])
            if body.startswith("- deposit "):
                data = panel.audit.LOG.kv(body)
                if data["unit"] in targets and data["res"] in ("5", "6"):
                    metal += int(data["amount"])
    return dict(follow_ms=window, targets_hit=len(hits), contact_hits=sum(hits.values()),
                targets_killed=len(killed), targets_metal=metal)


def report(root, seed, offsets, seen, policy="contact"):
    runs = [panel.audit.load(root, seed, arm, mods, i, seen, keep_openings=True)
            for arm, mods in (("home", ()), (policy, ("lib/groups.lua",))) for i in offsets]
    games, extra = panel.score(runs, "home", observation="party.mixed")
    if extra:
        raise ValueError("unexpected extra comparison")
    changes = {r["offset"]: r for r in games if r["policy"] == policy}
    for g, row in zip(runs, games, strict=True):
        end = row["sample_ms"]
        changed = changes[g.offset]
        when = changed.get("order_ms")
        lines = list(panel.audit.LOG.path_lines(g.path/"game.log"))
        first = targeting(lines, g.seat, when, end)
        if g.arm == "home" and first["first_mixed_ms"] is not None:
            raise ValueError("unexpected observation in the control")
        if g.arm == policy and when:
            if not first["at_change"] or any(t is not None and t < when for t in (row["tick_ms"], row["opponent_ms"])):
                raise ValueError(f"expected the first changed order at a mixed choice on {g.path}")
        parties = list(raid_parties.measure(lines, g.seat, end, recent_work=True))
        totals = {k: sum(r[k] for r in parties) for k in (
            "sent", "citizens", "gold", "iron", "metal_at_work_or_recent", "killed",
            "lost", "killed_value", "lost_value", "buildings", "hits")}
        key = {k: row[k] for k in KEY}
        summary = key | dict(order_ms=when, before_cutoff=int(bool(when and when <= end)),
                             parties=len(parties)) | first | aftermath(lines, g.seat, when, end, first["split"]) | totals
        yield row, summary, [key | p for p in parties]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0, 1, 5, 10])
    parser.add_argument("--policy", choices=("contact", "cluster"), default="contact")
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or args.offsets != sorted(set(args.offsets)):
        parser.error("repeated seed or unordered offsets")
    games, choices, raids, seen = [], [], [], {}
    for seed in args.seeds:
        for row, summary, parties in report(args.root, seed, args.offsets, seen, args.policy):
            games.append(row)
            choices.append(summary)
            raids.extend(parties)
    args.folder.mkdir(parents=True, exist_ok=True)
    panel.write(args.folder/"games.csv", games)
    panel.write(args.folder/"choices.csv", choices)
    panel.write(args.folder/"raids.csv", raids, KEY)
