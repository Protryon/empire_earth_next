# How much is surplus food worth to Classic?

**Of 20 comparisons, one negative mean became positive
when surplus food counted for less.** Limiting a guard's
pursuit changed from −320 at full value to +130 at half
and +580 at zero. Three moved in the other direction at
zero. Those were the first half-income limit, emergency
reinforcements and the second test of a direct move home.

The [well-fed repair rule](CLASSIC_FOOD_REPAIRS.md)
has stronger evidence for accepting some additional losses.
It gained on the mean and median map even with all surplus
food removed, and its mean stayed positive on dropping
any one map. Its 62 extra deaths came with 143 more soldiers
and 102 fewer land workers in 32 pairs. Only eight maps
were tested and some of the workforce losses were severe.
Check it on fresh maps before changing Classic.

## Price the food coming in as well as the food going out

The [earlier test](CLASSIC_CITIZEN_VALUES.md) reduced the
cost of replacing a citizen killed by an enemy but gave
full credit for producing food. For this test take the
same 400 pairs plus 64 from the [guard study](CLASSIC_GUARD_AND_RETREAT.md)
and 64 from the repair study. Keep contemporaneous controls
and the same clock on both sides of each comparison.
These 528 pairs reuse maps and controls.

For each player require the following in both versions of
the game, at the last sample strictly before a delivery or
loss.

* The player has reached at least Copper.
* At least eight plots are staffed.
* Five minutes of credited food including fish would pay for
  15 citizens at that player's actual price.

For the stricter stock test require food in hand for five
citizens as well. A player can qualify while the enemy does
not. Requiring both versions of the same player avoids giving
the poorer version full credit while marking down the richer
one. A policy that creates its own surplus in just one game
keeps full value during that interval in both games.

In qualifying periods apply the same multiplier to credited
food and to the food portion of all unit replacement charges.
Keep every other resource at full value. Use nominal charges
for citizens (50), troops, ships and support units, as in
the usual score. Include citizens consumed by upgrades.
Count each player's receipts up to the matched sample in
log order and unit losses through its timestamp. Retain
the observed production, fighting, jobs and results.
These are sensitivity checks. They do not estimate the
AI's actual willingness to pay for a replacement or the
production of an individual missing worker.

## Twenty comparisons

Each column gives the change from ordinary play in our lead
in deposits less unit losses. Positive favors the experimental
rule. The first four values are means. Zero with stock
applies the stricter condition. The last two columns use
zero value under the original condition. The minimum is the
lowest mean after dropping one map. Average draws within maps
before taking a median. A typical map can be unchanged when
most games have no relevant decision.

| Trial | Pairs | Full | Half | Zero | Zero with stock | Median map | Minimum |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Horsemen, first | 16 | +11,019 | +9,121 | +7,223 | +7,625 | +3,835 | +1,241 |
| Horsemen, repeat | 32 | −6,453 | −5,926 | −5,398 | −5,661 | −4,641 | −6,265 |
| Half income, first | 32 | +1,151 | +332 | −487 | −475 | −454 | −1,051 |
| Reinforcements | 32 | +171 | −220 | −610 | −591 | +350 | −1,222 |
| Half income, repeat | 64 | −602 | −486 | −369 | −376 | −358 | −670 |
| Stone, first | 16 | +2,902 | +4,267 | +5,632 | +6,094 | +9,081 | +3,301 |
| Stone, repeat | 16 | −10,470 | −8,687 | −6,904 | −7,547 | −7,198 | −10,422 |
| First move home, first | 16 | +2,415 | +2,264 | +2,113 | +2,133 | 0 | +150 |
| First move home, repeat | 16 | +1,016 | +220 | −577 | −440 | 0 | −2,073 |
| Retire old positions | 16 | +5,088 | +5,260 | +5,431 | +5,448 | 0 | +2,005 |
| Land repairs, first | 16 | +4,095 | +2,570 | +1,045 | +957 | +3,371 | −633 |
| Land repairs, second | 16 | +3,638 | +3,518 | +3,399 | +3,844 | 0 | +2,034 |
| Second tower | 16 | +1,753 | +966 | +180 | +352 | 0 | −691 |
| Tower and repair | 16 | +885 | +1,182 | +1,480 | +1,710 | 0 | −13 |
| Land repairs, third | 16 | −4,138 | −3,441 | −2,744 | −2,561 | 0 | −3,632 |
| Hand Axe | 64 | −1,429 | −1,258 | −1,088 | −963 | 0 | −1,448 |
| Limit pursuit | 32 | −320 | +130 | +580 | +336 | +289 | −292 |
| First move home, current | 32 | +2,423 | +1,679 | +935 | +821 | 0 | −244 |
| Skip repair, well fed | 32 | +2,740 | +2,244 | +1,748 | +1,767 | +1,537 | +973 |
| Skip repair, scarce | 32 | −2,713 | −1,614 | −515 | −674 | −368 | −1,065 |

The [paired data](results/classic_roll_surplus_pairs.csv)
retain deaths, workforce, troops, military trade and each
food correction. The [summary](results/classic_roll_surplus_results.csv)
also gives the median pair, how often the trial was ahead,
the full omission range, and the earlier citizen-only test
with the same paired qualification (`victims`).

