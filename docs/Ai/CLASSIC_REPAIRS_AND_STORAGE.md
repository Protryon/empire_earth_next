# Repair crews and metal storage

**Decision after 649–664.** Retest the land repair check on fresh
openings. Keep the current gold search. Skipping a stalled tile
cut repeat losses but all six towns that changed delivered less.

Two things looked like problems with defense. The AI sent spare citizens
to work under fire. It also lost dozens of Settlements on the same tile.
The second problem often occurred without an enemy anywhere in the loss
record. We tested the two decisions separately, then together.

Each full game starts in Prehistoric with two Classic players, random
civilizations, Low resources on Continental, and a 150-minute limit.
Only the indicated seat changes. Full-game comparisons use the earlier
end of each pair for exposure-sensitive measurements. Wins and epoch
arrivals use each game's actual end. The short windows start with both
players running the same AI from Prehistoric and change one seat after
a verified reload. Tables sum the indicated seats. Net is the difference
between the two players' income after deducting unit replacement costs.
Military exchange counts only military losses at resource cost. Positive
favors the player being tested. Neither number charges for destroyed
buildings. Boat losses below mean fishing boats.

## Repair crews on 633–648

We tested [the earlier repair idea](CLASSIC_BUILDING_PRESSURE.md#keep-a-builder-out-of-an-active-fight)
after the safer construction search shipped. Every 31 seconds Classic
can assign a spare worker to a damaged building. From Copper, `fixguard`
checks the building's last attacker. It has to be visible, alive,
attacking and within its range plus three tiles. It could have changed
targets. Keep sending help when a soldier fighting within eight tiles
of the building could hurt that attacker, or a completed armed building
can hit it. Otherwise leave the worker available for the next job.
Existing repairs continue.

In [16 fresh pairs](results/classic_pressure_protected.csv) the first changed
order was withheld on seven maps and redirected to another building on
six. Three games stayed identical. The [job history](results/classic_pressure_protected_sites.csv)
shows 371 offers skipped. The count of repair orders to sites hit in the
last ten seconds fell from 323 to 130. Combat deaths following such
orders fell from 84 to 23. This was a real improvement for those crews.

| Total over 16 seats | Shipped placement | With repair check |
| --- | ---: | ---: |
| Deaths following any repair order | 155 | 95 |
| Deaths following a gather order | 551 | 594 |
| Deaths following attack or build orders | 116 | 132 |
| Land citizen losses, all causes | 1,156 | 1,147 |
| Fishing boats lost | 103 | 145 |
| Fish delivered | 113,304 | 109,268 |
| Soldiers lost | 2,609 | 2,630 |
| Buildings lost | 700 | 809 |
| Ending army, own / opposing | 662 / 778 | 748 / 722 |
| Deposits, own / opposing | 1,510,524 / 1,495,691 | 1,511,436 / 1,478,369 |
| Military exchange | −11,040 | +610 |
| Net | +10,994 | +52,160 |

The last job before contact indicates exposure. A worker may have
finished it long before dying. Only two of the 594 gather cases had a
skipped repair followed by a gather order in the minute before contact.
The extra gather deaths cannot simply be attributed to reassigning
those same helpers. Land losses rose on seven maps and fell on five,
with a median change of zero. Boat losses rose on eight maps and fell
on none. Seed 647 accounted for half the increase. Both versions had two
wins, one loss, 13 time limits, 15 Copper, 14 Bronze, 13 Dark and 11
Middle arrivals. [Spending](results/classic_pressure_protected_spend.csv) and
the net improvement alone do not justify the broad check.

Farm losses rose from 248 to 312. Seed 643 alone added 59, with just
one worker left in the original town and seven in the trial. We
separated unfinished buildings from completed ones and investigated
the Settlements below before treating this as an increase in attacks.

## Which repairs should continue?

Six selected towns let us check 108 actual orders with a neutral observer.
[Each row](results/classic_pressure_cover_orders.csv) matches an accepted order
by worker, site and time. The last column identifies cases where it was
the job before a fatal contact. Six of 33 offers involving a Dock or a
ship attacker preceded a death, compared with 28 of the other 75.
For completed Granaries the split was three of ten and 15 of 20.
The groups differ in exposure and map. These fractions suggest a test,
not a universal probability.

| Rule in the same six windows | Land lost | Boats lost | Soldiers lost | Buildings lost | Workers left | Army left | Deposits | Net |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 220 | 37 | 409 | 148 | 857 | 144 | 194,680 | −48,994 |
| Check all | 184 | 38 | 451 | 228 | 837 | 139 | 197,805 | −37,597 |
| Exempt built Granaries | 166 | 29 | 458 | 181 | 861 | 142 | 200,466 | −37,268 |
| Exempt nearby helpers | 187 | 38 | 436 | 227 | 840 | 163 | 195,676 | −42,304 |
| Exempt Docks and ship attackers | 164 | 42 | 404 | 185 | 911 | 175 | 204,889 | −33,485 |

The [scores](results/classic_pressure_cover.csv), [jobs](results/classic_pressure_cover_sites.csv)
and [first differences](results/classic_pressure_cover_decisions.csv) include
both an observer and 24 active comparisons. A nearby helper means
within three tiles. The maritime exemption (`shorecover`) left 639
unchanged. It reduced deaths following repairs from 72 to 30 on the
six maps. Boat losses still rose. The exemption preserved the option
to repair, without guaranteeing the worker could save the dock.

We also [replayed seven earlier sieges](results/classic_pressure_shoreold.csv)
with safer construction on both sides of the comparison. Compare
`shoreyards` with `safeyards` on the same seat, including both seats
of 615. [Deaths following repairs](results/classic_pressure_shoreold_sites.csv)
fell from 74 to 14. Land losses fell from 308 to 224 and military
losses from 387 to 339. Buildings rose from 195 to 245 losses and
boats from 30 to 32. Deposits rose from 177,038 to 182,657, net improved
in six of seven, and the opposing armies grew from 435 to 485.
These are selected sieges, so we reserved fresh maps to test whether
the gains survived an ordinary opening.

## Repeated Settlement losses

[Losses by seat](results/classic_pressure_protected_storage.csv) tell a different
story from the building totals. Of 196 and 240 Settlement losses, only
22 and 29 were credited to an enemy. All remaining 174 and 211 losses
were unfinished foundations at one hit point. An accepted single-object
delete matched 135 and 166 by exact ID and millisecond. Another useful
count is the 39 and 43 that disappeared less than a second after the
first accepted build command. These tests can overlap. We count a repeat
after the first uncredited loss on each tile, regardless of the cause.
There were 122 and 150 repeats.

In the original games 634 P1 lost 30 at (59,82) beside gold at (58,82),
and 645 P2 lost 32 at (81,37) beside gold at (81,36). Iron already avoids
the exact site of a stalled Settlement for ten minutes. Gold could try
it again immediately. `goldretry` gives gold the same rule as iron.
A neighboring site remains eligible. After two stalls the existing
two-tile exclusion still applies. The change does not move miners,
reserve resources, or mark a whole mine unsafe.

| Pairs selected for stalls | Repeat losses | Gold delivered | Iron delivered | Total deliveries | Workers left | Army left | Net |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First two windows | 21 → 2 | 3,825 → 4,425 | 4,455 → 4,416 | 40,042 → 38,987 | 231 → 251 | 55 → 77 | +16,836 → +12,319 |
| Four further windows | 26 → 9 | 7,245 → 8,595 | 9,015 → 10,140 | 64,548 → 64,868 | 397 → 391 | 117 → 141 | +13,600 → +9,998 |
| First two from Prehistoric | 66 → 10 | 25,624 → 29,511 | 23,712 → 25,287 | 253,452 → 271,598 | 290 → 310 | 75 → 142 | +118,156 → +106,661 |

The [two initial decisions](results/classic_pressure_orereplay_decisions.csv)
and [four more](results/classic_pressure_oremore_decisions.csv) first differed
on the same gold deposit at the same time. The control chose a tile
where it had already stalled. The next accepted command could come
later. The observer matched the original continuation and the instrumented
change matched the uninstrumented trial. Gold rose on five of six
seats. It fell on 641, and 632 had more repeats. Compare
[initial scores](results/classic_pressure_orereplay.csv) and
[sites](results/classic_pressure_orereplay_storage.csv) with
[additional scores](results/classic_pressure_oremore.csv) and
[sites](results/classic_pressure_oremore_storage.csv). Only deliveries to the
exact ID of a newly ordered Settlement count toward `new_gold`.

In the [two longer games](results/classic_pressure_orepre.csv), Bronze moved
from 76.96 to 68.80 minutes on 634 and from 79.40 to 82.25 on 645.
Both armies grew in the tested seats, yet soldier losses rose from
338 to 403 and net declined. The [settlement counts](results/classic_pressure_orepre_storage.csv)
and [spending](results/classic_pressure_orepre_spend.csv) separate the construction
fix from its later effects. All four saves between stall and retry
matched the uninterrupted games through 150 minutes. Both controls
also matched the earlier simulator's tick histories.

## Fresh maps 649–664

We ran the same 16 openings four ways. Each row below is a paired
comparison on those openings. The last three rows reuse games from
the first two, so they are not independent replications. A terminal
result can change the cutoff, including for a reused control.

| Change to the indicated seat | Bronze / Dark / Middle | Land lost | Boats lost | Soldiers lost | Buildings lost | Deposits | Net change |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Gold retry alone](results/classic_pressure_metal.csv) | 12/12/10 → 12/11/8 | 1,674 → 1,879 | 371 → 316 | 3,040 → 2,891 | 965 → 992 | 1,368,574 → 1,259,306 | −96,845 |
| [Land repair check alone](results/classic_pressure_shore.csv) | 12/12/10 → 14/13/7 | 1,638 → 1,593 | 370 → 328 | 3,045 → 2,861 | 942 → 911 | 1,384,740 → 1,412,688 | +64,040 |
| [Add repair check to gold retry](results/classic_pressure_landhelp.csv) | 12/11/8 → 14/12/6 | 1,838 → 1,792 | 315 → 247 | 2,890 → 2,584 | 967 → 982 | 1,259,246 → 1,255,753 | −3,723 |
| [Add gold retry to repair check](results/classic_pressure_shoremetal.csv) | 14/13/7 → 14/12/6 | 1,588 → 1,792 | 328 → 247 | 2,861 → 2,586 | 908 → 982 | 1,397,329 → 1,255,768 | −166,370 |
| [Both together](results/classic_pressure_duet.csv) | 12/12/10 → 14/12/6 | 1,634 → 1,792 | 370 → 247 | 3,043 → 2,586 | 940 → 982 | 1,371,246 → 1,255,768 | −104,479 |

