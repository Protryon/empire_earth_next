# Keep the home guard while saving for the next age

On 62502 the town asked for the Dark Age at 5,498,792 ms.
Fifteen seconds later it had 18 soldiers and two more in training.
The local threat was 140,853 against a field strength of 80,163.
Its army was already weaker. Should it give up workers to save for
a stronger unit line?

## Pay for the force that can defend the town now

In `dc881d4fcc` the existing [Copper response](CLASSIC_COPPER_ALARMS.md)
can cover a home attack from Bronze through Industrial during a
paid advance. The [strategy purchase pass](../../data/ai/classic_lua/purchasing.lua)
owns the decision. The soldiers still draw their orders from dispatch.

* Require the jobs economy, at least 12 workers and a full reserve
  for the pending age. Require a home alert and a stronger enemy
  nearby. Skip the extra review past 72% of the Lua turn budget.
* Stop at 24 between the army and paid land production. Use a free
  trainer. Keep food for two citizens. Try to fill a request with
  resources the town can replace by the projected time of the advance.
  Otherwise look for an affordable substitute.
* Below six, an existing request can use a scarce resource. Without
  the later alert, keep the ordinary response for a depleted army.
  This rule does not change what happens on a quiet front or during
  an attack on a remote resource alone.

[Home reserve tests](../../tools/classic_ai/home_reserve_tests.lua)
and the [purchase pass tests](../../tools/classic_ai/purchasing_tests.lua)
cover the boundary between ages, the home alarm, paid recruits,
producers, available resources and a turn running out of time.

## Why try this again

The [earlier experiment](CLASSIC_LATE_ALARMS.md) had little effect
on total worker losses. Seventeen of 32 starts were unchanged.
Since then the unit lines, guard, job assignment and spending
priorities have changed. This time we first asked how often towns
freeze spending while they are actually being overrun.

In 283 valid Classic seats from eight earlier comparisons, 83 had
at least one of 753 qualifying samples. From Bronze through Industrial
the player had already asked for an advance, had at least 12 citizens
and 8–23 troops, faced more strength than it had, paused an attack
and reported a purchase deferred by a reserve. Repeated samples from
one fight count as one seat for selection. This is a way to find
hot fights. The live decision checks the home alarm and paid queue
itself.

We tried nine seats from 623 and 624 first. For the separate check
we included every seat with two or more qualifying samples and a
first sample by minute 150 among the first 29 available from 622
and 23 from 625. That gave 15 more seats. Selection used the old
logs only. These comparisons kept the same opponent, map, resources
and civilizations. The changed side used the diagnostic patch on
each historical build. The shipping version limits logging to
purchase reports and handles an absent strength in a sparse view.
It also includes the [age requirement repair](CLASSIC_AGE_REQUIREMENTS.md).
The selected games measure the purchase decision in isolation.

## What changed in two towns

On 62502 the earlier version used its relief orders for one Javelin
thrower in twenty minutes. With the change it also hired 11 Chariot
Archers and ten Horsemen. Count only purchases on that path.
The standing army and other purchases kept running. Both versions
stayed in Bronze during that fight.

| 62502, seat 1 | Earlier | Home guard |
| --- | ---: | ---: |
| Workers killed | 91 | 42 |
| Workers on hand | 59 | 110 |
| Military on hand | 3 | 17 |
| Gold and iron delivered | 3,876 | 4,503 |
| Deposits of all kinds | 16,515 | 20,290 |
| Wood added to stores | 620 | −28 |
| Military exchange | −4,130 | −1,250 |

On 62503 the relief orders instead hired 96 Barbarians,
20 Phalanxes and ten Vikings in the Dark Age. The enemy still
killed 68 workers, down from 87. The town retained 102 workers
instead of 61 and gathered 5,334 metal instead of 3,211. The
military exchange was still −8,635. Training through the attack
helped it keep producing. The cost of that defense matters too.

In the original nine cases, one town on 62305 accounted for
6,910 of the 5,065 drop in military exchange. Its relief purchases
drew on iron. The normal army orders continued to spend gold while
the town needed it for the next age. Twenty minutes after the
first change it had 19 gold instead of 1,545. Keep this case in
the totals. Test the gold budget independently.

## Local effect and cost

All 24 first changes coincided with a relief purchase. Compare the
same time on both sides, starting at the first different command.
The previous rule made no purchases by this route in the first
ten minutes. The trial made 153 in the first nine and 188 in the
other 15. Purchases by all other routes still count in the totals.

