# Finding and attacking enemy miners

Classic sees a busy worker and a mine close together. It cannot
read the enemy's work order. We tried using that observation
twice, first when deciding **where to go** and then when choosing
**whom to hit**. The second use is worth further testing. The
first could repeatedly draw raiders away from working citizens.

## Was there a better destination?

We started from a verified minute 45 save, after playing from
Prehistoric. The [observer](../../tools/classic_ai/pilots/recovery/mine_sight.py)
checks that each saved control has exactly the same simulation
trace over the observation period. It joins the sightings to
the launch and excludes special responses to enemy towers.
The [observations](results/classic_pressure_minesight.csv) cover Copper
or later in ordinary land games.

| At launch | Five maps, visible now | Eight maps, recent reports |
|---|---:|---:|
| Eligible departures | 56 | 61 |
| Any enemy citizen visible | 15 | — |
| At least one busy | 10 | — |
| Any busy within two tiles of gold or iron | 6 | — |
| At least two together, reachable | 4 | 32 |
| Also clear of known armed buildings within nine tiles | 2 | 14 |
| Reachable and outside known weapons plus one tile | 2 | 23 |

On 882 the expected destination was already within four tiles
of the workers. On 895 the check from home suggested a change,
but the ordinary party picked the very same iron crew at
(28,46) when it stepped. All five [trials](results/classic_pressure_minepressure.csv)
matched the controls on every check. The [rosters](results/classic_pressure_minepressure_raid_parties.csv)
give 78 citizen kills in both sets.

The [memory experiment](../../tools/classic_ai/pilots/recovery/orehold.patch)
retained a sighting for up to three minutes, dropping it after
one minute if the location was visible without a fresh report.
It used crews of two or more working within two tiles of a
nonempty mine. It preferred fresher reports and added 15 seconds
per worker to the score, counting up to six. A reachable worker
position had to be clear of known armed buildings within nine
tiles. The eight maps include four from the first test. These
are counts of opportunities on the control path. A changed
order also changes the next sighting.

### What the parties actually killed

A citizen who dropped off gold two minutes ago can be running
away when killed. The [raid reader](../../tools/classic_ai/pilots/recovery/raid_parties.py)
now accepts `--recent-work`. It counts a miner once if the
work at death was gold or iron **or** the last positive deposit
by that player and unit in the previous five minutes was gold
or iron. A later deposit of another resource supersedes it.
The report includes deposits before the party launched when
the log contains them. A resumed log begins at the save. The
resource history is used only for measurement.

| Matched windows | Citizen kills, current → trial | Mining or recently delivering metal | Own soldiers lost by parties |
|---|---:|---:|---:|
| [Remember crews, first four](results/classic_pressure_mineshort_raid_parties.csv) | 68 → 52 | 22 → 14 | 104 → 94 |
| [Next four](results/classic_pressure_mineguard_raid_parties.csv) | 40 → 39 | 6 → 5 | 46 → 39 |
| [Use known range plus one, two maps](results/classic_pressure_mineedges_raid_parties.csv) | 14 → 12 | 4 → 5 | 39 → 29 |
| [Four workers seen in 90 seconds, five maps](results/classic_pressure_minehandling_raid_parties.csv) | 86 → 76 | 23 → 23 | 118 → 137 |
| Prefer exposed miners in combat, same five maps | 84 → 146 | 23 → 29 | 104 → 100 |
| [Combat preference, six further maps](results/classic_pressure_contacttest_raid_parties.csv) | 181 → 166 | 26 → 24 | 177 → 170 |

Of the eight parties actually dispatched to remembered crews,
none of their ten citizen victims was mining at death. Two
were moving and had delivered gold within five minutes. Use the
[first](results/classic_pressure_mineshort.csv) and [second](results/classic_pressure_mineguard.csv)
position reports alongside the party counts. The [range](results/classic_pressure_mineedges.csv)
and [larger crew](results/classic_pressure_minehandling.csv) variants reuse
maps and cannot be summed with those reports. Two comparisons
on 899 end at different times. Match a control on seed, seat
and common cutoff (`last_sample_ms` or `through_ms`).

## Fighting on arrival

The [combat experiment](../../tools/classic_ai/pilots/recovery/orecontact.patch)
only runs on land raid parties from Copper onward. It looks for
two or more eligible citizen targets. A busy one within two
tiles of a known nonempty mine gets the same preference as a
worker six tiles closer. Tower exclusions, soldier priority,
the route and existing valid targets are unchanged. The rule
is a guess. A worker repairing a building near a mine can
receive the same preference.

