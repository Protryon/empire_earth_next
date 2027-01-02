# Buying a second line during a home attack

Six fighters can die before a second group finishes training. Under a
home alarm, Classic can now spend part of the next age price on a
requested defender while it has fewer than twelve land fighters,
including paid trainees. This raises the previous threshold of six.
It does not set the ordinary army size or force a purchase.

## What can be bought

Only [purchasing](../../data/ai/classic_lua/purchasing.lua) can spend
the reserve. The alarm branch requires the enemy to be stronger, an
active reserve and enough workers for recovery. Existing age and
strategy restrictions still apply. First try a request that can be
paid back by the expected age-up time, then a cheaper alternative.
Only then consider one existing request for a regular land fighter.
The reserve must be the reason for refusal. Protect the food for two
citizens, check the producer and pay the full technology price.
Record `relief.train slow=second` for the added range of six to eleven.
The [queue checks](../../tools/classic_ai/home_reserve_tests.lua)
and [purchasing cases](../../tools/classic_ai/purchasing_tests.lua)
exercise the boundary and the payment.

## Replaying specific attacks

Use the substitution games with `8b98ac7243` from 65301–65316,
65401–65416 and 65501–65516. Keep the original opponent and replace
only the selected seat. Use the same orders as the original until
the first use of the extra allowance. The first different command
coincided with the first new order on all eight changed starts.
The other four matched through the common end. The change tested here
is the purchasing rule in `cf3136ee27` applied alone to that older AI.

Choose six Low defeats with repeated pressure and deferred purchases.
Then examine six High starts with frequent reserve blocks, including
a win and an unfinished game. These starts overrepresent trouble.
Run Low through minute 110, then extend each twelve-fighter game still
open through defeat or minute 260. The four extensions reproduced
their shorter runs exactly. Run High through minute 125.

Each line below sums differences over **changed** pairs. For citizen
deaths, workers and troops, parentheses give the median difference.
Take deaths and resource flows from the last common report before the
first new order. Count the surviving workforce and army at the end of
each window. Spending is deposits less stock growth, so it excludes
wood left in the bank. The last two columns give raw military exchange
and the same measure adjusted for the two incomes.

| Window | Pairs | Citizen deaths | Workers | Troops | Spent | Metal | Raw | Adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Low +10 min | 5 | −39 (−2) | +56 (+3) | +20 (+5) | +5,777 | −342 | +2,000 | +1,771 |
| Low +20 min | 5 | −49 (−11) | +71 (+20) | +51 (+12) | +10,671 | +190 | +930 | +2,505 |
| Low shared end | 5 | −128 (−21) | +189 (+10) | +32 (+1) | +19,399 | +6,675 | −3,215 | +1,641 |
| High +10 min | 3 | +21 (0) | −22 (−4) | +21 (+5) | −222 | +179 | +2,890 | +2,556 |
| High +20 min | 3 | −27 (−15) | +16 (+15) | +4 (+5) | −512 | +201 | +3,215 | +2,039 |
| High shared end | 3 | +84 (+22) | −20 (−10) | −36 (−6) | −2,184 | −2,544 | +3,630 | −9,277 |

All six Low defeats **remained defeats**. In completed minutes the
finish moved from 107 to 129 on 65413 P2 and 113 to 147 on 65506 P2.
The latter reached Bronze at 106 instead of falling in Copper.
65405 P1 gained two minutes, 65505 P2 was unchanged, 65306 P1 lost
six and 65310 P2 lost twelve. High 65412 P1 had 74 additional
citizen deaths and spent 19,648 less by the shared end, despite
gaining 8,620 in raw combat exchange. The longer High result warrants
inspection even with the better twenty-minute defense.

## Why stop at twelve

Also allow fighters thirteen through eighteen on 65405 P1,
65413 P2 and 65506 P2, through defeat or minute 165. In the first
ten minutes after that extra spending, the three together lost 36
more citizens and had 29 fewer workers with no net gain in troops.
At the shared end they lost 177 more citizens, spent 10,541 less
and gave up 3,145 in raw exchange. Only two reached the twenty-minute
comparison. Keep twelve for the broader check.

The independent comparison uses 65801–65816 with the
[rematch settings](CLASSIC_GAME_8_REMATCHES.md). Run `60c0da32a3`
against itself, then substitute `dbfa29e3fa` for each seat separately.
Follow all 48 games to defeat or minute 300. Retain the two resource
splits, worker deaths, military strength, exchange and spending.

[Low checks](results/classic_pace_second_line_low_checks.csv) ·
[Low orders](results/classic_pace_second_line_low_orders.csv) ·
[Low through 110](results/classic_pace_second_line_low_effects.csv) ·
[High checks](results/classic_pace_second_line_high_checks.csv) ·
[High orders](results/classic_pace_second_line_high_orders.csv) ·
[High through 125](results/classic_pace_second_line_high_effects.csv) ·
[Longer checks](results/classic_pace_second_line_comparison.csv) ·
[Finish times](results/classic_pace_second_line_finish.csv) ·
[Extended Low and eighteen](results/classic_pace_second_line_extended.csv)

