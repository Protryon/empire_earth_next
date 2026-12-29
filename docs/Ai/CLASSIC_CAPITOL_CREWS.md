# Getting a crew to the Capitol

## Deferring an upgrade during a collapse

At minute 240 in the 51401 release mirror the first player had
14 land workers and five fishing boats. It had more than 14,000
food. During a home alarm, 13 distinct citizens received orders
to enter Town Center 16778432 in just under 22 seconds. Ten were
removed off the map within a minute of their last order. The
building credited 47 on 34 carried in the next five minutes.
Some of that bonus was already available. A separate Settlement
received five people. The hiring trial sent 16 to that Town
Center and also lost ten to the upgrade.

In the existing 64 starts on 51001–51032, group consecutive
accepted garrison orders by destination while gaps stay at most
60 seconds. Eighteen groups started with fewer than 50 workers
in the last census including boats and had orders under a home
alarm. They account for 67 places and 48 nearby removals in
time. Link each removed worker to their latest accepted garrison
order up to 60 seconds earlier. A link alone cannot prove entry.

### Plan for the Capitol delay

Try dropping a Capitol objective from Bronze onward while home
is under attack and the workforce is below the existing 50-person
budget threshold. Only use this on land with hiring for jobs.
Leave earlier orders and Settlement promotions alone. Return to
the normal selection timer once the emergency ends.

Replay the two largest dispatches from that screen, 51007 P1 and
51028 P2, through minutes 201 and 261. Include 51015 P2, where
only four land workers remained at the first order, through 201.
Check 51026 P2 through 276 for continued Settlement improvements
and 51018 P2 through 110 as an earlier control. Use the original
worker benchmark (`0d2064827f` seat against `dfc83bc86f`).
Also replay 51401 P1 from the `1088815175` mirror through 261.
These are development games. Keep the same PGO simulator and
opening. Require matching checks and commands before the change
and a matching instrumented repeat. Look for the first withheld
crew, then check surviving workers, receipts, civilian losses,
armed troops and upgrades after five, ten and twenty minutes.
Releasing workers can cost a metal bonus or expose them to raids.
Require evidence on multiple maps before trying a fresh comparison.

### What happened when the workers stayed outside

The [survey](results/classic_capitol_delay_survey.csv) describes orders
and nearby removals. The [trial](../../tools/classic_ai/pilots/recovery/defer_capitol.patch)
withheld the first expected garrison order on each of the four selected
starts. Ordered unit IDs matched the receipts. All six repeats matched
their simulation checks and commands under profiling. The two control
comparisons also matched throughout, including the Settlement orders
on 51026.

| Five minutes after first change | Land workers | Armed land | Worker deaths | Nonwood deliveries | Metal deliveries |
| --- | ---: | ---: | ---: | ---: | ---: |
| 51007 p1 | 3 → 6 | 0 → 1 | 45 → 46 | 247 → 235 | 14 → 0 |
| 51028 p2 | 47 → 53 | 4 → 6 | 30 → 16 | 247 → 361 | 128 → 197 |
| 51015 p2 | 0 → 1 | 12 → 12 | 1 → 2 | 51 → 20 | 0 → 0 |
| 51401 p1 | 42 → 54 | 2 → 6 | 7 → 5 | 721 → 977 | 562 → 786 |

All four kept more citizens for five minutes. On 51007, the common
window ended just over seven minutes after the first order. On
51015, both towns ran out of land workers within twenty minutes.
On 51028 and 51401, delivery gains lasted the [full twenty minutes](results/classic_capitol_delay.csv).
Metal receipts rose from 438 to 735 and 3,045 to 4,007 respectively,
including more bonus metal even without those promotions. Yet at
twenty minutes 51028 had one worker instead of nine and 51401 had ten
instead of 75. Both suffered heavier civilian losses.

Keep regular promotions. Holding back citizens did preserve production
in two severe collapses. By the end neither had a stronger army or a
larger workforce. This small selected set tells us little about how
often a delay would help in ordinary games.

