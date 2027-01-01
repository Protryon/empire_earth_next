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
