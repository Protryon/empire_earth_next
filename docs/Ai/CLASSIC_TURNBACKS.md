# When a fight ends on the road

A land army can be far from its objective when the last local
opponent leaves combat. The original dispatch chooses a new
territory, deliberately skipping the previous choice. After another
skirmish the first target can be eligible again. Switching far enough
also restarts the check for a stalled attack.

## Count orders and follow real soldiers

In [24 games](results/classic_army_turn_screen.csv) Classic issued
623 territory orders. In 18 games there were 186 quick reversals
in total. Count A to B to A within ten minutes, at least six
troops at B, at least twelve tiles between A and B and at most
20,000 ms from B back to A. Require the same land army throughout.
A change of mission or release breaks the sequence. Adjacent triples
can overlap. This counts changes of orders. A soldier need not have
walked the full distance.

The [turnback tool](../../tools/classic_ai/pilots/recovery/turnbacks.py)
checks the first decision against the unmodified simulation ticks,
requires the same typed deployment roster in both runs and follows
those soldiers through upgrades and reassignments. Casualties,
damage, last hits and exchange are for that cohort only. Start
the five- and ten-minute windows at the changed decision. Distances
use the nearest sampled group centre to the old objective before
recall, including the location at the decision. Different sampling
counts and surviving groups affect that comparison.

On 3573 group 39 left muster to defend. When the twelve soldiers
finally set out at 6,198,011 ms, there was no departure roster.
The [log change](../../data/ai/classic_lua/army.lua) records the
first land attack even when it starts after muster. Replay both
scripts with this change. All 12,650 simulation checks in each
matched the earlier runs. No previous roster lines disappeared.
The control gained ten lines and the trial fourteen.

## Keep marching to the known building

Apply [pursue](../../tools/classic_ai/pilots/campaign/pursue.patch).
Keep an ordinary territorial attack only when the original building
is still remembered, the objective is open and the centre is over
twelve tiles away. Preserve recalls, stalled attack expiry, peace
and special missions. The eight maps here were chosen for frequent
order changes or a specific siege problem.

| Measure across the [eight cohorts](results/classic_army_march_commitment.csv) | Usual | Continue |
| --- | ---: | ---: |
| Rapid reversals, entire matched interval | 163 | 0 |
| Territory orders | 401 | 75 |
| Dead by minute five | 37 | 43 |
| Buildings destroyed by minute five | 6 | 6 |
| Soldiers lost by minute ten | 83 | 61 |
| Military exchange by minute ten | −1,420 | +515 |
| Buildings destroyed by minute ten | 15 | 13 |
| Citizens killed by minute ten | 29 | 29 |
| Average closest recorded distance by minute ten | 18.3 | 14.4 |

On 3561 the 24-unit siege force closed to one tile, against 17.
It lost one soldier against five within five minutes. Both versions
had lost 19 by ten minutes. On 3066 the new order would have
been much closer. Keeping the original goal cost all 26 troops
in five minutes, compared with 15. The other group lost its
last soldier within the following five minutes as well.

The [whole games](results/classic_army_turn_games.csv) ended with
one win and seven timeouts each. Lead less stored wood improved
on five maps. The mean fell 4,391 and the median rose 2,833.
Without any wood the changes were −2,736 and +4,415. The −67,378
on 3580 outweighs several gains. Average civilian deaths fell 4.6.
Raw military exchange changed −1,180 on average and +263 at the
median. Relative to the economies the changes were −1,547 and +132.

## Reproduce

Use the [same setup as the openings](CLASSIC_OPENING_SURVEY.md)
with a three-hour limit. The initial screen uses 3560–3583. Start
at `8630744d23` for these tests. `renewline` and `nextline` are
the same gameplay with a different diagnostic for deferred upgrades.
For 3573 add the roster observation from `ecf4688cb3` to both arms
(`watchmarch` and `watchpursue`). For 3066 and 3561 first apply
[jointline](../../tools/classic_ai/pilots/campaign/jointline.patch)
to both arms and use Low. The treatment is called `siegepursue`
there. Match stocks and seats from the score tables.

