# Defend a town against clustered siege weapons

## New match comparison registered on 1 January 2027

On 63601–63624 compare `c4016fff2a` with `305e01182e`.
Use [paid Classic](CLASSIC_RELEASE_COLUMNS.md) from Prehistoric,
the same PGO build and random civilizations. Alternate pairs of Low
and High and keep the old mirror as well as each seat change. Retain
unchanged games. Stop on defeat or at minute 300. Report interruptions
and exclude both seats on an affected map from paired scores.

From Bronze onward, keep the existing flank and escort decisions. When
neither takes over, consider two additional responders to the same
ranged siege weapon. A second visible ranged siege weapon and four
mobile friendly land fighters must be within eight tiles of the first.
Require at least three eligible responders. The limit includes units
already attacking this gun. Keep the existing target, path, range and
damage checks. Do not order those already engaged to start again.

Measure the first changed order. Separate an earlier opportunity where
the AI made no new order. Track enemy guns destroyed, soldiers lost
to guns, total military and citizen losses, the crews' targets and
resources lost on both sides at two and five minutes. Check the army,
economy after changes in stock, ages, citizen losses and exchange at
ten and twenty minutes for exposure to another raid. Keep raw military
exchange for tactics and compare losses relative to production for
strategy. Report full results for both seats, then map means, medians,
signs and large reversals including maps without a change. Show
selected battles separately from the new matches.

## Six Catapults outside town

On 62504 in seat two, [emergency training](CLASSIC_DEFENDERS.md)
bought troops during an age advance. They fought six Catapults.
Over five minutes the militia issued 39 orders against the guns,
selecting at most two responders at a time. Eleven of the 24
military deaths came from artillery. All six guns eventually fell.

Keep the emergency purchase at 5,036,579 ms. Enable the extra pair
immediately after it, to isolate this fight. Repeat with zero to
four extra random draws at 5,037,605 ms in both branches. The first
changed order came at 5,039,657 ms every time. In the original
continuation a soldier that would have attacked a neighboring gun
instead joined the effort against the first one.

The decision clock is only a replay control. Neither a time gate
nor extra draws are part of the proposed rule. Treat these five
continuations as one encounter. Use the purchase as time zero for
the loss windows in the table.

| Extra draws | Military deaths at 5 min | Citizen deaths at 5 min | Raw exchange at 5 min | Change in citizen deaths at 20 min | Change in exchange at 20 min |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 24 → 8 | 15 → 5 | +70 → +1,585 | +20 | +1,870 |
| 1 | 24 → 8 | 13 → 5 | +70 → +1,835 | −39 | +2,710 |
| 2 | 24 → 8 | 13 → 5 | +70 → +1,585 | −22 | +4,420 |
| 3 | 13 → 9 | 11 → 5 | +1,125 → +1,715 | −36 | +490 |
| 4 | 13 → 9 | 11 → 5 | +1,125 → +1,715 | −34 | +945 |

Across the five branches, 12 of 30 guns fell in the first two
minutes with the old rule and all 30 with the extra pair. By five
minutes both had destroyed all 30. Military deaths to guns fell
from 49 to 17. Starting at the first changed order, the second
designated gun fell within a minute in all five new continuations
and none of the old ones.

In the original continuation the defenders had 21 more workers
and 13 more troops at ten minutes. A later raid turned that into
15 fewer workers and three more troops by twenty minutes. This
motivated a separate test with the rule enabled for the entire game.

[Prefix checks](results/classic_pace_cluster_roll_trace.csv) ·
[First changed command](results/classic_pace_cluster_roll_holds.csv) ·
[Militia orders](results/classic_pace_cluster_roll_proof.csv) ·
[Two visible guns](results/classic_pace_cluster_roll_fate.csv) ·
[All military losses](results/classic_pace_cluster_roll_direct.csv) ·
[Town and economy](results/classic_pace_cluster_roll_effects.csv)

## What changed across 32 previously recorded battles

Keep the extra pair as the default. The most repeatable benefit
was fewer citizens killed in the first five minutes. Only two
battles account for all the positive changes in the number of
siege weapons destroyed by then. The effect on winning a whole
game is still open.

Start with 167 available seat records from five earlier comparisons
on the 622xx to 626xx maps. In the first 140 minutes, count responses to a siege gun
with at least four eligible fighters and a different gun targeted
in the preceding minute. Replay all 32 seats with at least three
such responses. Use the same opponent and the original version
for each comparison. The five replay variants differ in the
policy on which this change was applied. Their exact revisions
and original comparisons are in the traces.

Seven seats issued identical commands through the common end.
In 25 the first decision changed. The first opportunity preceded
the first changed command in seven of those 25 seats. Start all
windows at the changed command. The 25 cases split into three groups.

* 21 attacks where the order to respond to the gun changed.
* Three moves or attacks on another target with different
  participants. The same soldiers can be eligible elsewhere.
* One assignment on 62305 where the target died and an extra
  soldier remained committed for about another 1.4 seconds
  before the first different order.

For the 21 direct responses, 18 original targets fell within a
minute under the old policy and 20 under the new one. The second
visible weapon fell in 16 and 17 cases respectively. Deaths to
guns over that minute fell from 78 to 60.

