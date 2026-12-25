# Who gives the Canine Scout its orders?

**The army was still ordering a dog to attack after the scout
manager had taken it.** The army checked for free soldiers
between scout checks. Taking a dog away from the engine left
it on the army roster. Its controller sent 1,147 attack orders
in three of eight openings. The dog never scored a hit.

Classic from `d0bfe824d1` faced itself from Prehistoric on
Continental, Low resources, 1713–1720, one seat per map.
Each comparison preserves the dog purchase, ID and time of
assignment. Independently replay the first 45 minutes with
a passive survey. Require the same ticks and events apart from
the survey. The mine counts below include discoveries by any
unit and count each patch once per game. A staffed mine had
at least one assigned worker in at least one sample.

## Remove the dog from the army

`draft` uses the same army function that already hands ordinary
explorers to the scout manager. Take the dog out of the pool and
clear only its own aim. Check both the explorer's ID and an
unrelated soldier's aim with the actual army manager.

| [Totals in the eight games](results/classic_scout_pool.csv) | Ordinary orders | Scout alone |
| --- | ---: | ---: |
| Attack orders naming the dog first | 1,147 | 0 |
| Samples with the dog exploring | 140 | 227 |
| Iron patches discovered by minute 45 | 36 | 40 |
| Iron patches staffed by minute 45 | 21 | 24 |
| Gold patches discovered by minute 45 | 43 | 43 |
| Gold patches staffed by minute 45 | 24 | 23 |

Five games were unchanged. In 1716 a loss became a win, yet the
final lead changes in the three affected games were −37,726,
+59,523 and −42,064. At matched times our side lost 57 more
citizens, had 40 more workers, collected 5,628 less gold and
42 less iron. The lead after unit losses averaged −2,533,
with a zero median and −11,399 after dropping the best map.

## Both seats and fresh starts

**Classic now removes the dog from the army pool when the explorer
takes it.** The [change](../../data/ai/classic_lua/explore.lua)
preserves the training decision, the purchase time and the existing
Explore action. A separate [regression test](../../tools/classic_ai/home_tests.lua)
checks that a second scout pass cannot take the same dog twice or
clear another guard's target.

The [16 new maps](results/classic_scout_handoff_games.csv) cover
1273–1288 from both seats. Test each with 0, 1, 5 and 10 extra
draws at Copper. The handoff happens earlier. These are 32 openings
with four continuations apiece. The [two control seats](results/classic_scout_handoff_controls.csv)
replayed each zero-draw map identically. On six maps covering eight
seats the first different order came after assignment. The other
96 comparisons replayed without order changes.

Across 128 comparisons the number of attack orders naming the dog
first fell from 8,439 to zero. Of those, 7,155 were orders for the dog
alone. No dog hit an enemy. A multi-unit command does not identify
every participant. The high order count reflects repeated commands
to the same animals. The number of Explore orders fell from 1,116 to
129 as dogs kept their original assignment.

The passive surveys on the zero-draw starts reproduced the first
45 minutes of the corresponding ordinary games. Count each patch
once per game. Discoveries include other units' observations.

| Across 32 starts | Ordinary orders | Scout alone |
| --- | ---: | ---: |
| Attack orders naming the dog first | 2,127 | 0 |
| Samples with the dog exploring | 779 | 947 |
| Dog deaths by minute 45 | 26 | 28 |
| Deaths credited to towers | 12 | 14 |
| Iron patches found by minute 30 | 148 | 163 |
| Gold patches found by minute 30 | 148 | 169 |
| Iron / gold found within 24 tiles by minute 45 | 86 / 87 | 85 / 85 |
| Iron / gold staffed by minute 45 | 96 / 100 | 97 / 102 |

This solved the conflicting orders. Earlier discoveries rarely
translated into another staffed patch. In the [full games](results/classic_scout_handoff_spread.csv)
both policies finished with 23 wins, 30 losses and 75 time limits,
including three longer continuations. At matched times the mean
net lead from deliveries after losses rose by 575 resources. The
median map was unchanged, three improved, three regressed and the
[mean without the strongest map](results/classic_scout_handoff_influence.csv)
was −1,034. The AI lost 133 more land citizens in combat and the
mean military exchange fell by 349. Keep these wider outcomes
separate from the direct evidence of control and map discovery.

Replaying 45 minutes with both players on `9ce034e29a` and then
both on the new handoff removed 87 such orders on 1952 and 44 on
1954. The first difference on both maps was an empty defense group
disappearing at player two's scout assignment. Purchases and
assignment times matched in all six seats. A later dog on 1952
had a different ID after the game had already diverged. On 1951
all ticks and log entries repeated exactly.

## Direct the dog to search near town

`homescan` added a search for unexplored gaps within reach of
the starting town. It requested no searches. Its five-minute
timer ran from game start, and the dogs were assigned between
9:43 and 15:21. Its ticks and game logs were identical to `draft`.

[Starting that timer on assignment](results/classic_scout_clock.csv)
gave 23 moves on six maps. `surveytime` left the search after
four moves or five minutes at most. Relative to `draft` it found
one more iron patch and one fewer gold patch by minute 45. The
number of iron patches within 24 tiles of town stayed at 20.
Staffed iron patches fell from 24 to 22. The total for staffed
gold stayed at 23. This route missed its intended purpose.

The mean lead rose 2,481, with a zero median and −11,727
without the best map. Individual changes reached +101,941
and −110,596. On 1718 `draft` lost and `surveytime` still had
no result at 300 minutes. On 1715 both lost after extending
`draft`. Keep the scripted search separate from the ownership
correction.

## Reproduction

Use [the pilot overlays](CLASSIC_ROLL_DEVELOPMENT.md#reproduce-the-response-pilots).
Run the ordinary games for 9,000 seconds, and the paired observers
`sight`, `trail`, `homemap` and `timemap` for 2,700 seconds. Use the
same seat for each run. The comparison command accepts `--plan`
for the list of one-sided time limits to run for 18,000 seconds.

```bash
make_arm surveytime roll-draft roll-homescan roll-surveytime
make_arm timemap roll-draft roll-homescan roll-surveytime roll-map
python3 -I "$p/copper_scouts.py" "$pilot_bank" {1713..1720} \
    --trial draft --trial homescan --eyes "${pilot_bank}Scout" --longer "${pilot_bank}_long"
python3 -I "$p/copper_scouts.py" "$pilot_bank" {1713..1720} \
    --reference draft --trial surveytime --eyes "${pilot_bank}Scout" --longer "${pilot_bank}_long"
```

For the mirrored check use the same mining build, PGO simulator
`17a0b17d414a` (SHA-256 prefix), and mining opponent. Run `home`
and `draft` for 9,000 seconds at all four offsets. Run `sight` and
`trail` at zero for 2,700 seconds. Extend the games listed by
`--plan` to 18,000 seconds with identical settings. With the two
ordinary banks in `$out/games1` and `$out/games2`, the survey runs
in `$out/eyes1` and `$out/eyes2`, and the longer runs in
`$out/long1` and `$out/long2`, combine the verified pairs.

```bash
for seat in 1 2; do
    for n in {1273..1287..2}; do
        python3 -IB "$p/copper_scouts.py" "$out/games$seat" "$n" "$((n+1))" \
            --trial draft --offsets 0 1 5 10 --longer "$out/long$seat" --eyes "$out/eyes$seat" \
            >"$out/dog${seat}_$n.csv"
    done
done
python3 -IB "$p/copper_confirm.py" join draft "$out/combined" "$out"/dog{1,2}_*.csv \
    --seeds {1273..1288} --controls "$out"/games{1,2}
```
