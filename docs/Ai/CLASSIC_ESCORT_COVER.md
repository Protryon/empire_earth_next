# Pulling infantry out of tower fire

**A soldier hit by a visible guard tower now falls back behind a nearby
siege gun while the other escorts keep fighting.** This applies to Classic
land attacks, raids and pushes. The gun must be in the same group, free,
within 15 tiles of the tower, able to hurt it and have more than half
a tile of range to spare. The move needs a reachable destination.
A gun can keep its own attack while the rest of the group moves.
It can still choose a rider at close range.

When Classic has a clear shot it already [holds the escort
back](CLASSIC_SIEGE_LIVE.md). The new order covers the gap when a
sortie breaks that formation. The soldier gets eight game seconds
to stay back. Repeat fire can extend the wait. Losing the gun,
changing the mission or moving the objective ends it. A ship cannot
redirect a soldier already on the way to cover. Shots from hidden
attackers and tower fire on a group with no usable gun remain
[separate problems](CLASSIC_TOWER_VISIBILITY.md).

The other change is to the firing position. The previous check allowed
a gun to step inside the extra tile a guard tower gets from its collision
radius. Classic now includes the radius and leaves an extra tile around
nearby known defenses when selecting a post. If no suitable tile is
available, the gun can still use an ordinary attack order. It can still
take fire.

## The first soldier hit

In 27 paired fights on 12 maps, the first difference followed the same
tower hitting the same soldier. Both sides already used the new firing
position. Follow the first affected soldier and the named gun for one
minute, including any later attacks on other units by that tower.
All 27 windows were complete.

| First minute | Firing position alone | Add withdrawal | Also protect the gun order |
| --- | ---: | ---: | ---: |
| Damage to the soldier from all sources | 3,207 | 2,016 | 1,674 |
| From that tower in the first eight seconds | 1,025 | 617 | 600 |
| From that tower in the next 52 seconds | 783 | 426 | 432 |
| Soldiers lost out of 27 | 19 | 12 | 10 |
| Named guns lost | 5 | 6 | 6 |
| Tower damage to all other victims | 9,328 | 6,727 | 7,822 |
| Tower damage to all victims | 11,136 | 7,770 | 8,854 |
| Damage from the gun to that tower | 6,279 | 4,399 | 5,939 |
| Completed targets destroyed | 1 | 1 | 0 |

Compare [withdrawal alone](results/classic_cover_unprotected_contacts.csv)
with [the protected order](results/classic_cover_protected_contacts.csv).
Both sets share the same baseline. The final rule has 24 move orders,
including three multi-unit selections where the named soldier was not
the first ID. The other three changes let the soldier keep moving to
cover or stay there. Restricting to the 21 first IDs and the three
verified holds gives 17 deaths versus 9.

The [first](results/classic_cover_unprotected_positions.csv) and
[second](results/classic_cover_protected_positions.csv) position
checks replayed seven and three games. The probes added 887 and
374 observations. They repeated all 104,299 tick comparisons and
722,539 other events. The [complete withdrawal log](results/classic_cover_moves.csv)
has 200 hit reports associated with orders, including repeat contacts.
Only the first difference in a pair has the same starting battle.

## Through the last shared sample

Across the [128 pairs](results/classic_cover_release.csv), 33 changed an
order. Use the last common sample in each pair. The population counts
are sums across games. Military exchange values enemy military losses
less our own. The delivery lead compares deposits after subtracting
lost troops, workers and support.

| Measure | Previous orders | New orders | Change |
| --- | ---: | ---: | ---: |
| Completed enemy guard towers destroyed by any of our units | 222 | 252 | +30 |
| Those hit in a recorded bombardment | 87 | 112 | +25 |
| Last blow from a gun named in a bombardment | 64 | 89 | +25 |
| Named gun damage against assigned guard towers | 240,192 | 274,427 | +34,235 |
| Orders to pass through a breach | 28 | 31 | +3 |
| [Ranged siege lost](results/classic_cover_losses.csv) | 117 | 107 | −10 |
| Army size | 7,340 | 7,603 | +263 |
| Our land citizens killed in combat | 8,451 | 8,462 | +11 |
| Enemy land citizens killed in combat | 9,352 | 9,377 | +25 |
| Our workers | 15,414 | 15,404 | −10 |
| Their workers | 14,947 | 14,830 | −117 |
| Military exchange | 60,745 | 58,050 | −2,695 |
| Delivery lead | 161,389 | 182,062 | +20,673 |

