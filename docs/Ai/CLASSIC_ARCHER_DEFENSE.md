# Bow upgrades under attack

## Comparison registered on 1 January 2027

Use maps 63901–63924 to compare `7bdd4a6ed7` against `41150644a9`.
Open in Prehistoric with paid Classic, random civilizations and
alternating pairs of Low and High starts. Play the earlier AI
against itself. Then change one seat at a time with the same map
and civilizations. Use the same PGO program. Keep unchanged games,
verify civilizations, starting upgrades, errors and trace drift.
Stop at defeat or minute 300. Average seat differences by map and
keep all matches for the [release comparison](CLASSIC_RELEASE_COLUMNS.md).

While home is under attack, let the gold held for the next age pay
for Composite Bow or Longbow if the conversion would upgrade at least
four existing archers. This applies in Dark and Middle on standard
land maps. A real producer has to accept the order. There must still
be enough stock to pay the full price. Keep priority for farms and
the other earlier commitments. No change to army composition in this
comparison.

Check the first changed decision against the alarm, conversion and
payment logs. Count bowmen converted separately from newly hired bowmen.
Measure bow casualties, kills, replacements, citizen deaths, army,
raw military exchange and exchange relative to net income five,
ten and twenty minutes later. Compare age completion and net use
after stock growth. On fresh maps include the number of changes
and their timing. Report signs, means, medians, wins, losses and
unfinished games. Cases selected because an upgrade was held back
test the mechanism. Their outcomes cannot estimate the frequency
of an improvement in ordinary games.

## Paying while the defenders can use the upgrade

The new rule in `c196c26d95` lets a Dark or Middle Age town under
attack buy a line upgrade for four or more existing bowmen. Count
all of the source class because the whole army converts. The town
still needs the wood and gold, a producer, an available technology
and room in the budget after the earlier claims, including Irrigation.
A rejected order leaves no charge. Only a hold on gold for the next
age can yield here. There is no grace period after the alarm.

We screened 167 archived seats from five series through minute 150.
At a sample we looked for an alarm, a pending age order, enough
wood and gold at list price, and an unbought upgrade for at least
four estimated archers. The screen uses hires less recorded deaths
and can count units in training. The purchase uses the live roster.
There were 23 candidates for Composite Bow and seven for Longbow.
Two met both conditions. Repeat all 28 with just this rule changed
in the original seat against the same opponent.

In 25 games the first difference was an accepted line upgrade,
20 Composite and five Longbow. Three games stayed the same to the
common cutoff. The conversions covered 115 and 83 bowmen respectively,
including five later Longbow purchases. A unit can convert twice.
For the nine and seven corresponding purchases also made by the
control, median leads were 13.4 and 6.6 minutes. One later Longbow
purchase slipped by 12 minutes. The other controls had yet to pay
at the common cutoff.

### What happened in battle

Compare from the first difference to the same instant in both games.
One pair had only 9.3 minutes left. The following 24 pairs had at
least 20 minutes. Columns give totals, then the mean and median
change per seat. More and fewer refer to the raw count in each row.

| At 20 minutes | Previous | Earlier upgrade | Mean change | Median | More / fewer / equal |
| --- | ---: | ---: | ---: | ---: | ---: |
| Enemy troops killed by foot bows | 184 | 271 | +3.6 | +2 | 15 / 8 / 1 |
| New foot bows | 520 | 505 | −0.6 | −0.5 | 10 / 12 / 2 |
| Foot bows lost | 565 | 559 | −0.3 | −0.5 | 11 / 12 / 1 |
| Citizen deaths | 1,014 | 913 | −4.2 | −1 | 10 / 12 / 2 |
| Military deaths | 2,715 | 2,626 | −3.7 | −7 | 10 / 14 / 0 |
| Workers | 2,782 | 2,846 | +2.7 | +3 | 15 / 7 / 2 |
| Army | 731 | 855 | +5.2 | +1.5 | 13 / 9 / 2 |
| Military exchange | −84,640 | −78,650 | +250 | −12.5 | 12 / 12 / 0 |
| Exchange adjusted for income after stock growth | −121,635 | −122,656 | −43 | +190 | 13 / 11 / 0 |
| Deposits less stock growth | 347,807 | 337,197 | −442 | +17.5 | 12 / 12 / 0 |

