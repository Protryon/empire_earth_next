# Earlier mining with a check at payment

[The 300-minute follow-up](CLASSIC_LATE_WINNERS.md) extends 146 more
games from this panel. Earlier mining won 58 games versus 44 for the
original policy. Another 30 and 41 games respectively remained open.

**Classic now researches gold and iron earlier.** In a
second set of 16 maps, it collected **10.1% more metal**.
Both gold and iron increased. More games reached Renaissance
within 150 minutes, from 32 to 45 of 128. The military
trade got worse but the army grew, the economy grew and
enemy towns lost more workers and buildings. Extending
the disputed games gave the same number of wins.

## What we changed

[Classic's research manager](../../data/ai/classic_lua/research.lua)
can now request mining technology despite the ordinary gold
threshold. This applies from Bronze in games with job-based
hiring. The crew needs at least eight workers on the metal.
Classic considers the larger eligible crew first and respects
the normal affordability checks. It waits at least five
minutes between requests. The opening and Hand Axe stay
unchanged.

* The [first test](CLASSIC_MINING_BOTH_SEATS.md) on 1617–1632
  found a gain in both metals but one payment broke the wood
  reserve. An earlier command in the same update could spend
  some of the opening balance. The [live stock query](CLASSIC_RESEARCH_PAYMENT.md)
  checks again before committing the money.
* An age change while a technology waited could put it back on
  the ordinary list. [Checking at request time](CLASSIC_MINING_QUEUE.md)
  keeps the shuffle intact. Classic declines a second request
  while the first waits. The release uses that check.

## Match design

The [registered comparison](CLASSIC_ROLL_PROTOCOL.md#live-balance-check-for-earlier-mining)
uses 16 new maps, 1681–1696, each played from Prehistoric
with default Classic on the other side. We used Low
Continental with random civilizations, measured each seat
and discarded 0, 1, 5 or 10 random draws on entering
Copper. The eight games on a map and seat share their
last simultaneous sample for position and economic scores.
Age arrivals and game results use the full 150 minutes.
We extend only one-sided timeouts to 300 minutes and check
the original ticks and events first.

There are 128 paired comparisons on 16 maps. Each map has
equal weight. The median is the median of map averages.
For the weakest draw compare the worst score under each
policy within each seat before averaging. The worst draw
can differ. A sweep of earlier code and a replay of a
corrected script on the same draws do not add independent
maps.

The [controls](results/classic_roll_ore_live_controls.csv)
agree with each other at zero extra draws. The
[game records](results/classic_roll_ore_live_games.csv)
retain the opening and command checks, including games
where neither player reached Bronze. A command changed
by the common sample in 91 of 128 pairs.

## Does it increase production?

| Material | Paid upgrades | Carried | Credited after bonuses | Mean gain |
| --- | ---: | ---: | ---: | ---: |
| Gold | 15 → 151 | 1,087,537 → 1,193,566 | 1,171,571 → 1,301,074 | +1,012 |
| Iron | 17 → 147 | 1,144,744 → 1,246,055 | 1,230,896 → 1,344,833 | +890 |
| Both | 32 → 298 | 2,232,281 → 2,439,621 | 2,402,467 → 2,645,907 | +1,902 |

Use the [same window for both players](results/classic_roll_ore_live_rates.csv)
starting two minutes after the trial's first purchase for
the material. Median gold carried per assigned worker
minute rose from 5.61 to 6.62 over the next ten minutes
in 81 complete pairs. Iron rose from 5.86 to 6.75 in
80. Over the ten minutes before purchase those rates
were 5.57 versus 5.54 and 5.71 versus 5.71. Median time
between full loads to the same store fell from 149.8
to 127.3 seconds for each. The [totals](results/classic_roll_ore_live_metals.csv)
include the short games too.

In the [common sample](results/classic_roll_ore_live_research.csv),
294 payments used the priority rule. Through the end of
each game, including verified extensions, all [312 requests](results/classic_roll_ore_live_full_requests.csv)
in 96 games were paid. No purchase breached the reserve.
The lowest balances after paying were 153 food and 101
wood. Nine orders waited more than a minute and the
longest waited 915 seconds. There were 19 age changes
during a wait.

## How consistent was the gain?

| Change | Per game | Median map | Zero extra draws | Weakest draw | Omitting one map |
| --- | ---: | ---: | ---: | ---: | ---: |
| Metal | +1,902 | +2,126 | +1,836 | +1,621 | +1,738 to +2,029 |
| Lead after unit losses | +4,409 | +2,987 | +5,177 | +3,751 | +3,709 to +4,862 |
| Citizens killed in combat | −3.34 | −0.13 | −1.25 | −5.91 | −4.33 to −1.20 |
| Workers left | +3.48 | +2.06 | −1.50 | +0.75 | +2.33 to +4.41 |
| Troops left | +5.81 | +4.50 | +10.91 | +4.00 | +4.83 to +6.28 |
| Military exchange | −701 | −138 | −295 | −998 | −801 to −525 |
| Troop losses to towers at list cost | +702 | +482 | +974 | +977 | +590 to +751 |

[Across maps](results/classic_roll_ore_live_spread.csv),
metal rose on 15 and tied on one. The lead after unit
losses rose on 12, fell on three and tied on one.
[Across individual pairs](results/classic_roll_ore_live_influence.csv),
the median gain was 1,042 metal and zero lead. For pairs
where orders changed the corresponding medians were
2,497 and 4,347. Resampling 16 whole maps gives descriptive
95% intervals of +1,156 to +2,645 for metal and +2,040
to +7,030 for the lead. For citizen deaths the interval
runs from −9.02 to +1.07, so expect variability there.

[Discounting food](CLASSIC_FOOD_SURPLUS.md) on both sides
for receipts and for losses leaves a gain of 3,979 per game
at half price and 3,548 at zero when food is abundant.
Even at zero the median map gained 2,949 and the lowest
mean on omitting one map was 2,970. See the [prices](results/classic_roll_ore_live_results.csv)
and [pairs](results/classic_roll_ore_live_pairs.csv).

## What did the army gain and lose?

Classic lost 594 more soldiers at an extra cost of
103,305. The enemy lost 138 fewer, but their price rose
13,580. That makes the trade worse by **89,725**. Our
losses to towers grew by 89,915 and our towers killed
14,990 less. Other causes together improved by 15,180.

The [tower records](results/classic_roll_ore_live_towers.csv)
count each soldier once when a hostile tower kills it.
Classify hits by the soldier in the preceding 30 seconds,
then check the tower through two minutes after the death.
Keep the same time window for both policies. A firing
tower can account for many losses.

| Price of our dead soldiers | Ordinary | Mining | Extra |
| --- | ---: | ---: | ---: |
| All deaths to towers | 417,710 | 507,625 | 89,915 |
| Hit the firing tower recently | 102,275 | 131,735 | 29,460 |
| Hit other enemies only recently | 246,870 | 292,940 | 46,070 |
| Last hit more than 30 seconds ago | 50,445 | 64,710 | 14,265 |
| No recorded hit before death | 18,120 | 18,240 | 120 |

Of that extra 89,915, **45,090** went to towers that our
side never hit from 30 seconds before the casualty to
two minutes after. An extra 7,570 went to towers we
took down within two minutes. The rest includes towers
we hit but did not take down and incomplete follow-up.

It would be easy to count every death to an untouched
tower as wasted. In an exploratory check, those victims
scored the last hit on 642 enemy citizens versus 484
and 52 completed buildings versus 45 in the preceding
30 seconds. They also killed troops worth 19,790 versus
17,535. This misses assists and overstates what we can
credit to an additional soldier. The [targeting test](CLASSIC_ROLL_DEVELOPMENT.md#ordinary-attack-groups-under-tower-cover-on-both-seats)
should measure what we give up by avoiding those fights.

Across all groups Classic sent [1,185 raids](results/classic_roll_ore_live_sorties.csv)
versus 1,149. Opponents lost 1,319 more citizens and
366 more completed buildings excluding barriers, including
233 farms, 45 town buildings and 20 towers. They received
260,049 fewer resources. Classic itself lost 17 fewer
completed buildings excluding barriers and received
297,820 more resources. Those totals include defense
and other fights outside raids.

## Where did it fail?

In the aggregate 427 fewer citizens died to enemy attacks.
[Of the difference](results/classic_roll_ore_live_food_summary.csv),
343 came during food surplus and 84 outside. Grouping
by the [food state of both sides of the pair](results/classic_roll_ore_live_food_paired.csv)
gives 234 fewer when both had surplus, 115 fewer in
mixed conditions and 78 fewer when neither did.

On 1694 P1 with one extra draw, deaths rose from 98
to 174 and the workforce fell from 125 to 45. Both had
lost 35 before the first different command. The next ten
minutes cost 25 versus 22. [After that](results/classic_roll_ore_live_losses.csv),
deaths rose from 38 to 117. Of those 117, 69 were moving
and [three were mining](results/classic_roll_ore_live_places.csv).
A burst of 40 in two minutes included 29 killed by
longswords. The workforce on this same map and seat
with five extra draws rose from 88 to 142.

The largest drop in lead was 21,650 on 1681 P2 without
extra draws. Metal rose by 1,862, but the opponent took
in 4,393 more resources and our army had 81 fewer troops
at the common sample. The same side won 41 minutes later
than usual.

## When did the games end?

| Age by minute 150 | Ordinary | Mining | Reached by both | Median minutes earlier in those pairs |
| --- | ---: | ---: | ---: | ---: |
| Copper | 108 | 108 | 108 | 0 |
| Bronze | 101 | 101 | 101 | 0 |
| Dark | 82 | 86 | 80 | 0.48 |
| Middle | 70 | 73 | 66 | 2.39 |
| Renaissance | 32 | 45 | 29 | 5.22 |

At minute 150 Classic had 28 wins and 24 losses with
mining versus 24 wins and 24 losses without. Six wins
came inside the limit and two slipped past it. One loss
moved each way. We verified 105,440 original ticks and
688,649 events across the ten extensions. Afterward
every paired result matched, with **30 wins, 25 losses
and 73 unresolved per side**. Neither set of timeouts
counts as a draw.

## Does the version for play give the same result?

We ran Classic again with the request guard on every
trial, including the three extended mining games. All
[131 comparisons](results/classic_roll_ore_live_verified.csv)
matched across 1,217,359 ticks and 8,129,485 events.
This checks that the request guard leaves these matches
unchanged. A [separate test](CLASSIC_MINING_QUEUE.md)
forces the duplicate request.

We also checked the payment in 1628 P2 with ten extra
draws using the updated simulator. A save made at
5,030,366 ms during the wait for wood matched all 4,643
remaining ticks after reload. The two builds matched
across 10,544 ticks and 75,368 events. With the new
default on both sides in an ordinary game on 1681 the
players paid for seven mining upgrades. The reload there
matched all 4,912 remaining ticks. These are compatibility
checks outside the 16-map estimate.

## Reproduction

Use the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game` in a new directory. Before compiling, apply
[the balance query](../../tools/classic_ai/pilots/recovery/stock-query.patch)
in `src`. Set `exe` to the [profile-guided build](CLASSIC_GUIDED_BUILDS.md#build-notes)
of that modified `7284b8dc55`. Both players use this executable.
The trial uses `paymine` and the queue verification uses
`checkmine`. The final comparison checks the Lua source against
`d0bfe824d1`.

```bash
make_arm() {
    local name=$1
    shift
    local off path patch file
    for off in 00 01 05 10; do
        path="$work/arms/rng$name$off"
        mkdir -p "$path/classic_lua"
        cp "$work/arms/rnghome$off/main.lua" "$path/classic_lua/"
        for patch in "$@"; do
            while read -r file; do
                if [[ ! -f $path/$file ]]; then
                    mkdir -p "$path/$(dirname "$file")"
                    cp "$work/classic/${file#classic_lua/}" "$path/$file"
                fi
            done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
            (cd "$path" && git apply --no-index --whitespace=error "$p/$patch.patch")
        done
        for file in "$path/classic_lua/"*; do mv "$file" "$path/"; done
        rmdir "$path/classic_lua"
    done
}
make_arm paymine roll-mining roll-paymine
make_arm checkmine roll-mining roll-paymine roll-checkmine
for n in {1681..1696}; do
    for s in 1 2; do
        for off in 00 01 05 10; do
            for tag in home paymine checkmine; do
                game "$work/liveore$s" "rng$tag$off" "$n" "$s" 9000
            done
        done
    done
done
game "$work/liveore1_long" rngpaymine10 1681 1 18000
game "$work/liveore2_long" rngpaymine00 1681 2 18000
game "$work/liveore2_long" rnghome01 1681 2 18000
game "$work/liveore2_long" rnghome05 1681 2 18000
game "$work/liveore1_long" rnghome05 1683 1 18000
game "$work/liveore1_long" rngpaymine05 1686 1 18000
game "$work/liveore1_long" rnghome01 1688 1 18000
game "$work/liveore1_long" rnghome00 1696 1 18000
game "$work/liveore1_long" rnghome05 1696 1 18000
game "$work/liveore2_long" rnghome05 1696 2 18000

game "$work/liveore1_long" rngcheckmine10 1681 1 18000
game "$work/liveore2_long" rngcheckmine00 1681 2 18000
game "$work/liveore1_long" rngcheckmine05 1686 1 18000

bank="$work/liveore"
out="$work/finalPaymine"
for s in 1 2; do
    for ((n=1681; n<=1696; n+=2)); do
        python3 -I "$p/copper_confirm.py" score "${bank}$s" "$s" "$n" "$((n+1))" --trial paymine \
            --longer "${bank}${s}_long" > "$work/finalpaymine${s}_$n.csv"
    done
done
python3 -I "$p/copper_confirm.py" join paymine "$out" "$work"/finalpaymine[12]_*.csv --seeds {1681..1696} --controls "${bank}1" "${bank}2"
python3 -I "$p/copper_mining.py" "${bank}1" "$out" --trial paymine --second "${bank}2"
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --roots "${bank}1" "${bank}2"
python3 -I "$p/copper_loss_places.py" "${bank}1" "$out" --second "${bank}2"
python3 -I "$p/copper_surplus.py" "$out" --study paymine "${bank}1" "$out/games.csv" home - --second "${bank}2"
python3 -I "$p/copper_food_losses.py" "$out/food" --study paymine "${bank}1" "$out/games.csv" home - --second "${bank}2"
python3 -I "$p/copper_supplies.py" "${bank}1" "$out" --payments --crews --second "${bank}2"
python3 -I "$p/copper_sorties.py" "${bank}1" "$out" --second "${bank}2"
python3 -I "$p/copper_tower_fights.py" "${bank}1" "$out/games.csv" --second "${bank}2" --out "$out/towers.csv"
python3 -I - "$p" "$bank" "$out" <<'PY'
from collections import Counter
import csv,json,sys
from pathlib import Path
sys.path.insert(0,sys.argv[1])
import copper_mining as mine
out=Path(sys.argv[3])
requests=[]
games=0
for game in csv.DictReader((out/'games.csv').open()):
    if game['policy']!='paymine':
        continue
    games+=1
    s,n,off,cut=(int(game[k]) for k in ('seat','seed','offset','sample_ms'))
    longer=bool(game.get('verified_ticks'))
    d=Path(sys.argv[2]+str(s)+('_long' if longer else ''))/f'rngpaymine{off:02d}'/str(n)
    end=int(game['final_ms'] if longer else game['end_ms'])
    report=json.loads((d/'report.json').read_text())
    assert report['game_ms']==end
    h=mine.History([],[],[],[],Counter())
    for line in mine.LOG.path_lines(d/'game.log'):
        if f' p{s} ' not in line or not ('mining.request ' in line or 'next.cmd research ' in line):
            continue
        head,ms,who,body=line.split(' ',3)
        if head!='EE-AI' or who!=f'p{s}':
            continue
        t=int(ms)
        assert t<=end
        if body.startswith(mine.REQUEST):
            v=mine.LOG.kv(body)
            tech,workers=int(v['id']),int(v['workers'])
            assert tech in mine.METALS and workers>=8
            assert not h.requests or t-h.requests[-1][0]>=300000
            h.requests.append((t,tech,workers,mine.funds(body)))
        elif body.startswith("next next.cmd research "):
            order=mine.tech_audit.ORDER.match(body)
            assert order
            if int(order[2]) in mine.METALS and order[3]=='ok':
                assert order[4]=='none'
                h.payments.append((t,int(order[2]),mine.funds(body)))
    for r in mine.ledger(h):
        if r['request_ms'] is None:
            continue
        during=sum(r['request_ms']<t<(r['paid_ms'] or end) for t in report['epoch_ms'][str(s)])
        requests.append(dict(seed=n,seat=s,offset=off,sample_ms=cut,end_ms=end,
                             extended=int(longer),advances=during,**r))
mine.panel.write(out/'full_requests.csv',requests)
paid=[r for r in requests if r['paid_ms'] is not None]
print(games,'games',len(requests),'special requests',len(paid),'paid',
      sum(r['below_margin'] for r in paid),'below margin',sum(r['advances'] for r in requests),'age changes')
print('Minima',*[min(int(r['after'].split('/')[i]) for r in paid) for i in (0,1)])
PY
python3 -I "$p/copper_mining_once.py" "$bank" \
    "$work/arms/rngpaymine00/research.lua" "$work/arms/rngcheckmine00/research.lua" "$exe" \
    "$out/verified.csv" --seeds {1681..1696} --games "$out/games.csv"
git show d0bfe824d1:data/ai/classic_lua/research.lua | cmp - "$work/arms/rngcheckmine00/research.lua"
cmp "$work/finalPaymine/controls.csv" docs/Ai/results/classic_roll_ore_live_controls.csv
cmp "$work/finalPaymine/games.csv" docs/Ai/results/classic_roll_ore_live_games.csv
cmp "$work/finalPaymine/spread.csv" docs/Ai/results/classic_roll_ore_live_spread.csv
cmp "$work/finalPaymine/influence.csv" docs/Ai/results/classic_roll_ore_live_influence.csv
cmp "$work/finalPaymine/losses.csv" docs/Ai/results/classic_roll_ore_live_losses.csv
cmp "$work/finalPaymine/places.csv" docs/Ai/results/classic_roll_ore_live_places.csv
cmp "$work/finalPaymine/supplies.csv" docs/Ai/results/classic_roll_ore_live_supplies.csv
cmp "$work/finalPaymine/payments.csv" docs/Ai/results/classic_roll_ore_live_payments.csv
cmp "$work/finalPaymine/wood.csv" docs/Ai/results/classic_roll_ore_live_wood.csv
cmp "$work/finalPaymine/sorties.csv" docs/Ai/results/classic_roll_ore_live_sorties.csv
cmp "$work/finalPaymine/pairs.csv" docs/Ai/results/classic_roll_ore_live_pairs.csv
cmp "$work/finalPaymine/results.csv" docs/Ai/results/classic_roll_ore_live_results.csv
cmp "$work/finalPaymine/food/summary.csv" docs/Ai/results/classic_roll_ore_live_food_summary.csv
cmp "$work/finalPaymine/food/food.csv" docs/Ai/results/classic_roll_ore_live_citizens.csv
cmp "$work/finalPaymine/food/paired.csv" docs/Ai/results/classic_roll_ore_live_food_paired.csv
cmp "$work/finalPaymine/research.csv" docs/Ai/results/classic_roll_ore_live_research.csv
cmp "$work/finalPaymine/rates.csv" docs/Ai/results/classic_roll_ore_live_rates.csv
cmp "$work/finalPaymine/metals.csv" docs/Ai/results/classic_roll_ore_live_metals.csv
cmp "$work/finalPaymine/towers.csv" docs/Ai/results/classic_roll_ore_live_towers.csv
cmp "$work/finalPaymine/full_requests.csv" docs/Ai/results/classic_roll_ore_live_full_requests.csv
cmp "$work/finalPaymine/verified.csv" docs/Ai/results/classic_roll_ore_live_verified.csv
```
