"""Measure how much warning a cutter had before a lethal naval hit in a paired game."""
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_cover as cover
import replacement_windows as orders

kv = cover.kv
CITS = {"citizen", "female_citizen"}


def contacts(lines, seat, stop):
    """Use only enemy damage and kills before the common end of the paired game."""
    hits, earlier = {}, {}
    for ms, verb, body in cover.events(lines, 3 - seat, stop):
        if ms >= stop or verb != "hit":
            continue
        r = kv(body)
        if int(r["owner"]) != seat:
            continue
        victim = r["victim"]
        if victim in hits and hits[victim][0] != ms:
            earlier[ms, victim] = hits[victim][0]
        hits[victim] = ms, r["source"], int(r["hp"])
    gathered, dead, bursts = {}, set(), Counter()
    count = Counter()
    for ms, verb, body in cover.events(lines, seat, stop):
        if ms >= stop:
            break
        if verb == "next.cmd" and body.startswith("gather "):
            r = kv(body)
            if r["n"] == "1" and r["result"] == "ok":
                gathered[r["first"]] = ms
        elif verb == "next.print" and body.startswith("classic_lua cutters.watch "):
            count["redirect" if kv(body)["dest"] != "0" else "defer"] += 1
        elif verb == "next.death":
            r = kv(body)
            parts = r.get("killer", "").split(":")
            if r["unit"] not in CITS or len(parts) < 2 or parts[0] != str(3 - seat):
                continue
            if cover.stone_profile.local_duel.game_log.off_map_citizen(" " + body + " "):
                count["off_map"] += 1
                continue
            uid = r["id"]
            if uid in dead:
                raise ValueError("repeated worker death")
            dead.add(uid)
            count["workers"] += 1
            wood = r["doing"] == "wood"
            if wood:
                count["cutters"] += 1
            if orders.roster().get(parts[1], {}).get("mCategory") != "4":
                continue
            count["naval"] += 1
            if not wood:
                continue
            count["naval_cutters"] += 1
            if uid in gathered:
                count["gather_known"] += 1
                if ms - gathered[uid] <= 90000:
                    count["gather_recent"] += 1
            last = hits.get(uid)
            if last and last[0] == ms:
                count["matched"] += 1
                bursts[ms, last[1]] += 1
                if ms - earlier.get((ms, uid), -30001) <= 30000:
                    count["prior_hit"] += 1
                if last[2] >= 65:
                    count["lethal_65"] += 1
    fields = ("workers", "off_map", "cutters", "naval", "naval_cutters", "gather_known", "gather_recent",
              "matched", "prior_hit", "lethal_65", "redirect", "defer")
    return dict({k: count[k] for k in fields}, largest_burst=max(bursts.values(), default=0),
                shared_burst=sum(n for n in bursts.values() if n > 1))


def measure(root, a, b, prices):
    for r in a, b:
        seat, end = int(r["seat"]), int(r["sample_ms"])
        path = root / r["seed"] / f"{seat}-{r['policy']}" / "game.log"
        lines = list(orders.stops.game_log.path_lines(path))
        yield dict(seed=a["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=r["policy"],
                   end_ms=end, **contacts(lines, seat, end))


if __name__ == "__main__":
    orders.stops.report(__doc__, measure)
