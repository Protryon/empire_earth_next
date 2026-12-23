"""Check a Granary observer against the original game and count food at the sites it chose."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import sim_oracle
import supply
import territory_rows


THREATS = ("armed", "fixed", "boats", "latest", "distance2")


def reports(lines, seat, stop, threats=False):
    """Check each normal decision. The engine can still refuse a foundation."""
    pending = None
    danger = None
    for ms, verb, text in metal_crews.events(lines, seat, stop):
        if verb != "next.print":
            continue
        if threats and text.startswith("classic_lua granary.threat "):
            if pending or danger:
                raise ValueError(f"unexpected threat at {ms}")
            d = game_log.kv(text)
            info = {k: int(d[k]) for k in THREATS}
            # Classic can detect influence without ever seeing its source.
            if (min(info["armed"], info["fixed"], info["boats"], info["distance2"]) < 0
                    or info["fixed"] + info["boats"] > info["armed"]
                    or not info["armed"] and (info["latest"] != -1 or info["distance2"] != 999)
                    or not -1 <= info["latest"] <= ms):
                raise ValueError(f"bad threat at {ms}")
            danger = ms, int(d["x"]), int(d["y"]), info
        elif text.startswith("classic_lua granary.probe "):
            if pending:
                raise ValueError(f"unmatched probe at {pending[0]}")
            d = game_log.kv(text)
            info = {k: int(d[k]) for k in ("x", "y", "plots", "recent", "enemy", "center")}
            if (not 0 <= info["plots"] <= 8 or info["center"] not in (0, 1)
                    or min(info["recent"], info["enemy"]) < 0 or info["recent"] + info["enemy"] > 8):
                raise ValueError(f"bad field counts at {ms}")
            if threats:
                if (bool(info["center"]) != bool(danger)
                        or danger and danger[:3] != (ms, info["x"], info["y"])):
                    raise ValueError(f"threat and site check disagree at {ms}")
                info.update(danger[3] if danger else dict.fromkeys(THREATS))
                info["home"] = int(d["home"])
                danger = None
            pending = ms, info
        elif text.startswith("classic_lua granary.site "):
            d = game_log.kv(text)
            if "relief" in d:
                continue
            if (not pending or pending[0] != ms
                    or any(int(d[k]) != pending[1][k] for k in ("x", "y", "plots"))):
                raise ValueError(f"site and field check disagree at {ms}")
            yield pending
            pending = None
    if pending:
        raise ValueError(f"unmatched probe at {pending[0]}")
    if danger:
        raise ValueError(f"unmatched threat at {danger[0]}")


def checked(folder, threats=False):
    config, seed, start, end = arrivals.source(folder)
    seat = config["candidate_seat"]
    baseline = territory_rows.control_folder(config)
    source = sim_oracle.tick_lines(baseline / "ticks")
    observed = sim_oracle.tick_lines(folder / "ticks")
    if (not observed or len(source) != config["checkpoint"]["ticks"]
            or observed != source[:len(observed)] or int(observed[-1][1]["ms"]) < end - 1000
            or sim_oracle.tick_gap(folder / "ticks", observed)):
        raise ValueError(f"observer changed or stopped early on {seed}")
    log = folder / "game.log"
    stores = {(s["ms"], s["x"], s["y"]): s for s in supply.stores(game_log.path_lines(log), seat, stop=end)}
    for ms, sample in reports(game_log.path_lines(log), seat, end, threats):
        data = stores.pop((ms, sample["x"], sample["y"]), {})
        yield dict(seed=seed, seat=seat, start_ms=start, end_ms=end, matched_ticks=len(observed),
                   ms=ms, **sample, **{k: data.get(k) for k in ("store", "planted", "food", "food_5m", "deliveries")})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observer", nargs="+", type=Path)
    parser.add_argument("--threats", action="store_true", help="require a matching report for every threatened site")
    args = parser.parse_args()
    rows = [r for f in args.observer for r in checked(f, args.threats)]
    if not rows or len({(r["seed"], r["seat"], r["ms"], r["x"], r["y"]) for r in rows}) != len(rows):
        parser.error("empty or duplicate site observations")
    out = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    out.writeheader()
    out.writerows(rows)
