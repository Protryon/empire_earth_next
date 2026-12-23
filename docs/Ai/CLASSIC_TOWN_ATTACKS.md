# When to attack the town

Classic uses two forms of offensive pressure. A raid can target
an exposed group of workers. A town attack brings up to 48
soldiers to the edge of a base. Classic holds raids while it
organizes that attack. This experiment follows
[the land target change](CLASSIC_RAID_TARGETS.md).

## How many soldiers can leave?

The [decision](../../data/ai/classic_lua/army.lua) requires at
least 20 available units. If their strength looks good, the
attack takes all but a fifth, keeping at least four at home.
It still needs 20 after that deduction. With 20–23 available
the planner can hold a raid even though the attack cannot go.
These are repeated checks while the force grows.

We tried two changes from Copper on. `openraid` releases
the hold while the reserve is too small. `smalldrive` keeps
the guards but sends 16–19 soldiers if necessary. On
[730 and 734](results/classic_pressure_understaff.csv), the observer
saw [13 and 67 checks](results/classic_pressure_understaff_push.csv)
where strength qualified, there was no raid and too few
could leave. Releasing the hold got one more raid. A smaller
attack won 734 just 1.2 seconds before the 96-minute cutoff.

We repeated the test with the new land targets in the trial
seat. [The old targets](results/classic_pressure_newgate_push.csv)
showed another 43 such checks in `leadwatch`. Compare
[`crosscrew` with each change](results/classic_pressure_gatepairs.csv)
on the same saves. [Releasing the hold](results/classic_pressure_gatepairs_push.csv)
14 times left the totals at 22 raids and eight attacks. Sending
the smaller force produced four small attacks out of eight.
Our land citizen losses rose from 33 to 43, including eight
additional combat deaths. Enemy citizen losses rose by two
and seven fewer enemy buildings fell. Keep the guard count
and departure minimum.

## How many defenses count?

An [earlier experiment](CLASSIC_STRATEGY.md) used the two
strongest local towers on four maps. This time we require
an epoch lead and test a conservative upper bound on the
power of two defenses. The fallback can operate alongside
the ordinary decision.

Classic measures power as hit points times attack. The enemy
estimate takes the higher of remembered soldier strength and
observed strength. It adds a quarter of the power of every
remembered armed building within 30 tiles of the target.
The ordinary rule requires a two-to-one lead using **all**
available troops. A strong army can spend an hour outside
a town with a ring of towers.

The [observer](../../tools/classic_ai/pilots/recovery/pushwatch.patch)
also priced the force that could actually leave. We tried two
fallbacks only after the normal check failed. Both require
Bronze or later, at least two epochs ahead, no local threat,
no current raid and at least 20 departing. The force leaving
must have twice the power of the enemy army plus either one
or two copies of the **strongest** remembered defense. For
example, with an army of 40,000 and a top tower contribution
of 30,000, the stricter test requires 200,000 departing.
The target, tower avoidance and retreat rules stay the same.

In [four selected windows](results/classic_pressure_attackedge_push.csv)
there were 56 checks that could pass the first test, 22 the
second. No departing force on these 56 checks had a Samson,
a recognized long-range siege weapon or a siege-class unit.
The observer found no other unembarked siege-class unit on
these checks either. These are checks, so many refer to the
same troops. We cannot infer how a siege force would perform
from this experiment.

The [Lua binding](../../crates/ee_sim/src/ai/units_bind.rs)
exposes rams, Samsons and guns as `soldier`. Counting a
`siege` category misses them. The corrected observer reads
the class's AI kind (20 for siege or 16 for artillery), as
Classic's [counterattack](../../data/ai/classic_lua/militia.lua)
does. The separate `guns` count covers the six weapons in
the shelling tactic. We reran the checks after correcting
the observer and compared every tick with the saved game.

| [733, 736, 739, 744](results/classic_pressure_attackedge.csv) | Normal | One copy | Two copies |
| --- | ---: | ---: | ---: |
| Town attacks / raids | 5 / 49 | 10 / 34 | 9 / 38 |
| Soldiers dispatched on town attacks | 194 | 331 | 325 |
| Land losses / combat deaths | 79 / 24 | 105 / 45 | 105 / 47 |
| Enemy land / building losses | 481 / 190 | 541 / 231 | 535 / 264 |
| Own workers / army left | 760 / 365 | 779 / 302 | 786 / 374 |
| Net advantage | +190,889 | +183,149 | +191,945 |