Classic promotes Settlements to Town Centers and Town Centers
to Capitols. A mining crew benefits from a better drop site
once the promotion succeeds. How many workers have to leave
their jobs to make that happen?

## A five-person crew received two sets of orders

At 7,214,264 ms on 914, player one selected five citizens
for the Settlement at 16784522. In the same update it sent
the same five to Town Center 16784015, in a different order.
Both commands succeeded. The AI had already sent ten
citizens to that Town Center 13 seconds earlier. The upgrade
wanted ten workers. It sent **24 distinct citizens**.

Classic has separate timers to pick a Settlement, select a
Town Center and send another group of idle citizens while
either building is filling. A later call can see the same
people in the same step. The regular check every two
seconds also sees vacancies that workers on the road have
yet to fill. The [reader](../../tools/classic_ai/pilots/recovery/capitol_orders.py)
checks the actual membership of accepted commands. A
duplicate means a citizen appeared twice at the same
timestamp. A change of destination counts separately.

A second problem involves the existing
[manifest permission](AI_LUA_UNITS.md) to grant places
without workers entering. This Town Center had five of
15 places filled. After sending five workers the script
asked for a grant of five. The binding passed ten to
`AddGarrison`. The simulator added ten to the existing
five. This left no space for a citizen to arrive and
trigger the upgrade. No participant in this order was
recorded entering this Town Center.

For these tests a worker is linked to the upgrade if the
last accepted garrison destination was the selected Town
Center and the worker left the map within two minutes of
the order. We count off-map removals separately from deaths
in combat. The link is an estimate. The time window can miss
slow arrivals or include a removal for another reason.

## Picking a mine

We recorded the random choice, then ranked Town Centers
by the number of assigned miners within a squared distance
of 200,000 in hundredths of a tile. This estimates nearby
demand. The actual receipts below are measured from positive
gold and iron deposits, including their bonuses. The script
uses the tile coordinate when a simple resource lacks the
finer position. We discarded an initial screen which
overlooked those objects.

Among [three starts from minute 119](results/classic_pressure_capstudy_capitol.csv)
and [four more](results/classic_pressure_capcheck_capitol.csv), every
seat had a Town Center near an active mine. In three cases
the selected center had no miners nearby. Two already had
a largest crew. We preserved the original choice on ties.

| Minute 119 onward | Metal credited | Loads with 50% bonus | Change in citizen combat deaths | Change in deposits | Change in standing army |
|---|---:|---:|---:|---:|---:|
| Three games through 138 | 13,191 | 72 | 0 | 0 | 0 |
| Busiest mine | 13,355 | 133 | −29 | +953 | −17 |
| Skip promotion | 13,380 | 0 | −39 | +4,027 | −8 |
| Skip while threatened | 13,481 | 37 | −39 | +2,614 | +13 |
| Four games through 150 | 26,580 | 157 | 0 | 0 | 0 |
| Busiest mine | 27,877 | 305 | +7 | +1,436 | +1 |
| Skip promotion | 27,064 | 0 | −51 | +8,691 | −61 |
| Skip while threatened | 27,179 | 157 | −4 | +3,069 | −18 |

See [three matched games](results/classic_pressure_capstudy.csv) and
[four matched games](results/classic_pressure_capcheck.csv). Skipping
the promotion means declining this pick. The first group also
tested requiring a mine for the busiest choice. All three
positions had one. Credited metal and total deposits cover
the whole player. The larger number of bonus loads only
partly explains the changes. Worker time and subsequent
losses also matter.

## Fixing dispatch before changing the destination

We used four positions from those groups, 914, 916, 923 and
928. The [first comparison](results/classic_pressure_capentry.csv)
tests a single dispatch per step, skipping the grant at an
occupied Town Center, recruiting within 12 tiles instead
of 60, and keeping track of a crew for 18 seconds while
skipping that grant. The [second comparison](results/classic_pressure_capblend.csv)
combines those rules. See both sets of garrison orders
[separately](results/classic_pressure_capentry_capitol.csv)
and [combined](results/classic_pressure_capblend_capitol.csv).

