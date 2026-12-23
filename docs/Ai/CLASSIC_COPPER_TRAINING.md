# Why one Copper town spent its Bronze savings

The [boat experiment](CLASSIC_DOCK_LAUNCH.md) fixed a blocked
launch on 1088 P2. In one game that same town lost 172 citizens
and never reached Bronze. Both problems matter. Every policy here
uses the same launch fix so we can isolate the later decisions.

At minute 63.54 the town had three soldiers. It wanted to
advance, had a long saving period ahead and faced a stronger
threat. At 64.01 its AI saw no soldiers. At 68.08 it had
966 gold, needed another 354 and had no gold miners on the job.
Classic released the reserve. In that update it bought four
Prophets and a Priest for 925 gold, a Bowman for 30, and a
number of troops paid from other resources. It had 11 gold left.

## Two independent changes

* [Temple](../../tools/classic_ai/pilots/recovery/mintgate.patch)
  keeps an idle producer working during a gold withdrawal but
  prevents a backlog of paid Temple units. At 68.08 the town
  spent 200 gold on one Prophet, 30 on a Bowman and 360 on six
  Horsemen. It had 376 gold left. Over the next ten minutes
  it deposited 435 gold instead of 270. The final Classic
  view in that window counted 32 soldiers instead of seven.
* [Guards](../../tools/classic_ai/pilots/recovery/roll-copperguard.patch)
  changes the emergency training rule. When below four soldiers
  it allows the short resource to take more than one income
  period to recover. Recent income still has to cover twice
  the price. It also caps **all** emergency purchases in Copper
  at four, including ones the original rule would allow. It
  leaves ordinary production alone. This cap could itself deny
  a useful replacement. Test the two parts separately.

The [registered cases](CLASSIC_ROLL_DEVELOPMENT.md#the-fall-of-1088-p2)
start from Prehistoric. We use the same Classic opponent and
four Copper offsets as in the [protocol](CLASSIC_ROLL_PROTOCOL.md).
The table shows the result at 150 game minutes. All 16 runs
were unresolved. No side won or lost by the limit.

| Extra draws | Rule | Bronze minute | Citizens killed | Land workers | Army | Deposits after losses relative to opponent |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 0 | Control | missed | 172 | 40 | 1 | −88,084 |
| 0 | Temple | 95.44 | 48 | 160 | 16 | +5,929 |
| 0 | Guards | 88.27 | 67 | 141 | 47 | −23,834 |
| 0 | Both | 83.68 | 43 | 175 | 51 | +12,399 |
| 1 | All four | 79.50 | 31 | 176 | 38 | +25,145 |
| 5 | Control and Temple | 75.26 | 30 | 176 | 54 | +29,007 |
| 5 | Guards | 84.78 | 43 | 187 | 78 | +31,997 |
| 5 | Both | 80.77 | 55 | 145 | 57 | +17,346 |
| 10 | Control and Temple | 79.26 | 41 | 182 | 75 | +17,362 |
| 10 | Guards | 84.15 | 36 | 155 | 92 | +17,310 |
| 10 | Both | 80.33 | 21 | 168 | 60 | +28,763 |

## Did the town have a defense?

The normal game samples include more units than the AI's
soldier count. At minute 64 the game reported an army of three.
Classic counted zero. The [simulator](../../crates/ee_sim/src/ai/next_game.rs)
uses armed land units and heroes in that decision. Count
`next.view` reports with a positive threat and no soldiers.
Use the same ten minutes from the first changed order in
each comparison. The counts are sampled roughly every 30 seconds.

| Offset | First change with Guards | First ordinary troop payment, control → Guards | Exposed views, control → Guards | Citizen deaths, control → Guards | Gold received, control → Guards |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 63.54 | 68.08 → 63.54 | 6 → 0 of 20 | 15 → 9 | 225 → 460 |
| 5 | 66.62 | 67.59 → 66.62 | 4 → 2 of 19 | 6 → 12 | 810 → 240 |
| 10 | 64.80 | 72.47 → 64.80 | 8 → 0 of 20 | 23 → 2 | 600 → 675 |

Early training reduced exposed samples from 18 to two. On the
five-draw game it cost six more citizens in the window and
Bronze took 9.52 minutes longer. In that roll the original
also bought a Spearman less than a minute after the new rule.
Test whether existing production would already fill the gap.
Do not infer a general win rate from the rescue of this one
deliberately selected town.

[Full games and reserve payments](results/classic_roll_copper_town.csv)
include all five exact replays of the control by unchanged
variants. [Decision windows](results/classic_roll_copper_threats.csv)
contain both sides of each of the seven active comparisons.
`batch_` counts successful orders in the entire affected
update. Gold costs use the change in logged balances at
each accepted Temple order. `troop_ms` covers Slingers,
Spearmen, Macemen, Bowmen and Horsemen. `empty` counts zero
army in general samples. `no_soldiers` and `exposed` count
the AI views. A payment may precede a finished unit by many
seconds.

## Reproduce the comparison

Use the [handoff setup](CLASSIC_SCOUT_HANDOFF.md#reproduce-the-two-comparisons)
through creation of the campaign overlays. Run in the same Bash
session with an empty `shore` directory or reuse the matching
`passage` games. `portofferings` is Temple, `portcastle` is
Guards, and `porttempleguard` combines both.

```bash
campaign_arm channel spears all roll-passage
campaign_arm yield econ all roll-leaving
campaign_arm offerings units all mintgate
campaign_arm castle units all roll-copperguard
campaign_arm templeguard units all mintgate roll-copperguard
for off in 00 01 05 10; do
    cp -R "$scripts/rngchannel$off" "$scripts/rngpassage$off"
    cp "$scripts/rngyield$off/econ.lua" "$scripts/rngpassage$off/"
    for arm in castle offerings templeguard; do
        cp -R "$scripts/rngpassage$off" "$scripts/rngport$arm$off"
        cp "$scripts/rng$arm$off/units.lua" "$scripts/rngport$arm$off/"
    done
done
for off in 00 01 05 10; do
    for arm in passage portcastle portofferings porttempleguard; do
        run_game "$work/shore" "rng$arm$off" 1088 2 9000
    done
done
python3 -I "$p/copper_temple.py" "$work/shore" "$work/portTrace" 1088 \
    --arm passage:econ,spears --arm portcastle:econ,spears,units \
    --arm portofferings:econ,spears,units --arm porttempleguard:econ,spears,units
cmp "$work/portTrace/games.csv" docs/Ai/results/classic_roll_copper_town.csv
cmp "$work/portTrace/decisions.csv" docs/Ai/results/classic_roll_copper_threats.csv
```
