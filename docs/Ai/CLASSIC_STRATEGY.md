# Winning from an advantage

Classic often controls a large army while its attack groups, raiders and town assaults pursue separate objectives. This campaign asks when to commit troops, which target keeps the enemy in the game, and how to handle a threatened economy at home. All changes to launch decisions start as test overlays. Keep the stock opponent and replay both seats.

## The opening and the finish

Use Hard, Small Continental, standard high resources, Classic vs Classic, no cheat sets. Classic has its normal catalogue permissions including `sees_all`. A permissions change would be a separate experiment. Play from Prehistoric, store first Copper and verify the unchanged continuation. Use [short trials](CLASSIC_SCREEN.md) from that checkpoint, first Bronze or the tick immediately before a selected game minute. Preserve a separate set of unused openings for final verification.

The [lead audit](../../tools/classic_ai/conversion.py) uses **both players' reports**. Keep this analysis offline. Call a player the leader only if they have more citizens, more than twice the strength and more than 1.5 times the economy at every one of 11 minute samples ending at the decision time. Economy is player value plus the five stocks. These exploratory cutoffs identify cases to investigate. They cannot establish reachability, army composition or the chance of winning.

The report's citizen count includes fishing boats. The accompanying AI view gives land workers and fishing boats separately. Its timestamp can precede a sample or game end by up to 32 seconds. An apparent discrepancy near a defeat can be a real death between the view and the final report.

The [victory check](../../crates/ee_sim/src/units/players/game_over.rs) uses the vital count and the default `defeat_without_recovery` rule in random maps. A living vital non-building unit can keep a player in the game, except a fishing boat. A completed town center or capitol can keep the economy alive if the player can pay to train a citizen. A tower alone will not do it. Use the simulator's declared winner. Treat the time cap as unresolved.

### Historical cases

On the two earlier 16-game controls from [the overnight trials](CLASSIC_OVERNIGHT.md), three games ended by minute 120. Of the remaining 29, 16 met the sustained lead test. Five leaders won and eleven reached minute 150. The other thirteen games also reached the cap. Three of the eleven stalled leaders faced only one remaining citizen or army unit at the end. The other eight faced at least 27 citizens under the report definition.

Every one of the 16 leaders opened at least one planned land attack in the final interval. Three of five winners and four of eleven stalled leaders launched a dedicated town assault. The stalled leaders launched 20 assaults, of which one player on seed 35 launched 17. All 17 reached the group's `nowhere` exit and 12 stopped within ten game seconds. That exit means the group reached its destination and found no acceptable next place. It can coexist with useful fighting. Count ordinary attack plans, raids, and dedicated pushes separately.

The 32 historical games gave 50 of 64 players Bronze, 42 Dark, 31 Middle Ages, 18 Renaissance and three Imperial. None reached Industrial. The separate later-age games below cover that gap.

### Current development set

The following played openings use commit `a7e2526b8a`, release simulator prefix `0a5ab51fbf56`, AI `bb67319a3aa5513a` and database `0ed691c9c4e8f0b6`. This is a deliberately selected set of problems and controls. Differences from the historical set include upstream AI and simulation changes.

| Seed | At minute 120 | Result by minute 150 |
|---|---|---|
| 34 | p3 led | p3 won at 123.3 |
| 35 | p2 led | p2 won at 140.7. A longbow killed the remaining priest. |
| 38 | p3 led | p3 won at 144.3. The 11 remaining citizens in the report were fishing boats. |
| 48 | p2 led | p2 won at 136.0 |
| 52 | p2 led | Capped with p3 down to four citizens and two army units |
| 54 | p2 led | Capped with p3 down to one land worker, two fishing boats and no army |
| 57 | No sustained lead | Capped |
| 63 | No sustained lead | Capped |

Reproduce the controls from the repository root. Use the same executable and checkout throughout. To keep a local executable copy, supply its path to each command with `--exe`.

```sh
cargo build --locked --release -p ee_game --bin ee-sim
export EE_AI_EXP=deposits,spending
bank=build/sim/strategy-dev
python3 -I tools/classic_ai/copper.py "$bank" --seconds 9000 --seeds 35 38 54 57 48 63 52 34
python3 -I tools/classic_ai/copper.py "$bank" --seconds 9000 --seeds 35 38 54 57 48 63 52 34 --verify
python3 -I tools/classic_ai/conversion.py "$bank/verified" > "$bank/at-120.csv"
```

## One decision, several futures

Use the first ordinary town assault check after the checkpoint where the player is at least Bronze and has enough eligible land troops to send 20 while retaining at least 12 and a quarter of the force. The existing controller checks the cooldown, known land target, relative epoch and citizen estimate first. The decision overlay leaves all earlier orders alone. The reviewer sees the strength of the soldiers who would actually go, as well as the full available force. A hit on a building or boat can keep Classic's general damage flag set throughout a distant battle. Check the existing land worker hit timestamps and present home threat separately.

