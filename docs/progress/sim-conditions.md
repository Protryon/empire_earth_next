# The units' conditions, goals and AI step: what is left (2026-12-23)

A unit's AI step asks its script's triggers in order. The conditions (`cls_condition.rs`) and the active goal
(`goal_obj.rs`, `gather.rs`) answer them. Since 651a28815b the step (`ai.rs`) answers every trigger that the records
decide in one read, and leaves it only for a search, a waypoint, a random draw or a goal's own call.

## Shares

From a release profile (LTO) of d1b877558c, eight games (seeds 16, 18 and 21-26), as shares of all samples. That is
**before** 651a28815b, which has not been profiled. An indented line is part of the line above it.

| part | share |
|---|---|
| all the units' turns (`UnitUpdates::run`) | 42.2% |
| `ActiveAi::finish`: the AI step after its first effect | 17.0% |
| - conditions | 10.7% |
| - - reading the records for a trigger | 4.4% |
| - - goals' own calls | 2.9% |
| - - - of it `at_resource`: reach 0.7%, turn 0.7% | 1.5% |
| - - searches, waypoints and draws (`ask`) | 2.1% |
| - - - waypoints 0.9%, an enemy nearby 0.8%, an obstacle 0.3%, a drop location 0.1% | |
| - delivering a changed action (`ActionChange`) | 3.0% |
| `UnitPhase::prepare`: choosing the unit and starting its AI step | 9.5% |
| `AiStep::tick`, in both of the phases above | 4.5% |
| - `ScriptCursor::advance` | 1.1% |

What 651a28815b should have changed: a gathering citizen's "resource in range" was a goal's own call and is now
answered in the read in 99% of cases, so most of `at_resource`'s goal call and the way out of the step and back are
gone. The reach and the direction to the resource are still worked out every time.

**What is left to try.** Nothing here has been tried or timed.
- The changed actions, 3.0%: the largest part that nobody has looked into. It may be real work.
- The searches, waypoints and draws, 2.1%. A walking citizen always draws a random number, and that draw must stay.
- The reach and the direction, about 1.1%. Keeping them from tick to tick needs a proof that every move of the worker
  or the resource clears them.
- Take a new release profile first.

## Dropped

- **Answering the triggers in the step, first try:** 5.5% (±0.6) slower, quick builds. A trigger that the records left
  open was evaluated a second time. 651a28815b hands on what the records said (`Asked`), so nothing is read twice.
- **A short path for gathering citizens only:** not written. The one read serves every unit with the same code.
- **A reach test without an allocation, and a simpler `view.rs`:** other lanes had already made both changes.

## Times

Quick builds (no LTO, 16 codegen units) overstate a gain: LTO already removes much of the cost of calls and copies.
Every time taken before 651a28815b was from quick builds; two were taken again in release builds. All are paired runs of
the same games (`tools/sim_time.py --pair`, or the script it came from), processor time.

| commits | quick builds, mean | release builds |
|---|---|---|
| 238b6970f4: goal triggers answered from the records | -8.9% ±0.6 | not timed |
| 0da81b2336 + 207e595037: the distance to a resource, one unit look-up per read | -2.0% ±0.5 | not timed |
| 4ed167d9a2: a unit and its class looked up once per read | -1.4% ±0.8 | not timed |
| 72a2459cb5 + 2d903741db + 6a0c837275: the clock read in place, one look-up for the animation clock, no sounds nobody hears | -1.4% ±0.4 | not timed |
| 3ff6b78558, 6eb2ef5c75, 625eb4f784: a worker turns on the spot | -1.8% ±0.6 and -1.5% ±0.3 (the first two) | together: mean -0.8% ±1.1, median -1.6% |
| 5703e5ff34: a trigger answered inside the read | -1.7% ±0.5 | mean -0.9% ±0.6, median -0.1% |
| 651a28815b: all known triggers in one read | not timed | mean -0.6% ±1.1 and -0.6% ±1.8, median -1.4% in both runs |

The machine was busy during the release runs, and single pairs are far off (+16% in the turn's run, +48% in the last
one). They stay in the means. So the medians of the turn and of the one read point to about 1.5% each, but their means
do not prove a gain. A run on a quiet machine would.
