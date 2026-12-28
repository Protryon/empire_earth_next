# Choosing a target in a mixed formation

Keep [purchasing a few counters](CLASSIC_TABLE_STARTS.md) for an
observed enemy. On the battlefield the question changes. A spear
next to two opponents should use its advantage against a horse.
A soldier already attacking should usually finish the job.

[Group combat](../../data/ai/lib/groups.lua) considers the [weapon
against the target family](CLASSIC_WEAPON_FACTORS.md) on a fresh
target choice for an attacking or raiding Classic land group from
Copper through Industrial. At least two different enemy soldier
types must be visible. Each attacker uses its own range, with a
minimum search radius of three tiles for this preference. The score
normally charges ten points per tile. Subtract one point for every
three percentage points over 100, rounding down before clamping to
±20. Each type pair needs only one lookup during that fight call.

Priority between kinds of targets, existing orders, focus fire and
the [cavalry screen](CLASSIC_COUNTER_APPROACH.md) still apply.
Crossings, groups tied to a position, batteries and groups waiting
for their guns skip this preference. The family modifier says
nothing about the other weapon multiplier, armor, reload or how
many soldiers can get into range. Use the real combat result.

## Selecting the rule

These [development records](results/classic_target_trials.csv)
reuse the cavalry and siege deployments from the approach study.
Count a clear when the attacking side clears the defending force
under the battle runner's rules. Each variant starts from the same
control, including riders already waiting for the line.

| Variant | Enemy holds, 360 | Enemy advances, 360 | Forts, 128 |
| --- | ---: | ---: | ---: |
| Control | 225 | 233 | 103 |
| Only regroup riders who got ahead | 225 | 233 | — |
| Vote by the target's three suggested counter kinds | 225 | 227 | 98 |
| Prefer the family modifier outside the guns themselves | 230 | 236 | 100 |
| Exclude formations with guns | 230 | 236 | 103 |
| Also require mixed opponents | 230 | 234 | 103 |

A faster approach issued 821 fewer orders against a moving army but
lost five resources of exchange per battle. Applying the suggested
counter kinds to early troops also produced fewer clears, 187
against 189 in 512 fights. Class recommendations can still help
choose an army. A soldier in contact already knows its weapon.
Including the gun crews cost three fort clears. With the mixed
rule all 128 siege outcomes combined still had 103 clears and 203
guns lost. Eleven replays changed after losing all four guns.

## More formations and earlier ages

The wider gun line schedule adds pure infantry, mounted shooters,
Hand Cannoneers and Sharpshooters. Against a moving enemy clears
rose from 313 to 320, against a stationary enemy from 291 to 297.
All 416 single-type defenses kept their original replay. A unit
outside the encounter interfered in case 124 of the original
holding schedule on seeds 3902–03 across the variants. We replaced
the entire schedule with 3904–05. Both seats run each deployment.

The [mixed schedule](../../tools/classic_ai/battles/mixed_targets.py)
gives both players 840 resources each for two different soldier types.
It crosses four formations on each side with both seats and two
enemy orders. The first 512 cases gave 189 → 217 clears. Repeating
on two more seeds gave 250 → 266.

| Age | Pairs | Clears before → after | Mean exchange change |
| --- | ---: | ---: | ---: |
| Copper | 256 | 112 → 117 | +75 |
| Bronze | 256 | 111 → 119 | +50 |
| Dark | 256 | 110 → 123 | +80 |
| Middle | 256 | 106 → 124 | +116 |
| Renaissance | 384 | 249 → 252 | +47 |
| Imperial | 400 | 222 → 232 | +103 |
| Industrial | 256 | 133 → 133 | +19 |
| Combined | 2,064 | 1,043 → 1,100 | +71 |

In these [paired checks](results/classic_target_checks.csv) the
exchange improved in 705, stayed equal in 988 and fell in 371.
The median change was zero. Orders rose from 122,381 to 125,026.
These cases share formations and starting points. They show how
the rule plays, with much less evidence about independent maps.
The last three ages use the same rule with a Renaissance lower
bound. That reproduced the wider mixed variant in all 1,040 cases
and the 128 fort checks. The Copper version reproduced the early
development panel. The table counts each matchup once.

## Prehistoric starts

The [matched campaigns](results/classic_target_games.csv) include
two four-map trials, a later-age rule on seven starts reaching
Renaissance, then all 16 starts from the table study with the new
preference beginning at Copper. The earlier panels overlap. All
used a 210 minute limit. In the last panel the control had five
wins, six losses and five time limits. The trial had five wins,
seven losses and four time limits. On 3882 both versions lost
their field army. The trial lost the game before time ran out.

| Change across the last 16 | Mean | Median |
| --- | ---: | ---: |
| Military exchange | +207 | +255 |
| Adjusted exchange less stored wood | −923 | 0 |
| Lead less stored wood | −6,040 | 0 |
| Lead excluding wood | −4,718 | 0 |
| Own civilian combat deaths | +1.8 | 0 |
| Workers at the common cutoff | −11.1 | −7.5 |

The [first changed attack](results/classic_target_windows.csv)
checks all preceding simulation ticks. Five pairs had no changed
order. In the other eleven, the totals below start at the first
command change. Later orders can differ for many reasons.

| Minutes | Military exchange | Own civilian losses | Enemy civilian losses | Lead excluding wood |
| --- | ---: | ---: | ---: | ---: |
| 1 | 3,365 → 2,500 | 1 → 1 | 22 → 27 | 4,472 → 3,617 |
| 3 | 4,695 → 5,110 | 7 → 14 | 50 → 58 | 9,359 → 9,795 |
| 10 | 11,725 → 11,315 | 33 → 49 | 154 → 174 | 29,677 → 29,333 |
| 20 | 13,965 → 16,630 | 93 → 132 | 321 → 329 | 51,214 → 53,778 |