| Rule | Unique workers sent to Capitol upgrades | Linked removals | All selections | Repeats / redirects | Citizen combat deaths | Deposits | Workers | Army |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Current | 72 | 30 | 239 | 28 / 6 | 156 | 59,361 | 409 | 153 |
| One dispatch | 98 | 34 | 177 | 0 / 0 | 130 | 60,965 | 413 | 154 |
| Skip occupied grant | 108 | 40 | 213 | 20 / 6 | 125 | 60,589 | 420 | 154 |
| Local workers | 54 | 40 | 128 | 14 / 1 | 127 | 63,324 | 421 | 139 |
| Track crew and skip occupied grant | 68 | 40 | 171 | 26 / 1 | 78 | 65,797 | 463 | 139 |
| Combined | 43 | 40 | 107 | 0 / 0 | 113 | 59,980 | 403 | 152 |
| Combined and busiest mine | 44 | 40 | 122 | 0 / 0 | 162 | 60,422 | 397 | 119 |
| Combined without tracking | 54 | 40 | 116 | 0 / 0 | 127 | 63,204 | 421 | 144 |

All selections include promotions of Settlements. Unique
workers count once per game at the chosen Town Center.
The combination increased credited metal from 15,552 to
17,661, cut soldier losses by 28 and reached an extra epoch
on one map. It left six fewer workers. Tracking alone with
the grant fix had the best total income but still sent 27
repeat or conflicting orders.

The [version without diagnostic output](../../tools/classic_ai/pilots/recovery/caplocal.patch)
reserves only accepted selections and counts a successful
grant against vacancies. Its [four games](results/classic_pressure_capshort.csv)
matched the combined test through the last checksum in
each one. The change applies from Bronze for the Classic
land strategy that hires by job count. Settlement crews
still use the larger search radius. A denied dispatch
leaves the workers available for another order.

## Which orders should change?

In [six more seats](results/classic_pressure_capsix.csv) the
combination reduced total selections from 226 to 152. Both
rules recorded 60 departures linked to the chosen upgrade. Yet 59 more citizens and 151 more soldiers
died
in combat, and the army ended 112 smaller. The improvement
in [order counts](results/classic_pressure_capsix_capitol.csv)
did not protect the workers over the rest of the game.
These seats include the opposite player in some previous
games. The ten positions share some maps.

We separated how long to hold a worker from what to do
when two orders collide. All four trials below skip the
grant at a partly filled Town Center. The first remembers
a crew for up to 30 seconds and counts only those still
following a garrison order. The second also recruits locally.
The third defers a batch if a citizen already received a
different destination in this update. The fourth defers a
batch on any overlap. The last two retain no assignments
across AI steps.

| Change from control | Citizen combat deaths | Soldiers lost | Workers | Army | Deposits |
|---|---:|---:|---:|---:|---:|
| Four positions, track workers | −32 | −1 | +9 | −40 | +3,944 |
| Track and recruit locally | −18 | +2 | +21 | −52 | +1,003 |
| Protect destinations | −1 | +10 | −20 | +8 | −249 |
| Prevent any overlap | −12 | +10 | +25 | +13 | +1,940 |
| Six more, track workers | +18 | +161 | −14 | −108 | −1,105 |
| Track and recruit locally | +24 | +138 | −20 | −97 | −1,922 |
| Protect destinations | 0 | 0 | 0 | 0 | 0 |
| Prevent any overlap | 0 | +8 | +1 | −17 | +80 |

See the [first four](results/classic_pressure_crewpick.csv) and
[their orders](results/classic_pressure_crewpick_capitol.csv), then
[the next six](results/classic_pressure_secondcrew.csv) and
[their orders](results/classic_pressure_secondcrew_capitol.csv).

