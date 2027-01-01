# Catapults against catapults

Blue can now leave town with the [guns and an escort](CLASSIC_SIEGE_ESCORTS.md).
How much does it matter if the other army has longer range? Is a change
of target enough to save the battery?

## Range with the same troops

Start with Classic at `6b07a2c050`. Use the PGO simulator
`aa654b35d77b` and the [battle harness](CLASSIC_BATTLES.md). For each seed
make two meeting engagements and two approaches to defended towers.
Both armies attack in the field. At the fort the defenders hold and
have two Bronze guard towers. The attacker always has four Catapults
and 20 Phalanxes. Each defense has two or four Catapults, plus 20
soldiers split between Phalanxes and bowmen. Hold the troops, positions
and orders fixed within a comparison. Swap which player slot commands
the attacker. The two slots can act at different times.

For each side use zero, one or two paid range upgrades. Play all nine
combinations with each formation. Two seeds, four setups and two seats
give 16 starting positions and 144 fights. These are repeated trials
on a few formations. Treat the two settings separately. Towers and
defensive orders change together, as can the ground and escorts.

* Use Bronze with the Deathmatch stock and the same economic civilization
  for both players. Both have ordinary sight. The fixture supplies the
  armies. It uses normal research costs and queues.
* The first order spends 100 wood and 100 gold. The second spends
  another 201 of each. Research takes 60 then 75 game seconds. Both
  sides wait until their first step at or after second 140. The run
  stops at second 365.
* Reject refusals, wrong owners, incorrect balances or counts, and
  unverified ranges at release. Check **every gun** on its own side
  against 7, 8.05 or 9.1 tiles. No purchase is required for base
  range. Check both sides even when neither side buys range.

[First 144 encounters](results/classic_pace_counter_range.csv).
Each row below pools the three opposing range levels. A clear requires
destroying all defenders, including the towers, with survivors. Exchange
is enemy military list price destroyed less our military price lost.
Show the mean and median per encounter before charging for research.
Gun losses and tower kills are totals.

| Fight | Attack range | Clears / 24 | Guns lost | Enemy guns lost | Towers down | Mean exchange | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Field | 7 | 15 | 44 | 43 | — | +169 | +645 |
| Field | 8.05 | 15 | 41 | 44 | — | +130 | +780 |
| Field | 9.1 | 14 | 48 | 48 | — | +42 | +555 |
| Fort | 7 | 10 | 66 | 32 | 21 | −434 | −610 |
| Fort | 8.05 | 10 | 60 | 38 | 21 | −279 | −230 |
| Fort | 9.1 | 14 | 44 | 46 | 29 | +132 | +500 |

Pair each upgraded attack with its own base-range attack at the same
opposing range. At the fort, full range improves military exchange in
17 pairs, harms it in six and ties once. The mean gain is 566 and the
median gain is 360. Count destroyed towers and charge all 602 resources
to this fight, and those gains become **+23 mean and −242 median**.
A battery may fight several times after a single purchase. In the field,
the corresponding military gains are −127 and −65 before the charge.
The town also needs the gold for other orders. Leave the spending
decision unchanged while testing the choice of target.

## Reproduce

From the repository root, use an empty output directory on disk.

```sh
python3 -IB tools/classic_ai/battles/run.py build/sim/counterbattery \
    --data build/data-root --exe "$EE_SIM" --jobs 1 \
    --suite counterbattery --seeds 5879 5880 --both-seats --seconds 365
```

The [scenarios](../../tools/classic_ai/battles/scenarios.py) store
`gun_levels` in attacker, defender order even on a seat swap. Old
case files omit the field. The [score](../../tools/classic_ai/battles/score.py)
counts direct damage between the two gun rosters as counterfire.
`military_net` excludes structures, `total_net` includes them and
`net_after_research` also subtracts attack research and adds defense
research. Damage, lost units and the prices paid remain separate.
A matching initial hash checks the formation. The fight hash checks
a replay of the same decisions.

## Answer a visible gun

Use the weakest live enemy artillery in each gun's range. Break ties
by distance. Check line of sight through the usual visible unit list
in a 14 tile search around the battery. Check that the weapon can
hurt that type. Keep an existing aim or reserve the gun only when
its attack order succeeds. The rest of the group can still fight.
This applies to groups on **attack**. It adds no order to walk into
enemy range. Purchases, escort numbers, raids and recalls stay the same.
Look for `classic_lua battery.reply` in a playtest.

Use the same controls as above. Put the new policy on the attacker
alone. The first two seeds are the development set. The other four
check the same rule on 32 more starting positions. Count total
clears and losses. The last three columns compare military exchange
within the same seed, formation, seat and pair of research levels.
Ties are omitted in the last column.

