# Classic’s fast Stone spear opening

Classic opens Prehistoric land games with early Spearmen, fishing and small raids on workers. Spearman discounts and Expansionism are optional. Expansionism buys direct Town Centers and their mining bonus. Ordinary settlements earn upgrades through garrisoning.

## When Classic selects it

Select **Classic** for the computer in a fresh Prehistoric land game. [The opening module](../../data/ai/classic_lua/spears.lua) checks for Spearmen in the technology tree and the production queue pays the actual price. A standard Spearman costs 30 food and 30 iron. Both the [spears-only](../../tools/classic_ai/pilots/spears.civ) and [Expansionism](../../tools/classic_ai/pilots/expansion_spears.civ) comparison presets buy all six spear bonuses and pay 24 of each.

The game must start in Prehistoric with a Capitol, allow Stone and use the demand-based worker split. Balanced, tall, wide and aggressive personalities all use this split. The legacy parity personality, deathmatch, islands, planets, nomad starts and later starts keep their normal plans. The choice occurs once when the player starts. Loading a game already in progress preserves its decisions.

All Classic players can now build a Town Center at a resource or a nomad starting site when their civilization replaces the Settlement with a buildable Town Center. The ordinary Settlement remains the first choice when available.

## Decisions in play

The [home economy and defense update](CLASSIC_HOME_DEFENSE.md) gives long
exploration orders to a Canine Scout. The opening can still send a citizen
up to 12 tiles from town to check a local patch. A crew of three iron miners
can now justify storage at the mine even inside the ordinary drop-off radius.
Look for `scout.train`, `scout.dog` and `settlement.order resource=iron` in the log.

During a long food shortage while saving for Stone, the
[opening crew](CLASSIC_OPENING_CREW.md) can borrow four cutters
once the town has at least 27 gatherers and the wood for a dock
and three boats. At 30 gatherers this makes the temporary target
24 food, two wood and four iron.

1. **Open on food.** Scout near home for berries and a safe iron mine. Place storage flush with the edge of the patch when possible. Keep the first seven gatherers on food, then add up to six woodcutters and four miners. At 30 gatherers the target split is 20 food, six wood and four iron. A nearby animal that fights back needs a crew of six and a drop site. Keep the first tower and barracks in the plan, postponing them until ten and twelve workers respectively.
2. **Save for Stone.** Start protecting the epoch budget from citizen purchases at 30 workers. Start at 20 when the food crews are small and wood has reached 400. When upgrading a Settlement requires five actual citizens, wait until Stone unless this is the only potential town.
3. **Train and fish together.** Request at least three Spearmen on reaching Stone. Convert outstanding Clubman requests for the standing army, preserving named group requests and units already in training. For up to five minutes, protect wood for the dock and boats. Aim for up to nine early boats in batches of three when fish are available. Prefer the nearest patch with room, excluding fish within ten tiles of a known armed enemy ship. The ordinary fleet controller can add more boats.
4. **Raid a worksite.** In Stone, if the pool has arrived with at least ten soldiers and the town has no reported threat, dispatch seven to a remembered, reachable worksite away from known towers. Keep at least three in the pool. The small party needs an actual worksite for dispatch. The larger regular raids keep their usual targets and thresholds.
5. **Grow into Bronze.** Use the regular worker split from Stone onward and let citizen production grow to 75 workers before protecting the Copper budget from it. When the Bronze advance needs more qualifying development and a University is available, give the building [up to five minutes](CLASSIC_BRONZE_MATERIALS.md) of priority on wood and stone. Threats suspend that reserve. Ordinary purchasing, placement and epoch rules still apply.

The log records the opening with `opening.spears`, followed as applicable by `home.scout`, `home.hunt`, `stone.spears`, `spear.party` and `bronze.university`. A request can wait for resources or a building. Check accepted train orders and subsequent population samples separately.

## Full-price comparisons

The [four-map screen](results/classic_opening_regular_pilot.positions.csv) used both seats’ ordinary premade civilization draws. None of the eight seats had Expansionism or a Spearman discount. Both games on each seed faced the same new Classic opponent. Slot one played the old Classic opening in the control and the new default in the candidate. Both seats used standard Classic permissions.

