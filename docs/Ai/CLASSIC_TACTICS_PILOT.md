# Classic tactics pilot

This historical screen compares five separate candidates against Classic with worker recall.
All candidates are test overlays in `tools/classic_ai/tactic_*.patch`. The
production scripts were unchanged during this screen.
Militia was subsequently promoted. See the [follow-up](CLASSIC_TACTICS_REFINEMENT.md)
for trials against the updated baseline. The control and candidate share the same
libraries, game binary, database and lobby rules. Each candidate starts only
after its own player reaches Copper.

## Results

**Militia led on consistency.** It improved the resource balance on three seeds
and tied on one. Both seats are important. On seed 16 the change was
+17,968 in player 2's seat and -12,954 in player 3's seat. All five
policies were experimental in this round. All 40 candidate games hit the time cap and
none reported Lua errors.

These are total changes from the unchanged same-seat control over eight
games per policy. Positive balance favors the candidate. Negative citizen
losses mean fewer deaths. The seed counts combine both seats of each seed.

| Policy | Better / tied / worse seeds | Resource balance | Own citizen losses | Own army size | Own economy |
|---|---:|---:|---:|---:|---:|
| Militia | 3 / 1 / 0 | +9,640 | -45 | +45 | +10,625 |
| Focus | 2 / 0 / 2 | -2,189 | +1 | +16 | -9,665 |
| Screen | 2 / 1 / 1 | +12,543 | +34 | -45 | +2,374 |
| Withdraw | 2 / 0 / 2 | +7,421 | -54 | -29 | -1,644 |
| Fleet | 1 / 0 / 3 | -11,722 | -5 | +1 | -2,908 |

The [land scorecard](results/classic_tactics_land.csv) and
[fleet scorecard](results/classic_tactics_fleet.csv) include both players,
the matched cutoff, the actual result and every seed and seat.

- Militia trimmed 47 call-ups, leaving 947 soldier assignments available
  for other orders. A soldier can appear in several call-ups. The policy
  reached Bronze in one additional seat and lost no Bronze finishes.
- The formation rule issued six orders in four games. Seed 16 supplied
  9,819 of the 12,543 gain. The smaller surviving army and higher civilian
  losses make the aggregate gain hard to interpret.
- Withdrawal issued 121 orders. At the end of the hold 86 units were
  alive and 34 were gone, with one still pending. Releasing a unit does
  not prove it healed. Removing seed 16 changes the net gain to -1,567.
- Focus weighted militia volleys in 64 decisions. The group flag was
  repeatedly reapplied, producing 52,180 group trace entries. These
  count flag settings, not shots. Separate group targeting from militia
  volleys and reduce logging before another trial.
- Fleet reduced citizen losses but military exchanges worsened by 9,750
  resources. The paired duel score was 0.4662 against 0.5338 for Classic.
  Future tests should separate rejoining from local retreat decisions.

## Policies

- **Militia** sends the nearest soldiers until their summed health times
  summed attack meets the existing 1.5x requirement, keeping at least two
  defenders when available. Only the selected soldiers take the 20-second lock.
- **Focus** turns on the existing group focus rule for land attack and defense.
  Militia estimates a volley from defenders in range, favors finishing a
  wounded target and penalizes a raider already covered by that volley.
  The estimate omits armor and projectile travel time.
- **Screen** asks non-firing ranged units ahead of healthy melee troops
  to form three tiles behind the leading soldier. It checks reachability and
  reassesses every four seconds.
- **Withdraw** sends at most one wounded attacker every three seconds to a
  nearby hospital or home when three healthy allies are close. The health
  threshold rises from 35% to 55% after a loss of at least 20% of maximum
  health since the previous observation. The group releases its hold after
  20 seconds or at 90% health.
- **Fleet** measures local strength around the ship with the most nearby
  teammates. Ships outside support range get a separate rejoin order.
  A split group can wait up to 12 seconds before resuming its hunt. Retreat
  still calls the full fleet.

## Experiment

