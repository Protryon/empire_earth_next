# When help is already on the way

## Counting journeys

The [previous repair test](CLASSIC_REPAIRS_AND_STORAGE.md)
looked for an attacker at the building. A worker can die
halfway there, even when the destination is safe. We looked
at [both sides of 48 Prehistoric starts](results/classic_pressure_farjobs.csv)
on 729–776 from minute 45. In 1,128 combat deaths at least
25 tiles from home the last accepted job before contact or
before a withdrawal was gathering 672 times, repair 243,
attack 151 and construction 50. For 238 of the repair jobs
the order came within three minutes of contact. The order
before a withdrawal describes the original job. It does
not prove the worker kept walking toward the site.

An unfinished building can get helpers through the construction
queue, the search for an unattended foundation, the food
assignment pass or the [31-second idle repair pass](../../data/ai/classic_lua/civ.lua).
We replayed five problem positions with [an observer](../../tools/classic_ai/pilots/recovery/jobwatch.patch)
on each of these paths. All five matched the original ticks.
The [dispatch report](results/classic_pressure_jobtrips.csv) joins
the offer and accepted order by player, time, building and
worker. It counts any distance from home. A long trip starts
more than 15 tiles from the **building**. A distant death is
at least 25 tiles from **home**.

| Position and end minute | Combat deaths after a recent repair | Long trips among these | Never seen within five tiles |
| --- | ---: | ---: | ---: |
| 731 P2, 92 | 16 | 15 | 13 |
| 732 P2, 112 | 13 | 11 | 11 |
| 738 P1, 98 | 47 | 42 | 14 |
| 759 P2, 141 | 30 | 20 | 15 |
| 760 P1, 125 | 8 | 7 | 3 |
| **Total** | **114** | **95** | **56** |

We sampled the nearest approach about every four seconds
and included the site distance at death. Short visits between
samples can be missed. All 95 long-trip deaths had a matching
end record. Two came from the farm assignment pass. The
idle repair pass accounted for the other 93.

* On 731, Classic sent 19 helpers from more than 15 tiles
  to the archery range at (53,35). Twelve died during the
  foundation stage. None of those twelve was observed near
  the range. The building was eventually completed.
* On 732 two neighboring wall sections at (25,50) and
  (26,50) drew 48 accepted orders and ten deaths.
* On 759 **two different Granaries** on (63,48) drew 35
  orders and 18 deaths. Twelve of those workers were never
  seen near the site. An ID change at the same coordinates
  matters when measuring repeat construction.

## Which orders to withhold

We changed only the idle pass from Copper on, leaving all
helpers within 15 tiles eligible. A worker whose trip is
deferred remains available to another damaged building.
`singlefix` remembers an accepted long trip for three
minutes. If that worker is moving, it delays another long
trip to the same ID. `fallenfix` delays for 150 seconds
after a recent helper dies in combat. `awayfix` checks
for any known enemy influence near the site.

| [Five selected positions](results/classic_pressure_jobs.csv) | Ordinary | Moving helper | Death | Enemy influence |
| --- | ---: | ---: | ---: | ---: |
| Land losses / combat deaths | 424 / 358 | 287 / 223 | 314 / 250 | 384 / 320 |
| [Distant deaths after repairs](results/classic_pressure_jobs_crew_losses.csv) | 81 | 24 | 35 | 4 |
| Worker / military survivors | 567 / 196 | 703 / 239 | 625 / 216 | 618 / 193 |
| Military deaths | 445 | 580 | 558 | 547 |
| Buildings lost | 186 | 150 | 149 | 182 |
| Deposits | 261,107 | 289,210 | 286,470 | 284,046 |
| Military exchange | +12,535 | +2,015 | +785 | +3,505 |
| Net advantage | −67,434 | −29,985 | −43,467 | −30,497 |

Avoiding all enemy influence nearly removed this category
of loss. On 738 it increased combat deaths from 143 to 208
and left just eight workers. The military exchange worsened
under all three rules. We kept investigating the narrower
check for duplicate trips.

## Is the worker still headed there?

