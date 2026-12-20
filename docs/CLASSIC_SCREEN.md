# Fast Classic AI experiments

Start small. A screen answers whether a specific decision fires and moves the measures it should affect. Save the full benchmark for final verification.

| Stage | Openings | Candidate games per idea | Exposure |
|---|---:|---:|---|
| First check | 2 | 4 | 20 game minutes from first Copper |
| Later decision | 2 | 4 | Extend only far enough for the decision to fire |
| Promising change | 4 | 8 | 40–45 minutes from first Copper |
| Final verification | 16 unused | 32 | 150 minutes from Prehistoric or game end |

Keep both seats even in a small trial. A seed supplies a pair of related observations. Do not pool a second window of the same opening as another sample. When the policy never triggers, check the trace, the eligibility conditions and the game clock before drawing conclusions. Treat total collapses and large changes in worker deaths, army strength or income as warning signs even when the resource exchange improves.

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
for p in retry garrison_only paid mine metals stats; do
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

Use `--extend` to reuse existing games from a different seed selection at the same duration in this bank. The runner compares the prepared script hashes for both seats, copies completed matching games, rechecks their scores and traces and plays the remaining positions. A changed script needs a fresh policy name. Extending two seeds to four in this way costs four new candidate games. The four-seed report includes the first two seeds.

Look under `$bank/screen/20m-48-54/`. The first screen for a window runs one unchanged control per opening and verifies each communication tick against the beginning of the longer, verified reload. Later screens in that window reuse those controls. Each candidate folder contains both prepared scripts, the individual reports and traces, `results.json`, a paired `positions.csv` and `summary.csv`. Earlier finishes shorten event and snapshot comparisons for both sides. Win, loss, cap, survival and epoch fields refer to the actual ends. Capped games are unresolved. For direct comparisons of several policies at once use `scorecard.py VERIFIED DIR1 DIR2 ...` for a common end time.

The extra columns count successful queue requests, refused storage orders and attribute purchases. Successful requests may be canceled. With `EE_AI_EXP=deposits,spending`, compare gold and iron carried and credited at the drop site. The count of loads with a positive bonus comes from the deposit event itself. Income includes other sources and its periodic counters may end short of the final deposit. Keep the ordinary [scorecard](CLASSIC_AI_CAMPAIGN.md#check-survival-before-comparing-resource-exchanges) alongside these diagnostics.

## Initial hypotheses

- **Retry** waits 30 seconds before retrying a refused storage technology. Other research and epoch orders continue.
- **Garrison only** takes storage upgrades out of the ordinary research queue from Copper onward, retaining citizen garrison behavior.
- **Paid** ignores empty stockpiles of resources a technology does not consume. The ordinary reserve and affordability checks stay in place.
- **Mine** favors settlement and town-center upgrades near staffed gold and iron mines. It checks the reported building position against the bonus radius and prefers the original draw on equal scores.
- **Metals** uses the normal research timer to favor mining technology for crews of at least eight from Bronze.
- **Stats** puts range, attack and hit points first for selected classes with at least four units. It retains the existing purchase limits.