All four candidates ordered a Spearman within 16 seconds of reaching Stone and a fishing boat within 82 seconds. Three dispatched the small raid. Every candidate gathered more and lost fewer workers than its control. Surviving economy was higher on two of the four maps.

| Through minute 75 | Previous Classic | Fast Stone |
|---|---:|---:|
| Median Stone time in minutes | 33.4 | 21.8 |
| Median Copper time in minutes | 57.8 | 50.6 |
| Games reaching Bronze | 0 | 2 |
| Income | 105,402 | 131,062 |
| Surviving economy | 78,983 | 91,867 |
| Land citizens lost | 83 | 34 |
| Fishing boats lost | 14 | 0 |
| Military units lost | 139 | 203 |
| Enemy workers lost | 114 | 71 |
| Military exchange | +1,780 | −2,950 |
| Income advantage after unit losses | −21,578 | +6,770 |

All eight games ran to the time limit. Three test maps came from earlier comparisons. Use this result to judge the opening and its costs. It gives no win rate. On the playtest seed both players drew Byzantine Rome. The new local AI reached Stone at 20:11, Copper at 50:48 and Bronze at 73:38. It lost six land workers and no boats, but only 30 opposing workers died compared with 95 in the control. That one map accounts for the overall decline in enemy worker losses.

### Sixteen fresh maps with ordinary civilizations

The [full-price verification](results/classic_opening_regular.positions.csv) uses seeds 176 through 191 and a 150-minute cap. Both seats drew premade civilizations. None of the 32 draws had Expansionism or a Spearman discount. The opponent ran the new opening in both games on each map. Totals use the last shared 30-second sample in each pair. Outcomes and epoch milestones use each game’s own clock.

| Local seat | Previous Classic | Fast Stone |
|---|---:|---:|
| Wins / losses / timed out | 3 / 4 / 9 | 3 / 0 / 13 |
| Stone by 30 minutes | 5 | 16 |
| Copper by 70 minutes | 10 | 14 |
| Bronze by 90 minutes | 4 | 10 |
| Ever reached Bronze | 8 | 14 |
| Income | 1,047,004 | 1,547,191 |
| Surviving economy | 582,189 | 967,544 |
| Land citizens lost | 1,555 | 1,531 |
| Fishing boats lost | 384 | 155 |
| Military units lost | 2,255 | 2,311 |
| Enemy workers lost | 1,566 | 1,893 |
| Military exchange | −270 | −27,230 |
| Income advantage after unit losses | −561,738 | +166,839 |

Income rose on 13 maps and by 47.8% in aggregate. Boat survival explains 229 of the 253 fewer worker losses. The military exchange got worse on 12 maps. The same number of wins and many timeouts leave the effect on finishing games open.

The [Stone replacement experiment](results/classic_replacement_trial.positions.csv) used the new opening as its control. It allowed paid replacement Spearmen during the Copper reserve up to seven living and queued soldiers combined. Nine pairs played identically. Land combat deaths fell from 1,565 to 1,424 but boat losses rose by 142 and military losses rose by 134. Bronze was reached in 13 games instead of 14. Results moved from three wins, zero losses and 13 timeouts to four wins, one loss and 11 timeouts. The [experimental patch](../../tools/classic_ai/pilots/stone_replacements.patch) remains outside the default strategy. Each experiment has its own shared time horizon per seed.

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

## Fixed civilizations on 16 maps

Each comparison used the same 16 seeds, 160 through 175, with a 150-minute game limit. Slot one used the old scripts from `e2c7735951` or the opening from `af93ac8760`. The opposing Classic used `af93ac8760` in both games on each seed. None of the opponents drew the discount, so they kept the old opening at that revision. Both slots used standard Classic permissions.

