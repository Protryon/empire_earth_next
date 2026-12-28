# Classic release comparison after the coverage fixes

The [first release check](CLASSIC_RELEASE_2026_12_28.md) established
a baseline and exposed stalled games. The [coverage work](CLASSIC_COVERAGE.md)
led to fixes for ships, scouts, aircraft and farms. Does that bundle
change the outcome of a normal game starting in Prehistoric? Do the
opponents still survive long after losing all buildings and workers?

## Registration

Freeze **`dfc83bc86f`** against the previous tested release
**`3287277b25`** and the fixed December 19 anchor **`7901a983cd`**.
Use PGO simulator SHA-256
`9ec10009657fe2480e35bc7dfdbc11a486d7883c516a81bf476b7cc54330019b`
for every seat. This simulator allows eligible parked aircraft to
depart on orders for **all** versions. The test compares Classic
scripts on one runtime. It cannot isolate the effect of the Rust
change. Use the [flight trials](CLASSIC_AIRCRAFT.md) for that.

Use 49001 through 49032, with the [same design](CLASSIC_RELEASE_2026_12_28.md#frozen-games).
Retain the same [Classic privileges](CLASSIC_RELEASE_2026_12_28.md#frozen-games)
on both sides. Each map gets five games, 160 in all. Use Small Continental, Medium,
Prehistoric, normal draws, random civilizations fixed to seats,
balanced personality and High resources on remainders zero and three
modulo four, Low otherwise. Keep the previous mirror for both single
seat comparisons. Play both seats against each opponent until a win or
300 minutes. Verify class and map settings, actual scripts, starting
state, tick histories and first changed commands. Preserve all errors
and exclude failed pairs as before. Count every complete map including
those with no changes. Keep a separate account of the maps on which a
command changed. Do not adjust the rule or replace a seed mid-test.

Use the [same primary endpoint and uncertainty estimates](CLASSIC_RELEASE_2026_12_28.md#decisions-and-reporting).
Score wins less losses divided by two per map against the previous
release at 300 minutes. Record open games separately at 150, 210 and
300 minutes, give each map equal weight, report both opponents
separately and keep recent metal as a diagnostic only. Compare the
surviving populations at minutes 60 and 75 and inspect any collapsed
or stranded sides at the cap. In the paired comparison, describe
the initial order and the effect on income, combat and town survival.
Report duplicated games, especially where an unchanged seat can make
a release look more precise than the data support.

The specific endgame check is whether a side with no buildings and
no land workers remains at the **300-minute cap** for at least 30
consecutive game minutes in that state. Include naval survivors.
This can expose failure to close. It cannot tell us whether the enemy
knew where to look. The old release, the anchor and the current
scripts can all be the stranded side. Use traces before proposing
a search change. Keep this measure secondary regardless of sign.

## Results

**No observed improvement in wins against the last release.** On
31 complete maps, 25 never changed a command. The other six changed
one seat each. None changed a winner. Four victories took longer,
including one by 65 minutes. The breadth fixes in the
[ledger](CLASSIC_RELEASES.md) address real failures, but a typical
Prehistoric start rarely tested them.

| Opponent | 150 minutes W/L/open | 210 minutes | 300 minutes | Positive / tied / negative maps at 300 |
| --- | ---: | ---: | ---: | ---: |
| Previous release | 15/15/32 | 24/25/13 | 28/28/6 | 0 / 31 / 0 |
| December 19 | 41/2/19 | 51/3/8 | 56/5/1 | 26 / 5 / 0 |

Against the previous release, every map had zero margin at 300
minutes. A bootstrap therefore returns the same zero on every
resample and there are no observations for a sign test. More maps
could still turn up wins or losses. The 62 seat games have only
37 different simulation histories. Against December 19 there were
62 different histories, with mean margin +0.823, median +1 and
95% map bootstrap interval +0.677 to +0.935. Removing one map at
a time gave +0.817 to +0.850. The two-sided sign probability was
about 0.00000003. This measures the whole campaign against an old
opponent. The comparison with the previous release is the test of
the latest group of changes.

### Exposure and costs

For each changed seat the opponent was held at the previous
release. Compare against the previous mirror at the last census
available to both. Positive lead changes favor the new release.
Ship rows show a purchase by the **old** controller that the new
one did not make at that moment. The citizen and granary orders
were new.

| Map, seat | First change, minutes | Common census, minutes | Land workers | Army | Combat deaths of land workers | Net lead excluding wood | Finish |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| 49002, 1 | Decereme frigate at 129.5 | 161 | −5 | +6 | +2 | −340 | Won 1m10s later |
| 49004, 1 | Pentakonter at 76.8 | 84 | +5 | −5 | 0 | −972 | Won 15m23s later |
| 49008, 2 | Citizen at 280.6 | 300 | +13 | +16 | +4 | +3 | Both open |
| 49011, 1 | Granary at 255.7 | 300 | +5 | −12 | 0 | +7,952 | Both open |
| 49015, 2 | Super War Raft at 62.6 | 163 | −63 | +24 | +28 | −42,950 | Won 65m17s later |
| 49023, 2 | Pentakonter at 67.0 | 95.5 | −5 | +6 | +2 | −370 | Won 4m45s later |

Five changes left ten minutes in both runs. In those windows
nonwood deposits improved on all five by 20–638. Military exchange
improved once, tied twice and worsened twice. The two additional
early citizen deaths came on 49023. The common census had the same
epoch on both versions for each of the six changes. Only one Bronze
time changed, 16 seconds later on 49015.

Average seat differences within each map. Every median across the
31 maps was zero. Show the six exposed maps separately to see both
the common changes and the unusually expensive one.

| Measure | All maps, mean | Exposed, mean | Exposed, median |
| --- | ---: | ---: | ---: |
| Land workers | −0.81 | −4.17 | 0 |
| Army | +0.56 | +2.92 | +3 |
| Combat deaths of land workers | +0.58 | +3 | +1 |
| Nonwood deposits | −220 | −1,135 | +90 |
| Net lead excluding wood | −592 | −3,056 | −178 |
| Military exchange | −101 | −522 | +1 |
| Exchange adjusted for income | −222 | −1,146 | −63 |
| Exchange adjusted for income after discounting stored wood | −209 | −1,080 | +25 |

The five changed seats outside 49015 gained 6,273 net lead
excluding wood in total. With it they lost 36,677. On that map
alone the new controller lost 7,515 more in raw military exchange,
13,190 after adjusting for income. The adverse result matters even
though the town survived. Test the decision to replace a ship
separately from whether the scout roster counts correctly.

### Which rule changed those purchases?

After the registered comparison, take the four changed ship orders.
Swap only the roster update in
[explore.lua](../../data/ai/classic_lua/explore.lua) between
`3287277b25` and `dfc83bc86f`. The block starts at the opening
flag inside `M.step` and ends before the counters for each domain.
Play from Prehistoric to two minutes past the order, keeping the
other seat on the previous release.

Putting back the old roster reproduced the mirror on all four maps.
Putting just the new roster into the old script reproduced all four
new games over the same windows. All 48,404 tick records and 59,447
commands matched the respective histories. The roster change alone
explains the **initial** purchase differences. Keep counting upgraded
scouts correctly. If a second warship is useful, ask for it explicitly
in purchasing.

On 49015 the new controller ordered the raft 262 seconds later.
It still had 201 land workers at minute 100 compared with 197
before. At minute 160 it had 164 compared with 228 and the enemy
had 104 compared with zero. In the interval from the changed order
to minute 163 the new trace names enemy trebuchets on 12 worker
deaths and short swords on nine. This calls for a separate look at
land defense. The initial purchase was enough to change the sequence
of events. That alone cannot show that buying an extra boat protects
the farms.

The two changes outside the ship cases came much later. On 49008
the worker order was accepted and the worker census rose by one
between the next two samples. On 49011 a granary at (42,56)
planted seven plots.

### Pace

Keep only maps where both orientations reached the census. Figures
are mean land workers and standing military. The
[Game 6](CLASSIC_GAME_6.md) human reference at minute 75 is 164
and 73. Opponents, play style and economies differ.

| Opponent | Minute | Maps | Tested workers / army | Other workers / army |
| --- | ---: | ---: | ---: | ---: |
| Previous release | 60 | 31 | 101.6 / 28.1 | 101.6 / 28.1 |
| Previous release | 75 | 31 | 119.7 / 38.9 | 119.9 / 38.5 |
| December 19 | 60 | 30 | 107.0 / 39.2 | 76.7 / 16.0 |
| December 19 | 75 | 26 | 129.0 / 48.1 | 91.3 / 21.3 |

### Recent metal

The minute-90 forecast missed 49019 against the previous release.
That was one physical game viewed from both seats. Count repeated
histories once. There were no ties. The later snapshots have fewer
cases because many games had already ended.

| Opponent | Minute 90 right / wrong / open | Minute 120 | Minute 150 |
| --- | ---: | ---: | ---: |
| Previous release | 29 / 1 / 5 | 22 / 0 / 5 | 15 / 0 / 5 |
| December 19 | 43 / 6 / 1 | 36 / 0 / 1 | 18 / 0 / 1 |
| Previous mirror | 25 / 1 / 3 | 20 / 0 / 3 | 13 / 0 / 3 |

No change of winner tested the ability to predict a reversal.
The first release [also had misses](CLASSIC_RELEASE_2026_12_28.md#recent-metal).
Continue to use the metal flow as a warning during a game.

### At the time cap

* 49011 had the only qualifying strand. The second player had a
  fishing boat, one Imperial Galleon, no land workers and no buildings
  for at least 91 minutes. The same situation appeared in the mirror
  and in both seat comparisons, two distinct histories. The first player
  still needed to find and destroy the warship. The fishing boat
  alone could not keep the game open. See the
  [search diagnosis](CLASSIC_FINAL_TARGETS.md).
* 49008 still had a town. In one history the weaker side had 36
  workers and 36 buildings. In the other it had six workers, four
  troops and 39 buildings.
* 49032 had 93 workers and 55 troops against 113 and 117. The two
  swapped games and mirror had identical histories.
* The open anchor game was also on 49011. The tested seat had 65
  workers, 16 troops and 80 buildings against 226, 65 and 245.

### Audit and reproduction

Of 160 scheduled games, 157 completed without a script error,
giving 101 distinct clean histories including mirrors. Apply exclusions
per opponent. Both affected pairs had a clean win in the opposite
seat. The [game table](results/classic_release_coverage_games.csv)
keeps those wins and the three errors. The
[effect table](results/classic_release_coverage_effects.csv)
has 62 seat pairs, two rows each.

* On 49022 the previous controller in seat one ran out of two
  million instructions checking a navy yard at 11,401,370 ms.
  This happened in the mirror and against the new release. Keep
  the anchor comparison for that map.
* On 49025 the December 19 militia exceeded its micro budget of
  300,000 instructions at 9,304,169 ms. Keep the comparison against
  the previous release for that map.
* I edited the working copy during three game launches. Its data
  fingerprint changed even though the separately staged controllers
  were frozen. I kept the originals and reran 49022 against December
  19 in both seats and the 49023 mirror on the original data. Every
  staged script, all 32,991 tick records, all 105,894 command lines,
  winners and end times matched. Score only the reruns. All 160 final
  configurations had the same data and executable fingerprints.
  Keep a dedicated checkout read-only for the lifetime of a batch.

Rescore the results from the repository with

```bash
python3 -IB tools/classic_ai/release_panel.py --read \
    docs/Ai/results/classic_release_coverage_games.csv
```

To repeat from the simulator, use the [first panel commands](CLASSIC_RELEASE_2026_12_28.md#reproduce)
with the three registered commits above, both seed ranges changed to
`49001..49032`, this panel's executable, and a clean checkout of the
tested release for the underlying data. Its fingerprints were
`ai=d984bfc9e75f5e3e db=a278a638706f95e4 lang=78dadc79d9427c8b`.
Running the archive reader across the whole batch reproduced every
cell from the individual map scores. Reading the resulting CSV
reproduced the same summary.