The loss of 75,281 in lead excluding wood on 3877 alone accounts
for nearly all the mean drop. On that map the trial finished with
23 workers against its control's 117. The worker decline extends
to ten of sixteen pairs, enough to warrant checking new starts.

## Swapping seats

In [sixteen direct games](results/classic_target_duels.csv) the
earlier and later targeting rules faced each other on 3920–27,
swapping seats on each map. The starting civilization and resource
assignments stay with the map. Both sides use the same defensive
purchase order. The new targeting got **five wins, five losses and
six time limits**. Four maps split their victories by seat. The
trial won once and timed out on 3925. It lost once and timed out
on 3927.

| Per map, sum of both seats | Mean | Median | Positive maps |
| --- | ---: | ---: | ---: |
| Raw exchange | −6,356 | +348 | 5/8 |
| Adjusted exchange less stored wood | −5,099 | +4,212 | 7/8 |
| Lead less stored wood | −501 | +22,074 | 7/8 |
| Lead excluding wood | −838 | +23,577 | 7/8 |

On 3927 the trial lost both exchanges by more than 31,000 and had
a combined deficit of 159,974 excluding wood. The other seven maps
combined earned 153,268 on that measure. Both results count. The
reason to keep the preference is its repeatable benefit in individual
engagements. These full games leave the effect on wins unresolved.

The [attack rosters](results/classic_target_attacks.csv) from the
earlier sixteen pairs show another problem. From Bronze through
Industrial with eleven minutes of follow-up, seventeen batteries
marched with at least twelve escorts before the change and fourteen
after. Two versus four marched entirely alone. See [the column
study](CLASSIC_COLUMN_SIZE.md) for the filters. A favorable exchange
in a battle does little for the next army if it leaves without cover.

## Reproduce

Use the [approach runner](CLASSIC_COUNTER_APPROACH.md) with
`--trial-groups` set to each version of the group module, giving
the attackers `order="groups"`. Use a common, frozen simulator and
opponent. The first panel uses the rider-only subset of
[line support](../../tools/classic_ai/battles/line_support.py)
on 3890–91 moving and 3892–93 holding, plus the 3840–43 siege
checks. The wider panel uses every formation with ages 6–8 on
3900–01 moving and 3904–05 holding. For the earlier ages use
`mixed_targets.py cases.json --seeds 3910 3911`, then 3912 and
3913, passing each file to the runner with `--replay`.

Use [the trial patches](../../tools/classic_ai/pilots/campaign/)
individually on the group module at `aeb969a57e`. In table order
the variants are `frontwing`, `shootkind`, `shootfactor`,
`fieldfactor` and `multifactor`. The latter has no age gate. The
`gunplay` variant starts in Renaissance. The final rule starts in
Copper and ends at Industrial.

Use the [same game setup](CLASSIC_TABLE_STARTS.md) for the first
16, with `tablelive` for the control. The `queueguard` control
includes [the defensive queue](CLASSIC_DEFENSIVE_GUNS.md), which
reproduced every control tick. The last candidate `aimtable`
adds the new targeting to that queue. Run [target_windows.py](../../tools/classic_ai/pilots/recovery/target_windows.py)
on the run directory, output file and paired scores. For direct
games put `queueguard` opposite `aimtable` on both seats and use
[classic_generations.py](../../tools/classic_ai/pilots/recovery/classic_generations.py)
with `--label aimswap --seeds {3920..3927}`.

## Matching the two seats to unchanged controls

Each of the [fresh seats](results/classic_target_controls.csv) now
has the corresponding earlier-versus-earlier game. Use the same
setup as the direct games, leave both scripts on `queueguard` and
score each seat against its counterpart at the last common sample.
This measures the effect on that seat. Summing two direct opponents'
scores above measures their head-to-head margin at the end of play.

| Per seat change on the eight new maps | Mean | Median | Improved / tied / worse |
| --- | ---: | ---: | ---: |
| Military exchange | −3,185 | +123 | 8 / 3 / 5 |
| Adjusted exchange less stored wood | −3,161 | 0 | 7 / 3 / 6 |
| Lead less stored wood | −3,588 | −554 | 5 / 3 / 8 |
| Lead excluding wood | −3,232 | −146 | 5 / 3 / 8 |
| Worker count | −6.7 | −2 | 5 / 3 / 8 |
| Civilian combat deaths | −6.1 | 0 | 7 / 4 / 5 |

The [first attack windows](results/classic_target_control_windows.csv)
give 13 affected seats. In the next three minutes exchange improved
by 1,650 total, with one fewer civilian death. Over ten minutes it
fell by 5,280 while civilian deaths fell by 27. Over twenty minutes
on the twelve seats with enough follow-up, deaths fell by 90 and
exchange fell by 4,950. A better early encounter can still change
which troops stay home and when another raid sets out.

The win on 3925 seat one was previously a time limit. On 3927
seat one both versions lost with identical tick records. Seat two
went from a win to a time limit and lost 131,522 in lead excluding
wood at the common observation. The entire 16-seat panel lost
51,710 on that measure. Keep 3927 in the
record. Its first different attack came at 3,197,249 ms in Copper.
The 23-person raid killed one worker in both versions and brought
14 back instead of eleven. Its own exchange improved from −120 to
+130. That was enough to send a new raid while the control was
still gathering troops.
