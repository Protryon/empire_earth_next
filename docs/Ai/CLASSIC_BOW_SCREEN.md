# Getting archers in place before a raid

A [mixed army](CLASSIC_SPEAR_SUPPORT.md) performed well in staged
defenses. In a full game an archer has to reach the fight. The
first question for purchasing is whether Classic can wait until
it sees what the enemy is sending.

## Timing on four pressured towns

The [pilot games](results/classic_bow_screen_pilots.csv) start in
Prehistoric and run up to 210 minutes. All rules apply from Bronze
through Middle Ages. Each threat check needs at least four visible,
armed enemy soldiers outside buildings whose first counter is kind 24
in the unit data. At least half the visible force in the search area
has to qualify. The standing army can then spend the cavalry allowance
on up to eight archers of the latest unlocked class. It needs a free
producer. The two exceptions below use the infantry allowance instead.

The [windows](results/classic_bow_screen_windows.csv) start at
the first different simulation tick or order, whichever came first.
Each number is the sum of trial minus control across the changed
games with a full window. Positive exchange means a better trade in
military resources. Positive deaths means more of our civilians died.

| Purchase rule | Changed | 10 min exchange | 10 min deaths | 20 min exchange | 20 min deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Alarm and threat within 25 tiles, `bowguard` | 2 | +1,565 | +9 | +1,460 | +6 |
| Threat within 32, `bowearly` | 3 | +40 | +13 | +3,870 | −7 |
| Remember a threat within 40 for three minutes, `bowrecall` | 4 | +5,880 | −7 | +5,705 | −3 |
| Prepare once eight soldiers are available, `bowready` | 4 | +6,925 | −15 | +8,090 | −61 |
| Alarm and threat within 25, replace up to 18 infantry, `bowline` | 3 | +2,165 | +4 | +2,915 | −47 |
| Keep the same plan and skip the substituted slot, `bowhold` | 3 | +2,745 | −5 | +2,555 | −32 |
| Give bows two infantry places in each batch after eight soldiers, `bowquota` | 4 | −3,315 | −1 | +3,885 | −14 |

The immediate alarm misses half these games. A longer memory or
an initial screen can help before the next attack arrives. A fourth
role in the budget changes what else gets trained. In all four
`bowquota` games the first difference was a cavalry or Phalanx
order added or dropped. The same happened in one of the four
`bowready` games with a Pikeman.

## What did we actually buy?

In all three changed `bowline` games the first effect was to skip a
purchase. To isolate buying a bow, directly compare `bowhold` with
`bowline` on these three maps. Their first differences now involve
a Composite Bow or Simple Bowman on all three. The next ten
minutes gained 1,520 and 1,400 on two maps and lost 720 on the third.
Only two have a full 20 minutes after this later decision. Their
combined exchange fell by 1,700. Keep these paired comparisons
separate from trials against the original AI.

The [order report](results/classic_bow_screen_orders.csv)
counts accepted training payments from the first different payment
up to each boundary. It also counts actual military kills and
losses. For a lower bound on a local volley, identify archers by
march rosters, kills and deaths observed by the boundary. Count
distinct identified shooters whose hits landed within eight tiles
of a given impact during the preceding 20 seconds, including that
impact. A bow may be identified later in that window. Unidentified
survivors can make the figures too low. A kill only credits the
last hit.

## Reproduce

Run [the first town pressure schedule](CLASSIC_RELIEF_POSTS.md)
with `nearhull` at `7fff29b408` as control. Use seeds 3886, 3883,
3877 and 3885. Apply the named [purchasing patches](../../tools/classic_ai/pilots/campaign/)
individually. Apply `bowhold` over `bowline` and omit unchanged 3877
for those three comparisons. Run
[defense_reach.py](../../tools/classic_ai/pilots/recovery/defense_reach.py)
and [bow_windows.py](../../tools/classic_ai/pilots/recovery/bow_windows.py)
with the run directory, output CSV and paired panels in that order.
These four selected games serve as a screen for wider testing.
