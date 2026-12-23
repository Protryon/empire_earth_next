# Classic overnight experiments

The starting point is Classic with Recall and the Copper militia dispatch at `e2dde7942f`. The simulator is the pinned release binary from the Recall hospital study. Its SHA-256 is `fd25e86376f80671aaefcd72ed309dec8a64abe083b20c244333ba339d3bb96f`. These trials isolate Lua changes on that engine. They do not benchmark newer fleet pathfinding.

The development bank has 16 played Prehistoric openings (32–47), restored at first Copper. Use Small Continental, Hard, no cheats and a 150-minute total game clock. Replay each unchanged control twice. Require equal tick traces, the right checkpoint digest and restored scripts and AI memory for both players. Test each candidate from both sides of every save. Keep the opponent unchanged. The fresh bank starts from Prehistoric on different seeds.

## First comparisons

| Name | Decision under test | Watch for |
|---|---|---|
| solo40 | Withdraw individuals at up to 40% health with worker guards and no group fallback | New militia baseline for comparison |
| solo50 | Same, up to 50% health, retaining the original guard trigger | More recoveries, fewer troops on the field |
| cover | Above 40% require at least three available armed groupmates above half health within ten tiles, at least as many as visible armed enemies within twelve | Worker exposure, early deaths and return fire |
| shortage | Shift up to four desired gatherer slots from a surplus over 600 to a staffed resource below 200 with the biggest immediate shortfall | Gatherer churn and delays to Bronze |
| drops | Shorten the distance threshold for new drop sites by up to three tiles at a safe mine with four or more gatherers | Excess construction and frontier losses |
| budget | With 60 citizens, 32 soldiers and no armed enemies seen within 30 tiles of town, protect at least 75% of a pending epoch's cost from military purchases | Slow reinforcement or stalled advancement |
| reserve | Keep a quarter of the raid pool at home, up to eight, and wait if an armed opponent is seen near town | Fewer attacks, exposed workers |
| flank | Prefer nearer reachable remembered settlements, granaries and town centers for a large push | Diverted attacks and losses to towers |

## Follow-up comparisons

- **buffer** tests the earlier spending decision. Starting two minutes into Copper or a later epoch, protect half the next epoch cost from extra land soldier purchases when there are at least 60 citizens, at least 24 soldiers, the standing target is met and no visible armed enemy is within 32 tiles of town.
- **timber** narrows the shortage adjustment. Move two desired slots from stone to wood only below 120 wood with at least 800 stone and enough margin over queued demand. The broader rule chose food as the donor on 6,996 of its 11,459 wood adjustments. These count changes in desired staffing and may leave actual staffing unchanged.
- **cohort** keeps raid size constant and selects the soldiers closest to the pool's center when its outermost soldier is over twelve tiles from that center. Preserve the original order of selected units. Check whether leaving distant troops behind helps the raid fight together.
- **intercept** uses the existing `tools/classic_ai/intercept.patch` directly on Classic to measure the effect of guards alone on this militia build.

All new behavior starts at the candidate's own Copper or later. The older assault, local defense and hospital eligibility checks still apply. A trigger log records evaluation and may precede later rejection. Compare checksums and commands before inferring a change in play.

## Reading the scores

Check wins, losses, caps, zero workers, zero strength and Bronze arrivals at actual game end. Count losses, income, damage and replacement costs up to each position's earlier finish, with worker and army snapshots through the same cutoff. See [scoring definitions](CLASSIC_AI_CAMPAIGN.md#check-survival-before-comparing-resource-exchanges). Combine seats per seed when counting improvements. A favorable resource balance alone does not qualify a policy for promotion. Keep development and confirmation results separate.

## Reproducing a variant

Run from the repository root. The helper makes only replacement Lua files and accepts multiple compatible policies in order. Use the same simulator and source revision for the entire bank. The standard Copper harness uses the current engine for opening generation. Replacing the historical openings or engine changes the benchmark.

```bash
tools/classic_ai/overnight/prepare.sh build/sim/trial-cover cover
python3 -I tools/classic_ai/copper.py "$bank" --seconds 9000 --seeds {48..63} --jobs 16 \
  --candidate build/sim/trial-cover/classic_lua --name cover
python3 -I tools/classic_ai/scorecard.py "$bank/verified" "$bank/cover" > cover.csv
python3 -I tools/classic_ai/hospital.py "$bank/verified" "$bank/cover"
```

