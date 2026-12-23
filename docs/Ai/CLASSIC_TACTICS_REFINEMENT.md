# Classic tactics after militia promotion

Classic now uses the [pilot](CLASSIC_TACTICS_PILOT.md) militia policy from
Copper onward. Soldiers are considered in distance order from the victim,
breaking ties by unit ID. With at least two available, keep adding soldiers
until at least two are selected and their combined HP times combined attack
meets the existing 1.5x threshold, or the roster runs out. The existing
citizen fallback still applies. Only dispatched soldiers receive a new
20-second group lock. The diagnostic is now `militia.dispatch`.

## Results

Keep militia in Classic and leave the four refinements experimental.
Every game hit its time cap. The table sums changes from the unchanged
same-seat control across eight games per row. Balance is income less
replacement costs relative to the opponent. Deaths count own citizen
losses. Army and economy use the actual final position. Actions count
orders, except for focus where they count calls that changed a target.

| Policy | Actions | Resource balance | Military exchange | Deaths | Army | Economy |
|---|---:|---:|---:|---:|---:|---:|
| Focus fire | 15 | +2,105 | +1,180 | -2 | -18 | -236 |
| Screen on contact | 0 | 0 | 0 | 0 | 0 | 0 |
| Screen on march or contact | 6 | +3,800 | -1,570 | +3 | -32 | -3,037 |
| Withdrawal to a nearby site | 1 | +1,542 | +560 | -10 | +1 | -4,208 |
| Withdrawal with local fallback | 40 | +6,476 | -2,750 | +15 | -12 | -10,307 |
| Fleet regrouping | 3 | +15 | 0 | 0 | 0 | +35 |

