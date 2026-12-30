# Is the mine actually in tower range?

For each mineral deposit in a Classic survey, read the current tower
range, assignments and stone at the same simulation time. In Game 7,
Yellow was seat three. To follow that seat in a new log, use

```sh
python3 -IB tools/classic_ai/supply.py game.log --player 3 --guards
```

Use `--from-ms` and `--through-ms` to isolate a raid. The
[reader](../../tools/classic_ai/supply.py) keeps the existing
`--mines` columns. It joins the following fields on player and
millisecond, without borrowing a tower from an earlier report.

| Question | Columns | How to read the value |
| --- | --- | --- |
| Can the mine be hit from a completed tower? | `cover`, `armed` | Count completed, armed guard towers in range of the deposit, then all completed armed guards. |
| Is a foundation already there? | `planned`, `unfinished` | Count unfinished towers in range and in total. Neither count means the crew has protection yet. |
| How far is the closest armed one? | `nearest`, `distance_sq`, `range` | Unit ID, squared tile distance and that unit's reach in hundredths of a tile. Break equal distances by ID. A farther tower with more range can still cover the patch. |
| Could a new one be paid for? | `guard_class`, `stone`, `price`, `queued` | Class the planner wants to buy, live stone balance, its listed stone cost and outstanding building requests for that class. A request has no guaranteed site. Other purchases, reservations and finding a builder still matter. |

The [end-of-step survey](../../data/ai/classic_lua/resource.lua)
runs on a 30-second cadence from Copper while farms are manual, a
town exists and the AI has enough of its update budget left. It skips
Deathmatch. Keep track of `omitted` when more than eight sites of
one resource are known. A patch can appear in hundreds of surveys.
Treat repeated observations of one mine as a time series.

Coverage measures whether a tower reaches the deposit tile. An
assailant on another tile might still be out of range. A worker
can be exposed on the road, and a tower in range may be busy
shooting elsewhere. Use [tower history](CLASSIC_TOWER_HISTORY.md)
for confirmed firing and [mine deliveries](CLASSIC_EMPTY_MINES.md)
for the metal that made it home.

## Missing and partial logs

An empty tower list reports zero cover. Without the matching tower
report, all new columns stay empty. Replaying the reader on Game 7
gave 2,928 patch rows for Yellow and 2,784 for Red. None contained
a tower report. This distinction prevents counting those sites
as undefended in old playtests.

The [engine](../../crates/ee_sim/src/ai/next_value.rs) keeps at most
400 bytes of each printed line. In a trial with a single long list
the twelfth tower on 55912 seat one ended in `pendin` at 3,690,123 ms.
Split the list into numbered parts of up to six entries. The reader
rejects missing parts, duplicate towers, unknown statuses and
inconsistent totals. Keep raw logs intact when extracting a time slice.

## Catching a tower upgrade

An earlier version asked for all towers of the class that
purchasing was using. That missed the new towers in the interval
between an upgrade and the next technology check. On 55901 seat
two the engine swapped eight towers to Bronze at 3,887,783 ms.
At 3,900,041 the planner was still looking for Copper towers. The
first report showed no guards. The corrected report saw all eight,
including two in range of gold 114. The older reconstruction by
tower orders and the last printed range had counted one.

Read the live type of each building when taking the survey. This
keeps tower IDs, positions and weapon reach current even if a
purchase still refers to a previous model. It does not change the
purchasing decision. The [Lua test](../../tools/classic_ai/supply_tests.lua)
puts an upgraded tower beside the earlier class and a Barracks.
The [reader tests](../../tools/classic_ai/supply_tests.py) include a
shorter-ranged nearby tower, a foundation, a completed unarmed
building and a tower exactly on the range boundary.

## Four selected replays

The [comparison](results/classic_pace_guards_checks.csv) tested
`44e14243d1` against `fa562c560b`. The four assignments included a
long placement delay, towns with stone on hand and a town with very
little. All 123,215 command records, 3,362 simulation samples, end times
and results matched. The reader preserved the mineral fields on
all 20,253 patch rows across 1,271 surveys. The largest lists had
18 towers.

Compare the live count with a separate estimate from completed
orders, losses and the last printed range. Of 5,670 overlapping
observations, [the first attempt](results/classic_pace_guards_missed.csv)
disagreed on 20. It saw zero armed guards in all 20. The
[final five differences](results/classic_pace_guards_range.csv)
were all increases in overlap where a tower had gained range before
the next range message. Both sources now agree in all 5,670 cases on
whether **any** guard can reach the patch.

### What a coverage gap means

Use the [survey counts](results/classic_pace_guards_survey.csv) for
repeated snapshots of iron and gold patches with at least three
assigned workers, at least ten tiles from the survey's town. Count
each appearance in one category. The listed price was 175 stone in
these four games.

* Of 6,564 appearances, 5,499 had at least one armed guard in
  range, including 3,664 with two or more. Of the remaining 1,065,
  a foundation already covered 65.
* For the remaining 1,000, check the balance first. In 276 it was
  too low for one tower. With enough stone, 439 had a queued tower
  and another 19 had an unfinished tower elsewhere.
* There were 266 with the price on hand and neither a request nor
  an unfinished tower. Of these, 261 had the price of two. This
  describes the available stone. A nearby store, an eligible site
  and a safe approach for builders still need to be established.

The cases differ sharply. Seat two on 55910 accounted for 432 of
the 439 with a queued request. Seat one on 55912 accounted for
219 of the 261 with spare stone. Seat one on 55923 was short of
stone on 140 of its 147 uncovered observations without a nearby
foundation. Do not extrapolate these proportions to other maps.
