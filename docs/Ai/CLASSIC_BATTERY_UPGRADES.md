# What a Bronze siege can buy

Try to improve the troops that keep the battery alive. The first
Phalanx attack upgrade gave the clearest return here. The case for
improving catapult range depends on the fort, the guards and how much
time there is to train another gun.

## Controlled fights

Use the [battle runner](../../tools/classic_ai/battles/run.py) with
the paid simulator. Each suite draws six Bronze positions on each of
12 seeds. Use both seats at the same positions. The 144 comparisons
per suite share the same seed set, so they are not 144 independent
maps. Each case begins with three to five catapults and 20, 24, 30 or
36 Phalanxes. Defenders have two or three towers, lancers, swordsmen
and archers. Half the cases include a wall. Vary the distance, width
and facing. All arms in a comparison reserve the same placement area.

Use Standard High for both sides to cover the bill. The
[test controller](../../tools/classic_ai/battles/engagement.lua)
places the armies in a cleared arena. Improvements use the regular
order, payment and delay. Hold both sides until 65 seconds, giving
the early improvement time to finish. The [scorer](../../tools/classic_ai/battles/score.py)
pairs the accepted order with the debit and checks live stats at
release. Late range is paid at release with the original range still
in effect. No other spending takes place. The troop alternatives
start in position, so they have no training or travel delay in these
tests. A clear requires losing all defending towers and guards while
leaving an attacker alive. Walls can remain.

```sh
for suite in battery-range tower-range escort-value
do
    python3 -IB tools/classic_ai/battles/run.py "$out/$suite" \
        --suite "$suite" --exe "$exe" --data "$data" --jobs 4 \
        --both-seats --seconds 365 --seeds $(seq 71901 71912)
done
```

Each run accepts a fresh output directory. Use the current build
in the [campaign comparison](CLASSIC_PRIMARY_UPGRADES.md). The
[1,584 encounters](results/classic_pace_primary_battles.csv) use
`base`, `upgraded` and `escorts` for the three suites in that order.
The guns column excludes the extra gun. Duration includes up to 300
seconds from the shared launch clock. Failure to clear costs all 300
seconds. Military exchange excludes structures and the upgrade bill.
Total exchange adds the replacement value of lost structures.
Surviving troops and purchased improvements remain available.

### Catapult range

The first range order spends 100 wood and 100 gold. It takes the guns
from 7 to 8.05 tiles. Another gun costs 150 wood and 150 gold.
In the second suite defenders spend 175 stone to raise tower range
from five to six tiles.

| Attack | Clears against base towers | Clears against upgraded towers | Mean military exchange, base / upgraded | Seconds to clear or cap, base / upgraded |
| --- | ---: | ---: | ---: | ---: |
| Unchanged | 114 | 103 | +196 / −11 | 198 / 200 |
| Range ready | 106 | 104 | +121 / +21 | 208 / 207 |
| Range ordered at release | 104 | 106 | +104 / +15 | 205 / 205 |
| One more gun | 119 | 116 | +288 / +131 | 188 / 185 |

An extra gun finished faster than early range on average on every
seed in each suite. It costs 100 more and uses another population
slot. This test gives it the full benefit of being ready immediately.

With base towers, ready range reduced mean tower damage to the guns
from 11.8 to 0.1. Guard damage rose from 166 to 199. With upgraded
towers, tower damage fell from 35 to 9 and guard damage stayed near
201. The [contact records](results/classic_pace_primary_contacts.csv)
use the attacker's most recent five-second position sample before an
enemy hit and remove escorts recorded dead. In the base suite about
80% of guard damage to guns came after all escorts had fallen,
with either the original or the longer range. This limits the
benefit of avoiding tower fire. It does not identify a cause for
every lost fight.

### Phalanx attack

The third suite uses upgraded towers. Compare the first attack
upgrade with two extra Phalanxes. Both cost 60 food and 60 iron.
Payment took attack from 24 to 28 by release. Use the control within
this suite. It reserves space for the wider formation.

| Attack | Clears of 144 | Military exchange | Including structures | Mean troops lost | Seconds to clear or cap |
| --- | ---: | ---: | ---: | ---: | ---: |
| Unchanged escorts | 103 | −4 | +322 | 20.2 | 200 |
| Attack ready | 113 | +238 | +591 | 18.4 | 188 |
| Two more escorts | 112 | +108 | +454 | 20.3 | 194 |

Attack improved mean military exchange on all 12 seeds relative to
the unchanged force. Against two extra escorts the mean difference
was +130, the median by seed was +106 and seven seeds favored attack.
A one-fort difference in clears does little to distinguish the two.

## Check against full games

[Replay the seats](results/classic_pace_primary_hold.csv) where the
new rule ordered Bronze catapult range. Skip just that class and
attribute in the new rule. The regular raid planner remains available.
These nine specific cases were selected for activation. They cannot
estimate an overall win rate. The previous column uses the new rule,
and current omits the early purchase.

On the five study maps each version won all five. Skipping range
improved raw exchange in three and reduced it in two, for mean +4,653
and median +740. On the four fresh maps it hurt all four, with mean
−5,835 and median −5,620. Both versions had a win, a loss and two
open games. Keep the tested rule together for now. Supplying another
gun and measuring its actual arrival time is a separate question.
