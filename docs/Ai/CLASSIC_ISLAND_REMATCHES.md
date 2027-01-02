# Island rematches before game 9

The first island changes put more metal in the town and more troops
in the field. Most games still ran out of time. The largest immediate
obstacle to an attack was the approach to a defended shore. Even when
soldiers landed, very few brought artillery.

## Match setup

On each of 16 Prehistoric maps, run one mirrored match with the
[game 8](CLASSIC_GAME_8.md) policy `e01b328c62`. Change one seat at a
time to `e19bc70823`, including its versions of groups, tactics and
navigation. This puts the two policies directly against one another
in both seats. All 48 matches use the same profile-guided simulator,
before the [game 9](CLASSIC_GAME_9.md) fixes. The earlier policy
supplies its own opening, spending and army rules.

Use Medium difficulty with balanced Classic, Standard High or Low
resources, default population and 300 game minutes. The lobby has
`cheats=none`, 100% costs, no extra resources and the same Classic
permissions (`sees_all` and `fills_garrison`) in both seats. Check the
setup, map, civilization, upgrades and unchanged opponent scripts.
All 32 variations match their mirror's first unit and RNG checksums.
AI state can already differ on that first record.

Of 32 direct games the newer policy won three, lost none and left
29 open. Both wins on Large Islands were on 67201. The third win
was on Small Islands, 67208. These are two winning maps. A five-hour
limit with few finishes gives little precision about the win rate.

## Comparing the same seat

[Results by seat](results/classic_pace_island_rematches.csv) pair the
candidate with its own seat in the original mirror. Compare at the
latest common sample of each pair. Group the two differences per map
before reporting mean and median. The totals are over 32 comparable
seats on each side. Army includes warships.

| Measure | Previous | Candidate | Mean change per map | Median | Maps improved |
| --- | ---: | ---: | ---: | ---: | ---: |
| Gold and iron delivered | 2,120,689 | 2,391,217 | +16,908 | +19,276 | 13/16 |
| All deliveries less final stock | 5,409,465 | 5,298,078 | −6,962 | −21,889 | 7/16 |
| Army | 4,984 | 8,346 | +210 | +254 | 14/16 |
| Land citizens killed in combat | 3,392 | 1,180 | −138 | −95 | 13/16 |
| Military exchange | +210 | +407,250 | +25,440 | +29,450 | 13/16 |

Metal increased 10.6% on Large Islands and 15.4% on Small Islands.
Food deliveries fell 7.0%, wood 12.0% and stored wood 10.9%.
The 2.1% drop in deliveries less stock includes those changes.
The same starting balances cancel in the difference. Land workers
at the paired samples fell from 6,946 to 4,697. On Small Islands the
drop in combat deaths was uneven, with eight seats losing more
workers and seven losing fewer. The large gains came from avoiding
some very destructive attacks.

Raw exchange measures enemy military losses less our losses at list
price. The improvement mostly came from reducing our losses
(1,439,575 → 1,008,200). Enemy losses also fell slightly
(1,439,785 → 1,415,450). The [income-adjusted measure](../../tools/classic_ai/exchange.py)
improved in 21 of 32 seats. Both measures can look good when the
army never sails.

## Why the army stayed home

The new policy reported 422 main-army crossing attempts. It rejected
226 guarded approaches, recorded 48 waits ending without transports
and 26 failures to find a boarding shore on the correct island. Only
89 trips delivered troops. Small opportunistic raids and workers use
different orders and are outside those 422 attempts.

[Artillery by seat](results/classic_pace_island_batteries.csv) follows
the purchase and the march. Every seat requested a siege factory and
30 logged a site, which does not establish completion. Just six seats
placed a total of 12 successful ranged siege training orders by the
paired samples. The median first payment among those six was at
minute 135. The march log shows 11 gun appearances and the arrival
rosters contain **one** ranged siege unit among 1,522 soldiers.
Classify [ranged siege](../../tools/classic_ai/artillery.py) by class
on the arrival roster or last recorded upgrade. Siege infantry count
separately. The four time columns in the artillery table use game
milliseconds with zero for a missing event.

Of 1,486 arrivals followed for five minutes, 1,214 died and 550 were
killed by guard towers. First test whether the town can buy guns,
assign them to an outbound group and make room aboard. Test breaking
the coastal defenses separately. Loosening the landing rule alone
would send more groups into that fire.

## Repeat arrivals

In the old mirror on 67206, seat two reported crossing after crossing
with the same group and objective, often unloading twelve soldiers
and immediately boarding again. A total over those orders would
credit a new army each time. The [crossing reader](../../tools/classic_ai/crossings.py)
now distinguishes two questions.

* `visit` counts successful trips to this objective by the same group
  and player. `reports` and `raw_troops` retain all of them. For
  `landings` and `troops` take only the first. Old reports then
  fall from 1,239 to 178, with reported troops falling from 16,977
  to 3,702. A first trip can still fail to establish a beachhead.
* `new_arrivals` counts units appearing for the first time on an
  explicit arrival roster, following upgrades between trips. Blank
  means the roster is missing. The new code recorded rosters for
  all 89 arrivals and 1,522 distinct arrivals (`first_ids`). The
  earlier code had no arrival rosters. A few old groups could be
  followed using a matching march, so comparisons of five-minute
  losses between versions would have different coverage.

Times in the match table are milliseconds. `prefix` is the count of
identical initial diagnostic records. `observed` counts arrivals
with an identifiable party and five minutes of follow-up.
`end_*` columns count other outcomes and incomplete trips.
`raided` counts passengers reported by the separate small-raids log.
