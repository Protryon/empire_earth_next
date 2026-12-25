# Getting the first two siege weapons to the fight

On 1975 in seat two, a large attack left for a fortified town
without siege. A Basilisk was available. The order, issued in
the Middle Ages, still called for Trebuchets. With the Basilisk
in the party, losses in the first five minutes fell from 19 to
three, and the party killed 16 citizens instead of seven. This
one case prompted a check of every unfilled slot.

## Departure rule

For a large attack on a fortified town, Classic can still request
roughly one ranged engine per six members, up to six. It checks
the roster before deciding whether to cancel the open requests
and march early.

* This applies to normal job-based land games from Bronze through
  Industrial. The group must have spent three minutes waiting and
  have at least 12 current members outside transports and buildings.
  A group already fighting, or a town with a visible armed enemy
  nearby, keeps the original defense rules.
* With fewer than two ranged engines outside, allow the usual
  recruitment step to pick up an exact match. Wait until at most
  four minutes on that clock if a matching weapon is in production.
  Only requests already sent to the production manager qualify.
* At release, each remaining requested slot can take an unassigned
  engine of the same type or from the same or a later age. An engine
  can belong to only one group. A third or fourth weapon can join
  immediately. It cannot extend the wait.
* The 30-second physical gathering period is separate. A delayed
  departure can cost more than a minute in the field. A group which
  never qualifies for early release keeps its ten-minute deadline.

The departure rule itself makes no purchases. Waiting lets the
normal recruiter keep working. In the log, `army.wait_gun` gives
the first reason for waiting (`paid` or `free`). `battery.join`
records a weapon added at release. `army.roster` lists the actual
departure and `army.swap` follows upgrades during the mission.

## Where the guns went

We added an observer at the request, cancellation and gathering steps,
then matched the logs to the [departure roster](CLASSIC_ARMY_MARCH.md).
The [slot table](results/classic_siege_muster_slots.csv) covers the
second seat on 1961, 1975, 1976, 1981 and 1982, with and without
the [land recruit change](CLASSIC_LAND_RECRUITS.md). All ten
observer games repeated every simulation tick and every other log
event for both players.

Of the Bronze and later attacks that left after asking for siege,
**36 of 36** still had an unfilled siege request at cancellation.
They requested 203 weapons altogether and took 45 on the march.
Twelve parties left with none. At cancellation 33 of 36 had an idle
producer, but a producer can be missing resources or serving a
request for an obsolete class. These counts overlap and cover only
five maps. The next question is how often other purchases consumed
the resources needed for the first pair.

* Three parties had paid for a matching weapon that was still in
  production. On 1976 the ten-minute deadline expired with three
  Basilisks in the factory queue. Extending the early muster would
  have made no difference there.
* On 1975 a party was still asking for Trebuchets when a free
  Basilisk was available. It left with 21 soldiers and no siege.