On [six further positions](results/classic_pressure_contacttest.csv)
only 902 changed the sample totals. We extended that game and
the three that changed in the first five to the original
150-minute limit. These [four extensions](results/classic_pressure_contactlong.csv)
show what happened on the sensitive maps. They are selected
cases, so the win rate is unsuitable for extrapolation.

| Seed and seat | Result, current → trial | Enemy land losses | Own citizen combat deaths | Change in net advantage using deposits |
|---|---|---:|---:|---:|
| 895 P1 | Limit → limit | 128 → 178 | 11 → 14 | +16,335 |
| 898 P2 | Win 120:45 → 135:35 | 132 → 112 | 2 → 1 | −6 |
| 899 P2 | Limit → win 85:06 | 17 → 162 | 14 → 2 | +25,898 |
| 902 P2 | Win 124:13 → 136:33 | 95 → 63 | 0 → 3 | −12,964 |

The result is the actual end. Losses and resources use the
last shared sample in each pair. On 899 that sample is at
85:00. The [parties](results/classic_pressure_contactlong_raid_parties.csv)
across these four games killed 171 citizens against 150, of
whom 24 against 19 were active or recent miners. They also
killed 41 fewer soldiers and lost 43 fewer of their own.

The [metal denial test](CLASSIC_METAL_RAIDS.md) looks at
receipts as well as kills. Enemy gold and iron deposits fell by
3,783 on 899 but **rose by 4,207** on 902. Across the four maps
the enemy gave up 704 metal while our side gave up 2,080. The
large fall in enemy deposits overall (16,051) mostly came from
other resources. The military exchange improved by 4,425.

On 899 the first mixed choice came at 2,814,186 ms, with one
likely miner among two citizens. The first different check in
a fresh run was at 2,815,151 ms. Group 6 had already left before
the save. The roster reader only counts launches seen in its
log with a Copper or later membership record. Use the position
report for the whole side, including earlier parties. We
replayed 895, 898 and 899 from Prehistoric on the faster Classic
unit reads. All **16,563** comparable post-save checks matched
across the three candidate games. The new [positions](results/classic_pressure_orerepeat.csv),
[purchases](results/classic_pressure_orerepeat_spend.csv) and
[parties](results/classic_pressure_orerepeat_raid_parties.csv) include
the opening. The live targeting rule stays unchanged for now.

## Reproduction

