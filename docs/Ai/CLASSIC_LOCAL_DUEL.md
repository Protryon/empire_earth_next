# Classic in a playtest seat

See [the fast Stone opening](CLASSIC_SPEAR_OPENING.md) for the default Classic strategy, how to select it and the playtest comparison.

This comparison answers how Classic would use the same start as a player. The simulator keeps the local slot, color, starting units and map generation order. Its controller is a second copy of Classic. Only that copy sees a supplied overlay. One ordinary Classic opponent plays from slot two. Both can lose. The usual simulator setup with an idle allied human remains available for other benchmarks.

## Reproduce the opening

Build the release simulator and run the following from the checkout root. Use a fresh output directory for each run. A playtest log is optional. Keep it private because chat and local notes can appear in it.

```sh
cargo build --release --locked -p ee_game --bin ee-sim -j 1
python3 -I tools/classic_ai/local_duel.py build/sim/local-control \
  --seed 256558855 --seconds 5310 --opponent-civ "Byzantine Rome" \
  --reference "$HOME/game-1.log"
```

The default trial uses Small Continental, Medium, Standard Low resources, five citizens per player, Prehistoric through Space, Very Fast, physics rate 44 and balanced personalities. The first sample is at 56 ms. The runner checks for 500 food, 400 wood, 630 stone and no metals in each seat. Matching a seed alone is insufficient when the player count or the resource preset changes.

Use `--resources high` with `local_duel.py` or `local_bank.py` for Standard High. The runner checks both players start with 800 food, 750 wood, 800 stone, 100 gold and 100 iron. A replay inherits its source preset. A bank refuses to pair different presets.

Both controllers use `--cheats none`. Classic's manifest independently grants visibility through fog and the ability to fill the rest of a garrison after sending a citizen. Use `--local-player-limits` to disable both for slot one in either runner. The opponent keeps its normal settings. The runner checks the local controller's startup trace. This option changes the staged manifest for that game only.

The [civilization file](../../tools/classic_ai/pilots/expansion_spears.civ) buys Expansionism plus attack, hit points, armor, speed, build time and cost for melee spearmen. The game validates the list and charges the normal budget, leaving five points. Use `--civ PATH` for another keyed civilization and `--candidate DIR` for a directory of replacement Classic modules. Keep the simulator, game data, switches and seed identical within a pair.

To isolate Expansionism, the [spears-only file](../../tools/classic_ai/pilots/spears.civ) buys the same six bonuses and leaves 35 points. Both presets are checked against the purchased upgrade keys. Run the following comparison with ordinary settlements and player limits. For a playtest reference that bought Expansionism, compare the totals separately because a current game log records the difference in purchases.

```sh
python3 -I tools/classic_ai/local_duel.py build/sim/local-settlements \
  --seed 256558855 --seconds 5310 --opponent-civ "Byzantine Rome" \
  --local-player-limits --civ tools/classic_ai/pilots/spears.civ
```

For a regular Classic match, pass `--random-civ` to either `local_duel.py` or `local_bank.py`. The local AI draws a premade civilization using the game’s seeded selection. Leave out `--opponent-civ` to let the opponent draw as well. A draw can still include a spear discount or Expansionism. The default for these two **measurement tools** remains the fixed Expansionism and spear preset from the playtest. The in-game opening works at either price.

```sh
python3 -I tools/classic_ai/local_duel.py build/sim/local-premade \
  --seed 256558855 --seconds 4500 --random-civ
```

The simulator flags are `--local-ai ENGINE` and optionally `--local-civ PATH` on a fresh random map. The ordinary `--ai` count excludes the local seat. For a duel, `--opponent-civ` selects a built-in computer civilization by file stem. This consumes the usual random draw and sends the selected file through the same purchase path. Switching the human to an AI can otherwise change the opponent’s civilization even with identical spawn positions. Use `--game-log PATH` to write playtest events for a single game. Player and civilization events now include purchased upgrade keys. Older logs can identify a custom civilization only by name. For the reference above the player supplied the perk selection. The old log itself cannot confirm whether the last five points went unused.

## Verify local-seat saves

Run a short game, take two snapshots and play forward from each with the same executable, scripts and data. Supply increasing game times in milliseconds. The actual save happens at the next simulation tick.

