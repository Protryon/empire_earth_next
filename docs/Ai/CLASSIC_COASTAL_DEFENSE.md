# Fishing boats under tower cover

Classic sends a fishing boat under fire to a nearby guard tower when
the tower can outshoot the pursuing ship. The rest of the fleet
continues fishing. This changes no tower placement, construction
or boat production targets.

## Why a script needs to move the boat

The engine's naval reflex searches for a dock, then scans the player's
roster. `NavalRetreat` in `crates/ee_sim/src/ai/next_reflex.rs` skips
units detached for script control. On 16 reference coasts the engine
logged 583 `navalflee boats` responses in minutes 60–110. Every one
reported `units=0`. The engine still handles eligible units.

The Lua response runs in `militia.on_events` on the normal naval
response interval. From Stone, with naval flight enabled, it considers
the player's own Lua-held fishing boat struck by a visible enemy ship.
It does not pull an entire group, pay for a new tower, or infer the
position of an attacker hidden by fog. Island fishing and the
warship patrols keep their own production and target selection.

1. Check completed guard towers within 30 tiles that can hurt the
   attacking class and have greater current range. Consider the
   nearest three in distance and unit ID order.
2. Look up to four tiles either side of each tower. The destination
   must be in its range, on the same sea and reachable in at most
   30 seconds at the boat's speed in a straight line. Check the
   intervening water tiles so a cape cannot turn that short trip
   into a long route. This test cannot predict collisions or actual
   travel time.
3. Reject a destination still in firing range of the ship or too
   close to its current distance. Project where the ship could first
   fire again along a direct pursuit. That point must be within the
   tower's reach too. Prefer a short trip with a small distance to
   the tower. A ship can still choose another approach.
4. Require the game to accept the forced move before holding the
   fishing assignment. At each ten-second assignment pass release
   boats under cover, boats whose tower was lost and boats past a
   45-second deadline. Clear dead boats. Resume the ordinary fishing
   rules, which can also choose to explore if no fishing site is known.

The search costs matter in the 250 ms response. A prototype that
queried the entire shoreline exhausted the Lua instruction limit on
584. The current search uses at most three 9 by 9 squares, skips a
busy step above 35% of budget and stops starting columns above 50%.
It tests the destination first so dry land is cheap to reject.

## What to look for in a playtest

- `classic_lua sea.withdraw` follows a successful one-boat move. It
  identifies the boat, hit source, start, destination, tower and
  ranges in hundredths of a tile. `d` and `clear` are squared
  distances to the ship before and after the proposed move.
- `classic_lua sea.arrival` records the end of a surviving boat's
  hold. Check `reason=covered`, `tower_lost` or `timeout`. Only
  `under=1` counts as observed under the tower. The original
  move can still be in progress when the boat crosses the radius.
- Match the boat ID to `combat hit`, `next.cmd move`, `next.death`,
  `next.cmd gather` and `deposit`. A boat that escaped may still
  be out of work. Repeated moves by one boat count as one boat
  for its first one- and five-minute follow-ups, and only when
  the whole interval was observed.

## What changed the decision

Early short tests found a benefit to a tower over a simple move
away from the ship. In four 20-minute windows the baseline lost
41 boats. Moving away lost 44. The first tower version lost 35
but reached cover on only 16 of 34 moves. Longer holds sometimes
lost their initial advantage. On 555, waiting two minutes for an
attacker to leave lost 12 boats against four by minute 30 of the
trial. We kept only the time needed to get under cover.