The release executable was built from the game code at `5951ffca65`. Bench
tools include the exchange and two-sided scorecard updates at `df52171848`.
The latter revision only changed tools and documentation. The Copper bank
used Hard Small Continental with no cheat sets and a 90-minute total cap.
All 16 checkpoints on seeds 16 through 31 replayed exactly. The comparison
uses the first four seeds (16 through 19), in both seats for each policy.
The fleet comparison uses Hard Small Islands, WW2 Deathmatch, a 25-minute
cap and seeds 12, 15, 17 and 33. The two unchanged seat orders and two
repeats produced four identical normalized traces per naval seed.

The independent sample size is four seeds per tactic. The two seats control
for starting position. Capped games are inconclusive for victory. The
resource balance is own income less replacement costs, minus the same
quantity for the opponent. The reported change subtracts the unchanged
control in that seat. The land scorecard uses the earliest game end across
the five runs per position. The fleet comparison uses the earlier end of
each matched pair. Army, citizen and economy snapshots use the last retained
minute sample. The two map sets have different time horizons and economies.

## Reproduce

Use the **pre-promotion** `data/ai` from `df52171848` in a separate
worktree with these pilot patches and `fleet_score.py`. Applying the militia
patch to the new baseline would duplicate the dispatch rule.
Use fresh directories for each run. The example below regenerates just the
four-seed pilot. For confirmation, change the seed list consistently for
the bank, verification and candidates. The Windows commands assume the
release binary and the open data tree.

```powershell
$exe = "build/rust/release/ee-sim.exe"
$root = "build/sim/tactics-repro"
$bank = "$root/bank"
$common = @($bank, "--exe", $exe, "--data", "open", "--seeds", 16, 17, 18, 19)
python -I tools/classic_ai/copper.py @common
python -I tools/classic_ai/copper.py @common --verify
foreach ($name in "militia","focus","screen","withdraw","fleet") {
    $dir = "$root/$name"
    New-Item -ItemType Directory -Path "$dir/classic_lua"
    $files = switch ($name) {
        "militia" { "militia.lua" }
        "focus" { "militia.lua"; "army.lua" }
        "fleet" { "sea.lua" }
        default { "army.lua" }
    }
    foreach ($file in $files) { Copy-Item "data/ai/classic_lua/$file" "$dir/classic_lua/" }
    git apply --directory=$dir "tools/classic_ai/tactic_$name.patch"
    if ($LASTEXITCODE -ne 0) { throw "Patch failed for $name" }
    if ($name -ne "fleet") {
        python -I tools/classic_ai/copper.py @common --name $name --candidate "$dir/classic_lua"
        if ($LASTEXITCODE -ne 0) { throw "Trial failed for $name" }
    }
}
$arms = @("$bank/verified","$bank/militia","$bank/focus","$bank/screen","$bank/withdraw")
python -I tools/classic_ai/exchange.py @arms
python -I tools/classic_ai/scorecard.py @arms | Set-Content -Encoding ASCII "$root/land.csv"

python -I tools/classic_ai/pair.py "$root/mirror"
python -I tools/classic_ai/pair.py "$root/duel" --candidate "$root/fleet/classic_lua"
$nav = @("--seeds","12,15,17,33","--data","open","--exe",$exe,"--game-seconds",1500,
    "--start-epoch","#10","--sim-arg=--lobby","--sim-arg=181=#4","--sample-seconds",30,
    "--sizes","Small","--maps","Small Islands","--difficulty","Hard","--cheats","none",
    "--engine","classic_lua,classic_alt;classic_alt,classic_lua")
python -I tools/sim_bench.py @nav --name tactics-aa --jobs 8 --repeat 2 --ai-scripts "$root/mirror"
python -I tools/sim_bench.py @nav --name tactics-fleet --jobs 6 --ai-scripts "$root/duel"
$aa = "build/sim/bench/tactics-aa"
$ab = "build/sim/bench/tactics-fleet"
python -I tools/classic_ai/duel.py $aa --control
python -I tools/classic_ai/duel.py $ab
python -I tools/classic_ai/fleet_score.py $aa $ab | Set-Content -Encoding ASCII "$root/fleet.csv"
```