### Did the repairs prevent losses?

The [land repair check](results/classic_pressure_shore_sites.csv) withheld or redirected
231 offers. It cut repairs at recently hit sites from 461 to 307 and
combat deaths following these repairs from 132 to 43. Combat deaths
after any repair fell from 200 to 137. Combat deaths after gathering
rose from 878 to 897. The net change across jobs was 67 fewer combat
deaths. Nine towns lost fewer workers in combat, five lost more and two
tied. The same job effect appears [with the gold change](results/classic_pressure_landhelp_sites.csv),
where deaths following work at a recently hit site fell from 140 to 40.

Without the gold change, workers remaining rose from 1,760 to 1,858.
Military losses fell on 12 maps, rose on two and tied on two. Military
exchange improved from −5,065 to +30,595. There were 658 soldiers left
against 616 previously, but their estimated strength fell 13%. Opposing
armies rose from 1,115 to 1,169 soldiers. Net improved on ten maps
and fell on four. All 16 outcomes stayed the same, with one win, two
losses and 13 time limits. On 655 and 659 Classic reached Bronze and
Dark for the first time in the comparison. On 660 it missed Dark, and
on 660, 663 and 664 it missed Middle. The combined 60-second peaks in
citizen losses stayed at 185. Avoiding exposed repairs alone cannot
prevent mass losses.

