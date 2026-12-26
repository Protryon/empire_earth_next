"""Collect the four common reports of verified Classic comparisons without reweighting pairs."""
import argparse
from collections import Counter
import csv
from pathlib import Path


TABLES = {"games": "", "work": "-work", "windows": "-work.windows", "combat": "-pressure"}


def key(row):
    return tuple(row[k] for k in ("seed", "seat", "offset", "policy"))


def records(folder, name, extra):
    paths = TABLES | extra
    tables = {}
    for table, suffix in paths.items():
        with (folder/(name+suffix+".csv")).open(newline="") as f:
            rows = list(csv.DictReader(f))
        if any(None in row or None in row.values() for row in rows):
            raise ValueError(f"invalid columns in {name} {table}")
        tables[table] = rows
    games = tables["games"]
    if not games:
        raise ValueError("empty comparison")
    policies = {r["policy"] for r in games[::2]}, {r["policy"] for r in games[1::2]}
    if any(len(v) != 1 for v in policies) or policies[0] == policies[1]:
        raise ValueError("expected two policies per panel")
    index = {key(r): r for r in games}
    if len(index) != len(games):
        raise ValueError("duplicate game")
    for a, b in zip(games[::2], games[1::2], strict=True):
        if key(a)[:3] != key(b)[:3] or a["sample_ms"] != b["sample_ms"] or a["order_ms"]:
            raise ValueError("unmatched pair")
    for table, rows in tables.items():
        if any(key(r) not in index for r in rows):
            raise ValueError(f"unknown game in {table}")
        label = {"combat": "seconds", "windows": "minutes"}.get(table)
        if label:
            by_time = Counter((key(r), r[label]) for r in rows)
            if any(n != 1 for n in by_time.values()):
                raise ValueError(f"duplicate {table} row")
            if table == "combat" and any((k, "0") not in by_time for k in index):
                raise ValueError("missing full clock")
            for (k, t) in by_time:
                if any((k[:3]+(next(iter(p)),), t) not in by_time for p in policies):
                    raise ValueError(f"unmatched {table} row")
        elif Counter(map(key, rows)) != Counter(index.keys()):
            raise ValueError(f"missing or duplicate {table} row")
    return {table: [dict(panel=name, test=games[1]["policy"]) | r for r in rows]
            for table, rows in tables.items()}


def assemble(folder, output, labels, extra):
    if len(set(labels)) != len(labels) or TABLES.keys() & extra.keys():
        raise ValueError("duplicate panel or report")
    reports = [records(folder, label, extra) for label in labels]
    for table in TABLES | extra:
        rows = [r for panel in reports for r in panel[table]]
        if not rows:
            continue
        fields = list(dict.fromkeys(k for r in rows for k in r))
        with output.with_name(output.name+"_"+table+".csv").open("w", newline="") as f:
            writer = csv.DictWriter(f, fieldnames=fields, lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
        print(table, len(rows))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("folder", type=Path)
    p.add_argument("prefix", type=Path)
    p.add_argument("panels", nargs="+")
    p.add_argument("--extra", nargs=2, action="append", metavar=("NAME", "SUFFIX"), default=[])
    a = p.parse_args()
    if len(dict(a.extra)) != len(a.extra):
        p.error("duplicate table name")
    assemble(a.folder, a.prefix, a.panels, dict(a.extra))


if __name__ == "__main__":
    main()