The two-copy rule's additional 23 combat deaths all came
from 733 P1. The original nine died to a tower. The additional
workers died 35–42 tiles from home. Of the 23, 21 already had
a recall before contact. A successful attack and a costly
worker movement can occur in the same game.

## With the new raid targets

On [737 P2](results/classic_pressure_pairmine.csv) the land target
change had cost a win by 150 minutes. Both attack tests
[replaced 25 raids and zero town attacks](results/classic_pressure_pairmine_push.csv)
with 11 raids and four attacks by the last common sample,
119:30. Both won at 119:39. Enemy citizen losses grew from
107 to 172 and buildings lost from 24 to 75. Own land
losses stayed at 11. The army left was 100 against one,
up from 36 against 15.

In [five new positions](results/classic_pressure_pairlead.csv)
we kept the stricter test. [Attacks](results/classic_pressure_pairlead_push.csv)
rose from eight to 17. Two wins became three when 757 ended
at 149:49. Own land losses went from 133 to 135, military
strength by headcount from 697 to 579, and enemy citizen
losses from 899 to 892. The other maps already favored us.

## From Prehistoric

[Sixteen new pairs](results/classic_pressure_towndrive.csv) began
in Prehistoric with the reachable raid targets on both
sides. The candidate seat alternates. Each version had one
win, two losses and 13 games still going at 150 minutes.
Only four games changed simulation ticks.

| Through 150 minutes or first finish | Current | Two copies |
| --- | ---: | ---: |
| [Town attacks / raids](results/classic_pressure_towndrive_push.csv) | 6 / 157 | 11 / 159 |
| Soldiers sent on town attacks | 205 | 393 |
| Land losses / combat deaths | 1,531 / 1,213 | 1,531 / 1,210 |
| Workers / army left | 1,882 / 766 | 1,869 / 768 |
| Military deaths / buildings lost | 2,856 / 590 | 2,887 / 583 |
| Enemy land / building losses | 1,160 / 743 | 1,301 / 749 |
| Own deposits | 1,526,879 | 1,523,668 |
| Enemy deposits | 1,525,111 | 1,511,528 |
| Military exchange | −4,665 | −12,200 |
| Net advantage | −7,928 | −1,891 |

On 761 and 767 the enemy lost 44 and 101 additional land
citizens. The remaining two changes sum to four fewer.
On 767 alone the enemy deposited 9,395 less. Nine attacks
turned back below 60% of their starting strength, compared
with four before. A retreat counts even when the survivors
have not yet reached home.

## Do the attacks help later?

We reran **only the four changed pairs** with a 210-minute
limit. All eight full tick streams exactly matched the original
streams through 150 minutes. The longer runs use the same
script on each side throughout.

| [Extended games](results/classic_pressure_towntime.csv) | Current | Two copies |
| --- | ---: | ---: |
| 761 | Time limit | Time limit |
| 763 | Time limit | Win at 209:39 |
| 767 | Win at 199:44 | Win at 158:22 |
| 773 | Time limit | Time limit |

[The orders](results/classic_pressure_towntime_push.csv) and resources
stop at the earlier shared cutoff. On 763 at 209:30 the control
had left the opponent with zero workers and one soldier. The
trial left one worker and zero soldiers. A single survivor
mattered. The clearest win came 41:22 sooner on 767.

Across these four pairs, enemy land losses increased by 264
but enemy deposits also rose by 5,901. Our own deposits fell
by 21,238 and we had 115 fewer troops left. On 773 alone
our net advantage fell by 18,390. We repeated the test on
fresh maps before deciding whether the faster wins justified
the cost.

## Did any town have siege?

We replayed [four more positions](results/classic_pressure_guns.csv)
with IDs and group assignments for the siege units. The
corrected observer matched 7,376 ticks on each map. An earlier
probe on 761 drifted after 163 ticks, before its first
logged strength check. We excluded it. Five short replays
of that opening, including two with that original probe,
all matched through minute 49. We have no confirmed cause
for the isolated difference.