| Choice | Effect at that decision |
|---|---|
| `classic` | Continue the existing plan and measure whether recording changed any order or simulation tick. |
| `reserve` | Defer new dedicated raids and town pushes for three game minutes. Existing missions and home defense continue. |
| `press` | Commit the available assault force, up to 48. Allow one covering tower and keep the initial approach for the first 100 seconds unless the group reaches it sooner. |
| `sweep` | Send ten to the first reachable exposed land unit in a bounded nearby search, including priests and workers. Avoid known overlapping defenses. |

The last two choices require no current home threat and no recorded hit on a surviving worker in the previous 30 seconds. Sweep also needs an identified destination. Normal group combat and retreat rules still apply. The trial skips any unavailable option and logs the Classic fallback. If the branch never reaches a review, it contributes no model example.

```sh
plans=build/sim/strategy-plans
python3 -I tools/classic_ai/strategy/review.py prepare "$plans"
python3 -I tools/classic_ai/screen.py "$bank" --from-minute 120 --seeds 35 38 --minutes 20 \
  --candidate review_classic="$plans/classic/classic_lua" \
  --candidate review_reserve="$plans/reserve/classic_lua" \
  --candidate review_press="$plans/press/classic_lua" \
  --candidate review_sweep="$plans/sweep/classic_lua"
window="$bank/screen/at120-20m-35-38"
python3 -I tools/classic_ai/strategy/review.py collect "$window" "$window/decisions"
```

The collector requires a matching checkpoint, review time, observation and choice list across all branches. Every alternative must match the control on all ticks and both players' accepted orders before the decision. Recording or declining a choice must leave the entire tick trace and both players' accepted orders unchanged. Compare actions over the common interval up to the earliest finish. Keep wins, losses, caps and finish times separately. Grade citizen losses and survival, strength, income, military replacement costs and the broader production and loss balance together. Report individual cases where a better exchange hides economic or military collapse.

