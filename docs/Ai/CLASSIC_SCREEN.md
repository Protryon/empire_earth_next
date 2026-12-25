# Fast Classic AI experiments

Start small. A screen answers whether a specific decision fires and moves the measures it should affect. Save the full benchmark for final verification.

For a later choice, use a [verified decision checkpoint](#branch-after-copper). The [strategy experiments](CLASSIC_STRATEGY.md) include a lead audit, individual branches for a strategic choice and separate late-epoch economies.

| Stage | Openings | Candidate games per idea | Exposure |
|---|---:|---:|---|
| First check | 2 | 4 | 20 game minutes from first Copper |
| Later decision | 2 | 4 | Extend only far enough for the decision to fire |
| Promising change | 4 | 8 | 40–45 minutes from first Copper |
| Final verification | 16 unused | 32 | 150 minutes from Prehistoric or game end |

Keep both seats even in a small trial. A seed supplies a pair of related observations. Do not pool a second window of the same opening as another sample. When the policy never triggers, check the trace, the eligibility conditions and the game clock before drawing conclusions. Treat total collapses and large changes in worker deaths, army strength or income as warning signs even when the resource exchange improves.

## Branch after Copper

Start with an exactly verified Copper bank. For a policy that first acts on entry to Bronze, `--from-bronze` saves the preceding communication tick so that the first Bronze order is still available. For a specific decision, `--from-minute 120` saves the tick immediately preceding that game minute. These options are mutually exclusive. They preserve the played opening for **both** players. A trial is conditional on that position. A policy affecting earlier choices still needs a run from Copper.

```sh
export EE_AI_EXP=deposits,spending
python3 -I tools/classic_ai/screen.py "$bank" --from-bronze --seeds 54 57 --minutes 10 --controls-only
python3 -I tools/classic_ai/screen.py "$bank" --from-bronze --seeds 54 57 --minutes 10 \
    --candidate metal_hold=build/sim/ideas/metal_hold/classic_lua
python3 -I tools/classic_ai/screen.py "$bank" --from-minute 120 --seeds 35 38 --minutes 15 --controls-only
```

Use a bank long enough for the branch, including its observation window. Both examples in the [strategy experiment](CLASSIC_STRATEGY.md) use a 150-minute bank. Each second save is checked against the Copper replay through the capture, including its tick and the two Lua memory hashes. Then a second unchanged reload must reproduce the full window from the very next tick, including accepted orders and their timestamps. Only the session input counter is normalized in the simulation checksum. If this fails, the experiment stops before launching candidates.

Use `--controls-only` to create reusable controls without a candidate. Omit this separate step to run the same checks inside the first trial. The cache separates `bronze-10m-54-57`, `at120-15m-35-38` and ordinary Copper windows. Use `--extend` only for the same starting rule, duration and candidate sources. Interpret epochs completed before the branch as already present. Do not use their restart timestamps as research times.

## Run a screen

Reuse a [verified bank](CLASSIC_AI_CAMPAIGN.md#primary-benchmark-from-a-played-opening) when possible. For a fresh development bank the following commands play four Prehistoric openings to 100 minutes, save first Copper and check each reload once. Keep the same simulator, checkout AI, database and AI switches throughout.

```sh
cargo build --release -p ee_game --bin ee-sim
export EE_AI_EXP=deposits,spending
bank=build/sim/quick-copper
python3 -I tools/classic_ai/copper.py "$bank" --seconds 6000 --seeds 48 54 57 63
python3 -I tools/classic_ai/copper.py "$bank" --seconds 6000 --seeds 48 54 57 63 --verify
```

Prepare overlays from the checkout root. Only replacement modules are copied. To test changes together, pass their names in order after the output path. Use a new output directory for each overlay.

```sh
for p in retry queued unfiltered garrison_only paid mine safe_mine metals fast_metals probe metal_budget metal_surplus metal_hold stats; do
    tools/classic_ai/overnight/prepare.sh "build/sim/ideas/$p" "$p"
done
lua tools/classic_ai/pilots/check.lua build/sim/ideas
python3 -I tools/classic_ai/screen_tests.py

# Default to the first two seeds and 20 minutes after first Copper.
python3 -I tools/classic_ai/screen.py "$bank" \
    --candidate retry=build/sim/ideas/retry/classic_lua \
    --candidate garrison_only=build/sim/ideas/garrison_only/classic_lua \
    --candidate paid=build/sim/ideas/paid/classic_lua

# Give Bronze technologies time to appear.
python3 -I tools/classic_ai/screen.py "$bank" --seeds 54 57 --minutes 45 \
    --candidate metals=build/sim/ideas/metals/classic_lua

# If it worked, add the two missing openings at the same duration.
python3 -I tools/classic_ai/screen.py "$bank" --seeds 48 54 57 63 --minutes 45 \
    --extend 45m-54-57 --candidate metals=build/sim/ideas/metals/classic_lua
```

Each candidate needs a distinct name within the selected window. The runner schedules both seats and multiple policies concurrently. Set `--jobs` to limit parallelism. Each worker gets its own temporary data tree. The stop time rounds the Copper timestamp up to the next second and adds the requested game minutes. Ensure the original bank covers that interval. The lagging side may still be in Stone at the save. Each policy waits for its own epoch gate.

Use `--extend` to reuse existing games from a different seed selection at the same duration in this bank. Repeat it for multiple windows. The runner compares the prepared script hashes for both seats, copies completed matching games, rechecks their scores and traces and plays the remaining positions. A changed script needs a fresh policy name. Extending two seeds to four in this way costs four new candidate games. The four-seed report includes the first two seeds.

Look under `$bank/screen/20m-48-54/`. The first screen for a window runs one unchanged control per opening and verifies each communication tick against the beginning of the longer, verified reload. Later screens in that window reuse those controls. Each candidate folder contains both prepared scripts, the individual reports and traces, `results.json`, a paired `positions.csv` and `summary.csv`. Event comparisons stop at the earlier finish. For stocks, economy, workers and strength the screen uses the latest timestamp present in **both** reports in each minute. This includes a shared time cap even when a periodic reading falls in the same minute. Win, loss, cap, survival and age arrival fields refer to the actual ends. A zero in `dark_ms` indicates that the player had yet to finish Dark. Age timing differences use only common finishers. Capped games are unresolved. For direct comparisons of several policies at once use `scorecard.py VERIFIED DIR1 DIR2 ...` for a common end time.

The extra columns count successful queue requests, refused storage orders and attribute purchases. Successful requests may be canceled. With `EE_AI_EXP=deposits,spending`, compare gold and iron carried and credited at the drop site. The count of loads with a positive bonus comes from the deposit event itself. Income includes other sources and its periodic counters may end short of the final deposit. Keep the ordinary [scorecard](CLASSIC_AI_CAMPAIGN.md#check-survival-before-comparing-resource-exchanges) alongside these diagnostics.

The `storage_refused_from_copper` count starts at the seat's own Copper. A lagging Stone player continues the unmodified opening. For citizen survival compare `lost_citizens` with `lost_citizens_by_player` and `off_map_citizens`. The latter counts individual removals at the off-map coordinates (−10000, −10000). A [successful garrison](../../crates/ee_sim/src/units/unit/cu_cargo/mod.rs) takes its citizen off the map and consumes it. Other removals can share those coordinates, and a recent attacker can still get credit. Keep the raw figures separate. Do not subtract one column from another. Garrison requests can also refer to the same worker more than once.

The trips trace samples built town centers and capitols together. `towns_first` and `towns_last` give the first and last samples and `towns_added` sums positive changes between consecutive samples. An addition can be a new building or a promotion. Simultaneous losses can mask additions. `miner_samples` sums occupied gold and iron gathering assignments in the 30-second income samples.

## Recalculate reports

To collect results without another simulation, give `screen_report.py` an output prefix and the candidate directories. `--refresh` recalculates each pair from its reports and traces before writing the combined files. Use the original checkout's pricing data. Deposit logging comes from the bank configuration. Omit `--refresh` to collect existing screen tables. Refresh once for a full verification that has only `copper.py`'s JSON output.

```sh
python3 -I tools/classic_ai/screen_report.py build/sim/short-results --refresh \
    "$bank/screen/20m-48-54/retry" "$bank/screen/45m-54-57/metals"
python3 -I tools/classic_ai/screen_report.py build/sim/verification --refresh \
    build/sim/final-copper/finalist
```

`identical_tick_traces` counts entire checksum files matching the control. `identical_accepted_orders` compares both players' logged accepted commands including timestamps, excluding the trailing stock snapshot. These counts cover whole games. A change to an order can be invisible to the simulation checksum.

## Initial hypotheses

- **Retry** waits 30 seconds before retrying a refused storage technology. Other research and epoch orders continue.
- **Queued** checks for a matching current or queued technology at any producer before retrying.
- **Allowed** reads the player's live technology permission. This experiment needs the simulator with `ai.tech_allowed`.
- **Garrison only** takes storage upgrades out of the ordinary research queue from Copper onward, retaining citizen garrison behavior.
- **Paid** ignores empty stockpiles of resources a technology does not consume. The ordinary reserve and affordability checks stay in place.
- **Mine** favors settlement and town-center upgrades near staffed gold and iron mines. It checks the reported building position against the bonus radius and prefers the original draw on equal scores.
- **Safe mine** restricts that preference to drop sites with no remembered armed enemy nearby and no recent local hit. If none qualifies it preserves the original draw.
- **Metals** uses the normal research timer to favor mining technology for crews of at least eight from Bronze.
- **Fast metals** checks the budget every 30 seconds from Bronze, waits five minutes after requesting an eligible mining tech and keeps the ordinary research timer.
- **Probe** logs whether mining research is enabled, wanted, producible and affordable once a minute from Bronze. It changes no orders.
- **Metal budget** checks the price and epoch reserve independently of the ordinary research manager's gold threshold. **Metal surplus** requires an extra 100 wood and 150 food when selecting an upgrade. **Metal hold** rechecks those margins when trying the order. Both read the stock at the beginning of the decision step. Earlier orders in the same step can still spend it.
- **Stats** puts range, attack and hit points first for selected classes with at least four units. It retains the existing purchase limits.

## First trials

The [summary](results/classic_screen.csv) and [paired positions](results/classic_screen.positions.csv) use Classic against Classic, Hard, Small Continental, no cheats. The four development openings were selected from previous diagnostic games. With the simulator and production Lua at `850e2821c6`, all four reloads matched uninterrupted play over 14,219 checks. First Copper was at 43:15 on seed 48, 50:13 on 54, 49:46 on 57 and 49:28 on 63. These are repeated measures on known openings. Capped games provide a comparison at a fixed clock and settle no wins.

The original local bank is under `build/sim/quick-copper` with executable SHA-256 prefix `cab73f0be486`. For new experiments use `build/sim/quick-permission` with the live permission binding at `513ff1f768` and prefix `07565ea9ba37`. Use `--exe "$bank/ee-sim"` with `EE_AI_EXP=deposits,spending` for these local copies. Both use `ai=0807b642315be969 db=0ed691c9c4e8f0b6`. Recreate the controls after an engine, AI or data change. The commits include small reports and scripts. Saves, executables and traces stay local.

### Twenty minutes after Copper

Three policies, four games apiece and two shared controls took 106 seconds together on this host. Neither side reached Bronze in either control at this cutoff.

| Policy | Refused storage requests from own Copper | Accepted storage requests | Income change | Citizen losses change |
|---|---:|---:|---:|---:|
| Unchanged | 7,246 | 2 | — | — |
| Retry | 215 | 2 | 0 | 0 |
| Paid | 7,246 | 2 | 0 | 0 |
| Garrison only | 0 | 0 | +231 | −16 |

Retry and Paid matched the controls on all 5,490 communication ticks and all 10,290 logged accepted commands from both players. Retry also reduced total refused storage requests from 9,906 to 2,875. The other 2,660 refusals occurred before the acting player reached Copper. Both accepted storage orders were for the granary. Garrison only changed three positions and dropped those two orders. Its gain in relative resources reversed from +491 to −29 when the stronger of the two seeds was removed.

### Forty-five minutes after Copper

Seeds 54 and 57 gave both players time to finish Bronze in the controls. The first three ideas ran together in 291 seconds with two shared controls.

- **Mine** changed three positions. Positive-bonus deliveries rose from 250 of 2,213 to 389 of 2,233. The gap between credited and carried metal rose from 994 to 1,545. Income rose by 730 and relative resources rose by 33. Citizen losses rose by two while losses credited to another player fell by one. On 57 p3 alone, player-attributed losses rose by 11. Check exposed sites separately.
- **Metals** never selected a mining technology. Every tick and accepted order still matched. This leaves the value of the technologies unresolved.
- **Stats** lost a Bronze arrival. Citizen losses rose by 47, including 44 extra losses credited to the opponent. Strength fell by 103,177 and relative resources fell by 6,217. On 54 p3 the priority order displaced a purchase that the default AI could afford. Reject the change.

The longer test reversed the early promise of **Garrison only**. It raised income by 630 but lost 121,763 strength and 2,213 in relative resources. **Safe mine** added 18 citizen losses, including 16 more attributed to another player, and lost 1,673 economy. Keep both disabled.

### Expanding to four openings

Only the two new seeds were played for Mine. The original two still contribute to these totals. With eight positions, Classic started with 16 town centers or capitols across the eight players and finished with 31. There were 346 bonus-paying metal loads in 4,718 deliveries. Prioritizing mine locations increased that to 612 in 4,756 and increased credited metal by 1,584. **Mine** also added 35 citizen losses, including 26 more attributed to another player, and lost 1,550 in relative resources. Seed 48 p2 accounted for 23 more player-attributed losses. Reject this policy.

**Retry** reduced post-Copper storage refusals from 36,106 to 844. All 24,694 tick checks matched. A command comparison still caught a delay. On 57 p3 the settlement upgrade on building 50331701 was accepted at 5,124,562 ms instead of 5,113,562 ms. This rules out assuming that equal checksums imply equal research timing. **Queued** on 54 and 57 preserved all 31,532 successful orders. It reduced post-Copper refusals from 27,316 to 13,503. The remaining orders warrant checking queue permission directly.

### Research scheduling

Faster polling alone gave the same results as the control. All 68 once-a-minute samples taken from Bronze on seeds 54 and 57 saw the research manager disabled. Fourteen had enough stock for Metal Working under the normal reserve rules. [Manager selection](../../data/ai/classic_lua/main.lua) checks 200 gold before considering research and can also exclude it on priority. The [Bronze mining technologies](../../data/db/dbtechtree.csv) cost 150 food and 100 wood each.

Metal Budget got Metal Working accepted on 54 p2 with zero gold. Both policies increased credited gold and iron across the four openings. These are totals against the unchanged player in the same seat. The technology counts are accepted requests. The other columns are changes.

| Policy | Seats | Mining techs | Credited metal | Income | Economy | Citizen losses | Strength | Military exchange | Relative resources |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Metal budget | 4 | 5 | +2,321 | +1,360 | +1,107 | −22 | +181,694 | −1,555 | −17 |
| Metal surplus | 4 | 4 | +884 | +1,172 | +850 | −7 | −7,407 | −1,150 | +516 |
| Metal budget | 8 | 11 | +4,422 | +3,165 | −2,024 | −1 | +145,387 | +85 | −2,364 |
| Metal surplus | 8 | 7 | +2,318 | +3,618 | +2,913 | −24 | −154,135 | −1,435 | +4,525 |

The full eight-position screens kept all seven Bronze arrivals at the same times. Metal Budget added a Dark arrival and advanced 54 p2 by 182 seconds. Metal Surplus advanced the same seat by about 106 seconds. The latter policy reduced player-attributed citizen losses by 26. On 63 p2, it reduced strength from 407,808 to 210,280 against 87,651 for the opponent. Removing seed 63 leaves +516 in relative resources. Treat the aggregate cautiously.

**Clock alignment matters.** On 57 p2, Metal Budget had already paid for Dark at 5,640,250 ms. The control paid before the shared cap at 5,686,625 ms. Using the first reading in the final minute gave an apparent four-position economy loss of 6,337. At the shared endpoint the same games gained 1,107. All screen results here use the corrected common timestamps. The historical overnight reports retain their original sampling.

The extra stock test can pass during selection and fail at purchase. For instance, on 63 p2 a granary consumed 125 wood in the same step as the mining decision. The subsequent research order left only 58 wood. On seeds 54 and 63, where this gap occurred, rechecking the budget before dispatch reduced the strength loss from 136,689 to 38,113. The second check still uses the step's stock snapshot, so it cannot guarantee a balance after all purchases.

Across all eight positions **Metal Hold** added seven accepted mining upgrades, 2,476 credited metal, 3,557 income and 4,461 economy. It reduced citizen losses from 450 to 428 and player-attributed losses from 415 to 392. Bronze timing held and the one shared Dark arrival came 115.5 seconds earlier. Relative resources rose by 4,480, or 1,301 after dropping the strongest seed. Military exchange fell by 1,225 and strength fell by 55,559 (5.2%) despite 23 more units. In the largest drop, 63 p2 still had 268,313 strength against 109,566. Four positions changed and all eight hit the cap. This warrants a check on unseen games.

### Checking permission before storage orders

The new simulator matched all 27,432 communication ticks in the four uninterrupted controls from the previous build. All 16 saved AI blocks matched byte for byte. The four new reloads matched uninterrupted play on all 14,219 remaining ticks. The live permission read has a separate test because `available` in the technology list can remain true while the production queue forbids another upgrade.

The [ten-second binding test](../../tests/ai_units/tech_allowed.lua) checks unknown and oversized IDs, restricted buildings and permitted upgrades. Require one success from each player.

```sh
EE_AI_NEXT_SCRIPT=tech_allowed python3 -I tools/sim.py --data build/data-root \
    --exe build/rust/release/ee-sim --ai-scripts tests/ai_units --slot test-tech-allowed \
    -- --seed 54 --engine next,classic --difficulty Hard --cheats none --game-seconds 10 \
    --ai-trace --trace "$PWD/build/sim/tech-allowed.trace"
for p in 2 3; do
    test "$(grep -c " p$p next next.print tech_allowed.check passed " build/sim/tech-allowed.trace)" = 1
done
```

Classic checks live permission before trying a storage upgrade. A busy node stays in the queue. The AI can try another technology immediately and buy the upgrade as soon as the node is available. The initial rollout covered Copper onward. The opening checks below extend it to all epochs.

To compare the former behavior on a fresh bank, run `--candidate unfiltered=build/sim/ideas/unfiltered/classic_lua`. The historical experiments below used the opposite direction. To reproduce them, use the scripts and control from commit `903de14d10`, with the `allowed` and `metal_hold allowed` overlays.

With only the permission check, the first four games went from 27,316 refused storage orders after the acting player's Copper to zero. All 31,532 accepted commands, including times, and 12,348 communication ticks matched the controls. The combined trial on 54 and 63 gave the same economic and military results as Metal Hold.

The four-opening comparison reused 11 completed games and played nine in 307 seconds. In the eight permission-only games, all 64,840 accepted orders and 24,694 ticks matched. Refusals from the seat's recorded Copper time fell from 36,106 to zero. Total refusals fell from 41,960 to 5,851. Three extra skipped orders on 54 p3 and 57 p2 fall just before the recorded epoch timestamp. Lua already saw Copper during that communication tick. In the eight combined games every accepted command and tick matched Metal Hold alone.

On two fresh Bronze checkpoints (54 and 57, both seats), ten minutes of play matched all 2,748 ticks and all 8,562 accepted orders. The new check eliminated 7,915 refused orders in those four games.

### Metal Hold on unseen openings

Of 15 short policies and combinations, only Metal Hold with the storage permission check advanced to final verification. The [summary](results/classic_metal_final.csv) and [positions](results/classic_metal_final.positions.csv) use commit `a7e2526b8a`, the [150-minute procedure](CLASSIC_AI_CAMPAIGN.md#primary-benchmark-from-a-played-opening), seeds 80–95 and both seats. The 16 unchanged continuations matched 101,847 communication ticks and accepted orders. The comparison is against the historical control without the permission check. The two policies together changed 12 of 32 seats.

| Measure | Control | Trial |
|---|---:|---:|
| Won / lost / capped | 4 / 4 / 24 | 5 / 4 / 23 |
| Bronze arrivals | 25 | 25 |
| Finished with zero citizens | 4 | 4 |
| Finished with zero strength | 9 | 8 |
| Citizens lost | 5,480 | 5,445 |
| Credited income | 2,234,684 | 2,255,636 |
| Military exchange | +2,230 | +7,275 |

Bronze timing held. At matched cutoffs strength rose 228,796, economy fell 5,817 and relative resources rose 15,063. Dropping seed 95 leaves +9,970 income and +2,448 relative resources but **37 more citizen losses**. Dropping seed 85 reverses the strength change to −239,522. Keep Metal Hold experimental.

Count deliberate deletions separately when investigating citizen losses. At 82 p2 the trial lost 17 more citizens. The trace identified 19 extra deletions to make room for soldiers and five fewer deaths attributed to other players. At 88 p2 there were 42 extra deaths attributed to players and no surplus deletions in either branch. At 95 p2 player-attributed deaths fell by 76. The individual rows retain unattributed deaths, which can include deletions. Do not subtract deletions twice.

### Reserving five population slots

The `worker_room` pilot starts in Bronze. It protects working citizens from deletion based on unfilled requests and frees only enough space for five population slots. On seeds 57 and 63 at minutes 85–110, surplus deletions fell by 14. Deaths attributed to players rose by 75. Overall citizen losses rose from 193 to 255, income fell 1,830, economy fell 8,438, strength fell 174,365 and military exchange fell 2,245. Three seats changed and all four games reached the cap. Reject the change. See the [summary](results/classic_worker_room.csv) and [positions](results/classic_worker_room.positions.csv).

### Timed opening controls

A Medium playtest exposed a gap in the standard Hard benchmark. The defending player never assembled the 16 troops required for a dedicated raid. Repeated orders for unavailable storage upgrades continued throughout Stone. The following checks isolate the two issues. The computer opponents play both seats, so a repeated map seed cannot recreate the human's decisions or starting positions.

Use a timed save when a player might never reach Copper. The runner verifies the starting epoch and difficulty in addition to the usual continuation checks. The default remains Hard. An existing bank without an explicit difficulty is Hard. For example, compare the previous permission rule with the current one as follows.

```sh
export EE_AI_EXP=deposits,spending
bank=build/sim/early-medium
trial=build/sim/early-policies
tools/classic_ai/overnight/prepare.sh "$trial/old" copper_only
tools/classic_ai/overnight/prepare.sh "$trial/small" small_raid
tools/classic_ai/overnight/prepare.sh "$trial/workers" worker_room
lua tools/classic_ai/pilots/army_tests.lua "$trial/small" "$trial/workers"
set -- "$bank" --age prehistoric --difficulty Medium --minute 30 --minutes 35 --jobs 2 --seeds 256558855 48
python3 -I tools/classic_ai/mature.py "$@"
python3 -I tools/classic_ai/mature.py "$@" --candidate copper_only="$trial/old/classic_lua"
python3 -I tools/classic_ai/mature.py "$@" --candidate small_raid="$trial/small/classic_lua"
```

The [opening summary](results/classic_early.csv) and [individual positions](results/classic_early.positions.csv) used simulator `755619279942`, AI `cc9eb6d771687486`, database `fcd1663309f30654` and the previous Copper-only rule as control. The historical `all_ages` candidate is the current default. The new `copper_only` comparison reverses that direction. The CSV window gives the total cap in seconds from game start.

| Difficulty | Seeds | Game minutes | Seats | Matching ticks | Matching accepted orders, both players | Storage refusals in acting seat |
|---|---|---|---:|---:|---:|---:|
| Medium | 256558855, 48 | 30–65 | 4 | 9,600 | 15,478 | 9,138 → 0 |
| Hard | 54, 57 | 1–55 | 4 | 14,812 | 10,286 | 5,874 → 0 |

All nine accepted storage purchases survived. An unavailable node stays queued while Classic tries other research. The gate removes wasted requests. It did not accelerate advancement in these games.

The separate `small_raid` trial used the Medium positions. At Stone or later an arrived pool of 8–15 could send four to six troops to a reachable gathering site, retaining at least half the pool. It required zero local threat and no worker hit within 45 seconds. It rejected a fallback to the enemy town. Ordinary raids at 16 or more remained available. Six small parties left across four games.

The trial lost 122 citizens against 139 in control, but enemy losses fell from 139 to 93. Income fell 2,254 and relative resources fell 2,747 despite +2,420 military exchange and +28,058 strength. Only one seat reached Bronze in either branch and did so 106.8 seconds sooner. Seed 48 p2 alone accounted for 49 fewer enemy deaths. Sending too few troops can cost the next large raid. Keep this pilot out of the default and measure the next launch and target reached in follow-ups.

### Worker safety before Bronze

A playtest showed repeated rejected settlement orders and workers fighting raiders under towers. I tested these separately in the two timing windows above, changing one seat at a time. The Medium bank used the updated storage check at `3954019100`. The Hard bank used `8be53381c7`. The release simulator was `755619279942`. Each row sums four candidate seats minus their controls. A negative value in the deaths column means more surviving workers, all else equal.

| Policy | Window | Worker deaths | Income | Economy | Army strength | Military exchange | Net advantage |
|---|---|---:|---:|---:|---:|---:|---:|
| Drop stale sites | Medium 30–65 | −23 | +891 | −3,613 | −13,140 | −2,530 | −4,444 |
| Count tower fire only | Medium 30–65 | −65 | +5,124 | +5,292 | +7,635 | −2,190 | +10,491 |
| Count tower fire only | Hard 1–55 | −23 | +1,591 | +5,502 | +5,021 | +960 | +4,717 |

* `recheck_site` retires a fixed settlement order and reverses its resource demand when the game refuses the tile. On the playtest seed this cost another 19 and 3 workers in the two seats. The benefit came from a single other position. Leave this out.
* `tower_fire` counts the tower's attack when deciding whether nearby workers should fight, excluding tower health from the health available to absorb hits on workers. Both Medium seeds lost fewer workers. Opponent army strength was up 88,636 in total. On Hard only two seats changed. Keep this as an experiment pending more positions and longer survival checks.

All twelve games reached the time limit. The [summary](results/classic_militia.csv) and [seat data](results/classic_militia.positions.csv) include both sides. These are standard AI seats with a simulated observer. For the player's actual slot, civilization and low-resource start see [Classic in a playtest seat](CLASSIC_LOCAL_DUEL.md).

```sh
tools/classic_ai/overnight/prepare.sh "$trial/site" recheck_site
tools/classic_ai/overnight/prepare.sh "$trial/fire" tower_fire
lua tools/classic_ai/pilots/site_tests.lua "$trial/site"
lua tools/classic_ai/pilots/tower_fire_tests.lua "$trial/fire"
```

Use the corresponding bank settings above with the prepared `classic_lua` folders as candidates. Use a fresh bank for each baseline revision.
