# Classic’s fast Stone spear opening

Classic opens Prehistoric land games with early Spearmen, fishing and small raids on workers. Spearman discounts and Expansionism are optional. Expansionism buys direct Town Centers and their mining bonus. Ordinary settlements earn upgrades through garrisoning.

## When Classic selects it

Select **Classic (Lua)** for the computer in a fresh Prehistoric land game. [The opening module](../data/ai/classic_lua/spears.lua) checks for Spearmen in the technology tree and the production queue pays the actual price. A standard Spearman costs 30 food and 30 iron. Both the [spears-only](../tools/classic_ai/pilots/spears.civ) and [Expansionism](../tools/classic_ai/pilots/expansion_spears.civ) comparison presets buy all six spear bonuses and pay 24 of each.

The game must start in Prehistoric with a Capitol, allow Stone and use the demand-based worker split. Balanced, tall, wide and aggressive personalities all use this split. The legacy parity personality, deathmatch, islands, planets, nomad starts and later starts keep their normal plans. The choice occurs once when the player starts. Loading a game already in progress preserves its decisions.

All Classic players can now build a Town Center at a resource or a nomad starting site when their civilization replaces the Settlement with a buildable Town Center. The ordinary Settlement remains the first choice when available.

## Decisions in play

1. **Open on food.** Scout near home for berries and a safe iron mine. Place storage flush with the edge of the patch when possible. Keep the first seven gatherers on food, then add up to six woodcutters and four miners. At 30 gatherers the target split is 20 food, six wood and four iron. A nearby animal that fights back needs a crew of six and a drop site. Keep the first tower and barracks in the plan, postponing them until ten and twelve workers respectively.
2. **Save for Stone.** Start protecting the epoch budget from citizen purchases at 30 workers. Start at 20 when the food crews are small and wood has reached 400. When upgrading a Settlement requires five actual citizens, wait until Stone unless this is the only potential town.
3. **Train and fish together.** Request at least three Spearmen on reaching Stone. Convert outstanding Clubman requests for the standing army, preserving named group requests and units already in training. For up to five minutes, protect wood for the dock and boats. Aim for up to nine early boats in batches of three when fish are available. Prefer the nearest patch with room, excluding fish within ten tiles of a known armed enemy ship. The ordinary fleet controller can add more boats.
4. **Raid a worksite.** In Stone, if the pool has arrived with at least ten soldiers and the town has no reported threat, dispatch seven to a remembered, reachable worksite away from known towers. Keep at least three in the pool. The small party needs an actual worksite for dispatch. The larger regular raids keep their usual targets and thresholds.
5. **Grow into Bronze.** Use the regular worker split from Stone onward and let citizen production grow to 75 workers before protecting the Copper budget from it. When the Bronze advance needs more qualifying development and a University is available, give the building up to three minutes of priority on wood and stone. Threats suspend that reserve. Ordinary purchasing, placement and epoch rules still apply.

The log records the opening with `opening.spears`, followed as applicable by `home.scout`, `home.hunt`, `stone.spears`, `spear.party` and `bronze.university`. A request can wait for resources or a building. Check accepted train orders and subsequent population samples separately.

## Playtest comparison

The player used Expansionism and all six melee spear bonuses on Small Continental, seed 256558855, against Classic playing Byzantine Rome. The player supplied the purchases because the original log predates purchase tracing. The same map, starting resources, player slots and opponent give the AI a comparable start. The opponent responds to different decisions in each run. The AI receives no recorded player commands.

These results use revision `af93ac8760`, where only the discounted local seat ran the opening. This kept Byzantine Rome on its prior plan. In the current default both sides can use the opening, so new duels can diverge immediately.

Player limits give slot one normal fog and require all garrisoned citizens to be present. Standard Classic sees through fog and can fill the remaining garrison after sending a citizen. Both use the same opening. Times are game minutes and seconds, rounded to the nearest second.

| Local seat | Expansionism | Stone | First small raid | Copper | Bronze |
|---|---|---:|---:|---:|---:|
| Recorded player | Yes | 22:22 | 28:04 | 49:13 | 70:21 |
| Classic, player limits | Yes | 20:44 | 29:50 | 46:08 | 72:54 |
| Classic, player limits | No | 21:37 | 29:20 | 51:21 | 74:33 |
| Classic, standard | Yes | 21:37 | 26:51 | 51:48 | 72:41 |
| Classic, standard | No | 22:53 | 32:45 | 56:17 | 74:50 |

