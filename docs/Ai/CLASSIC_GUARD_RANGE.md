# How far should a home guard chase?

A soldier on defence can die at an enemy mine without the
army launching a raid. The [group controller](../../data/ai/lib/groups.lua)
looks for enemies around the post **and** within six tiles of
the current group centre. The second circle moves with the
fight. Every new group of targets can draw the guard another
six tiles from its post.

## Linking losses to orders

We logged the [soldier's assignment](../../tools/classic_ai/pilots/recovery/marchwatch.patch)
after the orders, including group, role, town position and
militia duty. Each observer was compared against a separate
matching game with no observer. The [reader](../../tools/classic_ai/pilots/recovery/defender_routes.py)
rejects a stale observation after 35 seconds or a changed unit
class. This gives the last known assignment when the soldier
died. It cannot establish which order caused the death.

| [Six threatened seats](results/classic_pressure_defender_routes.csv) from minute 45 | Normal | [Draw on age reserve](CLASSIC_DEFENSE_FUNDING.md) |
|---|---:|---:|
| Enemy-caused military deaths | 1,286 | 1,486 |
| Linked to a recent assignment | 1,153 | 1,356 |
| Last assigned to defend | 773 | 842 |
| On defence, died beyond the town radius | 187 | 278 |
| Of these, attacking at death | 186 | 273 |
| Of these, died more than 35 tiles out | 65 | 109 |
| Assigned to militia | 33 | 43 |
| Militia losses beyond town radius | 0 | 0 |

The town radius in all observations was 25. This is the radius
used by the army's reserve. The economy has a separate claim
that can expand. The distance in the death record is an integer.
The decision uses the exact squared distance between tiles.

On 889 two new spearmen in the funded town died to enemy
citizens beyond the radius. On 890 the funded town lost
103 of 127 linked defenders outside. Yet it also reduced
citizen losses by 145. Chasing a retreating army can be worth
the price. These cases call for testing where the soldiers
should fight as well as how many to buy.

## Early comparisons

[Four saved positions](results/classic_pressure_rimguard.csv) compare
land groups on defence in the army or the reserve from Copper
on. If the post is inside the town radius, `rimkeep` removes
targets beyond that radius, retaining the others in order.
It cancels an attack on an excluded target only if the soldier
is still acting on that group's order. It leaves outpost
groups, fleets, raid parties and attacks on town alone.

| Four windows | Citizen deaths in combat | Soldiers lost | Enemy soldiers lost | Workers | Deposits |
|---|---:|---:|---:|---:|---:|
| Current | 201 | 423 | 304 | 486 | 142,439 |
| Keep within town radius | 160 | 378 | 339 | 540 | 153,566 |
| Allow four more tiles | 183 | 391 | 325 | 495 | 146,175 |
| Allow soldiers and ships beyond | 218 | 439 | 328 | 443 | 140,951 |
| Switch off civilian targets near a soldier | 203 | 437 | 319 | 454 | 143,613 |

In [four more windows](results/classic_pressure_moreguarding.csv)
the same limit saved two citizens, lost 31 workers from the
end count, lost 101 fewer soldiers and killed 93 more.
The [first](results/classic_pressure_rimguard_raid_parties.csv) and
[second](results/classic_pressure_moreguarding_raid_parties.csv)
party ledgers cover launches seen from the save onward.

### Through minute 150

On [these eight positions](results/classic_pressure_lateguarding.csv),
land combat deaths among citizens fell from 1,106 to 812 and
military losses from 1,573 to 1,399. Military exchange rose
from +5,120 to +26,380. Deposits rose from 518,605 to 570,959.
The surviving worker count grew from 585 to 728. The [recorded
raids](results/classic_pressure_lateguarding_raid_parties.csv) account
for only part of the fighting.

Both versions lost 885 and 891 and reached the limit on the
other six. On 889 the town reached Renaissance instead of
Bronze, with 153 workers against 94 and 128 military units
against 16. On 884 the limit cost **98 additional citizen
deaths** even though 59 fewer soldiers died. On 891 the town
lost almost eight minutes sooner. The controls and candidates
are scored at the same last sample in each pair, including the
two losses.

## Unselected starts

On 16 [Low games from Prehistoric](results/classic_pressure_september.csv)
the limit saved 67 citizens and 14 soldiers. Enemy land citizen
losses rose by 140. Both sides of the test produced one win,
two losses and 13 unfinished games. The guard's owner ended
with 81 fewer workers and 90 fewer military units, including
three fewer age advances. Deposits hardly moved (+992) while
opponents deposited 25,628 more. Military exchange improved
by 6,365. The combined margin on credited resources and losses
fell by 9,421. See [spending](results/classic_pressure_september_spend.csv)
and the [raid parties](results/classic_pressure_september_raid_parties.csv).

[Four shorter comparisons](results/classic_pressure_boundary.csv)
varied when to stop chasing. Staying close to the assigned post
alone (`postlimit`) lost 137 workers. Allowing the union of
post and town (`guardunion`) saved eight citizens but left
11 fewer workers. Restricting only posts in the inner 12
tiles (`rimstation`) added eight workers and ten soldiers
with almost identical deposits. The other trials reacted to
an intruder, a threat report, a nearby enemy in reach, a
soldier inside the post, or a soldier in range of a citizen.
The [party records](results/classic_pressure_boundary_raid_parties.csv)
also cover changes to subsequent attacks. No pursuit limit
on its own justified a default change.

## The blind spot at the post

A separate problem occurs **exactly at the assigned tile**.
The controller normally searches twice. It skips the second
search when both centres coincide. A group meant to watch
12 or 25 tiles could therefore see an attacker eight tiles
from its post before arriving and lose that attacker as soon
as it reached the post. The wider search uses ordinary visible
enemies and preserves personal range at small posts.

In [the first four windows](results/classic_pressure_guardpost.csv)
the observer recorded 1,854 calls at such a post. These
include repeat visits and calls without an intruder. The
checksums matched play without logging. Citizen deaths fell
from 201 to 142 with the full post, 160 with a town limit and
152 with both. See the [raids](results/classic_pressure_guardpost_raid_parties.csv).

[Playing through minute 150](results/classic_pressure_dutyreach.csv)
on the eight threatened positions gave the following paired
results. On 885 the different losses set different cutoffs,
so the control totals differ slightly. The same six other games
reached the cap in every branch. The full post alone also
kept 891 alive. Both changes together delayed both losses.
See the [raid parties](results/classic_pressure_dutyreach_raid_parties.csv).

| Eight windows | Citizen combat deaths | Soldiers lost | Workers | Army | Deposits | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| Control for full post | 1,123 | 1,573 | 590 | 77 | 518,448 | +6,250 |
| Full post | 1,053 | 1,553 | 629 | 73 | 543,613 | +25,210 |
| Control for both | 1,143 | 1,573 | 581 | 77 | 518,665 | +6,880 |
| Full post and town limit | 645 | 1,487 | 858 | 262 | 633,440 | +16,365 |

On 892 the full post alone cost 200 extra citizen deaths.
With the limit it saved 39. On 891 the opposite happened.
These positions were selected for difficulty. They can
expose a mechanism and greatly exaggerate its typical effect.

The [scoped rule](../../tools/classic_ai/pilots/recovery/postcenter.patch)
enables the radius for land armies and reserves when defending
in Classic from Copper onward outside Deathmatch. The other
callers keep their previous behaviour. In [eight shorter
windows](results/classic_pressure_centerpost.csv) from the newer
games it cut deaths from 331 to 225 and soldier losses from
889 to 829. It added 67 workers, 14 soldiers and 11,674
deposits. The gain in citizens came mainly from 922 and 913.
See the [raids](results/classic_pressure_centerpost_raid_parties.csv).

The [same positions with both rules](results/classic_pressure_centerboth.csv)
saved 100 citizens and ended with 19 extra soldiers. They added
17 workers and 1,005 deposits. The extra [raids](results/classic_pressure_centerboth_raid_parties.csv)
and the better showing on the earlier saves leave the town
limit worth studying. The wider post alone had the better
balance on this second group.

### Back to a Prehistoric start

The [16 starts](results/classic_pressure_centerwide.csv) include the
eight shorter tests above. The full post rule changed
11 of these matches. It left the two losses and the win
unchanged to the millisecond. The other 13 games reached the
150-minute cap. All counts use the last common sample for
each pair. Different end times in the earlier pursuit test
change the totals for the incumbent in that table.

| All 16 | Current | Full post |
|---|---:|---:|
| Citizen deaths in combat | 1,172 | 972 |
| Soldiers lost | 2,974 | 2,886 |
| Workers remaining | 1,782 | 1,891 |
| Soldiers remaining | 699 | 729 |
| Enemy land citizens lost | 1,082 | 1,250 |
| Enemy soldiers lost | 2,972 | 2,945 |
| Military exchange | −235 | +11,835 |
| Deposits | 1,482,690 | 1,554,913 |
| Opponent deposits | 1,650,735 | 1,582,042 |
| Deposits less unit losses, relative to opponent | −193,105 | −15,819 |

The [spending](results/classic_pressure_centerwide_spend.csv) and
[party records](results/classic_pressure_centerwide_raid_parties.csv)
help separate training from casualties. The gains extended
beyond the best map. Excluding 913 still saved 103 citizens
and added 49,514 deposits. Losses grew on 919, 927 and 928.
On 922, 55 fewer deaths came with 27 fewer workers.

In [those four games](results/classic_pressure_guarddips.csv), adding
the pursuit limit to the full post cost 31 further deaths and
36,363 deposits relative to the full post alone, despite 44
fewer lost soldiers. Only 928 finished with more workers than its control.
See the [spending](results/classic_pressure_guarddips_spend.csv)
and [attacks](results/classic_pressure_guarddips_raid_parties.csv).

On the [High-resource playtest map](results/classic_pressure_latepost.csv)
Classic in seat two reached Bronze at the same time and ended
an age higher. The full post cut land citizen deaths in combat
from 120 to 94. It added ten workers, 19 military units and
2,225 deposits. Losses of boats rose from nine to 15 and
soldier losses from 206 to 209. The opponent lost 36 more
soldiers. Both games reached 150 minutes. This is a rematch
between computers. See the [spending](results/classic_pressure_latepost_spend.csv)
and [parties](results/classic_pressure_latepost_raid_parties.csv).

### Sixteen fresh starts

The [independent set](results/classic_pressure_fortnight.csv) uses
the next sixteen Low seeds and a later simulator. Both sides
still play Classic. The challenger alternates seats across
seeds. Gameplay changed in 14 pairs. One game was won at
the same time, 15 reached the cap and none were lost.
Interrupted runs that hit the temporary storage quota were
rerun in full. All 16 continuous control games passed a
reload from minute 45.

| Fresh starts | Previous rule | Full post |
|---|---:|---:|
| Citizen deaths in combat | 440 | 363 |
| Soldiers lost | 3,018 | 3,078 |
| Workers remaining | 2,297 | 2,238 |
| Soldiers remaining | 1,065 | 1,195 |
| Enemy workers remaining | 1,866 | 1,676 |
| Enemy land citizens lost | 1,370 | 1,610 |
| Enemy soldiers lost | 2,931 | 3,006 |
| Military exchange | +1,760 | −13,575 |
| Deposits | 1,825,475 | 1,811,544 |
| Opponent deposits | 1,580,130 | 1,538,455 |
| Deposits less unit losses, relative to opponent | +273,055 | +306,139 |

The fresh set had 77 fewer citizen deaths in combat. Most of that difference
came from 932 and 937. Six maps saw fewer losses, seven
more and three the same. The AI also ended with 59 fewer
workers and deposited 0.76% less. See the
[spending comparison](results/classic_pressure_fortnight_spend.csv).
Guarding a larger area addresses only one source of
economic losses.

### Why the defenders lost more soldiers on some maps

The [four new pairs with detailed orders](results/classic_pressure_fortposts.csv)
were selected for high military losses. The instrumented
games reproduced the complete tick streams of all eight
uninstrumented games. Of the deaths linked to a role, 256
became 275 on defence, 191 became 316 on ordinary attack
orders and 37 became 93 on town pushes. Raid losses by
last assignment fell from 144 to 73. Of the defenders
beyond the town radius, guard towers killed 65 and 70.
On 932 alone, 7 and 46 defenders died beyond the radius.
Guard towers killed 20 of the latter and flaming simple
bowmen killed 14. In the other three games together,
fewer of these deaths were to guard towers.

To judge what the extra fighting accomplished we also
tracked formal parties across the whole 32-game sample.
These count a member's contribution over a mission. The
last role before death can differ. Each mission can use a
survivor of an earlier one. See the original
[town attacks](results/classic_pressure_centerwide_pushes.csv), the
fresh [town attacks](results/classic_pressure_fortnight_pushes.csv)
and [raids](results/classic_pressure_fortnight_raid_parties.csv).

| Across both sets | Previous rule | Full post |
|---|---:|---:|
| Town attacks | 25 | 29 |
| Troops sent | 763 | 987 |
| Recorded deaths | 211 | 343 |
| Enemy soldiers killed | 139 | 208 |
| Enemy citizens killed | 129 | 220 |
| Enemy buildings lost | 83 | 165 |
| Members left at the end of completed missions | 448 of 634 | 545 of 843 |
| Raids | 280 | 282 |
| Troops sent on raids | 6,887 | 6,930 |
| Recorded raid deaths | 851 | 704 |
| Enemy soldiers killed on raids | 944 | 924 |
| Enemy citizens killed on raids | 572 | 594 |

The completed-mission fraction for town attacks fell from
70.7% to 64.7%. The log's `back` field counts surviving
members at disband. A returning group is considered home
when its center arrives. We cannot infer that every member
made it to safety. Town attacks killed more enemy citizens
and destroyed more buildings but were expensive. Raid
losses moved in the opposite direction.

## Decision

Use the whole post for the scoped Classic groups. Keep
the pursuit limits experimental. Across the two Low sets
the full post reduced citizen combat deaths from **1,612
to 1,335**. It added 50 workers, 160 soldiers and 58,292
deposits, and reduced soldier losses by 28. The military
exchange fell by 3,265. The difference in deposits after
unit losses improved by 210,370 relative to the opponent.
Both sets saved citizens and ended with larger armies.
The High rematch also saved citizens. There were two wins,
two losses and 28 games at the cap for each rule. These
tests provide little evidence on the win rate.

The regression test gives a defender at the post a visible
enemy beyond six tiles, checks that the defender still
covers its immediate area and leaves unrelated roles on
their original search. The caller that enables this is
[Classic's army controller](../../data/ai/classic_lua/army.lua).

## Reproduction

Use a fresh directory, Bash, `EE_AI_EXP=deposits,spending`,
the [frozen runner and group_base](CLASSIC_PLAYTEST_RECHECK.md#reproduction),
[play_pressure and window_pressure](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [set_base and play_window](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Build the pilots with `prepare.py`. Use the release simulator
from `7b5928825a` for the first set. Every save passes its
reload check before use. Output files omit the prefix
`classic_pressure_`.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
group_base ebc298f42b
games=()
guard_windows() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$1.csv"
    python3 -I "$p/raid_parties.py" "${games[@]}" >"$work/${1}_raid_parties.csv"
    games=()
}
for n in 884 885 888 889 890 891 892 895; do
    play_pressure "$work/saves" selfplan "$n" 1 9000 2700000
done
pairs=()
for n in 889 890 884 885 888 895; do
    seat=2
    if [[ $n == 889 || $n == 890 ]]; then seat=1; fi
    play_window routes "$n" "$seat" 45 150 marchwatch paymarch payready
    pairs+=(--pair "$work/routes/marchwatch/$n" "$work/routes/paymarch/$n" "$work/routes/payready/$n")
done
python3 -I "$p/defender_routes.py" "${pairs[@]}" >"$work/defender_routes.csv"
games=()
play_window rimguard 884 2 45 105 rimkeep rimsoft rimplus threatfive
play_window rimguard 885 2 45 100 rimkeep rimsoft rimplus threatfive
play_window rimguard 889 1 45 90 rimkeep rimsoft rimplus threatfive
play_window rimguard 890 1 45 95 rimkeep rimsoft rimplus threatfive
guard_windows rimguard
play_window moreguarding 888 2 45 125 rimkeep rimplus
play_window moreguarding 891 2 45 92 rimkeep rimplus
play_window moreguarding 892 1 45 115 rimkeep rimplus
play_window moreguarding 895 2 45 98 rimkeep rimplus
guard_windows moreguarding
play_window guardpost 884 2 45 105 postradiuswatch postrange claimreach homebound
play_window guardpost 885 2 45 100 postradiuswatch postrange claimreach homebound
play_window guardpost 889 1 45 90 postradiuswatch postrange claimreach homebound
play_window guardpost 890 1 45 95 postradiuswatch postrange claimreach homebound
guard_windows guardpost
for n in 884 885 889 890; do
    cmp "$work/guardpost/homebound/$n/ticks" "$work/rimguard/rimkeep/$n/ticks"
done
for n in 884 885 888 889 890 891 892 895; do
    seat=2
    if [[ $n == 889 || $n == 890 || $n == 892 ]]; then seat=1; fi
    play_window lateguarding "$n" "$seat" 45 150 rimkeep
done
guard_windows lateguarding
for n in 884 885 888 889 890 891 892 895; do
    seat=2
    if [[ $n == 889 || $n == 890 || $n == 892 ]]; then seat=1; fi
    play_window dutyreach "$n" "$seat" 45 150 postrange claimreach
done
guard_windows dutyreach
```

Switch `exe` to the release simulator at `340e483175`.
Use `cede6555d2` for the incumbent. Both releases run the
same unmodified group script before applying these overlays.

```bash
group_base cede6555d2
for n in {913..928}; do
    play_pressure "$work/saves" selfplan "$n" 1 9000 2700000
done
long_guard() {
    local tag=$1 out=$work/$2 n
    local -a args=(--label "$tag" --module trial_groups.lua)
    if [[ $tag != rimkeep ]]; then args+=(--module army.lua); fi
    for n in {913..928}; do
        play_pressure "$work/saves" "$tag" "$n" "$((1+n%2))" 9000
        args+=(--pair "$work/saves/selfplan/$n" "$work/saves/$tag/$n")
    done
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
    python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
    python3 -I "$p/raid_parties.py" --scores "$out.csv" \
        "$work/saves/selfplan" "$work/saves/$tag" >"${out}_raid_parties.csv"
}
long_guard rimkeep september
play_window boundary 913 2 45 95 homebound rimfirst rimstation rimalert ringfight postlimit guardunion postfoe watchcrew
play_window boundary 914 1 45 95 homebound rimfirst rimstation rimalert ringfight postlimit guardunion postfoe watchcrew
play_window boundary 919 2 45 100 homebound rimfirst rimstation rimalert ringfight postlimit guardunion postfoe watchcrew
play_window boundary 920 1 45 102 homebound rimfirst rimstation rimalert ringfight postlimit guardunion postfoe watchcrew
guard_windows boundary
for spec in '913 2 95' '914 1 95' '919 2 100' '920 1 102' '922 1 116' '923 2 112' '927 2 110' '928 1 115'; do
    read -r n seat cap <<<"$spec"
    play_window centerpost "$n" "$seat" 45 "$cap" postcenter
done
guard_windows centerpost
for spec in '913 2 95' '914 1 95' '919 2 100' '920 1 102' '922 1 116' '923 2 112' '927 2 110' '928 1 115'; do
    read -r n seat cap <<<"$spec"
    play_window centerboth "$n" "$seat" 45 "$cap" claimpost
done
guard_windows centerboth
long_guard postcenter centerwide
python3 -I "$p/raid_parties.py" --pushes --scores "$work/centerwide.csv" \
    "$work/saves/selfplan" "$work/saves/postcenter" >"$work/centerwide_pushes.csv"
python3 -I "$p/defender_routes_tests.py"
for spec in homebound 'claimreach post' 'claimpost post' 'postcenter center'; do
    read -r name flag <<<"$spec"
    lua "$p/home_range_tests.lua" "$work/scripts/$name/classic_lua/lib/groups.lua" "$flag"
done
```

## Checking fresh starts

Keep the same `base` and `runner` as above. Set `bin` to a directory holding the release executables named below. First finish the
four pursuit comparisons and one High game on `340e483175`.
Then switch `exe` to the release build of `6b139ebb8a` for
929–944.

```bash
extra_games() {
    local out=$work/$1 dir=$work/$2 tag=$3 seat n
    shift 3
    local -a opts=(--label "$tag" --module army.lua --module trial_groups.lua)
    for n in "$@"; do
        seat=$((1+n%2))
        if [[ $n == 1323416794 ]]; then seat=2; fi
        if [[ ! -d $dir/selfplan/$n ]]; then
            if [[ $n == 1323416794 ]]; then
                play_pressure "$dir" selfplan "$n" 1 9000
            else
                play_pressure "$dir" selfplan "$n" 1 9000 2700000
            fi
        fi
        play_pressure "$dir" "$tag" "$n" "$seat" 9000
        opts+=(--pair "$dir/selfplan/$n" "$dir/$tag/$n")
    done
    python3 -I "$p/granary_pairs.py" --balances "${opts[@]}" --positions "$out.csv"
    python3 -I "$p/matched_spending.py" "${opts[@]}" >"${out}_spend.csv"
    python3 -I "$p/raid_parties.py" --scores "$out.csv" \
        "$dir/selfplan" "$dir/$tag" >"${out}_raid_parties.csv"
}
extra_games guarddips saves claimpost 919 927 928 922
extra_games latepost high postcenter 1323416794
exe=$bin/ee-sim-6b139ebb8a
extra_games fortnight fresh postcenter {929..944}
python3 -I "$p/raid_parties.py" --pushes --scores "$work/fortnight.csv" \
    "$work/fresh/selfplan" "$work/fresh/postcenter" >"$work/fortnight_pushes.csv"
args=()
for n in 930 932 933 936; do
    for tag in marchwatch centermarch; do
        play_pressure "$work/locations" "$tag" "$n" "$((1+n%2))" 9000
    done
    args+=(--opening "$work/locations/marchwatch/$n" "$work/locations/centermarch/$n"
        "$work/fresh/selfplan/$n" "$work/fresh/postcenter/$n")
done
python3 -I "$p/defender_routes.py" --details "$work/deaths.csv" "${args[@]}" >"$work/fortposts.csv"
```