Only `positions.json` is for a blind review. `local-key.json` contains the seeds, seat, checkpoint identity, decision time, scripted choice and counterfactual outcomes. Keep this file local. See the [JEV review procedure](JEV.md#classic-decision-review) for offline replay and optional single requests.

### First live reviews

Both sides of seeds 35 and 38 were replayed from minute 120 with all four policies. Only the leaders reached a decision. Both neutral runs and every fallback reproduced the control, including accepted orders. The model saw the same numeric fields as the scripted reviewer. This is an exploratory comparison on selected positions.

| Seed and seat | Decision minute | Script | Jev 1.16 | Classic | Reserve | Press | Sweep |
|---|---:|---|---|---|---|---|---|
| 35 p2 | 121.5 | Classic | Press (0.80) | Won at 140.7 | Capped at 140 | Won at 132.4 | Unavailable |
| 38 p3 | 125.3 | Sweep | Sweep (0.66) | Won at 144.3 | Capped at 150 | Won at 147.5 | Capped at 150 |

Parentheses give the probability assigned to the chosen action, separate from the confidence field. The two 1.16 requests used 1,530 input and 87 output tokens and took 84 and 103 ms. The initial alias check returned 1.14 on seed 35. It also chose Press. The [TypeSafe procedure](JEV.md#optional-service-check) now requests 1.16 explicitly.

On seed 35 the unchanged win time comes from the longer verified control. The 20-minute branch ended with one priest still alive. The assault sent 39 troops, judged the fight unfavourable after 244 seconds and brought 31 home. It won 502 seconds sooner with the same 12 citizen losses at the common cutoff, 121 less income and a military exchange 350 worse. That trade can be worthwhile when it ends the game.

On seed 38 the assault left just two reported citizens by minute 140 against 21 for Classic. Extending the window by ten minutes reversed the apparent advantage. Classic finished first with 11 fishing boats left on the losing side. The sweep still had six enemy citizens in the report at the cap. The longer trial reused the original decision record without a network call. One victory and one unresolved game for the model do not establish an advantage over Classic.

### Earlier decisions and a fixed alternative

Two more decisions qualified in the minute 85–110 trials. Both came from p2. Neither p3 offered a choice. The script chose Sweep twice and Jev 1.16 chose Press twice. The control and branches matched up to the decision. Keep the samples separate from the earlier minute 120 cases.

| Seat | Decision minute | Press probability | Cutoff | Citizen losses, Classic → Press | Enemy citizen losses | Income change | Military exchange change | Strength, Classic → Press |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 57 p2 | 87.33 | 0.66 | 110 | 14 → 12 | 66 → 66 | −543 | +1,220 | 226,317 → 121,942 |
| 63 p2 | 106.67 | 0.83 | 150 | 30 → 28 | 389 → 446 | +1,115 | −6,735 | 2,599,146 → 1,468,459 |

On 63 the unchanged extended control matched 4,464 ticks and 14,196 accepted orders. Classic, Press and Sweep all reached the cap. Press raised relative resources by 4,066 but lost 44% of the ending strength compared with Classic. Sweep left the enemy with no strength and 153 citizens. On 57 the unchanged extension failed after 2,109 matching ticks. The score stops at the last verified trial window. A matched prefix alone does not license scoring later outcomes.

For the four distinct 1.16 requests the service reported 3,093 input and 181 output tokens. Latencies were 84, 103, 130 and 122 ms. Three choices matched a fixed Press policy. In the only disagreement, 38 p3, the fixed policy won and the model's choice timed out. No gain over that simple rule is established. Keep inference offline, reuse recorded decisions when extending the game and collect different positions before buying more reviews.

The [edge push trial](../../tools/classic_ai/strategy/edge_push.patch) relaxes the ordinary strength gate only in a quiet one-on-one game from Bronze. Count the troops that would leave, the known enemy soldiers and the two strongest local towers. It repeated the faster finish on 35 but launched twice and reached the cap on 38. Neither seat changed on 57 or 63 by minute 110. The [summary](results/classic_edge.csv) and [positions](results/classic_edge.positions.csv) include overlapping windows for 38. Keep it as a trial.

## Mature economies

These are separate tests. Each plays Classic from a specified starting epoch on the ordinary Continental map with standard resources. The first hour belongs to the two AIs. Capture the game at minute 60, play another 15 minutes, reload and compare both Lua states, every normalized tick and accepted orders. A mature pair has at least 60 land workers on **each** side in the last AI view at capture. Keep early defeats and less developed economies in the report to expose failure to establish an economy. Higher starting technology alone cannot guarantee a mature position.

```sh
for age in industrial ww2 digital space; do
    python3 -I tools/classic_ai/mature.py "build/sim/strategy-$age" --age "$age" --seeds 35 38
done
```

Read `audit.json` for the census of every seed, including early defeats. A rejected continuation records the reason and retains the uninterrupted economy. Any rejection blocks the entire batch from candidate trials. A checksum mismatch reports the first differing game time and the number of matching ticks.

For a paired trial, repeat the command for that age with `--candidate NAME=DIR` pointing at a prepared replacement module directory. The candidate starts from the verified save in both seats. Review the actual army, ship and aircraft counts. Ignore Bronze and Dark timing for these later starts. Separate [Space Age deathmatch tests](../../tools/classic_ai/space.py) exercise the Planets map and fleet production.

### Continuation checks

Digital seed 35 reached minute 60 with 15 land workers against 111. The first reload disagreed at 74 minutes 47 seconds. Player 3 had already paid for two improvements before saving. Reload checked the remaining resources against those costs again and dropped a queued attack level. The next fight exposed the difference when a guardian dealt nine damage in place of ten.

The loader now checks the class, levels and upgrade points for prepaid orders without requiring that stock a second time. The 15-minute continuation matched all 1,028 communication ticks and accepted orders. The position is useful for regression testing. It still falls below the 60-worker threshold for a mature pair.

The next round isolated three more continuation defects.

* A granary can complete and queue its automatic farm placement immediately before the save. Version 0.290 keeps the pending single-player orders in the existing save stream. Replay uses the game message store and waits through loading packets for the first playable tick. On World War II seed 35 the restored 94-byte order brought back all five foundations.
* Rounding the sum of base health and a civilization bonus made a worker's maximum health 129 or 130 depending on research order. The simulation now rounds the additive bonus separately. This can also change a live result at a half point.
* A cold technology cache spent 239,600 instructions before the first group step. Group scheduling now excludes that setup work from its soft allowance. The interpreter's hard limit remains in force. The minute 120–130 controls on seeds 52 and 54 each matched 687 ticks, with 1,307 and 2,171 accepted orders respectively.

On the frozen development data with simulator `755619279942`, both World War II and both Digital continuations matched all 1,028 ticks per game, saved Lua states and accepted commands. The land-worker counts at minute 60 were 41/136 and 76/50 for World War II and 15/111 and 113/49 for Digital. None met the two-sided 60-worker requirement. Both Space starts reached the checkpoint (121/123 and 139/16). Their first tick failed. During load, the stranded-unit cleanup killed ten units on 35 and one robotic farm on 38. The batch stayed out of strategy trials.

Two independent load fixes recovered the broken controls without changing the 0.290 format.

* During load the published map could still belong to the previous match. The loader now stages the saved terrain until it can install it in the incoming map, before the roster checks for stranded units. The usual post-placement fixup still runs. Space seeds 35 and 38 both matched 1,028 communication ticks, the accepted orders and the Lua states from minutes 60 to 75 with simulator `37df819f155e`. Only seed 35 had at least 60 land workers on each side at the checkpoint.
* On development seed 57, rebuilding a farm from the current first drop site changed its crop animation from frame 9 to frame 8. The collision geometry stopped swaying. An arrow struck one tick early at 6,945,125 ms. Farm repair now uses the variant stored on the unit, falling back to the placement rule for invalid values. The continuation from minutes 85 to 118 matched the uninterrupted run across 2,264 communication ticks and 6,276 accepted orders, including the shot.

Recheck the Space cases with a fresh output directory. The audit retains both rows even though only one qualifies for strategy trials.

```sh
python3 -I tools/classic_ai/mature.py build/sim/check-space \
  --exe build/rust/release/ee-sim --age space --jobs 2 --seeds 35 38
```