On [761 and 774](results/classic_pressure_guns_push.csv) 18 of 70
and 50 of 67 one-defense opportunities respectively had
siege in the departing force. On 774 that included 32
checks with a Samson. No qualifying departure on 763 or
767 had siege. All counts refer to the unmodified AI's
potential parties. A party taking the first opportunity
will change later decisions. To see when rams joined a
different group, match `siege.ready` to `push.check` at the
same game time and player. `rank` is one-based with zero
for units outside the available list. Only ranks 1 through
`n` would leave with this party.

## A second set of sixteen

[New games from Prehistoric](results/classic_pressure_townriver.csv)
changed on five maps. Four reached the time limit both
ways. The fifth, 792, took **24:39 longer to win**. On 780
the trial finished minute 150 with just 32 troops against
one, compared with 98 against 11 before. Enemy workers
fell from 103 to 26 there. The net advantage on that map
rose by 10,105.

| 777–792 at the common cutoff | Ordinary | Two defenses |
| --- | ---: | ---: |
| Final wins / losses / time limits | 3 / 2 / 11 | 3 / 2 / 11 |
| Bronze / Dark / Middle or later | 14 / 12 / 10 | 14 / 11 / 10 |
| [Town attacks / raids](results/classic_pressure_townriver_push.csv) | 21 / 192 | 28 / 182 |
| Land losses / combat deaths | 1,234 / 930 | 1,242 / 935 |
| Enemy land / building losses | 1,542 / 749 | 1,532 / 791 |
| Military deaths | 2,703 | 2,803 |
| Workers / army left | 2,175 / 870 | 2,184 / 772 |
| Enemy army left | 877 | 847 |
| Deposits | 1,484,397 | 1,495,069 |
| Enemy deposits | 1,325,797 | 1,311,823 |
| Military exchange | −27,390 | −34,905 |
| Net advantage | +155,978 | +172,671 |

Across all 32 starts, attacks rose from 27 to 39, enemy
land losses by 131 and enemy buildings destroyed by 48.
Our combat deaths among land citizens increased by two,
military deaths by 131. The military exchange got 15,050
worse. The net advantage improved by 22,730. Both rules
finished with four wins, four losses and 24 time limits.

## Four more long games

Again we [ran the changed time limits to 210 minutes](results/classic_pressure_townmore.csv)
and matched every old tick in all eight games. Six of the
eight now ended in wins. The difference between a cap and
a win matters more here than the resource totals.

| Seed | Seat | Ordinary | Two defenses |
| --- | ---: | --- | --- |
| 779 | 2 | Win at 185:58 | Win at 181:34 |
| 780 | 1 | Win at 172:40 | Win at 155:09 |
| 783 | 2 | Win at 199:28 | Time limit |
| 790 | 1 | Win at 185:06 | Time limit |

The [common samples](results/classic_pressure_townmore_push.csv)
show a gain of 666 in net advantage across these four maps,
but military deaths rose by 139 and our army at cutoff fell
from 557 to 322. On 790 the four ordinary attacks sent 48,
40, 48 and 48 soldiers. The trial planned seven attacks in
the same period, none larger than 38. At the shared cutoff
the opponent had 96 workers left, compared with zero under
the ordinary policy. On 783 four attacks had already left
before the first new opportunity. The trial launched a
32-soldier party only seconds before the ordinary launch,
yet the two games finished very differently.

**Keep the ordinary rule.** Across the eight extended
pairs, the extra attacks converted one timeout and gave
up two wins. Some towns benefited, especially on 767 and
780. Check whether the force is large enough and whether
the town has already been attacked before allowing more
exceptions. The armaments and dispatch records alone
cannot tell us which group inflicted the losses.

## Reproduction

