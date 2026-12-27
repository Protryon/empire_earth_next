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
