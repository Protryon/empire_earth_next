# What happens after a raid turns back

Classic sometimes sent the survivors of a failed raid straight
back to the same mine. Waiting for the previous numbers, skipping
the target, steering around recent losses and carrying on outside
tower range all helped in specific cases. None earned a general
rule in the [army manager](../../data/ai/classic_lua/army.lua).

## The second raid on 3927

[The earlier withdrawal tests](CLASSIC_RAID_RETURNS.md) looked at
how a raid gets home. Here the second seat on 3927 sent 23
soldiers toward (82, 36) at 3,099 seconds.
They retreated when they encountered a Copper tower and soldiers.
Fourteen returned. The group sent those 14 toward the same target
at 3,329 seconds, then turned back at 3,385 seconds without landing
or taking a hit. The [observer](../../tools/classic_ai/pilots/campaign/raidread.patch)
replayed the first 4,578 tick records identically. It found the
group centered at (66, 57), with a range-five tower at (70, 51).
One member was within reach. The group had strength 10,996 against
147,900 from the tower. No mobile enemy contributed to that total.

The [raid records](results/classic_raid_relaunches.csv) cover
[the two targeting panels](CLASSIC_MIXED_TARGETS.md) and their
sixteen fresh controls. In the 465 current launches, 44 returned
with the reason `fled` and no hits in either direction. Some returns
can be recalls to defend home. In 21 cases a raid from Copper on
had come back with at most two thirds of its original strength
and the player launched a smaller raid within three minutes.
Twelve of those follow-ups killed an enemy civilian. Together
they killed 45 and lost 2,465 more in military resources than
they destroyed before withdrawing.

## Five alternatives

[Matched games](results/classic_raid_repeats.csv),
[first changes](results/classic_raid_repeat_windows.csv)
and [individual parties](results/classic_raid_repeat_parties.csv)
use the same opponent for the two versions of each case. These
figures give the change for the whole player, including other
fronts, in the first **ten minutes** after divergence on 3927.
All five variants repeated the control on 3925.

| Rule | Civilian deaths | Enemy civilian deaths | Military exchange | Lead excluding wood |
| --- | ---: | ---: | ---: | ---: |
| Wait up to three minutes for the previous strength | +1 | +3 | +1,950 | +2,574 |
| Avoid the last goal within six tiles for three minutes after a building turns the party | +3 | +16 | −240 | +517 |
| Pass if at most a quarter of the group is in range | +8 | 0 | −590 | −379 |
| Pass only with every soldier clear by a tile | 0 | +3 | +2,300 | +2,412 |
| Give the existing route cost for recent losses weight one | +3 | +8 | +230 | +549 |

The two passing rules require at least eight raiders, with the
center and goal both clear by a tile. Mobile strength still counts.
The loose rule left one spear in range. It died within three
seconds and the others retreated. The tighter rule first changed
a later raid at 6,075 seconds.

On 3873, 3875, 3877 and 3885 waiting to rebuild cost 34 enemy
civilian kills in the first ten minutes and increased friendly
civilian losses by two in total. Avoiding recent losses cost
2,665 in exchange across those four windows. Rotating targets
looked promising at three hours with a median gain of 3,006 in
lead excluding wood. One map, 3877, supplied 78,850 of the
84,862 total. Keep the cases where the same soldiers can find
a way past the first tower.

## A further test after the town correction

[Eight comparisons](results/classic_raid_second_targets.csv)
on [the updated defense](CLASSIC_RELIEF_POSTS.md) include
[the first ten minutes](results/classic_raid_second_windows.csv)
and [the launches](results/classic_raid_second_parties.csv).

* The tight passing rule changed two of four games. Distant
  military deaths doubled from 30 to 60 in the next ten minutes.
  Enemy civilian deaths stayed at four and exchange fell by
  1,135. The win on 3875 became a time limit. Across the complete
  histories both versions sent 103 raids. The new ones killed
  27 more civilians and lost 74 more soldiers before retreating.
* On four other starts, rotating targets saved six civilians
  and killed 18 more in the next ten minutes. Military exchange
  fell by 5,540 over the same period. By the paired endpoints,
  exchange was down on every map and average enemy civilian
  losses were down 39. Across the separate full histories 97
  launches killed 329 civilians before retreating, compared with
  85 launches killing 412 before.

## Reproduce

Apply the [pilot patches](../../tools/classic_ai/pilots/campaign/)
`raidrenew`, `raidrotate`, `raidedge`, `raidouter` and `lossroute`
separately to `066eb7ac23` in the order shown in the first table.
Use the [split PGO procedure](CLASSIC_TABLE_STARTS.md) and the
frozen targeting opponents. On 3925 and 3927 use the second seat,
`queueguard` opponent and 7,200 game seconds. The other four starts
use the second seat, `powderline` opponent and 10,800 seconds.
The candidate controls `aimtable` and `gunqueue` use the same code.

Repeat `raidouter` as `widepass` on 3872, 3875, 3877, 3882 and
`raidrotate` as `othermine` on 3872, 3878, 3879, 3882 against
`nearhull` at `7fff29b408`, with the usual seat rotation and
12,600-second limit. Use [defense_reach.py](../../tools/classic_ai/pilots/recovery/defense_reach.py)
on the matched panels and [raid_parties.py](../../tools/classic_ai/pilots/recovery/raid_parties.py)
with `--returns` on each complete recording. Full histories can
span different lengths of time. Use the matched columns for
strategy comparisons.
