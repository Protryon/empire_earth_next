# How much did Yellow's start help?

In [game eight](CLASSIC_GAME_8.md), Yellow held all eight of the closest
metal deposits to its town and crossed the halfway line to take a ninth.
Blue actually had a **closer fourth mine**. Yellow's advantage appeared as
soon as the towns needed a fifth.

![Game eight with the three towns and all 23 reported metal deposits. Yellow staffed the eight within 28 tiles of home and one nearer Blue.](results/classic_pace_eight_mines.svg)

| Straight-line tiles from town to the ranked deposit | Blue | Red | Yellow |
| --- | ---: | ---: | ---: |
| Fourth | 14.1 | 15.1 | 17.0 |
| Fifth | 24.6 | 27.6 | 17.8 |
| Sixth | 30.1 | 33.1 | 20.6 |
| Seventh | 31.2 | 33.1 | 22.7 |
| Eighth | 32.6 | 36.4 | 27.2 |
| Ninth | 35.5 | 42.2 | 37.4 |

Use the [town coordinates](results/classic_pace_eight_towns.csv) and
[reported deposits](results/classic_pace_eight_deposits.csv) from the
matched opening. The human's log has 28 of the 29 deposits in the AI
reports, including stone. Gold at (85, 110) appears only when Classic
occupies Blue's slot. Every overlapping ID has the same type and
coordinates. See the [metal distances](results/classic_pace_eight_rank.csv).

The 28-tile circles make the comparison visible. They have no role in the
AI. This map omits terrain, routes and unknown deposits. A marker says
nothing about whether a worker can reach a deposit or survive the trip.

## The iron at (59, 90)

This patch was 4.8 tiles closer to Blue. Yellow made repeated attempts
to keep it. Times are rounded to the nearest second.

| Time | Evidence in the human game |
| --- | --- |
| 30:34 | Yellow ordered a settlement at (57, 90). |
| 32:59–33:17 | Red's clubmen killed three citizens near the iron. |
| 42:41–44:40 | Blue killed an iron worker, then destroyed the completed Town Center. |
| 49:01 | Six workers were assigned again. |
| 52:06 | Yellow ordered a new settlement on the same tile. |
| 55:44 | The tower order at (62, 90) recorded five miners and no tower coverage. |
| 58:31 | The first armed tower report at that spot put the iron in range. |
| 70, 85 and 100 minutes | All three samples showed six assigned on each of the same five gold and four iron patches. |
| 91:37–91:45 | Blue's Phalanxes killed six iron workers. Two had received short dodge orders. |
| 92:01–94:01 | The reported crew fell to zero, then returned to six. |

The [event list](results/classic_pace_eight_front.csv) keeps orders,
losses and the first and last armed reports at the tower site. The
[crew history](results/classic_pace_eight_mine.csv) records changes in the
reports for deposit 463. The first sampled assignment can be later than
the first order. A full crew can still be walking. The
[other mine samples](results/classic_pace_eight_samples.csv) take the
closest report within 15.5 seconds of each listed time. Missing rows mean
no qualifying report. Blue's human orders do not produce AI mine reports.

## Five changes of seats and permissions