All four AI runs ordered a Spearman at the Stone transition, three within 16 seconds and a fishing boat within 77 seconds. The first raid column records dispatch. It says nothing about arrival or casualties.

Each row compares the last complete interval common to that AI run and the recorded playtest. The first number in each pair belongs to Classic. Income sums credited resources. Economy adds unspent stock to surviving asset value.

| Local rules | Expansionism | Through | Income, AI / player | Economy, AI / player |
|---|---|---:|---:|---:|
| Player limits | Yes | 81:00 | 47,631 / 41,666 | 34,046 / 28,350 |
| Player limits | No | 88:30 | 49,566 / 48,874 | 35,522 / 35,112 |
| Standard | Yes | 88:30 | 58,073 / 48,874 | 35,262 / 35,112 |
| Standard | No | 80:00 | 44,815 / 40,741 | 30,146 / 27,041 |

With the two standard configurations Classic won at 101:01 with Expansionism and 80:15 without it. With player limits it won at 81:13 with Expansionism. Without the perk it reached the 150-minute cap with both players alive. These are four runs on one map. Use the separate paired comparisons for results against earlier Classic across maps.

The closest result came with player limits and ordinary settlements. At minute 60 that run had gathered 20,537 against 22,378. By 88:30 it had caught up by employing more gatherers. It averaged 90.5 to the player's 69.1, at 6.19 versus 7.99 resources per gatherer-minute. It collected 17,499 wood against 9,960 and 6,045 iron against 9,976. Its army strength was 102,686 against 378,335. The player's lead on Bronze timing, resource balance and efficiency remains important.

Direct Town Centers make a substantial difference to mine returns. Across the first 80 minutes under player limits, 647 of 670 gold and iron deliveries earned a bonus with Expansionism, compared with 6 of 526 without it. Those bonuses added 2,588 and 24 resources respectively. The [drop-off fixture](CLASSIC_LOCAL_DUEL.md#isolate-the-berry-drop-off) measures a separate effect on walking time at berries.

## Reproducing the comparison

Follow the [local duel setup](CLASSIC_LOCAL_DUEL.md) for the simulator, data and metric definitions. Each game starts in Prehistoric. A Copper save would skip the changes being tested. Use revision `af93ac8760` for the historical results above, or the current checkout for a new comparison against the updated opponent. Use the same local civilization in both arms.

```sh
export EE_AI_EXP=deposits,spending
out=build/sim/spear-comparison
mkdir -p "$out/control"
git archive e2c7735951 data/ai/classic_lua | tar -x -C "$out/control"
for civ in spears expansion_spears
do
  python3 -I tools/classic_ai/local_bank.py "$out/$civ" \
    --seeds $(seq 160 175) --seconds 9000 --jobs 3 \
    --control "$out/control/data/ai/classic_lua" \
    --civ "tools/classic_ai/pilots/$civ.civ"
  for seconds in 1800 2700 4200 5310
  do
    python3 -I tools/classic_ai/local_bank.py "$out/$civ" \
      --seeds $(seq 160 175) --report-only --at-seconds "$seconds"
  done
done
```

For one playtest map run these four separate duels. The opponent was Byzantine Rome. There is no need for a private playtest log to run the simulations.

```sh
export EE_AI_EXP=deposits,spending
for civ in spears expansion_spears
do
  for limits in classic player
  do
    set --
    if test "$limits" = player
    then
      set -- --local-player-limits
    fi
    python3 -I tools/classic_ai/local_duel.py "build/sim/local-$civ-$limits" \
      --seed 256558855 --opponent-civ "Byzantine Rome" --seconds 9000 \
      --civ "tools/classic_ai/pilots/$civ.civ" "$@"
  done
done
```

Use `lua tools/classic_ai/pilots/spear_tests.lua` to check the opening with Lua 5.4 or newer. Run `python3 -I -m unittest discover -s tools/classic_ai -p '*_tests.py'` for the reporting and match setup checks.