| Local civilization and opening | Wins | Losses | Time limits | Stone by 30 min | Copper by 70 min | Bronze by 90 min | Bronze by end |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Six spear bonuses](results/classic_spears.positions.csv), previous | 5 | 5 | 6 | 3 | 11 | 7 | 8 |
| Six spear bonuses, fast Stone | 2 | 1 | 13 | 15 | 14 | 8 | 13 |
| [Also Expansionism](results/classic_expansion_spears.positions.csv), previous | 1 | 10 | 5 | 0 | 5 | 0 | 4 |
| Also Expansionism, fast Stone | 4 | 3 | 9 | 16 | 14 | 10 | 12 |

The following totals are changes from the previous scripts. On each map, stop counting at the earlier game's last complete 30-second sample or the stated limit, whichever comes first. This keeps both arms at equal exposure even when one game ends early. Age and outcome counts above use each whole game.

| Local option and window | Income | Surviving economy | Workers lost | Military lost | Enemy workers lost | Military exchange | Net advantage |
|---|---:|---:|---:|---:|---:|---:|---:|
| Ordinary settlements, through 88:30 | +69,641 | +45,862 | −49 | +109 | −8 | +17,285 | +75,317 |
| Ordinary settlements, shared end | +34,022 | −21,334 | +224 | +218 | −132 | +36,610 | −58,401 |
| Expansionism, through 88:30 | +212,601 | +107,306 | −443 | +482 | +494 | −26,675 | +292,319 |
| Expansionism, shared end | +427,763 | +227,375 | −635 | +645 | +1,446 | −45,660 | +700,971 |

With ordinary settlements the median Stone time fell from 33.7 minutes among 14 arrivals to 24.2 minutes among all 16. The opening lost fewer games and won fewer inside the limit. The median change in surviving economy at the shared end was +4,013, with gains on 11 maps. Seed 167 alone contributed 213 of the 273 additional worker losses after 88:30 and a late swing of −66,817 in surviving economy. This is a priority for defense tests. Keep the economic lead, the fighting force and the outcome as separate checks.

The Expansionism comparison includes a production fix. Across all 16 control games Classic never started construction of a direct Town Center. It started 147 in the new games, at least one on every map. That difference prevents attributing the whole gain to Spearmen or faster epoch timing.

Worker totals include fishing boats and off-map removals. The per-map files separate these from land combat deaths. Military exchange uses listed replacement prices even when a player receives discounts. Net advantage compares income remaining after military, support and worker losses on both sides. See [measurement details](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps).

## Reproducing the comparisons

Follow the [local duel setup](CLASSIC_LOCAL_DUEL.md) for the simulator, data and metric definitions. Each game starts in Prehistoric. A Copper save would skip the changes being tested. Use the same local civilization in both arms.

For the regular civilization draw, use revision `a0f87fd6cc` for both the simulator and scripts. Allow the simulation to select the opponent as well.

```sh
export EE_AI_EXP=deposits,spending
out=build/sim/regular-comparison
mkdir -p "$out/control"
git archive e2c7735951 data/ai/classic_lua | tar -x -C "$out/control"
python3 -I tools/classic_ai/local_bank.py "$out/pilot" \
  --seeds 256558855 167 163 172 --seconds 4500 --jobs 2 \
  --random-civ --control "$out/control/data/ai/classic_lua"
```

To repeat the 16-map verification, use the simulator and scripts at `9e96967021` and the same control archive and environment as the pilot. Keep a copy of the experimental patch from this checkout.

```sh
python3 -I tools/classic_ai/local_bank.py "$out/regular" \
  --seeds $(seq 176 191) --seconds 9000 --jobs 3 \
  --random-civ --control "$out/control/data/ai/classic_lua"
mkdir -p "$out/replacements"
cp -r data/ai/classic_lua "$out/replacements/"
git apply --directory="$out/replacements" tools/classic_ai/pilots/stone_replacements.patch
python3 -I tools/classic_ai/local_bank.py "$out/replacement-trial" \
  --seeds $(seq 176 191) --seconds 9000 --jobs 3 --random-civ \
  --candidate "$out/replacements/classic_lua" --reuse "$out/regular"
```

For the fixed local civilization comparisons and the original playtest setup, run at `af93ac8760`. To recover the extra civilization columns, regenerate the stored reports with the reporting tools at `a0f87fd6cc` using `--report-only`. A current checkout will give the opponent the new opening as well.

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