| First nine at twenty minutes | Previous | Trial | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Worker deaths | 349 | 246 | −11.4 | −7 |
| Workers | 1,061 | 1,112 | +5.7 | +2 |
| Soldiers | 259 | 216 | −4.8 | −4 |
| Military exchange | −22,055 | −27,120 | −563 | −650 |
| Exchange adjusted for production after changes in stores | −52,745 | −51,074 | +186 | +1,557 |
| Metal | 42,284 | 43,885 | +178 | +64 |
| Deposits less growth in stores | 120,042 | 121,980 | +215 | +183 |

Seven of nine lost fewer workers. One town was an age behind.
The 15 separate checks included attacks at later ages.

| Separate check | Previous | Trial | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Worker deaths by ten minutes | 452 | 354 | −6.5 | −2 |
| Workers at ten minutes | 1,699 | 1,765 | +4.4 | +3 |
| Military exchange by ten minutes | −25,575 | −22,030 | +236 | +80 |
| Military deaths by ten minutes | 895 | 859 | −2.4 | +2 |
| Worker deaths by twenty minutes | 770 | 712 | −4.1 | −1 |
| Workers at twenty minutes | 1,412 | 1,480 | +4.9 | 0 |
| Soldiers at twenty minutes | 285 | 280 | −0.4 | −2 |
| Military deaths by twenty minutes | 1,585 | 1,733 | +10.6 | −1 |
| Military exchange by twenty minutes | −59,360 | −61,880 | −180 | +410 |
| Exchange adjusted for production after changes in stores | −73,125 | −72,774 | +25 | +1,038 |
| Metal delivered by twenty minutes | 69,967 | 75,041 | +362 | +151 |
| Deposits less added stores by twenty minutes | 227,951 | 238,557 | +758 | +875 |
| Deposits less military losses by twenty minutes | 145,494 | 137,836 | −547 | −485 |

Eleven of 15 lost fewer workers by ten minutes. Only 14 had
twenty minutes of play left. Of those, seven lost fewer workers.
In six of 15 both towns completed the next age. The trial was
earlier twice and later four times. In nine neither finished it
within the common time.

| Last common sample of each of the 15 | Previous | Trial | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Worker deaths | 2,586 | 2,229 | −23.8 | −7 |
| Workers | 476 | 728 | +16.8 | +1 |
| Military deaths | 3,171 | 3,762 | +39.4 | +22 |
| Military exchange | −127,405 | −155,070 | −1,844 | −1,705 |
| Exchange adjusted for production after changes in stores | −193,330 | −217,164 | −1,589 | −1,529 |
| Metal | 141,319 | 158,696 | +1,158 | +1,127 |
| Deposits less military losses | 265,297 | 283,622 | +1,222 | +1,669 |

The last window varies in length and includes later decisions.
On 62507 the army had 24 soldiers at minute 120 instead of 11.
By minute 136, it had 13 instead of 26. During that second fight,
the standing army continued ordering Bowmen and Phalanxes as well
as the relief purchases. It reached Middle 19m 07s later. At the
common cutoff it had 216 extra military deaths and 20,860 less
exchange. This town needs a separate test of the standing army's
metal budget. The other losses also matter. Nine of 15 gave up
exchange by the last common sample.

## Equal time limits

The historical logs extend past most of the replay limits. Cut the
previous result at the same horizon before counting defeats.
At minute 141 for 623 and 155 for 624 the outcomes matched, with
one loss and eight open games. At minute 180 for the other 15, the
previous policy had eight defeats and the trial had 11. Neither
version won in these selected positions.

| Seed | Reference defeat | Trial defeat |
| --- | ---: | ---: |
| 62202 | minute 183 | minute 178 |
| 62206 | minute 190 | minute 175 |
| 62504 | minute 262 | minute 119 |

On 62504 two extra orders for a Javelin thrower and a Chariot
Archer used no reserved resource. The opposing raid came earlier.
By twenty minutes an extra 22 workers were dead. The earlier
defeat is a real downside in that replay. Check repeated decisions
after the first changed purchase before attributing the difference
in survival time to those two units.

Keep the response for the immediate defense of workers. The
evidence for that job is stronger than the evidence for the later
army. Measure replacement spending, retreat and the next sortie
alongside each other. There is no demonstrated win rate gain here.

