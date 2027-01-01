# Replacing the army while saving for the next age

After [putting guards on working fisheries](CLASSIC_GAME_8_FLEETS.md#what-happened-to-the-missing-land-army),
one town had a healthy economy and a much smaller army. Could it replace
land troops by spending the faster of its two metals?

## Decision being tested

Only [purchasing](../../data/ai/classic_lua/purchasing.lua) can make
the payment. In Dark through Industrial, start with an existing order
for a land soldier with an attack, a free training line and room under
the population cap. Apply the usual emergency, worker and upgrade
priorities first. If the next age's iron or gold reserve is the reason
the purchase failed, consider one unit at a time.

* Require the full reserve policy and an estimated wait of at least
  three game minutes for the slowest resource. The forecast uses current
  income, with a ten-minute ceiling, also used for a resource with no
  present income.
* For every resource the unit uses, require the balance after payment
  plus forecast income to cover the age cost by that deadline. Leave
  food for at least two citizens. Income cannot make an unaffordable
  order succeed now.
* Count paid land troops against the existing field limit, including
  other orders in this decision. The limit is the smaller of a quarter
  of the population cap and 40 in Dark through 56 in Industrial,
  increasing by four per age. No new demand is created.

A town with three minutes of gold left to earn and enough iron income
to replace a recruit in two minutes can buy that recruit now. If it
also needs to spend scarce gold, it has to wait. The estimate can
change after a raid or another payment. A successful forecast does
not guarantee an on-time advance.

[Regression tests](../../tools/classic_ai/field_replacement_tests.lua)
exercise both metals, two consecutive debits, producer availability,
the worker reserve, military queues, upgrades and rejected commands.
Look for `reserve.paid` in a playtest to find a successful exception.

## Replaying a known shortage

Start in Prehistoric. Replay the affected seat against its original
opponent. Match the command and payment history through the first
changed order. The original versions were `0f79ddd6b2` (645xx),
`281239517c` (646xx), `2037077d4b` (644xx), `70f32f8abd`
(643xx) and `db313b6ab4` (642xx). Each test adds the same purchasing
exception to the corresponding version. These are selected towns,
so they measure the effect when the rule gets a chance to act.

In 18 of 19 seats the first difference was exactly the extra payment.
64201 P2 stayed identical. Of 814 payments, 373 came before the next
advance or the end of observation. The most frequent units were
arquebusiers (138), pikemen (134) and phalanxes (118).

| Change across the 18 affected seats | 5 min | 20 min | End of comparison |
| --- | ---: | ---: | ---: |
| Army count | +56 | +17 | +60 |
| Median change per seat | +4 | +1 | 0 |
| Workers alive | −14 | −98 | +41 |
| Citizen deaths | +4 | +101 | −14 |
| Median change in citizen deaths | 0 | +2.5 | −2.5 |
| Military exchange | +500 | −6,285 | +6,965 |
| Exchange adjusted for both sides' spending | +1,453 | −11,055 | +8,928 |
| Median adjusted exchange | +119 | −282 | −404 |
| Deposits less growth in stockpiles | +6,789 | −11,776 | +5,129 |
| Total age steps | 0 | 0 | −2 |

End means the earlier of the common trace end and minute 151.
The `minutes=300` rows in these replay files select that endpoint.
The 64208 P2 comparison ended around minute 133. Positive exchange
means the opponent lost more military capital. The adjusted measure
uses each side's deposits less the change in its stockpile as a proxy
for spending. Keep the raw figure for the fight itself.

The payment works quickly. The twenty-minute worker losses and
the median final exchange are reasons for caution. The 27,270 drop
in final deposits includes 18,000 less wood, while the increase
in stored wood fell by 27,100. The towns still put slightly more
resources to use. Both versions advanced at least once in 17 of 18
cases. In the 16 pairs where both advanced, ten were slower, with a
median delay of 95 seconds over all 16. This is a real cost of
replacing units from forecast income.

[First differences](results/classic_pace_spareline_first.csv) ·
[Budget samples](results/classic_pace_spareline_budget.csv) ·
[Payments](results/classic_pace_spareline_paid.csv) ·
[Army and age timing](results/classic_pace_spareline_years.csv) ·
[Both economies and fights](results/classic_pace_spareline_spare.csv)

## Other spending limits

The [alternative tests](results/classic_pace_spareline_limits.csv)
keep the same per-seat comparisons and report totals and medians.
`fish` and `buffer` are smaller screens on the earlier fisheries.
The latter requires a margin of a minute and positive income for every
shortage. Both screens added troops quickly. The larger comparisons
start with the land cases.

| Policy | Seats tested / changed | Extra payments | Army at 5 min | Final army | Citizen deaths | Adjusted exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Refill by the forecast (`full`) | 19 / 18 | 814 | +56 | +60 | −14 | +8,928 |
| Spend at most one minute of income per metal each age (`minute`) | 19 / 18 | 259 | +50 | +8 | −135 | −14,975 |
| Keep the metal at least as close to its goal as the other (`stock`) | 19 / 15 | 463 | +52 | −91 | +124 | +7,940 |
| Stop at three quarters of the field limit (`thin`) | 10 / 8 | 173 | +9 | −18 | −26 | −4,670 |

The first restriction saved more citizens but produced a poorer trade
after accounting for the economies. The second left fewer troops.
The smaller third screen had little immediate effect. Carry the full
forecast into independent matches and retain the other policies as
diagnostics for pressure on the home economy.

## Independent matches

Used the full rule alone on `1a48628f5f` to make `63dbeaaafa`.
Seeds 65101–65116, Small Continental, Prehistoric, High for remainders
zero and three modulo four and Low otherwise. One mirror and a match
in each seat against that predecessor made [48 games](results/classic_pace_spareline_games.csv)
and [32 paired seats](results/classic_pace_spareline_effects.csv).
No exclusions. The archived PGO simulator `ee-sim-quote274` ran with
deposits and spending traces, SHA-256
`aa654b35d77bbe72fb9b62eef90171a29b61251f625cd7cd2228f33f1eac9764`.

All 18 changed seats [first paid to train a unit](results/classic_pace_spareline_decisions.csv).
In the following ten minutes their towns together lost 13 fewer
workers, delivered 751 less nonwood and traded 6,510 worse in military
resources. First contact can still be expensive.

| At minute | Wins | Losses | Still playing | Maps up / level / down |
| ---: | ---: | ---: | ---: | ---: |
| 150 | 4 | 4 | 24 | 0 / 16 / 0 |
| 210 | 10 | 9 | 13 | 2 / 13 / 1 |
| 300 | 14 | 11 | 7 | 3 / 13 / 0 |

The [final margin](results/classic_pace_spareline_outcomes.csv)
improved on one Low and two High maps. Only three map margins changed
(two-sided sign test p = 0.25). Do not infer a precise win rate.

| Change at the matched observation | Mean by map | Median by map | Maps up / level / down |
| --- | ---: | ---: | ---: |
| Workers | +12.6 | +5.75 | 8 / 4 / 4 |
| Army | +9.4 | +0.75 | 8 / 4 / 4 |
| Land worker deaths | −33.9 | −0.5 | 4 / 4 / 8 |
| Metal delivered | +2,216 | 0 | 7 / 4 / 5 |
| Resources used | +2,794 | +110 | 8 / 4 / 4 |
| Stored wood | −317 | 0 | 6 / 4 / 6 |
| Military exchange | +480 | +131 | 8 / 4 / 4 |
| Exchange adjusted for the economies, discounting stores | +1,924 | +1,049 | 10 / 4 / 2 |

[All measures and uncertainty](results/classic_pace_spareline_summary.csv).
Keep the rule as a default. It returns soldiers to the field promptly
in the shortage replays. The independent maps show gains in workers,
field strength and spending despite occasional costly battles. Check
the actual wait for advances in the next playtest, particularly after
losing miners while there are already training orders.

To replay the scoring, run `python3 tools/classic_ai/release_panel.py`
with `--read docs/Ai/results/classic_pace_spareline_games.csv` and
`--effects docs/Ai/results/classic_pace_spareline_effects.csv`.