We tried comparing the reported movement target with the
building. The [binding](../../crates/ee_sim/src/ai/units_host.rs)
returns the location of the current goal. On 731 worker
33554814 left (64,63) for the archery range (53,35).
The [goal observer](../../tools/classic_ai/pilots/recovery/goalwatch.patch)
matched 3,306 ticks. The next repair check saw the worker
at (53,68) with a goal of (34,64). Comparing the goal
to a three-tile radius around the building misses ordinary
waypoints. [That rule](results/classic_pressure_walkdest.csv)
left 47 [distant repair deaths](results/classic_pressure_walkdest_crew_losses.csv).

`onecrew` keeps the accepted target only while each repair
pass still sees a moving helper. It [reduced combat deaths](results/classic_pressure_walkclean.csv)
from 358 to 343 on the first five maps but left
[85 distant deaths after repairs](results/classic_pressure_walkclean_crew_losses.csv).
On [five different maps](results/classic_pressure_walklandings.csv)
it reduced combat deaths from 437 to 357, increased surviving
workers from 499 to 573 and increased deposits from 249,590
to 260,694. [Distant repair deaths](results/classic_pressure_walklandings_crew_losses.csv)
there went from 33 to 27. Only part of the change in total
losses can be attributed directly to repair jobs.

One example explains the difference between remembering the
last repair and requiring continuous movement. On 738 worker
16777451 left for a wall at (63,43). The reported action
switched to `build` at (79,47) while still walking. The
militia recalled that worker at 65:53.386 from (64,44) with
three raiders nearby. At 66:01.842 Classic assigned worker
16777395 from (69,68) to that same section. The first worker
died 397 milliseconds later. The continuous movement rule
had already discarded the trip while the worker was building.

## Following a change of action

In two [tough defenses](results/classic_pressure_zonefixes.csv)
we compared a 30-second warning near a building with two
ways to track the helper. `zonefix` skips distant helpers
to a recent danger zone. `walkzone` adds that warning to
`onecrew`. `followfix` keeps the trip when a worker reports
`build` on the right target, but defers a helper only if
the previous one is moving. `joinfix` also defers while the
first worker is building.

| Policy | 738 combat deaths | 759 combat deaths | [Distant deaths after repairs](results/classic_pressure_zonefixes_crew_losses.csv) on both | Workers left | Army left |
| --- | ---: | ---: | ---: | ---: | ---: |
| Current | 143 | 136 | 45 | 112 | 14 |
| Recent danger | 133 | 157 | 18 | 107 | 19 |
| Danger and moving helper | 133 | 48 | 13 | 167 | 23 |
| Remember the build action | 116 | 83 | 24 | 166 | 32 |
| Also defer during construction | 82 | 123 | 18 | 175 | 18 |

On 759 the danger warning by itself reduced the number of
distant deaths after repairs from 23 to 11. Deposits fell by
12,950 and the town lost 15 more buildings. The same warning
on top of the moving helper rule saved 88 combat deaths
against the ordinary defense. We preferred to test whether
remembering construction worked without an area restriction.

We compared [all five earlier windows](results/classic_pressure_walkfollow.csv).
Remembering the build action reduced combat deaths from
358 to 247. [Distant deaths after repairs](results/classic_pressure_walkfollow_crew_losses.csv)
fell from 81 to 28 despite a rise from 1,461 to 1,553
accepted repair commands. A worker can take a different
job nearby. Workers left rose by 122, troops by 70 and
deposits by 27,479. Military deaths also rose by 151.

On [the next five positions](results/classic_pressure_walksame.csv)
the less selective `singlefix` reduced combat deaths from
437 to 344. It reduced [distant deaths after repairs](results/classic_pressure_walksame_crew_losses.csv)
from 33 to 15. It also missed Bronze by minute 118 on 768
and lost another 31 workers on 776. An end result in a
full control can fall after a shorter trial's cutoff. For
instance the 776 control loss came after minute 138 and
the trial stopped at minute 128.