- Focus changed targets only on seed 18, in both seats. The smaller
  surviving army had 182,311 more strength in aggregate. The larger
  [focus trial](#focus-fire-confirmation) below reversed the balance gain.
- All six screen orders came from player 2 on seed 16. The positive
  balance coincided with lower own army strength and a weaker economy.
- The single site withdrawal survived without gaining health. In the
  broader trial, 20 of 40 withdrawals ended alive and none finished with
  more HP. Seed 16 alone contributed +7,933. The remaining seeds combined
  lost 1,457. Survival at release does not establish a rescue.
- Restricting fleet regrouping to scouting and hunting produced no orders.
  Guard duty accounted for 472 of 516 sampled fleet states in the repeated
  controls. Including quiet guard duty produced two joins on seed 15 and
  one on 17. Final naval counts were unchanged.

See the [land scorecard](results/classic_refined_land.csv) and
[fleet scorecard](results/classic_refined_fleet.csv) for both sides. The simulator
uses the same game code as the pilot. Scoring uses the Rust branch tools
at `7339c97869`. All four Continental checkpoints replayed exactly.
Each Small Islands control produced four identical normalized traces.
There are four independent seeds per map set. Second passes reuse those
seeds for diagnosis and need independent confirmation.

## Focus fire confirmation

**Reject the current focus patch.** The unchanged candidate played both
seats on seeds 20–31 against Classic with promoted militia dispatch.
All 12 Copper saves replayed exactly. Relative to the same-seat control,
resource balance improved on three paired seeds, fell on seven and tied
on two. The total was −16,515. Removing the worst seed (20) still leaves
−7,478. The two decisive games retained the same winner on seed 27,
where targeting never changed. The other 22 games hit the 90-minute cap.

| Change across 24 games | Total |
|---|---:|
| Military exchange | +6,410 |
| Own income | −8,600 |
| Own citizen deaths | +112 |
| Enemy citizen deaths | −71 |
| Own surviving citizens | −73 |
| Own surviving army units | +40 |
| Own final military strength | −45,656 |
| Own final economy | −16,528 |

See the [matched positions](results/classic_focus_positions.csv) and
[target changes](results/classic_focus_coverage.csv). Of 618 fight calls, 480
involved multiple raiders. Focus changed 367 defender assignments across
100 calls in 14 games. Of those calls, 49 had only citizens, 50 had mixed
defenders and one had only soldiers. These are assignments, not confirmed
shots or unique units. Mixed calls do not identify which defenders switched.
Seed 29 alone supplied 189 assignments. To isolate the effect of soldier
targeting, keep citizens on nearest targets and count redirects by unit type.

Reproduce with a fresh output directory using the same release build,
open data and benchmark tools at `7339c97869`.

```powershell
$dir = "build/focus-repro"
$bank = "build/sim/focus-repro"
New-Item -ItemType Directory -Path "$dir/classic_lua"
Copy-Item data/ai/classic_lua/militia.lua "$dir/classic_lua/"
git apply --directory=$dir tools/classic_ai/refine_focus.patch
if ($LASTEXITCODE) { throw "Focus patch failed" }
$common = @($bank,"--exe","build/rust/release/ee-sim.exe","--data","open","--jobs",8,"--seeds") + (20..31)
python -I tools/classic_ai/copper.py @common
python -I tools/classic_ai/copper.py @common --verify
python -I tools/classic_ai/copper.py @common --name focus --candidate "$dir/classic_lua"
$arms = @("$bank/verified","$bank/focus")
python -I tools/classic_ai/exchange.py @arms
python -I tools/classic_ai/hospital.py @arms --common-time
python -I tools/classic_ai/scorecard.py @arms | Set-Content -Encoding ASCII "$dir/positions.csv"
python -I tools/classic_ai/focus_score.py @arms | Set-Content -Encoding ASCII "$dir/coverage.csv"
```

## Soldier-only focus fire

**Keep nearest-target behavior in production.** The soldier-only overlay
changed one assignment in 24 games. Out of 536 militia fights, 420 had
multiple raiders and 267 of those included soldiers. The single redirect
was on seed 23 in player 3's seat at 3,346,125 ms. Eight soldiers and
15 citizens faced 14 raiders. Citizens always retained their nearest target.

That game accounted for the full +3,458 resource balance change, +1,495
military exchange and four fewer citizen deaths. It also lost ten more
buildings and ended with 776 less economy. Eleven paired seeds tied.
The winner on seed 27 stayed the same in both seat assignments. The other
22 games reached the cap. One change gives too little evidence to promote.

The [positions](results/classic_soldier_focus_positions.csv) and
[coverage](results/classic_soldier_focus_coverage.csv) use the same verified
checkpoints and release executable as the 12-seed focus confirmation.
Scoring includes the benchmark updates at `e2dde7942f`. The
`multiple_with_soldiers` count includes fights without a second target in
range. The defender composition columns describe the whole call.

Reuse the confirmation bank above. Run from the repository root with
Lua 5.5 for the mixed-defense checks.

```powershell
$dir = "build/soldier-focus-repro"
New-Item -ItemType Directory -Path "$dir/classic_lua"
Copy-Item data/ai/classic_lua/militia.lua "$dir/classic_lua/"
git apply --directory=$dir tools/classic_ai/refine_soldier_focus.patch
if ($LASTEXITCODE) { throw "Soldier patch failed" }
lua tools/classic_ai/militia_tests.lua "$dir/classic_lua/militia.lua"
python -I tools/classic_ai/copper.py @common --name soldiers --candidate "$dir/classic_lua"
$arms = @("$bank/verified","$bank/soldiers")
python -I tools/classic_ai/exchange.py @arms
python -I tools/classic_ai/hospital.py @arms --common-time
python -I tools/classic_ai/scorecard.py @arms | Set-Content -Encoding ASCII "$dir/positions.csv"
python -I tools/classic_ai/focus_score.py @arms | Set-Content -Encoding ASCII "$dir/coverage.csv"
```

## Independent experiments

Each patch changes one behavior against that baseline. None is enabled in
the production scripts.

- **Focus fire** reserves nominal damage within one militia call. A defender
  can finish a wounded raider or concentrate on an existing target in range.
  Otherwise the nearest-target fallback applies. Army flags are unchanged.
- **Screening** (`screen`) moves exposed ranged units behind a healthy melee guard
  relative to a visible soldier. It checks reachability, leaves firing
  units alone and reevaluates each eligible group at most every four seconds.
  The second pass (`screen2`) also orients on the march destination outside
  combat when no soldier is visible and allows a move of up to 12 tiles.
- **Withdrawal** (`withdraw`) requires recent damage, three nearby healthy allies and
  a reachable destination with no nearby visible armed enemies. It prefers
  a hospital, then a rally point, over four and at most twenty tiles away.
  Only one unit per attacking group can be recovering. It leaves the hold
  at 90% health or after twenty seconds.
  The second pass (`withdraw2`) also accepts a critically wounded soldier
  first observed at 25% health or less. If there is no hospital nearby it
  takes a short step toward the rally point, checking for armed enemies
  within six tiles of the destination.
- **Fleet regrouping** uses the densest six-tile cluster, breaking ties
  toward the destination. Between hunt, scout or guard orders, idle ships trailing
  on the same body of water can rejoin. This also applies while guarding near home. The original retreat rule remains.

## Reproduce

Use the release simulator and open data. Run from the repository root with
fresh output directories. Rebuild the Copper saves with both seats using
the promoted militia policy. The old pilot saves and naval controls use
different scripts.

```powershell
$exe = "build/rust/release/ee-sim.exe"
$root = "build/sim/refined-repro"
$bank = "$root/bank"
$common = @($bank, "--exe", $exe, "--data", "open", "--seeds", 16, 17, 18, 19)
python -I tools/classic_ai/copper.py @common
python -I tools/classic_ai/copper.py @common --verify
foreach ($name in "focus","screen","screen2","withdraw","withdraw2","fleet") {
    $dir = "$root/$name"
    New-Item -ItemType Directory -Path "$dir/classic_lua"
    $files = switch ($name) {
        "focus" { "militia.lua" }
        "fleet" { "sea.lua" }
        default { "army.lua" }
    }
    foreach ($file in $files) { Copy-Item "data/ai/classic_lua/$file" "$dir/classic_lua/" }
    git apply --directory=$dir "tools/classic_ai/refine_$name.patch"
    if ($LASTEXITCODE -ne 0) { throw "Patch failed for $name" }
    if ($name -ne "fleet") {
        python -I tools/classic_ai/copper.py @common --name $name --candidate "$dir/classic_lua"
        if ($LASTEXITCODE -ne 0) { throw "Trial failed for $name" }
    }
}
$arms = @("$bank/verified","$bank/focus","$bank/screen","$bank/screen2","$bank/withdraw","$bank/withdraw2")
python -I tools/classic_ai/exchange.py @arms
foreach ($arm in $arms[1..5]) {
    python -I tools/classic_ai/hospital.py "$bank/verified" $arm --common-time
}
python -I tools/classic_ai/scorecard.py @arms | Set-Content -Encoding ASCII "$root/land.csv"

python -I tools/classic_ai/pair.py "$root/mirror"
python -I tools/classic_ai/pair.py "$root/duel" --candidate "$root/fleet/classic_lua"
$nav = @("--seeds","12,15,17,33","--data","open","--exe",$exe,"--game-seconds",1500,
    "--start-epoch","#10","--sim-arg=--lobby","--sim-arg=181=#4","--sample-seconds",30,
    "--sizes","Small","--maps","Small Islands","--difficulty","Hard","--cheats","none",
    "--engine","classic_lua,classic_alt;classic_alt,classic_lua")
python -I tools/sim_bench.py @nav --name refined-aa --jobs 8 --repeat 2 --ai-scripts "$root/mirror"
python -I tools/sim_bench.py @nav --name refined-fleet --jobs 6 --ai-scripts "$root/duel"
$aa = "build/sim/bench/refined-aa"
$ab = "build/sim/bench/refined-fleet"
python -I tools/classic_ai/duel.py $aa --control
python -I tools/classic_ai/duel.py $ab
python -I tools/classic_ai/fleet_score.py $aa $ab | Set-Content -Encoding ASCII "$root/fleet.csv"
```
