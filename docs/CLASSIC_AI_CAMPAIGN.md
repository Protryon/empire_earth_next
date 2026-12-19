# Improving Classic through matched games

The target is the shipped `data/ai/classic_lua` player. Keep it playable offline and deterministic. Use accelerated games to find recurring mistakes, test one Lua change at a time and keep only improvements that transfer to unseen maps. Use [JEV](JEV.md) as an experimental reviewer of difficult choices. The first experiments can run without a service.

## 1. Rebuild the baseline

[AI research](AI_RESEARCH.md) §§8.98–8.99 found a real tradeoff. Faster advances and more farms helped progression, yet the mean final army on Small Continental fell from 56.3 to 54.7 in the last comparison. Small Islands reached Stone 2.3 minutes later. The reported 46–5–13 on 64 Small games was a scorecard classification. It does not establish 46 outright victories. Reproduce the symptoms on today's Rust engine before tuning.

Pin the executable SHA-256, source revision, staged data and AI hashes, full arguments, environment overrides, scoring revision and run IDs in a manifest per experiment. Keep both script trees immutable. Check that `--ai-scripts` loads the intended Classic change with a trace marker and that Age of AI and shared files stay identical. Run a no-change comparison through both paths first. Resolve any repeat mismatch before comparing policies.

Use Hard, balanced, two computers, 40 PT/s, Prehistoric start, no cheat sets and the default allied idle human. Match the same seed, map, size, opponent and seat order across versions. Swap computer seats on every seed. Identify Classic from the trace's `cp start` field, exclude p1 and check both engines. Classic still has `sees_all=1` and `fills_garrison=1` with `--cheats none`. Keep those rules fixed and report them.

## 2. Establish sustained capacity

Use local `tools/sim_bench.py --jobs` workers with isolated stages, one headless process per game. This smoke command presumes the local release binary and data tree. Use fresh names for new runs.

```sh
python3 -I tools/sim_bench.py --exe "$PWD/build/rust/release/ee-sim" \
  --data build/data-root --name classic-cal-b1 --jobs 16 --seeds 16-23 \
  --sizes Small --maps Continental --difficulty Hard --cheats none \
  --engine 'classic_lua,ageofai;ageofai,classic_lua' \
  --game-seconds 180 --sample-seconds 60
python3 -I tools/ai_scorecard.py build/sim/bench/classic-cal-b1 --key engine --score mixed
```

For sustained capacity, reuse staged slots and run the same 16 games at 8, 12 and 16 workers through 5,400 game seconds. Include dense late games. Compare end-to-end valid games/hour, game-only acceleration, tail latency, peak aggregate RSS, available memory, swap traffic and bytes/game. Check identical traces across concurrency levels. Measure startup separately. Test `--batch` only after verifying standalone equivalence. Disable caching during calibration.

This host has 16 CPUs and 60 GiB RAM, with about 22 GiB available and swap already full at preflight. Start with 6 GiB RAM and 8 GiB disk headroom. At 16 workers that allows roughly 1 GiB per process before orchestration overhead. Stop admitting games under sustained swap activity or pressure, or if projected output breaches the disk reserve. Keep summaries for all games and compress selected traces, including failures. Choose the fewest workers within 5% of best valid throughput. Estimate elapsed hours as uncached games divided by measured full-game throughput.

## 3. First experiment — a mine runs dry

Replay seeds 19, 39 and 50 from §8.99 in both seat orders for 90 minutes. Inspect `classic_lua/units.lua` around `claim_needed`. Currently a short resource with no gatherers can release the entire advance reserve. Distinguish temporary reassignment from permanent exhaustion. A permanent reserve cannot generate missing iron.