```sh
python3 -I tools/classic_ai/local_duel.py build/sim/local-replay \
  --seed 256558855 --seconds 2060 --opponent-civ "Byzantine Rome" \
  --local-player-limits --civ tools/classic_ai/pilots/spears.civ \
  --verify-save-at-ms 1000000 1500000
```

The runner saves `checkpoint-MS.sav` and writes each replay in `resume-MS/`. It checks the actual checkpoint time, both restored scripts and AI memory hashes, every remaining communications tick with the standard [load comparison](../../tools/sim_oracle.py), the end time, outcome and winners. That comparison accounts for the session input counter resetting on load.

The simulator restores the local AI and its purchases from the save. When running EE-SIM directly, keep the same scripts and simulation settings and pass `--load-save PATH`. Omit `--local-ai`, `--local-civ` and `--opponent-civ` on load. A restored local computer can win or lose like any other player. The idle-human defeat guard and the shortcut that ends a match with a single surviving computer stay off in this mode.

### Test a tactic from a verified position

Save once just before a decision. Wait for the unchanged replay to finish and write `resume-MS/verified.json`. Each subsequent trial plays only the remaining time and changes the scripts for one seat. Both players start with their saved decisions, orders and AI memory. Use a fresh Prehistoric start for changes that affect the opening.

```sh
export EE_AI_EXP=deposits,spending
python3 -I tools/classic_ai/local_duel.py build/sim/position-186 \
  --seed 186 --random-civ --seconds 5400 --verify-save-at-ms 3540000
tools/classic_ai/overnight/prepare.sh build/sim/edge-trial edge_push
python3 -I tools/classic_ai/local_trial.py build/sim/edge-186 \
  --source build/sim/position-186 --at-ms 3540000 \
  --candidate build/sim/edge-trial/classic_lua
```

Use the requested time for `--at-ms`. The runner checks the actual save tick, both restored AI memory hashes, the simulator, data, experiment switches, scripts and controller permissions. You can use player limits or custom civilization purchases when capturing it. Leave the checkout and the source directory intact while trying overlays in separate directories.

For a quick screen, add `--until-seconds 4200` to the trial above.
It will stop at game minute 70, about eleven minutes after the save.
The cutoff is an absolute game time and must leave room for two shared
samples. The original save still requires a complete verified replay.
Use the last shared sample for comparisons. The control's outcome and
epoch timestamps can extend beyond the shorter trial, so use full games
to compare wins and losses.

To keep a fixed opponent, pass the original `--incumbent` directory
again on the trial. If the original duel also used `--candidate`,
pass **that directory** as `--control` and keep the same
`--candidate-seat`. The trial checks both directories against their
recorded file hashes. Its new `--candidate` can contain just one
module. The selected seat keeps all the control modules it does
not replace. The opponent must match the saved scripts byte for byte.

In the trial’s `positions.csv`, the control comes from the unchanged **replay**. Both rows count income and losses since load, up to the last shared sample. `first_sample_ms`, `last_sample_ms` and `seconds` use the game clock. Remaining economy, workers and forces describe the position at that sample. The outcome is for the full run. The console reports how many ticks matched before a change. An identical replay is a useful sign to check whether the proposed tactic ever fired.

To change only the opponent, use `--candidate-seat 2` with `--candidate` in `local_duel.py` or `local_trial.py`. The default remains seat one. Player limits always apply to seat one. CSV results, exchanges and advantages still describe seat one, and the `enemy_` columns describe seat two. The following capture fixes the opening on the second playtest map and makes seat two the subject of an experiment.

```sh
export EE_AI_EXP=deposits,spending
python3 -I tools/classic_ai/local_duel.py build/sim/fields-control \
  --seed 1627443 --resources high --seconds 5700 --opponent-civ "Byzantine Rome" \
  --local-player-limits --verify-save-at-ms 2700000
python3 -I tools/classic_ai/local_trial.py build/sim/fields-trial \
  --source build/sim/fields-control --at-ms 2700000 --candidate-seat 2 \
  --candidate build/sim/experiment/classic_lua
```

Both sides are computer controlled. A reference log checks the opening and supplies comparison samples. It cannot recreate the player's subsequent actions.

## Read a trial

