# Find food before the first hiring pause

## New maps on 1 January 2027

Compare `6c3f7411ae` with `305e01182e` on 63501–63524. Play paid
Classic from Prehistoric using the [same comparison](CLASSIC_RELEASE_COLUMNS.md),
PGO build, starting stock sequence and random civilizations. Run the
prior mirror and change one seat at a time. Keep unchanged seats,
record errors and compare both players' civilization names and full
upgrade lists. Stop on defeat or at 300 game minutes.

The first tests are the time of the first actual food payment, food
delivered through minute ten and seconds to Stone. Count the number
of workers sent, including starts with no extra search. Track citizens
on land, boats, army, iron and food at minute 30. Follow those towns
to Copper and Bronze. Report age completion counts alongside differences
on paired completions. Check the risk of a thin army, time lost to a
raid and deaths of workers, including animal attacks. Count 40 and 80
minute deliveries, use after stockpile growth, military exchange at
face value and relative to income. Compare each seat over the same
duration against its mirror, average the two seat differences per map,
then report means, medians and signs. Keep the match results separate.

## The order

For the standard land opening that aims for Spearmen, make one early
labor review after the other seats have had their first turn.
This lets the AI choose civilizations before any new move can change
the random sequence. Forecast demand on the same turn, then resume
the ordinary review schedule. Leave all purchases at their normal times.

If the first scout moves and there is no known active berry patch and
no worker assigned to food, send up to three more idle workers once.
Keep at least one idle worker available when adding scouts. Look on the
same land within twelve tiles of town, excluding the vicinity of each
prior destination. Stop on an unsafe route, unavailable worker,
unreachable tile or refused order. Keep each successful extra scout
off the construction list for this decision. A scout moves through fog
and can find nothing.

This revisits the [earlier experiment](CLASSIC_OPENING_SURVEY.md)
after the changes to hiring, mining and defense. The historic iron
allocation and early purchase experiments remain separate.

## What changed on the first twelve new maps

The new opening got the first load of food home **22 seconds
sooner on average**. By minute 80 the town had more workers on
ten maps and used more resources on nine. It also lost more
citizens in the first forty minutes. The final match score so
far was **11 wins, 10 losses and three open**. Two maps favored
the new opening, one favored the prior policy and nine tied after
the seat switch. These are the first 36 games on 63501–63512.
Keep playing the rest of the registered set.

Each row compares both seats with the same seat in the earlier
mirror. Average the differences on a map first. Time rows count
a negative change as sooner. The last column counts maps with
higher, lower and equal values, in that order.

| Change | Mean | Median | Higher / lower / equal |
| --- | ---: | ---: | ---: |
| First food deposited, seconds | −21.91 | −16.55 | 3 / 9 / 0 |
| Food delivered at 10 minutes | +32.46 | +15 | 8 / 3 / 1 |
| Stone, seconds | −6.18 | −0.25 | 6 / 6 / 0 |
| Copper, seconds | −36.90 | −61.80 | 3 / 9 / 0 |
| Bronze, seconds on 11 complete maps | −118.05 | −127.53 | 2 / 9 / 0 |
| Workers at 30 minutes | +0.46 | +1 | 7 / 5 / 0 |
| Boats at 30 minutes | +0.08 | +0.5 | 7 / 4 / 1 |
| Army at 30 minutes | +0.29 | 0 | 5 / 5 / 2 |
| Food delivered at 30 minutes | +44.54 | +67.75 | 7 / 5 / 0 |
| Iron delivered at 30 minutes | +13.04 | −6.5 | 5 / 7 / 0 |

All 24 towns did the early review. Twenty-two sent three more
scouts each. Two sent none. Both openings reached Copper in every
pair. Before the earlier end of either game, 23 new towns and
24 prior towns reached Bronze. The exception was 63505 seat one.
Of the 23 matched arrivals the new town was earlier 15 times and
later eight times. Its median gain was 95 seconds. By minute 80
the counts were 22 and 23, with 21 paired arrivals.