Start in a fresh work directory with the [frozen runner and group_base](CLASSIC_PLAYTEST_RECHECK.md#reproduction),
[play_pressure and window_pressure](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [set_base and play_window](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Rebuild the overlays with `prepare.py`, use Bash and set `exe` to
the release build of `7b5928825a`. Keep `EE_AI_EXP=deposits,spending`.
The controls play to 150 minutes from Prehistoric and must
pass the save and reload check. Output names omit `classic_pressure_`.

```bash
set -eo pipefail
group_base ebc298f42b
for n in 882 884 887 893 895 898 899 900 901 902 904 905 907 910 912; do
    play_pressure "$work/saves" selfplan "$n" 1 9000 2700000
done
mine_score() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$1.csv"
    python3 -I "$p/raid_parties.py" --recent-work "${games[@]}" >"$work/${1}_raid_parties.csv"
    games=()
}
games=()
play_window minepressure 882 2 45 95 busywatch busystore
play_window minepressure 884 1 45 110 busywatch busystore
play_window minepressure 887 1 45 108 busywatch busystore
play_window minepressure 893 1 45 95 busywatch busystore
play_window minepressure 895 1 45 100 busywatch busystore
mine_score minepressure
play_window minelook 882 2 45 95 orelookwatch
play_window minelook 884 1 45 110 orelookwatch
play_window minelook 887 1 45 108 orelookwatch
play_window minelook 893 1 45 95 orelookwatch
play_window minelook 895 1 45 100 orelookwatch
games=()
play_window mineshort 882 2 45 95 oreholdwatch orehold
play_window mineshort 887 1 45 108 oreholdwatch orehold
play_window mineshort 893 1 45 95 oreholdwatch orehold
play_window mineshort 895 1 45 100 oreholdwatch orehold
mine_score mineshort
play_window mineguard 898 2 45 96 oreholdwatch orehold
play_window mineguard 899 2 45 98 oreholdwatch orehold
play_window mineguard 905 1 45 112 oreholdwatch orehold
play_window mineguard 907 1 45 95 oreholdwatch orehold
mine_score mineguard
python3 -I "$p/mine_sight.py" \
    "$work/minelook/orelookwatch"/{882,884,887,893,895} \
    "$work/mineshort/oreholdwatch"/{882,887,893,895} \
    "$work/mineguard/oreholdwatch"/{898,899,905,907} >"$work/minesight.csv"
play_window mineedges 895 1 45 100 oreedge
play_window mineedges 899 2 45 98 oreedge
mine_score mineedges
play_window minehandling 882 2 45 95 orecontactwatch orecontact richore
play_window minehandling 884 1 45 110 orecontactwatch orecontact richore
play_window minehandling 895 1 45 100 orecontactwatch orecontact richore
play_window minehandling 898 2 45 96 orecontactwatch orecontact richore
play_window minehandling 899 2 45 98 orecontactwatch orecontact richore
mine_score minehandling
play_window contacttest 900 1 45 100 orecontact
play_window contacttest 901 2 45 90 orecontact
play_window contacttest 902 2 45 90 orecontact
play_window contacttest 904 1 45 100 orecontact
play_window contacttest 910 1 45 100 orecontact
play_window contacttest 912 1 45 100 orecontact
mine_score contacttest
play_window contactlong 895 1 45 150 orecontact
play_window contactlong 898 2 45 150 orecontact
play_window contactlong 899 2 45 150 orecontact
play_window contactlong 902 2 45 150 orecontact
mine_score contactlong
for n in 882 884 887 893 895; do
    cmp "$work/minepressure/busystore/$n/ticks" "$work/minepressure/busywatch/$n/ticks"
done
```

Switch `exe` to the release build of `340e483175`. Keep the
previous runs. Use the repository's `copper.compare` so the
comparison accounts for the replay's local input counter.

```bash
group_base cede6555d2
dir=$work/orerepeat
file=$work/orerepeat
args=(--label orecontact --module trial_groups.lua)
for n in 899 898 895; do
    seat=2
    if [[ $n == 895 ]]; then seat=1; fi
    play_pressure "$dir" selfplan "$n" "$seat" 9000
    play_pressure "$dir" orecontact "$n" "$seat" 9000
    cmp "$work/saves/selfplan/$n/ticks" "$dir/selfplan/$n/ticks"
    args+=(--pair "$dir/selfplan/$n" "$dir/orecontact/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$file.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${file}_spend.csv"
python3 -I "$p/raid_parties.py" --recent-work --scores "$file.csv" \
    "$dir/selfplan" "$dir/orecontact" >"${file}_raid_parties.csv"
python3 -I - "$work" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0, "tools/classic_ai")
import copper

root = Path(sys.argv[1])
for seed, ticks in (("895", 7376), ("898", 6365), ("899", 2822)):
    a, b = (root / group / "orecontact" / seed for group in ("orerepeat", "contactlong"))
    assert copper.compare(a, b) == ticks
PY
python3 -I "$p/mine_sight_tests.py"
python3 -I "$p/raid_parties_tests.py"
lua "$p/mine_sight_tests.lua" "$work/scripts"
for name in minepressure mineshort mineguard mineedges minehandling contacttest contactlong orerepeat; do
    for f in docs/Ai/results/classic_pressure_"$name"{,_raid_parties}.csv; do
        cmp "$f" "$work/${f#docs/Ai/results/classic_pressure_}"
    done
done
cmp docs/Ai/results/classic_pressure_minesight.csv "$work/minesight.csv"
cmp docs/Ai/results/classic_pressure_orerepeat_spend.csv "$work/orerepeat_spend.csv"
```

## Eight further openings

On 913, 914 and 916–921 a [second screen](results/classic_pressure_autumncontact.csv)
ran from minute 45 through 105. The candidate controlled P1
on even seeds, P2 on odd seeds. The eight games matched
**all 33,752 lines** of the resumed traces, including one
load marker per game. Only 916 reported a mixed choice. In
the [26 recorded raids](results/classic_pressure_autumncontact_raid_parties.csv)
on each side, eight citizen kills included five current or
recent miners. The preference rarely has an opportunity to
change the order.

Use `340e483175`, `group_base cede6555d2` and the helpers above
with an empty `$work/saves`.

```bash
games=()
for n in 913 914 {916..921}; do
    seat=$((1+n%2))
    play_pressure "$work/saves" selfplan "$n" "$seat" 9000 2700000
    play_window autumncontact "$n" "$seat" 45 105 orecontact
    t=$work/autumncontact/orecontact/$n/ticks
    cmp -n "$(wc -c <"$t")" "$t" "$work/saves/selfplan/$n/resume-2700000/ticks"
done
mine_score autumncontact
for f in docs/Ai/results/classic_pressure_autumncontact{,_raid_parties}.csv; do
    cmp "$f" "$work/${f#docs/Ai/results/classic_pressure_}"
done
```
