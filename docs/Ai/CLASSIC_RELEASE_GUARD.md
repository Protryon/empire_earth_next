# Classic with home defense and recovery from lost building sites

## Comparison frozen on 1 January 2027

Test the entire candidate at `82d0246caf` against the
[previous release](CLASSIC_RELEASE_FIELDS.md) at `6c4e5e7d48` and
the fixed paid Classic reference at `a42fb5d22b`. Use new maps
63201–63232 with Prehistoric starts, random civilizations, pairs
of Low and High in rotation, and the same PGO executable, unit
prices and seat permissions. Use the Lua modules for the policy
in each seat.

Play five games on every map, starting with the previous mirror.
Change each seat in turn against the previous policy. Play both
seat orders against the fixed reference. Run until defeat or 300
game minutes. Include open games, draws and unchanged seats. Keep
interrupted maps separate and flag every error.

## Main comparison

At minute 300 score wins as +1, losses as −1 and open games or
draws as zero. Average both seat scores on a map. Use the mean
of these 32 map scores against the previous release as the primary
outcome. Show each comparison separately at minutes 150, 210 and
300, with the resource split, map signs, mean and median. Include
a two-sided sign test on nonzero maps, a descriptive bootstrap
interval sampling whole maps, and the range after dropping any
one map.

For the changes against the previous release, match each seat to
its own mirror through the final common sample. Average the two
deltas per map. Report workers and worker deaths, army, metal,
total deliveries and growth in stores. Include age, military losses,
military exchange and exchange adjusted for relative production,
both before and after the change in stores.

## Questions for this release

* How often does a town [recover a lost building order](CLASSIC_AGE_REQUIREMENTS.md)?
  Count sites replaced, reasons, requests for the next age and
  completed advances. A faster request can reduce replacements
  while the army is already under pressure.
* Does [training through an attack](CLASSIC_DEFENDERS.md) keep the
  economy intact? Report losses in ten and twenty minutes at a
  common starting time on both sides. Separate earlier changes
  from cases where the first change was a relief purchase.
* Are [miners left working](CLASSIC_MINE_REBALANCE.md) when other
  citizens can fill open jobs? Count quick stops before payment
  through minute 150. Track food, wood and metal separately.
* Check the [battery target](CLASSIC_TOWER_FOCUS.md),
  [escort recall](CLASSIC_TOWER_RECALL.md),
  [known tower](CLASSIC_KNOWN_TOWERS.md) and
  [fleet](CLASSIC_FLEET_PATROL.md) changes against their local
  comparisons. Report land attacks, forts lost, military exchange
  and attacks that never launch. Keep results from the combined
  policies separate from estimates for any single decision.

The [turn budget repair](CLASSIC_TURN_BUDGET.md) also ships with
this set. Confirm all simulations are free of script errors.

## Results on the frozen maps