### Did fixing the gold site help the town?

Only six games changed with the gold rule. [Repeat losses](results/classic_pressure_metal_storage.csv)
fell from 89 to 68, yet all six towns deposited less in total. Gold
deliveries rose on three and fell on three. On 651 Bronze came 28.46
minutes earlier, with 86 more soldiers left. On 657 a time limit became
a loss at 141.47 minutes. That one map accounted for 202 of 205 extra
land losses and 70,564 of the 109,268 drop in deliveries. It also
lost 10,443 in gold deliveries. The loss recurred with the repair rule
enabled. Keep the broad gold rule out of the default. Its positive
results on the original stall cases merit a closer look at the two
ways a Settlement can be ordered.

| Comparison | Spending | Settlement sites | Other building jobs |
| --- | --- | --- | --- |
| Gold | [Paid](results/classic_pressure_metal_spend.csv) | [Storage](results/classic_pressure_metal_storage.csv) | [Jobs](results/classic_pressure_metal_sites.csv) |
| Repairs | [Paid](results/classic_pressure_shore_spend.csv) | [Storage](results/classic_pressure_shore_storage.csv) | [Jobs](results/classic_pressure_shore_sites.csv) |
| Repairs given gold | [Paid](results/classic_pressure_landhelp_spend.csv) | [Storage](results/classic_pressure_landhelp_storage.csv) | [Jobs](results/classic_pressure_landhelp_sites.csv) |
| Gold given repairs | [Paid](results/classic_pressure_shoremetal_spend.csv) | [Storage](results/classic_pressure_shoremetal_storage.csv) | |
| Both | [Paid](results/classic_pressure_duet_spend.csv) | [Storage](results/classic_pressure_duet_storage.csv) | |