The tower rows overlap. A coordinated volley names only its first gun.
The last-blow column includes later kills by any such gun. Tower totals
here count completed `b_guard_tower_` classes. The earlier
[purchase study](CLASSIC_SIEGE_RELEASE.md) also counted priest towers
and used a different matchup.

The [map comparison](results/classic_cover_release_effects.csv)
shows six maps gained tower kills, two lost them and eight tied.
Dropping any one map leaves both the tower and gun-loss gains positive.
The military and economic effects are less reliable. Military exchange
averaged −21 per pair with a map median of −1.6. Delivery lead averaged
+162 with a map median of zero. Both pair medians were zero. The range
of means without one map was −81 to +52 for exchange and −80 to +332
for delivery lead.

Five [extended games](results/classic_cover_release_finishes.csv)
repeated 52,720 checks and 346,579 events. After extending time limits
opposite a decision, both sides of every pair agreed. Each policy had
19 wins, 15 losses and 94 unresolved games. This supports a tactical
improvement. It does not establish a change in win rate.

## What each change contributes

All six rows use the same four policies. Each row compares the same 16
maps, both seats, with 0, 1, 5 or 10 extra draws at Copper. Recompute
the common endpoint for each comparison. A policy can have different
totals against different opponents. Do not add rows together.

| Change | Pairs changed | Towers destroyed | Guns lost | Exchange per pair | Delivery lead per pair | Checks |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| [Firing position](results/classic_cover_radius.csv) | 28 | 224 → 241 | 117 → 116 | −137 | +255 | [Spread](results/classic_cover_radius_effects.csv), [finishes](results/classic_cover_radius_finishes.csv) |
| [Position and withdrawal](results/classic_cover_retreat.csv) | 33 | 223 → 245 | 117 → 108 | −49 | −145 | [Spread](results/classic_cover_retreat_effects.csv), [finishes](results/classic_cover_retreat_finishes.csv) |
| [Add withdrawal to position](results/classic_cover_without_guard.csv) | 27 | 239 → 245 | 116 → 108 | +108 | −345 | [Spread](results/classic_cover_without_guard_effects.csv), [finishes](results/classic_cover_without_guard_finishes.csv) |
| [Then protect the gun order](results/classic_cover_gun_order.csv) | 25 | 242 → 254 | 108 → 107 | +40 | +316 | [Spread](results/classic_cover_gun_order_effects.csv), [finishes](results/classic_cover_gun_order_finishes.csv) |
| [Add both to position](results/classic_cover_retreat_only.csv) | 27 | 238 → 253 | 116 → 107 | +142 | −53 | [Spread](results/classic_cover_retreat_only_effects.csv), [finishes](results/classic_cover_retreat_only_finishes.csv) |
| [All three](results/classic_cover_release.csv) | 33 | 222 → 252 | 117 → 107 | −21 | +162 | [Spread](results/classic_cover_release_effects.csv), [finishes](results/classic_cover_release_finishes.csv) |

The protected order matters. In the comparison that adds only this
rule, eight maps improve delivery lead and three fall. The mean stays
positive without any one map. Reserving every soldier with an aim had
different consequences in the [group order study](CLASSIC_GROUP_ORDERS.md).

## Fixed assaults

Four maps and eight setups test opposing guard towers, crossfire,
sorties and pursuit for 480 seconds. Every strategy starts with the
same forces and objectives. Count destroyed buildings and dead units
through the cutoff. A crossing alone does not establish that the army
attacked the settlement behind the wall.

| Orders | Foot soldiers lost | Guns lost | Towers destroyed | Entire tower line cleared | Rear settlement destroyed |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Previous](results/classic_cover_drill_original.csv) | 167 | 13 | 47 | 29 | 14 |
| [Firing position](results/classic_cover_drill_scope.csv) | 156 | 9 | 50 | 31 | 16 |
| [Add withdrawal](results/classic_cover_drill_step.csv) | 144 | 11 | 51 | 31 | 18 |
| [Also protect gun order](results/classic_cover_drill_stand.csv) | 139 | 11 | 49 | 30 | 17 |

## On 16 more maps

In [32 fresh pairs](results/classic_cover_fresh.csv), **three fewer
guns died but six fewer guard towers fell**. This set uses both
current players with the [purchase](CLASSIC_SIEGE_RELEASE.md) and
[forward towers](CLASSIC_GATE_RELEASE.md), both seats, one normal
random stream and seeds 1873–1888. Eight pairs changed an order.

