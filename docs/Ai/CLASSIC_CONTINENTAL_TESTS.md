# Six Continental experiments on new maps

These were tests of specific decisions in older versions of Classic.
The clearest gain was saving miners under siege. The granary rule also
put more farmers to work in the first ten minutes. Both are already on
by default. None of these changes established an overall win advantage.

Each comparison used its own 24 new Small Continental seeds and its own
reference. Both players started in Prehistoric with random civilizations,
Medium balanced Classic, Standard settings and alternating pairs of High
and Low resources. Play a mirror of the reference and then substitute
each seat separately. This gives 432 games and 288 substitutions with
the same profile-guided simulator, prices and logging. A shared mirror
counts once among the games. Each candidate has 48 outcomes.

| Decision | Seeds | Reference | Candidate | Changed seats | 150 min | 210 min | Final at 300 min |
| --- | --- | --- | --- | ---: | --- | --- | --- |
| Finish the escort | 57301–57324 | `3720e23b8a` | [patch](../../tools/classic_ai/pilots/recovery/continental_escort.patch) | 30 | 5/5/38 | 14/14/20 | 19/21/8 |
| Renew granary funds | 62301–62324 | `5d9fd73acf` | `6c4e5e7d48` | 6 | 6/6/36 | 17/17/14 | 19/21/8 |
| Redirect hiring | 57201–57224 | `3e3e92b977` | [patch](../../tools/classic_ai/pilots/recovery/continental_hiring.patch) | 23 | 6/7/35 | 16/16/16 | 22/23/3 |
| Shelter miners | 62101–62124 | `185dcd5ebe` | `70bff049b3` | 28 | 5/6/37 | 14/15/19 | 20/19/9 |
| Withhold exposed repairs | 57601–57624 | `e14da131e0` | [patch](../../tools/classic_ai/pilots/recovery/continental_tower.patch) | 13 | 3/2/43 | 13/11/24 | 20/19/9 |
| Rotate spare workers | 57801–57824 | `e14da131e0` | [patch](../../tools/classic_ai/pilots/recovery/continental_spare.patch) | 42 | 5/4/39 | 16/12/20 | 18/19/11 |

Read outcomes as wins, losses and open games. The final column stops
at victory or the cap. No score substitutes for victory. Each archived
patch applies inside `data/ai` at the reference in its row. Applying
each and comparing the resulting scripts byte for byte with the tested
candidate verified all four. The [games](results/classic_pace_continental_tests_matches.csv)
and [outcomes by start](results/classic_pace_continental_tests_outcomes.csv)
include all seeds.

Compare each changed seat with the same player in the mirror at their
last shared regular sample. Average the two differences on a map,
including zeros, then give every map equal weight. Here are the means
in resource units per seat. Metal includes gold and iron. Use is
deliveries less growth in stocks. Raw exchange is enemy military losses
less own losses at unit prices. The last column adjusts exchange for
each side's use, so accumulating surplus wood cannot inflate buying power.

| Decision | Metal | Use | Raw exchange | Exchange adjusted for use |
| --- | ---: | ---: | ---: | ---: |
| Finish the escort | −4 | −1,744 | −132 | −776 |
| Renew granary funds | −211 | −1,044 | −120 | −595 |
| Redirect hiring | −568 | −1,332 | −124 | −620 |
| Shelter miners | −258 | −11 | +688 | +537 |
| Withhold exposed repairs | +435 | +807 | −536 | −242 |
| Rotate spare workers | −36 | −582 | −3 | −56 |

[Per-seat results](results/classic_pace_continental_tests_cases.csv) ·
[First command differences](results/classic_pace_continental_tests_actions.csv) ·
[Means, medians and map signs](results/classic_pace_continental_tests_measures.csv) ·
[Local effects](results/classic_pace_continental_tests_paired.csv)

The tables include the two-sided sign test excluding ties, 95% intervals
from 10,000 resamples of whole maps and the range of means after dropping
one map. These are descriptive in a collection of experiments with many
secondary measures. Use short windows to check the actual decision.
Later results include subsequent choices, different random draws and
changes in how long the players survive.

## Save the miners and get them earning again

Follow the [registered crew test](CLASSIC_MINE_SHELTER.md). We matched
92 orders to accepted movement receipts. For the first withdrawal in each
of 28 seats, follow the same 116 people in both games. The initial
casualty is outside the crew. All 28 had five minutes of observation.

| Through | Enemy kills of crew | All land citizens killed by enemy | Crew making a delivery | Non-wood deliveries | Gold and iron |
| --- | ---: | ---: | ---: | ---: | ---: |
| 5 minutes | 75 → 25 | 438 → 399 | 59 → 56 | 1,902 → 502 | 1,340 → 228 |
| 10 minutes | 81 → 32 | 858 → 710 | 59 → 62 | 3,174 → 1,935 | 2,196 → 828 |
| Common end | 97 → 89 | 5,551 → 5,605 | 60 → 86 | 14,010 → 25,303 | 5,455 → 11,196 |

At five minutes, deaths from enemy fire in these crews fell by 1.04
per seat on average across all maps, median 1.25. Fifteen maps improved,
eight tied and one worsened. Among affected seats alone, deaths fell by
1.79 on average, median one. Kills of other workers rose by eleven
during that window. At ten minutes the crew saved 49 lives and the
rest of town saved 99. Those gains did not persist across town through
the common end.