| Town and combat | Mean at 40 | Median at 40 | Mean at 80 | Median at 80 |
| --- | ---: | ---: | ---: | ---: |
| Land workers | +0.21 | +1 | +12.62 | +11.75 |
| Army including ships | −1.04 | −0.25 | +3.12 | +7.75 |
| Deliveries | +179 | +335 | +2,458 | +3,212 |
| Gold and iron delivered | +82 | +94 | +258 | +328 |
| Increase in stored wood | +18 | +16 | +39 | +99 |
| Deliveries less growth of all stock | +391 | +204 | +1,398 | +1,519 |
| Military exchange at listed cost | −38 | −83 | −78 | −118 |
| Exchange relative to gross income | −20 | −68 | −74 | −3 |
| Exchange relative to income after stock growth | −40 | −28 | −131 | −124 |

The income advantage was larger than the change in idle wood.
The stock adjustment includes refunds and anything else that
changed stock. The military comparisons still matter. The extra
economy did not improve the raw cost exchange in a typical game.

Use exact death times for the safety counts. Across 24 seats,
enemy kills of citizens rose from 96 to 111 through minute 40
and fell from 622 to 520 through minute 80. Hippos and elephants
killed 30 workers through minute 80 versus 16 before. No such
loss came in either opening's first ten minutes. There were 82
half-minute samples in Copper or later with fewer than eight
military units versus 116 before. The broad count includes ships.
During home alerts there were 588 samples versus 590. Idle counts
summed over those samples fell from 914 to 695. Total time on
alert fell from 17,935 to 17,510 seconds. These are measures of
exposure. The log cannot assign every idle worker to a raid.

The economy and exchange table uses the last common sample at each
cutoff. The exact kill counts above can include hits just after that
sample. The order, age and worker tables store milliseconds. The
summary converts durations to seconds before aggregating.

[First 36 matches](results/classic_pace_forage_early_games.csv) ·
[Paired endpoints](results/classic_pace_forage_early_samples.csv) ·
[First order changes](results/classic_pace_forage_early_orders.csv) ·
[Trace checks](results/classic_pace_forage_early_changes.csv) ·
[Opening and age times](results/classic_pace_forage_early_starts.csv) ·
[Scout orders](results/classic_pace_forage_early_scouts.csv) ·
[Deaths by job and attacker](results/classic_pace_forage_early_deaths.csv) ·
[Exposure](results/classic_pace_forage_early_safety.csv) ·
[Income and combat](results/classic_pace_forage_early_effects.csv) ·
[Means, medians and signs](results/classic_pace_forage_early_stats.csv)

## Earlier starts and the missing arrivals

On twelve development positions from 62401–62408, a wider search
alone got the first food home 33 seconds sooner on average. An
earlier work review alone saved 11 seconds. Together they saved
45 seconds. These runs ended at 32 minutes. Check the two changes
together on both seats of the next sixteen maps, 62409–62424.
Use the original seat against the same opponent from the field
comparison. The search alone saved 14 seconds on average with a
zero median. Both changes saved 29 seconds with a 13-second
median. Food at minute ten rose by 7.31 on average with both
changes. Only the first 12 positions were used to pick the opening.

At minute 52 the count in Copper was 26 new and 23 earlier.
Only 21 pairs had both arrivals. Six new towns were still in Stone.
Run each of those from the original start through minute 82 and
check the recorded orders and world checksums through minute 52.
Use the earlier policy's existing long games for its arrival times.
Count the first completion or stop at minute 80 for either version.
Towns already in Copper need no extension for this measure.

At minute 80 the counts were **31 new and 32 earlier**. Of 31
pairs with two arrival times, 22 were earlier and nine later.
The mean gain was 73 seconds and the median was 93. Of the
15 maps with both pairs complete, the new opening was earlier
on 12 and later on three. Keep the miss in the completion count.
The late town on 62410 lost 162 citizens. This case led to the
barracks investigation below.

[Earlier openings](results/classic_pace_forage_pilots.csv) ·
[Separate and combined trials](results/classic_pace_forage_pilot_stats.csv) ·
[Both civilizations and upgrades](results/classic_pace_forage_audit.csv) ·
[First changes and common intervals](results/classic_pace_forage_prefix.csv) ·
[First arrival through 80 and extension checks](results/classic_pace_forage_copper.csv)

## Why 62410 stayed in Stone

Seat two ordered Copper at 33:16. It needed 1,584 food, 844 gold
and 844 iron. Through minute 80 the town had 158 citizens killed by
the opponent, one by wildlife and three with no player credited.
Two instrumented repeats matched all 5,772 checks and 5,011 events
of the 82-minute replay. They explain two separate problems.

