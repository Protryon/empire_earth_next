# What changed on the Game 6 map?

Yellow put substantially more pressure on Blue. Red was still
vulnerable to an attack from either neighbor. The [original
playtest](CLASSIC_GAME_6.md) and a rematch with a computer in
Blue's seat are different games. The rematch tests how the policies
behave from the same start. It cannot predict how often the player
will beat them.

## Keep Blue fixed

Use the original Continental seed 472394349, Medium size and
difficulty, three independent players, Prehistoric start and
Standard - High resources. Give Blue the same eight upgrades as
the player. Use Kingdom of Israel for Red and Babylon for Yellow.
Compare the sorted upgrade lists of all three seats to the original
log (8, 17 and 16) and both AI seats' opening resource scans.
All five matched runs passed these checks.

Blue uses Classic at `be355445a0` in every rematch. Change both
other seats together. The early comparison `oldciv` uses
`a45d2e32fc`, before the shared dispatch changes. The exact
revision in the player's game is unknown. `newciv` uses
`be355445a0` for all seats. The same gameplay is in `095941365e`.

At 75 game minutes, Yellow went from **95 land workers and eight
soldiers in Copper** to **118 workers and 57 soldiers in Bronze**.
Orders against Blue rose from one raid to five raids and a town
attack. Red went from 87 workers and 34 soldiers to 71 and eight,
both in Copper. In the original game the human already had 164
land workers and 73 soldiers by then.

At the last common sample, 186 game minutes, compare the two
opponents separately. The last three rows are experiments. Each
row is a single trajectory. A launch counts a recorded group order
aimed at Blue, regardless of whether the force arrived.

| Yellow | Land workers / army | Raids + town attacks at Blue | Land workers killed on Blue | Own land workers lost |
| --- | ---: | ---: | ---: | ---: |
| Earlier Classic, `oldciv` | 152 / 147 | 7 + 1 | 25 | 161 |
| Control, `newciv` | 159 / 121 | 25 + 4 | 159 | 78 |
| [Reserve approach](CLASSIC_RESERVE_ORDERS.md), `landciv` | 158 / 57 | 20 + 4 | 124 | 83 |
| [Capped returns](CLASSIC_WOODLINE.md), `woodciv` | 151 / 137 | 20 + 9 | 117 | 59 |
| Also check the path through trees, `turnciv` | 140 / 139 | 17 + 14 | 86 | 85 |

| Red | Furthest age | Land workers / army | Land workers lost to Blue / total | Deliveries excluding wood |
| --- | --- | ---: | ---: | ---: |
| Earlier Classic | Bronze | 0 / 0 | 161 / 253 | 55,116 |
| Control | Dark | 0 / 0 | 143 / 206 | 64,293 |
| Reserve approach | Dark | 110 / 32 | 69 / 190 | 75,701 |
| Capped returns | Middle | 97 / 43 | 89 / 160 | 83,272 |
| Check the path | Bronze | 57 / 5 | 191 / 211 | 62,281 |

On the last run Red still had 121 workers and 30 soldiers at 150
minutes. Blue killed another 100 workers in the following 25 minutes.
All three experimental Reds survived. Only the capped return run
reached Middle. A rescue at one forest did little to protect the
town an hour later in the last game.

The [eight samples per player](results/classic_game6_rematch.csv)
also include the original `reference` and two exploratory runs
`before` and `released` with the runner's usual civilization draw
and one fewer upgrade on Blue. Yellow's launches against Blue went
from 11 to 34 in those games, while the number of Blue workers it
killed fell from 80 to 50. An increase in orders alone is weak
evidence of damage. In the table file `land_killed` is a seat's
own on-map civilian combat losses. `lost_blue` is the subset lost
to Blue and `killed_blue` counts Blue's losses to that seat.
Blank fields are unavailable or inapplicable.

## Red's first exposed forest

Red lost 26 workers to Yellow in x=96–103, y=48–55. After the
alarm seven people received 25 accepted individual gather orders
to tree 236. Five of them died. On the full runs the first 5,375
checksum samples match between control and both cutter rules. At
4,580,864 ms both rules sent six cutters home. All six received
a new gather order within 31,806 ms.

