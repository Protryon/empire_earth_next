# Which close Classic decisions survived a fresh test?

The most useful new result is **where to scout**. On five
maps chosen for a metal shortage, surveying unexplored land
near town brought three iron mines up to full crews by minute
90 in eight games out of ten. The ordinary route did it in
three. On two maps with plenty of metal the detour delayed
two wins. We will test whether a town can use its own count
of miners to tell those openings apart.

The six changes in this screen remain experimental. The
[matched roll protocol](CLASSIC_ROLL_PROTOCOL.md) and
[development decisions](CLASSIC_ROLL_DEVELOPMENT.md) explain
the choice of cases. The tests below start from Prehistoric,
Classic against Classic on Low Continental with random
civilizations, using `ccd7dcb191` on both sides and simulator
`21cd0102dd`.

## Eight consecutive maps

In [168 games](results/classic_roll_screen.csv) on 1217–1224,
each policy faced the same opponent, from the same seat, with
0, 5 and 10 extra AI draws in the first Copper update. On
1219 P2, the same Stone loss repeated **21** times. Count
that as one map without an opportunity to intervene. The
other seven towns got to Bronze on all three rolls. All
111 comparisons without a command change repeated the control
on every simulation tick and gameplay event after removing
diagnostic prints.

The comparison clock on each map stops at the last sample
available to every policy and roll. In seed order those times
were 120.5, 97.5, 113, 91, 150, 141.5, 150 and 150 game
minutes. Totals below are changes over all 24 pairs per rule,
including the three nominal draws on 1219.

| Rule | Pairs with a new order | Citizen combat deaths | Soldiers lost | Workers left | Army left | Own deposits | Enemy deposits | Military exchange | Buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Earlier defense call | 12 | −205 | +272 | +244 | +72 | +59,905 | +2,868 | −4,245 | −159 |
| Halve an outgoing raid | 10 | −7 | −30 | −22 | +105 | −23,509 | +11,844 | +7,325 | −8 |
| Wait on distant wall repairs | 5 | −39 | −56 | −58 | +22 | −16,923 | +12,293 | +10,485 | +104 |
| Local survey | 6 | +6 | −2 | −68 | −3 | −11,555 | +18,179 | −190 | −18 |
| Extra scout or conditional Horseman | 0 each | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

The [stability table](results/classic_roll_screen_spread.csv)
reports the other player's economy, both armies, losses,
ages, buildings and hospitals. The **balance** is the lead in
resources delivered after subtracting worker and military
losses at list price for each player. The lowest balance on
each map is calculated separately for each policy. Intervals
resample the eight whole maps 10,000 times.

| Change in balance per game | Ordinary roll | All rolls | 95% interval | Weakest roll | Omit one map | Maps with opposite signs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Earlier call | −806 | +2,974 | −1,457 to +8,437 | −1,878 | +737 to +4,349 | 2 |
| Smaller raid | −1,588 | −1,048 | −3,173 to +812 | +1,219 | −1,720 to −217 | 0 |
| Delay repairs | −901 | −771 | −2,386 to +741 | −1,785 | −1,304 to −192 | 1 |
| Local survey | +298 | −1,319 | −3,102 to 0 | −1,495 | −1,507 to −531 | 2 |

### What the defense calls cost

