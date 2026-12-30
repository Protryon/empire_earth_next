# How much did a town commit to one production queue?

At minute 75 of [game seven](CLASSIC_GAME_7.md), Yellow had 1,398
food and 1,084 gold immediately before the first charge. In 7.182
seconds Stable 50332610 accepted eight War Elephants and eight
Horsemen. The last receipt left **18 food and 2 gold**. Their combined
list prices are 1,440 food and 1,120 gold. Gathering continued during
the purchases. These units represented 728 seconds of work at base
rates. The AI requested Dark at 78.9 minutes and funded it at 95.8.
The delay could have other causes too.

The [training reader](../../tools/classic_ai/production_bursts.py)
reports the busiest ten seconds at each building in each epoch. Run
it from the checkout against a single match.

```sh
python3 tools/classic_ai/production_bursts.py ~/game-7.log --player 3
```

Look for the largest `units` column. Require an accepted train command
with a selection hash matching the single reported producer. Count
the number admitted by the simulation, including partial batches.
`total_units` covers the whole epoch at that building. Use the last
receipt's food and gold for the actual remaining stocks. The database
supplies the unit's primary producer type, standard price and work
time. Actual prices and speed can differ. A burst measures how fast
the AI paid. A unit might already be training, finish, be replaced
by a newer version or be refunded.

## How often it happens

Read the [Bronze receipts](results/classic_pace_queues_bronze.csv) in
the 48 candidate seats of the [Copper trial](CLASSIC_COLUMN_READINESS.md)
through each paired sample. Count only sites with at least one
accepted order in Bronze.

| Producer | Sites | Median peak | Peak ≥4 | Peak ≥8 | Largest peak | Units ordered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Barracks | 130 | 2 | 20 | 7 | 42 | 1,910 |
| Stable | 59 | 1 | 4 | 1 | 25 | 592 |
| Archery Range | 91 | 1 | 8 | 0 | 7 | 1,114 |
| Siege Factory | 37 | 1 | 0 | 0 | 1 | 104 |

At least four units in ten seconds occurred in 23 seats. Eight or
more occurred in five. The four largest bursts involved just three
seats. On 55219 seat 1, one Stable accepted 24 Horsemen and a Bronze
Spear Cavalry on the same tick. The last preceding sample recorded
1,625 gold. The cavalry cost 1,500 gold at list price. The town
requested Dark less than half a minute later.

A large order can be a defense request. At 106.4 minutes on 55215,
seat 2 had two soldiers. Two new counter groups requested 61 and
19 recruits. Barracks 33555022 accepted three Phalanxes and 39
Short Swords in one tick, then one more Short Sword later. The
building fell 610 seconds after the burst. Between the loss report
and the next AI event, food rose from 6,383 to 7,343 and iron from
1,191 to 2,151. Both increases match 32 queued units at list price.
[Building destruction](../../crates/ee_sim/src/units/unit/cu_body/death.rs)
can [refund waiting orders](../../crates/ee_sim/src/units/unit/cu_cargo/production.rs).
The stocks are evidence of tied-up resources. They cannot establish
an exact casualty or completion count.

## Two targeted comparisons

Keep the same unit requests, prices and urgency. In the first test,
fund at most three recruits per Stable, counting work already in
progress. In the second, use the same limit at the Barracks and
Archery Range. Restrict both changes to the Bronze Age on the
Standard Prehistoric land opening. Keep the direct emergency passes
at idle sites. Recheck the open requests when space becomes available.

Use `67653402f0` as the reference policy. Test `4753fdef30` on the
eight highest Stable peaks, breaking ties in map and seat order.
Test `e9adff986f` on the highest Barracks or Archery Range peaks,
taking one seat per map. These games have been chosen to show the
mechanism. Check the first affected command, Dark timing, spending,
military and civilian losses, surviving armies and workers, exchange
and the result. The [older Copper test](CLASSIC_BRONZE_QUEUES.md)
showed the risk of restricting a defender when miners are missing.
Look for towns that get stranded in a defense with no replacements.

## Trial registered before 55801–55824

Use eight paid places per Bronze Stable, Barracks or Archery Range
in the normal training pass on Standard land with a Prehistoric start.
The current recruit counts toward the limit and the building shares
its slots across all unit types. Only subtract actual purchases from
the requests. No release timer and no new restriction on the emergency
pass that already wants idle buildings.

This choice comes from an exploratory third pilot on the same eight
starts as the three place Barracks test. Seven seats postponed a
purchase. All seven collected more metal and used more resources by
the common cutoff. One open game became a win. Six results were
unchanged in those seven, including two losses. The unaltered seat
also lost. That sweep could be a consequence of
selecting the starts or choosing among several alternatives.

Compare `529ce84546` with `f093576a0d` from Prehistoric through a
300 minute cap on 24 new maps. Play a mirror and both changed seats.
Check for divergence before Bronze or before a paid order would be
held. Count the longest bursts per producer, Dark arrivals including
one-sided arrivals, and changes in the first five and twenty minutes
of fielded army, workers, metal, spending and civilian deaths.
Check the largest falls in early army size for failure to replace
a defender. Verify the request survives in the
[training tests](../../tools/classic_ai/trainer_tests.lua).

Report results at 150, 210 and 300. For deliveries, resources used,
military exchange with and without adjustment for income net of
storage, deaths and survivors, use the last common sample in each
pair. Include all observations in the main comparison. Average both
seat changes per map before comparing mean and median and leaving out
the best and worst maps in turn.

## What the selected games suggested

The [three pilots](results/classic_pace_paid_pilots.csv) postponed
an order in 23 of 24 comparisons. Every first difference was a
[train command at the full producer](results/classic_pace_paid_pilot_holds.csv).
The rows below are median seat changes. Negative time to Dark means
an earlier arrival. Use only seats reaching Dark in both games for
that column. Keep every seat for the other columns.