The early cost was real. Only seven withdrawn miners delivered the
original resource within five minutes, down from 58. Crew receipts
eventually rose, but the whole economy still delivered 0.47% less
metal. Keep the withdrawal. Test safe reassignment to a different mine
before sending more workers back to the site under bombardment.

Count enemy kills separately from other recorded deaths. On 62123
seat one a crew member died to a hippo about 24 minutes later.
The paired analyzer now uses the opposing seat and excludes off-map
records for the enemy count. Neither filter changes the five-minute
finding.

[Command checks](results/classic_pace_continental_tests_moves.csv) ·
[Withdrawals](results/classic_pace_continental_tests_orders.csv) ·
[Crew receipts and casualties](results/classic_pace_continental_tests_crews.csv) ·
[Town samples](results/classic_pace_continental_tests_town.csv)

Crew rows use event times, including shorter windows when clipped at
the common end. Town rows use regular samples bounding the interval and
require full coverage, available in 27 pairs at ten minutes. In these
tables 18,000 seconds or 300 minutes denotes the end of shared coverage.

## Renew the granary reservation

The [university purchase](CLASSIC_GAME_8_FOOD.md) renewed funds in 13
seats and changed an order in six. Integrate the last reported number
of staffed fields from the first renewal to each horizon. At ten minutes
the affected comparisons gained 62.7 farmer-minutes in total,
2,430.7 → 2,493.4 across the 13 pairs. Across all 24 maps that gives
+1.31 per seat, median zero. Five maps improved and one worsened.
Both sides had 374 staffed fields by that point. The advantage came
from earlier work.

At twenty minutes the gain was 166.1 farmer-minutes, with 505 → 527
staffed fields and 715 more food delivered. Four of the six changed
players finished Bronze sooner, with differences ranging from 52 seconds
earlier to 115 seconds later. At the common end farmer-minutes fell
from 62,641 to 58,483. Use fell 0.70% across the full comparison.
Keep the short reservation for the queued project. There is little
evidence here for extending it beyond that purchase.

[Renewals](results/classic_pace_continental_tests_gate.csv) ·
[Staffing and deliveries](results/classic_pace_continental_tests_farm.csv).
The last interval runs to the common end.

## Keep a productive raid separate

This variant reassigned only the missing ordinary escorts from a proposed
raid against the same opponent. A second guard stayed home. Of 30 first
transfers, 27 columns marched within two minutes and three canceled.
The median wait to march among successes was about one second. The
median transfer took 6.5 soldiers and left 17.5 guards.

Over the next five minutes enemy civilian losses fell from 221 to 151,
while own losses rose from 84 to 90. Raw exchange swung from +14,255 to
−5,160. By ten minutes it was +24,040 → −505. Income-adjusted exchange
was still positive but fell from +42,463 to +16,367. Both were measured
across the whole side. In these short windows income excludes growth in
wood stocks. At twenty minutes, among 29 pairs still observed, enemy
civilian losses had nearly caught up at 756 → 748 and own losses fell
384 → 335. Raw exchange still fell 26,495 → 4,665.

The worst losses of use were 57317 and 57322, both seat one. In the
first ten minutes their original attacks killed ten and six citizens,
respectively. The changed forces killed none. Own civilian losses
went 0 → 3 and 7 → 4. A missing intercept alone cannot explain both.
Leave the transfer out. The test solved a delay but sacrificed immediate
pressure. [Combat windows](results/classic_pace_continental_tests_siege.csv)

## Protect workers without freezing production

In the [worker details](results/classic_pace_continental_tests_workers.csv),
losses use events through the common end. The last regular sample can
be slightly earlier. Early counts leave out the last twenty minutes.
Jobs refer to what the citizen was doing at death.

* **Hiring.** Skip producers within eight tiles of visible fighting from
  Bronze. Of 23 first changes, 21 shifted a citizen purchase to another
  producer. There were 499 shelter reports, 26 with no producer retained.
  Across 17,351 samples per side within 65 seconds of a job report, the
  share below the labor target rose from 46.8% to 47.4%. Mean active
  gatherers fell from 114.6 to 114.1. Early idle deaths rose 796 → 886.
  Full deaths rose 7,545 → 7,688 despite falling on 15 maps. The median
  change was −4.5 per seat and the mean +2.98. One seat on 57222 added
  158 deaths. This merits another trial with a shorter exposure radius
  and no reduction in production. Keep current hiring for now.
* **Repairs.** Withhold a new repair under artillery fire outside tower
  range. Try to move the selected worker to cover. In 13 complete
  two-minute windows ten towers fell in each arm. Successful cover moves
  saved two workers across four cases, 2 → 0 killed. Without a cover move,
  6 → 7 died across nine cases. The towers lost 151 seconds of combined
  life, including 74 seconds on 57618. Recorded hits rose 4 → 5. Test
  cover for the exposed worker without abandoning repairs everywhere.
* **Spare workers.** Rotating through the fallback list reached 874
  distinct workers instead of 659 with cover orders. The first change
  in 21 seats was one gather order replacing another. Idle deaths rose
  2,146 → 2,206 and all deaths rose 8,055 → 8,130. On 57824 seat one and
  57816 seat two, use fell 30,442 and 28,060. Idle deaths rose 35 → 135
  and 28 → 156. A larger surviving army at the last sample does not
  resolve this earlier failure. Leave the rotation out.