| Seeds | Fight | Pairs | Clears | Guns lost | Enemy guns lost | Towers down | Mean gain | Median gain | Better / worse |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5879–80 | Field | 72 | 44 → 51 | 133 → 115 | 135 → 185 | — | +366 | +60 | 37 / 14 |
| 5879–80 | Fort | 72 | 34 → 41 | 170 → 149 | 116 → 169 | 71 → 82 | +312 | +105 | 38 / 11 |
| 5881–84 | Field | 144 | 102 → 125 | 210 → 157 | 305 → 400 | — | +400 | 0 | 70 / 34 |
| 5881–84 | Fort | 144 | 49 → 67 | 407 → 356 | 185 → 302 | 107 → 138 | +335 | +105 | 78 / 21 |

**Keep the target change.** On the four check seeds the army cleared
192 fights instead of 151 and lost 104 fewer guns. Mean military gain
per seed ranged from 298 to 485. The pooled median gain was 60.
The formations share a map and vary the same research choices.
These 288 pairs give much less information about general play than
288 independent maps would.

[All 864 battles](results/classic_pace_counter_return.csv) ·
[Replay checks](results/classic_pace_counter_verify.csv)

Use the harness at `ba414d71df` to keep the original control on both
sides. Write the new siege file to disk with the following command.

```sh
git show f67f67c7fc:data/ai/classic_lua/siege.lua > build/sim/reply.lua
```

Run the command above in a fresh directory with seeds
`5879 5880 5881 5882 5883 5884` and append
`--trial-siege "$PWD/build/sim/reply.lua"`. The first 144 control
fingerprints match the range run. Compare the test implementation
against the final code on the first 288 encounters. The diagnostic
messages changed, so check the streams directly. All 40,301 commands,
10,656 simulation checks, 78,974 hits and 43,138 observations agree.

## Follow the same gun in full games

Select historical attacks that had already lost at least two guns to
enemy artillery. Search marches after minute 40, watching each for up
to ten minutes or until recall or release. Identify artillery from
the logged rosters, conversions and casualty records. This filter
can miss guns. The selection favors cases where a change can help.

Replay from Prehistoric through minute 130. Give the experimental
target order to one seat in the version that produced each trace.
Use five examples from the 624xx series (`6c4e5e7d48`), four from
632xx (`82d0246caf`) and six from 640xx (`22944dd305`). Five pairs
reproduced the same game. At the first different command in the
other ten, record the new target and every surviving gun in that
attacking column. Follow those same IDs through upgrades in **both**
games. The ten columns had 32 guns. Thirteen fired the first orders
at ten distinct targets.

| From first change | Prior | Reply |
| --- | ---: | ---: |
| First targets dead by 60 s | 3 | 9 |
| Our guns' damage to them by 60 s | 551 | 1,325 |
| Damage they inflicted on all units by 60 s | 1,814 | 843 |
| Our guns lost by 60 s | 14 | 12 |
| First targets dead by 300 s | 4 | 9 |
| Our guns lost by 300 s | 30 | 31 |
| Last hit by a gun / infantry | 15 / 9 | 6 / 19 |
| Lost with at most two original escorts alive | 19 | 22 |
| Median time to loss among guns lost | 67 s | 94 s |

The guns take out a dangerous opponent but are still very likely to
die. The escort count measures surviving original troops anywhere on
the map. Other reinforcements can be close by.

[Command comparisons](results/classic_pace_counter_changes.csv) ·
[Targets](results/classic_pace_counter_targets.csv) ·
[Gun losses](results/classic_pace_counter_casualties.csv) ·
[Town outcomes](results/classic_pace_counter_missions.csv)

Show changes summed over the affected pairs, with paired medians
in parentheses for military exchange before and after adjusting
for income. Count own citizen deaths separately. Use the shared
end of each pair for the last row (`minutes=300` in the town file).

| Elapsed | Pairs | Citizen deaths | Workers | Army | Enemy workers | Military exchange | Income-adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 min | 10 | −13 | +14 | −11 | −20 | +3,710 (+283) | +1,787 (+131) |
| 20 min | 8 | +73 | −48 | +16 | +20 | −2,490 (+38) | −4,103 (+796) |
| Common end | 10 | +75 | +15 | +38 | −111 | +14,790 (+1,485) | +25,288 (+1,664) |

At the end, eight military exchanges improved and two worsened.
Two games alone (64011 seat 1 and 64013 seat 2) contributed 78 extra
citizen deaths. The selected games establish the impact on the
first target. The subsequent town losses and varying follow-up
lengths warrant a separate check on fresh maps.