1. On reserve transitions record time, epoch request and cost, stock, gatherer counts, remaining safe sites, incoming workers, nearby threats, production purchases and reason for release. Measure time until income resumes, iron spent before Copper, army strength and citizen losses. Verify that tracing alone leaves state checksums unchanged.
2. If temporary gaps recur, try one change. For up to 60 game seconds protect the usual iron share when Copper is pending, iron is the only shortfall and a worker is heading to a safe iron site. Allow emergency defense, release on cancellation or timeout and prevent repeated renewal during one outage. Verify the worker signal exists before relying on it.
3. If there is no recoverable site, drop the grace-period idea. Separately test escorting a claim to the least exposed reachable mine against the current fallback. Count failed claims, worker deaths and time to first delivery. If the old failure disappears, rank current stalls by frequency and time lost before choosing a replacement.
4. Next investigate army replenishment after advancing, then early wood spending on Islands. Keep each change separate until its effect is measured.

## 4. Use JEV where the choice matters

[JEV's original proposal](JEV.md) starts with a new player advising Boom. For Classic, first build a local exporter and a replayable decision record. Sample 24 development positions split between successful recoveries and stalls. Include only information available to Classic at that tick. Hide future outcomes, seed labels and the original choice. Offer legal options such as release, hold briefly or send a guarded claim, with explicit costs and constraints.

Start with a local scripted reviewer. Before connecting JEV, verify service capabilities, data handling and budget. Request one bounded choice per position, validate it, and log the input hash, model and prompt versions, answer, cost and fallback. Invalid or missing answers retain Classic's action. Keep network calls outside the simulation. Never submit holdout positions.

Replay the unchanged action first and require identical checksums through the comparison horizon, including AI state and RNG. Until save/restore passes this test, rerun from the seed to a matching decision fingerprint. Force one legal alternative per replay, then return control to Classic. Compare 10-minute recovery and full-game results against the original and a simple hand-written rule. Count how often JEV picks the better branch and what it costs per useful suggestion. Turn repeatable gains into a small deterministic Lua rule that must pass the same tournament as any other patch.

## 5. Tournament and promotion

Use the same Age of AI opponent in both arms. Each seed per map costs four games, two versions × two seat orders. Use historical seeds only for development. The following counts include baselines before reuse.

| Round | Seeds | Maps | Games | Decision |
|---|---|---|---:|---|
| Screen | 16–23 | Small Continental | 32 | Did the intervention fire and improve recovery without a defense collapse? Include 39 and 50 separately as diagnostics. |
| Development | 2–33 | Small Continental, Medium Continental, Small Islands | 384 | Select one rule and freeze it. |
| Confirmation | 10001–10064 | Same three settings | 768 | One evaluation of the frozen rule. |
| Transfer | 20001–20016 | Same three settings against Boom | 192 | Check dependence on Age of AI. |

Reserve unused seed ranges before tuning and replace any already explored. After inspecting confirmation, retire those seeds for future selection. Reuse cached baselines only when the manifest matches. For a direct old-versus-new match later, first isolate both Classic implementations under distinct tested catalogue IDs. A normal Classic mirror runs one version twice.

Use explicit outcomes where available. Score a verified Classic victory as 1, defeat as 0 and a declared draw as 0.5. For unresolved games at 90 minutes use `tools/ai_scorecard.py`'s continuous mixed share (40% economy, 40% military, 20% tech). Report the composite, actual outcomes and unresolved count separately. Audit the idle human's effect on victory detection. Reject missing strength/value fields, script failures, timeouts and partial pairs. Preserve failed artifacts and rerun the matched block after diagnosing the cause.

Subtract baseline from candidate within each order, average orders, then weight the three settings equally. Bootstrap whole seed IDs with all associated games together for a 95% interval. Proposed promotion gates, fixed before confirmation:

- Gain at least 0.01 on the composite with a lower confidence bound above zero. Inconclusive results leave the incumbent in place.
- No setting drops more than 0.02, including transfer. Investigate any extra outright defeats, a greater than 5% army strength loss or a two-minute Stone delay before promotion. Report epoch reach rates alongside times to avoid hiding stalls.
- Require zero Lua errors, repeatable traces and no unexplained slowdown above 5%. Replay the biggest gains and losses. Log the hypothesis, patch, manifest, sample counts, intervals, regressions and keep/drop decision in AI_RESEARCH, including negative results.

## Pilot log — 2026-12-19

The local runner still referenced a removed port option. Commit `110de487a8` restores automatic selection in the local worker path. The pilot used the release executable with SHA-256 `09cbe2bc6909bc4618b6fdb09aa964731fce9e31ae654ace72300c20cbae85a2` and AI folder hash `673db156`.

- `classic-cal-a1` used the smoke settings with seed 19, two workers and two repeats. All four games finished. Both seat orders matched under the trace comparator (324 and 287 lines).
- `classic-cal-b1` finished 16 of 16 games in 32 seconds including staging. Sampling Linux process RSS every quarter second saw 16 concurrent processes, 3.48 GiB peak combined RSS and 20.12 GiB minimum system memory available. RSS can count shared pages more than once. Both seed 19 traces matched the two-worker run after excluding profiling timings. All 20 games reached 180 seconds with zero Lua errors.
- These are launch and determinism checks only. The first full-length jobs should be the six historical reproductions, then the sustained capacity comparison. No Classic behavior has changed and no JEV calls were made.

## Running the development screen

Use the release binary and hashes from the pilot for this series. A first implementation of local review is in `tools/classic_review.py`. It reads the existing minute traces, locates Classic by the engine start record and writes two local files. `classic-positions.json` contains the decision, current economy and choices. `classic-key.json` associates the position hash with the run, scripted suggestion, actual game outcome, population, army and epoch times. Do not use this exporter on confirmation games. No requests are sent to JEV.

```sh
python3 -I tools/classic_review_tests.py
python3 -I tools/sim_bench.py --name classic-baseline --seeds 16-23 --jobs 16 \
  --exe "$PWD/build/rust/release/ee-sim" --data build/data-root \
  --difficulty Hard --sizes Small --maps Continental --cheats none \
  --engine 'classic_lua,ageofai;ageofai,classic_lua' --game-seconds 5400 --sample-seconds 60
python3 -I tools/classic_review.py build/sim/bench/classic-baseline
```

Repeat the benchmark with a fresh name and `--ai-scripts /absolute/path/to/overlay`. The directory should contain just `classic_lua/units.lua` for the food experiment. Verify an unchanged file first. The folder hash includes the overlay even when the file is identical. Compare gameplay lines after checking the expected manifest header separately.

```sh
python3 -I tools/classic_review.py build/sim/bench/classic-candidate \
  --baseline build/sim/bench/classic-baseline
```

The comparison requires both engine orders and matching settings. Independently verify binary and script revisions. A single computer winner in the game's winner list counts even if the allied idle human also won. A time cap uses mixed share. Unknown or ambiguous outcomes stop the comparison. Average the two seat changes within a seed. This command reports descriptive changes only. Confirmation still needs the held-out design and seed-level uncertainty analysis above.

### What the first six reproductions changed

All six games reached 90 minutes. The old iron-release diagnosis did not recur in the minute traces. No sampled Stone advance had zero iron workers. A short release between samples would be invisible. The stronger signal was a lengthy delay before Stone when Classic played p2 on seeds 19 and 39. Changes in sampled assignments alone cannot establish a cause.

| Seed | Classic seat | Stone minute | Copper minute | Prehistoric samples advancing with ≤10 food workers | Final army |
|---|---|---:|---:|---:|---:|
| 19 | p2 | 71.9 | — | 49 | 0 |
| 19 | p3 | 25.2 | 46.9 | 1 | 81 |
| 39 | p2 | 64.1 | 83.6 | 56 | 74 |
| 39 | p3 | 27.0 | 48.0 | 0 | 64 |
| 50 | p2 | 26.7 | 54.0 | 0 | 79 |
| 50 | p3 | 28.4 | 48.8 | 0 | 28 |

Section 8.98 of the research log already tried lowering the unconditional citizen exemption to 35 workers and lost ground. Test a narrower intervention. While a Stone advance is ordered, at or after minute 20, with 35–49 workers and at most ten food gatherers, apply the usual reserve check to citizen purchases. Outside this condition retain the 50-worker rule. The development exporter uses the minute's citizen count as a proxy for the live worker count and prefers the first low-food sample per game. These samples support offline review and cannot establish the exact purchase tick. The test-only Lua marker records whether the conditional branch was visited.