Repeat the [game eight setup](CLASSIC_GAME_8.md#replacing-blue-with-classic)
for 135 game minutes. Use the same PGO simulator and map, initial
stock, lobby, starting upgrades and three balanced Classic controllers.
Keep Blue on ordinary sight with real garrison occupants. The two
opponents retain their playtest permissions for enemy reports and
garrison credits except in the ordinary run. All use full prices and
the lobby setting `cheats=none`.

The playtest package uses `e01b328c62`. The second package uses
`9dd62fbcf9`, before the paired gun change. Check the first site lists
for Red and Yellow and all three sets of upgrade keys. Use the nearest
half-minute sample before the player conceded. Each cell gives **gold
and iron delivered / army count** at 112:30.

| Run | Seats on second package | Blue | Red | Yellow |
| --- | --- | ---: | ---: | ---: |
| original | None | 21,327 / 73 | 16,123 / 2 | 35,301 / 103 |
| blue | Blue | 12,905 / 17 | 25,674 / 72 | 35,326 / 79 |
| rivals | Red and Yellow | 8,765 / 0 | 24,977 / 10 | 39,752 / 139 |
| recent | All | 15,694 / 42 | 20,323 / 15 | 33,859 / 61 |
| ordinary | All, same permissions | 15,459 / 32 | 15,956 / 30 | 28,345 / 66 |

Yellow led both measures in every row. Blue did best on metal with the
original package. The three-way interaction is important. In the
`recent` game Blue had 45 metal workers at minute 60 and just 25 at
minute 65. Between 58:39 and 71:24 Yellow knocked down one of Blue's
Town Centers and Red took three more. Blue also went without a stone
worker in 103 of 125 samples from just after minute 50 through 112:30.
These are reasons to investigate lost access to resources.

These five runs share one map. They cannot establish the strength of
a release or isolate the value of the two permissions. Use
[paired games on new maps](CLASSIC_RELEASE_COLUMNS.md) for that first
question.

[Seat histories](results/classic_pace_eight_levels.csv) separate fishing
boats from land workers and count the military as recorded in the game
sample. `used` is cumulative deliveries plus 2,550 starting resources
less ending stocks. The [comparison checks](results/classic_pace_eight_rematches.csv)
show the common checksum and command prefixes and first different command
time in milliseconds. Also see [losses by attacker](results/classic_pace_eight_losses.csv)
and [completed Town Centers lost by Blue](results/classic_pace_eight_centers.csv).

## Does Yellow need Carthage?

Yellow's position led on metal in eight of nine games by minute 70,
even though it led in only one at minute 30. At 112:30 its lead over
the richer of the two opponents averaged 8,994 metal, with a median of
9,370. It also held a clear age lead in eight games. It had the
largest army in just five.

Keep all three seats on the ordinary settings and `9dd62fbcf9`. Keep
Blue's original upgrades. Give each opponent one of the three sets of
starting bonuses. H is the human's Expansionism and spear cavalry
package, B is Byzantine Rome, and Y is Carthage. The codes give the
bonuses in Blue, Red, Yellow order. HBY reuses the ordinary run above.
Check every starting upgrade, stock, town location and opening site
list. Take the 112:30 sample in every game, including one that ended
before the scheduled 135 minutes.

| Bonuses | Blue metal / army | Red metal / army | Yellow metal / army |
| --- | ---: | ---: | ---: |
| HBB | 14,818 / 41 | 21,109 / 25 | 30,479 / 58 |
| HBH | 14,551 / 27 | 17,820 / 29 | 34,086 / 184 |
| HBY | 15,459 / 32 | 15,956 / 30 | 28,345 / 66 |
| HHB | 15,264 / 32 | 20,896 / 6 | 30,789 / 121 |
| HHH | 24,631 / 66 | 15,826 / 10 | 28,842 / 63 |
| HHY | 18,087 / 32 | 22,312 / 132 | 29,552 / 74 |
| HYB | 16,204 / 44 | 22,602 / 135 | 21,506 / 73 |
| HYH | 11,882 / 16 | 26,752 / 58 | 35,128 / 36 |
| HYY | 8,664 / 0 | 17,474 / 13 | 31,772 / 99 |

At minute 60 Yellow had the most land workers in all nine games and
the most metal workers in eight. The medians were 136 land workers
and 51 metal workers for Yellow, 95 and 30 for Red, and 65 and 24 for
Blue. The median lead over the stronger rival in metal deliveries grew
from 960 then to 2,623 at minute 70 and 6,689 at minute 100.

Two comparisons help interpret the position. With identical bonuses
(HHH) Blue still led Yellow by 411 metal at minute 60. Yellow already
had 38 more land workers and 12 more fishing boats. At 112:30 Yellow
was two ages ahead with 4,211 more metal even though Blue had three
more troops. Swapping the opponents' original bonuses (HYB) gave Red
a lead of 1,096 metal and 62 troops over Yellow. Both reached the same
age. Carthage could succeed in either seat.

The [starting checks](results/classic_pace_eight_bonuses.csv) and
[three-seat samples](results/classic_pace_eight_positions.csv) cover
one map with one run per combination. The local player slot has
different checks for custom civilizations, so Blue always kept H.
These games show that Yellow could build its lead without the fishing
bonus. They leave geography, early contact, opponent choices and
subsequent random draws intertwined.

The [food and Copper comparison](CLASSIC_GAME_8_FOOD.md) separates
collection on land, fishing, citizen losses and the wait for farms.

A [later rematch of the same opening](CLASSIC_GAME_8_COLUMNS.md) follows
Blue's catapults and escorts through two attacks, the capture of a mine
and deliveries to a new settlement.

## After game eight on fresh Continental maps

The later package won 17, lost seven and left eight open against
the playtest AI. The clearest improvement was in worker survival and
metal supply. Results on Low were close. We still need to understand
why the larger armies at the end often had less fighting strength.

Use `e01b328c62` for the playtest package and `8b98ac7243` for
the later one, including the [barracks change](CLASSIC_FRONTLINE_UPGRADES.md).
This predates the crowded-shore fix. Use the archived PGO executable,
rules and [paired setup](CLASSIC_WOODLINE.md#sixteen-fresh-maps).
Play a mirror and both seat orders of the challenge on 65401–65416.
Small Continental, Medium, random civilizations, Prehistoric start,
High on seed remainders 0 and 3 modulo four and Low otherwise.
Both sides had the same Classic permissions as the two computers
in game eight, including `sees_all=1` and `fills_garrison=1`. The
logs show `cheats=none` and full prices. The permissions are separate
from those settings.
All 48 games passed the script, setup and trace checks. No exclusions.
This tests the whole change since the playtest in ordinary 1v1
matches. The three-player rematches above answer the geography question.

| Check | Wins | Losses | Open | Maps ahead / even / behind |
| --- | ---: | ---: | ---: | ---: |
| 150 min | 3 | 2 | 27 | 1 / 15 / 0 |
| 210 min | 10 | 5 | 17 | 5 / 10 / 1 |
| 300 min | 17 | 7 | 8 | 7 / 8 / 1 |
| Low at 300 | 7 | 6 | 3 | 1 / 6 / 1 |
| High at 300 | 10 | 1 | 5 | 6 / 2 / 0 |

Score a win +1, a loss −1 and an open game zero. Average both
challenge seats on each map. The mean at 300 minutes was +0.3125,
median zero. The mean stayed between +0.267 and +0.367 when dropping
any one map. The two-sided sign test on the eight nonzero maps
gives p = 0.070. The resource split covers only eight maps each.

### When the difference appeared

Match the challenger to its own seat in the playtest mirror. Average
the two differences on each map before summarizing. At minute 90 the
new policy had collected more metal on 14 maps. Bronze arrived a
median of 40 seconds sooner, averaging 140 seconds sooner. The
opening gain in workers was uneven, particularly on Low.

| Change | Mean | Median | Maps up / down |
| --- | ---: | ---: | ---: |
| Workers at 60 min | +3.3 | +6.5 | 9 / 7 |
| Workers at 90 min | +6.3 | +0.75 | 8 / 7 |
| Metal at 90 min | +1,026 | +989 | 14 / 2 |
| Armed land units at 90 min | −2.7 | −5.25 | 6 / 9 |
| Armed land strength at 90 min | +13,211 | +34,827 | 10 / 6 |
| Epoch at the final paired sample | +0.69 | +0.75 | 11 / 2 |
| Workers | +40.3 | +46.5 | 15 / 1 |
| Workers killed | −56.3 | −63.25 | 2 / 14 |
| Army | +10.8 | +5.75 | 10 / 6 |
| Army strength | −299,306 | −491,734 | 6 / 10 |
| Military exchange | +2,437 | −471 | 7 / 9 |
| Exchange adjusted for spending | +5,441 | +1,049 | 10 / 6 |
| Metal | +4,809 | +4,123 | 14 / 2 |
| Deposits | +19,244 | +16,064 | 14 / 2 |
| Increase in stores | +10,856 | +9,648 | 13 / 3 |
| Increase in stored wood | +1,259 | +1,524 | 10 / 6 |
| Spending | +8,388 | +7,061 | 12 / 4 |

Rows from epoch onward use the last shared sample in each seat pair.
More than half the extra deliveries went into stock. Only 12% of
that extra stock was wood. Spending is deposits less stock growth.
Raw exchange counts enemy military losses less ours at replacement
cost. The adjusted figure accounts for how quickly the two sides can
replace them. Track the raw cost for tactics and the adjusted cost for
strategy. Army strength at the end includes the other military
branches, unlike the land count at minute 90.

On Low at minute 90 the mean changes were −2.4 workers, −6.4 armed
land units and +290 metal. On High they were +15.1, +1.1 and +1,762.
By the final shared sample Low still gained 23.6 workers on average,
but spending was up only 3,600 versus 13,176 on High. Check which
resource stalled replacements in Low towns. Narrow losses from
these maps can suggest follow-up tests, but should stay separate
from independent comparisons.

The repeat panel is fixed at 65501–65516 with the same policies,
runner, scoring and stock rotation. Keep the two sets separate in
the report and show all maps together as a secondary summary.

[Games](results/classic_pace_eight_since_games.csv) ·
[Effects](results/classic_pace_eight_since_effects.csv) ·
[Outcomes](results/classic_pace_eight_since_outcomes.csv) ·
[First orders](results/classic_pace_eight_since_decisions.csv) ·
[Final paired changes](results/classic_pace_eight_since_summary.csv) ·
[Seat changes by time](results/classic_pace_eight_since_timing.csv) ·
[Timing by stock](results/classic_pace_eight_since_clocks.csv)

## Independent repeat

Keep both packages, settings and scoring frozen from the first run.
The repeat finished with **18 wins and 14 losses** against the
playtest version. The later AI still delivered more metal and
spent more. The large improvement in worker survival did not
repeat. In this second set, the median change at the common
endpoint was −9.5 land workers and +11 land workers killed in
combat. All 48 runs including the mirrors passed.

| Repeat | Wins | Losses | Open | Maps ahead / even / behind |
| --- | ---: | ---: | ---: | ---: |
| 150 min | 8 | 4 | 20 | 5 / 10 / 1 |
| 210 min | 12 | 9 | 11 | 5 / 8 / 3 |
| 300 min | 18 | 14 | 0 | 3 / 12 / 1 |
| Low at 300 | 9 | 7 | 0 | 2 / 5 / 1 |
| High at 300 | 9 | 7 | 0 | 1 / 7 / 0 |

The repeat alone had a mean score of +0.125, median zero, 95%
map bootstrap interval −0.125 to +0.375 and sign test p = 0.625.
The median improvement per map was 2,367 metal delivered and
5,118 spent. The median Bronze date was 224 seconds earlier on
the 14 maps with both seat timings available.

### Across the two panels

Combining them for context gives **35 wins, 21 losses and eight
open**. High accounted for 19 wins, eight losses and five open.
Low had 16 wins, 13 losses and three open. The later version was
ahead on ten maps, even on 20 and behind on two. The pooled mean
was +0.219, median zero, bootstrap interval +0.063 to +0.391.
The sign test on the 12 nonzero maps gives p = 0.039. This
includes the first panel that prompted the repeat. It cannot
substitute for the independent result above.

| Change from the game 8 version | Maps | Mean | Median |
| --- | ---: | ---: | ---: |
| Bronze arrival, seconds | 30 | −147 | −73 |
| Land workers at 60 min | 31 | +5.6 | +9.5 |
| Land workers at 90 min | 31 | +1.6 | +1.5 |
| Armed land units at 90 min | 31 | −1.9 | −1 |
| Land strength at 90 min | 31 | +35,494 | +51,911 |
| Metal at 90 min | 31 | +835 | +988 |
| Land workers at the common end | 32 | +17.8 | +26.75 |
| Land workers killed in combat | 32 | −29.4 | −42.5 |
| Metal delivered | 32 | +3,250 | +3,363 |
| Spent | 32 | +5,230 | +5,184 |
| Military exchange at cost | 32 | +613 | −748 |
| Exchange adjusted for relative income, discounting stored wood | 32 | +2,170 | +316 |

The raw exchange measure still matters. In 19 of 32 maps the later
version paid more for its losses relative to its opponent. Higher
spending and earlier metal access were more consistent across both
sets than higher worker survival. Separate those from changes in
how a group actually fights.

[Repeat runs](results/classic_pace_eight_repeat_games.csv) ·
[Paired effects](results/classic_pace_eight_repeat_effects.csv) ·
[Map outcomes](results/classic_pace_eight_repeat_outcomes.csv) ·
[Decisions](results/classic_pace_eight_repeat_decisions.csv) ·
[Repeat summary](results/classic_pace_eight_repeat_summary.csv) ·
[Seat timing](results/classic_pace_eight_repeat_timing.csv) ·
[Repeat timings](results/classic_pace_eight_repeat_clocks.csv) ·
[Pooled outcomes](results/classic_pace_eight_combined_pooled.csv) ·
[Pooled measures](results/classic_pace_eight_combined_clocks.csv)

## Later comparison before the Islands changes

Classic at `716ee7084c` won **36, lost 22 and left six open** against
the game eight package. Worker survival and metal delivery improved
in both blocks. At the paired endpoint the median military exchange
also improved, by 1,514 resources at list prices.

Use the same game eight proxy as above. The playtest log did not
record its exact commit. This comparison stops before forward gold
and the faster Islands opening. It compares two Classic policies on
Continental. It does not estimate the chance of beating a person or
the effect of any single change.

| 300-minute result | Wins | Losses | Open | Maps ahead / even / behind |
| --- | ---: | ---: | ---: | ---: |
| First 16 | 19 | 10 | 3 | 6 / 9 / 1 |
| Second 16 | 17 | 12 | 3 | 5 / 10 / 1 |
| All 32 | 36 | 22 | 6 | 11 / 19 / 2 |
| All Low | 19 | 10 | 3 | 6 / 9 / 1 |
| All High | 17 | 12 | 3 | 5 / 10 / 1 |

At 150 minutes it was 9–7 with 48 still going. At 210 it was
29–15 with 20 still going. Use +1, −1 or zero for each challenge,
then average the two seat orders on each map. The final average was
+0.219 with median zero and 95% map bootstrap interval +0.063 to
+0.391. Dropping any one map gives +0.194 to +0.258. The two-sided
sign test on 13 nonzero maps gives p = 0.022. The second block alone
gave +0.156, interval −0.063 to +0.375 and p = 0.219. High was 10–4
in the first block and 7–8 in the second.

### What improved in the later comparison

Compare each new town to that same seat in the old mirror, through
the last regular sample available to both runs. Average the two
changes on each map before taking the median. The endpoint army
count includes ships. The earlier land measures exclude them.

| Change from game eight | Maps | Mean | Median | Maps up / down |
| --- | ---: | ---: | ---: | ---: |
| Bronze arrival in seconds | 30 | −200 | −165 | 7 / 23 |
| Land workers at 60 min | 32 | +4.25 | +2 | 17 / 15 |
| Fishing boats at 60 min | 32 | +2.42 | +2.75 | 23 / 9 |
| Land workers at 90 min | 30 | +7.48 | +10.25 | 19 / 10 |
| Armed land units at 90 min | 30 | +4.02 | +4.5 | 17 / 13 |
| Armed land strength at 90 min | 30 | +26,121 | +50,395 | 20 / 10 |
| Gold and iron at 90 min | 30 | +872 | +775 | 25 / 5 |
| Epoch at the paired end | 32 | +0.50 | +0.50 | 20 / 7 |
| Land workers | 32 | +22.94 | +31 | 22 / 10 |
| Land workers killed in combat | 32 | −36.61 | −44 | 9 / 23 |
| Army | 32 | +14.28 | +14.75 | 21 / 11 |
| Strength | 32 | +504,237 | +179,454 | 17 / 15 |
| Metal delivered | 32 | +3,797 | +3,757 | 25 / 7 |
| Deposits less closing stock | 32 | +7,854 | +9,556 | 25 / 7 |
| Military exchange at cost | 32 | +2,073 | +1,514 | 18 / 14 |
| Income-adjusted exchange discounting saved resources | 32 | +4,544 | +2,926 | 20 / 12 |

Mean metal delivered rose 8.8%, average land workers rose 20.8%,
and worker combat deaths fell 25.0%. The 6.5% rise in resources
used excludes unspent balances. This is a use estimate. The shared
starting resources cancel in differences, and credits such as refunds
can still affect the stock. Of 3,057 extra wood delivered on average,
1,850 was still banked. Better economy and relative exchange were
more consistent than the size of the military gain. In the second
block, the final army was only 1.25 units larger on average and
2.5 smaller by median.

### Reproduction and coverage

Run seeds 66801–66816 and 66901–66916. Use a game eight mirror
and both seat orders of the challenge, full prices, no cheats, and
the same settings and permissions as above. The fixed runner
was `1265e05f22`, executable SHA-256 beginning `aa654b35d77b`,
database identifier `a278a638706f95e4`. The old script tree lacks
`airlift.lua`, `coast.lua` and `lift.lua`. Confirm the older policy
does not import those modules and verify the fallback bytes and
source manifest against the actual runner checkout for each seat.
All 96 runs passed. No maps were excluded from the final outcome.
At 90 minutes omit 66815 and 66901 from that clock only because
at least one game had already finished. Use Bronze dates only
when all four paired dates are available.

[Games](results/classic_pace_eight_later_games.csv) ·
[Paired towns](results/classic_pace_eight_later_seats.csv) ·
[Orders](results/classic_pace_eight_later_decisions.csv) ·
[Outcomes](results/classic_pace_eight_later_outcomes.csv) ·
[Economy and exchange](results/classic_pace_eight_later_measures.csv) ·
[Epochs](results/classic_pace_eight_later_clocks.csv) ·
[Land forces](results/classic_pace_eight_later_land.csv) ·
[Economy by clock](results/classic_pace_eight_later_timing.csv) ·
[Seat changes](results/classic_pace_eight_later_milestones.csv)
