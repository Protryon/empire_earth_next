# Which reinforcement buys a way past the towers?

**Give an unsupported army one ranged siege weapon first.** In 192
matched positions, a Catapult or Trebuchet enabled 167 attacks to
clear the towers and destroy the Barracks behind them. A Ram with
two archers cost the same and took the Barracks 110 times. When time
was short, the Ram often finished first.

This is an application of [Age of AI's purchasing idea](CLASSIC_AGE_OF_AI_TACTICS.md).
Start with a real formation, spend the same resources on different
reinforcements, and measure what each purchase changes. Here the
simulator plays out the fight. Training, waiting for more wood and
moving a gun from another army all have costs that the arena omits.
See [whole-game requests and arrivals](CLASSIC_ARMY_MARCH.md).

## An extra 300 resources

Take the soldiers still outside a defensive position the first time a
building [forces them back](CLASSIC_TOWER_RECALL.md). Put these eight
rosters into the simulator at full health, with reinforcements already
present. In the first [960 encounters](results/classic_tower_purchases.csv),
each row has the same 192 starting situations and 195 seconds.

| Reinforcement | All towers down | Barracks down | Attackers wiped out | Own losses at base prices, mean | Net improvement over no purchase, mean / median |
| --- | ---: | ---: | ---: | ---: | ---: |
| None | 21 | 4 | 163 | 626 | 0 / 0 |
| Five swordsmen | 70 | 44 | 114 | 767 | +80 / +47.5 |
| Five Phalanxes or Pikemen | 90 | 65 | 97 | 701 | +180 / +100 |
| Ram and two archers | 113 | 103 | 73 | 601 | +347 / +367.5 |
| One Catapult or Trebuchet | 148 | 47 | 25 | 280 | +691 / +750 |

Net exchange counts enemy troops and buildings destroyed minus
attacking troops lost. All use base prices. Surviving reinforcements
remain available and cost nothing in this measure. The Ram costs
160 and each archer costs 70. The ranged weapon costs 300. Infantry
in the two five-soldier purchases cost 60 each. The no-purchase
comparison has fewer resources committed to the attack.

The reference cleared a single tower with no guards 20 times out of
32 and cleared two towers without guards zero times. Against two
towers with four defenders, adding five swordsmen cost the attacker
213 resources on average relative to sending the original group.
Adding five Phalanxes or Pikemen cost 199. One ranged weapon gained
802 and cleared both towers 26 times out of 32.

## A longer clock changes the winner

We repeated the two siege purchases for seven minutes and compared
all 384 openings. Every timestamped AI record before 195 seconds
matched after accounting for the scenario token and the assigned
script name. With two towers and four defenders, successful single-gun
attacks in the short run took a median of 179 seconds to finish the
second tower. This left just 16 seconds to attack the Barracks.

The [longer battles](results/classic_tower_purchases_extended.csv)
gave the ranged weapon 19 more tower clearances and 120 more Barracks
kills. The Ram package gained seven Barracks kills. The ranged weapon
beat the Ram package on net exchange in 169 positions, tied in five
and lost in 18. The paired advantage averaged 494 resources with a
median of 330.

## Spend the second 300 on a gun or the escort?

The second purchase helps most against a large guard. In this set,
adding five swordsmen to the gun cleared the towers and the Barracks
every time. The defenders fielded no cavalry. These results do not
tell us whether swordsmen would protect a gun from riders.

| Reinforcement for the original group | All towers down, of 192 | Barracks down | Guns lost | Mean net exchange | Mean / median change from one gun |
| --- | ---: | ---: | ---: | ---: | ---: |
| One gun | 167 | 167 | 25 of 192 | +370 | 0 / 0 |
| Two guns | 184 | 184 | 23 of 384 | +478 | +108 / 0 |
| One gun, one Ram and two archers | 186 | 186 | 6 of 192 | +504 | +134 / 0 |
| One gun and five swordsmen | 192 | 192 | 0 of 192 | +577 | +207 / 0 |
| One gun and five Phalanxes or Pikemen | 190 | 190 | 2 of 192 | +505 | +135 / 0 |
| Two Rams and four archers | 160 | 159 | No guns | +90 | −280 / −237.5 |

Two guns cleared the towers faster than a gun with five swordsmen.
In successful attacks the medians were 108 and 145 seconds.
Both choices cleared 32 of 32 unguarded double towers, as did a
single gun. Against two towers with eight guards the numbers were
26, 32 and 22. The five swordsmen improved the resource exchange
relative to one gun by a median of 265 in those 32 fights, against
zero over the entire panel. This is a reason to look at the defenders
before spending the extra resources.

## Reproduce the encounters

Use [the battle runner](CLASSIC_BATTLES.md) on the repository root.
The formation IDs refer to matched game openings in the
[recall records](results/classic_tower_recall.csv). The
[schedule](../../tools/classic_ai/battles/tower_budget.py) preserves
type and order at the first recall. It includes six groups fighting in
Bronze, some still carrying Copper units. Formations 2782 and 2787
fight in the Middle Ages.

Each position has one or two towers with a Barracks seven tiles back.
Add zero, one or two teams of four guards. Each team has one sword
infantryman, one Phalanx or Pikeman and two archers. Guards can use
Classic's anti-siege orders. There are no walls, reinforcements,
repairs or workers. Repeat in both seats with a width of eight and
a gap of 14 on map 2153, then a width of 11 and a gap of 18 on map
2179. This gives eight rosters × two tower counts × three guard counts
× two seats × two layouts, or 192 matched situations per purchase.
The ground check covers every occupied tile across all choices.
More soldiers can change where members stand within the formation.

These fights use Classic's group movement and siege control with
fixed orders. The town planner and its decision to recall the army
do not run. The fight data use the scripts at `f09b5551f6` and the
Linux PGO simulator with the [weapon multiplier](CLASSIC_WEAPON_FACTORS.md).
Set `out` to a new directory and `exe` to the simulator binary.

```bash
set -euo pipefail
b=tools/classic_ai/battles
mkdir -p "$out"
python3 -IB "$b/tower_budget.py" "$out/short.json"
python3 -IB "$b/tower_budget.py" "$out/long.json" --extended
python3 -IB "$b/run.py" "$out/short" --exe "$exe" --jobs 2 --seconds 195 --replay "$out/short.json"
python3 -IB "$b/run.py" "$out/long" --exe "$exe" --jobs 3 --seconds 420 --replay "$out/long.json"
python3 -IB "$b/tower_budget.py" "$out/short.csv" --report "$out/short"
python3 -IB "$b/tower_budget.py" "$out/long.csv" --extended --report "$out/long" --compare "$out/short"
cmp "$out/short.csv" docs/Ai/results/classic_tower_purchases.csv
cmp "$out/long.csv" docs/Ai/results/classic_tower_purchases_extended.csv
```
