# Live army counts at departure

Recruitment runs before the regular group update. In a busy step
the group can still list a soldier who just died. In two of
[16 games](results/classic_muster.csv) this overstated the first count
printed on four attack orders. All four deaths appeared before the
orders, including one in the same tick.

| Seed, seat | Group | Listed | Live | Time since death |
|---|---:|---:|---:|---:|
| 1894, 1 | 46 | 7 | 6 | 0 ms |
| 1894, 1 | 53 | 2 | 1 | 798 ms |
| 1896, 2 | 24 | 17 | 16 | 969 ms |
| 1896, 2 | 33 | 5 | 4 | 171 ms |

In 1896 seat 1 a separate minute report changed from 60 members to
59, with room in the defensive allowance increasing from 20 to 21.
All 153,074 simulation checks matched. The comparison checked
1,062,100 events after joining roster chunks. It permits only the
recorded changes to membership, loss counts and the minute totals.
A different command or game state would require a separate test of
the consequences.

The [army planner](../../data/ai/classic_lua/army.lua) now checks
ownership and current IDs before releasing a land attack early or
sending a gathered group on its way. An upgrade can forward two
references to one living unit. Count it once. A converted unit may
still be visible, but belongs to the other side. An assigned unit
aboard a transport still uses population. It cannot supply one of
the twelve soldiers needed on the ground for early release.

The minute summary counts every role, including raiders. Only army
members and open army slots use the commander's allowance. Both
counts come from one batch read. The [Lua checks](../../tools/classic_ai/upgrade_group_tests.lua)
cover forwarding, conversion, duplicate IDs, empty groups, transported
soldiers, a death at the release threshold and overlapping references.
Such a death can now hold a group until a later update. No early
release decision changed in the 16 games.

## Reproduce

Use the [same setup as the emergency defense comparisons](CLASSIC_SIEGE_RELIEF.md#reproduce-the-comparisons)
with both seats at `51513c052a`. Run 9,000 seconds from Prehistoric
with random civilizations. Use `home` with the Copper marker and
zero extra draws on the measured seat. For `allLive` add only the
updated `army.lua` alongside that marker. Keep all other files equal.
With `root` set to the bank directory and `out` to an empty directory,
check the retained scripts, simulation clocks and order logs.

```bash
p=tools/classic_ai/pilots/recovery
cut -d, -f1-3 docs/Ai/results/classic_muster.csv >"$out/positions.csv"
python3 -IB "$p"/copper_muster.py "$root"/rng_fort{1,2} "$out/positions.csv" "$out/counts.csv"
cmp docs/Ai/results/classic_muster.csv "$out/counts.csv"
```

The last column lists group ID, removed unit ID, death time and
departure time. Both times are in game milliseconds. The departure
columns count changed rosters only.
