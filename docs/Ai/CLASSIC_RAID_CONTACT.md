# Choosing workers at enemy mines

**Most opportunities to prefer a miner left every order unchanged.**
When the preference acted, it sometimes just rearranged how
many soldiers chased each worker. In four games with changed
attacks, the opponent delivered a total of 3,062 more metal.
One attack clearly reached its targets more often and
another never landed a blow.

We [repeated the test](CLASSIC_ROLL_DEVELOPMENT.md#choosing-a-miner-once-a-raid-makes-contact)
on the four [older maps](CLASSIC_MINE_RAIDS.md) with known
changes. Use the original test seats, Prehistoric starts,
Classic against Classic with the hospital and offsets 0 and
5 after reaching Copper. Orders changed in two of those eight
games, so we added 1 and 10 to every map. The [full sample](results/classic_roll_contact_games.csv)
retains a shared cutoff across all eight games on each map.
Count actual outcomes separately.

## Which workers came under attack?

The AI sees a busy citizen within two tiles of a nonempty
gold or iron mine. It cannot see a rival's private work order.
From Copper onward, a raiding party gives such a target a
preference equal to six tiles of distance. It retains existing
pursuits and excludes workers under known defensive fire.
This only affects choices made in contact.

Across 16 games the trial [reported both kinds of workers](results/classic_roll_contact_choices.csv)
249 times through the shared cutoffs. These reports can
describe the same people. In twelve games every tick and
gameplay event matched the control. In the other four,
the first changed order coincided with a choice of workers.
The table shows all accepted attacks by that player at the
first change. A recent miner's most recent positive delivery
in the preceding five minutes was gold or iron. Only the
analysis has that information.

| Map, seat, roll | Minute | Likely miners seen / workers | Attackers | Sent at recent miners | Distinct targets | Hits in 2 minutes | Targeted citizens killed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 895 P1 0 | 69.55 | 2 / 3 | 28 | 28 → 28 | 3 → 3 | 5 → 0 | 1 → 0 |
| 899 P2 0 | 58.63 | 1 / 16 | 6 | 0 → 0 | 4 → 4 | 33 → 39 | 4 → 4 |
| 899 P2 1 | 54.68 | 6 / 12 | 23 | 9 → 13 | 12 → 6 | 8 → 38 | 0 → 4 |
| 902 P2 1 | 60.06 | 1 / 4 | 29 | 0 → 0 | 4 → 4 | 11 → 12 | 1 → 1 |

Hits and deaths follow the target IDs of each policy for
two minutes after the orders. They include hits from any
of that player's forces. On 895 the original split of 8,
7 and 13 attackers became 9, 9 and 10 against exactly
the same three workers. None of them delivered more metal
in that interval in either game. On 899 roll one the
twelve original targets delivered 15 metal. The six targets
under the new preference delivered zero.

## The games around those attacks

Across all [377 raid rosters](results/classic_roll_contact_raids.csv)
the number of citizens killed by raid parties fell from 622
to 537. The tally working or recently working in metal fell
from 146 to 139. The raids dispatched 5,173 troops, up from
4,635. One soldier can serve in several parties.

| Map | Enemy metal delivered, original | Prefer miners | Own citizen combat deaths | Enemy citizen combat deaths | Change in deposit lead after losses |
| --- | ---: | ---: | ---: | ---: | ---: |
| 895 | 70,310 | 76,311 | 36 → 37 | 345 → 181 | −50,871 |
| 898 | 41,548 | 41,548 | 29 → 29 | 559 → 559 | 0 |
| 899 | 17,265 | 16,501 | 25 → 19 | 329 → 331 | −4,607 |
| 902 | 18,993 | 16,818 | 3 → 4 | 429 → 458 | −2,622 |

The original reached Bronze in 15 of 16 games by the
common samples and the pilot in all 16. Each reached Dark
in twelve. The military exchange fell by 11,105. A single
large change on 895 accounts for the direction of the
metal result. Even without it the deposit lead fell.

The original won nine games by minute 150 against eight.
The [extension on 899](results/classic_roll_contact_extensions.csv)
reproduced 10,544 ticks and 81,326 events and also ended in
victory. The control won in 125.72 minutes. With the preference
it took 243.20 minutes, despite the four early kills on that
roll. Each policy finished with nine wins and seven unresolved
games.

## Prioritize a staffed mine

For [the second test](CLASSIC_ROLL_DEVELOPMENT.md#focus-only-on-a-working-group-at-one-mine),
require at least three busy workers within two tiles of the
same mine. Then give **every** citizen that close to a staffed
mine the preference, including anyone walking past the workers.
Require another exposed alternative away from those crews.

We [measured this rule separately](results/classic_roll_cluster_games.csv)
against the same ordinary games. Two new finishes shortened
the common scoring time on 895 and 902. The original totals
below differ as a result. At the [first different orders](results/classic_roll_cluster_choices.csv),
only one set of targets took more attackers toward recent metal
workers. It was the same 899 roll one attack as before. On
902 roll one the first difference moved to minute 78.61, and
targeted citizen kills over two minutes fell from three to one.

| Shared sample across sixteen games | Original | Prefer crews |
| --- | ---: | ---: |
| Changed orders, games | — | 5 |
| [Raids](results/classic_roll_cluster_raids.csv) | 173 | 190 |
| Citizens killed by raid parties | 565 | 594 |
| Of those, working or recently working in metal | 142 | 156 |
| Enemy iron deposits | 77,666 | 74,663 |
| Enemy gold deposits | 61,679 | 57,964 |
| Own citizen combat deaths | 85 | 75 |
| Enemy citizen combat deaths | 1,540 | 1,806 |
| Workers left | 2,922 | 2,977 |
| Army left | 1,217 | 1,318 |
| Military exchange | −43,570 | −44,685 |
| Deposit lead after unit losses | 831,816 | 881,135 |

The adjusted deposit lead improved by 49,319 and the gain
on 895 alone was 52,218. Enemy metal deliveries fell on
each of the three affected maps. These are still four maps
chosen for earlier changes.

Each side had nine wins at 150 minutes. The [two longer
runs](results/classic_roll_cluster_extensions.csv) reproduced
21,088 ticks and 141,993 events between them. On 895,
offset five, the new policy won at minute 138.66 and the
control had no result by minute 300. On 899 offset one
the crew rule won at minute 255.15. That left ten victories
and six unresolved games under the new rule versus nine and
seven for the original.

## Why one roll kept raiding

On 895 the first command changed at minute **48.44** on
both offsets 5 and 10. As before, the same fourteen attackers
already targeted recent miners. None of the targets died in
the next two minutes. The next party of 21 left at minute
49.77 on both rolls. Everybody survived that trip too. But
by the shared cutoff at minute 138.5 the opponent had delivered
10,628 less metal on offset five and 6,781 more on offset ten.

The [group records](results/classic_roll_raid_handoff.csv)
reproduce all 21,124 ticks and 72,887 events across the
four 75-minute replays. At 51.03 minutes the main army
asked for 22 land units. At 51.39 the raiding formation
disbanded. Its members immediately became eligible to fill
matching requests for the main army. The subsequent check
at 52.24 had no home threat on any roll. Only one pool had
the required sixteen members.

| Policy and offset | Spearmen requested | Macemen requested | Returning raiders transferred | Available at 52.24 | Next raid, minute | Of those 21, reused |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original, 5 | 13 | 4 | 8 | 13 | 73.02 | 1 |
| Original, 10 | 14 | 4 | 9 | 12 | 104.49 | 0 |
| Crew, 5 | 0 | 12 | 2 | 25 | 52.24 | 17 |
| Crew, 10 | 14 | 4 | 9 | 12 | 65.61 | 1 |

Reuse counts exact IDs on the next roster, which can
undercount soldiers that upgrade between raids. The
third launch on the winning roll sent 23 and made zero
hits. Over the whole sample the player's raids killed
39 citizens instead of one. The handoff accounts for
the immediate difference in opportunities. It does not
explain all the later combat. [Test preserving one
party](CLASSIC_ROLL_DEVELOPMENT.md#keep-one-intact-party-available-until-the-next-raid-decision)
and [repeat the crew rule](CLASSIC_ROLL_DEVELOPMENT.md#repeat-the-half-crew-rule-away-from-the-old-raids)
separately.

## Reproduction

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. The private group library in a
trial installs under the candidate. The rival keeps the
ordinary one.

```bash
for ar in contact cluster; do
    tmp=$(mktemp -d)
    mkdir -p "$tmp/classic_lua/lib"
    cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
    (cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-contact.patch")
    if [[ $ar == cluster ]]; then
        (cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-cluster.patch")
    fi
    for off in 00 01 05 10; do
        to="$scripts/rng$ar$off"
        mkdir -p "$to/lib"
        cp "$scripts/rnghome$off/main.lua" "$to/"
        cp "$tmp/classic_lua/lib/groups.lua" "$to/lib/"
    done
    unlink "$tmp/classic_lua/lib/groups.lua"
    rmdir "$tmp/classic_lua/lib" "$tmp/classic_lua" "$tmp"
done
for off in 00 05 01 10; do
    for n in 895 898 899 902; do
        seat=2
        if ((n == 895)); then seat=1; fi
        for ar in home contact cluster; do
            run_game "$work/contact" "rng$ar$off" "$n" "$seat" 9000
        done
    done
done
for ar in contact cluster; do
    out=$work/${ar}All
    python3 -I "$p/copper_contact.py" "$work/contact" "$out" 895 898 899 902 --policy "$ar"
    follow() {
        python3 -I "$p/copper_outcomes.py" "$work/contact_long" \
            --pair "$work/contact" "$out/games.csv" home "$ar" "$@"
    }
    follow --plan > "$out/plan"
    while read -r n seat i arm; do
        printf -v off '%02d' "$i"
        run_game "$work/contact_long" "rng$arm$off" "$n" "$seat" 18000
    done < "$out/plan"
    follow > "$out/extensions.csv"
done
campaign_arm retake army all roll-retake
for off in 00 01 05 10; do
    cp -R "$scripts/rngcluster$off" "$scripts/rngsquad$off"
    cp "$scripts/rngretake$off/army.lua" "$scripts/rngsquad$off/"
done
for off in 05 10; do
    for ar in retake squad; do
        run_game "$work/retake" "rng$ar$off" 895 1 4500
    done
done
python3 -I "$p/copper_handoff.py" "$work/contact" "$work/retake" "$work/retake.csv"
```
