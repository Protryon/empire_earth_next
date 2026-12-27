# Bringing a recalled raid into the fight

Classic now sends a nearby raiding party to intercept a real attack,
and guards can shoot at a unit taking shelter under a tower without
ordering the rest of the formation to chase it. Commit `36a6b7776c`
is the tested change, called `returnfire` here. The starting policy
is `reliefwave` at `938dd2cb70`. The
[architecture comparison](CLASSIC_ARCHITECTURE_RESULTS.md) ends there.

## What changes in play

[Dispatch](../../data/ai/classic_lua/dispatch.lua) already recalls
a departing land force inside 25 tiles of home during an alert. A
group fighting abroad can finish its fight. From Copper, a recalled
raid of ten or more can guard the alarm directly if all of these hold.

* The center of the group is within 16 tiles of the alarm.
* At least three armed land enemies are visible within ten tiles of
  the alarm. No visible armed ship or building covers it.
* The position is reachable from the group.

The raid guards an eight-tile radius until the alert clears or its
normal one-minute cooldown elapses. The [army manager](../../data/ai/classic_lua/army.lua)
starts that cooldown once. Surviving orders can continue after release.
Other recalled groups take the previous route home. The trace records
`dispatch.response` followed by a raid ending with `why=defended`.

[Group targeting](../../data/ai/lib/groups.lua) treats a soldier seen
near the formation and one spotted near the post the same way. For
regular Classic land defense from Copper, a pool or army on guard
rejects pursuits inside known tower coverage with a two-tile buffer.
A soldier already able to hurt a target from the current position
can take the shot. The group can stop its own chase without cancelling a
militia assignment. This applies to reinforcements too. If the enemy
is near our home center or the post itself is covered, keep defending
it. A `group.guard` record indicates filtering. It can repeat every ten
seconds and does not establish that an order changed.

## One alarm on 2960

At 4,983,740 ms an outbound raid of 23 received a recall. The alarm
at (69,60) was twelve tiles away. The old forced return landed no
hits there in the next minute. With the nearby response, 18 members
landed 122 hits, the alert cleared in 40 seconds instead of 74, and
one fewer citizen died nearby. Local military losses at replacement
prices were 505 for us and 840 for the opponent. See the
[first alarms](results/classic_guard_first_alarms.csv).

This also exposed a second problem. After the handoff, a waiting
formation near (65,58) had a post at (64,84). A swordsman went after
an enemy at (63,47) and died under a tower at (56,38). Forcing waiting
groups back left reinforcement groups free to do the same. We tested
the post distance, tower filter and permission to return fire separately.

The [follow-up window](results/classic_guard_return_2960.csv) spans
5,027,858 through 5,160,000 ms for **all** military losses across the
map. It starts at the handoff in the nearby-response trial. Each cell
gives our losses / enemy losses, then our losses to towers in parentheses.

| Extra draws before recall | Original | Nearby only | Nearby and return fire |
|---:|---:|---:|---:|
| 0 | 11 / 26 (2) | 19 / 20 (9) | 1 / 32 (0) |
| 1 | 10 / 25 (3) | 19 / 20 (9) | 1 / 32 (0) |
| 5 | 21 / 11 (6) | 8 / 15 (2) | 5 / 10 (0) |
| 10 | 11 / 25 (1) | 19 / 20 (9) | 1 / 32 (0) |

These are four variations of the same battle. The five-draw case
shows how much the scale of the victory can vary. The absence of
tower kills held across the four variations. The extra draws exist
only in the test patch.

## Six selected positions

These games had known recall opportunities. Each changed policy
loaded the same verified save as the control on its map. The windows
have different lengths, so use these to diagnose behavior. Each
comparison is against the original. The columns are mean / median
changes over the same time within each pair.

| Policy | Net resources | Raw military exchange | Income-adjusted exchange |
|---|---:|---:|---:|
| [Rally on the home side](results/classic_guard_rally_saves.csv) | −242 / −880 | −1,652 / −953 | −1,382 / −694 |
| [Guard the exact site](results/classic_guard_site_saves.csv) | −261 / −450 | −1,686 / −1,770 | −1,334 / −1,378 |
| [Only nearby and reachable](results/classic_guard_near_saves.csv) | +652 / +397 | +63 / −115 | +82 / +21 |
| [Also avoid covered targets](results/classic_guard_cover_saves.csv) | +3,261 / +1,876 | +910 / +870 | +1,235 / +1,129 |
| [Also allow shots in range](results/classic_guard_return_saves.csv) | +6,030 / +2,495 | +2,267 / +2,238 | +2,726 / +2,484 |

The final policy improved net resources and adjusted exchange in
all six openings. Raw exchange improved in five. The net gain still
averaged 3,336 without the best map. Citizen deaths fell by 7.33
on average and four at the median. The narrower response alone
[over ten full games](results/classic_guard_near_10.csv) changed no
outcome and gained 300 resources on average, with a median of zero.

## Full games and remaining weaknesses

The [32 pairs](results/classic_guard_return_32.csv) use the same
two groups of 16 Prehistoric maps as the architecture study. The
second group had already been inspected by this point. Each pair
ends its comparisons at the earlier last full sample, with game
results taken separately at victory, defeat or 180 minutes. The
first six replays overlap these maps.