## When did a metal have no gatherers?

This separate diagnostic includes both seats of the unchanged full
games, through each game's own end. Count one observation per metal
and half-minute sample from Copper through Nano with land citizens,
stock below 200 and nobody gathering that metal. Both metals can be
missing in the same half minute. Match only to the same 30-second
interval's mine inspection, retaining the inspection time. An open
site has room under the patch limit, passes the current safety checks
and can be reached from town. A worker's own starting point may differ.

| Baseline | Gold / iron observations | No open site and a recent hit or enemy flag | At least one open | No inspection | Wanted zero |
| --- | ---: | ---: | ---: | ---: | ---: |
| [633–648](results/classic_pressure_protect_gaps.csv) | 58 / 81 | 119 | 15 | 5 | 109 |
| [649–664](results/classic_pressure_metals_gaps.csv) | 91 / 83 | 150 | 15 | 9 | 144 |

No inspections in these rows omitted sites. Only five towns in the
first group and six in the second had any gaps. One town on 643
accounted for 103 of 139 observations. The two worst cases in the
second group were 658 P1 and 659 P2, with 67 and 55. These counts
indicate an extended interruption during fighting. They do not
establish the cost of a particular warning or whether a worker would
have been safe. The immediate question is how to restore protection
and income in a viable town. Simply sending another miner into a
fight could make the town worse off.

Run `python3 -I "$p/metal_shortages.py" "$folder"/selfplan/[0-9]*[0-9]`
on each baseline directory to reproduce the two samples.

## Is the regular gold survey the right place to change this?

`plangold` applies the one-stall exclusion to the regular site survey.
A citizen already working a distant patch retains the immediate
build option. In the [first two windows](results/classic_pressure_planpre.csv)
this reproduced the broad rule's scores. In the
[next four](results/classic_pressure_planmore.csv) repeats fell from 26 to
12, gold rose from 7,245 to 7,725, deposits rose from 64,548 to
65,034 and land losses fell from 22 to 12. Net fell from +13,600
to +9,843. See the [first](results/classic_pressure_planpre_plangold.csv)
and [next](results/classic_pressure_planmore_plangold.csv) survey decisions
and the [first](results/classic_pressure_planpre_storage.csv)
and [next](results/classic_pressure_planmore_storage.csv) delivery records.

We then replayed the opening decisions on all six maps that changed
in the fresh test. The windows cover 22 to 26 minutes from a save just
before the site search. Each trace matches its uninstrumented continuation.

| Rule | Repeats | Gold | Gold at new stores | Total deposits | Land losses | Workers left | Army left | Net |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 23 | 12,138 | 3,510 | 86,514 | 69 | 676 | 253 | +20,247 |
| All searches | 6 | 12,585 | 4,680 | 85,000 | 76 | 657 | 248 | +21,144 |
| Regular survey only | 15 | 11,935 | 2,995 | 85,384 | 85 | 654 | 236 | +19,024 |

On 657 the [broad rule](results/classic_pressure_stall_goldretry.csv) moved
the site from (62,38) to (61,36) at 2,326,931 ms. The
[narrow rule](results/classic_pressure_stall_plangold.csv) made that choice
1,021 ms later. Both already had more land losses and less gold
within the short window. On 650 a different site in the survey
produced identical commands and game ticks. Count changed orders
separately from changed preferences. The [scores](results/classic_pressure_stall.csv)
and [delivery records](results/classic_pressure_stall_storage.csv) give no
reason to enable either exclusion. A better test would distinguish
a failed order from a site a worker can still finish.