| Limit | Earlier Dark | Minutes to Dark | Army | Citizens killed | Metal | Used | Exchange | Adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stable 3 | 6 of 8 | −2.44 | −6 | +17.5 | −3,946 | −832 | −208 | −1,099 |
| All three 3 | 5 of 7 | −4.14 | +14 | +44 | +1,091 | +706 | +1,278 | +2,323 |
| All three 8 | 5 of 7 | −3.37 | +2 | −28.5 | +5,614 | +6,979 | +2,915 | +4,280 |

The last row uses `5b2119578b`. Its eight seats went from one win,
three losses and four open to two wins, three losses and three open.
The [early samples](results/classic_pace_paid_pilot_early.csv) and
[peaks](results/classic_pace_paid_peaks.csv) cover the same games.
Do not pool the pilots. The two tests of all three buildings used
the same starts.

## What happened on new maps

**Keep the regular queues.** The cap did prevent extreme commitments
and showed some early benefits. In the [fresh games](results/classic_pace_paid_games.csv)
it also left an appreciably smaller army and fewer workers at the
common cutoff. The difference in wins remains uncertain.

All [31 first changes](results/classic_pace_paid_holds.csv) match
a held train order at the same millisecond and producer. The other
17 seats were unchanged. A queue could already have more than eight
orders on reaching Bronze. The cap did not cancel any of them.
Among active Bronze producers of these three types, peaks above
eight fell from ten to zero and the largest peak fell from 37 to
eight. Across the age, admissions fell from 2,801 to 2,728.

Among 45 pairs reaching Dark, 16 arrived earlier, 22 at the same
time and seven later. Dark came 0.40 minutes earlier on average
with no median change. In two other pairs neither arrived. In the
last pair only the reference reached Dark.

The [early comparison](results/classic_pace_paid_early.csv) takes
the first joint sample at or after each interval. The
[fight counts](results/classic_pace_paid_fights.csv) end at the
exact interval. Across the 31 changed seats, the first two columns
are mean differences. The next three are totals, reference followed
by the cap. Exchange values enemy military losses minus own at
standard prices.

| Minutes after first hold | Army | Used | Own citizen deaths | Enemy citizen deaths | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 | +0.97 | −317 | 78 → 71 | 49 → 47 | +670 → −15 |
| 5 | +3.23 | −260 | 217 → 180 | 92 → 117 | −3,935 → −2,605 |
| 10 | −1.23 | −496 | 425 → 398 | 167 → 170 | −1,300 → −11,700 |
| 20 | +3.48 | +197 | 868 → 827 | 437 → 362 | −8,495 → −29,220 |

At 20 minutes, raw exchange was lower on 23 seats and better on
seven. In the nine towns already under a home alarm, the cap saved
36 citizens but killed 106 fewer opposing military units. None of
the nine killed more. The loss of pressure also matters when the
opponent is competing for mines. An exception for towns under
attack alone would miss 16 of the 23 falls in exchange.

### Where the soldiers went

Read [orders, casualties and their causes](results/classic_pace_paid_reinforcements.csv)
together. Admission includes paid requests that the engine can
later refund. A soldier can also enter a fight from an older queue.

* The largest five-minute fall was 55805 seat 2. Army fell from
  30 to 21 and military deaths rose from five to ten. Citizen
  deaths fell from six to two.
* The largest ten-minute fall was 55819 seat 2. Army fell from
  65 to 43 and deaths rose from eight to 20. Both lost 19 citizens.
* On 55821 seat 1, the only missed Dark arrival, the last sample
  before the hold showed just one soldier. The town faced a home
  attack before the Stable deferred a Horseman. In ten minutes
  the two sides of the comparison lost 23 and 39 military units,
  including seven and 20 Phalanxes. The capped town lost 30 of the
  39 to Pikemen, Crossbows and Middle Age frigates. It still admitted
  20 Phalanxes. Several defenders were already paid. The comparison
  cannot attribute the loss to one missed Horseman.
* The largest 20-minute fall was 55806 seat 1. Army fell from
  107 to 74 and military deaths rose from 15 to 58. Compare the
  fight before presuming that the producer stopped recruiting.

### Matched results

[At 150 minutes](results/classic_pace_paid_outcomes.csv) the capped
side had seven wins, five losses and 36 open games. At 210 it had
11, 14 and 23. At 300 it had 17, 19 and 12. One map improved,
20 tied and three worsened against the reference mirror. The exact
two-sided sign probability was 0.625.

Average the two [seat changes](results/classic_pace_paid_effects.csv)
on each map before computing [these estimates](results/classic_pace_paid_summary.csv).
The last column gives the two possible means after dropping the
highest or lowest map. Used resources are deliveries less stock on
hand. The adjusted exchange measure accounts for relative income
after allowing for stock growth.

| Measure | Mean | Median | Omit one extreme |
| --- | ---: | ---: | ---: |
| Surviving workers | −6.58 | 0 | −7.48 to −4.22 |
| Army | −5.02 | −4.75 | −6.83 to −2.41 |
| Citizen deaths | +15.21 | +0.5 | +3.50 to +17.61 |
| Metal | −331 | +19 | −695 to +677 |
| Used | −1,291 | −21 | −2,323 to +107 |
| Military exchange | −142 | 0 | −656 to +148 |
| Adjusted exchange | −807 | −551 | −1,432 to −515 |

A future spending change should address a particular shortage.
A blanket queue limit also affects a town with plenty of income
and a good reason to keep training. An obsolete recruit that never
enters service is a separate problem.
