# When the last miner leaves

Classic sets aside the whole price of the next age once its
planner requests the advance. If a required resource is short
and has no assigned workers, Classic can spend the savings.
This lets a town fight for access to the missing resource.
In a brief evacuation the same rule can consume half an hour
of mining in one update.

## Spending the other resources

In the [raid experiment on 730](CLASSIC_RAID_TARGETS.md#six-more-maps),
the miners retreated at 74:33. At 75:25.118 the army had
20,694 strength against 8,700 near home. The town paid for a
Prophet, a Priest and five Samsons. Those orders used 650 of
its 669 gold. The request for a sixth Samson failed.

The [replays](classic_pressure_orebuffer.csv) start at 45 minutes.
Compare `dryraid` with the three versions on top of it. The
`control` row used different raid targets and had already
diverged before the withdrawal. For this comparison we need
the same raid, the same attack on our miners and the same
balance before the purchase.

All three changes held only the missing metal and allowed the
other resources to pay for units. In that update the town
still paid for three Spearmen, 13 Macemen and a Copper Frigate.
An accepted training order can still be waiting in a queue.

| 730 P1 through 100 minutes | Reachable raids | Also hold gold |
| --- | ---: | ---: |
| Paid for Bronze | 91:20 | 84:44 |
| Reached Bronze | 92:28 | 85:52 |
| Land citizen deaths, own / enemy | 19 / 17 | 18 / 31 |
| Military deaths | 95 | 81 |
| Workers left | 140 | 141 |
| Army left, own / enemy | 40 / 9 | 42 / 0 |
| Military exchange | −1,675 | +1,465 |
| Net advantage | +3,008 | +7,692 |

The payment moved forward by 396.036 seconds. The original
control reached Bronze at 73:39. The savings explain part of
the delay after changing the raid destination.

## When does holding metal help?

All three experiments require Copper, an active advance,
the full reserve, `claim_needed` and the land economy that
hires against jobs. They restrict purchases using a metal that
is short with no assigned workers.

* `metalbuffer` requires total army strength above twice the
  visible threat near town. This includes troops elsewhere.
* `defendore` requires more strength in soldiers inside the
  town's claim than the nearby threat. It excludes garrisoned
  units. The two strength checks agreed at the first decision
  on 730 and 703. The local check [also delayed a Horseman on
  703](classic_pressure_goldlocal.csv). The two experiments
  finished with the same land loss and delivery totals there.
* `recentore` requires some income from that metal in the last
  60 AI steps. This tries to distinguish a temporary disruption
  from a resource the town cannot get.

The [first three](classic_pressure_metaltime.csv) and
[next five](classic_pressure_retained.csv) tests use the usual
raid rule. We selected games with a release during a fight
or a history of forced withdrawals. Every control missed
Bronze by the cutoff. These games test recovery in difficult
positions. They have little to say about normal Bronze timing.

| Eight positions | Current | Army check | Recent metal income |
| --- | ---: | ---: | ---: |
| Reached Bronze | 0 | 0 | 1 |
| Land citizen deaths, own / enemy | 518 / 95 | 522 / 95 | 509 / 93 |
| Military deaths | 866 | 869 | 831 |
| Workers left | 602 | 587 | 559 |
| Army left, own / enemy | 68 / 695 | 68 / 668 | 78 / 627 |
| Deposits | 208,781 | 206,285 | 208,624 |
| Military exchange | −1,270 | +220 | +1,390 |
| Net advantage | −300,017 | −299,088 | −295,355 |

The army check changed only 703. The income check cost
20 more land citizens across the first three games, then saved
29 in the next five. On 716 the town first held gold with
no army against 11,259 strength near town. It reached Bronze
at 96:45.452. In the same five games there were 25 fewer workers
at the cutoff despite fewer deaths. Losses alone miss the
effect on hiring and the size of the surviving economy.

## When almost all the gold is already there

In 16 new games we looked for accepted commands that spent at
least 65 of a missing metal during an update with a reserve
release. We checked both seats. Five towns did this. Two had
at least three quarters of both metals when their gold crew
left. They illustrate different recovery problems.

* On 745 P2 at 88:33.599, the gold gap was 79. The town had
  1,339 iron and no army. The release spent 1,235 gold out of
  1,241. The normal reservation could have resumed less than
  a minute later if the gold had lasted.
* On 757 P1 at 111:02.276, the town had 1,189 gold and 1,316
  iron. One soldier remained against 117,108 strength in the
  claim. It spent 1,185 gold. The interruption on this mine
  was much longer.

The [initial trials](classic_pressure_paymetals.csv) require
the same full reserve as before and at least 75% of each
metal still on hand. `singlebar` holds only the missing
metal. `twobar` blocks purchases costing either metal.
`quickbar` allows spending the other metal on immediate
defenders when the enemy threat outweighs our army. It
requires a land soldier and a free producer for each unit.
The [follow-up trials](classic_pressure_oregrace.csv) put
a one-minute limit on the latter two rules (`minutebar`
and `armedbar`). This timer begins with the first attempted
metal purchase in the gap. It can protect the advance once.
`minebar` instead checks each missing metal against its own
threshold independently.

| Policy | 745 Bronze | Land losses | Workers / army at 120 | 757 Bronze | Land losses | Workers / army at 139 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Current | 115:20 | 66 | 85 / 24 | — | 167 | 80 / 3 |
| One missing metal | 113:33 | 34 | 117 / 19 | — | 164 | 90 / 0 |
| Both metals | 93:18 | 44 | 107 / 1 | — | 250 | 14 / 0 |
| Allow immediate defenders | 93:09 | 71 | 86 / 1 | 126:34 | 195 | 76 / 1 |
| Both for one minute | 93:18 | 44 | 107 / 1 | — | 214 | 53 / 3 |
| Allow defenders for one minute | 93:09 | 71 | 86 / 1 | — | 199 | 65 / 4 |
| Independent thresholds | 105:12 | 51 | 100 / 0 | — | 220 | 28 / 0 |

The first rule has a hole. On 745 the Priest initially had
to wait. The iron purchases then took the balance below the
threshold and gold spending resumed in the same step. The
independent test removed that interaction. By then the other
metal could still be far short of the price.

Allowing immediate defenders produced two Bronze advances.
In both cases only one soldier survived to the cutoff. On
745 the town had 28 military units at 100 minutes with
`twobar`, then just one at 120. An earlier age is valuable,
but the town also needs to rebuild the army as it begins
saving for the next age. A prolonged blockade remains the
hard case. Protecting both metals there cost 83 extra
citizens. We kept these pilots available for comparisons.

## Paying the garrison during the wait

On 757 P1, Classic first requested Bronze at 58:38 with
four gold and 26 iron. At 70, 75 and 80 minutes there were
no land soldiers. Food grew from 2,698 to 3,333 in that
interval. The first blocked Spearman we observed at 68:50
would have cost 30 food and 30 iron. Three production slots
were free. Gold was likely to take much longer to obtain.

The [earlier defender tests](CLASSIC_RESERVE_DEFENSE.md)
began at Bronze. These three pilots look at **Copper** in
the land economy on four maps where the army dwindled.

* `copperwatch` checks whether an ordinary order for a land
  soldier would dip into the reserve despite being payable
  immediately at an idle producer. It requires a stronger
  visible enemy in the claim, fewer than eight soldiers and
  an advance in progress. It matched every control tick.
* `brassfour` uses the earlier income estimate to buy at
  most four defenders in the age. It counts paid training
  orders toward the four and stops with four military units
  in the field or in production.
* `brassline` uses the same income check and aims for eight
  serving or in training while the threat lasts. It can
  replace casualties. In both pilots a new purchase must
  leave food for a citizen and fit within the estimated wait
  for the slowest resource. Ordinary orders go first.

In the [early windows](classic_pressure_brass.csv), the
[receipt check](classic_pressure_brass_emergency.csv)
matched 60 extra orders from the replenishment rule. The
traces contain 471 half-minute samples across the four towns.
There was no land army at 140 samples in the control, 104
with four defenders and 61 with replenishment.

| Four towns through 102–110 minutes | Current | Four | Replenish |
| --- | ---: | ---: | ---: |
| Land losses / combat deaths | 233 / 221 | 265 / 260 | 196 / 193 |
| Military deaths | 276 | 315 | 371 |
| Workers left | 348 | 273 | 365 |
| Own / enemy army left | 31 / 247 | 42 / 230 | 35 / 205 |
| Deposits | 109,003 | 104,282 | 112,459 |
| Military exchange | +14,315 | +11,835 | +7,230 |
| Net advantage | −139,060 | −148,778 | −139,608 |

None reached Bronze **by the early cutoff**. The control files
extend to 150 minutes, so their later arrival times and results
also appear in the short-window CSV. Use `epoch` and
`last_sample_ms` for the matched comparisons.

We [continued the replenishment test](classic_pressure_brassfinish.csv)
to the end or 150 minutes. [The orders](classic_pressure_brassfinish_emergency.csv)
on 755 rose from 13 to 52. The army could keep replacing
soldiers while the town stayed in Copper. The control
reached Bronze and lived to the time limit. The changed town
fell at 144:47. On 747 defeat moved from 149:28 to 134:16.

| Same four towns, longer follow-up | Current | Replenish |
| --- | ---: | ---: |
| Reached Bronze | 2 | 1 |
| Land losses / combat deaths | 687 / 642 | 719 / 697 |
| Military deaths | 488 | 589 |
| Workers left | 251 | 121 |
| Own / enemy army left | 24 / 430 | 22 / 473 |
| Deposits | 164,383 | 169,603 |
| Military exchange | +35,010 | +16,785 |
| Net advantage | −313,310 | −325,463 |

The early civilian benefit was real in these windows.
It did not last. More deliveries and fewer early samples
without soldiers came with worse military exchanges and a
lost town. Keep the standard production rule. The time the
barracks spent idle still deserves attention when workers
cannot return to a mine.

## Reproduction

Use [the second set of raid controls](CLASSIC_RAID_TARGETS.md#reproduction)
with the `save298` runner, release simulator `d2a10c3159`,
`set_base 1bf0016232` and the linked Bash helpers. Use a
separate `work/saves` directory for each simulator and base
if it would otherwise contain the same seeds.

```bash
games=()
play_window orebuffer 730 1 45 100 drymetalbuffer dryraid dryrecentore drydefendore
results orebuffer
games=()
for spec in "737 108" "739 112" "741 105"; do
    read -r seed end <<< "$spec"
    play_window restock "$seed" 1 45 "$end" metalbuffer recentore
done
results metaltime
games=()
for spec in "703 1 116" "704 2 122" "713 1 105" "716 1 110" "717 2 113"; do
    read -r seed seat end <<< "$spec"
    play_window goldtest "$seed" "$seat" 60 "$end" metalbuffer recentore
done
results retained
games=()
play_window goldtest 703 1 60 116 defendore
results goldlocal
```

For earlier seed numbers outside 729–744 the commands above
make new saves. Use an empty `$work/saves/selfplan` for these
five games so earlier runs of 713, 716 or 717 cannot supply
the wrong installation.

For 745–760 use [the newer setup](CLASSIC_RAID_TARGETS.md#replaying-the-full-games)
with `e362e762cc` and `set_base c497ad81fa`. Only the trial
seat's unit manager changes. `results` is the helper defined
on the raid page. These are short experiments from the
verified 45-minute saves. Full control games last up to
150 minutes.

```bash
for kind in paymetals oregrace; do
    policies=(singlebar twobar quickbar)
    if [[ $kind == oregrace ]]; then policies=(minebar minutebar armedbar); fi
    games=()
    play_window bars 745 2 45 120 "${policies[@]}"
    play_window bars 757 1 45 139 "${policies[@]}"
    results "$kind"
done
lua "$p/ore_reserve_tests.lua" "$work/scripts"

for kind in brass brassfinish; do
    games=()
    for spec in "745 2 110" "747 2 102" "755 2 102" "757 1 108"; do
        read -r seed seat end <<< "$spec"
        if [[ $kind == brass ]]; then
            play_window brass "$seed" "$seat" 45 "$end" copperwatch brassfour brassline
        else
            play_window brassfinish "$seed" "$seat" 45 150 brassline
        fi
    done
    results "$kind"
    python3 -I "$p/emergency_orders.py" "${games[@]}" >"$work/${kind}_emergency.csv"
done
```