[Remembering the worker while building](results/classic_pressure_walkagain.csv)
gave the same scores as `singlefix` on this second set.
[The last orders](results/classic_pressure_walkagain_crew_losses.csv)
tell the same story. Combined across the ten selected positions,
`followfix` cut distant deaths with repair as the last recorded
order from 114 to 43. Total combat deaths among land workers
fell from 795 to 591. The towns retained 202 more workers
and 85 more troops. The armies suffered 164 more deaths.
These towns had been picked for a problem with long journeys.

## Sixteen new maps

We tested `followfix` from Prehistoric on 777–792 using
[the same controls](CLASSIC_TOWN_ATTACKS.md#reproduction)
and alternating seats. We scored the last shared sample of each
pair, including the five pairs with different end times.
See [outcomes](results/classic_pressure_helpriver.csv)
and [repair histories](results/classic_pressure_helpriver_crew_losses.csv).

| Through 150 minutes or game end | Current | Follow the order |
| --- | ---: | ---: |
| Wins / losses / unfinished | 3 / 2 / 11 | 3 / 3 / 10 |
| Reached Bronze by cutoff | 14 | 13 |
| Repair orders | 4,133 | 4,301 |
| Distant deaths after repairs | 25 | 28 |
| All distant combat deaths | 194 | 187 |
| Land losses / combat deaths | 1,196 / 892 | 1,224 / 924 |
| Completed buildings lost | 307 | 391 |
| Workers / troops left | 2,202 / 871 | 2,087 / 734 |
| Deposits | 1,483,810 | 1,480,545 |
| Military exchange | −28,150 | −14,525 |
| Net advantage | 178,544 | 181,030 |

The policy missed its immediate goal here. The better exchange
and slightly higher net score also hid a lost town. On 778 P1
the new rule first deferred help to a granary and later walls.
It lost at 136:22. At the shared cutoff the control still had
31 workers against two. On 779 P2 the first two deferrals
were for finished settlements. The trial ended with 25 troops
against 163 for the control. The later outcomes include every
decision that changed after the first order. They cannot all
be attributed to the building that triggered it.


## Which buildings need the extra hands?

In [eight replays](results/classic_pressure_frontchecks.csv) we kept
the moving-worker check and changed which buildings it can
defer. `frontbuild` only limits help to unfinished buildings.
`frontstore` allows help to a completed granary, settlement,
dock, town center or capitol. Both let nearby workers join at
any time. [Last orders](results/classic_pressure_frontchecks_crew_losses.csv)
include all repair assignments made during a window.

| Selected windows | Current | Limit only on foundations | Exempt completed storage |
| --- | ---: | ---: | ---: |
| Distant deaths after repairs | 87 | 48 | 34 |
| All distant combat deaths | 158 | 112 | 81 |
| All land combat deaths | 552 | 472 | 444 |
| Completed buildings lost | 168 | 178 | 165 |
| Workers / troops left | 881 / 312 | 978 / 376 | 953 / 368 |
| Deposits | 443,177 | 451,120 | 472,373 |
| Military deaths | 768 | 912 | 906 |
| Reached Bronze by cutoff | 7 | 6 | 6 |

The selection included five earlier repair problems and
three bad results from the full run. On 759 the storage
exception saved 68 combat deaths. On 778 it left nine workers
at 138 minutes against 30 for the control and 48 for the
foundation rule. On 779 and 788 the foundation rule matched
the control scores. Test it on fresh games before changing
how the town responds to damaged buildings.

## Reproduction

Use the [duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction),
[window helpers](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction),
[raid controls](CLASSIC_RAID_TARGETS.md#reproduction) and
[town controls](CLASSIC_TOWN_ATTACKS.md#reproduction). Use
the original release binaries at `d2a10c3159` and `e362e762cc`
for `exe298` and `exe299`. Both sides start in Prehistoric
with Low resources and random civilizations. The verified
45-minute saves in `$work/saves/selfplan` span all three sets.

```bash
python3 -I - "$p" "$work/saves/selfplan" "$work/saves/selfplan" "$work/saves/selfplan" > "$work/farjobs.csv" <<'PY'
import csv
from pathlib import Path
import sys

sys.path.insert(0, sys.argv[1])
import crew_losses
import game_log
import worker_orders

writer = None
for start, folder in zip((729, 745, 761), sys.argv[2:], strict=True):
    for seed in range(start, start + 16):
        log = Path(folder) / str(seed) / "game.log"
        for seat in (1, 2):
            jobs = worker_orders.order_summary(game_log.path_lines(log), seat, per_death=True)
            deaths = (row for row in jobs.get("casualties", ()) if row["ms"] >= 2700000)
            groups = crew_losses.count_jobs(deaths)
            row = dict(seed=seed, seat=seat, **groups)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, row, lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)
PY
```

`crew_losses.py` examines the history from the beginning
of each game for full pairs. In a replay it sees only events
after resuming. A death immediately after loading can have
no visible job.

```bash
old_jobs() {
    exe=$exe298
    runner=$work/save298
    set_base 1bf0016232
}
next_jobs() {
    exe=$exe299
    runner=$work/run299
    set_base c497ad81fa
}
repair_results() {
    results "$1"
    python3 -I "$p/crew_losses.py" "${games[@]}" >"$work/${1}_crew_losses.csv"
}
five_jobs() {
    local dir=$1 label=$2
    shift 2
    games=()
    old_jobs
    play_window "$dir" 731 2 45 92 "$@"
    play_window "$dir" 732 2 45 112 "$@"
    play_window "$dir" 738 1 45 98 "$@"
    next_jobs
    play_window "$dir" 759 2 45 141 "$@"
    play_window "$dir" 760 1 45 125 "$@"
    repair_results "$label"
}
five_jobs tripbase jobs jobwatch singlefix fallenfix awayfix
python3 -I "$p/repair_walks.py" "$work"/tripbase/jobwatch/{731,732,738,759,760} >"$work/jobtrips.csv"
games=()
old_jobs
play_window tripdest 731 2 45 92 goalwatch
five_jobs tripdest walkdest fixdest
five_jobs cleanwalk walkclean onecrew

games=()
old_jobs
play_window zonework 738 1 45 98 zonefix walkzone followfix joinfix
next_jobs
play_window zonework 759 2 45 141 zonefix walkzone followfix joinfix
repair_results zonefixes

new_jobs() {
    local label=$1
    shift
    games=()
    next_jobs
    set_base 854ad8df6b
    play_window landwalk 762 1 45 103 "$@"
    play_window landwalk 763 1 45 105 "$@"
    play_window landwalk 768 2 45 118 "$@"
    play_window landwalk 769 1 45 150 "$@"
    play_window landwalk 776 2 45 128 "$@"
    repair_results "$label"
}
new_jobs walklandings onecrew
new_jobs walksame singlefix
five_jobs follow walkfollow followfix
new_jobs walkagain followfix

seeds=({777..792})
for n in "${seeds[@]}"; do
    play_pressure "$work/saves" followfix "$n" "$((1+n%2))" 9000
done
score_pair "$work/saves" selfplan followfix helpriver --module civ.lua
python3 -I "$p/crew_losses.py" --scores "$work/helpriver.csv" \
    "$work/saves/selfplan" "$work/saves/followfix" >"$work/helpriver_crew_losses.csv"

games=()
old_jobs
for spec in "731 2 92" "732 2 112" "738 1 98"; do
    read -r n seat end <<< "$spec"
    play_window frontwork "$n" "$seat" 45 "$end" frontbuild frontstore
done
next_jobs
play_window frontwork 759 2 45 141 frontbuild frontstore
play_window frontwork 760 1 45 125 frontbuild frontstore
set_base 854ad8df6b
play_window frontwork 778 1 45 138 frontbuild frontstore
play_window frontwork 779 2 45 140 frontbuild frontstore
play_window frontwork 788 1 45 135 frontbuild frontstore
repair_results frontchecks

for tag in onecrew zonefix walkzone followfix joinfix frontbuild frontstore; do
    lua "$p/repair_walks_tests.lua" "$work/scripts/$tag/classic_lua/civ.lua" "$tag"
done
```