The example assumes a previously captured and verified fresh bank. See [the Copper procedure](CLASSIC_AI_CAMPAIGN.md#primary-benchmark-from-a-played-opening) for setup.

## Development results

The 16 controls matched their repeats over 99,012 communication ticks. The unchanged player won four times, lost four and reached the cap 24 times across the two seats. There were 23 Bronze arrivals, five positions ending without citizens and seven without strength. These are repeated measures on 16 openings.

- [Development summary](results/classic_night_development.csv) gives each trial against the same seat in Classic. A positive change means more of that quantity, including deaths. The up and down columns count seeds after combining seats. The Bronze time difference is a mean over positions reaching Bronze under both policies. Negative means earlier.
- [Development positions](results/classic_night_development.positions.csv) alternates a verified row and a candidate row. Event counts end at the earlier finish in that pair. Different pairs may have different cutoffs. Use these differences against the paired controls, not raw totals from different time windows. The changed count covers reported outcomes, Bronze times and the main economic and military measures. Orders alone need not change those measures.
- Run `python3 -I tools/classic_ai/overnight/report.py PREFIX FILE...` with one two-policy scorecard CSV per trial, each from `scorecard.py VERIFIED TRIAL`. It creates `PREFIX.csv` and `PREFIX.positions.csv`. Net excluding best removes the single seed with the highest relative economic advantage.

### What changed

- **Hospital cover.** Versus Solo 40, the extra eligibility check coincided with changes on 32 p3 and 41 p3. Recoveries went from 36 to 45. On 41 p3 there were 13 fewer citizen losses but 50 more building losses and 11,441 less income. Do not generalize from the recovery rate alone.
- **Resource shortages.** The balance improved on ten seeds but lost 33,186 overall. On 37 p2 the player finished with four citizens and missed Bronze, losing 52,405 in income versus the control. Both the new win and the new loss were on seed 35. This motivated the narrower timber trial.
- **Mine drop sites.** Both additional wins came from caps, at 129.9 minutes on 35 p2 and 138.3 on 38 p3. Bronze arrivals rose to 25. Building losses rose by 157 and the overall exchange fell by 98,285. On 43 p3 the opponent finished with 163 citizens where it had finished with zero.
- **Pending epoch budget.** There were no trigger logs or measured changes. Classic already protects the full cost once the advance is ordered. The buffer follow-up tests the period before that order.
- **Home reserve.** Citizen deaths fell by 377. The reserve gained a win on 35 p2 and lost one on 46 p3. The balance improved on six seeds and worsened on nine. Seed 43 accounted for 58,869 of the 75,824 improvement.
- **Attack target.** The flank rule changed measured play in only two positions. Both seeds lost economic ground despite a combined 95,647 increase in military strength. Repeated evaluation of a potential target is not a dispatched attack.
- **Early withdrawal.** Solo 50 reached 90% health 47 times in 266 withdrawals. Cover reached it 45 times in 237. Solo 40 did so 36 times in 230. The respective counts dealing damage again were 44, 41 and 35. These are order outcomes. They do not count distinct soldiers rescued.
- **Worker guards alone.** Intercept had 247 fewer citizen deaths and one extra Bronze arrival. Its net advantage increased by 20,839, compared with 48,434 for Solo 40. Removing withdrawal also changes guard opportunities, so these differences do not isolate the value of healing.

## Fresh opening selection

Before scoring candidates on seeds 48–63, select four comparisons from the development results.

1. **Solo 40** had the best resource balance of the individual hospital policies and gained strength on seven seeds while losing it on one.
2. **Reserve** reduced citizen losses on ten seeds, but its positive total exchange relied heavily on one game.
3. **Drops** gained both wins and Bronze arrivals while losing substantial relative economic value.
4. **Combo** applies Solo 40 and Reserve together. Both affect the pool of available soldiers and their effects may overlap. Use `prepare.sh DIR solo40 reserve` to reproduce it.

Use both seats, the same simulator, 150-minute horizon, restored controls and policy files. These four comparisons test whether the development signals generalize. The other follow-up variants remain exploratory on seeds 32–47.

## Follow-up results

**Timber** gained two wins from caps and lost a win to a cap. Income fell by 58,168, citizen deaths rose by 17 and one more seat ended without military strength. The relative resource balance was up 2,269 with eight seeds on each side.

One timber position required a repair. At 5,199,875 ms on seed 32 p3, the opponent exhausted its Lua instruction budget mobilizing 115 workers against 47 raiders. The original run is excluded. Commit `4469f82969` batches roster updates in the same order. With the fix on both sides, the control matched all 7,251 samples, and two candidate retries matched each other to the cap. The first observed difference from the rejected run was at 5,200,125 ms. Removing this position changes the relative balance to −7,755 and leaves the win count unchanged. All other trials use the pinned scripts.

**Cohort** changed 14 positions, converted a cap to a win on 35 p2 and gained one Bronze arrival. Income improved on ten seeds and fell on three. Citizen deaths fell by 54. The economic advantage improved by 22,044 and remained positive after removing the best seed. This qualifies for a fifth fresh comparison, selected after the follow-up results and before any fresh candidate results. The outcome measures do not directly measure how tightly the units traveled.

**Buffer** produced 436 rate-limited log entries. Income increased by 71,256 and citizen deaths fell by 73, but there were 165 more building losses and military strength fell by 1,710,890. Two wins fell to caps, one cap became a win and another became a loss. Despite one extra Bronze arrival, the 23 paired arrivals averaged 12.6 seconds later. Reject this spending rule.

## Fresh results

The 16 new openings (48–63) matched over 104,473 communication ticks. Control results across the 32 seats were 4 wins, 4 losses and 24 caps, with 27 Bronze arrivals, 4 seats ending without workers and 5 without military strength.

The scorecards include two separate breakdowns of citizen losses from the periodic loss counters. Near, middle and far mean under 15 tiles from the town center, 15 to under 30, and at least 30. A missing center leaves distance unclassified. Attacker categories use the last attacker available when the loss is recorded. Unknown includes attackers the simulator can no longer look up. Worker totals include fishing boats. Detailed deaths and the last periodic count can cover slightly different times near the cutoff. Do not add the two breakdowns together.

**Solo 40** converted 52 p3 from a loss to a cap and 54 p2 from a cap to a win. There were 84 recoveries in 349 withdrawals and 81 instances of dealing damage again. The extra 201 citizen deaths break down as −4 near town, +202 in the middle band and +3 farther away. The attacker breakdown was +114 player, +12 Gaia and +75 unknown. On 63 p3 alone, deaths rose by 134, including 133 extra player-attributed deaths. Income there fell by 11,832 and the final worker count by 17. The deaths are concentrated outside the town center. These comparisons cannot show that a particular withdrawal caused them.

**Reserve** saved 85 citizens in aggregate, with losses improving on eight seeds and worsening on eight. The 52 p2 win became a cap. Two additional positions ended without military strength. Bronze was 94.9 seconds later on average and the economic advantage fell by 10,814. On 63 p3 the reserve also suffered 96 extra citizen deaths. Holding back a fixed quarter of the raiders did not reliably protect these workers.

**Drops** advanced 89.3 seconds earlier on the 27 paired Bronze arrivals and gained one arrival. Both sides of seed 52 went to caps. The military exchange improved by 31,135, while the broader balance fell by 92,611. Citizens suffered 125 extra deaths and building losses rose by 80. Seed 55 p2 alone had 243 extra citizen deaths attributed to player attacks. The extra Bronze arrivals in both banks merit a safer siting test, but the current distance rule loses too much.

**Combo** reduced citizen losses on 11 seeds and raised income on ten. Relative economic advantage improved by 64,009, despite worsening on nine seeds. Seed 57 contributed 46,989. One more army ended with zero strength, and one fewer economy ended with zero workers. Both sides of seed 52 reached caps. The 46 recoveries from 323 orders leave room for better routes and selection.

**Cohort** improved military strength on 13 seeds, down on two and tied on one. Land military deaths fell by 228 and building losses by 75. But damage dealt fell by 118,040. Opponents lost 203 fewer citizens and earned 25,747 more. Own net resources improved by 13,369 while the opponent gained 51,582, a relative loss of 38,213. A win replaced a cap on 54 p2 and a cap replaced a win on 52 p2. Army preservation did not translate into more wins.

### Do the policies work together?

For a direct comparison, run `scorecard.py verified solo40 reserve combo` from the fresh bank using the script's full path. Take the earliest finish across all four games for each seat. This shortens some windows compared with each separate trial. Below are changes from the same control across 32 seats.

| Policy | Citizen deaths | Income | Strength | Economic advantage | Healed / sent |
|---|---:|---:|---:|---:|---:|
| Solo 40 | +201 | −5,582 | +1,025,675 | +33,330 | 84 / 349 |
| Reserve | −72 | +5,112 | −219,114 | −2,811 | 0 / 0 |
| Combo | −132 | +9,133 | −1,052,900 | +63,717 | 42 / 294 |

The combination protected workers better in aggregate. Solo 40 alone earned two additional wins (5 versus 3). In both cases three seats lost. Treat the common-window strength gap cautiously because unit upgrades and a few very large armies can dominate the sum.

### Data and reproducibility

- [Fresh summary](results/classic_night_confirmation.csv) and [paired seat results](results/classic_night_confirmation.positions.csv) use each trial's own matched cutoff against the control.
- Local archives under `build/sim/classic-night/` contain the control and trial folders. Extract the matching `main-verified` or `fresh-verified` and trial archives into the same directory. Use `scorecard.py ROOT/fresh/verified ROOT/fresh/solo40 --tree ROOT/tree.csv` for a fresh comparison after extracting `method.tar.gz`. The method archive includes the pinned AI, overlays, prices and repaired and rejected timber traces. The rejected trace is diagnostic only. The historical checkpoints are under `build/sim/screen150/`. The fresh capture archive includes its checkpoint bank. Large local replay archives are excluded from Git.
- To reproduce the original policies from source, use the experiment tools from this report with the AI from `e2dde7942f`. For the repaired timber position use the AI from `4469f82969` on both sides before applying timber to p3. Recheck against the latest engine and scripts before enabling any new strategy.

## Decision and next experiments

The campaign scored 384 development and 160 fresh candidate games. Each bank has 16 independent openings with both seats tested. Twenty-four of the 32 control seats in each bank hit the time cap. A cap can hide a decisive advantage, so keep the full scorecard and avoid treating caps as draws. The fresh comparisons are a screen for promising policies, with limited evidence about win rates. Keep existing Classic behavior with the militia roster fix. No trial policy is enabled by default.

1. **Protect active work sites before withdrawing.** Start with Solo 40. On 63 p3 and 57 p2 log the attacked worker cluster, available defenders, incoming soldiers and the withdrawing unit's role. Block withdrawal when it would remove the last effective local cover. Compare against guards alone and Solo 40. Keep the existing obsolete and excess unit checks. Track repeated attacks after recovery and watch the 15–30 tile band.
2. **Use reserves on demand.** Release held soldiers once a threatened cluster has cover or the threat has cleared. Check whether this recovers the lost attack on 52 p2 while retaining Combo's lower worker losses. Track time from threat to interception and time from clearance to next raid.
3. **Make mine expansion pay for itself.** Estimate worker travel time saved and require recent safe access before construction. Cancel repeated rebuilding under attack. Inspect 55 p2 and keep Bronze timing, site losses and realized mining income together.
4. **Test pressure after grouping.** Log first contact, nearby attackers at contact and time spent idle between raids. Compare a bounded regroup delay against Cohort. Require that enemy worker losses and resource denial survive the change.
5. Use the named positions for diagnosis only. Recheck candidates from new Prehistoric openings, then extend capped pairs on the same game clock to test whether preserved armies convert into wins. Run on the current engine with newly verified controls before promotion.

## Worksite defense follow-up

Reuse the pinned simulator, scripts and Copper saves from seeds 48–63. This bank now serves as a diagnostic set because Solo 40's losses here informed the rules. Preserve the worker loss, military strength, income, exchange and building metrics. Compare the following against the original seats and against Solo 40 over common cutoffs.

- **Intercept** repeats the guards-only policy on this bank. It isolates how often a guard order changes the outcome without sending anyone to hospital.
- **Watch** changes Solo 40 after a successful intercept. A wounded soldier can leave only if healthy armed soldiers within eight tiles of the worker cover the visible armed enemies within twelve, with at least one defender required. Exclude the withdrawing soldier, recovering units and garrisoned soldiers. Sample up to eight friendly soldiers and nine threats. Preserve the current eligibility, obsolescence and excess army checks. The trial.watch event records the worker, coordinates, unit, group, ready defenders, threats and hold decision at most once per two game seconds.
- **Responsive** adds a check when a raid would depart. Examine up to six visible armed enemy soldiers within 36 tiles of town and the first exposed worker among up to three within ten tiles of each enemy. Exclude the proposed raiders when counting remaining cover. If any sampled site is outnumbered, defer departure and check again at the next eligible raid decision. The army pool retains its usual orders. Record trial.wait and trial.release. The elapsed interval includes any intervening pauses in raid eligibility.

Prepare with `tools/classic_ai/overnight/prepare.sh build/sim/trial-watch watch` or use `responsive` for the combined trial. To exercise the prepared decisions, run `lua tools/classic_ai/overnight/defense_tests.lua build/sim/trial-responsive/classic_lua/army.lua` after preparing the responsive overlay there. Test both sides of each save using the Copper procedure above. These heuristics sample visible units and do not measure attack range, line of fire or route time.

## Research and mine drop-offs

[Technology audit by seat](results/classic_night_tech.csv) covers the 32 unchanged seats on seeds 48–63 from first Copper to game end. Reproduce with `python3 -I tools/classic_ai/tech_audit.py ROOT/fresh/verified --tree ROOT/tree.csv`. Commands count queue acceptance. They do not guarantee completion, identify which mine received the benefit or count automatic building promotions.

| Action | Accepted orders or purchases | Seats with any |
|---|---:|---:|
| Ordinary research | 77 | 25 |
| Epoch advance | 89 | 30 |
| Storage research, including granaries | 54 | 28 |
| Unit attribute purchases | 94 | 24 |
| Garrison orders | 1,009 | 27 |

- Classic prefers a producible citizen upgrade then shuffles other candidates. It issued two accepted Metal Working orders and one Hardened Chisel order. The attack commander buys randomly chosen available attributes for selected classes on enabled difficulties. These purchases are separate from epoch changes.
- The ordinary research queue accepted 26 settlement upgrades, two town-center upgrades and 26 granary upgrades. It refused 207,218, 237,042 and 24,936 respectively. Four refused Shamanism orders account for all other research refusals. The queue binding in `units_bind.rs` reports `cannot_afford` for any non-increasing queue length. These counts alone cannot diagnose insufficient stock. Failed requests remain in the lists scanned by `research.lua` each update.
- Independently, `civ.lua` chooses a random reachable settlement and sends citizens to fill it. The building can upgrade through garrisoning. Selection ignores mine throughput. For gold, iron and stone, `deposit_load` in `uu_world.rs` applies the garrison bonus only when squared distance from storage to the last resource is at most 20. The building class alone cannot establish that a deposit received a bonus.
- Next compare retry backoff for storage research, prioritizing occupied mine sites for garrison and prioritizing mining technologies as separate trials. Log carried and credited resources at the deposit to measure the actual bonus. Keep the existing garrison path during these comparisons.

### Defense results on the diagnostic bank

[Summary](results/classic_night_defense.csv) and [paired positions](results/classic_night_defense.positions.csv) use the earlier finish for each candidate versus its original control. Classic had 4 wins, 4 losses, 24 caps and 27 Bronze arrivals. All four follow-ups use the same experimental engine and the original Copper militia scripts. Treat these as tests on known cases.

- **Intercept** alone went 4–3 with 25 caps. Citizen deaths increased by 140 even without hospital orders. On 63 p3 the increase was 191, versus 134 for Solo 40. An individual retreat is not required to produce the regression.
- **Watch** went 4–3 with 25 caps. There were 208 logged holds and 79 permissions across the full games, subject to trace throttling. It sent 206 soldiers to hospital and recovered 41 in the matched windows. On 63 p3 the first check at 5,284,562 ms saw seven ready soldiers and at least nine visible armed threats around the worker. The check stopped withdrawal, but that seat lost 383 extra citizens and finished with 136 fewer. On 57 p2 the increase was 51 deaths. In aggregate the army gained 2,091,436 strength while citizen deaths rose by 391.
- **Responsive** went 4–3 with 25 caps. The 17 logged waits had 15 releases before the games ended. Citizen deaths rose by 412. On 63 p3 they rose by 306 despite zero withdrawals. Over identical windows shared by Classic, Intercept, Solo 40, Watch, Responsive and Combo, Watch increased deaths by 390 and Responsive by 410. The raid delay also reduced relative economic advantage by 44,583 versus Watch over these windows. Reject both policies.
- **Solo plain** was added after the Watch result. Use `prepare.sh DIR solo_plain` for individual withdrawal up to 40% health with no guard reassignment. The original screen still holds soldiers under ordinary combat orders when it detects exposed workers. Removing intercept also removes permission to retreat after a successful intercept, so the comparison measures both consequences.

Solo plain matched Classic's 4 wins, 4 losses and 24 caps. Of 104 withdrawals, eight reached 90% health and dealt damage again. With 50 extra citizen deaths, 81 extra building losses and 431,335 less strength, the small gain of 211 in relative resources gives little reason to switch. Seed 63 p3 lost 130 extra citizens after just one withdrawal. Seed 57 p2 lost 20 extra. All four follow-ups reached Bronze in 27 seats.

**Decision.** Keep the production policy. None of the 128 new games warrants enabling a new rule across the board. The same difficult positions regressed with guards alone and with no guards. Inspect the timing of worker evacuation, militia mobilization and the first opening in local defense before attributing these losses to individual orders. Test economic improvements separately from the hospital policy. The next bank used for promotion needs different openings and current-engine controls.
