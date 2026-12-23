# Getting out of Stone under pressure

Some of the largest differences in the roll campaign happened
before Classic could make a single extra draw. In one game a
town kept paying for troops with the iron it needed for Copper.
In another it stopped training while troops were desperately
needed. We tested the two decisions separately.

These are [selected openings](CLASSIC_ROLL_DEVELOPMENT.md#comparing-the-stone-decisions).
Each starts in Prehistoric on Low Continental with hospital
Classic `ccd7dcb191` on both sides, simulator `21cd0102dd` and
random civilizations. Each new policy acts in Stone. Its first
Copper callback can occur at a different time and get different
random values from the control. We checked the initial orders
and ticks up to the decision, then verified a common opening
and random sequence across offsets **within** the changed policy.
An unchanged Stone loss is one observation. There are no Copper
rolls to vary on it.

## When the iron crew disappears

On 1219 P2 the AI asked for Copper at minute 32.3. A passive
[price check](../../tools/classic_ai/pilots/recovery/roll-price.patch)
matched every original tick and event. Across 4,734 checks,
the option was available but cost 1,584 food, 844 gold and
844 iron. The highest iron stock at any check was 490. After
requesting the age Classic paid for 36 Spearmen and a War Raft.
It lost in Stone at minute 113.2.

All three pilots intervened at minute 41.3. They defer purchases
while Classic is reserving the full advance price, short of iron
and has no iron workers. Fishing boats remain eligible.

* [Skiff](../../tools/classic_ai/pilots/recovery/roll-skiff.patch)
  delays the War Raft.
* [Steady](../../tools/classic_ai/pilots/recovery/roll-steady.patch)
  delays Spearmen when at least eight army units remain and
  the army outweighs the visible threat. There were 19 army
  units at the first decision.
* [Both](../../tools/classic_ai/pilots/recovery/roll-both.patch)
  applies both restrictions.

The [four offsets](results/classic_roll_stone_iron.csv) are
0, 1, 5 and 10. Training counts start at the request and end
on payment, or at game end for the original. Later comparisons
use the last common sample at minute 111. Troops and deposits
are averages across the four rolls for each pilot.

| Policy | Spears / rafts paid | Copper paid / reached (min) | Citizen deaths | Workers left | Soldiers left | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 36 / 1 | Missed | 128 | 2 | 0 | 30,300 |
| Skiff | 4 / 0 | 55.0 / 56.1 | 74–211 | 41 | 7.5 | 39,858 |
| Steady | 4 / 1 | 63.5 / 64.6 | 118–179 | 22 | 2.8 | 32,870 |
| Both | 0 / 0 | 52.3 / 53.3 | 90–125 | 67.5 | 7.3 | 44,040 |

All three policies got to Copper. **All twelve continuations
lost**, including two previously unresolved runs followed to
151.7 and 150.9 minutes. Only Skiff at ten extra draws reached
Bronze. Both improved the average relative balance at minute
111 from −61,274 to −33,123, even as military exchange fell
from +7,440 to −591. The economic recovery and continued
military weakness are separate results.

On [five other historical cases](results/classic_roll_stone_history.csv)
none of the 15 trials changed anything. We verified their
replays. Map 264 P1 still lost in Stone. The other four reached
Bronze regardless. We are looking at gold purchases separately.

## When the town runs out of defenders

The [current relief order](CLASSIC_DEFENDER_INCOME.md) starts
in Copper. [Aid](../../tools/classic_ai/pilots/recovery/roll-aid.patch)
makes it available in the standard Stone land opening. With fewer
than eight troops and an enemy stronger than the army, the town
can train one requested defender at an idle producer after
ordinary purchases. It must have no other military unit in
training and must be over three income periods short on a
resource. Keep food for two citizens. Require enough recent
production to refill any reserve it spends within one income
period and at least twice the unit price on that resource.

[Watchman](../../tools/classic_ai/pilots/recovery/roll-watchman.patch)
relaxes the refill time in Stone below four troops. The
twice-the-price check still applies. We verified each successful
order against the unit, player, time and remaining resources
on the training receipt. Each row compares the same ten game
minutes from the first payment. The last column counts all
emergency orders in Stone, including those after the window.

| Opening | Policy | First payment (min) | Citizen combat deaths | Food delivered | Orders |
| --- | --- | ---: | ---: | ---: | ---: |
| [1135 P1](results/classic_roll_stone_1135.csv), scout handoff | Watchman | 49.7 | 16 → 14 | 1,066 → 1,331 | 4 |
| [1217 P2](results/classic_roll_stone_1217.csv) | Watchman | 43.0 | 13 → 11 | 2,200 → 2,270 | 2 |
| [1219 P2](results/classic_roll_stone_1219.csv) | Watchman | 75.5 | 4 → 7 | 580 → 620 | 1 |
| [1220 P2](results/classic_roll_stone_1220.csv) | Watchman | 43.1 | 37 → 46 | 1,740 → 1,610 | 28 |
| 1220 P2 | Aid | 45.8 | 42 → 28 | 1,605 → 1,675 | 1 |

Aid exactly repeated the first three controls. We played each
new Copper position on all four offsets. For these the first
intervention and the short window were identical across rolls.
The other games ended before Copper.

* On 1217, with three soldiers left, the town used 30 iron
  against income of 60 to start a Spearman. It eventually
  bought one more emergency unit. The original had two workers
  left at minute 120.5 and lost at 120.8. The changed openings
  had 144–176 workers at the shared sample, reached Copper
  at 60 and Bronze at 80.9–83.5. All four survived to 300
  minutes. The town had 134–165 workers against 43–115 at
  that point. None of those extensions established a win.
* On 1135 the first payment was a 30-food Clubman with no army
  left. Copper arrived at minute 64 and two rolls reached Bronze.
  All four lost, the last at 154.3.
* On 1219 the extra Spearman was too late. On 1220 the earlier
  purchase became a string of orders as successive units died.
  Watchman kept the town alive to 131.4 minutes against 91.3
  for the original and 119.6 for Aid. Both lost in Stone.

The strongest rescue still comes from one map. Test for a
limited opportunity to rebuild the guard without repeatedly
funding a losing fight. We have kept these changes in the
pilots while checking other openings.

## Reproduce these games

Continue the [first fresh screen](CLASSIC_ROLL_SCREEN.md) and
[scout handoff](CLASSIC_SCOUT_HANDOFF.md) recipes. Keep their
games and the `campaign_arm` and `run_game` Bash
functions. In the script below the `roster` controls include
a verified passive print. The `draft` control includes the
handoff itself. The opponent is the unchanged hospital player.

```bash
campaign_arm invoice research all roll-price
for arm in skiff steady both; do campaign_arm "$arm" units all "roll-$arm"; done
campaign_arm aid units all roll-aid
campaign_arm watchman units all roll-aid roll-watchman
for off in 00 01 05 10; do
    for arm in aid watchman; do
        cp -R "$scripts/rng$arm$off" "$scripts/rngteam$arm$off"
        cp "$scripts/rngdraft$off/explore.lua" "$scripts/rngteam$arm$off/"
    done
done
run_game "$work/price" rnginvoice00 1219 2 9000
for arm in skiff steady both; do
    for off in 00 01 05 10; do run_game "$work/price" "rng$arm$off" 1219 2 9000; done
done
for n in 264 266 268 284 507; do
    seat=1
    if ((n == 507)); then seat=2; fi
    for arm in home skiff steady both; do
        run_game "$work/early" "rng${arm}00" "$n" "$seat" 9000
    done
done
advance() {
    python3 -I "$p/copper_openings.py" "$@" --trial skiff --trial steady --trial both
}
advance "$work/early" "$work/early" 264 266 268 284 507 >"$work/stone_history.csv"
iron() {
    advance "$work/price" "$screen" 1219 --price --stalled --offsets 0 1 5 10 "$@"
}
extend_games() {
    local path=$1 n seat off arm
    while read -r n seat off arm; do
        run_game "$path" "rng$arm$(printf '%02d' "$off")" "$n" "$seat" 18000
    done
}
iron --plan >"$work/price.plan"
extend_games "$work/price_long" <"$work/price.plan"
iron --longer "$work/price_long" >"$work/stone_iron.csv"
for n in 1135 1217 1219 1220; do
    args=()
    prefix=
    seat=2
    offsets=(0)
    if ((n == 1135)); then
        prefix=team
        seat=1
        args+=(--draft)
    fi
    if ((n == 1135 || n == 1217)); then offsets=(0 1 5 10); fi
    run_game "$work/aid" "rng${prefix}aid00" "$n" "$seat" 9000
    for off in "${offsets[@]}"; do
        run_game "$work/aid" "rng${prefix}watchman$(printf '%02d' "$off")" "$n" "$seat" 9000
    done
    relief() {
        python3 -I "$p/copper_relief.py" "$work/aid" "$work/dogs" "$n" "${args[@]}" \
            --offsets "${offsets[@]}" "$@"
    }
    relief --plan >"$work/aid.plan"
    extend_games "$work/aid_long" <"$work/aid.plan"
    relief --longer "$work/aid_long" >"$work/stone_$n.csv"
done
for table in iron history 1135 1217 1219 1220; do
    cmp "$work/stone_$table.csv" "docs/Ai/results/classic_roll_stone_$table.csv"
done
```
