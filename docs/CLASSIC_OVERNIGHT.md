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