The [earlier call](CLASSIC_ROLL_RETESTS.md#when-a-quicker-dispatch-helps-the-next-enemy-raid)
is worth revisiting. Roll zero by itself would have missed
the gain in average balance. On 1223 P1 at zero, citizen deaths
in the ten minutes after the new command fell from 37 to five.
On roll five they fell from 19 to 13 but full-game deaths rose
by **68**. Across the 12 triggered pairs, the first two minutes
went from 15 deaths to 16, and the full ten went from 77 to 38.
The large swing on 1221, roll ten, accounts for 173 of the
205 fewer deaths at the shared cutoff. The worst balance is
still lower, and on [997](CLASSIC_ROLL_RETESTS.md) every
tested call brought defeat forward.

A smaller outgoing raid kept a larger army at home in some
games but conceded income. Two of its ten changes happened
after the common clock. In the eight earlier pairs, the next
ten minutes saw nine citizen deaths become 11 and three
enemy raid launches become seven.

For delayed repairs, 43 deaths became 39 over two minutes and
173 became 96 over ten minutes. These counts include every
fight. Losing 104 more buildings at the shared clocks warrants
an inspection of each job and structure, including whether
someone nearby could repair it.

### Actual finishes

By minute 150 the ordinary policy had eight wins, three
losses and 13 unresolved games across the 24 nominal cases.
All three losses were the same 1219 opening. There were
[seven distinct timeouts](results/classic_roll_screen_end.csv)
where a comparison had a win on just one side. Each rerun
reproduced the earlier ticks and events and then **won** by
200 minutes. No win turned into a confirmed defeat. Pairs
still running on both sides at 150 remain unresolved. A
shared control extended for one comparison does not supply
a result for its other unfinished opponents.

The additional scout never qualified for a purchase. The
[gold rule](../../tools/classic_ai/pilots/recovery/copper_roll.py)
would substitute a Horseman only for a Maceman with too little
iron and enough food and gold. On all four eligible Maceman
draws, iron exceeded the price of 30 and food was below the
Horseman's price of 60. Both rules need evidence of an actual
purchase before play strength can be assessed.

## A local survey when metal is scarce

[Nearby](../../tools/classic_ai/pilots/recovery/roll-clear.patch)
uses an idle land explorer in Copper or Bronze. It asks for
unexplored ground on the home landmass within 40 tiles of town,
avoids the previous goal and known danger, then falls back to
ordinary exploration. [Search](../../tools/classic_ai/pilots/recovery/roll-short.patch)
adds the condition that a metal with positive demand has at
most two crews assigned. Both keep the normal purchase budget.

The [five shortage maps](results/classic_roll_shortage.csv)
were selected after earlier games. All ten control seats
reached Copper. We kept the two losses on 1204 and eight
timeouts. The result categories stayed the same in every
comparison. The reserve scout again bought nothing. Both
survey rules changed all eight games outside 1204.

| Ten games on five maps | Ordinary | Nearby | Search |
| --- | ---: | ---: | ---: |
| Three iron sites full by minute 90 | 3 | 8 | 6 |
| Three gold sites full by minute 90 | 4 | 5 | 4 |
| New iron sites reaching full crews in the first 30 minutes of Copper | 5 | 10 | 9 |
| Iron delivered in that period | 19,495 | 22,494 | 21,387 |
| Gold delivered in that period | 23,641 | 22,729 | 23,640 |
| All deliveries in that period | 223,079 | 224,620 | 227,224 |
| Bronze by minute 90 | 7 | 7 | 8 |
| Citizen combat deaths at the shared sample | 955 | 893 | 1,073 |
| Military losses | 1,727 | 1,824 | 1,754 |
| Workers left | 795 | 915 | 853 |
| Army left | 194 | 182 | 287 |
| Own deliveries | 842,966 | 937,257 | 922,591 |
| Enemy deliveries | 1,112,463 | 1,081,213 | 1,075,952 |
| Military exchange | +38,330 | +16,625 | +31,315 |
| Balance | −280,242 | −166,431 | −172,646 |

The shared sample was minute 129½ on 1204 and 150 elsewhere.
New sites mean appearances after the first mine report of a
metal. The first report can omit a site, and another unit may
have found it. Full crews come from the reported count of
assigned workers. Separate delivery receipts establish income.

On 1207 P2, neither ordinary game got three iron crews by the
cutoff. Nearby got there by minute 62 on both. Search took
79.5 and 122 minutes. The latest report before Nearby's first
diversion on roll zero showed 13 assigned to iron with two
full sites, just above Search's two-crew limit of 12.

On 1211 P2 with five extra draws, the ordinary script lost
15 citizens in combat, Nearby lost 119 and Search lost 274.
Nearby still paid in 345 extra iron over the first half hour
after Copper. The very large casualty swing needs its own
investigation. On 1216, Nearby's balance changes of −25,962 and
+30,892 illustrate the danger of reading just one roll.

The [well-supplied controls](results/classic_roll_supplied.csv)
were 1217 P1 and 1218 P2 from the screen. All six had three
full sites for each metal by minute 54. Nearby issued eleven
survey orders and lost 31,649 in combined balance. On 1218
its two delayed wins finished around minutes 191 and 200.
Search preserved all six controls exactly. That still leaves
a choice between an idle scout's normal route and a local
search when a third mine is only partly staffed. This motivates
the [next test](CLASSIC_ROLL_DEVELOPMENT.md#follow-the-first-scout-through-the-third-patch).

## Reproduction

Continue in the Bash session from the [historical retests](CLASSIC_ROLL_RETESTS.md#reproduction).
The same `campaign_arm` function builds the overlays. Each
`run_game` starts its own process. The 18 rows for the
well-supplied maps reuse 12 of the games in the first table.

```bash
campaign_arm nearby explore all roll-clear
campaign_arm support explore all roll-dog roll-claim
campaign_arm spend none sparegold
campaign_arm search explore all roll-clear roll-short
screen=$work/screen
short=$work/short
for n in {1217..1224}; do
    for off in 00 05 10; do
        for arm in home nearby support spend call half hold; do
            run_game "$screen" "rng$arm$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
        if ((n <= 1218)); then
            run_game "$screen" "rngsearch$off" "$n" "$((1 + n % 4 / 2))" 9000
        fi
    done
done
for n in 1194 1204 1207 1211 1216; do
    for off in 00 05; do
        for arm in home nearby support search; do
            run_game "$short" "rng$arm$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
shared=(--keep-openings --training --versus home --arm home --arm nearby:explore)
scores "$screen" {1217..1224} "${shared[@]}" --arm support:explore --arm spend::sparegold \
    --arm call:militia --arm half:army --arm hold:civ --offsets 0 5 10 --check-choices home >"$work/screen.csv"
scores "$short" 1194 1204 1207 1211 1216 "${shared[@]}" --arm support:explore --arm search:explore \
    --offsets 0 5 >"$work/shortage.csv"
scores "$screen" 1217 1218 "${shared[@]}" --arm search:explore --offsets 0 5 10 >"$work/supplied.csv"
follow_screen() {
    local arm
    local -a pairs=()
    for arm in nearby support spend call half hold; do
        pairs+=(--pair "$screen" "$work/screen.csv" home "$arm")
    done
    python3 -I "$p/copper_outcomes.py" "$work/end" "${pairs[@]}" "$@"
}
follow_screen --plan >"$work/timeouts"
while read -r n seat off arm; do
    run_game "$work/end" "rng$arm$(printf '%02d' "$off")" "$n" "$seat" 18000
done <"$work/timeouts"
follow_screen >"$work/screen_end.csv"
python3 -I - "$p" "$work" >"$work/screen_spread.csv" <<'PY'
import csv, sys
from pathlib import Path
from types import SimpleNamespace
sys.path.insert(0, sys.argv[1])
import copper_scores as audit
import copper_stability as stats
work = Path(sys.argv[2])
for table, root in (("screen", "screen"), ("shortage", "short"), ("supplied", "screen")):
    for row in stats.read([work/f"{table}.csv"]):
        k = row["policy"]
        if k == "home" or row["order_ms"]:
            continue
        def run(arm):
            return work/root/("rng"+arm+row["offset"].zfill(2))/row["seed"]
        trial = SimpleNamespace(path=run(k), seat=int(row["seat"]))
        audit.check_replay(trial, run("home"), observation="repair.wall" if k == "hold" else None)
rows = list(stats.read([work/"screen.csv"]))
writer = None
for policy in ("nearby", "support", "spend", "call", "half", "hold"):
    pairs = stats.blocks(rows, "home", policy)
    for key in stats.METRICS + ["buildings", "enemy_buildings", "lost_buildings"]:
        row = dict(policy=policy, **stats.summarize(pairs, key))
        if writer is None:
            writer = csv.DictWriter(sys.stdout, fieldnames=list(row), lineterminator="\n")
            writer.writeheader()
        writer.writerow(row)
PY
for table in screen screen_end screen_spread shortage supplied; do
    cmp "$work/$table.csv" "docs/Ai/results/classic_roll_$table.csv"
done
```
