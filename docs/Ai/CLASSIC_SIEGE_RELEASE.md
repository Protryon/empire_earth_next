# Giving Classic a ranged siege weapon against a known wall

Classic now checks idle Siege Factories after ordinary production.
The first [purchase study](CLASSIC_SIEGE_PURCHASE.md) used maps with
known opportunities. This comparison uses every outcome on **16
additional maps**, including games that never reached Bronze, saw
no wall or never had an eligible army.

## What the player should see

Once Classic has seen an enemy wall or gate, [the production rule](../../data/ai/classic_lua/units.lua)
can order one ranged weapon for an army of at least 32. It
requires Bronze, 12 workers, three population slots and a free
factory. It applies to Classic's ordinary job-based hiring. It
skips a purchase while any such weapon is owned or already on
order. It charges a matching request once and waits five minutes
after a successful order. An army of 32 anywhere on the map is
no guarantee of an escort at the front.

When saving the full price of an advance, Classic can make one
exception per pending technology. A required resource must still be more than two income
windows away. Any input that would drop below its target must cover
its own price from one window of receipts. The factory still needs
the full cost in stock. This leaves the [existing bombardment orders](CLASSIC_SIEGE_LIVE.md)
in charge of deploying the weapon.

## Did it reach the wall?

The [matched games](results/classic_battery_games.csv) include
57 pairs with a new purchase on 12 maps. Keep all 128
pairs in both columns. The scorer checks the first changed command
against the accepted training request and payment. Purchases include
replacements. Training counts accepted orders, so it cannot serve
as a denominator for weapon survival.

| Total through the common sample | Baseline | Purchase | Change |
|---|---:|---:|---:|
| Additional purchase orders | 0 | 107 | +107 |
| Of those, during a pending advance | 0 | 94 | +94 |
| Accepted ranged siege training orders, all sources | 94 | 226 | +132 |
| Ranged weapons killed | 12 | 105 | +93 |
| Games with a hit on an assigned fortification | 4 | 42 | +38 |
| Games with a hit on an assigned guard tower | 4 | 34 | +30 |
| Hits on assigned fortifications | 94 | 1,468 | +1,374 |
| Bombardments followed by a passage order | 0 | 24 | +24 |
| Completed enemy towers destroyed, all attackers | 123 | 166 | +43 |
| Completed enemy structures destroyed excluding walls and gates | 2,671 | 2,753 | +82 |
| Our land citizens killed by the enemy | 7,921 | 7,878 | −43 |
| Their land citizens killed by us | 7,544 | 8,187 | +643 |

Count only damage from the named weapon to its assigned target
during the bombardment. A passage order is an attempt to move
through the opening. Count completed tower losses separately by
last attacker, including guard and priest towers. A kill need
not belong to the gun.

## Was it worth the cost?

Use the last shared sample within each pair. For each side subtract
the cost of lost workers, troops and support from delivered resources.
Delivery lead is the difference between the two balances. Military
exchange is the cost of enemy military losses less our own. The
[spread](results/classic_battery_spread.csv) gives four draws
per seat and two seats per map. Report the mean across pairs, the
median of map means and the mean without extra draws. The last
column omits each map in turn. Ties count in the means.

| Change per game | Mean | Median map | Ordinary stream | Positive / negative maps | Omit one map |
|---|---:|---:|---:|---:|---:|
| Delivery lead | +1,120 | 0 | +908 | 7 / 5 | +656 to +1,283 |
| Military exchange | +241 | 0 | +744 | 7 / 5 | +97 to +302 |
| Our citizen deaths | −0.34 | −0.44 | −2.25 | 3 / 9 | −0.62 to −0.22 |
| Enemy citizen deaths | +5.02 | +0.56 | +2.5 | 10 / 2 | +2.32 to +5.47 |
| Completed enemy towers destroyed | +0.34 | +0.13 | +0.25 | 9 / 2 | +0.23 to +0.38 |
| Our workers | +0.81 | +0.06 | +2.53 | 8 / 4 | +0.54 to +1.17 |
| Our army | −2.69 | −1.56 | −2.31 | 2 / 10 | −3.13 to −2.1 |
| Our military strength | −44,244 | −8,003 | −87,950 | 4 / 8 | −63,063 to −7,561 |
| Enemy military strength | −9,024 | −1,960 | −58,987 | 4 / 8 | −26,042 to +10,019 |