In the effects files, `minutes=300` marks the last shared sample
regardless of duration. The underlying milliseconds are in `ms`.
`citizens` counts deaths, `workers` counts survivors and `net_income`
measures spending as defined above.

## Combining the changes

Take the two biggest gains in Low survival time and the largest High
civilian loss above. Use the newer controller on both sides with
`60c0da32a3`, then replace one seat with `dbfa29e3fa`. This includes
the mine, barracks and return-fire changes on **both** sides.

* High 65412 P1 never made a new order. Every check matched until the
  130-minute limit. The earlier loss of 74 additional citizens remains
  a risk in the original configuration.
* Low 65413 P2 lost in both, 161 seconds later in the second game.
  Low 65506 P2 hit the limit in both.
* In the two changed pairs Classic had 16 fewer workers and four fewer
  troops at ten minutes, then 17 more workers and five fewer troops
  at twenty. At the shared endpoints it had 36 more workers and 57
  more troops, lost 40 fewer citizens and gained 7,610 in raw exchange
  and 10,587 adjusted for income. Metal deposits rose 3,175 and
  spending fell 955.

Use [first differences](results/classic_pace_second_line_current_checks.csv),
[orders](results/classic_pace_second_line_current_orders.csv),
[both sides](results/classic_pace_second_line_current_effects.csv)
and [finishes](results/classic_pace_second_line_current_ends.csv).
These replays test whether the rule still acts alongside the other
changes. The fresh maps remain the comparison for ordinary play.

## What happened on sixteen new maps?

**Extra defenders bought time. They seldom had enough strength to
turn a loss around.** Keep the paid second line and work on the
imbalance that preceded it. There is little reason here to increase
the limit again.

On 65801–65816 each policy won thirteen games and six ran to the
300 minute limit. No map changed the result of either seat from
its mirror. The [frozen version](results/classic_pace_second_check_score.csv)
was `dbfa29e3fa` against `60c0da32a3`. Its Lua policy is identical
to `cf3136ee27`. All games used the same PGO engine and rules.
Each seed had an unchanged Classic duel and a switch in each seat.
All 48 runs finished without runner errors or drift.

The [first change](results/classic_pace_second_check_reason.csv)
matched a new [paid defender](results/classic_pace_second_check_receipts.csv)
at the same game millisecond in all fifteen affected seats across
thirteen maps. Two affected seats hit the time limit, twelve lost
and one won. Count subsequent purchases separately. There were
169 purchases in the additional range through the common endpoints.

| Time from first change | Seats still comparable | Citizen deaths, before → after | Change in workers | Change in army | Change in military exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Two minutes | 15 | 232 → 194 | +31 | +5 | −985 |
| Five minutes | 14 | 405 → 355 | +52 | +5 | −3,465 |
| Ten minutes | 14 | 795 → 779 | +1 | +15 | +1,695 |
| Twenty minutes | 10 | 1,065 → 1,110 | −41 | +1 | −1,890 |
| Each pair's last shared report | 15 | 2,172 → 2,385 | −54 | −110 | +17,125 |

These are totals for the [affected seats](results/classic_pace_second_check_effects.csv).
Deaths and trades cover the interval. Worker and army counts are
levels at the last report in each window. Keeping only the same ten
seats throughout still gives 38 fewer deaths at five minutes and
45 more at twenty. The early gain is real on that measure. It does
not establish a lasting recovery. Over all sixteen maps including
unchanged pairs, final military exchange improved by 529 on average
and 48 at the median. After accounting for production less stock
growth the gains were 510 and 91. Enemy kills of land workers rose
by 6.7 per seat on average, with a median increase of 5.25 per map. The adjusted
trade alone would miss the workforce losses.

### Where the defense was already failing

Use the same [unchanged duel](results/classic_pace_second_check_before.csv)
for both sides at the alarm. Twenty game minutes before the
purchase, the median affected army had 34 units against 73, with
134 land workers against 168 and 12 gold miners against 24.
By the [last sample](results/classic_pace_second_check_cadence.csv)
before the purchase the medians were 8 against 83 in the army,
92 against 166 workers and still 12 against 24 on gold. Thirteen
of fifteen were behind in age. This is a sample selected for severe
pressure, so the size of these gaps is not an estimate for all towns.

On 65815 P2, the opposing town had already ordered stores by the
gold at (61,78) and (59,67) by minute 36. It worked four full gold
crews while P2 worked two. At the last sample before the new purchase,
P2 had 16,868 food, 1,599 iron and 46 gold. It was still in Dark
against Renaissance. Check the first claim on shared deposits and
the cost of replacing support troops on scarce gold before ordering
more emergency soldiers.

[Games](results/classic_pace_second_check_games.csv) ·
[Order changes](results/classic_pace_second_check_orders.csv) ·
[Paired samples](results/classic_pace_second_check_cases.csv) ·
[Map measures](results/classic_pace_second_check_measures.csv)