## Can a Settlement get help instead of losing its repairer?

We replayed the two Bronze gains and three Middle losses with
[77 original repair orders](results/classic_pressure_shelter_orders.csv).
The [first decision](results/classic_pressure_shelter_decisions.csv) was
verified for each of 15 comparisons. `standstore` exempts completed
Settlements from the new repair check. `guardstore` keeps the check
and tries to send a pair of free soldiers against at most three
local raiders at a completed Settlement. Both keep the dock and
ship exceptions.

| Rule | Deaths after repairs at recently hit sites | Land losses | Boats | Soldiers lost | Buildings lost | Workers left | Army left | Opposing army | Deposits | Net | Bronze by cutoff |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 35 | 164 | 28 | 346 | 69 | 498 | 77 | 373 | 96,055 | −56,209 | 3 |
| shorecover | 1 | 130 | 28 | 224 | 78 | 532 | 96 | 280 | 102,575 | −39,498 | 4 |
| standstore | 2 | 114 | 34 | 264 | 57 | 513 | 111 | 317 | 101,280 | −41,186 | 3 |
| guardstore | 2 | 122 | 28 | 242 | 68 | 535 | 93 | 302 | 104,347 | −40,190 | 3 |

On 660 the original order sent citizen 16777561 from (25,60) to
(42,47) under fire from a rock thrower. A spearman killed the
citizen 62.6 seconds later. Under `shorecover` the citizen survived
past minute 94. The Settlement fell at minute 55 and by minute 80
the town had lost 17 more land workers and deposited 2,450 less.
Saving a helper can leave other people exposed. The only extra
guard order in these windows sent 16777562 and 16777579 on that
map. It reduced the deficit to 9 extra deaths and 678 less deposited,
but missed Bronze by the cutoff. Letting the worker go reproduced
the original on 660 and 663 and missed the gain on 655.

The [job outcomes](results/classic_pressure_shelter_sites.csv) and
[window scores](results/classic_pressure_shelter.csv) favor testing the
simpler maritime exemption again. Five selected cases give very
little evidence on when diverting soldiers pays.


## Following the builders

The [worker and site replay](CLASSIC_FOUNDATIONS.md) identified trees,
farms and guard towers on tiles away from the building's anchor.
Checking the whole footprint removed repeat losses on both sets of
16 maps.

## Reproduction