Twenty-three towns were in the same age. One was behind.
The bowmen killed more troops even though the towns hired fewer.
The evidence for protecting workers depends on the window. Deaths
were level at five minutes and rose from 465 to 498 at ten. At
each pair's last common observation, including the short game,
citizen losses rose from 2,641 to 2,703 and raw exchange fell by
18,985. Fourteen towns lost fewer citizens, ten lost more and one
tied. The default rests on the immediate value of the upgrade.
The fresh comparison measures how often it matters in ordinary play.

In the tables, 300 marks the common endpoint, up to minute 162
in these replays. It does not mean 300 minutes of combat. For
ratios, omit pairs missing an observation on either side.
The checks include the candidate revision and matched prefix length.
Use `bow.convert` to see the count and gold, then check `cmd research`
and `line.paid` before counting a payment.

[Screen by seat and technology](results/classic_pace_quiver_screen.csv) ·
[Replay checks](results/classic_pace_quiver_pilot_checks.csv) ·
[Payments](results/classic_pace_quiver_pilot_orders.csv) ·
[Order evidence](results/classic_pace_quiver_pilot_record.csv) ·
[Foot bow results](results/classic_pace_quiver_pilot_army.csv) ·
[Town results](results/classic_pace_quiver_pilot_effects.csv) ·
[Paired changes at each horizon](results/classic_pace_quiver_summary.csv)

### A weakness against mounted archers

Keep 62215, seat two, separate. This comparison already included
a change to the response to artillery. Repeat the decision at 97:47
with zero through four extra random draws shortly afterward in
both policies. The five paired runs share the same opening and some
results coincide. They represent one matchup. In 20 minutes bow
kills rose from 44 to 81 while losses to chariot archers rose from
84 to 172. Citizen deaths rose from 71 to 100 and the army fell from
183 to 96. The upgrade alone cannot answer the enemy composition.
This motivated the [equal-cost battles](CLASSIC_DARK_ARMIES.md).

[Repeat checks](results/classic_pace_quiver_roll_checks.csv) ·
[Orders](results/classic_pace_quiver_roll_orders.csv) ·
[Order evidence](results/classic_pace_quiver_roll_record.csv) ·
[Bow performance](results/classic_pace_quiver_roll_army.csv) ·
[Town performance](results/classic_pace_quiver_roll_effects.csv) ·
[Ten-minute breakdown by killer and victim](results/classic_pace_quiver_matchup.csv)

## First nine complete maps of the registered comparison

Maps 63901–63908 and 63910 were the first complete triples.
Keep 63909 in the full comparison when it finishes. Only one of
18 seats changed so far, with no change in winner on any of the
nine maps. Eight wins, eight losses and two games still undecided
at the limit. On 63901 the first player paid to convert ten bowmen
to Longbows at 103:40, 11 minutes 19 seconds earlier. Over the next
20 minutes these archers' kills rose from 11 to 15. The whole army
lost 72 troops against 44 and ten citizens against five in the same
period. That town still won, at 182:30 instead of 259:46. With one
changed game there is no stable estimate of speed or strength.
This comparison isolates the gold hold. It predates the correction
for Flaming Arrows below.

[First 27 games](results/classic_pace_quiver_early_games.csv) ·
[Matched prefixes](results/classic_pace_quiver_early_checks.csv) ·
[Research payments](results/classic_pace_quiver_early_orders.csv) ·
[Bow performance](results/classic_pace_quiver_early_bows.csv) ·
[Town results](results/classic_pace_quiver_early_effects.csv)

## Flaming Arrows is a separate roster

In the same 167 seats through minute 150, all 28 with Flaming Arrows
played Ancient Greece. Their standing army issued **707 other orders
and zero foot bow orders**. The 139 other towns issued 6,183 other
orders and 2,200 foot bow orders. Other requests could still buy
archers and the 28 towns did train 291. The standing army looked
up only the ordinary class names. The alternate units have separate
identifiers even when they fill the same role.

`603d2d4e87` checks both variants at each tier in the standing
army. The conversion rule also recognizes the two powered upgrades.
Test the recruitment change alone in the original 28 towns. Keep
the price, the initial melee guard and the existing income targets.
Twenty traces matched to the common cutoff. Eight changed. The first
difference was the refill itself in seven and came 5.13 seconds
before the refill in one. The eight towns placed 177 standing orders
through the common cutoff, 134 Simple, four Composite and 39 Longbow.
Total foot bow hires rose from 291 to 413 across all 28. Each paid
upgrade rose from 18 orders to 22.