- `economy.csv` aligns the local seat, opponent and both reference players every 30 seconds up to the last common sample. Each row retains the actual millisecond timestamp. A partial final interval at game end is excluded.
- `gathered` sums credited income across the five resources. Starting stock and unspent balances are separate. `economy` adds current stock to the game’s class value of surviving assets. Check both. Repeatedly spending on replacements can leave little of a high income.
- `workers` counts land citizens. Boats have their own column. `working` counts units with gathering orders. Compare the resource split, losses, towers, army, strength and enemy progress along with Bronze timing.
- `gatherer_minutes` estimates time spent on gathering orders. Multiply each interval by the average of its two sampled counts and sum those products. `income_per_gatherer_minute` divides credited income by that estimate. Walking, deposit trips and waiting can all count as having a gathering order. Short intervals can include income carried over from an earlier trip.
- `economy.json` records the town locations, civilizations and epoch times. The comparator checks the map, seed, controller settings of the opponent, opening tick, resource split and any available first capital, opponent site scan and purchased upgrades for both seats. An opponent civilization mismatch fails the command.
- `config.json`, `scripts/`, `opening`, `game.log`, `report.json`, `ticks` and `trace` keep the evidence needed to reproduce and diagnose the run. The playtest's chat is excluded from the comparison files.

This is a new match. The opponent can react differently as soon as the AI chooses its own orders. The human game is a performance target. Use same-seed comparisons against unchanged Classic to measure the effect of a policy, then try other maps before changing the general default.

### Check Granary placement and staffing

```sh
python3 -I tools/game_log.py build/sim/fields-control/game.log --fields --json /tmp/fields.json
```

Each `granary` event gives the building's tile and the number of new plots planted on that pass.
Placing the foundation and finishing construction can both add plots. A later replant or a new
Granary at the same coordinates can add more. Check the timestamps before attributing multiple
passes to a single building. The Classic trace `granary.site` records a prediction at site selection.
The reporter attaches the latest prediction to the next planting by that player
at those coordinates within one game second. Each prediction can match only once.
An order without a planting adds no site. Human placements and logs without the
decision trace still report actual plantings. Moving units and changing terrain
occupancy can affect how many fields appear.

The Classic trace `granary.defer` records a decision to wait for a larger
site. The `--fields` report shows the time, seat and available plots.
`granary_deferrals` counts decisions up to the sample boundary. Repeated
checks of one location can add several deferrals. A deferral contributes
no site, preview, planted plots or staffing observations.

For a site with at most three plots at the claim limit, the builder
checks completed, unstaffed fields. A count below eight appears as
`empty_at_order` on the matched planting. With eight or more empty
fields, the decision carries a `budget` instead. It records the food
on hand and the amount needed to wait. Classic sets aside the larger
of immediate orders and a batch of 15 citizens, plus the food reserved
for an advance. At the exact threshold Classic waits. These figures
come from the decision itself. The nearest staffing or demand sample
can be up to 30 seconds away. Older logs omit the extra detail.

The `fields` sample counts finished Granaries, completed farms, unfinished foundations and distinct
completed farms with an active food gather order. A citizen carrying food back to storage can still
staff a field. Two orders on one plot count once. Subtract `staffed` from `built` to find vacant
finished farms. The logger skips this sample when all four counts are zero. Older logs lack these
records, so worker losses and farmer totals alone cannot establish how many plots were empty.

