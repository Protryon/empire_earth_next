"""Match observed enemy hits on lost boats to the threat that excluded a dock."""
from collections import defaultdict
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fishing as fish
import copper_panel as panel

LOG = panel.audit.LOG


def record(lines, seat, end):
    hits, deliveries, waits, losses = defaultdict(set), set(), [], []
    for line in lines:
        if not line.startswith("EE-AI ") or not any(text in line for text in (
                " combat hit ", " - deposit ", " next next.death unit=boat ", " classic_lua dock.wait ")):
            continue
        _, ms, player, body = line.split(" ", 3)
        ms = int(ms)
        if ms > end:
            continue
        f = LOG.kv(body)
        if player == f"p{3-seat}" and body.startswith("combat hit ") and int(f["owner"]) == seat:
            hits[ms, f["victim"], f["x"], f["y"]].add(f["source"])
        elif player == f"p{seat}":
            if body.startswith("- deposit ") and fish.fishing_deposit(f["cls"]) and int(f["amount"]) > 0:
                deliveries.add(f["unit"])
            elif body.startswith("next next.print classic_lua dock.wait "):
                waits.append((ms, f["dock"], f["pos"], f["threat"]))
            elif fish.lost_boat(body):
                key = ms, f["id"], f["x"], f["y"]
                losses.append((key, f["id"] not in deliveries))
    sunk = []
    for key, empty in losses:
        # Do not guess the last attacker when a boat takes simultaneous hits.
        sources = hits[key]
        source = next(iter(sources)) if len(sources) == 1 else None
        sunk.append((key[0], source, empty))
    return waits, sunk


def summarize(waits, lost):
    ships = {s for t, dock, pos, s in waits if s != "recent"}
    first = waits[0][0] if waits else None
    identified = [(ms, who, empty) for ms, who, empty in lost if who]
    named = [(ms, who, empty) for ms, who, empty in identified if who in ships]
    prior = [(ms, who, empty) for ms, who, empty in named
             if any(t < ms and threat == who for t, _, _, threat in waits)]
    within = sum(any(0 < ms-t <= 120_000 and threat == who for t, _, _, threat in waits)
                 for ms, who, _ in prior)
    return dict(exclusions=len(waits), first_exclusion_ms=first, lost=len(lost),
                before_first=sum(first is not None and ms < first for ms, _, _ in lost),
                empty=sum(empty for _, _, empty in lost), linked=len(identified), named_threats=len(ships),
                sources_linked=len(ships & {who for _, who, _ in named}),
                same_source=len(named), named_before_loss=len(prior), within_2m=within,
                empty_same_source=sum(empty for _, _, empty in named),
                empty_named_before_loss=sum(empty for _, _, empty in prior))


def audit(root, games):
    for r in panel.stats.read([games]):
        if r["policy"] not in ("late", "portfire", "porthold"):
            raise ValueError("unexpected trial")
        path = root / ("rng"+r["policy"]+f'{int(r["offset"]):02d}') / r["seed"] / "game.log"
        row = summarize(*record(LOG.path_lines(path), int(r["seat"]), int(r["sample_ms"])))
        if (int(r["lost_boats"]) != row["lost"] or int(r["exclusions"]) != row["exclusions"]
                or int(r["lost_without_delivery"]) != row["empty"]):
            raise ValueError(f"inconsistent counts on {path}")
        yield {k: r[k] for k in ("seed", "seat", "offset", "policy", "sample_ms")} | row


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("games", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    panel.write(args.output, list(audit(args.root, args.games)))