```sh
python3 -IB tools/classic_ai/pilots/recovery/turnbacks.py "$runs" paired.csv soldiers.csv
```

Use `changes(lines, seat, end_ms)` from that module to count
reversals in a standalone log.

## Let the army take a shorter route

The same eight games also test a [one-minute commitment](../../tools/classic_ai/pilots/campaign/keepline.patch)
and a [distance rule](../../tools/classic_ai/pilots/campaign/nearpost.patch).
The first stops protecting an objective when its order is a minute
old. The second lets the next territory be chosen as usual after a
fight. If the current target still represents a region and the army
hasn't arrived, decline a switch adding at least one nine-tile
region to the march. Use the longer axis of the walk for both
distances. Home duty, paused goals and peace still apply.

Follow the first order that each rule changes. The selected army,
the time and even which army fights first can differ between rules.
The paired counts within a row concern the same soldiers on both
sides. Reversals count the entire common game interval.

| Rule | Reversals | Lost by 5 min | Lost by 10 min | Buildings taken by 10 min | Citizens killed by 10 min | Military exchange by 10 min |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [One minute](results/classic_army_march_minute.csv) | 158 → 3 | 27 → 24 | 60 → 46 | 13 → 12 | 15 → 12 | −465 → −865 |
| [Distance](results/classic_army_march_distance.csv) | 163 → 6 | 31 → 39 | 72 → 59 | 19 → 17 | 13 → 29 | +880 → +130 |

On 3561, keeping the nearer goal brought the centre of group 22
within one tile of its assigned site. Previously it came within 17.
Both groups lost 19 of 24 soldiers in ten minutes. They took two
buildings and killed 19 workers with the distance rule, up from
one and nine. On 3569 the rule kept a bad engagement alive. The
group lost 16 soldiers instead of five and took no buildings.

[One minute](results/classic_army_turn_minute.csv) gained a win but
lost 4,917 on average and 7,074 at the median after removing growth
in wood stocks. The [distance rule](results/classic_army_turn_distance.csv)
converted two timeouts to wins. Both rules improved the lead on
three maps out of eight. Distance changed it by +5,532 on average
and −3,383 at the median, or +4,839 and −2,083 with all wood
excluded. Without its best game the first average was −1,220.
The raw military exchange improved by 548 on average and 2,080
at the median. Adjusting for income less stored wood gave +979
and +1,829.

Use the same controls above. The trial labels are `keepline`,
`watchkeep` and `keepjoint` for the first rule, and `nearpost`,
`watchnear` and `jointnear` for the second.

## Distance study on 16 consecutive starts

Use seeds 3592–3607, alternating the tested seat within each
resource setting, for up to three hours. The control was `landpaid`.
For the trial apply [shortroad](../../tools/classic_ai/pilots/campaign/shortroad.patch)
to `3f3ed0f1c9`. That revision added the roster event to the control.
On 3601 the original control lacked a departure for group 22. The
instrumented replay matched all 12,650 ticks and supplied the roster.

[Follow the first changed group](results/classic_army_distance_cohorts.csv)
on all twelve affected maps. The switch veto cut reversals from 53 to
eight. Ten minutes after the order, the soldiers had taken 43 buildings
and killed 74 workers, up from 32 and 62. They also lost 165 soldiers
instead of 133. Group 25 on 3595 accounts for 24 of the extra deaths.
That army was already 89 seconds into its order when the trial kept it
going to (27, 50) instead of adding 35 tiles to the trip. It lost 40
instead of 16.

[At 80 minutes](results/classic_army_distance_80.csv) fourteen leads were
unchanged. [At the common cutoff](results/classic_army_distance_end.csv)
four improved, four held and eight fell. Wins fell from six to three,
losses stayed at two and the rest reached the time limit. The lead
after excluding added wood stocks changed by −2,511 on average and
−1,053 at the median. Dropping all wood gave −3,027 and −978.
The military exchange improved by 1,809 on average, or 1,635 after
accounting for income excluding added wood stocks. Both medians were
zero. Keep the distance veto experimental. It helps finish raids but
can pin an army in a losing fight.

## Getting a fighting army under a friendly tower

