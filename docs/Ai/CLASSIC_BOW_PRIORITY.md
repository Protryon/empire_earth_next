# What a standing archer order changes

The [four-town pilot](CLASSIC_BOW_SCREEN.md) favored building a
screen before a raid reached the town. It used the standing cavalry
slot for the latest available bow when an archery producer was free
and at least eight soldiers were already out. The next question was
whether the gain held across early wins and late defenses.

## First test across both panels

In [32 paired starts](results/classic_bow_priority.csv),
`bowready` changed 19 games. Classic went from 11 wins, 12 losses
and nine time limits to ten wins, 14 losses and eight limits. All
paired medians in the following table were zero. The entries are
means across the full panels including repeats.

| Trial minus control | First 16 | Both seats on eight fresh maps | All 32 |
| --- | ---: | ---: | ---: |
| Workers | +8.8 | −5.0 | +1.9 |
| Army | +0.2 | +2.5 | +1.3 |
| Civilian combat deaths | +2.0 | −5.6 | −1.8 |
| Military exchange | +185 | −518 | −167 |
| Income-adjusted exchange less stored wood | −167 | −1,726 | −946 |
| Lead less stored wood | +1,363 | −3,705 | −1,171 |
| Lead excluding wood | +1,366 | −2,628 | −631 |

Twelve games improved the lead excluding wood and seven lost
ground. Large setbacks mattered. On 3925 seat two a town which
had 107 workers at timeout lost with one left. On 3927 seat one
a timeout also became a loss, but both towns under comparison had
already lost their workforces by the final sample.

[After the first difference](results/classic_bow_priority_windows.csv)
the full ten-minute windows showed 8,490 better aggregate exchange
and 24 more civilian deaths. In 18 complete twenty-minute windows
exchange improved 21,850 and civilian deaths fell by 19. In those
windows [archer purchases](results/classic_bow_priority_orders.csv)
rose from 90 to 342 and their recorded military kills from 65 to
154. The fresh games contributed 84 of those 89 extra kills but
only 2,300 of the additional exchange. A different unit landing
the last shot need not change who wins the fight.

## When the range cannot fill the order

In three games the first different payment was actually for a
Phalanx or Pikeman. The substitution changed the affordable total
and displaced the usual accounting for living and paid troops of
earlier generations. In Middle Ages the `refill.wait` message even
named a Royal Cuirassier as the next class for a Longbow. Those
two classes shared a slot only in this experiment.

The [next pilot](results/classic_bow_priority_fallback.csv)
prices the alternative plan, tries the archer and falls through
to the ordinary three roles if that fails. It names the next bow
class, or the gun infantry line at Renaissance. Compare both the
original and `bowready` with this `bowfirst` rule on 3875, 3877,
3887 and 3885. Against the original, [each first change](results/classic_bow_priority_fallback_orders.csv)
bought a bow. At ten minutes [exchange](results/classic_bow_priority_fallback_windows.csv)
was up 3,215 in total and civilian deaths fell by ten. By twenty
minutes the changes were +6,825 and −68. At the shared end military
exchange and the lead excluding wood each improved on all four.
Against `bowready` the lead changes were +74,615, −20,854, +340
and zero. These four comparisons share maps with the earlier test.

The first bow on 3875 left just eight wood in stock. A second
pilot reserved the wood cost of a granary before buying the bow
on three wood-poor starts, 3873, 3875 and 3876. It changed two
and did not recover the lost win. The army was quite different
at the 210-minute limit.

| 3875 | Our workers | Our army | Enemy workers | Enemy army |
| --- | ---: | ---: | ---: | ---: |
| Original, won during minute 204 | 217 | 109 | 0 | 1 |
| Replace the cavalry slot | 164 | 93 | 135 | 161 |
| Restore the normal fallback | 173 | 104 | 8 | 1 |
| Also reserve granary wood | 172 | 183 | 10 | 1 |

In the third game a force of 48 withdrew with 41 left and fifteen
times the local enemy strength. The test for losing 40% of its
original strength can trigger even when a force remains much
stronger. Check this decision before blaming the purchase for
every failed finish.

## Reproduce

Use [the same two schedules](CLASSIC_RELIEF_POSTS.md) with
`nearhull` and `hullswap` at `7fff29b408` as the controls. Apply
[bowready](../../tools/classic_ai/pilots/campaign/bowready.patch)
for the trial on both schedules, called `readyswap` on the second.
Use [bowfirst](../../tools/classic_ai/pilots/campaign/bowfirst.patch)
on the original for the fallback comparison. Apply
[bowwood](../../tools/classic_ai/pilots/campaign/bowwood.patch) on
top of that for the wood test. Keep each comparison in a separate
input panel for [the two reports](CLASSIC_BOW_SCREEN.md).
Each window starts at the corresponding report's first change.
