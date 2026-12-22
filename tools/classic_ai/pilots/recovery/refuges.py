"""Match militia shelter probes to accepted orders and later worker losses."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parents[i]) for i in (2, 3)]
import game_log
import worker_orders


def distance2(position, loss):
    x, y = map(int, position.split(","))
    return (loss["x"] - x) ** 2 + (loss["y"] - y) ** 2


def join(report, probes):
    """Credit each death to at most one order, strictly before first contact."""
    contacts = defaultdict(list)
    for loss in report.get("casualties", []):
        order = loss["before_contact"] or {}
        if "evacuation" in order:
            contacts[order["evacuation"]].append(loss)
    remaining = probes.copy()
    for index, move in enumerate(report["evacuations"]):
        if not move["pulled"]:
            continue
        ms = move["ms"]
        probe = remaining.pop(ms, None)
        if (not probe or move["result"] != "ok" or not move.get("identified")
                or probe["to"] != f"{move['x']},{move['y']}" or int(probe["n"]) != move["pulled"]):
            raise ValueError(f"shelter and accepted move differ at {ms}")
        losses = contacts.pop(index, [])
        if len(losses) != move["before_contact"]:
            raise ValueError(f"contact count differs at {ms}")
        if any(loss["worker"] not in move["workers"] or loss["contact_ms"] <= ms for loss in losses):
            raise ValueError(f"invalid worker or contact time at {ms}")
        yield dict(ms=ms, kind=probe["kind"], hit=probe["at"], destination=probe["to"], town=probe["town"],
                   pulled=move["pulled"], raiders=move["raiders"], recent=int(probe["recent"]),
                   enemy=probe["class"], enemy_id=int(probe["threat"]), enemy_at=probe["source"],
                   range=int(probe["range"]), before_contact=len(losses), before_death=move["before_death"],
                   hit_within_5s=sum(loss["contact_ms"] - ms <= 5000 for loss in losses),
                   died_near_hit=sum(distance2(probe["at"], loss) <= 100 for loss in losses),
                   died_near_destination=sum(distance2(probe["to"], loss) <= 64 for loss in losses))
    if remaining or contacts:
        raise ValueError("unmatched shelter probe or contact")


def read(lines, seat):
    probes = {}

    def events():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if (event and int(event[2]) == seat and event[4] == "next.print"
                    and event[5].startswith("classic_lua militia.shelter ")):
                ms = int(event[1])
                if ms in probes:
                    raise ValueError(f"multiple shelter probes at {ms}")
                probes[ms] = game_log.kv(event[5])
            yield line

    report = worker_orders.order_summary(events(), seat, per_death=True, include_evacuations=True)
    return report, probes


def observe(lines, seat):
    return list(join(*read(lines, seat)))


def rows(root):
    for line in Path(__file__).with_name("refuges.txt").read_text().splitlines():
        _, seed, seat, at, stop, observer = line.split()
        log = root / observer / f"{seed}.{seat}.{at}" / "game.log"
        for row in observe(game_log.path_lines(log), int(seat)):
            yield dict(seed=seed, seat=seat, save_s=at, stop_s=stop, **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="directory containing watchrefuge")
    results = list(rows(parser.parse_args().root))
    writer = csv.DictWriter(sys.stdout, fieldnames=results[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(results)