1. At 60 minutes the town had 1,631 food, 600 gold and 1,806 iron.
   On ten of the thirty half-minute reviews from minute 53 to 68
   **every active gold deposit failed the enemy check**. Gold demand
   went to zero on all ten. Even the deposit at 44,73 near the town
   failed 21 times. Relaxing that check alone would send workers
   back into the attack.
2. The barracks fell at 53:04 and the buyer queued a replacement at
   53:44. At 54:55 the town had 235 wood and the 225-wood barracks
   was affordable. A temple was next in the rotation and took 210
   wood. At 59:37 a settlement took 100. The next time the town
   could afford the barracks it started at 67:53.

Three trials at equal time illustrate the risk of scoring only
by the next age. Count paid Spearmen between the loss and minute
80, enemy kills of citizens from the start, and land workers and
army at the minute 80 sample.

| Change | Replacement location | Lost at | Spearmen | Enemy kills of citizens | Land workers | Army | Copper |
| --- | --- | --- | ---: | ---: | ---: | ---: | --- |
| Opening alone | 43,68 | 70:52 | 6 | 158 | 25 | 0 | Pending |
| Barracks first | 48,68 | 61:30 | 3 | 159 | 5 | 0 | 68:04 |
| First and near town | 47,80 | 73:30 | 33 | 148 | 19 | 0 | Pending |

Both priority changes started at 54:55. The first repeated the lost
site. Trying an eight-tile search with the broad enemy check first
replayed that branch exactly. The nearby version used the local
site checks already used for hospitals. It kept the building for
twelve minutes longer but failed to form a lasting defense. Both
priority games ended in defeat. The opening-only run stopped at 82.
Leave the two changes experimental. In 167 earlier seats, only two
towns lost their last recorded barracks in Stone, four events in
total. That count tracks logged starts and losses through minute
150. It cannot measure all production stalls. Test the earlier
loss of the field army separately.

[Town at minute 80](results/classic_pace_forage_village.csv) ·
[Building orders and losses](results/classic_pace_forage_chain.csv) ·
[Gold safety decisions](results/classic_pace_forage_gold.csv) ·
[Resource checks and queues](results/classic_pace_forage_timber.csv) ·
[Replays and revisions](results/classic_pace_forage_clocks.csv) ·
[Earlier losses by seat](results/classic_pace_forage_screen.csv)

## Where it failed on the game-eight map

Play all three towns with paid Classic. Keep Red and Yellow on
`41150644a9`. Give Blue the player's upgrades and compare that
revision to `8d1ea2c9cc`, the same policy with the two opening
changes. Restore game eight's [starting positions and packages](CLASSIC_GAME_8_REMATCHES.md).
Keep the original map, 1,800 population setting, ordinary vision,
normal garrisons and full prices. Run through minute 90.
These are rematches with AI in Blue's seat. The player's orders
are absent.

**Blue found food later on this map.** The first deposit moved
from 3:12 to 3:27 with the opening. With the original packages,
it then had a much bigger problem. Blue ordered 34 fishing boats
by minute 60. Yellow's ships had killed eleven, Red's another
fifteen. Seven of the lost boats had delivered nothing. The old
opening paid for 17 and lost none. In the two towns' respective
waits for Copper, enemy kills of citizens fell from 49 to 17
but fish delivered per minute fell from 89 to 43.

Both towns started saving for a war raft at 23:22. The one with
the new opening had 175 wood but only 17 iron. It needed 125
of each. Between 23:22 and the Copper request at 38:11 the price
was protected on 422 checks. On another 236 the latest income
would take too long to pay, and 210 had danger or a home alert.
For example, at 24:18 the forecast had slipped to 281 seconds
and the buyer spent 30 iron on a Spearman. At 24:49 it bought
a settlement. The first war raft order finally went through at
53:19. The trace with these extra counters matched all 4,366
checksums and 5,955 order and sample records through minute 62.

Try two changes, separately and together, on Blue with the new
opening. One avoids paying for fishing boats at a dock within
14 tiles of a visible enemy warship. The other keeps a previously
approved partial raft reserve during a gap in deliveries if every
short resource still has four assigned gatherers and some recent
income. Both leave emergency spending intact. The two policies
together followed the reserve trial through minute 80 in the
displayed measures.