The lead rose in 33 pairs and fell in 24.
Its median across individual pairs was 0.
Among pairs with a purchase the median was +1,122.
That subset describes where the order mattered. The
[full comparison](results/classic_battery_influence.csv) gives
every map the same weight. Both the delivery lead and the military
exchange improved on average. The smaller remaining army and
the loss of siege weapons are real costs.

At 150 minutes both columns had 15 wins, 15 losses and 98
unresolved games. Two pairs had a decision on just one side.
Extending those two caps to 300 minutes added one win apiece,
leaving **16 wins, 15 losses and 97 unresolved in each column**.
There is no measured win advantage here. Both columns reached
Bronze 112 times and Dark 101 times. Middle went from 76 to 71
and Renaissance stayed at 44 by the common samples.

### Ordinary play without the experiment marker

On 1843 in seat one, the shipped production module without the
extra-draw marker matched all 10,544 checks and the entire game
log after removing that one marker. With both seats also using
the [forward gate towers](CLASSIC_GATE_RELEASE.md), there were
three purchases, 17 volley orders, 110 hits on assigned targets
including 86 on guard towers, and one passage order. This single
game checks that the two changes work together. It is outside the
matched comparison.

## Why protection still matters

The [weapon losses](results/classic_battery_losses.csv) follow
individual IDs up to the matched sample. Of 105 weapons killed
with the purchase rule, 99 had inflicted some damage. Only
42 had a recorded fortification volley under that ID. Infantry,
archers and cavalry delivered the last blow to
88, including 48 by infantry.
Guard towers delivered the last blow to 12. At least 28
took damage from a known guard tower. These counts overlap.

For 79 losses, the final series of hits registered on one tile
spanned at least five seconds. For 59 it spanned at least ten.
Those observations leave a window to test pulling the gun back
under escort. Positions between hits are unknown. A replacement
ID starts its own damage history and a surviving unobserved tower
may be absent from the identified damage sources.

## How to verify the comparison

Use the [purchase overlays](CLASSIC_SIEGE_PURCHASE.md#reproduce-the-single-change)
on the `9f9899cd14` script tree. Keep both seats on that tree
for the control. The later forward gate towers and escort changes
are separate tests. Use the same profile-guided executable in both
arms, Classic versus Classic from Prehistoric, random civilizations,
seeds 1841–1856 and extra draw counts 0, 1, 5, 10 upon entering
Copper. The [control check](results/classic_battery_controls.csv)
compares 159,656 ticks and 1,119,281 first-seat
events across mirrored ordinary games.

With the two banks named `${bank}1` and `${bank}2`, first run
`score` with `--plan` in place of `--longer DIRECTORY`. Extend
only a time cap paired with a decided game. Keep the 150-minute
sample for the economic and combat tables. Run the scorer on
the same scripts with the study tools available.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
for seat in 1 2; do
    python3 -I "$p/copper_confirm.py" score "${bank}$seat" "$seat" {1841..1856} \
        --trial livegun --longer "${bank}${seat}_long" >"$job/seat$seat.csv"
done
python3 -I "$p/copper_confirm.py" join livegun "$job/results" "$job"/seat{1,2}.csv \
    --seeds {1841..1856} --controls "${bank}1" "${bank}2"
python3 -I "$p/copper_gun_positions.py" "$job/results/games.csv" "${bank}1" "${bank}2" "$job/losses.csv"
```
