# JEV for live play and AI training

See the [Classic AI campaign](CLASSIC_AI_CAMPAIGN.md) for the offline decision experiment.

**Status** — [Classic decision review](#classic-decision-review) works offline with recorded game branches. An optional Python adapter supports a single [TypeSafe Jev](https://api.typesafe.ai/redoc) choice at a time. The live player and training pipeline below remain design proposals.

## Classic decision review

First [play the decision branches](CLASSIC_STRATEGY.md#one-decision-several-futures) on development seeds. That procedure checks the observer against the unmodified simulation and matches each alternative at the same decision. Pick a decision index before inspecting outcomes. Keep confirmation games out of this workflow.

```sh
tools=tools/classic_ai/strategy
examples="$window/decisions"
python3 -I "$tools/jev.py" preview "$examples/positions.json" --index 0
python3 -I "$tools/jev.py" choose "$examples/positions.json" --index 0 --record "$examples/scripted.json"
python3 -I "$tools/jev.py" replay "$examples/positions.json" --index 0 --record "$examples/scripted.json"
python3 -I "$tools/review.py" grade "$examples" "$examples/scripted.json"
```

These commands run locally. The observation contains only the acting AI's numeric fields and available actions. Classic has its ordinary visibility permissions. The local key associates a decision with its seed, seat, timestamp, checkpoint and outcomes. The request excludes that key, the decision hash, game logs, chat and notes. The baseline script reserves troops under home or worker pressure. Otherwise it considers the strength of an actual assault group, a sweep against an exposed unit and the ordinary Classic plan.

### Optional service check

Use a private, owner-readable file containing just a token issued by TypeSafe for `api.typesafe.ai`. Pass the path with `--key-file`. Omit that option to use `TYPESAFE_API_KEY` from the reviewing process instead. Leave it out of the checkout, command arguments and simulation environment. The [TypeSafe OpenAPI schema](https://api.typesafe.ai/openapi.json) describes model discovery, the named choice question, probabilities and usage. Review the preview and account costs first. These are the only two commands below that enable networking.

```sh
python3 -I "$tools/jev.py" models --live --key-file "$HOME/jev.txt"
python3 -I "$tools/jev.py" choose "$examples/positions.json" --index 0 --model jev-1.16.0 \
    --live --key-file "$HOME/jev.txt" --record "$examples/jev.json"
```

The default for this campaign is [Jev 1.16](https://typesafe.ai/blog/jev-1-16). On December 20 the account listed only `jev-latest` and `jev-preview`. The first alias returned `jev-1.14.0`, while explicitly requesting `jev-1.16.0` returned 1.16. Track the actual version in each grade. The adapter allows one HTTPS request to the documented host, with a ten-second socket timeout, no redirect following and no retries. A single available action skips the API. Missing credentials, invalid replies and service failures preserve Classic's original plan and record a fallback. Offline replay accepts a fallback. Grading rejects it and any automatic choice with only one legal action. The decision log records the request digest, requested and returned model names, selected choice, confidence, distribution, token usage and elapsed time when available. Use a fresh filename for each decision.

```sh
python3 -I "$tools/jev.py" replay "$examples/positions.json" --index 0 --record "$examples/jev.json"
python3 -I "$tools/review.py" grade "$examples" "$examples/jev.json"
```

Replay validates the decision and the request, then returns the recorded action offline. Grading joins the selection to the already simulated branches. This avoids resubmitting a choice, spending tokens during a match or including a network response in the game clock. It also lets us compare a scripted choice against the model over exactly the same futures.

## Proposed live player

For live play, start with a fourth, opt-in computer player that asks JEV for a strategic decision and lets Lua carry it out. Record the choices so we can replay the match offline. Once the decisions are reproducible, try alternatives from the same position and use the results to improve an offline player.

The first experiment should answer a narrow question. **When Boom can afford to advance, does JEV improve results by choosing whether to advance, keep growing or defend?** This gives us a working baseline, a small action space and a way to attribute any change in performance. It also tests the full path from observation to order before we put more of the game under model control.

A related project, [Jev plays Realm of Iron](https://github.com/arthurkatcher/jev-realm-of-iron), uses a slower strategic planner and frequent JEV decisions in a browser RTS. Here we can read the simulation directly and run seeded matches without rendering.

## What we can reuse

| Existing code | Role in the experiment |
|---|---|
| [AI catalogue](../../data/ai/ais.json) | Register a separate player alongside Classic, Boom and Age of AI. Keep it out of random selection so picking a random opponent cannot start network requests. |
| [Boom configuration](../../data/ai/boom_order.lua) and [planner](../../data/ai/boom.lua) | Use the actual Boom opening as the baseline. Its `step(view, memory)` is a starting point for collecting observations and applying a policy. |
| [Lua libraries](../../data/ai/lib) | Reuse the build order, resource allocation, placement, scouting, defence, groups and attack routines where appropriate. |
| [AI schedule](../../crates/ee_sim/src/ai/next_schedule.rs) | Schedule decisions in simulation time alongside the existing micro step and staggered player updates. |
| [Model queue](../../crates/ee_sim/src/ai/llm.rs) and [game host](../../crates/ee_game/src/ai_host.rs) | Follow the existing pattern for dispatch and later delivery. The current voice feature allows one outstanding request per world. Gameplay needs its own scheduling, validation and recording. |
| [Simulation benchmark](../../tools/sim_bench.py) | Run seeded headless games across settings, opponents and seats, vary parameters and repeat runs. |
| [Trace tools](../../tools/harness/ai_trace.py) and [scorecard](../../tools/ai_scorecard.py) | Compare decision traces, summarize games and track economy, army, epoch timing and losses. Add explicit training records for choices and results. |

See also [AI research](AI_RESEARCH.md), [Lua AI design](AI_LUA_PLAN.md) and [model-driven dialogue](LLM_FLAVOUR_PLAN.md).

## Direct play

### One decision interface

Keep the policy interchangeable. A Lua rule, a hosted model, a local neural network or a combination can all select from the same list. The game owns the list and the meaning of each choice.

```text
Player view + remembered sightings + current plan
                      |
             Legal candidate actions
                      |
       Lua / JEV / local model / hybrid
                      |
          Validate and record decision
                      |
           Lua planner and unit orders
                      |
                  Simulation
```

The [TypeSafe API](https://api.typesafe.ai/redoc) supports multiple structured questions over one state. An adapter can discover available models with `GET /v1/models` and submit choices to `POST /v1/systemone`. Keep the service's wire format in the adapter. Record the selected model and any returned version information because an alias may change. The design assumes access through the hosted API and requires no JEV weights.

An illustrative observation for the first experiment follows. This is our proposed internal format.

```yaml
schema: 1
player: 2
game_ms: 720000
decision_id: 37
epoch: Copper
citizens: 42
idle_citizens: 3
population: {used: 67, cap: 100}
stock: {food: 850, wood: 320, stone: 140, gold: 180, iron: 90}
advance_available: true
current_plan: grow
home_under_attack: false
own_army_strength: 1250
last_enemy_sighting:
  age_ms: 18000
  estimated_strength: 980
  composition: mostly_archers
  location: east_gold
choices: [advance, grow, defend]
```

Build observations from what the player can see or remember. Include the age of sightings and represent unknown values explicitly. Filter hidden units, unexplored resources and opponent queues before building either the observation or the choices. For example, offering a raid on an undiscovered mine would leak information even if the mine were absent from the observation. Classic has `sees_all` enabled in the catalogue. Record that difference when comparing opponents.

Ask which plan to pursue until the next review. If JEV selects `advance`, Lua checks affordability and prerequisites again and attempts the normal epoch order. If it selects `grow`, continue the economy plan and defer the advance until the next review. If it selects `defend`, prioritize the home guard for that interval. Log the actual result, including a rejected or superseded order. Leave immediate responses to danger enabled for every plan.

### Expanding control

| Decision | Example choices | Initial review interval in game time |
|---|---|---|
| Overall strategy | Grow, rush, defend, expand, advance | 15–30 seconds |
| Economy | Balance gatherers or prioritize food, wood, stone, gold or iron | 5–10 seconds |
| Production | Citizens, infantry, cavalry, ranged units | 5–10 seconds |
| Expansion and research | Settle, fortify, postpone, upgrade economy or military | 15–30 seconds |
| Army groups | Raid a known site, assault, regroup, hold | 2–5 seconds |
| Risk | Conservative, balanced, aggressive | At a strategy review |
| Emergency response and movement | Local defence, retreat, pathfinding | Existing Lua and engine cadence |

These are experimental intervals. Combine compatible questions in one request. When two choices compete for the same resources, apply an explicit priority order and recheck the budget. A slower planner could set long-term goals while JEV handles group decisions. Add a minimum commitment time to avoid switching plans on every update.

Trigger early reviews on first contact, a major loss, a threatened settlement or a newly affordable epoch. Coalesce repeated events and cap requests per match. At one request every five game seconds, a 30-minute match would make 360 requests per player before event triggers. Measure actual usage, latency and cost before scaling up.

Other experiments could range from choosing a personality once at match start to issuing individual unit orders. A screenshot-and-input player would test how well an agent can use the interface. It would need a separate harness and rendered games. The simulation interface is the practical starting point for high-volume training.

### Latency, saves and multiplayer

- Dispatch outside the simulation. Identify each request by world generation, player, sequence, observation tick and expiry tick. Discard duplicates and replies for an old world, a superseded plan or an expired decision.
- Keep playing while a request is outstanding. On timeout, invalid output, missing credentials or a service error, continue the existing Lua plan. Record the fallback and its tick. Keep credentials in the host and send only the required gameplay fields.
- In accelerated games, a few seconds of game time may pass before a network reply arrives. For offline collection, pause the worker at a decision boundary or collect states for later labelling. Measure live latency separately.
- Record the accepted action or fallback and its application tick as simulation input. A seed alone cannot reproduce a network response. Replay from the log with networking disabled. Include the decision log identity in benchmark cache keys or disable caching for live runs.
- Save the active plan, review schedule and decision cursor. Invalidate outstanding requests on load. Test that restoring and replaying the same inputs reproduces the uninterrupted trace.
- Start with single-player and headless play. For LAN, one authority must submit validated decisions through the synchronized command stream with an agreed execution tick. Enable this mode only after peers reproduce the same simulation hashes.

## Training an offline player

There are four useful experiments. Parameter tuning can start independently. The other three build on the recorded decision interface.

### 1. Tune the existing Lua players

Give JEV summaries from paired matches and ask it to choose among bounded parameter changes. Candidate knobs include citizen targets, gatherer proportions, attack thresholds, home reserves, expansion timing and epoch savings. Map each knob to a real rule or Lua setting before testing it. Normalize gatherer proportions and reject invalid combinations.

Run the candidate and unchanged player on the same seeds from both seats. Keep improvements that survive fresh seeds and different opponents. Compare against a simple parameter sweep using the same match budget to find out whether JEV helps select experiments. The shipped result can be an ordinary Lua configuration with no runtime service dependency.

### 2. Learn from demonstrations

Have JEV play Classic, Boom and Age of AI. For each decision, store the following in a versioned record linked to the match report.

| Group | Fields |
|---|---|
| Match | Build, rules and script hashes, map, seed, seat, opponent, difficulty and visibility settings |
| Input | Tick, player-visible observation, memory summary, current plan and legal choices |
| Decision | Provider, model, question version, proposed choice, accepted choice, application tick and fallback reason |
| Outcome | Order result, next observation, changes in economy and army, epoch timing and final match result |

Train a small classifier to select an available action from the observation. Mask illegal actions and distinguish teacher choices from Lua fallbacks. Keep future outcomes and any privileged evaluation data out of the inputs. Split by match and map seed before sampling rows so near-identical positions cannot leak into evaluation.

Run the learner in its own games and collect positions where it struggles. Ask the teacher to label a sample of those positions and retrain. This addresses mistakes that rarely occur in the teacher's own games. Before storing hosted outputs for model training or distributing a distilled model, verify that the applicable provider terms permit the intended use.

### 3. Compare alternatives from the same position

A demonstration tells us what JEV picked. A branching experiment estimates what would have happened under the other choices.

1. Save immediately before the decision, including AI memory, pending orders, random state and the schedule. Restore twice with identical inputs and compare traces and simulation hashes before trusting the checkpoint.
2. Generate legal alternatives from the original player view. Include the baseline action and JEV's pick.
3. Restore once per candidate. Change only the initial choice, then use the same continuation policy and opponent logic in every branch. Allow opponents to respond to the changed game.
4. Simulate a fixed horizon, such as five game minutes. Compare outcomes and continue a sample to match completion to check whether short-term gains persist.
5. Store the action scores and uncertainty. Train a policy to prefer better actions or a value model to rank them. Keep near-ties instead of forcing a confident winner.

For example, at minute 12 a broader policy might consider five plans. **These numbers are invented to illustrate the comparison.** Each column measures change over the next five game minutes.

| Plan | Citizens gained | Own citizens lost | Epochs gained | Enemy citizens lost |
|---|---:|---:|---:|---:|
| Grow | 12 | 1 | 0 | 0 |
| Advance | 5 | 2 | 1 | 0 |
| Raid | 7 | 1 | 0 | 9 |
| Defend | 6 | 0 | 0 | 2 |
| Expand | 10 | 3 | 0 | 0 |

The raid looks promising, but advancing may pay off later. Track terminal results across many positions before treating a short-horizon score as a win predictor. Repeating an identical deterministic branch checks reproducibility. To estimate uncertainty, sample different positions or vary continuation policies consistently across candidates.

### 4. Improve through self-play

Initialize a policy from demonstrations or branch results. Play against a mixture of earlier checkpoints, scripted opponents and the current policy. Use match victory as the main objective. Test small intermediate rewards for income, sustained citizen production, useful epoch advances, resource control, favourable exchanges, disruption and reduced idle time.

Check for players that maximize a proxy while losing games, such as accumulating resources without spending them. Remove unhelpful rewards and retain a fixed evaluation pool to detect regressions. JEV can periodically suggest alternatives for difficult positions without participating in every training match.

## Evaluation and rollout

Establish a baseline with the existing headless tools once the simulation binary and game data are set up. These commands exercise the current players only.

```sh
python3 -I tools/sim_bench.py --name jev-baseline --seeds 2-7 --cheats none --engine "boom,ageofai;ageofai,boom" --repeat 2 --jobs 2
python3 -I tools/ai_scorecard.py build/sim/bench/jev-baseline --key engine --score mixed
```

Report completed-game wins, losses, draws and unfinished games separately. The scorecard's mixed result is a heuristic based on economy, military and technology. Also report epoch times, citizen losses, idle time, decision latency, fallback frequency, requests per game and simulated minutes per wall-clock minute. Compare both seats on held-out seeds, maps and opponents. Count repeated determinism checks only once in performance estimates.

| Phase | Deliverable | Evidence to proceed |
|---|---|---|
| 1. Direct player | Opt-in JEV player controlling Boom's advance decision | Complete games against all three opponents, exercise timeouts and replay accepted decisions offline with matching hashes. |
| 2. Training data | Versioned observations, actions and outcomes | Reconstruct each choice from the logged player view and verify that hidden information stays hidden. |
| 3. Branching | Checkpoint runner and action comparisons | Restore the unchanged branch exactly and measure how well branch scores predict completed games. |
| 4. Local player | Compact policy using the same action interface, followed by self-play | Run offline, measure CPU cost and compare against Boom and hosted JEV on unseen matches. |

The first milestone is a reproducible answer to the advance decision experiment. If JEV improves play, expand its choices one category at a time. If it adds little, the same interface still supports Lua tuning, branch evaluation and local policies.
