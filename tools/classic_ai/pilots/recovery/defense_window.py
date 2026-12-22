"""Connect worker deaths to withdrawal orders and field weapons in a game-time window."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import game_log
import worker_orders

STONE = "gun_spear04_stone_thrower"
BALLISTA = "gun_spear06_balistae"


def field_weapons():
    with (Path(__file__).resolve().parents[4] / "data/db/dbobjects.csv").open() as stream:
        return {r["id"] for r in csv.DictReader(s for s in stream if not s.startswith("#")) if r["mAIKind"] == "10"}


def counts(report, start, kinds):
    orders = [q for q in report["evacuations"] if q["ms"] >= start and q["result"] == "ok"]
    missing = [q["ms"] for q in orders if not q.get("workers") or q["pulled"] != len(q["workers"])]
    if missing:
        raise ValueError(f"missing retreat rosters at {missing[:3]}")
    moved = {u for q in orders for u in q["workers"]}
    turns = [(q["ms"], a["worker"]) for q in orders for a in q["turnbacks"]]
    losses = [r for r in report.get("casualties", []) if r["ms"] >= start]
    home = {r["worker"]: r for r in losses if 0 <= r.get("d", -1) <= 12}
    reversed_before_contact = {u for t, u in turns if u in home and home[u]["contact_ms"] is not None
                               and t < home[u]["contact_ms"]}
    contacts = Counter((r.get("before_contact") or {}).get("withdrawal") for r in home.values())

    def weapon(r):
        return (r.get("killer") or "").partition(":")[2].partition(":")[0]

    kills = Counter(weapon(r) for r in losses)
    mid = [r for r in losses if 13 <= r.get("d", -1) <= 24]
    return dict(
        withdrawals=len(orders), selections=sum(q["pulled"] for q in orders), distinct=len(moved),
        focused=sum(q["nearby"] is not None for q in orders),
        considered=sum(q["nearby"] or 0 for q in orders),
        selected=sum(q["pulled"] for q in orders if q["nearby"] is not None),
        repeated=sum(q["same_destination"] for q in orders),
        redirected=sum(q["redirected"] for q in orders),
        turns=len(turns), turned=len({u for _, u in turns}),
        identified=len(losses), home=len(home), home_moving=sum(r["doing"] == "move" for r in home.values()),
        home_withdrawing=sum(v for k, v in contacts.items() if k), home_militia=contacts["militia"],
        home_turned_before_contact=len(reversed_before_contact), middle=len(mid),
        middle_field_kills=sum(weapon(r) in kinds for r in mid),
        stone_thrower=kills[STONE], ballista=kills[BALLISTA], field_kills=sum(kills[k] for k in kinds),
    )


def measure(lines, seat, end, start, kinds):
    responses = Counter()

    def selected():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if not event or (end is not None and int(event[1]) > end):
                continue
            if int(event[2]) == seat and int(event[1]) >= start and event[4] == "next.print" and (
                event[5].startswith("classic_lua siege.respond ")
            ):
                fields = game_log.kv(event[5])
                if fields["type"] in kinds:
                    responses[fields["target"]] += 1
            yield line

    # Keep prior commands available for orders and casualties straddling the start.
    report = worker_orders.order_summary(selected(), seat, include_evacuations=True, per_death=True)
    return dict(since_ms=start, field_responses=responses.total(), field_targets=len(responses),
                **counts(report, start, kinds))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    for flag in ("--game", "--trial"):
        source.add_argument(flag, action="append", nargs=2, metavar=("LABEL", "FOLDER"))
    parser.add_argument("--since-ms", type=int, default=0)
    args = parser.parse_args()
    weapons = field_weapons()

    def read(folder, seat, end):
        return measure(game_log.path_lines(folder / "game.log"), seat, end, args.since_ms, weapons)

    data = list(crew_losses.rows(args.game or args.trial, bool(args.trial), reader=read))
    writer = csv.DictWriter(sys.stdout, fieldnames=data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
