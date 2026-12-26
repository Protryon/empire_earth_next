# When a Siege Factory should make its first ranged weapon

Classic now uses the purchase tested below. See the
[additional 16 maps and weapon losses](CLASSIC_SIEGE_RELEASE.md)
for the decision and the cost of protecting the guns.
An [additional allowance](CLASSIC_SECOND_BATTERY.md) now covers a
second waiting army when the town already has two weapons.

In [the fourth playtest](CLASSIC_GAME_4_WALLS.md), Yellow kept a
Siege Factory for much of the game and never trained a unit there.
The [new orders](CLASSIC_SIEGE_LIVE.md) need a weapon before they
can help. This pilot checks whether a purchase becomes an attack,
what it costs and what happens to the crew. Its maps were selected
for known opportunities or prior tests. They cannot establish the
frequency of that opportunity on a new map.

## Which purchases did useful work?

Start with the [wider comparison](results/classic_factory_test_games.csv)
on the original pilot scripts. Keep the same defensive opponent
in both arms. Nine matchups used ordinary Classic. Seven faced
a policy that tries to position towers ahead of a gate.
The [purchase receipts](results/classic_factory_test_decisions.csv)
show the size of the buyer's army. Count each matchup once by the
**first** purchase, even if a later purchase had a larger escort
available.

| First purchase in `fullWatch` | Matchups | Additional orders | Matchups using the new tactics | Change in own citizen deaths | Change in delivery lead |
|---|---:|---:|---:|---:|---:|
| Army below 32 | 5 | 7 | 0 | +147 | −29,796 |
| Army of 32 or more | 8 | 21 | 8 | −20 | +80,760 |
| No experimental purchase | 3 | 0 | 0 | 0 | 0 |

The [unit observations](results/classic_factory_test_guns.csv)
include eight weapon IDs on the five smaller-army runs. Seven
were never observed on an offensive mission. All eight were last
seen on defence. A change of class can give the same weapon a new
ID. These observations do not establish that buying a weapon caused
the extra deaths. They do identify a way this policy can spend the
reserve without advancing the siege.

| Pilot comparison | Pairs | Own citizen deaths | Enemy citizen deaths | Military exchange | Delivery lead | Median pair |
|---|---:|---:|---:|---:|---:|---:|
| `fullRecall`, control already funds guns | 16 | −8 | +395 | +26,340 | +63,027 | 0 |
| `fullWatch`, buy with 16 troops and change orders | 16 | +127 | +364 | +26,035 | +50,964 | −65 |
| `largeReady`, buy with 32 troops and change orders | 16 | −13 | +395 | +17,370 | +77,997 | 0 |
| `stay`, keep the objective against funded control | 7 | +8 | +142 | +20,905 | +28,757 | +1,157 |
| `stayAll`, keep it and fund the purchase | 7 | −2 | +238 | +10,025 | +59,339 | +7,264 |

Entries are changes from the comparison's control, summed over
the indicated number of pairs except for the last column. Compare
`fullWatch` and `largeReady` on the same 16 positions. `stay` and
`stayAll` use a seven-pair subset. The common control for the three
[extensions](results/classic_factory_test_extensions.csv) is one
1780 game. Its verified continuation won at 162:00.

