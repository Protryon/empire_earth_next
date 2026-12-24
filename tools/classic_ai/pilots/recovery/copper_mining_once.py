"""Verify that a queue guard leaves an existing mining trial unchanged, including its long reruns."""
import argparse
from hashlib import sha256
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_guided as guided
import copper_mining_replay as replay

panel = guided.panel
checks = panel.audit.extension_rows


def compare_events(a, b):
    count = 0
    for count, (left, right) in enumerate(zip_longest(a, b), 1):
        if left != right:
            raise ValueError(f"changed gameplay at event {count}")
    if not count:
        raise ValueError("missing gameplay")
    return count


def compare(root, seed, seat, offset, scripts, exe, seconds=9000, *, save=None, arm="checkmine"):
    paths = [root/f"rng{name}{offset:02d}"/str(seed) for name in ("paymine", arm)]
    configs, manifests, counts, streams = [], [], [], []
    for folder, script in zip(paths, scripts, strict=True):
        cfg, build, report, *_ = guided.inputs(folder)
        limits = cfg.pop("verify_at_ms", [])
        if (cfg["seconds"] != seconds or cfg["seeds"] != [seed] or cfg.get("candidate_seat", 1) != seat
                or build != exe or (limits or []) != ([save] if save and folder == paths[1] else [])):
            raise ValueError(f"unexpected match at {folder}")
        overlay = cfg.pop("candidate")
        if set(overlay) != {"main.lua", "research.lua"} or overlay.pop("research.lua") != script:
            raise ValueError(f"wrong research overlay in {folder}")
        own, enemy = (panel.audit.verified_modules(folder/"scripts", s) for s in (seat, 3-seat))
        # Staging rewrites both players' private group imports. Rebuild the
        # staged draw injector from the common opponent, then compare both
        # the staged hashes and the original overlay manifest.
        name = panel.audit.bank.duel.ENGINES[2-seat]
        base = (folder/"scripts"/name/"main.lua").read_bytes().replace(name.encode()+b".", b"classic_lua.")
        main = panel.audit.copper_roll.inject(base, offset)
        if own.pop("research.lua") != script or own["main.lua"] != sha256(main).hexdigest():
            raise ValueError("incorrect staged script")
        configs.append((cfg, overlay, report))
        manifests.append((own, enemy))
        counts.append(checks.checked_ticks(folder, report, seconds))
        streams.append(checks.events(folder))
    if (configs[0] != configs[1] or manifests[0] != manifests[1] or counts[0] != counts[1]
            or (paths[0]/"ticks").read_bytes() != (paths[1]/"ticks").read_bytes()):
        raise ValueError(f"configuration, report or tick divergence on {seed} P{seat} +{offset}")
    checkpoint = {}
    if save:
        _, streams[1], saves = replay.replay(paths[1], seed, seat, exe, True, offset=offset)
        checkpoint, = saves
        if not 5029397 < checkpoint["at_ms"] < 5032475:
            raise ValueError("not a pending purchase at the checkpoint")
    return dict(seed=seed, seat=seat, offset=offset, seconds=seconds, ticks=counts[0],
                events=compare_events(*streams), saved_ms=checkpoint.get("at_ms"), resumed=checkpoint.get("ticks"))


def draws(seeds, games=None):
    expected = {(n, seat, off) for n in seeds for seat in (1, 2) for off in (0, 1, 5, 10)}
    if not expected or len(seeds)*8 != len(expected):
        raise ValueError("expected distinct maps")
    more = set()
    if games is not None:
        found = set()
        for r in games:
            if r["policy"] != "paymine":
                continue
            key = tuple(int(r[x]) for x in ("seed", "seat", "offset"))
            if key in found:
                raise ValueError("duplicate comparison")
            found.add(key)
            if r["verified_ticks"]:
                more.add(key)
        if found != expected:
            raise ValueError("missing or unexpected comparison")
    return [(k, 9000) for k in sorted(expected)] + [(k, 18000) for k in sorted(more)]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("root", "old", "guarded", "exe", "out"):
        parser.add_argument(key, type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--seeds", type=int, nargs="+")
    mode.add_argument("--pending", action="store_true", help="Check 1628 P2 +10 including the save while waiting")
    parser.add_argument("--filter", action="store_true", help="check the earlier list filter on the pending order")
    parser.add_argument("--games", type=Path, help="Closed panel, including extensions")
    args = parser.parse_args()
    scripts = [sha256(p.read_bytes()).hexdigest() for p in (args.old, args.guarded)]
    if len(set(scripts)) != 2:
        parser.error("expected two research scripts")
    build = sha256(args.exe.read_bytes()).hexdigest()
    if args.pending:
        if args.games:
            parser.error("cannot use --games with --pending")
        rows = [compare(args.root, 1628, 2, 10, scripts, build, save=5030000,
                        arm="mineonce" if args.filter else "checkmine")]
    else:
        if args.filter:
            parser.error("the list filter changed play on 1681, use --filter with --pending only")
        cases = draws(args.seeds, panel.stats.read([args.games]) if args.games else None)
        rows = []
        for (n, seat, off), seconds in cases:
            folder = Path(f"{args.root}{seat}" + ("_long" if seconds == 18000 else ""))
            rows.append(compare(folder, n, seat, off, scripts, build, seconds))
    panel.write(args.out, rows)
    print(f"Matched {len(rows)} runs and {sum(r['events'] for r in rows)} events")