The next tests started from the minute-60 saves of the
[range comparison](CLASSIC_TOWER_RANGE.md#fresh-comparison-on-584599)
on 584–599. Both policies had the range improvement rule in the
candidate seat. The other player kept the original Classic policy.
Each trial ran to minute 110. A separate observer computed the
same moves without issuing them and had to match the original
checksums. The first accepted move had to explain the first
state difference within one second.

| Minutes 60–110 on 16 Low starts | Control | Direct pursuit (`inlet`) | Strict range advantage (`pier`) |
| --- | ---: | ---: | ---: |
| Moves, released under cover | 0, 0 | 118, 90 | 23, 21 |
| Fishing boats lost | 115 | 120 | 105 |
| Of those, killed by warships | 111 | 107 | 101 |
| New boats ordered | 103 | 102 | 94 |
| Fishing food | 47,973 | 46,873 | 47,973 |
| Deposits | 647,762 | 650,973 | 651,754 |
| Land losses | 411 | 408 | 397 |
| Military losses | 1,298 | 1,335 | 1,312 |
| Buildings lost | 357 | 367 | 355 |
| Field army, enemy army | 564, 741 | 501, 711 | 524, 712 |

The broader rule allowed a stronger ship to chase the boat home.
On 592 alone that cost 12 boats and 960 food. An experimental pause
after consecutive sinkings never fired in the 16 windows. The
strict rule has no such pause. The bounded search with equal range
allowed (`equalpier`) cost two boats and 240 fishing food on 584
and 592 together. Its other two trials, 585 and 591, were unchanged
from `pier`. In `pier` only six starts saw a move, and the ten boats
saved on 585 account for the entire net saving. Of 13 distinct boats
moved, 12 had five minutes of follow-up. Three died and nine delivered
food. The observer's later decisions take place in different battles
and cannot serve as individual matches for those boats.

See the outcome and order checks for
[direct pursuit](results/classic_sea_inlet.csv) ([moves](results/classic_sea_inlet_moves.csv)),
[equal range](results/classic_sea_parity.csv) ([moves](results/classic_sea_parity_moves.csv))
and [strict range](results/classic_sea_pier.csv) ([moves](results/classic_sea_pier_moves.csv)).

## High playtest map

We used the player's map seed and civilization settings with
Classic on both sides. These are separate comparisons. The
first starts from minute 27 with the range purchase enabled only
for player two. The second starts from Prehistory with the new
range rule on both sides. Both end at minute 90. Neither
reproduces the human player's moves.

| Player two | Minute 27 control | With `pier` | From start control | With `breakwater` |
| --- | ---: | ---: | ---: | ---: |
| Moves, reached cover | 0, 0 | 36, 27 | 0, 0 | 10, 10 |
| Boats lost | 31 | 15 | 32 | 0 |
| Fishing food | 5,220 | 7,066 | 3,240 | 7,454 |
| Deposits | 24,736 | 35,442 | 31,099 | 38,364 |
| Land losses | 76 | 46 | 45 | 58 |
| Military losses | 81 | 95 | 77 | 101 |
| Buildings lost | 35 | 14 | 12 | 19 |
| Army, enemy army | 23, 79 | 43, 77 | 17, 96 | 32, 21 |

In the full game Bronze moved from 80:45 to 77:02.
Player two finished with 105 workers including 22 boats, against
106 including ten. The gain in fishing came with a smaller land
workforce. Four different boats made the ten moves. All four
survived the first five minutes after their initial order. Three
delivered food in that interval.

See the [minute 27 scores](results/classic_sea_window.csv)
and [commands](results/classic_sea_window_moves.csv), plus the
[full game](results/classic_sea_high.csv), [commands](results/classic_sea_high_moves.csv)
and [spending](results/classic_sea_high_spend.csv).


## Fresh starts on 600–615

We started both sides in Prehistory with random civilizations,
Low resources and the tower range rule. The candidate seat alternated
by seed. Each pair ran for 150 game minutes or until the game ended.
Each column uses the last common 30-second sample of its pair. The
win and loss columns use the results of the games themselves.

We [checked both players](results/classic_sea_towers.csv) to the end of
all 32 games and both High starts. All 68 paid once for range.
Fifty spent 175 stone and 18 spent 148. The tower class gained
range 60.3–64.5 game seconds after payment. Purchases spanned
27:20–72:30. The later cases motivated a separate
[test of stone demand](CLASSIC_TOWER_RANGE.md#mining-for-the-upgrade).

| 16 pairs | Control | Tower withdrawal (`breakwater`) |
| --- | ---: | ---: |
| Wins, losses, time limits | 2, 1, 13 | 3, 1, 12 |
| Copper, Bronze, Dark, Middle | 16, 14, 11, 10 | 16, 14, 11, 10 |
| Boats lost, of which to warships | 200, 163 | 188, 159 |
| Fishing boats, warships ordered | 347, 179 | 342, 174 |
| Fishing food | 134,259 | 133,286 |
| Deposits | 1,608,591 | 1,605,119 |
| Enemy deposits | 1,520,129 | 1,519,206 |
| Land losses | 1,151 | 1,176 |
| Military losses | 2,822 | 2,867 |
| Buildings lost | 880 | 875 |
| Workers, army | 2,086, 872 | 2,097, 911 |
| Enemy army | 611 | 560 |
| Military exchange | +19,080 | +23,140 |

Only three pairs differed. Each first difference followed a
one-boat move after a hit. The other 13 had identical tick traces.
No inference about a general win rate follows from one extra win.

| Seed | Boats moved | Moves | Released in range | Lost in first five minutes | Change in all boat losses | Change in fishing food | Change in land losses |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 603 | 7 | 42 | 41 | 0 | −2 | +120 | +3 |
| 608 | 3 | 7 | 5 | 3 | −11 | −761 | −4 |
| 615 | 9 | 35 | 33 | 3 | +1 | −332 | +26 |

On 603 Classic won at 144:16 where control hit the time limit.
On 608 all three boats that made a move died within five minutes.
The reduction in total boat deaths there cannot be credited to
saving those three boats. On 615 all 26 extra land losses matter
even though the units ordered to move were boats.

In total 79 of 84 accepted moves ended with a boat observed under
cover. All 19 boats had five minutes of follow-up. Seven delivered
food during that time. In 62 cases the AI issued another fishing
order within 15 seconds of the move. In 46 cases another retreat
followed within 15 seconds of that fishing order without a deposit
between them. This is a reason to test the timing of release.

See [paired results](results/classic_sea_default.csv),
[orders and losses](results/classic_sea_default_moves.csv) and
[spending](results/classic_sea_default_spend.csv).

## When the dock itself is under attack

Map 604 accounted for 53 of the 200 control deaths. Forty came
from warships. The first three were 24 to 27 tiles from the nearest
completed armed tower. By the end 37 of the 53 lost boats had
never delivered food. Twenty-two died within 30 seconds of their
first recorded gather order. Thirty-four losses occurred within
eight tiles and two minutes of another sinking. Forty-one of
the 44 new fishing orders accepted after the first loss went to
a single dock. The event log records the training decision. It
does not prove that every queued unit finished or link a particular
training order to a specific death.

The [earlier tests](CLASSIC_TERRITORY.md#when-fishing-boats-keep-dying)
checked whether any safe dock existed at request time. Here we
filtered the actual producer list just before `ai.train`. A boat
could still train at a safer dock. When all docks were threatened,
the request stayed open. Paid boats and military production kept
their ordinary rules.

- `yardhold` excluded a dock within ten tiles of a recent danger
  report. The first exclusion was at 116:54.
- `dockfire` checked visible armed enemies capable of hurting a
  fishing boat, allowing three tiles beyond their weapon range
  for the launch. The first exclusion was at 117:24.

Both started from the same save at 95:00.686. Reloading with the
unchanged policy matched all 3,859 remaining checks. This is a
diagnostic on one exposed coast. Each test uses its own cutoff.

| From minute 95 | Control to 149 | Recent danger | Control to 147 | Visible enemy |
| --- | ---: | ---: | ---: | ---: |
| Boats ordered | 42 | 26 | 42 | 20 |
| Boats lost | 48 | 33 | 48 | 27 |
| Fishing food | 440 | 380 | 440 | 340 |
| Deposits | 13,438 | 12,144 | 12,973 | 9,798 |
| Land losses | 110 | 142 | 110 | 139 |
| Buildings lost | 29 | 69 | 28 | 65 |
| Workers, army at cutoff | 45, 23 | 2, 0 | 41, 18 | 1, 0 |

Before either rule took effect, at minute 116, the player had
two military units against 65. At minute 130 it had 24 in control,
15 with the recent danger check and three with the visible enemy
check. With the recent danger check the workforce fell from 54 at
minute 135 to two by minute 140. Both trials lost before the time
limit. Neither result establishes that spending on boats saved
the town. We have evidence of wasted wood and a separate land
defense collapse. Keep the holds experimental.
See the [paired dock results](results/classic_sea_dock.csv).


## When to send a boat out again

Two timing experiments start from verified saves with the default
retreat enabled. `dwell` waits one more assignment pass if a
visible armed enemy ship can damage the boat and lies within its
range plus two tiles. `moored` waits while the boat still has a move
order. Both waits end at the original 45-second deadline. The
regular script releases a boat as soon as the next assignment
pass sees it under the tower.

| Seed | Requested save (ms) | Trial end (s) | Boats lost, base / dwell / moored | Fishing food, base / dwell / moored |
| --- | ---: | ---: | ---: | ---: |
| 603 | 7319000 | 8100 | 1 / 2 / 3 | 420 / 420 / 380 |
| 608 | 5200000 | 6900 | 3 / 1 / 2 | 1,450 / 2,020 / 1,570 |
| 615 | 4970000 | 6500 | 3 / 1 / 11 | 1,220 / 1,380 / 300 |
| High 1323416794 | 1665000 | 3600 | 0 / 3 / 2 | 3,580 / 3,460 / 3,020 |

The [four short comparisons](results/classic_sea_holds.csv) cover just
these windows. Ignore the control's later game result when reading
a shorter trial. Waiting for the move to end cost 11 extra boats
and 1,400 food. Waiting for danger to pass removed all 46 immediate
repeat trips. It saved four boats on 608 and 615 together and cost
four on the other maps. Fishing improved by 610 food, land losses
fell by seven, military losses rose by seven and military exchange
fell by 2,550. The starts on 603 and High occur during a retreat.

The results changed over full games from Prehistory. Across the
three Low starts, `dwell` reduced retreats from 84 to 33. It
eliminated all 46 quick repeats and lost 47 boats against 21.
On 608 alone it cost 24 more boats. The short test there saved two.
The three games still gained 539 fishing food and lost nine fewer
land workers. Military losses fell by 72 and the opponent finished
with 53 more soldiers. In the High game it cost eight boats and
234 food but saved ten land workers. Classic lost no boats in the
High control. Both comparisons keep the original win counts.

See [Low scores](results/classic_sea_dwell.csv),
[spending](results/classic_sea_dwell_spend.csv),
[High scores](results/classic_sea_dwell_high.csv) and
[spending](results/classic_sea_dwell_high_spend.csv).

The third rule (`berth`) keeps a retreating boat off the fishing
list for at least ten seconds from its move order. It changes only
short trips and still releases on tower loss. In the
[three Low windows](results/classic_sea_short.csv) it reduced repeats
from 46 to five. Boat losses fell from seven to six and fishing
food rose by 370. Military deaths rose by 25. In the full High
game every retreat already took at least ten seconds before release,
and all 6,334 tick checks matched the ordinary rule.

Across the [three full Low comparisons](results/classic_sea_berth.csv)
the 41 avoided repeats held up. The one saved boat did not.
Losses rose from 21 to 24. Fishing food rose from 21,931 to
22,143. The win on 603 became a time limit. Land deaths fell
from 162 to 131, military deaths from 737 to 715 and military
exchange from +185 to −3,305. The land result was concentrated
on 615, where 41 fewer workers died and Classic finished with
69 extra soldiers. On 608 it lost 12 more workers and had 30
fewer soldiers against an enemy with 55 more. The
[spending report](results/classic_sea_berth_spend.csv) covers the same
intervals. Both delays remain experiments. Reducing repeated
orders was a poor predictor of boat survival.

## Checks on the release build

We rebuilt after merging upstream changes at `74c57ad435` and
`e99bef57a7`. With the same candidate and opponent scripts the
four games affected by retreats matched all 37,564 sampled ticks
of the original runs. Each save was also loaded into a new process.

| Seed | Saved at (ms) | Checks matched after reload |
| --- | ---: | ---: |
| 603 | 7319201 | 1,564 |
| 608 | 5200511 | 4,444 |
| 615 | 4970516 | 4,713 |
| High 1323416794 | 1665014 | 4,381 |

On `e99bef57a7` we also ran all four games with the full
`f2a454d330` script for both players. They matched the candidate
runs on every sampled tick. The opposing seat had no qualifying
move in these four games.

The High save has a boat en route. The first hit on 603 was
also before its save. This checks the boat assignment through a
reload, including a change in epoch later in the game.
The earlier failing wall save on 595 also replayed 6,319 checks
on `74c57ad435`. Separately, we replaced Continental with
Large Islands for a 90-minute pair on 616. There were 152 engine
naval flight reports and no scripted withdrawal. Both runs matched
all 6,334 checks. That map provides no estimate of the value of
the new response.

## Reproduction

Use the Bash [tower setup](CLASSIC_TOWER_RANGE.md#reproduction)
through the definition of `run_tower_game`. Keep
`EE_AI_EXP=deposits,spending` set for every run. Use an absolute path
for `exe` and a fresh output directory. The replay check in
`local_duel.py` must finish before `local_trial.py` accepts its save.

For the first tests use the historical runner and base from that
setup. Make the sources with `run_tower_game "$folder" bulwark "$seed" 9000 3600000`
for 584–599, and `run_tower_game "$folder" bulwark 1323416794 5400 1620000`
for the High start. Use `75a3235a9b` except on 595, where the
wall save fix in `f81c81caf8` is necessary. Match the source
executable on every continuation.

```bash
runner=$work/runner
base=$work/base
dest=$work/pier
run_window() {
    local tag=$1 seed=$2 from=$3 at=$4 cap=$5 seat=$((1+$2%2))
    if [[ $seed == 1323416794 ]]; then seat=2; fi
    mkdir -p "$dest/$tag"
    python3 -I "$runner/tools/classic_ai/local_trial.py" "$dest/$tag/$seed" \
        --exe "$exe" --source "$folder/$from/$seed" --at-ms "$at" \
        --incumbent "$base" --candidate-seat "$seat" --until-seconds "$cap" \
        --control "$work/scripts/$from/classic_lua" --candidate "$work/scripts/$tag/classic_lua"
}
score_window() {
    local watch=$1 tag=$2 out=$3 seed
    shift 3
    local -a scores=() moves=()
    for seed in "$@"; do
        scores+=(--trial "$tag" "$dest/$tag/$seed")
        moves+=(--pair "$dest/$watch/$seed" "$dest/$tag/$seed")
    done
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${scores[@]}" >"$out.csv"
    python3 -I "$pilot/boat_responses.py" --label "$tag" "${moves[@]}" >"${out}_moves.csv"
}
```

For each reference seed run `run_window "$tag" "$seed" bulwark 3600000 6600`
for `pierwatch`, `pier`, `inletwatch` and `inlet`. On 584,
585, 591 and 592 also use `equalwatch` and `equalpier`. On the High
map use `pierwatch` and `pier` with `1620000 5400`. For each group
run `score_window` with the observer, active variant, output prefix
and list of seeds, e.g. `score_window pierwatch pier "$work/pier-low" {584..599}`.

For games with both sides buying range use `f1ac24a243` for the
simulator and runner. This script also produces the controls for
the next [mining test](CLASSIC_TOWER_RANGE.md#mining-for-the-upgrade).

```bash
runner=$work/coastal
mkdir "$runner"
git archive f1ac24a243 data/ai data/db data/lang tools | tar -xf - -C "$runner"
base=$runner/data/ai/classic_lua
folder=$work/recent
run_coast() {
    local tag=$1 seed=$2 at=${3:-} seat=$((1+$2%2)) cap=9000
    local -a args=(--random-civ)
    if [[ $seed == 1323416794 ]]; then
        seat=2
        cap=5400
        args=(--resources high --opponent-civ "Byzantine Rome" --local-player-limits)
    fi
    if [[ $tag != selfplan ]]; then
        args+=(--candidate "$work/scripts/$tag/classic_lua" --candidate-seat "$seat")
    fi
    if [[ -n $at ]]; then args+=(--verify-save-at-ms "$at"); fi
    mkdir -p "$folder/$tag"
    python3 -I "$runner/tools/classic_ai/local_duel.py" "$folder/$tag/$seed" \
        --exe "$exe" --seed "$seed" --seconds "$cap" --incumbent "$base" "${args[@]}"
}
score_coast() {
    local out=$1 seed
    shift
    local -a args=(--label breakwater --module militia.lua --module econ.lua)
    for seed in "$@"; do
        args+=(--pair "$folder/selfplan/$seed" "$folder/breakwater/$seed")
    done
    python3 -I "$pilot/granary_pairs.py" --balances "${args[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv"
    python3 -I "$pilot/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
    python3 -I "$pilot/boat_responses.py" --scores "$out.csv" \
        "$folder/selfplan" "$folder/breakwater" >"${out}_moves.csv"
}
for seed in {600..615} 1323416794; do
    run_coast selfplan "$seed"
    at=
    if [[ $seed == 604 ]]; then at=5700000; fi
    run_coast breakwater "$seed" "$at"
done
score_coast "$work/default" {600..615}
score_coast "$work/high-coast" 1323416794
```

The [tower check](results/classic_sea_towers.csv) covers both seats of
all 34 games. Read the entire game here, before switching folders.
The paired boat comparison still uses the last shared sample.

```bash
python3 -I - "$folder" "$work/towers.csv" <<'PY'
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path("tools/classic_ai/pilots/recovery").resolve()))
import tower_range as tr

records = []
for n in [*range(600, 616), 1323416794]:
    for tag in ("selfplan", "breakwater"):
        d = Path(sys.argv[1]) / tag / str(n)
        end = json.loads((d / "report.json").read_text())["game_ms"]
        for seat in (1, 2):
            ev = tr.read(tr.game_log.path_lines(d / "game.log"), seat, end,
                         candidate=True, verify_spending=True)
            records.append(dict(seed=n, game=tag, seat=seat, game_ms=end, **ev))
assert len(records) == 68
tr.granary_pairs.write(Path(sys.argv[2]), records)
PY
```

For the exposed dock use `dest=$work/dock`. Run
`run_window "$tag" 604 breakwater 5700000 9000` for `yardhold`
and `dockfire`. For the release checks switch `exe` to the build
at `74c57ad435`, `folder` to a fresh directory and `dest` to
`$work/holds`. Run `run_coast breakwater "$seed" "$at"`, then
`run_window "$tag" "$seed" breakwater "$at" "$cap"` for
`dwell` and `moored` with the times in the table above.
Score each experiment with `territory_rows.py --deposits --withdrawals --fishing`,
repeating `--trial "$tag" "$dest/$tag/$seed"` for every output.
It shares a control row for runs that have the same seat and time window.

For `berth` use the three Low saves. For its full games and the
`dwell` retest, return to `$work/recent` and the simulator at
`f1ac24a243`. Call `run_coast` for 603, 608, 615 and 1323416794
with the new tag. To score them use the first two tools in
`score_coast` with `--label "$tag" --module econ.lua` and pairs
`"$folder/breakwater/$seed" "$folder/$tag/$seed"`. Score High
separately. For the release checks, repeat `run_coast breakwater`
in clean folders using the indicated builds and requested save times.
Use `cmp` on the original and new `ticks` files and check
`resume-$at/verified.json` after the run.
