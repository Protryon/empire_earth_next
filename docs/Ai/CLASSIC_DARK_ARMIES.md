# How a Dark Age army stops a mass of archers

A battle on equal budgets separates three decisions. Does the town
need to upgrade its archers, replace spears with bows or bring more
riders? In this exercise the **weapon upgrade mattered most**.
Which replacements help depends on the weapons already in service
and what is coming down the road.

## A field army without its artillery

Classic can budget for 20 phalanxes, eight cataphracts, four
catapults and eight archers in Dark. Keep the catapults out of
the fight on both sides. At list price the rest costs 2,720.
Spend that amount on each defender and each attacking force.
Each row faces the same nine opponents in both seats on eight
maps for 180 simulated seconds. The lineups use the same open
ground on a map. Starting gaps vary from 12 to 22 tiles across
maps. The defender holds its position with the ordinary group
controller. The attackers use Classic's group attack.

| Bow | Phalanxes | Cataphracts | Archers | Attackers wiped out / 144 | Defender exchange, mean | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Simple | 20 | 8 | 8 | 65 | −45 | −630 |
| Simple | 12 | 12 | 8 | 78 | +401 | +735 |
| Simple | 13 | 8 | 14 | 58 | −67 | −585 |
| Simple | 9 | 10 | 14 | 68 | +152 | −490 |
| Composite | 20 | 8 | 8 | 117 | +792 | +1,095 |
| Composite | 12 | 12 | 8 | 121 | +1,132 | +1,490 |
| Composite | 13 | 8 | 14 | 121 | +1,027 | +1,260 |
| Composite | 9 | 10 | 14 | 121 | +1,165 | +1,390 |

Count all attackers dead by the boundary. One fight in the
117 ended in mutual destruction. The other 116 left surviving
defenders. Exchange values the attackers killed minus the defenders
lost at their normal training prices. There is no income or
replacement stream here. The test starts with the specified troops,
so it excludes the town's research price and time.

Against the mass of 38 Composite Bows and one phalanx, the first
row stopped **one of 16**. Four additional riders brought that to
16. Against the cavalry-heavy control, keeping all 20 phalanxes
after the upgrade stopped 16 of 16. The two lines with 14 Composite
Bows stopped ten and eight. A town expecting cavalry still needs
that screen.

## Smaller fights

Across the seven attacks in the first comparison at a price of
1,680, a line of 28 phalanxes stopped every all-cavalry attack
and none of the 48 attacks with Chariot Archers. Eight phalanxes,
three cataphracts and 12 Composite Bows stopped all 48 and ten
of 16 cavalry attacks. All bows or seven riders plus 12 bows also
stopped all 48, but lost every cavalry fight.

The second comparison tried five phalanxes, eight riders and
six Composite Bows against nine attackers on four new maps. It
stopped 71 of 72. With Simple Bows it stopped 46 and lost all
eight against pure spears. In the third comparison on eight new
maps, taking six more archers instead of five phalanxes and a
rider moved stops from 96 to 81 with Simple Bows and from 151
to 162 with Composite Bows. An order to build more archers could
easily hurt a town still waiting for its upgrade.

## What to try in a town

The first recruitment test keeps the twelve front-line phalanxes.
After costing the ordinary force from six minutes of measured
income, trade two additional phalanxes for one more cataphract
only if each resource still covers the new bill. Up to four
such trades leave the bow and gun budgets alone. At list prices
four trades keep food unchanged, save 240 iron and cost 240 more
gold. Check the actual prices with civilization discounts.

Use 23 of the 167 earlier seat runs, chosen before running the
change. By minute 150 the log must show at least one Dark Age
balanced replacement with bows, eight riders budgeted and room
for at least 14 phalanxes. Include seats with no change. Recheck
the first different command, actual riders paid and age spending,
casualties, workers and both types of exchange. This screen and
the equal-cost battles select ideas for trials on fresh maps.
Their matchup frequencies are artificial.

## Reproduce the battles

Use [chariots.py](../../tools/classic_ai/battles/chariots.py) and
the [existing battle runner](../../tools/classic_ai/battles/run.py)
with the same game data and PGO simulator as the campaign. Use a
new disk directory for each comparison. Run the command from the
repository root with the paths in the environment.

```sh
b=tools/classic_ai/battles
python3 -IB "$b/chariots.py" "$out.json" --field --controls \
  --seeds 3883 3884 3885 3886 3887 3888 3889 3890
python3 -IB "$b/run.py" "$out" --exe "$sim" --data "$data" \
  --replay "$out.json" --seconds 180 --jobs 2 \
  --trial-groups data/ai/lib/groups.lua
```

Keep `--controls` for all four. For the first three, replace
`--field` with no panel flag and seeds 3863–3870, `--refill`
and 3871–3874, or `--standing` and 3875–3882, respectively.
The exported tables cover 896, 432, 704 and 1,152 engagements.
Every seed had a single staging site across its lineups. The
generator now requires shared terrain for all four panels.
The raw outcome field is from the attacker's perspective.

[Army lists](results/classic_pace_chariots_armies.csv) ·
[Defenders](results/classic_pace_chariots_summary.csv) ·
[Each matchup](results/classic_pace_chariots_raids.csv) ·
[All 3,184 fights](results/classic_pace_chariots_fights.csv)

A second independent run of the 1,152 full-army fights with the same
seeds reproduced the entire engagement table byte for byte.