The [orders](results/classic_factory_test_actions.csv),
[targets](results/classic_factory_test_targets.csv),
[completed building losses](results/classic_factory_test_buildings.csv)
and [matched totals](results/classic_factory_test_totals.csv) separate
the economy and military effects. The first tests used
`d0bfe824d1` with [the pilot modules](CLASSIC_ROLL_DEVELOPMENT.md#transition-to-default-siege-orders).

## Buy one after normal hiring

For the next comparison, use the released siege orders in the
tested seat in **both** games. The opponent keeps the same earlier
orders. Change only `units.lua`. Reuse the previous 16 positions
and the ordinary random stream. This is a check that the purchase
works with the final tactics, including the change in how a party
uses a confirmed opening.

* From Bronze, require a known wall or gate, at least 32 troops,
  12 workers, three population slots, job-based hiring, a built
  idle factory and no ranged siege weapon owned or already training.
  The 32 counts the army, not attached escorts. A distant gun can
  still be stranded.
* Use the newest producible current class. Respect the actual price
  and the usual reserve. An exception permits one purchase per
  pending advance when the full reserve is in force, some resource
  is over two income windows short, and each material taken from
  reserve can be replaced within one window. Leave a near-term
  advance and slow resources alone.
* Charge one accepted unit against an existing request if present.
  Wait at least five minutes after a successful purchase. No
  rejected order spends the allowance or consumes a request.

The [25 payments](results/classic_factory_live_orders.csv) bought
14 Catapults, seven Trebuchets and four Basilisk Cannons. Nineteen
drew on a reserve and three filled an existing request. Each
payment is checked against the producer, price, stock after training
and recorded recent income. Only the paid order can be the first
different command. See the [tests](../../tools/classic_ai/siege_purchase_tests.lua)
for queues, refusal, advance distance, timing and worker recovery.

### Results with the released tactics

[Sixteen pairs](results/classic_factory_live_games.csv) cover
13 distinct seeds. Ten pairs used the purchase. Six reproduced the
control through the end. The [tactical orders](results/classic_factory_live_actions.csv)
and [firing records](results/classic_factory_live_targets.csv)
show named guns hitting a fortification in eight games, up from one.
They hit guard towers in six, up from one. Across matched sample
times the number trained rose from seven to 26. The net increase
is smaller than the number of extra orders because ordinary requests
and later events also changed.

| Change in delivery lead | All pairs | Only pairs that bought | Equal weight per seed |
|---|---:|---:|---:|
| Mean | +4,478 | +7,165 | +3,967 |
| Median | 0 | +5,658 | 0 |
| Mean after dropping the largest gain | +2,939 | +4,898 | +3,149 |

Six pairs gained, four lost. Across all pairs the extra orders
coincided with four fewer own citizen deaths and 259 more enemy
citizen deaths, 115 more surviving workers and 244 more troops
on the buying side. Military exchange improved by 22,285 resources.
Of the 71,647 gain in relative deliveries, only 13,334 came from
increased own deposits. That distinction matters for interpreting
the economic result. In 1780 the known win finished at 131:44
instead of 142:51. No winner changed by the cutoff.

### What killed the guns

[The loss table](results/classic_factory_live_losses.csv) keeps
the last attacker, every observed hit and the last party separately.
Nineteen guns died. Eighteen final blows came from mobile units.
Identified guard towers still did 489 of 3,463 observed incoming HP
of damage, spread over eight guns. Tower identity here requires
a target log, building loss or known tower kill, so the total is
a lower bound. Count only the current ID after an upgrade.

Ten losses were last associated with raids. Five followed a flight
order by 12 to 58 seconds. On 1716, Trebuchet 33563411 took 115
damage from tower 16780532. Swordsmen 16780753 and 16780757 dealt
the other 33. Cavalry in raid 36 killed the first. A Longbowman
from attack 29 killed the second 2.1 seconds after the
Trebuchet fell. A test of earlier withdrawal should track the
remaining soldiers, the target and the next attack as well as
the weapon.

For the next test, freeze the policy and use seeds 1841–1856,
both seats and 0, 1, 5 and 10 extra draws at Copper. Keep the
unaffected games and compare full matched clocks including the
time taken to reach each age. Keep later changes to how a gun
is defended out of that comparison.

## Reproduce the single change

Start at `9f9899cd14` with the tools added by this study. Set
`exe` to the chosen simulator. Apply just the production overlays.
For an ordinary draw without any test markers, pass `$job/classic_lua`
as the candidate directory to `local_duel.py`. The example below
generates the four Copper offsets for each side of the comparison.

```bash
set -eo pipefail
p="$PWD/tools/classic_ai/pilots/recovery"
job=$(mktemp -d)
mkdir "$job/classic_lua"
git show 9f9899cd14:data/ai/classic_lua/units.lua >"$job/classic_lua/units.lua"
for name in firstgun fundgun readyfire; do
    (cd "$job" && git apply --no-index --whitespace=error "$p/roll-$name.patch")
done
for off in 00 01 05 10; do
    for name in home livegun; do
        arm="$job/rng$name$off"
        mkdir "$arm"
        python3 -I "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arm/main.lua" "$off"
    done
    cp "$job/classic_lua/units.lua" "$job/rnglivegun$off/"
done
```

Keep the scripts outside the game output. Run one pair at a time
with the same draw count. For example, with seat 1 and no extra
draws, both players still start in Prehistoric.

```bash
mkdir -p "$job/games"
for arm in rnghome00 rnglivegun00; do
    mkdir -p "$job/games/$arm"
    EE_AI_EXP=deposits,spending python3 -I tools/classic_ai/local_duel.py \
        "$job/games/$arm/1841" --exe "$exe" --seed 1841 --seconds 9000 --random-civ \
        --candidate "$job/$arm" --candidate-seat 1
done
```

After all four offsets, run `copper_confirm.py score` for each
seat with `--trial livegun --plan` to find required continuations.
Rerun just those games through minute 300 and score with
`--longer`. The [verifier](../../tools/classic_ai/pilots/recovery/copper_confirm.py)
checks both players' orders and the point where game checksums
begin to differ. Print the loss table for a single self-play game
with `playtest_walls.py LOG OUT --self-play`.

[The combat follow-up](CLASSIC_COUNTERFIRE.md) holds this purchase fixed
and compares the same raiders under tower fire.