| In the first 20 minutes of the eight changes | Previous | Corrected | Median change | More / fewer |
| --- | ---: | ---: | ---: | ---: |
| Citizen losses | 171 | 118 | −7.5 | 2 / 6 |
| Workers | 1,142 | 1,175 | +7 | 6 / 2 |
| Military losses | 475 | 665 | +23.5 | 7 / 1 |
| Army | 368 | 257 | −16.5 | 2 / 6 |
| Military exchange | −6,595 | −15,360 | −1,418 | 2 / 6 |
| Exchange adjusted for income after stock growth | −11,955 | −22,464 | −1,178 | 1 / 7 |
| Deposits less stock growth | 152,218 | 156,512 | +1,194 | 6 / 2 |

Keep the class correction and investigate how the standing army
uses these archers. The extra losses were widespread. During these
20 minutes foot bows lost 88 units against 17, yet were credited
with 18 troop kills against 19. Check the screen, firing opportunities
and where reinforcements arrive before raising any quota. This test
does not isolate the value of the civilization power. All 28 had it
in both runs. In the order table zero minutes means the whole common
run. The powered Simple, Composite and Longbow columns end in
`hot`, `fire` and `blaze`.

[All civilizations](results/classic_pace_flame_screen.csv) ·
[Replay checks](results/classic_pace_flame_checks.csv) ·
[Orders and kills](results/classic_pace_flame_orders.csv) ·
[Town outcomes](results/classic_pace_flame_effects.csv)

## What the archers did before they died

The extra bowmen got into the fight. Of the 88 lost in the
20-minute comparison, 85 had a recorded hit against the opponent.
**83 dealt damage in their last 30 seconds**. The earlier roster
had 17 of 17 by the same measure. A hit can precede the start of
the comparison. This check follows the units that died. It does
not measure how many surviving bowmen reached the fighting.

Follow raids launched in the same 20 minutes, ending observation
at that cutoff even if a party is still out. Attribute combat
to members of the active party. Count a repeat when a soldier
appears both on the last handoff list and on the new departure
list. The first raid of the window can reuse the last party from
before the window. An individual can leave several times.

| Across eight towns | Original roster | Corrected roster |
| --- | ---: | ---: |
| Raids | 15 | 22 |
| Soldiers sent | 281 | 464 |
| Repeat departures | 106 | 193 |
| Losses among repeats | 10 | 53 |
| Soldiers killed / lost on raid | 25 / 27 | 56 / 91 |
| Military exchange at list prices | −840 | −3,320 |
| Enemy citizens killed on raid | 22 | 76 |

One raid on 62420 killed **53** of the 76 citizens. Excluding
that single party leaves 23. Two parties on 62603 ran out of
targets near the enemy and handed their troops back to the pool
while still in danger. Check the location and the orders at
handoff before increasing the bow quota. The last recorded
assignment in the casualty table is a clue to the soldier's
history. Use the separate party table for combat while assigned.

## What the paid conversion adds

Replay those eight changed towns with the same corrected roster.
Now add the defensive research payment. Four matched throughout.
In the other four the first difference was a successful order for
technology 5081. Classic paid **65 gold** for the Composite Bow
upgrade with four, eight, five and four eligible units on maps
62419, 62420, 62603 and 62301. It paid 787, 26, 1,657 and 523
seconds earlier respectively. The table includes both the first
and the second upgrade. Research can finish after the payment.

In the 20 minutes from each first difference, military losses
fell from 323 to 239, raw military exchange rose from −5,110 to
+1,095 and the four armies ended with 184 soldiers instead of
134. Citizen losses rose from 21 to 23. These are four selected
defenses with a known recruiting change. They isolate the
effect of advancing the payment in these fights. They cannot
supply a win rate for the release.

[Soldier losses](results/classic_pace_bow_follow_fallen.csv) ·
[Active raids](results/classic_pace_bow_follow_parties.csv) ·
[Conversion checks](results/classic_pace_bow_follow_checks.csv) ·
[Paid upgrades](results/classic_pace_bow_follow_payments.csv) ·
[Recruitment](results/classic_pace_bow_follow_orders.csv) ·
[Town comparisons](results/classic_pace_bow_follow_towns.csv)
