# When an army asks for units it can no longer train

On 59608, one request was still asking for **24 Elephant Archers
and 21 War Elephants** after the Middle Ages began. The army had
six Trebuchets and five Pilum. Waiting for a 12th soldier blocked
another land attack order.

## Retirement

Commit `5b507d2ebc` changes how Classic reconciles open positions
with its spending plan. Keep a trainable upgrade first. When a
unit has no registered upgrade, require both the engine's obsolete
flag and an age strictly later than its last legal age to remove
its position. This follows [node_is_obsolete](../../crates/ee_sim/src/tech/tree.rs).
Giving up an order at equality would drop it one age early.
A destroyed stable, a food shortage or a delayed upgrade alone
cannot trigger retirement.

Keep the order of other positions and all soldiers. The usual
accounting releases any excess unpaid requests and the resources
set aside for them. The engine keeps paid orders. Leave command
of the survivors to strategy, including its minimum and home alarm.
The [conversion tests](../../tools/classic_ai/conversion_requests_tests.lua)
check an active line, its final legal age, a missing producer, another
paid class, order stability, a second reconciliation and the ledger.

## Reproduction

Use 59608 in seat one with the [release panel](CLASSIC_RELEASE_CLAIMS.md)
setup, `5303cb261f` in seat two, and the [longer retreat](CLASSIC_RELEASED_RAIDS.md#breaking-contact-on-other-maps)
trial `51f48ecad4` in seat one. The retreat trial is where we
found the failure. For this test both versions use that same retreat.

* `quickledger1518` (`cf8f8de197`) recorded the [composition once a
  minute](results/classic_pace_expiry_request.csv). All 6,685
  simulation checks and 7,725 command and sample records agreed
  with `quickhomeward1428` through minute 95.
* `quickblocked1545` (`d4093ffa29`) logged the
  [costs and reasons for waiting](results/classic_pace_expiry_prices.csv)
  every 30 seconds. All 6,053 checks and 6,951 records agreed
  through minute 86. Costs list food, gold, iron and wood.
* `quickverify1539` (`8b174b274f`) applies the final rule to the
  retreat trial. Its first change to the command or sample stream
  came at 79:41.618 after 5,612 checks and 6,421 records in common.
  All 8,439 checks and 12,516 records through minute 120 also
  matched the exploratory run `quickunfilled1531` (`5a5d576e3d`).
  The exploratory rule used an inclusive age comparison, which is
  unsafe at the boundary. See the [comparison table](results/classic_pace_expiry_proof.csv).

### Why none of the 45 arrived

Each cost 120 food and 80 gold. Their full price came to 5,400
food and 3,600 gold. In 47 paired observations there were 50
deferrals for reserved food, 36 for insufficient food, four for
the producer, two for mining and two for gold. In 17 of the 20
observations with an idle producer, the food reserve blocked the
order. The reasons are per class and sample. They can overlap
with other obstacles on the same turn.

### What changed

| [Order](results/classic_pace_expiry_orders.csv) | Previous | Retire |
| --- | ---: | ---: |
| Request 56 soldiers | 56:11.415 | 56:11.415 |
| Clear 45 impossible positions | — | 79:40.592 |
| Cancel group 16 with eleven soldiers | 82:32.960 | 79:41.618 |
| Form new group 25 | 82:32.960 | 79:43.670 |
| Ready with 30 soldiers | 89:36.698 | 86:26.888 |
| March with 30 | 89:37.724 | 86:55.616 |

The new group was ready 189.81 seconds earlier. The time actually
saved on departure was 162.108 seconds. Distinguish joining a
group from reaching the rally point.

| Since retirement | Own / enemy citizen deaths | Troops | Metal delivered | Military exchange | Adjusted |
| --- | ---: | ---: | ---: | ---: | ---: |
| 10 min, previous | 6 / 5 | 63 | 5,045 | +475 | +993 |
| 10 min, retire | 1 / 2 | 70 | 4,890 | +1,815 | +2,616 |
| 20 min, previous | 7 / 22 | 75 | 10,368 | −305 | +1,563 |
| 20 min, retire | 1 / 83 | 83 | 10,357 | +2,310 | +4,324 |
| End, previous | 9 / 34 | 114 | 22,010 | +1,600 | +5,854 |
| End, retire | 1 / 158 | 117 | 21,676 | +3,660 | +9,234 |

[Both sides at common times](results/classic_pace_expiry_effects.csv)
use the last sample before the intervention for deposits, and the
actual event interval for deaths. Row 300 ends at minute 120 here.
The adjusted exchange uses production during that interval.
An earlier march changes later decisions and random draws. This
selected case demonstrates the failure and the change in timing.
Use separate games to measure how often it helps.

## Other cancellations

On the original 64 games of `2b8e411853` against `5303cb261f`,
122 [cancelled attack orders](results/classic_pace_expiry_aged.csv)
spanned a change in the sampled age. Of these, 80 reported a stall
across 47 games. In 59 of those, the army already had at least its
minimum. The preferred marching strength can be higher. The age
column is zero-based and a change is recorded at the first half-minute
sample. A cancellation alone cannot show which requests expired.

Replay 59608 seat one without the retreat change and take the six
longest waits from entering the Middle Ages by minute 114 to a
stall in that age. These are 59607 and 59625 in seat two and 59632,
59617, 59631 and 59626 in seat one. Through minute 136 compare
`6ac293e400` against the original in the same seat. Independently
check whether a formation can reach its full marching size with
nearby soldiers while keeping a home guard and two siege weapons.

See [the seven replays and transfers from the reserve](CLASSIC_RESERVE_COLUMNS.md).
