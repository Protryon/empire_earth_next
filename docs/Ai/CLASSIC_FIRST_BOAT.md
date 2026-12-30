# Recover a dock that cannot launch its first fishing boat

## How a Stone town ran out of food

On 56323, player 1 ordered a Stone fishing boat at 19 minutes
58 seconds. The completed dock at (49, 19) accepted it. At 53
minutes 41 seconds the same boat was still in production with three
orders queued behind it, zero live boats and 441 population slots
free. The boat normally takes 30 seconds. The trace identified
the stall without determining which terrain or obstruction blocked
the exit. The town's first boat appeared in a sample at minute 105
after it had built another dock. The town never reached Copper.

The food ledger was a real secondary problem. The last forage
crews ran out of work. The town spent a stock of 1,050 food
while still waiting to advance. On a separate test run, releasing
food when a thirteenth gatherer reappeared spent 750 in ten seconds.
Holding the available food through the advance worked better. By
minute 100 the town reached Copper with 53 citizens and no soldiers.
Reopening fishing instead took it to Bronze with 176 citizens, 12
boats and 44 soldiers. The original had 39 citizens and no army.

## Check for the same failure elsewhere

We reviewed 384 previous Classic starts across 192 Prehistoric land
maps. Each map contributed the two seats of that study's candidate
against its control. These studies used different Classic revisions.
We looked from the first accepted Stone fishing boat order until
Copper or game end. A delay means no boat in a population sample
within three minutes, including cases that advanced with no boat.
This is a screening measure. It does not by itself prove a blocked
exit or establish a causal effect.

| First boat | Starts | Never reached Copper |
| --- | ---: | ---: |
| Within three minutes | 375 | 3 |
| Delayed or absent before Copper | 9 | 4 |

## Decision

Keep the normal dock placement and real cost. Reuse the island
test for stalled production during the Stone opening on land. It
checks for five minutes on the same item, corresponding to ten
normal boat production cycles. A full or nearly full population
resets the check. An idle dock or a different item breaks the
streak. A mainland town stops checking once it has a boat, even
if the fleet later dies. No part of the rule reads the seed,
the opponent's state, hidden terrain or a desired age time.

When the engine accepts retirement, the planner excludes sites
within four tiles of that dock on both axes. The ordinary purchase
queue still has to pay for a replacement and acquire a builder.
A refused retirement no longer blacklists a working site. Island
towns keep their existing coverage of other production items.

## Selected replays

Repeat the nine delayed starts and the three other failures with
one fixed control (`327899c62b`) against `be0fd3d5c1`. The
development change `81beef5484` reused the island rule while there
were no boats. End at 102 minutes and take the paired sample at
100 or the last common time. These selected seats test the failure
mechanism. The original history describes different releases.

On the nine delayed starts, the pilot reached Bronze nine times
versus five. All nine had more collected food and larger armies.
At the minute 100 sample or earlier shared endpoint the mean food
gain was 15,178 and the median was 17,571. Army size rose by a
mean of 46.9 and a median of 44. Three of these pairs ended before
minute 100. The combined results come from a deliberately selected
group that includes the original failure.

The pilot had a false positive on 55722 P2. That town launched at
least eight boats and later lost its fleet. It retired a dock at
minute 67. The final code stops checking a mainland town as soon
as a boat is present. On 55722 P2, 55621 P2 and 55622 P1 the final
version and control issued identical commands through the end of
each opening test. These three towns still failed to reach Copper
under pressure. Their first launches worked.

## Default and full replays

Repeat the four originally stranded seats with `a847ea817b` and
`c6301a7870`, keeping `be0fd3d5c1` as the opponent. The only
policy change in each pair is the dock recovery. The first different
command in all four was retirement of the stalled dock. The full runs
continued to a result or minute 300. The newer control recovered two
of the four towns to Copper and one to Bronze by minute 100. It lost
all four games.

| Seat | First boat, prior → new | Bronze, prior → new | Prior result | With recovery |
| --- | ---: | ---: | --- | --- |
| 56004 P2 | 91 → 30 | 92.8 → 63.6 | Loss 102.9 | Loss 111.5 |
| 56117 P2 | 107.5 → 31 | — → 77.6 | Loss 118.0 | Win 217.9 |
| 56120 P1 | — → 31.5 | — → 73.9 | Loss 106.8 | Time limit 300 |
| 56323 P1 | 82 → 29.5 | — → 70.0 | Loss 128.2 | Loss 192.7 |

Times are game minutes. First boat comes from population samples
at half-minute intervals. Ages use the exact transition log.
This comparison isolates the recovery rule before combining it
with the [working mine guards](CLASSIC_STAFFED_OUTPOSTS.md).

| Paired change over the four maps | Mean | Median |
| --- | ---: | ---: |
| Food collected at minute 100 | +19,266 | +19,594.5 |
| Metal collected at minute 100 | +2,843 | +1,947 |
| Spending at minute 100 | +37,880 | +38,619 |
| Citizens at minute 100 | +126.75 | +139 |
| Army at minute 100 | +66.5 | +72 |
| Land citizen deaths through equal finish | −28.5 | −30.5 |
| Raw military exchange at equal finish | −3,822.5 | −2,975 |
| Exchange adjusted for usable income at equal finish | +3,272 | +3,161 |

With more production the towns fielded armies and fought longer.
Raw military exchange worsened in three pairs. Adjusting for income
improved two and worsened two. Keep the first launch repair on its
direct evidence. The full results describe the four selected starts,
so they do not estimate the usual win rate.

## Data

* [Earlier starts](results/classic_pace_launch_archive.csv) include each policy revision and the opponent. A zero for launch or Copper means the event was absent by the cutoff.
* [Development chronology](results/classic_pace_launch_pilot_events.csv), [first changed commands](results/classic_pace_launch_pilot_orders.csv) and [paired openings](results/classic_pace_launch_pilot_samples.csv)
* [Final chronology](results/classic_pace_launch_final_events.csv), [first changed commands](results/classic_pace_launch_final_orders.csv), [openings](results/classic_pace_launch_final_samples.csv), [equal finish](results/classic_pace_launch_finish.csv) and [losses by job](results/classic_pace_launch_losses.csv)
* [Other failed starts](results/classic_pace_launch_working_events.csv), [command comparisons](results/classic_pace_launch_working_orders.csv) and [samples](results/classic_pace_launch_working_samples.csv)

The samples table uses the nominal minute and actual timestamp in
milliseconds. For the minute 100 row the last common sample can be
earlier. Stock and delivery values come from the same game tick.
