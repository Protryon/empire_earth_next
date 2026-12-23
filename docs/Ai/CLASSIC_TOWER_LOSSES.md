# What killed the extra soldiers?

More than half the increase in later losses to towers under
the half-income rule came from soldiers previously sent on
ordinary land attacks. Their recorded departures explain
13,050 of the 22,435 extra resources lost to tower fire.
The extra raider losses to towers were 645. A general
retreat rule for raids would miss most of the difference.

This is a diagnosis of the [training trial](CLASSIC_EMERGENCY_TRAINING.md).
It adds six observer replays and no new independent maps.
The alternative rules remain experiments.

## What the extra spending bought

The [loss ledger](results/classic_roll_training_casualties.csv)
uses the same first changed order and common cutoff as the
[game scores](results/classic_roll_training_games.csv).
The early period covers the first ten minutes after that
order, or the remaining game if shorter. Later means the
rest of the common clock. All figures are totals over the
same 32 games per rule, alternative minus ordinary. Each
column counts the listed resource costs of replacing the
military units that died. A positive enemy number helps us.

| Income counted | Period | Own losses | Enemy losses | Own losses to towers | Own losses to troops |
| --- | --- | ---: | ---: | ---: | ---: |
| Full | First ten minutes | +5,200 | +10,910 | −2,405 | +7,165 |
| Full | Later | +44,120 | +18,235 | +14,005 | +25,660 |
| Half | First ten minutes | +7,950 | +11,010 | −670 | +7,230 |
| Half | Later | +24,945 | −2,995 | +22,435 | +4,175 |

For each side, the listed military costs and unit counts
reconcile with all 96 games. Unit counts include support
troops, whose costs are tracked separately. Distance is
measured from the victim's current town, in bands of 0–12,
13–24 and 25 or more tiles. Missing distances have their own
column. Tower, ship and troop refer to the last attacker
in the death record. This misses previous damage from other
sources. The roster of the tested player is used for deaths
on both sides, using the victim's ID for our losses and the
last attacker's ID for enemy losses.

| Later tower losses | Active raid | Town assault | Other prior land departures | Remaining | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full | −1,545 | −350 | +8,365 | +7,535 | +14,005 |
| Half | +645 | +100 | +13,050 | +8,640 | +22,435 |

Raid and assault rosters follow logged class changes and end
on release or group loss. For a soldier outside either, a
matching ID on the initial land attack roster counts as a
prior departure. This can include soldiers later reassigned
to defense. A class change without a logged ID mapping can
lose the match. The remainder also includes ships and home
defenders. Under half income, later tower costs increased
on six maps, especially 1551 (+7,205) and 1548 (+6,140).

## What orders did the soldiers have?

We replayed high-loss cases selected after seeing the results.
All six runs repeated the original ticks and gameplay events
after removing the extra diagnostics. The observer records
group and order membership without another simulation query.
The [orders at death](results/classic_roll_training_orders.csv)
link each of 345 military losses to an enemy tower to the
soldier's last confirmed group order where possible.

| Seed and draws | Later tower losses, ordinary → half | Ordinary attack orders | Defense orders from army groups |
| --- | ---: | ---: | ---: |
| 1548 +10 | 5,050 → 8,215 | 1,410 → 5,375 | 1,810 → 620 |
| 1551 +5 | 2,160 → 5,120 | 1,000 → 1,980 | 560 → 2,580 |
| 1549 +0 | 4,815 → 8,090 | 2,530 → 3,075 | 750 → 2,500 |

On 1548, three groups sent to the same place (51, 95)
lost 4,355 resources to towers under the half-income rule.
The army lost 2,125 on attack orders aimed at citizens and
1,600 on attacks aimed at a tower. On 1549, the entire
2,500 under defense orders came from ships. On 1551,
defense losses included elephants and infantry assigned
to an outlying post. These are different tactical problems.

The script checks the engine's count, first unit and order
checksum. It uses the admitted ID for a single selection
after a class change. An unresolved multi-unit selection
flags earlier orders as uncertain until each unit has a
new confirmed order. Across these cases, 310 and 370
resources respectively had no matched order. No matched
row had an intervening ambiguous selection in an observed
group. Independent engine behavior and calls outside the
observed modules can supersede a group order. Orders over
30 seconds old account for 4,930 and 7,045 resources. An
attack order alone cannot tell us how much damage a victim
dealt or whether the attack was a good trade.

The [requests without a command receipt](results/classic_roll_training_unconfirmed.csv)
all came from group 40 on ordinary 1551. It requested
188 moves over 32 minutes while assigned to defend (101, 33).
This ledger excludes those requests from confirmed orders.
Check the actual return value separately.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions in a fresh directory. Reuse the
[training experiment](CLASSIC_EMERGENCY_TRAINING.md#reproduction)
game logs through 150 minutes in `$work/early_fresh`. The
six additional observer games must match the six full original
games, including their saved commands, event stream and tick
bytes. Keep the same executable, assets and scripts.

```bash
campaign_arm measured units all roll-recruit roll-measured
campaign_arm watchhome army all roll-watcharmy
for off in 00 01 05 10; do
    out="$scripts/rngwatchhome$off"
    tmp=$(mktemp -d)
    mkdir -p "$tmp/classic_lua/lib"
    cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
    (cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-watchgroups.patch")
    mv "$tmp/classic_lua/lib" "$out/"
    rmdir "$tmp/classic_lua" "$tmp"
    cp -R "$out" "$scripts/rngwatchpaid$off"
    cp "$scripts/rngmeasured$off/units.lua" "$scripts/rngwatchpaid$off/"
done
mkdir -p "$work/armAll"
cp docs/Ai/results/classic_roll_training_games.csv "$work/armAll/games.csv"
python3 -I "$p/copper_battle_losses.py" "$work/early_fresh" "$work/armAll" home recruit measured
for pair in 1548:10 1551:05 1549:00; do
    n=${pair%:*}
    off=${pair#*:}
    for arm in home measured; do
        mkdir -p "$work/tracking/rng$arm$off"
        ln -s "$work/early_fresh/rng$arm$off/$n" "$work/tracking/rng$arm$off/$n"
    done
    for arm in watchhome watchpaid; do
        run_game "$work/tracking" "rng$arm$off" "$n" "$((1 + n%4/2))" 9000
    done
done
python3 -I "$p/copper_tower_orders.py" "$work/tracking" "$work/armAll/casualties.csv" \
    "$work/armAll/orders.csv" 1548:10 1551:5 1549:0 --skipped "$work/armAll/skipped.csv"
```