| Next 20 game minutes | Red civilian combat deaths | In this forest | Deaths among those six | Their wood / other deliveries |
| --- | ---: | ---: | ---: | ---: |
| Control | 37 | 26 | 3 | 585 / 120 |
| Capped returns | 18 | 0 | 0 | 705 / 0 |
| Check the path | 20 | 0 | 0 | 675 / 0 |

The [saved positions](results/classic_game6_woodline.csv) test
a *later* intervention. From 4,800,371 ms the first changed order
under the capped rule came 368,391 ms later. Across the next
1,600 seconds, 26 deaths in the forest fell to one. Total Red
combat losses among land workers fell from 35 to four. Workers
including boats rose from 84 to 123 and Red delivered 17,493
resources versus 13,810, or 12,378 versus 10,840 excluding wood.
Starting at 5,200,511 ms, `grovesweep` acted 57 ms later. It lost
nobody in the forest over 1,200 seconds. Neither intervention
recreates the escape at 4,580,864 ms.

## Reproduce the comparison

**Population correction.** The historical command below left the
total population at the runner's default of 1,200. The archived
`oldciv` log confirms a limit of 400 and a working AI cap of 360
per player. Both opponents in the original playtest opened at 600
and 540 respectively. The historical comparisons between policies
at 400 remain useful. Use `--lobby 187=1800` to match the playtest
with three players. The [farm comparison](CLASSIC_FARM_TRANSITION.md#blue-in-the-players-seat)
reports the two settings separately. For new rematches verify the
logged settings before comparing towns.

```sh
python3 -IB tools/classic_ai/town_economy.py --reference "$HOME/game-6.log" --through 150 path/to/rematch/game.log
```

Use the [PGO build and Classic overlays](CLASSIC_INLAND_WOOD.md)
with `EE_AI_EXP=deposits,spending`. Prepare a restricted
`classic_alt` copy for Blue with `pair.prepare` as in
[local_duel.py](../../tools/classic_ai/local_duel.py). Both other
players use the same `classic_lua` scripts. In a private data stage
this seed normally selects Assyrian Empire and Carthage. Replace
those two directory entries with copies of the Kingdom of Israel
and Babylon civ files, respectively. Use new files and rename into
place because the stage can share hard links with the source.
For Blue add `infantry_ranged.attack` to the six spear bonuses
and Expansionism in [the local preset](../../tools/classic_ai/pilots/expansion_spears.civ).

```sh
EE_AI_SCRIPTS="$scripts" "$exe" --data "$stage" --config "$stage/config.yaml" \
  --seed 472394349 --ai 2 --map-size Medium --map-type Continental \
  --difficulty Medium --lobby '181=Standard - High' --pt-rate 44 \
  --cheats none --personality balanced --engine classic_lua \
  --local-ai classic_alt --local-civ "$blue" --game-seconds 11200 \
  --sample-seconds 30 --ai-trace --trace "$out/trace" \
  --game-log "$out/game.log" --checksum-trace "$out/ticks" \
  --report "$out/report.json"
```

Use the runner's stage arguments and script environment. Compare
the first 11,160 game seconds using `local_duel.timeline` and
[game_log.py](../../tools/game_log.py). The `landciv` variation
is `postland`, the other two are `grovebudget` and `groveturn`.
The unchanged continuations from 4,800,371 and 5,200,511 ms matched
7,620 and 1,520 samples. A separate save at 4,652,456 ms with
two active crew orders (six and five workers) matched all 1,202
remaining samples after reload with the usual input-count
normalization. The uninterrupted checkpoint run matched all
6,661 samples of the corresponding capped-return run.

## Blue at 90 minutes after the dispatch changes

Earlier Bronze and a larger army did not mean Blue had caught up
economically. This is one new run from the Game 6 start. All three
players used `87313df88f` on the PGO simulator from
[the previous release panel](CLASSIC_RELEASE_COVERAGE.md). Only
Blue had the two restrictions above. The three starting stocks,
sets of eight, 17 and 16 upgrades, and both opponents' opening
resource scans matched the playtest. The opponents play differently
from the original game. The rematch does not hold incoming raids
or the results of combat constant.

| Blue | Playtest | Classic |
| --- | ---: | ---: |
| Reached Stone | 18m12s | 19m40s |
| Reached Copper | 44m02s | 43m40s |
| Reached Bronze | 73m52s | 65m01s |
| Ordered Hardened Chisel | 74m08s | 81m26s |
| Ordered Metal Working | 74m09s | 88m30s |

Each entry compares the playtest with Classic. Land excludes
fishing boats. The losses include all worker removals, including
boats. The last two columns sum positive stock credits through
that sample.

| Minute | Land | Army | Worker losses | Gold | Iron |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 45 | 82 → 86 | 16 → 26 | 0 → 4 | 1,900 → 1,583 | 2,717 → 1,812 |
| 60 | 128 → 112 | 31 → 15 | 1 → 21 | 3,971 → 3,755 | 5,643 → 3,313 |
| 75 | 164 → 152 | 73 → 47 | 1 → 24 | 6,270 → 6,155 | 9,063 → 6,220 |
| 90 | 179 → 150 | 91 → 119 | 1 → 34 | 9,443 → 8,631 | 13,053 → 9,754 |

All 34 Classic losses were land workers killed by opponents.
The worker count at minute 90 was 188 → 160 including boats.
Adding back the losses gives 189 → 194. Keeping workers alive is the priority in this run. Between minutes 30 and 60 the human
had 23.2 iron miners on average, Classic 15.4. By minutes 75–90
both averaged about 30. The two sides then earned 3,990 and 3,534
iron respectively. Half-minute job counts include travel. The
later upgrades and the disruptions to mining both merit attention.

Classic received 18,385 metal from 976 deliveries including 3,752
in bonuses. Of these deliveries 938 already received the full
four extra units. Even an extra four on each remaining delivery
would cover only 152 of the 4,111 gap. The playtest has no
per-worker deposit trace for Blue. Every half-minute metal credit
was a multiple of the boosted load of 19.

One exposed stone deposit at (89,80) drew three waves of six
workers at about 47, 58 and 86 minutes. Match accepted individual
gather orders to the worker's next individual order or the end
of the run. None of the 18 delivered stone in that interval.
Six from the first wave and six from the third died within three
minutes of dispatch. One of the last six switched to gold shortly
before dying. Stone stock at the last dispatches was 371–390.
A short route warning after the earlier attack left the same
distant job eligible for a full crew much later.

### Distinguishing food collection from queue refunds

At 30 seconds Blue had asked for 25 citizens costing 50 food
each. Stock fell by 550. The game recorded the other 700 as
positive credits. Through 150 seconds the log had counted 1,150
food before the first delivery. Subtracting just those credits
reduces the apparent 15-minute lead from 2,560 versus 1,275
to 1,410 versus 1,275. Later credits can still contain refunds.

For future playtests, [the game log](../../crates/ee_game/src/game_log.rs)
adds `collected_total` to the half-minute sample. It reads the
player's running resource statistics in food, wood, stone, gold,
iron order. Subtract the earlier sample from the later one in the
same uninterrupted game to measure collection. The series includes drop-off bonuses
and automated farm food. Other changes to stock, including direct
automatic mine credits that bypass the statistics, can differ.
Keep `got` for positive stock credits during the sample interval.
Neither measure subtracts spending. Older logs lack the new field.

The [town report](../../tools/classic_ai/town_economy.py) preserves
both series. The five `*_credits` columns sum positive changes to
stock, including refunds. The five `*_collected` columns and
`total_collected` use the running statistics at the census.
Individual boat and store activity still comes from deposit traces.

With `--opponent`, `used` estimates how much production has left the
stockpile. It subtracts each resource's positive growth since the first
census from total collection. It is an estimate of productive use and
can differ from gross payments. A town might spend its starting stock,
cancel orders, or receive resources from other sources. The former
calculation on positive credits remains in `credits_less_growth`.
For logs without `collected_total`, collection and `used` stay blank.
See the [updated first-granary comparison](CLASSIC_FIRST_GRANARY.md#restricted-blue-and-the-defense-problem).
