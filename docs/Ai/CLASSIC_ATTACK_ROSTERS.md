# Which attacks actually got through?

The [town attack test](CLASSIC_TOWN_ATTACKS.md) counted orders
and whole-game losses. On 767, 780 and 792, similar numbers of
troops left for the enemy town. The targets they actually hit
were very different. The ordinary attack rule stays in place.
Classic now records who went on each attack so a playtest can
answer the same question.

## Counting

A group sends `push.sent` in chunks of up to 20 unit IDs
before `army.push sent`. A class upgrade that replaces a
member emits `push.swap`. Raid records still use `party`.
[The reader](../../tools/classic_ai/pilots/recovery/raid_parties.py)
checks the launch time, group, roster length and duplicate IDs.
It tracks hits and credits the last hit of a matching death to
the active party until the group is done, gone or the sample
ends. The enemy can still lose units elsewhere during that time.

A member can go out twice. `sent` is summed across launches.
`back` is the size when the group finishes. An unfinished
group leaves that column empty. Troop exchange uses the base
replacement price and leaves workers and buildings separate.
A missing hit prevents credit. Older traces with no victim ID
need a unique hit on the same tile in the tick. The `by_tile`
field counts those troop matches. Neither a razed building nor
a dead worker tells us how much output the enemy actually lost.

## Four replays

Each row counts town attacks only, grouped by the rule that
allowed them. `rollcall` is the normal policy. `rollpair` can
also send troops with a two-epoch lead if the departing force
can cover the remembered army and twice the strongest single
defense. A normal launch under `rollpair` still counts as
ordinary. We selected these positions because the results
differed and held the same time limit for both seats of a pair.

| Seed | Policy | Rule | Groups | Sent | Enemy citizens | Completed buildings | Enemy troops | Own troops lost |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 767 | rollcall | Ordinary | 0 | 0 | 0 | 0 | 0 | 0 |
| 767 | rollpair | Earlier | 3 | 136 | 76 | 22 | 6 | 52 |
| 773 | rollcall | Ordinary | 2 | 87 | 3 | 2 | 2 | 25 |
| 773 | rollpair | Earlier | 2 | 55 | 6 | 3 | 0 | 6 |
| 780 | rollcall | Ordinary | 2 | 91 | 30 | 7 | 2 | 18 |
| 780 | rollpair | Earlier | 3 | 98 | 21 | 51 | 16 | 33 |
| 780 | rollpair | Ordinary | 1 | 34 | 22 | 16 | 0 | 7 |
| 792 | rollcall | Ordinary | 1 | 48 | 19 | 6 | 0 | 20 |
| 792 | rollpair | Earlier | 2 | 90 | 1 | 1 | 14 | 31 |

On 767, the early groups destroyed enough economic targets to
make a poor troop exchange worth investigating. This side won
41 minutes sooner in the extended replay. On 780 the later
ordinary launch got more workers than all three early groups
combined. On 792 the ordinary attack left at 79:57, five minutes
after the alternative's first group. It reached the workers
and the game ended 24 minutes sooner.

Read the [launch records](results/classic_pressure_rolltown_parties.csv)
with the [orders](results/classic_pressure_rolltown_push.csv) and
[whole-game results](results/classic_pressure_rolltown.csv). The shared
cutoff for 792 is 91 minutes. The other three reach 150.
The [longer comparison](CLASSIC_TOWN_ATTACKS.md) covers the
outcomes beyond those cutoffs.

## Two siege checks

Both checks count siege and artillery among the actual departing
IDs, including a Samson when its class is in those families.
They share the previous two-defense rule as their control.

* 761 P2. `ramlead` allows a single epoch of advantage with two
  engines. Three qualified. It sent 34 troops instead of 48
  and reached eight completed buildings instead of six. Neither
  attack killed a citizen. Its 15 lost troops cost 2,300 against
  120 killed. The control lost 26 worth 1,770 and killed seven
  worth 420. The whole army traded better in the alternative,
  including fights elsewhere.
  [Scores](results/classic_pressure_ramfirst.csv),
  [orders](results/classic_pressure_ramfirst_push.csv),
  [replay](results/classic_pressure_ramsearly.csv),
  [launches](results/classic_pressure_ramsearly_push.csv),
  [members](results/classic_pressure_ramsearly_parties.csv).
* 774 P2. `ramedge` keeps the two-epoch lead and counts one
  defense when at least one engine can go. One qualified on
  the first launch. Four attacks sent 118 troops, killed 45
  troops and lost 44. The two control attacks sent 48, killed
  eight and lost 16. Both got nine workers. The new rule left
  46 troops at the cutoff against 57 for the control.
  [Scores](results/classic_pressure_ramsecond.csv),
  [orders](results/classic_pressure_ramsecond_push.csv),
  [replay](results/classic_pressure_ramslate.csv),
  [launches](results/classic_pressure_ramslate_push.csv),
  [members](results/classic_pressure_ramslate_parties.csv).

All four siege games were still running at 150 minutes. A
single siege unit can be expensive to lose. These two examples
give little reason to lower the force requirement for one.

## Reproduction

Use the final [town attack setup](CLASSIC_TOWN_ATTACKS.md#reproduction)
with `e362e762cc`, `run299`, `854ad8df6b` and the same verified
45-minute saves. Keep the `paircrew` full runs for the replay
check. Each of the twelve instrumented windows matched every
available reference tick through its end, including the four
siege windows. The logging changes are the only changes in
`rollcall` relative to `crosscrew` and in the three corresponding
observer overlays.

```bash
games=()
for spec in "761 ramlead ramfirst" "774 ramedge ramsecond"; do
    read -r n alt label <<< "$spec"
    play_window rams "$n" 2 45 150 paircrew "$alt"
    seeds=("$n")
    compare_attacks rams paircrew "$label" "$alt"
done

roster_compare() {
    local label=$1 base=$2 alt=$3 n
    shift 3
    local -a paths=()
    for n in "$@"; do paths+=("$work/attackids/$alt/$n"); done
    python3 -I "$p/window_pairs.py" --base "$work/attackids/$base" \
        --module army.lua --pushes "$work/${label}_push.csv" \
        --parties "$work/${label}_parties.csv" "${paths[@]}" >"$work/$label.csv"
}
for spec in "767 2 150" "773 2 150" "780 1 150" "792 1 119"; do
    read -r n seat cap <<< "$spec"
    play_window attackids "$n" "$seat" 45 "$cap" rollcall rollpair
done
play_window attackids 761 2 45 150 rollpair rolllead
play_window attackids 774 2 45 150 rollpair rolledge
roster_compare rolltown rollcall rollpair 767 773 780 792
roster_compare ramsearly rollpair rolllead 761
roster_compare ramslate rollpair rolledge 774
lua "$p/town_attack_tests.lua" "$work/scripts"
python3 -I "$p/raid_parties_tests.py"
```

For the tick check use `sim_oracle.load_difference` with the
full game and its replay, ending at the replay's last tick.
It compares the common time range when the original started
before the save. For the two siege checks use the corresponding
`rams` window in place of the full game.