The [fight table](results/classic_siege_muster_fights.csv) identifies
each group and the units that joined, left or stayed. It uses two
clocks. The order clock starts at the first change, charging the delay
to the new policy. The departure clock gives each party five
minutes in the field. On 1971 we used 90 and 45 seconds respectively
to stay within the cutoff. Earlier pilots relied on IDs at departure. The
[upgrade check](#following-soldiers-through-upgrades) follows
changes to those IDs for the final rule. The group's wall and
tower orders are independent of individual IDs.

## What went wrong with a longer wait

The first version (`groupBattery`) could wait for up to four weapons,
even after the escort had shrunk. Seven of the 28 Low comparisons
changed an order. On 1981 the first change took a 12-person party
to 14 members. Both attacks lost everyone. On 1974 it waited to
go from three guns to four. The longer [game records](results/classic_siege_muster_games.csv)
include both cases.

Next, `escortRatio` limited the extra wait to one gun per six members
outside buildings, up to four guns. That left 1974 unchanged and
left the smaller party on 1981 alone. It still held a later attack with
23 members for a third Catapult.

In [24 paired runs](results/classic_siege_muster_draws.csv) covering six
changed decisions, the difference in net lead averaged +2,260 with a
median of +1,966. Fifteen pairs improved. The average number of
citizen deaths fell by eight, with a median change of zero. On
1981 all four longer comparisons lost ground on military exchange.
The median change was −25,670. Both sides of every pair lost the game.
A group with two guns had already killed six citizens and destroyed
a building before dying. The extra gun and rider cost more and
did no better on either count.

The [assembly records](results/classic_siege_muster_staging.csv)
explain one risk. The third Catapult on 1981 was at (70,56) with
no escort within four tiles. Eighteen were within four tiles of
each of the other two. The extra gun died after 39 seconds. The
factory was 18 tiles from the rally point. Distance alone is a poor
test. On 1982 in the second seat a gun from 25 tiles away reached
the wall, survived and dealt 3,379 damage in its first five minutes.

## Test on a new wall

On the four new maps (1985–1988, both seats), only 1988 in the
first seat changed an order with `escortRatio`. The 13-member
attack took a second Catapult and left one update later. In the
original run the extra fire raised five-minute damage from 5,308
to 12,188, but citizen kills went from five to zero.

Across four draws the two-gun party reported a visible opening
every time, between 401 and 426 seconds from the decision. The
one-gun party reported none. It could abandon the wall and kill
troops elsewhere. All four new runs did worse on five-minute
military exchange. Three also finished behind on net lead.

`--follow 900` tracks the first volley on a wall or gate, distinct
wall targets, successful enemy repair commands on those structures
before the first opening, the opening itself and the first volley
against a guard tower. The window ends at the earlier of the paired
sample and 15 minutes from the original order. A blank time means
no such event in that window. Observing a gap does not prove our
battery destroyed the wall. Repair commands alone cannot establish
how much health was restored.


## Why just the first pair

We tested two changes on their own. `newerEngine` gave the
Trebuchet slot on 1975 to a free Basilisk. `paidEngine` waited for
a paid Catapult on 1982 in seat two. The delivery lead after
replacement costs rose by 1,966 and 5,837 respectively. In the
second case, our town lost 25 fewer citizens to combat. This
prompted a larger test.

An attempt to bring a distant gun into the formation during the
30-second gathering phase (`gunRecall`) made some later battles
better. Across eight repeats on 1981 and 1982, the five-minute
military exchange from the order improved eight times. On 1981,
all three guns and the entire escort still died in every run.
The advantage at the end improved six times, with a median gain
of 16,449. On 1982 one win became a timeout and two games became
wins. We are testing that move separately because it can apply
to groups that have all their weapons already.

The next comparison kept the wait for paid weapons in both
versions. `pairDirect` takes a free matching weapon immediately.
`marchPair` lets the normal recruiter claim an exact match,
which can delay departure by an update. It still picks up a
newer weapon for an obsolete order at release. In eight selected
comparisons against the same control, the net lead rose by 1,403
in total with the direct pickup and 7,423 with the regular one.
Exchange fell by 2,120 in the first and rose by 2,275 in the
second. Only the second went to the wider comparison.

## What happened to the attacks

The six changed departures in the first 36 comparisons include
both sides of 1982, so they cover five maps. In each case we
[repeated the first different order](CLASSIC_ROLL_PROTOCOL.md)
with zero, one, five and ten extra random draws at the same
update on each side. Repeats share a game history. A repeat can
produce the same battle when the random draw does little.

**Every changed departure gained one gun** across these 24 pairs.
In 1977 an understrength party actually went from eleven members
to nine as it gathered, despite adding a second Catapult. The
number at release and the number that survive to march can differ.

| First clash, across 24 pairs | Original | First pair | Original from departure | First pair from departure |
| --- | ---: | ---: | ---: | ---: |
| Engines present | 12 | 36 | 12 | 36 |
| Party deaths | 246 | 68 | 246 | 116 |
| Of those, killed by guard towers | 75 | 20 | 75 | 40 |
| Engines lost | 4 | 12 | 4 | 12 |
| Enemy citizens killed | 60 | 122 | 59 | 122 |
| Buildings destroyed | 11 | 24 | 11 | 24 |
| Military exchange | +8,560 | +14,960 | +8,560 | +16,640 |

The first two columns start on the order clock. A delayed group
spends less time in contact. The last two allow the full time
after marching, subject to the shorter 1971 observation. Consider
both when interpreting the casualties.

On 1982 in seat one, the first Trebuchet accompanied 34 other
members. Only four died by five minutes from the order, compared
with 30 previously. The group destroyed three buildings, up from
none. In seat two the wait cost 47.2 seconds before the march.
The party with two Catapults killed 12 or 13 citizens and destroyed
three buildings. With just one Catapult, the counts were four to
seven citizens and one or two buildings. It lost a gun in all four
repeats with the extra Catapult.

| Town at the shared sample, change per repeat | Mean | Median | Increases | Decreases |
| --- | ---: | ---: | ---: | ---: |
| Workers | +6.0 | +0.5 | 12 | 3 |
| Army | +3.9 | 0 | 10 | 9 |
| Our citizen deaths | −6.8 | 0 | 6 | 10 |
| Enemy citizen deaths | +0.8 | 0 | 10 | 10 |
| Delivered resources | +602 | +15 | 13 | 7 |
| Military exchange | +610 | +230 | 14 | 9 |
| Net lead | +2,338 | +2,036.5 | 16 | 8 |

One repeat in seat two on 1982 contributed +27,243 of the +56,103
total. Removing both seats on 1982 leaves +10,776 in 16 comparisons.
The result depends on the particular attack. On 1988 three of four
repeats finished behind even though a passage opened every time.


## Following soldiers through upgrades

On 1988 the original accounting found only one dead member of the
two-gun party after 15 minutes. Thirteen more had changed unit ID
as their classes upgraded. We added `army.swap` to both scripts
and verified identical simulation ticks and identical other events
for both players. The [corrected ledger](results/classic_siege_muster_upgrades.csv)
maps all known IDs back to the member who marched. It can attribute
a hit before the next roster update and a projectile still in flight
from an earlier ID. The `upgrades` column counts all known ID
changes for each party in the log, including after the sample.

Replaying all 48 games with that log reproduced every other event
and tick. Following upgrades left the first clash table unchanged.
At the longer cutoff it added 41 deaths and 31 citizen kills to
the four repeats on 1988. The table below shows the unperturbed
game, with the corrected counts.

| From the original order on 1988 | One Catapult | Two Catapults |
| --- | ---: | ---: |
| Gun damage by five minutes | 187 | 11,622 |
| Citizen kills by five minutes | 5 | 0 |
| Citizen kills by 15 minutes | 5 | 12 |
| Military exchange by 15 minutes | +1,260 | +3,180 |
| Members killed by 15 minutes | 13 of 13 | 14 of 14 |

The extra fire opened a passage and let the attackers hit the next
tower. Both groups were wiped out. The two-gun policy still gave up
8,356 in net lead across the whole game at the 9,000-second sample.
The local gain and the later loss answer different questions.
Counts of overall casualties, deposits and military losses never
used group IDs.

| Up to 15 minutes from the order, 24 pairs | Original | First pair |
| --- | ---: | ---: |
| Party deaths | 339 | 297 |
| Of those, killed by guard towers | 88 | 147 |
| Engines lost | 10 | 28 |
| Enemy citizens killed | 78 | 162 |
| Buildings destroyed | 40 | 37 |
| Military exchange | +8,490 | +35,610 |

Twelve of the 24 pairs ran for the full 15 minutes after the order.
The rest stop at the common sample, about 104, 535 or 595 seconds
after the order. The 300-second rows in the upgrade ledger use this
same cutoff and therefore include a few more seconds on 1971 than
the 90-second first clash table.

Seat one on 1982 accounts for 52 of the 59 additional tower kills.
In each repeat the party with the Trebuchet destroyed three buildings,
including one tower. In the unperturbed game the next tower took five
hits and recovered to full health while the Trebuchet switched to
mobile targets. A Cataphract killed the gun. All 35 died in each
repeat. That reversal after the fifth minute makes this a useful
test for holding position during a sortie.

## Both seats and longer games

We played both seats on 1956, 1961, 1971–1978 and 1981–1984
on Low, followed by 1985–1988. These games compare against
`fieldLine`. We reserved 1989–1992 for a further test of the
final rule. Each game started in Prehistoric. Every pair shares
its map, civilizations, opponent and opening. Numbers are totals
of paired differences through the last common sample up to
9,000 seconds.

| Games started in Prehistoric | Pairs | Different orders | Workers | Army | Our citizen deaths | Deliveries | Military exchange | Net lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First 14 maps | 28 | 5 | +72 | +5 | −58 | +5,145 | +5,745 | +15,779 |
| Next four | 8 | 1 | +11 | −29 | +11 | +254 | −3,470 | −8,356 |
| Reserved four | 8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| All 22 | 44 | 6 | +83 | −24 | −47 | +5,399 | +2,275 | +7,423 |

The mean gain in net lead was 169 per comparison. The median
change was zero for every column. All eight reserved pairs produced
identical simulation ticks. These results show how seldom the
decision arose. No win, loss or timeout changed by 9,000 seconds.

Worker and army numbers are the counts at that sample. Citizen
deaths count land workers killed in combat. Deliveries are actual
loads at drop sites. Exchange subtracts our military losses at
replacement cost from the opponent's. Net lead takes the difference
in the players' deliveries less their difference in unit losses,
including workers. Neither measure prices a building or the
production lost when a worker dies.

We also let eight selected games run up to 18,000 seconds. Four
wins remained wins. Classic finished about six minutes earlier
on 1975, 45 minutes earlier on 1982 in seat two, five seconds
later on 1971 and seven minutes later on 1988. In seat one on
1982 a loss became a timeout. The three other losses remained
losses. This panel includes two controls that played out the
same way on 1974 and 1981. Limiting the wait to two guns avoided
the earlier loss from adding a third on 1981.

Across the eight longer comparisons we had 79 more workers and
88 fewer soldiers at the common samples. Our citizens suffered
111 fewer combat deaths and the opponents suffered 197 more.
Deliveries rose by 26,484 and military exchange by 5,900.
Net lead increased by a mean of 6,691 and a median of 4,273.5.
The gain on 1982 in seat two (+36,544) accounts for over half
of the total (+53,524). On 1988 we lost 19,696 of the lead and
still won. These eight comparisons revisit the same maps and
openings used for development.

## Reproduce one decision

Use a clean checkout of `5fcd0c5805` as the working directory.
Set `report` to the absolute path of the checkout with this report,
`out` to an empty absolute directory and `sim` to the profile-guided
[duel simulator](CLASSIC_BARRACKS_RECOVERY.md) with SHA-256
beginning `c43b19697b56`. The private seat has the same barracks
change and a zero-draw Copper marker for both strategies. The
opponent stays on the base version. Later shoreline work is absent.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
arms="$out/arms"
banks=("$out/seat1" "$out/seat2")
mkdir -p "$arms"/rng{fieldLine,marchPair}00 "${banks[@]}"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$arms/rngfieldLine00/main.lua" 0
git show 3f6cc978d7:data/ai/classic_lua/units.lua > "$arms/rngfieldLine00/units.lua"
patch -s -F0 -o "$arms/rngfieldLine00/army.lua" data/ai/classic_lua/army.lua \
    < "$p/escort_trials/fieldLine.patch"
cp "$arms"/rngfieldLine00/{main,units}.lua "$arms/rngmarchPair00/"
patch -s -F0 -o "$arms/rngmarchPair00/army.lua" "$arms/rngfieldLine00/army.lua" \
    < "$p/escort_trials/marchPair.patch"
run_army() {
    local tag=$1
    python3 -IB tools/classic_ai/local_duel.py "$out/seat2/$tag/1975" \
        --exe "$sim" --seed 1975 --seconds 9000 --random-civ \
        --candidate "$arms/$tag" --candidate-seat 2
}
for tag in rngfieldLine00 rngmarchPair00; do run_army "$tag"; done
printf 'seed,seat,offset\n1975,2,0\n' > "$out/starts.csv"
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/starts.csv" "$out/games.csv" \
    --baseline fieldLine --trial marchPair --modules army.lua --replace-orders
draw_args=("$out/games.csv" "${banks[@]}")
python3 -IB "$p/decision_rolls.py" "${draw_args[@]}" --prepare "$arms"
for n in 1 5 10; do
    for arm in fieldLine marchPair; do run_army "rng${arm}At8465471R${n}00"; done
done
python3 -IB "$p/decision_rolls.py" "${draw_args[@]}" --score "$out/draws.csv"
for n in 0 1 5 10; do
    tail=00
    if ((n)); then tail=At8465471R${n}00; fi
    for arm in fieldLine marchPair; do
        before="$arms/rng${arm}${tail}"
        after="$arms/rng${arm}Swap${tail}"
        mkdir "$after"
        cp "$before"/{main,units}.lua "$after/"
        patch -s -F0 -o "$after/army.lua" "$before/army.lua" < "$p/escort_trials/swapCrew.patch"
        run_army "${after##*/}"
    done
done
for clock in order departure; do
    opts=()
    if [[ $clock == order ]]; then opts+=(--from-order); fi
    python3 -IB "$p/assault_draws.py" "$out/draws.csv" "${banks[@]}" --group 52 \
        --follow 900 --swaps "${opts[@]}" > "$out/$clock.csv"
done
```

The games table lists the first different order in milliseconds for each comparison.
Substitute its seed, seat, clock, policy and group in the example.
For 18,000 seconds use separate roots and pass `--seconds 18000` to
the duel, counterfire and decision commands. Use `--seconds 90`
and `--seconds 45` on the assault command for the two short
observations on 1971. The probe patches in
[escort_trials](../../tools/classic_ai/pilots/recovery/escort_trials/)
are relative to these versions of `army.lua`.

| Base | Patch |
| --- | --- |
| Original | `fieldLine`, `lineEscort`, `batteryHome`, `paidEngine` |
| `fieldLine` | `newerEngine`, `paidEngine`, `groupBattery`, `escortRatio`, `marchPair`, `pairDirect`, `batteryHome`, `whereFoot`, `swapCrew` |
| `lineEscort` | `staffGuns`, `staffPair` |
| `staffGuns` | `shopTrace` |
| `escortRatio` | `gunRecall`, `whereFoot`, `swapCrew` |
| `staffPair`, `marchPair` | `swapCrew` |

`freeFoot` uses the original army with the updated units script.
`paidField` applies `paidEngine` directly to that original army.
`batteryHome` and `whereFoot` add the events read by
[battery_slots.py](../../tools/classic_ai/pilots/recovery/battery_slots.py)
and [staging.py](../../tools/classic_ai/pilots/recovery/staging.py).
`shopTrace` adds the factory location and position in the queue.
`lineEscort` includes the recruit log missing from `fieldLine`.
With that log enabled, `staffGuns` implements `escortRatio` and
`staffPair` implements `marchPair` with a message at the first wait.
Adding `swapCrew` to `staffPair` yields the default script.

We checked that the combined logs preserved every tick and other
event in eight games. Five further duels ran the complete installed
scripts in both seats, without a Copper marker or private policy.
They used 1975, 1981, 1982 and 1988 on Low, plus the
[game five starting conditions](CLASSIC_GAME_5.md) on High. All
reached the 9,000-second cap. The logs showed two waits, one gun
taken at release and 131 changes of unit ID. This checks integration,
with no claim about win rate against the human player.