### One accepted order per worker in a step

The [small rule](../../tools/classic_ai/pilots/recovery/capready.patch)
uses the current step's resource cache. It does not reserve a
worker for the entire trip. A later call with any of the same
citizens waits for the next routing check. A disjoint group
can leave in the same step. A rejected command keeps all its
workers available and grants no places. The normal grant on
an empty building stays available with its existing permission.
The rule applies to Classic's job-based land economy from
Bronze onward.

Across the ten windows it eliminated 59 repeat selections and
six changes of destination. Total selections fell from 465
to 378. Workers linked to an arrival at the selected Town Center
rose from 90 to 100. Distinct workers sent there rose from
155 to 190. There is still a problem with dispatching another
crew before the first has arrived. Neither way of remembering
a crew for longer passed the follow-up.

[Removing the extra logging](results/classic_pressure_crewclean.csv)
gave the same checksums as `capmatch` in all ten windows.
Citizen deaths in combat fell from 197 to 185. The closing
population included 26 more workers and four fewer soldiers.
Deposits rose by 2,020 and the military exchange improved by
4,155, despite 18 additional soldiers lost. On 918 alone the
opponent lost 75 more land citizens, more than the net gain of
69 across the ten. These positions were chosen to study
particular upgrade attempts.

## Sixteen games from Prehistoric

On 945 through 960 we changed one player's dispatch in
each match and left the opponent on `855379d01a`. Both
players started as Classic on Low. The test [from the
opening](results/classic_pressure_allcrew.csv) includes time before
the rule can fire. The [order counts](results/classic_pressure_allcrew_capitol.csv)
start at Bronze. Four pairs had identical simulation checks
through their last common sample. The other twelve diverged
between minutes 75 and 131.

| Measure | Control | One dispatch |
|---|---:|---:|
| Worker selections from Bronze | 1,013 | 798 |
| Repeated destinations | 212 | 0 |
| Redirects | 5 | 0 |
| Grants accepted / denied | 169 / 397 | 171 / 40 |
| Town Centers added | 162 | 166 |
| Metal deliveries with 50% bonus | 445 | 505 |
| Metal credited from Bronze | 275,477 | 273,782 |
| Citizen combat deaths | 850 | 909 |
| Lost boats | 194 | 148 |
| Military deaths | 3,292 | 3,251 |
| Workers at end | 2,064 | 2,074 |
| Soldiers at end | 761 | 737 |
| Total deposits | 1,721,021 | 1,710,444 |
| Enemy deposits | 1,356,349 | 1,376,346 |
| Military exchange | −52,650 | −46,600 |
| Wins / losses / caps | 1 / 1 / 14 | 1 / 1 / 14 |

The ship losses and the land losses moved in opposite
directions. On 949 the control lost 35 fishing boats and
the alternative lost two. Both players under test had 28
boats at minute 125. Five minutes later the control was down
to 12. The alternative still had all 28 but only 51 workers
on land against 74. By minute 150 the latter deficit was
gone. The alternative had lost 46 more land citizens in
combat, hired 55 more from Bronze and ended with no army.
It deposited 1,946 more food and 3,055 less wood. This
player already had no standing army at minute 100 in both
runs, before the first divergence at minute 110.

Across all 16 the loss of 10,577 deposits was mostly food
(−9,589). The opponent ended with 112 more soldiers and
100 fewer workers in the alternative runs. Our military
exchange improved by 6,050. We [spent](results/classic_pressure_allcrew_spend.csv)
14,475 less on soldiers, 3,450 more on citizens and the same
amount on epochs. The rule does remove redundant orders, but the
evidence for stronger play is mixed. It stays experimental.

## Preserve the first destination

The narrower rule allows a second order to the same building.
If a new group includes even one worker who already accepted a
different destination this step, the entire second group waits.
The rule still skips a grant at a partly occupied Town Center
and keeps workers on their gathering lists if the command fails.
It applies to the land economy that hires for available jobs,
from Bronze onward. It makes no attempt to reserve people who
are still on the road in a later update.

