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
The next check uses 1273–1288 in both seats with Copper draws
0, 1, 5 and 10. The opening changes before Copper. Treat those
draws as variations on the rest of each game. They supply no
additional independent tests of the handoff itself.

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