| Measure at the common sample | Previous | New |
| --- | ---: | ---: |
| Named gun damage against assigned guard towers | 67,735 | 73,260 |
| Completed guard towers destroyed | 70 | 64 |
| Last blow by a named gun | 31 | 30 |
| Passage orders | 4 | 6 |
| Guns lost | 16 | 13 |
| Citizens killed on our side | 2,739 | 2,734 |
| Citizens killed on their side | 2,675 | 2,609 |
| Our workers | 3,404 | 3,431 |
| Their workers | 3,457 | 3,493 |
| Our army | 2,041 | 1,941 |
| Military exchange | −930 | −2,865 |
| Delivery lead | −25,138 | −47,973 |

A win in seat 1 on 1876 came later with the new orders. The
[extension](results/classic_cover_fresh_finishes.csv) repeated
10,544 checks and 79,790 events before the win at 9,910.7 seconds.
The two policies both ended with six wins, six losses and 20 games
still open. The [paired changes](results/classic_cover_fresh_effects.csv)
have zero medians by game and by map for tower kills, gun losses,
military exchange and delivery lead. The mean delivery lead fell by
714 per pair. It stayed negative after leaving out any one map.

Two fights deserve particular attention. On 1876 in seat 1 we
destroyed seven fewer towers but still won. On 1879 in seat 1 we
finished with 63 fewer troops and 20 fewer workers. The enemy had
11 more troops. That game accounts for 17,899 of the 22,835 lost
delivery lead. The first changed order in both games was a firing
position decision before anyone withdrew.

We separated the orders in those eight positions. This is **selection
on a change in behavior**. The totals below describe those fights.
Use the unfiltered pairs for the result on new maps.

| Change | Towers destroyed | Guns lost | Our citizen deaths | Their citizen deaths | Change in exchange | Change in delivery lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Position](results/classic_cover_fresh_position.csv) | 47 → 47 | 13 → 13 | 113 → 114 | 1,094 → 1,056 | −5,915 | −13,845 |
| [Withdrawal and protected gun](results/classic_cover_fresh_recall.csv) | 46 → 46 | 14 → 13 | 116 → 105 | 1,117 → 1,156 | −1,940 | −4,865 |
| [Add those two to position](results/classic_cover_fresh_add_recall.csv) | 49 → 43 | 13 → 11 | 115 → 107 | 1,050 → 992 | +5,460 | −13,582 |
| [Add position to those two](results/classic_cover_fresh_add_position.csv) | 44 → 40 | 13 → 11 | 105 → 108 | 1,067 → 1,026 | −805 | −15,110 |

On 1876 the position change alone cost four tower kills. The combination
cost another three. On 1879 the two rules
individually cost 12,812 and 5,526 in delivery lead. Correctly
accounting for a tower's range helps the gun choose a safer tile
when one exists. It can also leave the gun with a plain attack
order. The last two rows show why a shot, a demolished tower and an
army able to move on all need their own counts.

## Repeat each new map with extra draws

The [128 pairs on 1873–1888](results/classic_cover_confirm.csv) include
the 32 normal starts above. Add one, five or ten draws at Copper in
both arms, always from Prehistoric. This tests sensitivity to the
stream on the same 16 maps. It does not add 96 independent maps.
An order changed in 42 pairs.

| Through the common sample | Previous | New | Difference |
| --- | ---: | ---: | ---: |
| Named gun damage against assigned towers | 231,487 | 249,496 | +18,009 |
| Completed guard towers destroyed | 274 | 258 | −16 |
| Last blow by a named gun | 101 | 101 | 0 |
| Passage orders | 36 | 35 | −1 |
| Guns lost | 83 | 85 | +2 |
| Land citizens killed on our side | 9,704 | 9,799 | +95 |
| Land citizens killed on their side | 9,690 | 9,369 | −321 |
| Our workers | 14,474 | 14,405 | −69 |
| Their workers | 14,524 | 14,635 | +111 |
| Our army | 8,277 | 8,017 | −260 |
| Military exchange | +17,840 | +43,640 | +25,800 |
| Delivery lead | −124,455 | −166,138 | −41,683 |

All [pair medians](results/classic_cover_confirm_effects.csv) were
zero. Military exchange improved on 12 maps and declined on three.
The mean change was +202 per pair and the median map change was
+114. Delivery lead improved on nine maps and declined on six.
Its mean fell by 326 per pair although the median map improved
by 27. Map 1887 accounted for 31,752 of the delivery loss, 69 of
the extra citizen deaths and 234 of the missing enemy citizen
kills. Leaving any single map out still gives more damage to
assigned towers, fewer completed tower kills, better military
exchange and a worse delivery lead.