The `--fields` summary counts only the first pass at each coordinate for each player.
The `positions.csv` columns `granary_sites`, `initial_plots`, `sites_7_plus` and
`sites_3_or_less` use the same rule through the common cutoff. A rebuilt Granary
at an old site shares that coordinate. `granary_previews` counts first plantings
with a prediction and `matching_previews` counts how often it was exact.
The three `*_farm_samples` columns sum
observations over time. Divide the staffed total by the built total for the
fraction of completed fields in use. Logs with no field records leave the
columns blank. `local_bank.py` also prints a farm summary for each version.
It pools plots across sites and staffing observations across games. If any
game lacks field records, the summary reports how many lack data and the
CSV retains the records available for the other games.
See [the simulator checks](CLASSIC_HOME_DEFENSE.md#reproduce-the-checks)
for fixed locations and a test of Classic's relocation decisions.

## Compare staffing and deliveries

### Measuring resource production

The game counts all positive stock credits in `got`, including refunds.
This affects `gathered`, income per gatherer-minute and `net_advantage`.
In a [queue test on map 505](CLASSIC_PRODUCTION.md#refunds-and-worker-output),
the same citizen was ordered, canceled for research and reordered,
adding 50 food to the income counter with no extra deliveries.

For AI duels logged with `EE_AI_EXP=deposits,spending`, add `--deposits`
to [territory_rows.py](../../tools/classic_ai/territory_rows.py). The
option works for both `--trial` and `--bank` with either seat.

* `deposited` sums the amount actually delivered, including bonuses.
  `deposited_food`, `deposited_wood`, `deposited_stone`, `deposited_gold`
  and `deposited_iron` give the split. Fishing is included in food.
* `other_income` is the remaining positive credit. Some comes from
  refunds. The summary cannot identify the source of every such credit.
* `enemy_` prefixes the other player's values. `deposit_net_advantage`
  uses deposits on each side and keeps the existing worker, support
  and military replacement costs. The original income and exchange
  columns stay available for comparison with earlier reports.

The cutoff is the last shared sample. Receipts after that player's
sample at the same millisecond belong to the next interval. The
reader rejects positive income with no evidence of deposit tracing
for that player. A resumed log can begin after the trace settings
were printed. A deposit receipt provides that evidence in the replay.

### Comparing jobs with deliveries

```sh
python3 -I tools/game_log.py ~/game-2.log --workforce 60 80 --json /tmp/crews.json
```

This uses the ordinary game log for both humans and computers. The two
numbers are game minutes. For each seat the report starts at the first
sample on or after the lower bound. It runs through the first sample on
or after the upper bound, or the last available sample. It prints the
actual boundaries. A window with fewer than two samples has no result.

The first sample sets the starting workforce. Each subsequent sample
credits the deliveries since the preceding one. The five rows show the
initial and final gathering counts, the sum of increases and decreases
between observations, the time-weighted mean and the resources delivered.
The JSON `workforce` section preserves these results independently of
`--every`. A fall can reflect a build, a retreat, a death or a change of
job. Two miners can swap places between samples with no change in the
count. Use [citizen deaths](#check-where-citizens-died) to check for raids.

The report estimates worker time by averaging the count at each end of
an interval. It includes travel, waiting and fishing boats. If no
gatherers were observed, yield per gatherer is unknown. `no_metal_samples`
counts interval ends when both gold and iron had zero gatherers.

## Check whether Classic sent an attack

```sh
python3 -I tools/game_log.py ~/game-2.log --attacks --json /tmp/attacks.json
```

The report separates dedicated raids, town pushes and groups formed by
the army manager. It reads the existing Classic trace and works on
older playtests. With `--json`, `attacks` is keyed by seat, then
`raids`, `pushes` and `groups`. Group IDs are local to each seat.
For versions with replacement budgets, `limits` records sampled reductions
to recruitment with the limiting resource, current army value in that
resource and recent income per minute. One line can stand for many attempts
over 30 seconds. Each `guard_orders` entry is a successful training order
while saving for an age. It says nothing about where the recruit later fought.

- A raid or push counts once at the `sent` decision. The count is
  the number selected. Some may die before they arrive.
- Each planned attack lists units already held and open slots requested
  in that subgroup. The same overall size can appear on both the land
  and naval records. Adding those sizes would count the plan twice.
- A partial group can leave early. Its release lists the membership
  and cancelled slots at that time. The first offensive task lists
  membership when the group got its order. Retargeting the same group
  does not count as a second attack.
- A task can appear without a plan if the group changed missions or
  the trace is incomplete. A plan without a task means the log shows
  no offensive order for that group. Neither record establishes that
  the units reached the target.

For a regular land attack, the report also checks the [group
samples](../../tools/classic_ai/operations.py) taken about every 30 seconds.
In the JSON, times ending in `ms` are game times in milliseconds.

- `assembly` gives the last observation before the first order, or
  the last one available while still waiting. Its peak includes the
  initial members and subsequent samples. The group can lose its
  last soldier and refill from open slots. Losses are cumulative.
- `on_order` uses the `army.roster` lines written when a land group
  finishes gathering and gets an attack task. It records the unit IDs,
  losses so far and target coordinates. The report requires a complete
  roster. Damage here covers the first order until the next task,
  sample or removal, for at most 31 seconds. Older logs lack this
  record. A soldier can receive an attack task and still fight at home.
- `attack_samples` gives the first observed attack sample and
  whether any such sample showed combat or a center within eight
  tiles of the current target. A confirmed departure requires a
  center first within 12 tiles of home and then outside that radius.
- Damage counts traced hits by members of the latest attack roster
  for at most 31 seconds, stopping at the next sample or removal.
  Damage near the target uses the victim's location within eight
  tiles. Missing rosters leave damage blank. Short fights can occur
  entirely between samples.
- `empty_ms` records the first time the group emptied after its
  attack order. A group can empty before its first attack sample.

The second human playtest recorded no raids or town pushes in seat two.
The three land groups started empty. Each waited about ten minutes for
recruits. Their naval counterparts requested nine, two and seven ships
and had no recorded attack task.

| Land group | Plan time | Requested | First attack task | Units at task |
| --- | ---: | ---: | ---: | ---: |
| 7 | 53:01 | 35 | 63:02 | 4 |
| 11 | 69:01 | 57 | 79:02 | 8 |
| 15 | 83:01 | 79 | 93:02 | 1 |

Groups 7 and 11 both left home. We traced 51 HP of damage near
the objective by group 7 and 28 HP away from the objective by group
11. Group 15 reached nine members on defense. By 93:00 it had lost
eleven across successive reinforcements. The group emptied at 93:20,
before another sample could confirm departure. The individual orders
and hits show what happened. At 93:00 and again at 93:02, the time of
the group's attack task, Bowman 33556692 targeted unit 16777835.
He landed five hits for 60 HP and died six tiles from town.

## Check where citizens died

```sh
python3 -I tools/game_log.py ~/game-2.log --citizen-losses --json /tmp/defense.json
```

`--citizen-losses` groups land citizens killed by other players in the
AI trace. It excludes boats, animals as killers, self-kills, removals
off the map and removals without a killer. Only seats that write death
traces can appear, so the human player's losses may only be available
in the ordinary game samples.

Each group shows the killing units and how many citizens had a move order
at death. The trace records the current order in `now` and the order
at the first hit in `doing`. A move could be an evacuation, a return to
work or another trip. The distance is the integer tile distance from the
current town. Missing or invalid locations stay in a separate group.

The JSON keeps the individual events under `citizen_losses`, including
game time in milliseconds, seats, killer class, current order and any
valid coordinates. `off_map_citizens` lists excluded removals and
their recorded last attackers. `citizen_loss_summary` gives the counts per seat and
distance band. The bands match the `land_combat_*` columns below. The
log report covers the whole file. The duel comparison stops at each
pair's shared sample.

For exact changes in group orders, the [retreat audit](CLASSIC_RETREATS.md#reproduce-the-evacuation-counts)
uses paired runs with and without a worker roster trace. It verifies that
the extra logging leaves the game unchanged. Starting with `584845b47a`,
the [worker order report](CLASSIC_WORKER_TESTS.md#reading-a-playtest)
can identify the last accepted AI move and its destination in an
ordinary log. The extra probe still supplies the worker's starting tile.

## Compare two openings across maps

Use one control and one candidate per seed. Both play slot one from Prehistoric, since a Copper checkpoint would omit the choices under test. A specific seat and civilization are the subject of this comparison. For the ordinary two-seat tournament see [the screening protocol](CLASSIC_SCREEN.md).

Use a fresh output directory. The following example tests an experimental Classic directory against the working tree. After an opening ships, pass the old modules with `--control` and omit `--candidate` to use the new default as the candidate. Both cases keep the working tree as the opponent.

To keep the previous release as the opponent, pass its Classic modules with
`--incumbent` to either runner. This overlays both seats before applying the
control or candidate modules to the selected seat. For example, use
`--incumbent old/classic_lua --candidate data/ai/classic_lua` to compare the
current opening with the previous one against that same previous release.
Use the [verified position instructions](#test-a-tactic-from-a-verified-position)
to test another change against that opponent after the opening.

```sh
export EE_AI_EXP=deposits,spending
python3 -I tools/classic_ai/local_bank.py build/sim/openings \
  --seeds 35 38 57 63 --candidate build/sim/experiment/classic_lua \
  --seconds 2700 --jobs 2
python3 -I tools/classic_ai/local_bank.py build/sim/openings \
  --seeds 35 38 57 63 --report-only --at-seconds 1800
```

The runner checks the executable, data hashes, simulation switches, purchases, starting towns and both civilizations within each pair. It compares the staged Lua hashes to reject changed opponents or identical local trials. Each game has its own staged data and output directory. Use `--jobs` to bound the number running at once. The unit prices come from the checkout’s `data/db/dbtechtree.csv`, so use the same database when regenerating reports.

- `civ`, `spear_discount` and `expansionism` record the actual local draw and purchases. The equivalent `enemy_` fields describe the opponent. Check these columns before attributing results to a particular price or bonus.
- `positions.csv` uses the last complete 30-second interval shared by both games on the seed. `--at-seconds 1800` caps the window at 30 minutes and writes `positions-1800.csv`. The `seconds` column gives the actual comparison window. Outcomes, end times and epoch timestamps always refer to the entire match.
- `epoch` gives the age at the shared cutoff, starting with Prehistoric at zero.
  `stone_ms`, `copper_ms`, `bronze_ms`, `dark_ms` and `middle_ms` give the
  time of each recorded advance, including any after the cutoff. A blank
  means the log contains no such advance. The [epoch list](../../data/db/epochs.yaml)
  gives the order of the ages.
- `first_spear_ms` and `first_boat_ms` record the first accepted orders for a Spearman and a Stone fishing boat within the shared window. Production can finish later. `first_party_ms` is the first dispatch of the seven-soldier Stone raid. A blank means no qualifying event was observed by the cutoff. Ordinary raids use a different decision and do not count here.
- With `EE_AI_EXP=deposits,spending`, `metal_loads` counts gold and iron deliveries and `bonus_loads` counts those with a positive bonus. Compare `gold_credited` and `iron_credited` with their `_carried` columns for the amount gained. These fields stay blank when that seat has no deposit trace. The `enemy_` columns use the same rules for the opponent.
- `fishing_food` counts the food credited on deliveries from fishing boats, including upgraded classes. It is part of `food` and `gathered`. It stays blank without a deposit trace or if a food delivery lacks its source class. Use `lost_boats` alongside this measure. The surviving fleet can account for much of the food.
- `lost_land` and `lost_boats` split the worker count. The runner checks both worker and army death totals against the log samples. `land_off_map` counts land removals with both coordinates at −10000. Upgrading a settlement can produce these entries even when the worker still has a previous attacker on record. `land_combat_deaths` counts land citizens attributed to the opposing player after excluding those removals. Animals and other causes also contribute to total losses. All recorded removals still count toward replacement cost. Building losses can include refunded, abandoned foundations.
- `lost_farms` (including robotic farms), `lost_granaries`, `lost_settlements`,
  `lost_temples` and `lost_other_buildings` split `lost_buildings` using
  the AI's `unit_lost` notifications. The runner resolves class numbers
  using `data/db/dbobjects.csv`. It leaves all five fields blank for a
  seat if the total disagrees with the game samples. An AI update can
  deliver an event just after the sample cutoff. Farms can account for
  many losses when one Granary and its surrounding fields fall. The
  notifications do not distinguish completed buildings from foundations
  or establish the net cost, so these counts do not change the exchange
  or production figures.
- `military_exchange` is enemy military replacement cost less local military replacement cost. `net` subtracts worker, support and military replacement costs from income. `net_advantage` is the local net less the opponent’s net. These values use list prices, including for discounted spearmen. They exclude buildings, downtime and foregone production. Check remaining army, strength, income and worker losses as well.
- `dog_scouts` counts dogs assigned to exploration, including any supplied
  at the start. `iron_storage_orders` counts orders for a drop site at an
  iron patch. Some orders can be interrupted. `temple_starts` counts
  construction starts. `raids_sent` and `largest_raid` count dispatches
  and the size of the largest group. `siege_responses` and `retreat_covers`
  count orders against siege weapons and orders to cover fleeing workers.
  One threat can draw several orders. Zero means there were no matching
  trace messages, including on versions that lacked that trace.
- When a game times out, `cap_sample_ms` gives the time of its last
  regular sample. `cap_epoch` gives the age at that point.
  `cap_workers`, `cap_boats`, `cap_buildings`, `cap_army`
  and `cap_strength` describe what survived then. The opponent has the
  corresponding `enemy_cap_` fields. These stay blank for games that end
  before the limit. A lone survivor can keep a game going after the town
  is gone. Use these counts to interpret timeouts, even in a report with
  `--at-seconds`. The ordinary columns still use the shared cutoff.
- `iron_repeat_orders` counts each iron storage order after the first on
  the same building tile for that player. `iron_max_site_orders` is the
  most orders for any one such tile, including its first order. Both
  fields are blank if an order lacked coordinates. Rebuilding a destroyed
  drop site also counts as a repeat. Check `build.stalled` at the same
  coordinates in the game log before concluding that a site was blocked.
- Divide the total `iron_distance_sum` by total `iron_distance_samples`
  for the approximate distance from a worked iron patch to its nearest
  drop site. The trace rounds the mean at each snapshot. The report
  weights it by the number of miners sampled. `iron_far_samples` counts
  individual observations beyond the configured drop distance, normally
  six tiles. Actual walking routes can be longer. These columns are blank
  for logs without distance snapshots.
- The four `land_combat_*` distance columns split `land_combat_deaths` by the distance
  printed in the trace. The first three cover 0–12, 13–24 and 25 or more tiles
  from the AI's town at the time of death. The distance rounds down. The actual
  militia decision uses squared distance at the time of the attack. Missing
  positions or town locations go into `land_combat_unlocated`.
- `copper_plus_samples` counts 30-second observations from each seat's own
  arrival in Copper through the paired cutoff. `no_workers_samples` counts
  observations with no land workers. `no_strength_samples` counts zero
  combined hit points times attack for non-worker, non-building units.
  A scout or support unit can keep the army count above zero at those times.
  `low_metal_samples` counts observations with no gold or iron gatherers
  and less than 30 of each metal in stock. These are the list-price metal
  costs of a Simple Bowman and a Spearman. Discounts and units already in
  training can change what a player can field. `no_strength_low_metal_samples`
  counts both problems together. Compare these counts with the denominator
  since earlier advances can give a player more time in Copper and later ages.
- `cap` means time ran out with the game still in progress. A resource or army lead at the cap does not award a win.

### Checking a change in both seats

Use the [two-seat comparison](CLASSIC_WORKER_TESTS.md#changing-the-other-seat)
when both control players use the same Classic scripts. Supply
one additional game per seed with `--candidate-seat 2` to
`territory_rows.py --swap` alongside the original bank. It
reports the changed player first, pairs the samples across all
three games and keeps the outcome of each full game.

### Reuse completed games

When testing another opening on the same maps, pass `--reuse` with the earlier bank directory. Give the new experiment a fresh output path. A previous candidate can serve as the new control if its inputs match. Repeat `--reuse` to search multiple banks.

```sh
export EE_AI_EXP=deposits,spending
python3 -I tools/classic_ai/local_bank.py build/sim/openings-followup \
  --seeds 35 38 57 63 --candidate build/sim/followup/classic_lua \
  --seconds 2700 --jobs 2 --reuse build/sim/openings
```

The runner checks both sides of each previous pair for the same seed, executable, game data, settings, purchases file, time limit, manifest and staged Lua files. It copies the raw match files and recalculates measurements in the new directory. An unmatched game runs normally. A short pilot cannot supply the control for a longer game. The usual paired checks still compare the map, actual purchases and opponent before scoring. The console identifies every reused match.

## Isolate the berry drop-off

```sh
python3 -I tools/classic_ai/forage_probe.py build/sim/berry-placements --jobs 2
```

The [fixture](../../tools/classic_ai/pilots/forage.lua) holds the other player idle. Six workers start on the same bush at (79,79) at three minutes, after constructing one Town Center. Only its location varies. The probe checks six gatherers, two buildings, the destination of each 15-food deposit, worker losses and total credited food. Movement counts changes in sampled tile position about once a second. Per-minute output comes from complete intervals between deposits by the same worker. The credit totals also include partial cycles at the boundaries.

The five placements produced these results between minutes 5 and 40. The two edge placements had no observed tile changes across 12,318 worker samples each.

| Town Center | Tile | Tile changes | Mean cycle, seconds | Food/min for six | Food credited |
|---|---|---:|---:|---:|---:|
| By the iron | 80,75 | 324 | 142.24 | 37.96 | 1,350 |
| One-tile gap | 77,76 | 93 | 133.68 | 40.40 | 1,470 |
| Corner | 77,77 | 81 | 133.26 | 40.52 | 1,470 |
| North edge | 79,77 | 0 | 129.47 | 41.71 | 1,530 |
| West edge | 77,79 | 0 | 129.47 | 41.71 | 1,530 |

At the west edge, the player’s placement, the six gatherers delivered food 9.9% faster than at the iron site and 2.9% faster than at the corner. A full game also changes crew size, food sources, enemy activity and technological improvements. This experiment isolates only the effect of that drop-off.
