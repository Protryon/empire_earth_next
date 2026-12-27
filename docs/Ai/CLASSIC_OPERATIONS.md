# Classic operations and purchasing experiments

[Before and after shared strategy](CLASSIC_ARCHITECTURE_RESULTS.md)
compares the defaults with both earlier policies across 32 maps,
including 16 fresh maps and an audit of home recalls.

[Player strategy](../../data/ai/classic_lua/strategy.lua) owns the
schedule, choice of enemy and decisions to reinforce, dispatch, pause or
abandon an operation. [Dispatch](../../data/ai/classic_lua/dispatch.lua)
maintains the shared picture of home threats, unsafe work and retired
objectives. [Purchasing](CLASSIC_PURCHASING.md) decides what to fund for
the player. New tactical code can report a missing capability or a vacancy.
It must not spend.

## A player step

1. Read events, injuries and sightings. Refresh the home alert and cancel
   stalled objectives. A first town without a working economy has its own
   bootstrap path.
2. Forecast resource needs before assigning workers. Keep the amount
   needed for an epoch, unit costs and the standing army's resource
   weights in purchasing. Economy assigns actual jobs and routes.
3. `direct_forces` orders counter-siege movement, updates the army picture,
   evaluates large pushes and raids, assigns available troops to vacancies,
   schedules reinforcement and decides whether to attack. It checks
   landings separately. A home alert blocks new expeditions. Already
   committed troops still need orders, including withdrawals.
4. Army and sea code form and move the selected units, steer around
   threats and react to the local fight. A raid can raid a mine. A push
   tries to take the defended town. A scheduled army can assemble across
   multiple training buildings. These are different commitments.
5. Purchasing reconciles missing slots, accepted training and baseline
   requests. The resulting queue can be audited once per player.

The scheduler keeps the due time of a postponed attack. A home alert
must not become a permanent veto on rebuilding the economy.

## Reading a game log

```sh
python3 tools/classic_ai/operation_report.py game.log --seat 1 --from-ms 3600000
python3 tools/classic_ai/purchasing_report.py game.log --seat 1 --from-ms 3600000
```

The first command reads `classic_lua strategy.operation` in a playtest log
or duel trace. A state is reported on change and repeated after about a
minute. Count time until the next state, merging repeats. The two clocks
overlap. A minute can be both an active raid and a wait for a push. Use
`--until-ms` to supply the exclusive end of a known complete interval.
Otherwise the report stops at the last operation record. Split reloaded
games before comparing.

| State | What to check |
|---|---|
| `timer`, `unavailable` | Age, start delay, cooldown or absence of a town |
| `home`, `alarm` | Defense alert or recent evacuation |
| `pool`, `muster` | Free troops and availability after discarding lost or transported units |
| `target` | Known, reachable objectives, including retired sites |
| `strength`, `epoch`, `citizens` | Estimated resistance or progress compared with the known enemy |
| `reserve`, `cover` | Troops needed at home or to replace a returning column |
| `push`, `raid` | The other operation holds precedence |
| `sent`, `active` | Actual dispatch count, then movement or fighting |
| `returning`, `released` | Withdrawing, then freeing the survivors |
| `nowhere`, `return_timeout` | No destination or a push still returning five minutes after withdrawal |

The second command summarizes purchases and deferrals. A long wait for
troops does not establish a lack of resources. Look for a staffing or
priority problem before relaxing a reserve.