One game on 63232 exceeded the Lua instruction limit while checking
a site for an age requirement at 17,153,588 ms. All five games on
that map are [listed separately](results/classic_pace_guard_release_interrupted.csv).
Keep the original error even if the [repaired search](CLASSIC_TURN_BUDGET.md#age-requirements-on-a-crowded-shore)
can finish the game. The remaining 155 games passed the opening,
script and trace checks. The score covers 31 of 32 planned maps.

| Opponent | Minute | Wins | Losses | Open | Maps ahead / level / behind |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous | 150 | 10 | 8 | 44 | 3 / 27 / 1 |
| Previous | 210 | 18 | 19 | 25 | 3 / 24 / 4 |
| Previous | 300 | 23 | 26 | 13 | 3 / 22 / 6 |
| Fixed paid | 150 | 17 | 4 | 41 | 14 / 16 / 1 |
| Fixed paid | 210 | 36 | 7 | 19 | 24 / 7 / 0 |
| Fixed paid | 300 | 44 | 10 | 8 | 21 / 10 / 0 |

At minute 300 against the previous release, the map mean was −0.048
and the median was zero. On Low the record was 14–15 with three open.
On High it was 9–11 with ten open. Omitting any single scored map
gave a mean between −0.083 and −0.017. Even the best possible result
on the interrupted map could only bring the 32-map mean to −0.016.
Against fixed paid Classic, the mean was +0.548, the median +0.5
and the leave-one-out range +0.533 to +0.567. Low went 19–7 with
six open and High 25–3 with two open.

### Towns at the last shared sample

Compare each release seat against the same seat in its previous
mirror. Average both changes per map before taking the mean and
median. Spending is estimated by subtracting stock growth. A drop
in losses helps, and an increase in exchange helps.

| Change | Mean | Median |
| --- | ---: | ---: |
| Epoch | −0.03 | 0 |
| Land workers | +5.1 | +4.5 |
| Land workers killed | −3.0 | −1.5 |
| Army alive | −4.4 | −1.5 |
| Own military losses at cost | +1,871 | +1,600 |
| Opposing military losses at cost | −612 | −963 |
| Raw exchange | −2,483 | −1,428 |
| Exchange adjusted for deposits | −3,491 | −1,358 |
| Exchange adjusted for spending | −3,538 | −2,153 |
| Food delivered | +755 | +1,303 |
| Wood delivered | +323 | −941 |
| Iron and gold delivered | −534 | −112 |
| All deposits | +521 | +2,379 |
| Growth in stores | +41 | +519 |
| Spending | +480 | +1,257 |

This package helped worker survival. The extra spending did little
to offset the deterioration in military exchange. There is no
evidence of a stronger combined release against the predecessor.
Check why attacks stalled and why expensive troops were lost before
increasing the budget for replacements.

### Lost sites and miners

In 19 of the 62 release seats the strategy replaced at least one
age requirement. Of 37 replacements, 23 followed lost foundations
and 14 lacked a qualifying plot. Recorded requests to advance went
from 480 to 476 across all seats and finished advances from 429 to
427. A replacement clears a specific obstruction. We do not see a
general improvement in age timing here.

From Copper through minute 150 or the earlier cutoff, there were
10,240 → 10,575 accepted orders to gather metal. Stops within twelve
seconds before any payment fell from 306 to 188 (3.0% → 1.8%). They
affected 244 → 142 distinct miners summed over towns. The local
[worker choice](CLASSIC_MINE_REBALANCE.md) held up while the combined
change in total metal went the other way.

### Training during a defense

There were 67 → 650 paid relief orders, including 470 marked spare,
170 breach and ten guard under the new rules. Match each to a
training receipt for the same unit on that step. Start both clocks at
the first such **new-policy** payment and require full follow-up.

| Other commands already changed | Land workers killed | Army in the field at end | Completed buildings lost | Own military losses at cost |
| --- | ---: | ---: | ---: | ---: |
| Ten minutes, 29 pairs | 508 → 519 | 965 → 608 | 228 → 291 | 75,645 → 90,165 |
| Twenty minutes, 26 pairs | 847 → 677 | 1,064 → 831 | 296 → 343 | 121,785 → 151,960 |

Only 63205 seat 2 had a full window and a relief payment at the
first changed order. It was a Stone Thrower. Worker losses went from
50 to 47 in ten minutes and 76 to 60 in twenty. At twenty minutes
the standing army went from seven to 29 and military losses at cost
from 8,240 to 5,000. That case agrees with the
[focused tests](CLASSIC_DEFENDERS.md). The other pairs include
different attacks and economic states before the payment. Keep the
distinction when interpreting the loss totals.

### Attacks and patrols

* Both policies began 411 large land formations. Departures fell
  from 252 to 234. Of the 159 → 177 without a departure, 100 → 112
  stalled, 45 → 44 returned for home duty, two → zero were short
  and 12 → 21 had no recorded reason by the cutoff. Departures
  without guns fell from 28 to 24. The number of guns departing also
  fell from 674 to 609.
* The [tower focus trial](CLASSIC_TOWER_FOCUS.md) showed that guns
  could clear more towers in selected encounters. Across the 239 → 217
  departures with ten full minutes to observe, the groups destroyed
  254 → 209 towers and lost 762 → 747 troops to towers. That is a
  rise from 3.19 to 3.44 tower kills per observed attack. There were
  26 → 25 [escort recalls](CLASSIC_TOWER_RECALL.md) and five extra
  battery assignments on either side.
* Across the whole town, the opponent destroyed 517 → 515 of our
  completed guard towers and 13 → 16 Fortresses. We destroyed
  504 → 405 completed enemy guard towers and 13 → 11 Fortresses.
  These counts use the owner credited with the final hit.
* [Known tower](CLASSIC_KNOWN_TOWERS.md) skip reports went from
  762 to 4,915. Repeated checks can concern the same tile. The new
  [patrol review](CLASSIC_FLEET_PATROL.md) reported 297 resumptions.
  Enemy kills of fishing boats fell from 552 to 508 by minute 90
  and 1,324 to 1,227 across the full shared windows. Those are
  combined outcomes, with the isolated tests linked above.

### Records

```sh
p=docs/Ai/results/classic_pace_guard_release
python3 tools/classic_ai/release_panel.py --read "${p}_games.csv" --effects "${p}_effects.csv"
```

[Scored games](results/classic_pace_guard_release_games.csv),
[seat effects](results/classic_pace_guard_release_effects.csv),
[map scores](results/classic_pace_guard_release_margins.csv),
[results by starting stock](results/classic_pace_guard_release_outcomes.csv),
[paired measures](results/classic_pace_guard_release_summary.csv)
and [age times](results/classic_pace_guard_release_ages.csv).

[Operations](results/classic_pace_guard_release_operations.csv),
[requirements and requests](results/classic_pace_guard_release_age_orders.csv),
[paid relief orders](results/classic_pace_guard_release_overrides.csv),
[matched alarm windows](results/classic_pace_guard_release_alerts.csv),
[formations](results/classic_pace_guard_release_formations.csv)
and [assault windows](results/classic_pace_guard_release_combat.csv).
