# Who actually leaves with a raid?

Two of 120 Bronze and later raids counted a missing unit. The
[reported 31 and 15](results/classic_raid_muster_groups.csv) on maps
1907 and 1912 were actually 30 and 14. Both came from seat one. In
each case the unit was missing by the time the raiders joined up.
Charging that loss to the raid made the raid look more expensive and
the home guard look healthier.

Classic now [checks the pool](../../data/ai/classic_lua/army.lua)
before taking troops. Follow upgrades, keep only one occurrence of
each current ID, and remove dead and converted units. Anyone inside
a building stays in the pool and does not count toward the ready home
guard. Use the roster accepted by the group for departure and return
counts, including the strength calculation for a push. This complements
the [check for formal attacks](CLASSIC_MUSTER.md).

## Separate plans, raids and pushes

In [16 games](results/classic_raid_muster.csv) the AI made
[72 composition checks](results/classic_raid_muster_plans.csv) for
formal attacks. A raid from the reserve can happen independently of
those plans. We need to provision both routes if a large town attack
is going to have ranged siege.

| From the reserve | Departures | Carried a ranged engine | First assignment near the town | Groups dealing damage there | Dead | Killed by a tower |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All raids | 120 | 13 | 49 | 47 | 400 | 119 |
| Raids with at least 30 members | 42 | 2 | 22 | 25 | 178 | 80 |
| Pushes | 9 | 2 | 9 | 6 | 46 | 19 |

The large raids are a subset of the first row. The reserve offered
no ranged engine on 101 raids. Of the 19 that could take one, 13
did so and six left it behind. No reserve offered two. Changing the
sort order alone cannot produce four Catapults.

Use the first assigned destination and the location of each hit.
The town named at launch is a reference point. A unit attacking an
exposed mine can have a different destination. Count locations within
12 tiles of a known enemy town at dispatch. The damage column
counts groups with at least one hit on an enemy there. Follow the
issued IDs through upgrades for up to five minutes, stopping earlier
at the return, recall or game end. Count a death anywhere during that
interval and identify guard towers by the recorded killer. Do not
infer the effect of adding guns from this table. The routes, targets
and defending forces differ.

## Check the replays

Use both seats on maps 1905–1912, no additional draws and a 9,000
second limit. Follow the [updated control setup](CLASSIC_ARMY_MARCH.md#reproduce)
at `45fd6e8d45`. Use `army.lua`, `units.lua` and `build.lua` from
`a32414effa` in the measured seat after Copper as `receipt`. For
`townWatch` apply [the observer](../../tools/classic_ai/pilots/recovery/escort_trials/townWatch.patch)
to that version. For `liveParty` use the corrected `army.lua` in place of
the original, without the observer. Leave the opponent unchanged.

```bash
p=tools/classic_ai/pilots/recovery
d=docs/Ai/results
mkdir -p "$out"
cut -d, -f1-3 "$d/classic_raid_muster.csv" >"$out/games.csv"
python3 -IB "$p"/copper_parties.py "$root"/rng_brass{1,2} "$out/games.csv" \
    "$out/check.csv" --corrected liveParty
cmp "$out/check.csv" "$d/classic_raid_muster.csv"
cmp "$out/check.parties.csv" "$d/classic_raid_muster_groups.csv"
cmp "$out/check.plans.csv" "$d/classic_raid_muster_plans.csv"
```

The [reader](../../tools/classic_ai/pilots/recovery/copper_parties.py)
requires all ticks and the entire event stream to agree after removing
the two kinds of observer records. With the fix, 13 games repeated
exactly. Two more had identical ticks and orders, with only the
reported sizes and attribution of the missing soldier changing.

**One real order changed.** Map 1908, seat one, had 21 entries in
the pool and only 20 ready members at 5,766,578 ms. The old raid
took 19. The new raid took the same first 18 and kept two ready
members at home. The reader checks that the first order difference
is that smaller move, with the same destination and no earlier
change in the simulation or opposing orders. A changed order can
affect everything after that point.