| Change | Original 16 | Second 16 | Combined |
|---|---:|---:|---:|
| Wins / losses / limits | 5/2/9 → 4/2/10 | 2/4/10 → 1/3/12 | 7/6/19 → 5/5/22 |
| Net resources | +1,069 / −1,617 | +9,564 / +10,501 | +5,316 / +281 |
| Raw military exchange | −999 / −1,315 | +2,846 / +435 | +924 / 0 |
| Income-adjusted exchange | −200 / −1,621 | +4,123 / +2,979 | +1,961 / 0 |
| Our citizen deaths | +1.25 / −0.5 | −16.69 / 0 | −7.72 / 0 |
| Enemy citizen deaths | −10.62 / −3 | −13.31 / +1 | −11.97 / 0 |
| Surviving soldiers | −23.44 / −10.5 | +0.44 / −0.5 | −11.50 / −4 |

At [80 minutes](results/classic_guard_return_80.csv) 21 pairs had
identical net resources. Seven improved and four fell. Four had
fewer civilian casualties and none had more. At the late cutoffs
16 gained net resources, 14 lost and two were equal. Removing the
largest gain leaves an average of +3,446. The new strategy saved
247 citizens in aggregate and finished the common windows with
368 fewer soldiers in total. Headcounts include changes in recruitment.

The [original](results/classic_guard_return_original_raids.csv) and
[second](results/classic_guard_return_repeat_raids.csv) raid records
together contain 108 home returns for the original policy and
82 for the new one. Of the 108 and 81 returns with
a complete minute to observe, 37 and 33 landed a hit within twelve
tiles of the initial alert. Median time to that hit fell from 25.4
to 16.3 seconds among those that connected. Party hits near the
alert rose from 1,052 to 1,786. Local civilian deaths fell from 169
to 85. Different alarms have different exposure, can move and can
overlap. The response order itself was issued 20 times on twelve
maps. The guard filter was active on 31 maps.

Keep the change for its performance in the actual engagement, its
income-adjusted results and its protection of citizens. The record
does not support a claim of more decisive victories.

* 2955 changed from a loss to a limit. At the shared cutoff the
  candidate had 112 additional workers, 93 more soldiers and 95
  fewer lost buildings. It still faced 183 soldiers.
* 2942 changed from a win near the time limit to a limit. The new
  policy sent six large town assaults without a single gun, destroying
  15 buildings. The old policy sent seven without guns, destroying 41.
* 2959 also went from a win to a limit. The new policy sent 25 raids
  and seven scheduled armies through the comparison time, but no
  large town assault. Late estimates put the resistance of towers
  alone above the power of the proposed column. The old two large
  assaults carried eight guns and killed 105 citizens.

The [town assaults](results/classic_guard_return_assaults.csv)
went from 49 to 45. They traded better in military terms, yet
destroyed 23 fewer buildings and killed 133 fewer civilians.
The [scheduled armies](results/classic_guard_return_marches.csv)
went from 152 to 142. Their first three minutes killed 240 workers
instead of 197. These separate objectives need separate accounting.

## Repeat the tests

Use the [same simulator, map lists and opponent](CLASSIC_ARCHITECTURE_RESULTS.md#repeat-the-comparison)
with a private copy of each policy's groups module. Use
`--control` for `reliefwave`, `--candidate` for `returnfire` and the
labels in that order. The [recall reader](../../tools/classic_ai/pilots/recovery/raid_returns.py)
counts both sides' local losses during the observation window.
Use [checkpoint_exchange.py](../../tools/classic_ai/pilots/recovery/checkpoint_exchange.py)
on the verified trial folders for the shorter comparisons.

| Seed | Resources | Requested save, ms | End, seconds |
|---:|---|---:|---:|
| 2943 | Low | 2500000 | 6100 |
| 2953 | Low | 5920000 | 7160 |
| 2960 | High | 4700000 | 6210 |
| 2955 | High | 5150000 | 6970 |
| 2958 | Low | 5460000 | 6960 |
| 2948 | High | 6840000 | 8230 |

The [pilot patches](../../tools/classic_ai/pilots/campaign/) use
`git apply` against the relevant policy in an isolated checkout.
Export the modified Classic and group scripts to the private overlay.

* Start with `938dd2cb70` and apply `rallyaid`, `aidsite`, `aidnear`
  in order, stopping at the named variant. From `aidnear`, apply
  `aidlimit` then `aidall` for the filter without the return shot.
* Also from `aidnear`, the observer is `aidwatch`. The separate
  sequence `aidpost`, `aidguard`, `aidboth` first pulls waiting
  guards back, then filters tower targets, then includes reinforcements.
* From the original, try `guardedge` then `guardall`, or use
  `guardshot` or `postrally` independently.
* For the draw test, apply `reliefwaved1` to each of the original,
  nearby or final policies. Change the draw loop to 5 or 10 for
  the two longer offsets. Verify the first draw at 4,983,740 ms
  matches between policies. Stop the trial at 5,400 seconds and
  count opposing guard tower killers of military units by the
  `b_guard_tower` prefix during the window above. Exclude workers,
  boats, priests, prophets, emissaries and path points.