## Tables

Workers exclude boats. Deaths in the worker column count citizens
killed by the enemy. Military exchange uses the enemy's unit losses
at list cost less our own. Income less added stores also reflects
refunds and changes to opening reserves. Times are simulated
milliseconds. The 300 row denotes the common end of a replay.
In the response table hires count all accepted training orders
including citizens. Relief counts only emergency hires on this path.
Diagnostic alarm records can repeat every turn.

[Selection](results/classic_pace_defenders_scan.csv) ·
[Candidate reports](results/classic_pace_defenders_pressure.csv) ·
[Builds and first differences](results/classic_pace_defenders_trace.csv) ·
[Purchases up to each horizon](results/classic_pace_defenders_response.csv) ·
[Equal time limits](results/classic_pace_defenders_cutoff.csv) ·
[Threat and field strength](results/classic_pace_defenders_alarms.csv) ·
[Paused attacks and deferred orders](results/classic_pace_defenders_samples.csv) ·
[Emergency purchases](results/classic_pace_defenders_buys.csv) ·
[Accepted training orders](results/classic_pace_defenders_recruits.csv) ·
[Timing of advances](results/classic_pace_defenders_ages.csv) ·
[Matched windows](results/classic_pace_defenders_effects.csv) ·
[Paired changes](results/classic_pace_defenders_summary.csv)

## Fresh check

Freeze `dc881d4fcc` against `547bd5dc6c` on 63001–63024 before
reading the results. The Lua files outside the purchase change
are identical. Use the same paid PGO runner, Classic seats, random
civilizations and alternating pairs of Low and High resources as
the [release comparison](CLASSIC_RELEASE_COLUMNS.md). Play the
old mirror and then change one seat at a time. Start in Prehistoric
and run to defeat or minute 300.

Count the first changed purchase and worker deaths in the next
ten minutes, then compare the same measures after twenty minutes.
Include all maps in the overall report. Count unchanged seats and
flag interrupted maps separately. Average seat changes on each
map. Report wins, defeats and open games, means, medians and signs
for workers, army, metal, age, raw exchange and exchange adjusted
for production. Show time until the next age and dangerous losses
of territory separately where the logs allow it.

## How much changed with one random draw?

Repeat the two positions with the largest opposite swings. On
62504 the first changed order came at 5,036,579 ms. On 62502 it
came at 5,514,182 ms. Keep both policies and the opponent fixed
and use zero through four extra draws on the next strategy update
in the tested seat. In both policies the draws come 1,026 ms
after the first changed command. Match draw **counts**. The streams
can already differ. All ten pairs first changed orders at the
original time. No extra draw is part of the default.

Changes below are with home relief less without. A negative
change in deaths means more citizens survived the interval.
The counts are five continuations of two histories. Treat the
map as the unit of evidence, even where all five agree.

| Starting position and window | Original | 1 draw | 2 | 3 | 4 | Mean | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 62502 deaths at 10 minutes | −16 | −12 | −24 | −19 | −24 | −19 | −19 |
| 62502 deaths at 20 minutes | −49 | +8 | −45 | −17 | −15 | −23.6 | −17 |
| 62504 deaths at 10 minutes | −2 | −2 | −5 | −6 | +3 | −2.4 | −2 |
| 62504 deaths at 20 minutes | +22 | −5 | −52 | 0 | +32 | −0.6 | 0 |
| 62502 raw exchange at 20 minutes | +2,880 | +3,045 | −225 | −1,610 | −3,180 | +182 | −225 |
| 62504 raw exchange at 20 minutes | −2,870 | −1,395 | +230 | −1,810 | +475 | −1,074 | −1,395 |

The guard had 20 to 24 more soldiers on 62502 after ten minutes
and saved citizens in every continuation. The weaker part of
the decision on 62504 shows up sooner than the big loss. All
five towns had fewer soldiers at five minutes and fewer land
workers at ten minutes. The late worker collapse on the original
sequence was much less consistent. Check the cost of the alternate
unit and the next age before drawing a conclusion from that fall.

[First different commands and draws](results/classic_pace_guardroll_prefix.csv) ·
[Mean and median by position](results/classic_pace_guardroll_spread.csv) ·
[Matched intervals](results/classic_pace_guardroll_effects.csv) ·
[Orders in both armies](results/classic_pace_guardroll_orders.csv)