On 3569 the distance trial left 15 Phalanxes and two Catapults
fighting on the edge of town at 7,213,751 ms. Dispatch declared a
home alarm. Its usual recall skipped armies already fighting.

The [strength test](../../tools/classic_ai/pilots/campaign/rescuepost.patch)
missed this fight. It tallied hit points times attack within twelve
tiles and quartered the contribution from towers. A recall needed
enemy strength above 1.5 times the local defense. The [diagnostic
replay](../../tools/classic_ai/pilots/campaign/crewreview.patch)
matched the first 8,650 ticks. It reported defense of 288,972 against
59,164. Four towers supplied 196,872 of that defense, but none had
a target. Even excluding them, the estimate ignored the eight-second
reload on the Catapults and the nine enemy Pilums' reach. The Pilum
damage multiplier against Phalanxes was 100 percent. The reverse was
60 percent before armor.

Test two destinations on the same frame. For an attacking army
already fighting on the outskirts during a home alarm, require at
least four enemy ranged troops and at least one per two members of
the army. Check the centre of the ranged troops against nearby
towers. If it is just beyond range, try to rally the group three
tiles behind the tower. Compare that with the ordinary return all
the way home. Apply [postback](../../tools/classic_ai/pilots/campaign/postback.patch)
and [posttown](../../tools/classic_ai/pilots/campaign/posttown.patch)
separately on `nearpost`. For each pair run `turnbacks.py --recalls`
on the matched panel.

| Order | Seconds to return | Returned | Original soldiers lost by 10 min | Their exchange | All friendly citizens killed in 10 min | Town lead change excluding wood in 10 min |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Keep fighting | 145 | 1 | 16 | −810 | 18 | −5,096 |
| Pull behind tower | 43 | 15 | 3 | −360 | 20 | −4,800 |
| Return home | 63 | 16 | 11 | −1,010 | 24 | −6,626 |

The [returned group](results/classic_tower_follow.csv) can rejoin
combat. Follow the original soldiers even after release. All three
games [reached three hours](results/classic_tower_fights.csv).
The tower move improved the final lead excluding wood by 6,922 and
the raw military exchange by 5,830. It also cost seven more citizen
deaths. Returning all the way cost 10,254 in lead, 2,195 in exchange
and 18 more citizen deaths. This is one fight selected for heavy
losses. The tower move helped its soldiers, but did little for the
exposed workers over the next ten minutes.

[Four more tests](results/classic_tower_observations.csv) used
`postback` on `3f3ed0f1c9` without any change to target choice.
Each control had an attacking group seen fighting on the outskirts
during an alarm. No group met the full condition for tower cover.
On 3592 all 9,392 ticks matched the original. On 3595, 3599 and
3602 all 12,650 matched. That leaves only one demonstrated use
of this maneuver. Keep it out of the default.

## Refuse only a quick reversal

Try [shortpivot](../../tools/classic_ai/pilots/campaign/shortpivot.patch)
on `3f3ed0f1c9`. Veto only when the group would return to its old
goal within twenty seconds of leaving it and the switch also adds
nine or more tiles. The five starts were selected for reversals.
On 3595 the `loggedland` replay recovered group 29's roster and
matched all 12,650 control ticks.

The [first groups](results/classic_army_pivot_cohorts.csv) lost
55 instead of 63 soldiers in ten minutes. They took 22 instead of
14 buildings and killed 19 instead of 22 citizens. Their military
exchange fell from −1,390 to −2,375. Across the full paired games,
quick reversals fell from 40 to nine. [Game results](results/classic_army_pivot_end.csv)
held at two wins and three timeouts on each side, gaining a win on
3604 and losing one on 3607. Raw military exchange improved by
3,498 on average and 2,075 at the median. Accounting for income
after removing growth in wood stocks gave +726 and +1,295.

The lead excluding stored wood improved on three of five starts,
with a mean change of −9,004 and median of +2,160. Without any
wood those changes were −6,361 and +9,985. On 3607 the final gap
without wood was 73,474 worse, despite just one additional lost
soldier and three extra buildings taken in the first fight.
The early engagement and late outcome both deserve attention.
There is little evidence yet for forcing commitment after contact.