| Blue, original packages | First warship order | Copper | Bronze | Land workers at 80 | Army at 80 | Boats paid | Sunk | No delivery before loss | Fish delivered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Prior | 28:41 | 57:28 | 88:01 | 93 | 7 | 18 | 0 | 0 | 6,020 |
| New opening | 53:19 | 66:56 | — | 91 | 2 | 57 | 52 | 18 | 2,550 |
| Opening and clear docks | 68:09 | 56:42 | 88:29 | 107 | 7 | 30 | 14 | 1 | 4,630 |
| Opening and the partial reserve | 26:50 | 61:23 | — | 95 | 43 | 20 | 9 | 6 | 4,040 |
| All three | 26:50 | 61:23 | — | 95 | 43 | 19 | 7 | 2 | 4,060 |

The last four columns run to minute 90. A dash means the age was
still unreached. The first warship order includes any purchase
route. Reading only the special raft order would miss the first
one at 53:19. Blue's opponents also made different decisions as
the games diverged.

With the player's bonuses on **all three** towns, the new opening
moved Blue's Copper arrival from 50:56 to 48:18 and Bronze from
79:15 to 69:13. At 80 it had 157 land workers and 29 military
units versus 129 and ten. Food and military gains on
this map depend on the opposing openings and the war at sea.
Use the fresh maps above for the release decision. Keep both
naval rules in testing.

[Variants, revisions and ages](results/classic_pace_forage_blue_age.csv) ·
[Requests and payments](results/classic_pace_forage_blue_dates.csv) ·
[Blue at equal times](results/classic_pace_forage_blue_economy.csv) ·
[Fleet and deliveries](results/classic_pace_forage_blue_fleet.csv) ·
[Return per lost boat](results/classic_pace_forage_blue_loss.csv) ·
[Docks and naval orders](results/classic_pace_forage_blue_ships.csv) ·
[Spending during the reserve](results/classic_pace_forage_blue_gaps.csv) ·
[Order and world checks](results/classic_pace_forage_blue_branches.csv)

## All nine pairs of opposing civilizations

Finish the two-policy comparison above with every pairing in
the [starting bonus test](CLASSIC_GAME_8_REMATCHES.md). Blue keeps
the player's seven upgrades. H means that set, B means Byzantine
Rome and Y means Carthage. Read the code as Blue, Red, Yellow.
All three towns use ordinary sight, real garrisons and normal
prices. All 18 games reached minute 90. They share one map.

| Measure for Blue | Previous mean | New mean | Median paired change | Higher / lower |
| --- | ---: | ---: | ---: | ---: |
| Stone, minutes | 20.06 | 20.24 | +0.14 | 6 / 2 |
| Copper, minutes | 54.04 | 52.76 | −2.62 | 2 / 7 |
| Bronze, minutes capped at 90 | 81.97 | 76.65 | −6.41 | 1 / 8 |
| Land workers at 80 | 124.4 | 131.2 | +15 | 5 / 4 |
| Army at 80 | 16.2 | 25.1 | +8 | 6 / 3 |
| Metal deposited by 80 | 9,441 | 10,505 | +1,737 | 6 / 3 |
| Citizens killed by enemies by 80 | 45.9 | 29.0 | −14 | 3 / 6 |
| Fish deposited by 90 | 5,587 | 5,296 | −200 | 4 / 5 |
| Fishing boats sunk by 90 | 5.7 | 11.7 | +2 | 5 / 3 |

**HBY was the only pairing in which the new opening failed to
reach Bronze by 90.** It accounted for 52 of the 54 additional
boat deaths. The other eight went from 51 to 53 losses in
total, delivered 44,260 then 45,110 fish and reached Bronze
6.23 minutes sooner on average. The cap understates the delay
on HBY. The time saved on the other eight is measured at actual
arrival. Count ties separately from the higher and lower columns.

Keep the opening. Test the first armed boat under pressure and
track how many replacements die before delivering food. The same
opening with a different opposing civilization can face a different
naval fight. This comparison holds the map fixed and cannot
measure how common that fight is across new maps.

[Age arrivals](results/classic_pace_blue_food_grid_ages.csv) ·
[First changed orders](results/classic_pace_blue_food_grid_commands.csv) ·
[Copper payment](results/classic_pace_blue_food_grid_funding.csv) ·
[Town samples](results/classic_pace_blue_food_grid_economy.csv) ·
[Fish and ships](results/classic_pace_blue_food_grid_water.csv) ·
[Individual fishing boat losses](results/classic_pace_blue_food_grid_loss.csv)
