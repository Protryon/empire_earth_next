# Replacement workers during a lost defense

Four [retreat comparison](CLASSIC_RAID_CONTACT.md) towns kept
replacing workers while the home line collapsed. **Changing where
workers appear helps only part of the problem.** In these four
towns 252 of 465 replacement workers killed without a deposit first
appeared with no armed enemy visible within eight tiles.

## Follow the replacements

Replay `33198034a5` against `a464b0efb3` with extra reports
(`e6a831c81f`). Match the original through the same stopping point
on [55,254 checks and 101,294 records](results/classic_pace_late_crews_checks.csv).
Use the [five-minute histories](results/classic_pace_late_crews_town.csv)
to find the last interval ending with 12 or more soldiers in each
town. The cutoffs are minute 110 on 60612 seat two, 95 on 60616
seat two, 195 on 60611 seat one and 220 on 60601 seat two. This
selection uses hindsight. It cannot trigger a policy in play.

Follow workers first observed after these cutoffs through the
accounting window. The [465 cases](results/classic_pace_late_crews_workers.csv)
require an enemy kill and zero deposits, excluding deletions and
off-map entries. A worker may still build, repair or distract a
raider. Entry means the first position seen by the strategy review.
Distance is straight-line displacement from that position to death.

| At first observation | Killed without delivering | Median seconds alive | Median tiles moved | Died within three tiles | Died cutting wood |
| --- | ---: | ---: | ---: | ---: | ---: |
| Armed enemy within eight tiles | 213 | 29 | 1.0 | 135 | 45 |
| None visible there | 252 | 101 | 10.4 | 64 | 106 |

Of the 151 last seen cutting wood, 148 had at least 5,000 wood at
their last accepted single-worker gathering order. Only 49 had a
recorded cutter loss at that exact tree in the preceding two
minutes. Looking only at that tree misses danger along the way.

For 140 of these orders a mine report was available within 36
seconds before the order. There was an open gold job 20 times,
an iron job 22 times, and neither 107 times. Some reports covered
more than one order and some had both kinds of work. Open does
not establish a safe walk. The counts describe available jobs,
not how many workers could have been saved.

## Four attempts at recovery

All comparisons preserve the opposing script and prices. Each
[paired replay](results/classic_pace_late_crews_pairs.csv)
checks for divergence before the first
[intervention](results/classic_pace_late_crews_actions.csv).
Measure the [new workers](results/classic_pace_late_crews_cohorts.csv)
and [towns](results/classic_pace_late_crews_economy.csv) from
that decision. Rows marked 300 use the common end. In the table,
negative deaths means fewer lost across the whole town. Army
counts and worker changes are measured ten minutes after the
decision. Do not add the rows together as separate matches.

| Trial | Map | Minute | Soldiers before → after | Change in workers | Change in worker deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Safer center | 60612 | 124 | 1 → 1 | −12 | −8 |
| Safer center | 60616 | 61 | 13 → 19 | +2 | −6 |
| Requested defender | 60612 | 90 | 2 → 3 | −1 | +4 |
| Requested defender | 60616 | 100 | 1 → 4 | +2 | −27 |
| Substitute defender | 60612 | 90 | 2 → 9 | 0 | +8 |
| Substitute defender | 60616 | 100 | 1 → 1 | 0 | −33 |
| Decline dangerous wood | 60611 | 224 | 0 → 0 | −5 | −1 |
| Decline dangerous wood | 60612 | 142 | 4 → 1 | −49 | +33 |

* `0bcc669ca7` moves a threatened center's worker purchase to a
  clear alternative with room after planned orders. Keep both
  workers when only the second queue position is clear.
* `3926ca7167` lets a town under attack with fewer than twelve
  soldiers, including paid reinforcements, draw on an age reserve
  for another requested defender when the age is at least three
  minutes away. `76c3f02926` also permits an affordable substitute
  if no requested defender is available.
* `223a1ac013` declines a recently lethal stand when no safer
  alternative was selected, the town is under attack and it has
  at least 5,000 wood.

Keep all four trials off. There were real short-term gains on
60616, especially fewer worker deaths. The extra troops still
left the town outnumbered. Both versions of that defense lost
on both maps. On 60612 the substitute trial lost nearly half
an hour sooner. Declining one lethal stand did little for a
town already overrun.

## Check the later default on the same maps

Repeat with `2d6d5773da` against the same opponent up to minute
265. These [four replays](results/classic_pace_late_crews_again.csv)
include intervening changes. At the [matched end](results/classic_pace_late_crews_replay.csv)
on 60611 the later policy had 83 workers instead of one and had
lost 206 fewer. The game remained open at minute 265. On 60601
the later policy also reached the limit, but finished with six
workers and no soldiers. The [full histories](results/classic_pace_late_crews_end.csv)
show both earlier collapses on 60612 and 60616 still ended in
defeat. An unfinished game alone is weak evidence of recovery.

The next decision to test is earlier. Follow new workers from
the training building to the first deposit and compare the
threat along the route with the troops that can cover it. Preserve
productive metal jobs. Check the defense while a town can still
train a replacement army.