| After the first change | Previous | Extra pair | Mean change | Median | Higher / lower |
| --- | ---: | ---: | ---: | ---: | ---: |
| Guns destroyed by two minutes | 63 | 67 | +0.16 | 0 | 2 / 0 |
| Military deaths to guns by two minutes | 98 | 86 | −0.48 | 0 | 5 / 10 |
| Guns destroyed by five minutes | 72 | 79 | +0.28 | 0 | 2 / 1 |
| Military deaths to guns by five minutes | 132 | 130 | −0.08 | 0 | 7 / 9 |
| All military deaths by five minutes | 430 | 432 | +0.08 | −2 | 8 / 14 |
| Citizen deaths by five minutes | 204 | 120 | −3.36 | −1 | 5 / 14 |
| Raw military exchange by five minutes | +17,425 | +19,060 | +65 | +100 | 15 / 9 |
| Army at ten minutes | 987 | 1,126 | +5.56 | +1 | 13 / 10 |
| Army at twenty minutes | 847 | 704 | −5.96 | −7 | 9 / 14 |
| Workers at twenty minutes | 3,044 | 3,166 | +5.08 | +1.5 | 16 / 7 |

The first two columns are totals. There were 25 pairs through ten
minutes and 24 at twenty. Count military losses to enemies and
citizens killed by enemies on the defending side. Guns here use
the logged `gun_siege` line. Exchange is enemy military value lost
less our own. The economy tables also compare exchange relative to
income after changes in stored resources. Army and workers use the
last common sample in each window. The 300 label denotes the common
end of observation.

The largest citizen savings need context. Just three seats,
62504 P2, 62206 P1 and 62424 P2, saved 28, 22 and 15 citizens
respectively in the first five minutes. Remove those three and
the remaining 22 still saved 19 in total. On those three seats the
defenders lost 13, 21 and 33 extra soldiers respectively. The
trade was expensive even where the town survived.

## What thinned out the army

Over twenty minutes the 24 towns had paid for 1,889 units at
Barracks, Stables, Archery Ranges and Siege Factories versus
2,156 previously. Across this interval their military deaths
fell by 67. The lower army count merits a closer look at training,
facilities and subsequent engagements. Seven finished production
buildings fell on 62310 P2 where none had fallen before. On
62612 P2 the new army lost 79 fewer soldiers, bought 59 fewer
units and still had 20 more troops.

On 62215 P2 the army fell from 40 to ten in the last two minutes
of this comparison. It lost 32 troops, 19 of them to Chariot
Archers and four to a tower. It placed eight refill orders during
the collapse. It had 811 gold and 1,641 iron at the last sample.
Investigate fighting mounted archers before increasing the number
of responders again.

## Interaction with emergency training

A second pass reuses nine of these battles with the newer home
defense purchase in both branches. Count them separately. Seven
changed, six of those had fewer citizen deaths over five minutes
and one had more. The total fell from 120 to 73. Military deaths
rose by two. Raw exchange gained 1,920 while the production
adjustment fell by 1,417. Only five pairs have a full twenty
minutes after the change and three then had more citizen deaths.

## First six complete new maps

Freeze the first report at 63601, 63602 and 63604–63607.
The other maps continue under the original registration.
Nine of twelve substitutions issued the same orders. The new
policy went 5 wins, 5 losses and 2 open games. None changed the
winner. Across the three changes, deaths to guns over five
minutes fell from 24 to 19, all military deaths rose from 122
to 129 and citizen deaths rose from 15 to 18. Over twenty
minutes military deaths fell from 416 to 398 and citizen deaths
from 90 to 65. The latter gain came from a single battle.
Three changed seats give little information about the size
of the benefit in an unselected game.

The trace label `siege.pair` in the first trials became
`siege.cluster` in `c1c9cfd349` to distinguish the response from
a cavalry purchase. The change to the log leaves orders intact.

[All 167 records](results/classic_pace_cluster_scanned.csv) ·
[Paired results](results/classic_pace_cluster_measures.csv) ·
[Chariot Archers on 62215](results/classic_pace_cluster_last_wave.csv)

### Earlier battles

[Checks](results/classic_pace_cluster_fight_trace.csv) ·
[Changed orders](results/classic_pace_cluster_fight_holds.csv) ·
[Visible targets](results/classic_pace_cluster_fight_fate.csv) ·
[Siege casualties](results/classic_pace_cluster_fight_direct.csv) ·
[Town and economy](results/classic_pace_cluster_fight_effects.csv) ·
[Militia decisions](results/classic_pace_cluster_fight_proof.csv)

### Emergency training in both branches

[Checks](results/classic_pace_cluster_recent_trace.csv) ·
[Changed orders](results/classic_pace_cluster_recent_holds.csv) ·
[Visible targets](results/classic_pace_cluster_recent_fate.csv) ·
[Siege casualties](results/classic_pace_cluster_recent_direct.csv) ·
[Town and economy](results/classic_pace_cluster_recent_effects.csv) ·
[Militia decisions](results/classic_pace_cluster_recent_proof.csv)

### New matches in progress

[Full games](results/classic_pace_cluster_first_games.csv) ·
[Both substitutions](results/classic_pace_cluster_first_seats.csv) ·
[Paired effects](results/classic_pace_cluster_first_measures.csv) ·
[Checks](results/classic_pace_cluster_first_trace.csv) ·
[Changed orders](results/classic_pace_cluster_first_holds.csv) ·
[Visible targets](results/classic_pace_cluster_first_fate.csv) ·
[Siege casualties](results/classic_pace_cluster_first_direct.csv) ·
[Town and economy](results/classic_pace_cluster_first_effects.csv)
