# A guarded cannon at the edge of town

On 3925 seat two the reserve sent 23 soldiers after one Basilisk
Cannon. The attack order saw one legal target. Six armed escorts
were **already visible** within eight tiles of the cannon, just
beyond the reserve's 25-tile post. Ten seconds later there were
12 escorts including six shooters. At 36 seconds there were 34
escorts including 30 shooters.

The post limits whom the reserve can pursue. Use the wider view
to decide whether to pursue at all. Keep the counter-battery
order on one cannon through the approach, and decide separately
whether infantry should follow. These are movement experiments.
The [archer purchase experiment](CLASSIC_BOW_VOTES.md) that
produced this position stays out of the default.

## Replay the first attack

The cannon was at (40, 45), the town at (34, 69). Start with
the [same saved armies](results/classic_screen_replays.csv)
at 10,680,206 ms. Measure the five minutes from the first attack
at 10,710,359 ms. The last census was 351 ms before the end of
the window. Exchange is the resource cost of enemy military
killed less own military lost. It excludes workers and buildings.

| Order | Peak batch against gun | Gun destroyed after | Damage by gun | Soldiers left | Civilians killed | Buildings lost | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 24 | 58 s | 1,754 | 22 | 22 | 17 | −3,725 |
| Ignore the screened gun | 1 | 204 s | 3,891 | 14 | 31 | 24 | −3,865 |
| Also keep clear of its escorts | 1 | Survived | 9,769 | 48 | 12 | 21 | −885 |
| Allow counterfire | 2 | 275 s | 8,697 | 16 | 25 | 20 | −3,575 |
| Keep the original gun target | 2 | 98 s | 2,630 | 9 | 25 | 18 | −2,555 |
| Also send up to six guards | 2 | 74 s | 2,163 | 0 | 47 | 17 | −2,825 |
| Keep clear of the firing line after the gun falls | 2 | 98 s | 2,630 | 53 | 19 | 21 | −645 |

The last trial (`ranklive`) kept the first attack down to the two
trebuchets. Losses 17–25 tiles from town fell from 48 soldiers
to ten. The town lost an extra tower. An order to follow a gun
can itself pull the guards into the enemy line. The peak batch
is the largest single accepted attack order for the target over
five minutes. Other groups can still shoot it.

### Change the starting position

Repeat the last trial on three earlier positions. Count the
whole interval from the actual load in each case. The second
3925 observation overlaps the first. These are selected tests
of a failure mode, not independent games.

| Start | Seconds | Soldiers left | Workers left | Civilian deaths | Buildings lost | Exchange |
| --- | ---: | --- | --- | --- | --- | --- |
| 3886 seat one | 500 | 13 → 17 | 66 → 59 | 42 → 49 | 11 → 10 | −2,940 → +100 |
| 3924 seat two | 1,200 | 15 → 21 | 85 → 104 | 45 → 38 | 47 → 37 | −6,505 → −3,675 |
| 3925 seat two, earlier | 1,000 | 21 → 2 | 95 → 93 | 39 → 35 | 37 → 34 | −75 → −695 |

Starting 3925 at 10,000,481 ms gave a very different fight.
Allowing the firing-line rule on small squads as well
(`rankmass`) improved exchange to +2,385 but cost 66 civilians.
Widening the protected area and raising the required number
of shooters (`rankstack`) cost 97. Check both the initial
interception and the subsequent defense of workers.

## Pilots from Prehistoric

[Seven pilots on three starts](results/classic_screen_pilots.csv)
use the same `midwhole` purchases as the saves. Compare
[complete intervals after the first difference](results/classic_screen_first_change.csv).
The [artillery record](results/classic_screen_pilot_artillery.csv)
covers supply and attacks. The first difference can occur long
before the saved fight. Each pilot therefore has separate control
windows. Values below are **total changes**. A positive civilian
death count means more losses.

| Trial | Changed games | Five-minute exchange | Twenty-minute exchange | Twenty-minute civilian deaths | Twenty-minute lead excluding wood |
| --- | ---: | ---: | ---: | ---: | ---: |
| One defender per shooter against large lines, rankcount | 3 | −650 | −1,930 | −18 | +124 |
| Same ratio when half the reserve is vulnerable, rankrisk | 2 | −1,630 | +3,995 | +1 | +417 |
| Ignore a screened gun, rankescort | 3 | −580 | +1,005 | −2 | −2,020 |
| Ignore all distant guns with eight defenders, rankwall | 3 | −4,295 | −4,340 | +53 | −13,317 |
| Avoid the escorts too, rankring | 3 | −1,685 | −5,660 | +34 | −9,167 |
| Counterfire and avoid six shooters, rankmass | 3 | +1,215 | +590 | −6 | +2,581 |
| Counterfire and avoid ten shooters, rankstack | 3 | +1,235 | −3,065 | +3 | +330 |

The screened-gun check looks for four escorts within eight
tiles. The firing-line check looks for six ranged soldiers in
the same radius, even behind melee units. Both require fewer
friendly soldiers there than visible enemy escorts. The
`ranklive` version leaves small detachments under eight with
their usual rally rule against shooters, keeps the gun check,
and respects the existing prohibitions on pursuing under towers.
Neither rule excludes threats within 16 tiles of town.

## Reproduce the saved fights

Use the [split PGO setup and opponents](CLASSIC_RELIEF_POSTS.md)
and [midwhole](CLASSIC_BOW_VOTES.md) as the control in
[local_duel.py](../../tools/classic_ai/local_duel.py). The
`--verify-save-at-ms` requests below are absolute. The game
resumes on the first recorded simulation boundary. Every
reloaded interval matched the original uninterrupted run.

| Seed | Seat | End, seconds | Requested ms | Actual ms | Matched ticks |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 3925 | 2 | 11,021 | 10,680,000 | 10,680,206 | 399 |
| 3925 | 2 | 11,021 | 10,000,000 | 10,000,481 | 1,194 |
| 3886 | 1 | 8,817 | 8,300,000 | 8,300,741 | 604 |
| 3924 | 2 | 6,951 | 5,670,000 | 5,670,761 | 1,498 |

Use the [campaign patches](../../tools/classic_ai/pilots/campaign/)
on the control. `rankspot` reports the cannon's escorts and
`rankscan` observes firing lines among eligible targets. The
direct pilots are `rankcount`, `rankrisk`, `rankescort`,
`rankwall`, `rankring` and `ranklive`. To reproduce the other
trials, apply `rankanswer` after `rankring`, then `rankpin`.
Apply any one of `rankpost`, `rankpair`, `rankmass` or
`rankstack` to `rankpin`. The first two try following a
friendly gun with the reserve or with up to six guards.

Run [local_trial.py](../../tools/classic_ai/local_trial.py)
with the duel directory as `--source`, the same opponent
and candidate seat, the original candidate as `--control`,
the requested time as `--at-ms` and the patched overlay as
`--candidate`. The [reader](../../tools/classic_ai/pilots/recovery/screened_guns.py)
takes a new output CSV, trial folders and `--seconds`.
For the first 3925 fight use `--at-ms 10710359 --target 16784256`
and lengths of 60, 180 and 300 seconds. For the other three
use the full observation lengths in the second table. The
reader checks the saved position, scripts on both sides and
the first different command and tick. It rejects a target
unless the control attacked it at the requested instant.

Empty target fields mean no target was requested. With a target,
a blank death time means the log recorded no death in that
interval. Hits use the damage in the hit log. Building and unit
kills by the gun use the last recorded attacker. Building
losses include farms and unfinished buildings. The same control
appears alongside each trial. Count it once when comparing
several trials at the same position.
