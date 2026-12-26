# A second army can get its own siege equipment

**Enabled in Classic for ordinary land games.** On map 2804 the
town already had two guns. Neither was in the attacking group.
With the extra purchase, 23 units including two Catapults set out
74 seconds after the original departure of 14 soldiers. Over four
draws the new group destroyed 15 buildings instead of four. They
included five wall or gate sections and five farms. The opportunity
came up rarely and **all 20 extra guns died within 30 minutes**.

## The order

* From Bronze through Middle, keep the original
  [first pair](CLASSIC_SIEGE_PURCHASE.md). When the town has two
  or three live ranged siege weapons and at least 32 military units,
  look for a waiting land attack with no field gun of its own.
* Require eight different surviving members outside buildings and
  an open request for that class. Use current ownership and IDs.
  The [purchase](../../data/ai/classic_lua/units.lua) funds an
  existing request. The normal assignment process still fills slots.
  Another group can get there first.
* Keep at least 12 workers and three free population slots before
  paying. Require an idle
  factory, no other gun in production, no food cost and enough stock
  to pay now. The order can use wood and gold set aside for an age
  advance. Leave at least 40 seconds between these orders. The limit
  on this spending is four payments per epoch, including the first
  pair. A failed order spends none of the allowance. Losing the
  first pair does not create more credit for replacements.
* Give the [waiting group](../../data/ai/classic_lua/army.lua) up
  to a minute from a late payment to collect the weapon. The
  extension needs a matching weapon available or in training and
  fewer than two guns already outside with the group. Keep the
  ten-minute deadline. Look for `fort.next`, `fort.prepaid`,
  `army.wait_gun` and `army.march` in a playtest.

## What changed in combat

[The 18 pairs](results/classic_second_battery_games.csv) started
in Prehistoric. Two cases, 2803 and 2804, were chosen because
an earlier test had found an army in this situation. Of the 16
maps from 2808 through 2823, only 2821 changed orders. On the
other 15 neither player's orders nor the simulation ticks changed.

[Repeat each changed purchase](results/classic_second_battery.csv)
with 0, 1, 5 and 10 extra draws on both sides of the comparison.
The 12 pairs cover just three independent maps.
The first changed command on every repeat spent 150 wood and 150
gold on a Catapult. Each repeated attack on the first two maps
received two Catapults, and each on the third received one.
The median change in departure time was zero, the mean 25 seconds.

| Time from each departure | Own deaths | Enemy workers killed | Completed buildings destroyed | Military exchange gain, mean / median |
| --- | ---: | ---: | ---: | ---: |
| 5 minutes | 89 → 148 | 20 → 54 | 2 → 14 | +130 / +205 |
| 15 minutes | 132 → 229 | 29 → 117 | 4 → 28 | +310 / +365 |
| 30 minutes | 152 → 245 | 31 → 119 | 5 → 28 | +426 / +525 |

Count the original members through upgrades and reassignment.
The baseline sent 208 members and the new armies sent 256 across
the repeats. Over 30 minutes they lost 26,420 in military resources
against 14,610 before. Enemy military losses rose from 9,295 to
26,220. Military exchange improved in ten of 12 pairs, though the
new groups still lost 200 more than they killed in aggregate.
Citizens and buildings are separate. The 28 buildings included
three towers, five walls or gates, 11 farms and nine others.

| Map | Workers killed | Buildings destroyed | Military gain, mean / median | Own income change | Enemy income change |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2803 | 13 → 77 | 0 → 7 | +114 / +68 | −70 | −5,531 |
| 2804 | 18 → 33 | 4 → 15 | +713 / +620 | +140 | −427 |
| 2821 | 0 → 9 | 1 → 6 | +453 / +740 | +851 | +313 |

Income is the mean change in credited gathering in a common 30-minute
window from the first payment. Use the last completed half-minute
sample at both ends. This includes any cost of waiting. On average
our side gathered 307 more and the opponent 1,882 less. Most of the
denial came on 2803. On 2804 the opponent had almost 14 more workers
on average at the end of that window despite losing more to the attack.

## The cost in whole games

Compare each pair at the last shared sample. For results, use each
game's own end or the 200-minute limit.

| Change over the 12 pairs | Mean | Median |
| --- | ---: | ---: |
| Our worker combat deaths | −12 | −4 |
| Enemy worker combat deaths | −18 | +1 |
| Military exchange | +53 | −833 |
| Our deposits | +1,297 | −459 |
| Deposit lead | +3,151 | +3,710 |
| Army size | +9.5 | +9.5 |
| Workers | +0.7 | +2.5 |

The old version won five games, the new version three. There were
no defeats in these repeats. Three wins became timeouts and one
timeout became a win. Both net lost wins came on 2804. The decision
to fund these attacks rests on what the army accomplished and the
short-term economic pressure. Faster victories remain unproven.
A separate question is how to keep the battery alive once the
first tower falls.

## Reproduce

Use a fresh absolute `bank` path and set `exe` to the absolute
[PGO simulator](CLASSIC_WEAPON_FACTORS.md) path. Use the Classic Lua
files in the commit that introduced this report as the candidate
and `9173a765f6` as the common gameplay source. The harness records
the Copper transition with zero extra draws in both policies. The
additional draws occur in the unit update before the changed order.
The [scorer](../../tools/classic_ai/pilots/recovery/march_support.py)
uses the [decision replay checks](../../tools/classic_ai/pilots/recovery/decision_rolls.py)
and requires the successful training command, army and budget log
on the same turn. It verifies the attack request, tracks the roster
and keeps the whole-game scores separate.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
mkdir -p "$bank/source/build" "$bank/arms"/rng{home,fieldPair}00
git archive 9173a765f6 data/ai data/db data/lang tools | tar -xf - -C "$bank/source"
ln -s "$PWD/build/data-root" "$bank/source/build/"
python3 -IB "$p/copper_roll.py" "$bank/source/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
cp "$bank/arms/rnghome00/main.lua" "$bank/arms/rngfieldPair00/"
cp data/ai/classic_lua/{units,army}.lua "$bank/arms/rngfieldPair00/"
export EE_AI_EXP=deposits,spending
duel() {
    local seed=$1 seat=$2 arm=$3 out
    out="$bank/games$seat/$arm/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/source" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds 12000 --random-civ --candidate "$bank/arms/$arm" --candidate-seat "$seat")
}
echo seed,seat,offset > "$bank/duels.csv"
for seed in 2803 2804 {2808..2823}; do
    seat=$((1+seed%2))
    echo "$seed,$seat,0" >> "$bank/duels.csv"
    for arm in rnghome00 rngfieldPair00; do duel "$seed" "$seat" "$arm"; done
done
python3 -IB "$p/copper_counterfire.py" "$bank"/games{1,2} "$bank/duels.csv" "$bank/panel.csv" \
    --seconds 12000 --baseline home --trial fieldPair --modules army.lua units.lua
cmp "$bank/panel.csv" docs/Ai/results/classic_second_battery_games.csv
follow=(python3 -IB "$p/march_support.py" "$bank/games" "$bank/panel.csv" --policy fieldPair --counts 0 1 5 10)
"${follow[@]}" --prepare "$bank/arms"
while read -r seed seat at; do
    for n in 1 5 10; do
        for policy in home fieldPair; do
            duel "$seed" "$seat" "rng${policy}At${at}R${n}00"
        done
    done
done <<'ORDERS'
2803 2 6214427
2804 1 6453998
2821 2 6596099
ORDERS
"${follow[@]}" > "$bank/columns.csv"
cmp "$bank/columns.csv" docs/Ai/results/classic_second_battery.csv
```