The [same 16 starts](results/classic_pressure_directfull.csv) include
six used to select the rule. The [order log](results/classic_pressure_directfull_capitol.csv)
shows no redirects. It still includes 213 repeats to the same
building. The number of grants that failed fell to 197 and the
number accepted fell by one. Both policies added 162 Town
Centers and received 445 loads with the 50% bonus.

| Map | Citizen deaths | Workers | Soldiers | Deposits | Enemy citizen deaths | Military exchange |
|---|---:|---:|---:|---:|---:|---:|
| 946 | −1 | +3 | +2 | +216 | −24 | +2,260 |
| 948 | 0 | +2 | +62 | −2 | −21 | +2,375 |
| 949 | −16 | +18 | +9 | +2,588 | +1 | −2,090 |
| 953 | 0 | +1 | +45 | −581 | +14 | +525 |
| All 16 | −17 | +24 | +118 | +2,221 | −30 | +3,070 |

Values are differences from the control. The other 12 games
had identical simulation checks, including all ten games
outside the selection set. On 949 the first difference came
when five citizens were sent to Town Center 33556073 at minute
120. The control also requested a grant for five. There was
no redirect on this map. Most of the improvement in citizen
survival therefore cannot be attributed to avoiding redirects.

Classic lost 18 fewer boats, six fewer soldiers and 35 more
buildings. The opponent deposited 4,557 less. Classic
[spent](results/classic_pressure_directfull_spend.csv) 6,640 more
on soldiers and the same on epochs. Each side under test
had one win, one loss and 14 games at the time limit. More
games with actual changes are needed to judge the effect.

## Reproduction

Follow the [first full-game checks](CLASSIC_GUARD_RANGE.md#reproduction)
for the runner, Bash functions and script preparation. Use
`cede6555d2` for `base`, the `340e483175` release for `exe`,
a fresh `work` directory and `EE_AI_EXP=deposits,spending`.
The names below omit the prefix `classic_pressure_`.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
group_base cede6555d2
for n in 914 916 918 920 921 922 923 925 927 928; do
    play_pressure "$work/saves" selfplan "$n" 1 9000 7140000
done
captures() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$1.csv"
    if ((${#groups[@]})); then
        python3 -I "$p/capitol_orders.py" "${groups[@]}" >"$work/${1}_capitol.csv"
    fi
    games=()
    groups=()
}
games=()
groups=()
for n in 916 918 923; do
    seat=2
    if [[ $n == 916 ]]; then seat=1; fi
    tags=(capgrantwatch capignore capmetal capactive capwait)
    play_window capstudy "$n" "$seat" 119 138 "${tags[@]}"
    groups+=(--group)
    for v in "${tags[@]}"; do groups+=("$work/capstudy/$v/$n"); done
done
captures capstudy
for n in 914 921 925 928; do
    tags=(capgrantwatch capignore capmetal capwait)
    play_window capcheck "$n" "$((1+n%2))" 119 150 "${tags[@]}"
    groups+=(--group)
    for v in "${tags[@]}"; do groups+=("$work/capcheck/$v/$n"); done
done
captures capcheck
for group in capentry capblend capshort; do
    case "$group" in
        capentry) tags=(caponce caproom capnear capbatch) ;;
        capblend) tags=(capgroup capiron capwalk) ;;
        capshort) tags=(caplocal) ;;
    esac
    for n in 914 916 923 928; do
        hold=capstudy
        end=138
        if [[ $n == 914 || $n == 928 ]]; then hold=capcheck; end=150; fi
        play_window "$group" "$n" "$((1+n%2))" 119 "$end" "${tags[@]}"
        if [[ $group == capshort ]]; then
            cmp "$work/capshort/caplocal/$n/ticks" "$work/capblend/capgroup/$n/ticks"
        else
            groups+=(--group "$work/$hold/capgrantwatch/$n")
            for v in "${tags[@]}"; do groups+=("$work/$group/$v/$n"); done
        fi
    done
    captures "$group"