The [four continuations](results/classic_cover_confirm_finishes.csv)
matched 42,176 checks and 284,239 events. Each turned into a win.
Both policies finished with the same 24 wins, 24 losses and 80
unresolved games. The development gain in tower kills did not
repeat. The case for pulling the soldier back rests on the
observed protection in the first minute and the fixed assaults.
Keep measuring the ability to finish a siege and resume raiding.
These games predate the correction to available counter units.

To reproduce this larger set, take the coordinates from
`classic_cover_confirm.csv` in place of `classic_cover_fresh.csv`
in the fresh comparison below. Include the four continuations
listed in the table linked above.

## Reproduction

Run Classic against Classic from Prehistoric for 9,000 game seconds.
Use `EE_AI_EXP=deposits,spending` and `local_duel.py` with
`--random-civ` and `--candidate-seat` 1 or 2. Each game has one
candidate directory. The number after the policy name is the extra
Copper draws, padded to two digits. Keep the same
[profile-guided simulator](CLASSIC_GUIDED_BUILDS.md) in each pair.
The SHA-256 prefixes were `602ac3559326` for development and
`c43b19697b56` for fresh games and drills. Use a separate output
directory per seat. Keep each game under `rngPOLICYNN/SEED`.

* In the development set start with `9f9899cd14` and
  [prepare the purchase overlays](CLASSIC_SIEGE_PURCHASE.md#reproduce-the-single-change).
  Copy the `livegun` arm for each variation. Give `scopepost`
  the original `siege.lua` with `roll-gun-radius.patch`. In
  `safeplant` use `roll-step-back.patch` on the original file
  instead. For `standoff` also add `lib/groups.lua` with
  `roll-anchor.patch`. Apply each patch from the AI directory.
* In the fresh set the same base has `--incumbent` containing
  `build.lua` and `units.lua` from `532c435f7e` for both players.
  Give `home` just the roll marker. `holdLine` adds the two files
  from `standoff`. `fieldPost` adds only the `scopepost` siege file
  to `home`. `fieldShelter` uses `holdLine` with
  `escort_trials/stepalone.patch` applied to its siege file.
* Extract the coordinates `seed,seat,offset` once per
  pair. Development uses seeds 1841–1856. Prepare the corresponding
  18,000-second banks for every lone time limit opposite a decision
  before passing `--longer`. A finish comparison checks the entire
  short prefix, including orders and the other events.

With `root` pointing to the parent of those banks and `out` to
a fresh analysis directory, reproduce the two main comparisons.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
for group in release fresh; do
    file=development
    if [[ "$group" == fresh ]]; then file=fresh; fi
    awk -F, 'BEGIN{print "seed,seat,offset"} NR%2==0 {print $1","$2","$4}' \
        "docs/Ai/results/classic_cover_$group.csv" >"$out/$file.csv"
done
python3 -IB "$p"/copper_counterfire.py "$root"/rng_buy{1,2} "$out"/development.csv "$out"/cover_release.csv \
    --baseline livegun --trial standoff --modules siege.lua lib/groups.lua \
    --longer "$root"/rng_time{1,2} --effects "$out"/cover_release_effects.csv
python3 -IB "$p"/copper_counterfire.py "$root"/rng_field{1,2} "$out"/fresh.csv "$out"/cover_fresh.csv \
    --baseline home --trial holdLine --modules siege.lua lib/groups.lua \
    --longer "$root"/rng_field_long{1,2} --effects "$out"/cover_fresh_effects.csv
```

For the position probes use `escort_trials/traceLeg.patch` on
`safeplant` and `standoff`, naming the arms `traceLeg` and
`traceHold`. Use the distinct coordinates from the position tables
as input to `copper_shelter.py` with `--policy safeplant` or
`--policy standoff`. Give the output to `copper_withdraw.py` with
`--paired --fire --positions FILE` and the corresponding `scopepost`
comparison. Use `copper_gun_positions.py` on the release comparison
for the losses.

The drills use `breach_probe.py --siege --seconds 480 --jobs 1`,
`--seeds 1811 1812 1815 1820` and
`--cases sortie cover_cross cover_cross_axis cover_cross_rush range_cover range_sortie pursuit pursuit_one`.
Use the original two files from `3813d438a8` as the reference. In
each comparison use `--reference` pointing to that bank and supply
`--siege-script` and, where applicable, `--groups`. Score again with
`--score`.

A separate game with both players on the new orders and no Copper
markers used seed 1843. `--verify-save-at-ms 7959000 7964250`
captured the retreat at 7,959,596 and 7,964,726 ms. The replays
matched the remaining 1,217 and 1,211 checks. The game with saves
repeated all 10,544 checks and the event log apart from the save
messages.
