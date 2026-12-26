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

## Choose the escort from the defenders

Keep the first gun and ask which troops can protect it. The
[earlier reserve estimate](CLASSIC_RESERVE_CHOICE.md) compares how
long the two mobile armies are likely to last. This time score the
attacking army, including the siege weapon. Choose the highest ratio
before reading any combat reports. Ties keep the earlier option. The
calculation knows every defender's class, ignores buildings and uses
the base stats for both sides. A scout could have a much worse view.

Give the defense 840 resources for [one class of guards](results/classic_tower_guards.csv).
That pays for seven Bronze Spear Cavalry or Knights, 14 swordsmen,
14 Phalanxes or Pikemen, or 12 archers. Give the original attackers
600 resources to spend. The table counts Barracks destroyed in
64 attempts against each guard. Military exchange values enemy troops
lost minus our troops lost. It gives no credit for destroying buildings.

| Purchase | Riders | Swords | Spears | Bows | Guns lost | Mean military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Two guns | 14 | 0 | 11 | 50 | 377 of 512 | −625 |
| Gun, Ram and two archers | 22 | 1 | 18 | 55 | 160 of 256 | −483 |
| Gun and five swordsmen | 8 | 15 | 17 | 54 | 163 of 256 | −421 |
| Gun and five spears | 14 | 33 | 26 | 45 | 142 of 256 | −263 |
| Estimated choice | 14 | 33 | 26 | 54 | 133 of 256 | −178 |

The estimate picked swords against archers and spears everywhere
else. On level ground a Phalanx deals an estimated 18 hit points
per second against a Short Sword and takes six. Against a Simple
Bowman, the Phalanx takes seven per second and the Short Sword
takes only 1.5. These matchups include armor, reload and both
[damage multipliers](CLASSIC_WEAPON_FACTORS.md). A Ram and two
archers took the most Barracks against riders. The prediction missed
that opportunity. Most of these small armies still lost their guns.

### Mixed guards on two more maps

Freeze that estimate and compare just the two infantry purchases.
The [768 new fights](results/classic_tower_guards_mixed.csv) keep
the 840 guard budget. Each row covers 64 positions, with both
purchases played at every position. The last column compares the
estimate to always buying spears.

| Defenders | Picks swords | Barracks with spears | With swords | With estimate | Mean military gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| Six archers and seven swords | 64 | 25 | 40 | 40 | +281 |
| Six archers and seven spears | 40 | 40 | 45 | 43 | +163 |
| Six archers, three riders and a sword | 16 | 16 | 14 | 16 | +39 |
| Seven swords and seven spears | 0 | 29 | 14 | 29 | 0 |
| Four riders and six swords | 0 | 13 | 6 | 13 | 0 |
| Four riders and six spears | 0 | 18 | 7 | 18 | 0 |
| All | 120 | 141 | 126 | 159 | +80 |

The estimate lost 237 guns against 255 with fixed spears. Military
exchange averaged −278 against −358. The median paired change across
all 384 positions was zero. In the 120 positions where the choice
changed, the mean gain was 257 and the median was 235. Exchange
improved 97 times, tied seven times and worsened 16 times. The gain
averaged 90 on one layout and 71 on the other across all choices.

A simpler rule also deserves testing. Choose swords against six
archers backed by seven infantry, keep spears if there are riders.
This would have taken 161 Barracks and gained 83 per fight. We
picked that rule after seeing the results. It needs fresh tests
with other ratios and with only what the player saw before buying.
These are repeated fights with eight formations, far fewer than
384 independent matches.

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

The [guard schedule](../../tools/classic_ai/battles/tower_guards.py)
uses the same rosters, tower counts, seats and seven-minute clock.
Single-class guards use map 2237 at gap 16 and width nine, then map
2273 at gap 20 and width seven. Mixed guards use map 2293 at gap 14
and width ten, then map 2333 at gap 18 and width eight. Each block
shares terrain across guard types and purchases. The CSV records the
predicted ratio in `rating` and marks one `picked` purchase per guard.

```bash
set -euo pipefail
b=tools/classic_ai/battles
mkdir -p "$out"
python3 -IB "$b/tower_guards.py" "$out/one.json"
python3 -IB "$b/tower_guards.py" "$out/many.json" --blended
python3 -IB "$b/run.py" "$out/one" --exe "$exe" --jobs 3 --seconds 420 --replay "$out/one.json"
python3 -IB "$b/run.py" "$out/many" --exe "$exe" --jobs 3 --seconds 420 --replay "$out/many.json"
python3 -IB "$b/tower_guards.py" "$out/one.csv" --report "$out/one"
python3 -IB "$b/tower_guards.py" "$out/many.csv" --blended --report "$out/many"
cmp "$out/one.csv" docs/Ai/results/classic_tower_guards.csv
cmp "$out/many.csv" docs/Ai/results/classic_tower_guards_mixed.csv
```