## What tipped the pursuit comparison?

Across the 32 pairs the original total was −10,237. On
the common surplus clock the trial delivered 15,924 less
food relative to its opponent. Removing that difference
adds 15,924 to the total. It had 8,100 more food charged
for workers and 5,185 more for military but 400 less for
support. Removing those charges adds another 12,885.
Hence the average improvement is 28,809 divided by 32.

With the stock requirement the half-price result is only
+8. At zero value dropping 1639 changes the ordinary
surplus mean from +580 to −292. The trial lost 394
additional citizens, left 133 fewer workers and 96 fewer
soldiers, and gained 21,755 in military trade. Of the
394 extra deaths, the net increase in periods where both
versions were well fed was 226. The [earlier count of
333](CLASSIC_GUARD_AND_RETREAT.md#does-replacing-citizens-cheaply-rescue-the-rule)
used each game's own food status. Keeping the ordinary
pursuit is still warranted.

With the repair rule the effect runs in the other direction.
The relative increase in food receipts during surplus periods
was 30,721, so ignoring these credits reduces its advantage.
The remaining mean at zero was +1,748 and the median
**pair** was just +2. Of 32 pairs, 16 improved, 8 worsened
and 8 tied. Price alone cannot establish how often a player
would benefit.

## Reproduction

Follow the [citizen comparison](CLASSIC_CITIZEN_VALUES.md#reproduction)
to prepare the first 400 pairs. Put the guard, withdrawal
and two food-conditioned repair overlays under the same
`$work/boundary` with their ordinary controls at
`7284b8dc55`. See the [guard](CLASSIC_GUARD_AND_RETREAT.md#reproduction)
and [repair](CLASSIC_FOOD_REPAIRS.md#reproduction) instructions.
Use the original runs for each study. The script verifies
receipts, list charges, military exchange and net lead
before applying the new prices. It also compares all retained
columns to the three earlier paired ledgers.

```bash
python3 -I "$p/copper_surplus.py" "$work/surplus" \
    --study horses "$work/first" docs/Ai/results/classic_roll_riders.csv ward - \
    --study repeat "$work/early_fresh" docs/Ai/results/classic_roll_rider_again_games.csv home - \
    --study orders "$work/early_fresh" docs/Ai/results/classic_roll_training_games.csv home - \
    --study towns "$work/towns" docs/Ai/results/classic_roll_half_again_games.csv home - \
    --study stone "$work/final" docs/Ai/results/classic_range_funding.csv control bulwark \
    --study mining "$work/recent" docs/Ai/results/classic_range_jobs.csv control breakwater \
    --study withdraw "$work/march" docs/Ai/results/classic_pressure_raidlater.csv control selfplan \
    --study homeward "$work/finals" docs/Ai/results/classic_pressure_checkraid.csv control selfplan \
    --study obsolete "$work/plot" docs/Ai/results/classic_pressure_obsolete.csv control selfplan \
    --study labor "$work/metals" docs/Ai/results/classic_pressure_shore.csv control selfplan \
    --study help "$work/lookoutall" docs/Ai/results/classic_pressure_helper.csv control selfplan \
    --study tower "$work/lookoutall" docs/Ai/results/classic_pressure_post.csv control selfplan \
    --study both "$work/lookoutall" docs/Ai/results/classic_pressure_combined.csv control selfplan \
    --study crews "$work/crewtest" docs/Ai/results/classic_pressure_crewland.csv control selfplan \
    --study axe "$work/early_fresh" docs/Ai/results/classic_roll_axe_full_games.csv home - \
    --study boundary "$work/boundary" docs/Ai/results/classic_roll_boundary_games.csv home - \
    --study slip "$work/boundary" docs/Ai/results/classic_roll_slip_games.csv home - \
    --study fed "$work/boundary" docs/Ai/results/classic_roll_repair_fed_games.csv home - \
    --study thin "$work/boundary" docs/Ai/results/classic_roll_repair_thin_games.csv home -
python3 -I - "$work/surplus" <<'PY'
import csv,sys
from pathlib import Path
d=Path(sys.argv[1])
def records(path):
    with path.open() as f:
        return list(csv.DictReader(f))
def key(r):
    return tuple(r[k] for k in ("study","base","policy","seed","seat","offset","sample_ms"))
prior={}
for label in ("food", "guard", "repair"):
    for r in records(Path(f"docs/Ai/results/classic_roll_{label}_price_pairs.csv")):
        assert key(r) not in prior
        prior[key(r)]=r
pairs=records(d/"pairs.csv")
assert len(pairs)==len(prior)==528
for r in pairs:
    old=prior.pop(key(r))
    assert all(r[k]==v for k,v in old.items())
assert not prior
results=records(d/"results.csv")
assert len(results)==20*6
print("Matched all", len(pairs), "observations to previous ledgers")
PY
cmp "$work/surplus/pairs.csv" docs/Ai/results/classic_roll_surplus_pairs.csv
cmp "$work/surplus/results.csv" docs/Ai/results/classic_roll_surplus_results.csv
```
