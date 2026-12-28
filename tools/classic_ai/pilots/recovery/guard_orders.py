"""Count accepted same-tick moves after attacks, with exact and partial evidence."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer_stops as stops


def counts(lines, seat, end):
    """A shared first soldier proves overlap. A matching digest suggests the same selection."""
    data = dict(attacks=0, moves=0, matches=0, ordered_soldiers=0, first_ms=None,
                largest=0, overlaps=0, approaches=0, screen_logs=0)
    attacks = {}
    stamp = None
    for ms, body in stops.trace(lines, seat, end):
        if ms >= end:
            continue
        if body.startswith("next next.print classic_lua guard.close "):
            data["approaches"] += 1
        elif body.startswith("next next.print classic_lua guard.screen "):
            data["screen_logs"] += 1
        if not body.startswith(("next next.cmd attack ", "next next.cmd move ")):
            continue
        fields = stops.game_log.kv(body)
        if fields["result"] != "ok":
            continue
        if stamp != ms:
            attacks.clear()
            stamp = ms
        first = int(fields["first"])
        batch = int(fields["n"]), fields["ids"]
        if body.startswith("next next.cmd attack "):
            data["attacks"] += 1
            attacks[first] = batch
            continue
        data["moves"] += 1
        previous = attacks.pop(first, None)
        if previous == batch:
            data["matches"] += 1
            data["ordered_soldiers"] += batch[0]
            data["largest"] = max(data["largest"], batch[0])
            if data["first_ms"] is None:
                data["first_ms"] = ms
        elif previous is not None:
            data["overlaps"] += 1
    return data


def measure(root, a, b, _prices):
    for row in (a, b):
        seat, end = int(row["seat"]), int(row["sample_ms"])
        path = root / row["seed"] / f"{seat}-{row['policy']}" / "game.log"
        yield dict(seed=row["seed"], seat=seat, control=a["policy"], trial=b["policy"],
                   policy=row["policy"], end_ms=end,
                   **counts(stops.game_log.path_lines(path), seat, end))


if __name__ == "__main__":
    stops.report(__doc__, measure)