done
for n in 918 920 921 922 925 927; do
    seat=1
    if [[ $n == 922 || $n == 927 ]]; then seat=2; fi
    play_window capsix "$n" "$seat" 119 150 capgrantwatch capgroup caplocal capbatch
    groups+=(--group "$work/capsix/capgrantwatch/$n" "$work/capsix/capgroup/$n" "$work/capsix/capbatch/$n")
done
captures capsix
for group in crewpick secondcrew; do
    tags=(capcrew capclose capassign capmatch)
    if [[ $group == crewpick ]]; then
        maps=(914 916 923 928)
    else
        maps=(918 920 921 922 925 927)
    fi
    for n in "${maps[@]}"; do
        seat=$((1+n%2))
        end=150
        if [[ $group == secondcrew ]]; then
            hold=capsix
            seat=1
            if [[ $n == 922 || $n == 927 ]]; then seat=2; fi
            cmp "$work/capsix/caplocal/$n/ticks" "$work/capsix/capgroup/$n/ticks"
        elif [[ $n == 914 || $n == 928 ]]; then
            hold=capcheck
        else
            hold=capstudy
            end=138
        fi
        play_window "$group" "$n" "$seat" 119 "$end" "${tags[@]}"
        groups+=(--group "$work/$hold/capgrantwatch/$n")
        for v in "${tags[@]}"; do groups+=("$work/$group/$v/$n"); done
    done
    captures "$group"
done
for n in 914 916 918 920 921 922 923 925 927 928; do
    group=secondcrew
    end=150
    seat=1
    case "$n" in
        914|928) group=crewpick ;;
        916|923) group=crewpick; end=138; seat=$((1+n%2)) ;;
        922|927) seat=2 ;;
    esac
    play_window crewclean "$n" "$seat" 119 "$end" capshortcrew
    cmp "$work/crewclean/capshortcrew/$n/ticks" "$work/$group/capmatch/$n/ticks"
done
captures crewclean
lua "$p/capitol_dispatch_tests.lua" "$work/scripts/capready/classic_lua/civ.lua" crew
python3 -I "$p/capitol_orders_tests.py"
lua "$p/capitol_dispatch_tests.lua" "$work/scripts/caplocal/classic_lua/civ.lua"
```

### Full games with the post fix

Use the same runner. Set `exe` to release build `855379d01a`
and use the Classic modules at that commit. With `--audit-garrisons`
the checker permits only the removal of a second order for
the same crew in a step or of a failed grant with a corresponding
order at the same time. Full-game garrison counts cover every
promotion from Bronze through the last common sample. Both
seats play from Prehistoric and only the candidate changes.

```bash
group_base 855379d01a
folder=$work/live
out=$work/allcrew
args=(--label capready --module civ.lua --audit-garrisons)
for n in {945..960}; do
    play_pressure "$folder" selfplan "$n" 1 9000 2700000
    play_pressure "$folder" capready "$n" "$((1+n%2))" 9000
    args+=(--pair "$folder/selfplan/$n" "$folder/capready/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
python3 -I "$p/capitol_orders.py" --scores "$out.csv" \
    "$folder/selfplan" "$folder/capready" >"${out}_capitol.csv"
lua "$p/capitol_dispatch_tests.lua" "$work/scripts/capdirect/classic_lua/civ.lua" direct
out=$work/directfull
args=(--label capdirect --module civ.lua --audit-garrisons)
for n in {945..960}; do
    play_pressure "$folder" capdirect "$n" "$((1+n%2))" 9000
    args+=(--pair "$folder/selfplan/$n" "$folder/capdirect/$n")
done
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
python3 -I "$p/capitol_orders.py" --scores "$out.csv" \
    "$folder/selfplan" "$folder/capdirect" >"${out}_capitol.csv"
```
