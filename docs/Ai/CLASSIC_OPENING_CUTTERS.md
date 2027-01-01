# When a woodcutter gets back sooner but Stone comes later

Leave the early job order alone. One way of cutting down repeated orders
improved the first worker's journey on nine of twelve starts. Across town,
the next ten minutes brought in less food on nine. The other two versions
also delayed Stone. This matters most before boats and fields make food
easier to replace.

## How often the same job comes back

Follow accepted commands for each worker, using the member lists when
commands cover multiple units. Count a stop followed by a gather on the
same update if the last accepted job was a gather on that exact target.
Break a streak on delivery or a different job. This tests a longer window
than the [12-second test](CLASSIC_GATHER_RESETS.md). Commands alone cannot
show whether a worker was still making progress when the stop arrived.

| Classic in the switched seat | Seats | Stops after gather | Gather again on that update | Same target | In streaks of at least two | Longest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [3098eb7f38](CLASSIC_RELEASE_COLUMNS.md) | 62 | 18,347 | 12,232 | 4,392 | 2,590 | 22 |
| [a2c3e6b0c6](CLASSIC_RELEASE_BATTERIES.md), first 24 maps | 48 | 16,090 | 11,298 | 4,299 | 2,545 | 19 |

The [counts per seat](results/classic_pace_stops_observed.csv) use
complete games, excluding interrupted map 61010. On 61701, two
woodcutters repeated tree 268 nineteen times apiece before the streak
broke. See [all streaks of three or more](results/classic_pace_stops_streaks.csv).

## Three attempts before Copper

Within 61701–61724 take the seat with the earliest such streak starting
before minute 20 on each qualifying map. This selects 12 maps using only
the original games. Start each trial from Prehistoric and switch just
that seat. Keep the other seat and the PGO simulation from the original
comparison. Stop at minute 52. These are selected cases with a shared
control, so there are 12 distinct starts here.

* **First** extends the Copper policy to the opening. Offer an active
  woodcutter to other real vacancies ahead of idle workers. If no one
  needs that worker, leave the tree alone.
* **Last** puts the same cutters behind the idle workers, including in
  the Prehistoric home assignment pass.
* **Keep** retains the usual choice order. Mark eligible cutters idle
  inside the planner and skip the stop. If the same tree wins, leave
  the active order in place.

The [first changed commands](results/classic_pace_stops_checks.csv)
identify the same 12 original workers across trials. Follow each from
the first stop the proposed rule avoided. All made a deposit in both
versions within ten minutes. This can include a different job.
Differences are current minus previous, averaged over starts with the
median in parentheses.

| Trial | First delivery in seconds | Town food over ten minutes | Town wood over ten minutes | Stone time in seconds | At least Copper at 52 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | — | — | — | — | 10/12 |
| First | −42 (−13) | −63 (−65) | +33 (+30) | +20 (+35) | 8/12 |
| Last | +26 (0) | −63 (−50) | +34 (+45) | +22 (+29) | 7/12 |
| Keep | +3 (0) | −30 (−15) | +15 (0) | +45 (+23) | 7/12 |

The first version removed 39 stops in those 12 workers' first ten
minutes. Together they delivered **15 more food**. Their towns delivered
**760 less**. That puts the shortfall elsewhere in the economy.
On 61703 the original stopped worker 16777230 three times on tree 497,
then sent it to 219. The first version left it alone and worker
16777233 went to 219 instead. The policy changes which workers make
subsequent trips. It also lets later random choices diverge.

| Trial | Same-target repeats at 20 | Food at 52 | Metal at 52 | Land workers at 52 | Troops at 52 |
| --- | ---: | ---: | ---: | ---: | ---: |
| First | −24.6 (−14.5) | −518 (−537) | −366 (−452) | −2.8 (−4) | −4.5 (−1) |
| Last | −24.7 (−14.5) | −195 (−256.5) | −425 (−253) | −5.8 (−6) | −5 (−5) |
| Keep | −24.7 (−14.5) | −358 (−309.5) | −155 (−92) | −3.5 (−1) | −6 (−3) |

Every trial cut repeats on all 12 maps through minute 20. None
protected the town's opening food supply reliably. The next question
is whether a worker can take a reachable food job before the planner
sends anyone back to surplus wood.

The [worker and town deliveries](results/classic_pace_stops_trips.csv)
use elapsed minutes from the first changed order. The
[town samples](results/classic_pace_stops_towns.csv) use minutes from
game start. Food, wood and metal count deliveries. Land workers exclude
boats. Deaths count enemy kills of land citizens. Age times and waits
in the [paired effects](results/classic_pace_stops_effects.csv) are in
milliseconds. Age differences only include pairs reaching the age.