Start with the [Bash functions](CLASSIC_BUILDING_PRESSURE.md#reproduction)
through `score_pressure`. Use the current pilot recipes and reporting
tools. The duel and trial runner in those functions is pinned. Keep
the compiled simulator, unchanged seat, random civilization settings
and trace options fixed within each comparison. Set `exe` to the
absolute path of the indicated release binary and choose the Classic
files with `set_base` below.

```bash
set_base() {
    base=$work/base-$1
    mkdir -p "$base"
    git archive "$1":data/ai/classic_lua | tar -xf - -C "$base"
}

play_window() {
    local group=$1 seed=$2 seat=$3 at=$(($4*60000)) cap=$(($5*60)) tag
    shift 5
    if [[ ! -d $work/saves/selfplan/$seed ]]; then
        play_pressure "$work/saves" selfplan "$seed" "$seat" "$cap" "$at"
    fi
    for tag in "$@"; do
        window_pressure "$group" "$tag" "$seed" "$seat" "$at" "$cap"
        if [[ $tag == *watch ]]; then
            # A short probe may reuse a save verified through a later cutoff.
            local ticks=$work/$group/$tag/$seed/ticks
            test -s "$ticks"
            cmp -n "$(wc -c <"$ticks")" "$work/saves/selfplan/$seed/resume-$at/ticks" "$ticks"
        fi
    done
}
```

| Group | Simulator | Base | Runs |
| --- | --- | --- | --- |
| protected | `f10cf52b72` | `d75ce8945f` | 633–648, selfplan and fixguard |
| cover | `f10cf52b72` | `d75ce8945f` | Six windows below |
| shoreold | `e99bef57a7` | `f2a454d330` | Seven windows below |
| orereplay | `f10cf52b72` | `d75ce8945f` | First two gold windows |
| oremore | `f6357610ca` | `f6357610ca` | Next four gold windows |
| orepre | `f6357610ca` | `f6357610ca` | 634 P1 and 645 P2, selfplan and goldretry. Save at 1732000 and 1951000 ms respectively |
| planpre | `f10cf52b72` | `d75ce8945f` | Same windows as orereplay |
| planmore | `f6357610ca` | `f6357610ca` | Same windows as oremore |
| stall | `d4fec742cd` | `f6357610ca` | Six gold windows below |
| shelter | `d4fec742cd` | `f6357610ca` | Five repair windows below |
| metals | `d4fec742cd` | `f6357610ca` | 649–664, selfplan, goldretry, shorecover and goldcover |

Use a fresh work directory for each group with different save times or simulators. For each window group set `games=()` first. Supply the seat and minutes
in this table to `play_window`, followed by the tags. Keep 615 P2 in
a separate output group from 615 P1. Both use the same starting save.

| Group | Seed, player, minute range | Tags |
| --- | --- | --- |
| cover | 637 P2 59–96, 639 P2 120–150, 642 P1 74–112, 643 P2 83–120, 646 P1 75–119, 647 P2 57–96 | coverwatch fixguard cropcover shorecover nearcover |
| shoreold | 600 P2 101–134, 603 P1 91–114, 605 P1 66–90, 610 P1 59–89, 611 P2 94–124, 615 P1 and P2 86–119 | safeyards guardyards shoreyards |
| orereplay | 634 P1 27–60, 645 P2 31–64 | orewatch oretrace goldretry |
| oremore | 626 P1 29–62, 627 P2 33–66, 632 P1 25–58, 641 P1 23–56 | orewatch oretrace goldretry |
| planpre, planmore | Same maps, seats and minutes as orereplay and oremore | orewatch plantrace plangold |
| stall | 650 P1 36–60, 651 P2 23–47, 654 P1 88–112, 656 P1 64–86, 657 P2 35–61, 661 P2 21–45 | orewatch oretrace goldretry plantrace plangold |
| shelter | 655 P2 68–102, 659 P2 75–107, 660 P1 46–80, 663 P2 78–103, 664 P1 73–106 | coverwatch shorecover standstore guardstore |

Pass `"${games[@]}"` to `tools/classic_ai/territory_rows.py --deposits
--withdrawals --fishing` and to `building_pressure.py` for repairs or
`settlement_orders.py` for storage. For each cover window, use
`building_pressure.py --offers WATCH` for the neutral orders and
`--audit WATCH TRIAL` for each comparison. For storage use
`settlement_orders.py --audit WATCH TRACE TRIAL`. Each option accepts
trial directories and can be repeated in the same invocation.

For full games run `play_pressure` with `seat=$((1+seed%2))` and 9000
seconds for each tag. Use `score_pressure` with `civ.lua` for protected.
For other pairs use the following function with the indicated labels.
Only attribute the first different order to repair when that is the sole
change.

```bash
score_pair() {
    local src=$1 old=$2 new=$3 label=$4 seed
    shift 4
    local out=$work/$label
    local -a pairs=() args=(--label "$new" "$@")
    for seed in "${seeds[@]}"; do
        pairs+=(--pair "$src/$old/$seed" "$src/$new/$seed")
    done
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" "${pairs[@]}" \
        --positions "$out.csv" --sites "$out-sites.csv"
    python3 -I "$p/matched_spending.py" "${args[@]}" "${pairs[@]}" >"${out}_spend.csv"
    python3 -I "$p/settlement_orders.py" --scores "$out.csv" \
        "$src/$old" "$src/$new" >"${out}_storage.csv"
    if [[ $# == 2 && $2 == civ.lua ]]; then
        python3 -I "$p/building_pressure.py" --scores "$out.csv" \
            "$src/$old" "$src/$new" >"${out}_sites.csv"
    fi
}
seeds=(634 645)
score_pair "$work/orepre" selfplan goldretry orepre --module econ.lua
seeds=({649..664})
score_pair "$work/metals" selfplan goldretry metal --module econ.lua
score_pair "$work/metals" selfplan shorecover shore --module civ.lua
score_pair "$work/metals" goldretry goldcover landhelp --module civ.lua
score_pair "$work/metals" shorecover goldcover shoremetal --module econ.lua
score_pair "$work/metals" selfplan goldcover duet --module econ.lua --module civ.lua
```