An active raid usually blocks the large push. If both target
the same opponent, strategy can send the push while keeping
a separate guard at home. It checks the departing army's cost,
combat power, available producers and home guard. A withdrawing
raid still blocks the push until released. Look for
`strategy.reinforce` and the raid ID at the time of departure.
See [the conditions and measured outcomes](CLASSIC_CAMPAIGN_BUDGET.md#reinforcing-a-raid).

See [choosing battles](CLASSIC_CAMPAIGN_BUDGET.md#which-battles-to-take)
for current launch margins, how to read `army.push look` alongside a
departure, and paired measurements of pressure and replacement cost.

For a town assault, read `army.push look` for the estimate and
`army.push sent` for the departing roster. The estimate resolves
upgraded IDs once per soldier. It filters dead units, garrisons and
converts even if a convert is still visible. Reviewing a possible
assault does not edit the original group. On departure, the old ID
of a selected soldier is updated and removed from its previous group.
An `army.swap` record lets later combat reports follow the upgrade.

Both `army.push sent` and `army.raid sent` include the number of
ranged field guns as `guns`. For a separately ordered land army
use the class names in `army.march`. The [departure and battle readers](CLASSIC_CAMPAIGN_BUDGET.md#scheduled-land-armies)
distinguish these three uses of a soldier.

## Training experiments

[Four-map records](results/classic_purchasing_trials.csv) use 2932 and
2935 with High resources and 2943 and 2939 with Low. Each pair plays the
same opponent on the same map from Prehistoric. The three-hour runs all
reached the limit. The `share` rows compare 347445c050 with 38c8728822.
The other rows compare each trial with 38c8728822. Entries show the
paired mean followed by the median, rounded to a tenth where needed.

| Change | Deposits | Own citizen deaths | Enemy citizen deaths | Military exchange | Army | Raids |
|---|---:|---:|---:|---:|---:|---:|
| Share priority by quantity | +8,459.8 / +8,041 | +15 / +17 | −94.3 / −79.5 | −3,471.3 / −2,235 | +7.8 / +0.5 | −6.5 / −8.5 |
| Count fielded troops toward the training queue | −11,655.5 / −9,656.5 | +18.8 / +17.5 | −15 / +8.5 | −8,638.8 / −9,387.5 | −92.5 / −102.5 | −5.8 / −7 |
| Prioritize raid vacancies over routine orders | −1,678.5 / +360.5 | +3.5 / +1.5 | +23.5 / −3 | −97.5 / −557.5 | +28.3 / +23 | 0 / +0.5 |
| Spend against forecast income | −4,051.5 / −2,321 | +10.5 / +12.5 | +33 / +15 | −5,715 / −5,417.5 | −19.8 / −30 | −2.5 / −2.5 |

**Shared orders.** A requested guard could be covered by an ordinary
order yet still wait behind siege. Let exactly the shared quantity
inherit the guard's position in the queue. This changes real orders.
For example, on 2943 the first different command at 2,660,961 ms trained
a spearman in place of a bowman. There was no change on 2932.
The quantity rule is retained for consistent priority. Its impact on
combat deserves separate testing.

**Replacement rate.** Counting fielded soldiers against the slower
training target cut military exchange, deposits and army on every map.
Keep that target tied to pending orders and paid training. The faster
standing force rule already counts troops in the field.

**Raid priority.** More troops survived or were trained by the cutoff.
There was no mean gain in raids. One map accounted for most of the gain
in citizen kills. Leave the routine queue ahead of these vacancies.

**Forecast income.** Estimate spendable resources from the lower of the
recent one- and three-minute rates. Allow an idle producer one qualifying
unit per ten seconds if the resources spent can be replaced at least
30 seconds before the limiting resource arrives. The rule authorized
204 purchases across the four games. That count does not measure the
net change in units bought. The mean final epoch fell by 0.75. Keep the
normal reserve.

To rerun a trial, export 38c8728822 and apply one of the
[three patches](../../tools/classic_ai/pilots/purchasing/) to that copy.
Use `owned.patch`, `raidfirst.patch` or `slack.patch` respectively. Each
patch is independent. None of the three is enabled in normal play.

## Sixteen maps

[Full records](results/classic_orders.csv) compare the released central
purchaser with the shared order change and the first strategy extraction.
Use the [same runner, PGO build, assignments and opponent](CLASSIC_PURCHASING.md#reproduction)
with 7066b0eb6e as `purchases` and 8abc081c79 as `orders`. Each pair
uses its last common complete sample. Shorter games change that cutoff,
so the control means can differ from the earlier panel.

Classic won four games in each arm. One limit became a loss on 2936.
The other 15 outcomes were unchanged. There were no new departures
during an alert, revisits near retired objectives or immediate returns.
Releases for stalled objectives went from 33 to 32.

| Measure | Control mean | Orders mean | Mean change | Median change |
|---|---:|---:|---:|---:|
| Raids sent | 19.94 | 17.88 | −2.06 | −2.5 |
| Buildings lost | 34.94 | 41 | +6.06 | 0 |
| Own citizen combat deaths | 67.56 | 79.13 | +11.56 | 0 |
| Enemy citizen combat deaths | 196.38 | 165.19 | −31.19 | −2 |
| Military exchange | 4,831.25 | 4,688.75 | −142.5 | 0 |
| Own deposits | 142,335.81 | 145,231.69 | +2,895.88 | +835 |
| Net deposit advantage | 31,649.19 | 29,544.63 | −2,104.56 | 0 |
| Workers | 140.56 | 137.31 | −3.25 | +1.5 |
| Army | 123.38 | 121.69 | −1.69 | 0 |
| Epoch | 6.38 | 6.5 | +0.13 | 0 |
| Food delivered | 58,285.19 | 60,957.06 | +2,671.88 | +631.5 |
| Wood delivered | 33,873.88 | 34,381.69 | +507.81 | 0 |
| Stone delivered | 8,895.38 | 8,665 | −230.38 | −88 |
| Gold delivered | 20,204.63 | 20,096.94 | −107.69 | 0 |
| Iron delivered | 21,076.75 | 21,131 | +54.25 | +101 |

Nine maps increased deposits, largely through food. Two sent more raids.
The median military exchange was unchanged and there were losses in
both citizen pressure and building protection. The 14 common Bronze
times were a quarter of a minute later on average and unchanged at the
median. One fewer game reached Bronze by the common cutoff.

Across 2,597 post-Bronze reports, the mean unpaid counts were 28.80
ordinary, 6.50 defense, 0.97 siege and 12.25 raid. Holding gold for the
epoch explained 28.11% of sampled pending units. Iron reserves accounted
for 24.82% and food 5.67%. Outright shortages of gold and iron accounted
for 15.87% and 13.70%.

On the four screening maps, moving scheduling to player strategy in
8abc081c79 left the 50,600 tick records and all economy CSVs identical
to 38c8728822. Splitting decisions from movement and adding the operation
records in 3b00f97113 also preserved all four traces of simulation ticks
and the economy. From Bronze to the common cutoff, pushes spent 36.0%
of the time waiting for strength, 19.0% blocked at home and 13.2%
assembling. Raids spent 41.0% active, 14.1% behind a push, 12.9% held
at home, 10.5% assembling and 7.1% held to cover a return. No wait for
the minimum home reserve appeared in this four-map screen.

## Returning an army

A push owns its survivors while they head home. Strategy now gives them
up to three minutes to follow a waypoint and two more to return directly.
At the deadline, it releases the survivors without stopping their current
move. A future push still has a cooldown. A force too small after setting
aside the home reserve also leaves the raid slot open.

On 2941 the tested seat sent 48 troops at 7,685,711 ms and ordered 27
back at 8,022,239. The old force kept the slot through the three-hour
limit. With a deadline it released 20 survivors at 8,322,857 and a
37-unit raid left 4,104 ms later. Raids rose from eight to 13. The
opponent finished with six soldiers and 55 workers, down from 35 and
100. Own citizen combat deaths fell from 23 to 22. Both games timed out.
[The trade measurements](CLASSIC_EXCHANGE.md) describe the cost.

On 2947 a force of 20 needed to leave four at home and still send 20.
It held the raid slot for 6.3 minutes. Deferring that hold until the
force clears the reserve removed the block. No raid was otherwise ready
in that interval.

[Sixteen pairs](results/classic_return_deadline.csv) use the same
runner as above, c0499632ad as `pipeline` and 770d1320b5 as `field`.
Only 2941 changed. The other 15 matched on all 171,372 ticks and economy
files. Moving replacement choices to purchasing and return scheduling
to strategy after f9b9969637 preserved all 46,746 ticks and economy files
on the four targeted games. With both seats running `field`, reloading
2941 at 2,473,800 and 4,229,231 ms matched the next 4,134 and 2,072
ticks respectively through 6,000,791 ms.
