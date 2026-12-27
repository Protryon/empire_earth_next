# Replacing a unit just before an advance

On 3085 High, an army spent 3,630 of 4,144 incoming iron on Phalanxes
during [a long fight after the first breach](CLASSIC_FACTORY_QUEUE.md).
The next age would let it replace losses with Pikemen. Can we pay
sooner and still keep troops on the field?

## Two different rules

Both pilots change the standing order inside purchasing. A citizen
order or an immediate defense takes its normal turn first. Only a
quiet field army with at least 24 soldiers including paid recruits
can wait. A current threat or a recent home alert overrides the wait.
There must be an ordered advance with its entire price reserved and
at most 300 estimated seconds remaining at observed income. A missing
resource with no income makes the estimate too long.

Use the live balance after earlier orders on this step. Pass over a
class only when it would draw on the reserve and fail the existing
refill test. Each borrowed resource needs income of at least twice
its price per minute and must recover a minute before the expected
payment. The next slot can still try. A hold takes no resources,
creates no new order and expires at the next five-second review.

* `nearage` checks every class. In [14 pairs](results/classic_replacement_wait.csv)
  it changed eight games. Seven paid sooner. The mean and median
  improvements were 5.2 and 3.8 minutes. But in five Bronze openings
  it held back the Phalanx or Catapult, both still preferred in Dark.
  Just one of those five improved the net lead after removing stored wood.
* `renewline` checks only slots whose preferred class changes in the
  next named era. In Bronze that means the cavalry. In Dark all three
  slots change. From Renaissance to Imperial the cavalry and gun can
  keep training. Industrial has no successor in the table.

## Selected cases

These are discovery samples. [The second screen](results/classic_replacement_line.csv)
includes ten games, eight with a different receipt. On 3063 High one deferred rider saved nine
seconds. On 3085 High the matched advance took 20.4 minutes from the
order, down from 39.3. Each pilot is paired with its own control.
The two samples overlap.

| Change among affected games | All classes, mean / median | Changing classes, mean / median |
| --- | ---: | ---: |
| Minutes to pay from order | −5.2 / −3.8 | −4.7 / −1.8 |
| Standing orders in next ten minutes | −11 / −9.5 | −10.6 / −7 |
| Net lead less stored wood | −4,916 / −470 | +9,095 / −28 |
| Net lead without any wood | −4,020 / −1,020 | +9,127 / +109 |
| Military exchange | +2,273 / +1,358 | +2,962 / −80 |
| Income-adjusted exchange less stored wood | +1,109 / +1,482 | +4,168 / +346 |
| Workers alive | −6.9 / −6 | +6.9 / +2.5 |
| Army alive | −3.1 / −14 | +15.5 / +13.5 |

All eight changed games in the narrower screen paid sooner, including
3065 Low where the control was still waiting at the cutoff. Count
only the observed wait there. Three finished a higher age, five the
same age. Six kept more troops. The army sent 24.9 raids on average
against 25.1. None of these eight games finished by three hours.

The mean lead less stored wood still improved by 4,637 after removing
the best pair, although only four of eight gained. Discounting *all*
stored resources gave +10,745 mean and +9,716 median. Spending on iron,
gold and food rose by 1,323, 1,399 and 1,229 on average. Paid wood
fell by 98. These are separate checks on what the economy delivered.

## Fresh verification

Use the narrower rule by default. In [16 fresh pairs](results/classic_replacement_fresh.csv)
there were 12 exact matches. The remaining four changed the payment
time by 151 seconds earlier on 3565, no difference on 3568, nine
seconds earlier on 3569 and at least 164 seconds earlier on 3573.
On that last map the control had yet to pay by the cutoff. Two of
the four finished a full age higher. All 16 retained their outcomes,
three wins, four losses and nine unfinished per side.

| Change at the common sample | All 16 mean | Active four mean / median |
| --- | ---: | ---: |
| Net lead less stored wood | +1,530 | +6,121 / +3,819 |
| Net lead without wood | +1,576 | +6,303 / +3,145 |
| Net lead excluding all added stock | +1,896 | +7,585 / +8,073 |
| Raw military exchange | +416 | +1,663 / +1,198 |
| Income-adjusted exchange less stored wood | +663 | +2,650 / +2,207 |
| Citizens killed on land | −0.6 | −2.5 / +2 |
| Workers alive | +0.2 | +1 / +0.5 |
| Army alive | +2.1 | +8.5 / +16 |

Every median over the 16 pairs is zero. The top economic gain came
on 3568, which paid for its first affected advance at exactly the
same time. That later gain cannot be attributed to a faster first
advance. Excluding 3568 still gives +2,098 mean adjusted net on the
other three affected maps. It also removes the one large reduction
in citizen deaths. The other three lost three, three and one extra
citizens. The income-adjusted trade improved in all four.

The separate release implementation in `3d361c0ca5` matched all
12,650 recorded ticks per game in the pilot on 3063, 3069, 3073
and 3085. It logs the successor class with the quote. No experimental
toggle is required.

## Measurement

`refill.wait` is a quote before the final idle-producer check. A review
can quote several slots and still buy another unit, or none. On 3085
there were 25 quotes in 12 reviews. On 3066 Low and 3072 High the
narrow rule printed two quotes each and changed no simulation tick.

[refill_window.py](../../tools/classic_ai/pilots/recovery/refill_window.py)
compares the first different accepted standing purchase with a
matching quote for that class and time, then looks back for the same
pending advance in both logs. Stop waiting at the accepted payment
or the common cutoff. Count subsequent standing purchases from that
first difference for up to ten game minutes. Keep the final army,
civilian losses, economy and both exchanges at the common sample.
[Stockpile accounting](CLASSIC_STOCKPILES.md) defines the deductions.

## Replay

The fresh set runs 3560–3575. Use High for 3560, 3563, 3564, 3567,
3568, 3571, 3572 and 3575 and Low for the rest. Compare `latefood`
with `renewline` for this whole set.

Use the [frozen PGO setup](CLASSIC_FRESH_STRATEGY.md#replay) and
`a45d2e32fc` as opponent. Run the listed seeds for 10,800 seconds
from Prehistoric. Even seeds test seat one, odd seeds seat two.
Opening wood of 750 means High and 400 means Low.

`fullcorner` and `lowcorner` are the factory build `072b251fca`.
Apply the campaign patch `nearage` there for the first screen
(`nearhigh` is the same patch with a distinct folder name).
`latefood` is `5fe4077630`, which also has the delayed food search.
Apply `renewline` to that build. The second screen reuses factory
controls only on maps without the extra search. For 3072 use the
newer control. Run the panel separately for each pair of folders
and pass the resulting files together.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/refill_window.py" "$runs" receipts.csv "$first" "$second"
```