Use the [Bash duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction),
[window helpers](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
and [raid controls](CLASSIC_RAID_TARGETS.md#reproduction).
Keep the simulator and installation for each set of verified
45-minute saves. Use the current report tools and pilot recipes.
All games use Low resources and random civilizations.

Compare two policies from the same save with `window_pairs.py`.
The `pair` field names the alternative, so filter on it when
adding up repeated control rows. Scores and orders stop at the
earlier last common sample for each pair. Results and end times
are for each individual run. A short window can show `cap` when
a full control continued and won later.

```bash
compare_attacks() {
    local group=$1 first=$2 label=$3
    shift 3
    local -a paths=()
    local n t
    for n in "${seeds[@]}"; do
        for t in "$@"; do paths+=("$work/$group/$t/$n"); done
    done
    python3 -I "$p/window_pairs.py" --base "$work/$group/$first" \
        --module army.lua --pushes "$work/${label}_push.csv" \
        "${paths[@]}" >"$work/$label.csv"
}

# save298, d2a10c3159, 1bf0016232
games=()
play_window drive 730 1 45 78 pushwatch openraid smalldrive
play_window drive 734 2 45 96 pushwatch openraid smalldrive
seeds=(730 734)
compare_attacks drive pushwatch understaff openraid smalldrive

games=()
for spec in "733 1 98" "736 1 110" "739 2 117" "744 1 131"; do
    read -r n seat end <<< "$spec"
    play_window drive "$n" "$seat" 45 "$end" pushwatch edgepush pairpush
done
results attackedge
python3 -I "$p/push_orders.py" "${games[@]}" >"$work/attackedge_push.csv"
python3 -I tools/classic_ai/worker_orders.py "$work/drive/pairpush/733/game.log" \
    --player 1 --per-death --evacuations >"$work/733.json"

games=()
play_window drive 737 2 45 150 dryraid dryedgepush drypairpush
seeds=(737)
compare_attacks drive dryraid pairmine dryedgepush drypairpush
```

For [the next set](CLASSIC_RAID_TARGETS.md#replaying-the-full-games)
switch to `run299` with `e362e762cc` and `set_base c497ad81fa`.
`leadwatch` observes the old decision. `crosscrew` changes
the land targets for the compared seat.

```bash
games=()
for spec in "747 114" "748 88" "756 106"; do
    read -r n end <<< "$spec"
    play_window guardgate "$n" 1 45 "$end" leadwatch loosecrew smallcrew
done
python3 -I "$p/push_orders.py" "${games[@]}" >"$work/newgate_push.csv"
seeds=(747 748 756)
for spec in "747 114" "748 88" "756 106"; do
    read -r n end <<< "$spec"
    play_window guardgate "$n" 1 45 "$end" crosscrew
done
compare_attacks guardgate crosscrew gatepairs loosecrew smallcrew

games=()
seeds=(751 752 754 757 760)
for spec in "751 1" "752 2" "754 1" "757 2" "760 1"; do
    read -r n seat <<< "$spec"
    play_window pairlead "$n" "$seat" 45 150 crosscrew paircrew
done
compare_attacks pairlead crosscrew pairlead paircrew
```

Keep `run299` with `e362e762cc` and change the AI on both
sides for the next maps. These also supply the controls for
[the new Bronze comparisons](CLASSIC_COPPER_GAPS.md).

```bash
town_scores() {
    local group=$1 label=$2
    score_pair "$work/$group" selfplan paircrew "$label" --module army.lua
    python3 -I "$p/push_orders.py" --scores "$work/$label.csv" \
        "$work/$group/selfplan" "$work/$group/paircrew" >"$work/${label}_push.csv"
}
set_base 854ad8df6b
seeds=({761..792})
for n in "${seeds[@]}"; do
    seat=$((1+n%2))
    play_pressure "$work/saves" selfplan "$n" "$seat" 9000 2700000
    play_pressure "$work/saves" paircrew "$n" "$seat" 9000
done
seeds=({761..776})
town_scores saves towndrive
seeds=({777..792})
town_scores saves townriver
seeds=(761 763 767 773)
for n in "${seeds[@]}"; do
    for t in selfplan paircrew; do play_pressure "$work/townlate" "$t" "$n" 2 12600; done
done
town_scores townlate towntime
for n in 761 763 767 773; do
    for t in selfplan paircrew; do
        old=$work/saves/$t/$n/ticks
        cmp -n "$(wc -c <"$old")" "$old" "$work/townlate/$t/$n/ticks"
    done
done
seeds=(779 780 783 790)
for n in "${seeds[@]}"; do
    for t in selfplan paircrew; do
        play_pressure "$work/riverlate" "$t" "$n" "$((1+n%2))" 12600
        old=$work/saves/$t/$n/ticks
        cmp -n "$(wc -c <"$old")" "$old" "$work/riverlate/$t/$n/ticks"
    done
done
town_scores riverlate townmore
games=()
for n in 761 763 767 774; do play_window guns "$n" 2 45 150 gunwatch; done
results guns
python3 -I "$p/push_orders.py" "${games[@]}" >"$work/guns_push.csv"
lua "$p/town_attack_tests.lua" "$work/scripts"
```
