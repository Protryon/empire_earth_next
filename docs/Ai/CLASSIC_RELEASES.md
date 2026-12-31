# Classic AI release ledger

Use this page to find the behavior in a playtest, the code that changed
it and the comparison behind the decision. Start with the newest changes.
The first entries cover the current worker and defense work and the gun
infantry transition. Older records remain in the
[campaign index](CLASSIC_AI_CAMPAIGN.md). A default is the behavior
players get. The last column says how much we have established.

| Change | Commit | Scope and evidence | Decision |
| --- | --- | --- | --- |
| [Workers in a lost defense](CLASSIC_REPLACEMENT_WORKERS.md) | `e6a831c81f` observation | 465 workers died before delivering. 252 first appeared outside visible danger. Tested another training location, two defense purchases and a wood veto. | All four trials off. |
| [Price the reserve column](CLASSIC_GUARD_PRICES.md) | `050f30ceee` trial | Six expensive attacks. A larger guard saved five guns at ten minutes but killed twelve fewer workers. [Two more repaired maps](CLASSIC_TURN_BUDGET.md#verify-both-seats-on-the-two-affected-siege-maps) had zero interruptions. | Keep ordinary guard. Count repairs separately. |
| [Stop scanning after the last trainer site probe](CLASSIC_TURN_BUDGET.md#stop-looking-for-training-sites-after-the-final-probe) | `d60c414289` | 60802 mirror completed without interruption. First difference one turn after the original error. | Default. Retain the existing limit and the next turn’s retry. |
| [Keep control of a retreating party](CLASSIC_RAID_CONTACT.md) | `31a417aa13` | In 25 changed cases from the first 17 valid maps, 29 of 219 died at two minutes against 86. The whole force improved ten-minute exchange in 17. | Default while in contact far from the rally. Mixed match results. Finish the Low comparison separately. |
| [Keep the recalled army together](CLASSIC_ALARM_RECALL.md) | `844b774adb` | In ten selected returns, 15 original soldiers died within ten minutes against 99. More soldiers survived in all ten towns. Later exchange was mixed. | Default during a live home alarm, bounded by the existing return deadline. |
| [Buy siege during assembly](CLASSIC_ESCORT_PURCHASES.md) | `e2f38e1c85` | Five affected games sent 63 siege weapons instead of 44. A median 81 seconds later to Dark and 18 later to Renaissance. | Default through Middle. Keep the existing departure rule. |
| [Keep a paid advance through a permission change](CLASSIC_INTERRUPTED_ADVANCE.md#when-permission-reopens-during-research) | `d06be52c8a` | On 60503 World War II requests fell from 3,028 to one and interrupted turns from 13 to zero. | Default. Check living town queues and repair older saves. |
| [Complete a waiting attack](CLASSIC_RESERVE_COLUMNS.md) | `1a739fec0e` | Six changed seats marched earlier. Seventeen groups kept the guard and two or more siege weapons. | Default. Track later army losses on fresh maps. |
| [Retire expired military requests](CLASSIC_RECRUIT_EXPIRY.md) | `5b507d2ebc` | On 59608 keep eleven soldiers and drop 45 impossible positions. The next column of 30 marched 162 seconds earlier. | Default. Respect the last legal age, existing troops, upgrades and paid orders. Other stalls remain under study. |
| [Where raids end](CLASSIC_RELEASED_RAIDS.md#when-a-party-reaches-its-last-target) | `b61335e8de`, `17645446e8` | Reconstruct 394 additional handoffs. Of 465 deaths after parties ran out of targets, 181 were to towers. | Reporting only. Test withdrawals and the handoff after reaching the last target separately. |
| [Island port search](CLASSIC_TURN_BUDGET.md#an-island-port-search-on-60409) | `f6fdc158a4` | On 60409 both failed steps completed. All 9,281 checksums agreed through minute 132. | Default. Keep route safety per worker. |
| [First builder and alternative training sites](CLASSIC_TRAINER_APPROACH.md) | `4a38a6d634`, `e3abb09719` | In seven selected replays the first ten minutes saw 15 immediate recalls fall to zero and 5 new training sites taking orders rise to 13. | Default. The test on 24 new maps measures broader effects. |
| [Where withdrawing parties went](CLASSIC_RELEASED_RAIDS.md) | `59c78956c2` | Log IDs when the commander hands off a raid. Track 950 historical releases in 64 games and 21 in game eight. | Telemetry only. The old count includes survivors still in enemy territory. |
| [Shelter an advance](CLASSIC_INTERRUPTED_ADVANCE.md#avoiding-the-second-bill) | `85107c3cb5` | All three previously interrupted research orders completed at the original price. Two players still lost. | Default when a damaged, threatened town has an intact idle alternative in the core. |
| [Space Age turn cost](CLASSIC_TURN_BUDGET.md) | `3244a717c5`, `5828e0a04d` | 60007 failed three times. The same turn completed at 1.48M instructions with the narrower worker search. | Default. Keep invalid games out of strategy comparisons. |
| [Combined release since game seven](CLASSIC_RELEASE_CLAIMS.md#results) | `2b8e411853` | 32 fresh maps, 160 games. 32 wins, 14 losses and 18 open against game seven. 39 wins, 12 losses and 13 open against the fixed paid baseline. | Clear gain for the combined release. Fishing trips and tower exits came later. |
| [Leave an exit at a mine tower](CLASSIC_TOWER_EXITS.md) | `7b08625c12` | In two reproduced closures, garrison orders to the trapped builders fell from 753 to zero. Both towers finished earlier. Fewer troops at the common endpoints. | Default. Keep the first legal site if there is no better exit on that ring. |
| [Keep a boat on course](CLASSIC_FISHING_TRIPS.md) | `b20b17f295` | In eight selected starts rapid returns to a fishing school fell from 326 to 28. Fishing food rose 7.4%. Military losses rose in seven starts. | Default. Keep a live approach while it makes progress. Offer closer fish to an idle boat repeating the same job. |
| [Skip a stalled tree](CLASSIC_STALLED_CUTTERS.md) | `e0f0698bf9` | Six selected starts, one changed. On 59308 the tree received 13 orders instead of 2,071. Wood credited by 105 rose from 4,500 to 21,117. The game still ended in a loss, 51 minutes later. | Default. Direct recovery with narrow checks. |
| [Recruit an available defender in Copper](CLASSIC_COPPER_GUARD.md) | `057ecf0ade` | Seven seats changed on 24 maps. Two minutes after the order, 13 more troops. At the common end average spending rose 761. No change in results. | Default below six with a distant savings goal. Monitor the loss of new units in long fights. |
| [Get workers out of a blocked town](CLASSIC_BLOCKED_HIRES.md) | `5f10bbed5b`, `d07deaa3c7` | Seven selected starts. Gather and garrison assignments fell from 16,649 to 9,476 and deliveries rose from 36,043 to 39,334. | Default. Check narrow exits where repeat orders can still persist. |
| [Put a first tower at a vacant mine in Copper](CLASSIC_FRONTIER_TOWERS.md) | `03e2403af2` | In seven selected starts through minute 120, three changed. On 57914 P1 the site paid 741 more iron and the opponent got 1,135 less. Seven additional workers died there. | Default after covering exposed crews and gates. Check the cost to the original defense. |
| [Keep the guard at a post through a building upgrade](CLASSIC_FRONTIER_TOWERS.md#keeping-a-guard-at-its-post-through-an-upgrade) | `d7f68dfbf9` | Seven starts with each tower policy. One changed with existing towers, three with the trial including the same start. The observed 18-person detour disappeared. | Default. Treat the correction separately from ordering new towers. |
| [Move a gun hit in melee behind a nearby escort](CLASSIC_GUN_SCREEN.md) | `aeb58e22dc` | 144 tactical pairs. Positions cleared rose from 96 to 106. Four of six ordinary games changed with +15 troops on average across all six. | Default for land assaults. Check the full 24 maps for lost pressure and citizen deaths. |
| [Let nearby troops answer a worker alarm](CLASSIC_WORKER_RELIEF.md#result-on-the-24-new-maps) | `1e9d55f35d` | 24 maps. Land citizen combat deaths fell 26% and metal deliveries rose 5.7%. Raw exchange fell 872. | Default from Copper. Check renewed assaults after the formation goes home. |
| [Offer surplus cutters real jobs before interrupting their trips](CLASSIC_CUTTER_ORDER.md#result-on-all-24-maps) | `5db434d842` | 24 maps. Short repeats without delivery fell from 2,484 to 362. Deposits less stores +2,651 mean, +2,804 median. End army −5.7. | Default on the Prehistoric land plan from Copper. Wins 19 vs 19, losses 18 vs 19. Watch defense during age saving. |
| [Research Hafts with six stone workers](CLASSIC_HAFTS.md) | `28333e6fa7` | 24 maps. All 21 affected seats delivered a tower price earlier. At 40 minutes, completed towers rose from 129 to 142 and miner deaths fell from 80 to 30. | Default in Copper and later. No clear win increase. |
| [Limit new hunts when farms and food cover demand](CLASSIC_LOCAL_HUNTS.md) | `5c1e11a228` | 24 maps. Only eight seats changed. In the first 20 minutes rapid repeat orders without a deposit fell from 931 to 177. Both versions lost 137 hunters. Two losses became unfinished. | Default for well-fed towns. Watch for fewer food deliveries and a weaker army. |
| [Stop stalled Navy Yard repairs](CLASSIC_DOCK_RETRIES.md#stop-returning-an-idle-builder-to-an-untouched-port) | `ba10ea4d92`, `1a732a9d6b`, `ef362d6a64` | Two selected port failures. 473 orders → 60. Both replacement yards took research and training orders. Two wins became unfinished. | Default. Fix repeated idle returns at 1 HP. |
| [Compare with the Game 7 reference](CLASSIC_GAME_7_CHECK.md) | `5303cb261f` → `3e3e92b977` | 24 maps. 17 wins, 17 losses and 14 open seats became 24 wins, 15 losses and nine open. Metal +4,340 per seat. More idle workers died at home. | Combined comparison. No change to the default. |
| [Wall survey fixes](CLASSIC_WALL_SURVEYS.md) | `7a41241cb0`, `efe7eca598`, `ee1963717e` | 18 survey gaps → 0 over 105 approaches. In four selected games gate orders went from three to zero. | Default survey corrections. Guard duration still limits construction. |
| [Recall exposed builders](CLASSIC_REMOTE_BUILDERS.md) | `640124de7c`, `25dfdd8153`, `5cb9b0adab`, `5944e128fa` | 24 fresh maps for the crew rule. Construction deaths 578 → 467, repeated sites 23 → 4, completed towers 883 → 867. Final 19 wins, 19 losses, 10 open. | Default. Idle helpers and repeated Dock repairs tested separately. |
| [Stop repeated dock failures](CLASSIC_DOCK_RETRIES.md) | `fea4b0d390` | Four selected starts on the current policy. Early losses at 1 HP fell from 15 to five. One first boat arrived 11½ minutes sooner. | Default retry check. Smaller armies on two maps. No general win claim. |
| [Replace a blocked opening dock](CLASSIC_FIRST_BOAT.md) | `28082a1dc0`, `c6301a7870` | Nine delayed launches in 384 earlier starts. Four selected full replays reached Bronze by minute 78. Four losses became two losses, one win and a time limit. | Default before the first launch in a mainland Stone opening. |
| [Guard existing metal crews](CLASSIC_STAFFED_OUTPOSTS.md) | `dcd9c0cc01` | 24 maps. Seven complete 20-minute windows had 13 → 6 local miner deaths. Two longer games lost substantial metal. All final results unchanged. | Default on spare construction passes. Check replacement safety during late collapses. |
| [Hold quarry crews for guard towers](CLASSIC_QUARRY_STAFFING.md) | `6a8ab8a6a3` | 24 maps. First new tower finished a median 60 seconds sooner on 20 affected seats. Twenty-minute land citizen deaths rose 170 to 185. | Default in Copper and Bronze. Monitor quarry raids. |
| [Wait under an existing tower](CLASSIC_IDLE_COVER.md) | `688cd1781b`, `ed349f239e` | 24 maps. The first moved citizen survived five minutes in 33 of 33 cases versus 24 of 33. All land losses rose by 5.7 on average and the median change was zero. | Default for spare workers. Monitor late idle time and metal income. |
| [Fit a first guard around a blocked mine](CLASSIC_MINE_SITES.md) | `46098f4291` | On 24 fresh maps, 29 of 31 towers finished. At the selected sites, miner deaths fell from 152 to 78 and credited metal rose 14.2%. | Default. Mean spending +2,946, median +975. Two maps improved and one worsened at 300 minutes. |
| [Refresh converted guard towers](CLASSIC_TOWER_REFRESH.md) | `f3ab2814b7` | Eight selected replays. Obsolete tower orders 101 → 0 and completions 98 → 103 after the first conversion at equal time. | Default correction. Smaller armies in seven replays. Check separate effects of the technology refresh. |
| [Renew unpaid orders after a class upgrade](CLASSIC_CONVERSION_REQUESTS.md) | `adb6b8b308` | In eight selected replays 249 payments for retired classes fell to zero. On 24 new maps the median worker gain was 14.8 and average spending rose 1.4%. Food deposits fell 4%. | Default correction. Twenty wins, 21 losses, seven open. Check worker and field replacement during the next 20 minutes. |
| [Open a distant mine with a paid tower](CLASSIC_EMPTY_MINES.md) | `58919375b5`, `dcbaf5c0b1` | 24 maps. At the first sites, attributed metal rose from 594 to 8,199 and the opponent’s fell from 3,670 to zero. Nearby citizen deaths rose from zero to 20. | Default on a spare construction pass. Eleven of 12 changed seats already won. No change in final results. |
| [Limit surplus wood trips](CLASSIC_SURPLUS_WOOD.md) | `7b859b91ac` | 24 maps. Woodcutter deaths 4,561 → 1,636. Idle deaths 1,598 → 2,298. Net spending +990 mean and +437 median. | Default at 10,000 wood. Keep working on idle safety. 18 wins, 19 losses and 11 open. |
| [Stay on the nearer attack route](CLASSIC_NEAR_TARGETS.md) | `eff3196c5f` | 24 new maps. Rapid reversals 213 → 107. First matched groups lost 84 fewer soldiers in ten minutes. All departures lost 126 more. | Default for regular land attacks. Four maps improved, two worse, 18 tied. |
| [Reinforce a worked frontier mine](CLASSIC_SECOND_TOWERS.md) | `4c0945e255`, `a19c9d83ca` | In 19 full forty-minute windows, nearby deaths fell from 126 to 90 including miners from 39 to 21. The 24-map comparison ended one better, 19 tied and four worse. | Default after regular sites fail. Watch lost opportunities for ordinary towers and military exchange. |
| [Check a port from each available worker tile](CLASSIC_PORT_CREWS.md) | `199e0c58ae` | 23,068 identical command receipts before the failure on 55418. The fixed replay finished without errors. | Default. Keep nearest-worker dispatch. |
| [Send a formed army from Copper](CLASSIC_COLUMN_READINESS.md#copper-on-24-new-maps) | `5a5d686e13`, `7849e33055`, `85ba7457ef`, `ee2a9dd7e9` | 24 fresh maps, 21 wins and 16 losses with 11 open. Median map +14 workers, +1,623 gold and iron, +1,234 raw exchange. | Default for the Prehistoric land opening. Preserve early hiring. The win margin remains uncertain. |
| [Send a spare ship or pay for one patrol](CLASSIC_NAVAL_SURVIVORS.md#when-there-is-no-spare-patrol) | `7b8aea611d`, `4872c7f13a` | Three selected 300-minute timeouts became wins at 189, 170 and 290. | Default. Only after losing all contact with the last known town. |
| [Protect a working metal outpost](CLASSIC_OUTPOST_TOWERS.md) | `1f3e78d6bf` | 24 new maps. 20 wins, 19 losses, nine open. Median metal +1,238, mean −400. Median army +10.25. | Default for the land opening. Home losses fell, woodcutter deaths rose. |
| [Build Fortresses for age requirements](CLASSIC_TOWN_READINESS.md#when-the-retry-succeeds-but-nothing-gets-built) | `545c6e2b41`, `6b37c99684` | Four diagnostic replays. Rotating reduced failed searches from 89 to 36. The construction fix sent four accepted builder orders. | Default. A correction to the order type. No win rate claim. |
| [Advance on town readiness](CLASSIC_TOWN_READINESS.md) | `11ba718e26`, `2476f33c0c` | Prehistoric land starts. 21 wins, 16 losses and 11 open through 300 minutes. Median time ahead 10.28 age-minutes across 48 seats. | Default. Retry empty prerequisite searches. The full panel measures the age rule before the retry. |
| [Include a cannon in a prepared attack](CLASSIC_FIRST_CANNON.md) | `a6b0bbfc83` | Sixteen matched attacks took 19 towers against six. Deaths to towers fell from 103 to 38. The 24-map margin stayed level and exchange fell in long games. | Default from Renaissance through Industrial. Keep the two-payment limit and the home alarm. |
| [Pay for fielded gun infantry](CLASSIC_GUN_UPGRADES.md) | `bc5164b452`, `5c92e1dbdf` | Nine earlier purchases on 24 maps. Median wait 3.17 to 0.18 minutes. Three losses stayed open, one open game was lost. | Default through Industrial. Keep normal costs and a short hold during alarms. |
| [Finish ships already in patrol range](CLASSIC_NAVAL_SURVIVORS.md) | `c5b94c1a82` | Two selected finishes moved from 266.65 minutes to 174.10 and from the 300-minute cap to a win at 228.63. All 24 fresh seat comparisons kept identical orders. | Default for a final search. No claim about overall win rate. |
| [Forecast the army and the next age together](CLASSIC_TRAINING_FORECAST.md) | `ec5db3effe`, tested at `e654584445` | Bronze to Middle. Strength rose in 27 of 39 towns with twenty minutes after the decision. Production less stock growth rose 4.0%. Average late strength fell 6.3%. 18 wins, 17 losses and 13 open. | Default for the stronger early army and productive use of resources. Win rate uncertain. |
| [Leave cutters at work until reassigned](CLASSIC_CUTTER_TRANSFERS.md) | `3daf66ff1f`, reverted `357e0eb872` | Rapid repeats down 88% on the fresh panel. Food deposits down 9.3%, fewer new fields. 18 wins, 19 losses, 11 open. | Trial only. Keep the earlier correction to worker counts. |
| [Release a stopped worker’s place and trace hiring](CLASSIC_JOB_HANDOFF.md) | `26051d4499`, `df89a1c712` | A refused stop keeps the job. The new log left commands unchanged on eight maps and the restricted Blue replay. Fresh games gave 19 wins, 20 losses and nine open. | Default correction. Watch the smaller army at minute 120 and repeated wood orders. |
| [Reserve a mining upgrade during the Bronze advance](CLASSIC_BRONZE_TOOL_BUDGET.md) | `18d12ca742`, withdrawn in `295da65329` | Two tools paid within two minutes on 24 of 45 starts, up from 19. Smaller armies at minute 120 on 13 of 18 complete maps. | Trial only. Keep immediate Irrigation and the paid crew priorities. |
| [Buy mining tools and fund University research](CLASSIC_WORKING_TOOLS.md) | `5a55144617` | Both mining tools within five minutes of Bronze in 26 of 46 eligible seats, up from 20. All 48 bought Irrigation promptly. Production less stock growth rose 4.0%. | Default for the economy. The final score was 17 wins, 17 losses and 14 open. Nearly all the extra wood went into storage. |
| [Pay for Irrigation at the first granary](CLASSIC_FIRST_GRANARY.md) | `e5c1fec585`, `49da63bca0`, `e32e39fd3f` | 47 of 48 purchases within five minutes of Copper, then 16 of 16 after fixing the university conflict. The controls had one and zero. All 138 matched workers delivered sooner. | Default. Keep monitoring the smaller armies and heavy losses in restricted three-player games. |
| [Improve the main force](CLASSIC_PRIMARY_UPGRADES.md) | `0e5445c51f` | 24 study maps and eight fresh maps on paid rules. Better military exchange on 16 and five. [1,584 fort engagements](CLASSIC_BATTERY_UPGRADES.md) tested range, an extra gun and an escort upgrade. | Default. Win rate unresolved. Watch early army size and citizen deaths under sustained pressure. |
| [Pay for tower, wall, military and naval upgrades](CLASSIC_PAID_UPGRADES.md) | `70c883bfc6`, `debd29eaef`, `a42fb5d22b` | 10 functional games, 310 accepted conversions. All 37 tower tiers bought across Classic, Age of AI and Boom. | Default. New paid baseline for future comparisons. |
| [Research for active crews](CLASSIC_CREW_UPGRADES.md) | `03ff358daa`, `fe7867cc35` | 24 maps, both seats, earlier simulator. At 120 minutes food +7.3%, iron +3.9%, spending +2.3%. | Default. Final score 18 wins, 17 losses and 13 time limits. |
| Raise the job ceiling and require cover for distant crews | `2498f771d3`, `449e2989d7`, `153dd2fa8d` | [24 duel maps and 16 three-player maps](CLASSIC_OUTPOST_CREWS.md#results) | Default. Duels tied with 4.1% less iron. At 400 per player, 6.3% more spending after stock growth. At 600, 11.8 fewer citizens killed per game and 16.8% less total strength. |
| Survey home mines, fund fishing and establish four granaries’ worth of farms | `8d67b08240`, `6054b1450c` | [24 fresh maps](CLASSIC_FARM_TRANSITION.md#results) | Default. 27 wins, 14 losses and 7 open. At 90 minutes food +18.3%, staffed plots 39.6 → 52.2 and Bronze 42 → 46 of 48. | |
| Recheck the opening against two older generations | `d2b068eebd` | [16 fresh maps per opponent](CLASSIC_PACE_PANEL.md#results) | 32–0 against the campaign start. 17 wins, 11 losses and 4 open against the review. More metal, later farms. | |
| Promote safe fully worked mines during hiring and protect Copper food | `2b4c11ec80`, `2b327788a1`, `7f5a299617`, `150453bbfa` | [24 fresh maps](CLASSIC_WORKED_MINES.md#results-on-fresh-maps) | Default. 23 wins, 17 losses, 8 capped. At 90 minutes iron +17.2%, gold +18.6%, army +15.2 and citizens killed −9.8 per seat. |
| Staff additional safe mines, advance on town readiness and fill affordable jobs | `0b66fb7915`, `57dd6f44de`, `116d4d1b97` | [24 fresh maps](CLASSIC_OPENING_MINES.md#second-confirmation) | Default. 23 wins, 20 losses and 5 unresolved. Earlier Bronze and more iron, with a food risk under attack. |
| Measure idle citizen production and trace iron receipts | Analysis | [Eight unchanged openings and a 16-map budget replay](CLASSIC_OPENING_BUDGET.md) | Keep the scoring tools. The main hold was the age reserve. |
| Dodge a newly blocked walk to a tree | Trial patch | [Four exposed seats](CLASSIC_CUTTER_CROSSINGS.md) | Keep the current orders. One delivery was recovered, with no lasting survival gain. |
| Measure the cumulative change since the external review | `1088815175` vs `09e4c3a36e` | [16 maps, 48 games](CLASSIC_REVIEW_MATCH.md#results-through-300-minutes) | 14 wins, 12 losses and six time limits. Only four map scores changed. The result remains inconclusive. |
| Delay a Capitol promotion while the town has fewer than 50 workers under attack | Trial patch | [Four collapses and two controls](CLASSIC_CAPITOL_CREWS.md#what-happened-when-the-workers-stayed-outside) | Keep regular promotions. All four kept extra workers briefly, but neither large recovery survived through twenty minutes. |
| Protect wood for one granary during an automatic food shortage | `f92626db38` | [Three 24-map Space comparisons](CLASSIC_SPACE_FARMS.md#results-with-the-ship-reserve-and-corrected-construction) | Default outside Deathmatch and fishing. The integrated test went from 13 wins and 13 losses to 19 and nine, retaining all 23 prior first combat ship orders. |
| Train at up to four idle centers while a raid is overdue | Trial patch | [Six development seats and 24 new maps](CLASSIC_LABOR_RECOVERY.md#results-on-24-independent-maps) | Keep ordinary hiring. Early worker numbers rose. Twenty-three maps tied and both seats on one map lost a former time limit. |
| Let a fully staffed wood crew change trees under ship fire | Trial patch | [Six selected games](CLASSIC_INLAND_WOOD.md#staffing-threshold-results) | Keep the earlier inland check for surplus crews. Three later cutters survived the attack on the only changed map. |
| Give a second crew under ship fire an earlier inland tree order | `0129849cf8`, `78a61d7713` | [64 seats and 13 affected cutters](CLASSIC_INLAND_WOOD.md#results-with-the-original-trip-home) | Default. All 13 made a delivery within five minutes, up from seven. Deaths went from four to one. Watch the lower gold receipts and keep the ordinary schedule for trips home. |
| Permit six emergency defenders during an age reserve after Copper | Trial patch | [Four selected seats under pressure](CLASSIC_LATE_ALARMS.md#six-land-defenders-through-industrial) | Keep the regular budget. The six orders on 51002 saved workers at ten minutes, but the town still collapsed. No different order on the other three starts. |
| Allow one additional Copper Town Center at a busy metal mine | `7203580f10` | [24 maps and four controls](CLASSIC_MINE_TOWNS.md#confirmation-plan), then [32 new maps to 300 minutes](CLASSIC_RELEASE_WORKERS.md#results-of-the-long-check) | Default with the usual garrison grant. In the combined test, credited metal rose 2.8% at minute 90. The earlier army was smaller. The 29 wins, 25 losses and ten timeouts leave the win rate uncertain. |
| Try another mine of the same mineral after two quick losses | Trial patch | [Eight new maps and two controls](CLASSIC_MINE_OUTPOSTS.md#results-for-the-second-mine) | Keep normal assignments. One crew lost three fewer workers at five minutes. The other crews gained no safety and total deliveries fell from 241 to 208. |
| Launch a spare Space fighter while scout purchases are on hold | Trial patch and count correction `6f9dcc27cf` | [12 planets and four controls](CLASSIC_AIRCRAFT.md#results-for-spare-space-fighters) | Keep normal launches. Scout flights increased from 12 to 20. Missile towers killed eight of the ten fighters receiving a different first order. |
| Respond to a second crew under ship fire after four seconds | Trial patch | [64 maps and 39 affected workers](CLASSIC_INLAND_WOOD.md#second-crews-under-fire) | Keep twelve seconds. Five-minute crew deaths fell from 12 to four, but workers sent home delivered 164 resources instead of 501. Test the inland orders separately. |
| Limit a first crew or pause a mine after two rapid deaths | Trial patches | [Eight maps, two controls and a 64-map survey](CLASSIC_MINE_OUTPOSTS.md#results-for-first-crews-and-paused-mines) | Keep normal staffing. A pause saved five workers in three crews but could move losses to the next mine. Test a second site for the same mineral. |
| Protect the first affordable Standard Space ship at a ready dock or carrier | `7aadf61d1e` | [12 maps and four controls](CLASSIC_COVERAGE.md#standard-ship-results) | Default. Combat ships appeared for 20 of 24 seats, up from four. The fleet lost more value than it destroyed. Missile towers killed 22 fighters. |
| Move two to six threatened farmers to an existing guard tower | `c9dcedeb2b` | [64 maps, 227 workers](CLASSIC_FIELD_SHELTER.md#group-results) | Default for a local rescue. Five-minute crew deaths fell from 39 to 17, town deaths from 380 to 330. Lost farm time and a smaller late army need follow-up. |
| Help finish a nearby affordable robotic plot | `d2c006a047` | [16 fresh Space maps and four controls](CLASSIC_SPACE_FARMS.md#local-builder-results) | Default. Finished plots at 15 minutes rose from 202 to 240. Every map spent more food. At 45 minutes there were seven fewer finished plots but 230 more land workers. |
| Release a fixed construction plot after one placement refusal | `da82006933`, `9ecbe4a1fb` | [Eight Space maps, four earlier starts and three houses](CLASSIC_PURCHASING.md#results-with-eight-space-starts) | Default. Placement refusals fell from 3,299 to nine on Space and 1,187 to three on earlier starts. Watch lower soldier spending on islands. |
| Hold the opponent civilization fixed across opening changes | `db9efd1f2f` | [49201 and both release panels](CLASSIC_ROLL_PROTOCOL.md#hold-the-opponent-civilization-constant) | Benchmark option. The same seed produced France and Russia. Neither release panel had a mismatch. |
| Reuse repeated shore and class probes within one landing search | `771054e8ae` | [Three interrupted turns and eight fresh maps](CLASSIC_COVERAGE.md#landing-results) | Default. All three turns recovered. Four fresh maps changed order timing. No change in results. |
| Separate new construction, plot work and discarded requests | `554362fa6b` | [Human logs, old mirrors and eight fresh maps](CLASSIC_PURCHASING.md#construction-audit) | Default trace and readers. 141 of 1,064 apparent starts on fresh maps were assignments or drops. All commands and checks matched. |
| Search open water after losing contact with the last town | `a11d0f2037` | [Galleon replay and 12 fresh maps](CLASSIC_FINAL_TARGETS.md#patrol-results) | Default. Closed 49011 at 215m51s. No new patrols on 11 clean maps. All six runs on 49409 hit the same three step limits. |
| Check a shared land mass before testing every dock builder | `05dcd6f6dc` | [Navy yard replay, eight fresh maps and mixed crews](CLASSIC_FINAL_TARGETS.md#builder-results) | Default. Restored the order on 49022, preserved every command on the eight maps. Most second-site checks came from repeated searches on 49308. |
| Release after the coverage fixes | `dfc83bc86f` | [32 fresh maps and a scout roster check](CLASSIC_RELEASE_COVERAGE.md#results) | 28–28 with six open against the previous release, 56–5 with one open against December 19. Four ship orders changed and all four wins took longer. No winner changed. |
| Let a reachable worker take a hunt behind a disconnected one | `7b5f8af8c2` | [Two development losses and 24 fresh maps](CLASSIC_HUNTING.md#fresh-results) | Default. Restored food on 49013. Three of 48 fresh pairs changed. Food fell by 216 in total and one reassigned worker died to a walrus. |
| Read the farm upgrade for construction and worker demand | `d3b19f8557` | [16 fresh maps with both seats](CLASSIC_SPACE_FARMS.md#results-on-fresh-maps) | Default. Fixed 1,210 incorrect plot observations and restored 221 requests for field workers. Watch food shortages in Standard and the worker losses on 48612. |
| Count sea carriers and their free berths | `97074154e1` | [Two development replays and 12 fresh maps](CLASSIC_AIRCRAFT.md#carrier-results) | Default. Three seats launched on each path. All 27 extra launches came from one map, with a major land-defense failure on one side. |
| Send free parked aircraft to scout after reserving army slots | `b6328be9cc` | [13 maps against a fixed opponent](CLASSIC_AIRCRAFT.md#parked-scout-results) | Default. Twelve seats launched scouts. Conventional shooters fell by ten. Repeated scouting requests had been supplying the Navy by accident. |
| Launch aircraft from working bases and equip the first requested carrier | `222afeded8`, `d151d65d9a`, `4fb0cf4c85` | [Four replays, thirteen fresh maps and eight fixed-opponent comparisons](CLASSIC_AIRCRAFT.md#results) | Default. Ten of sixteen Earth seats launched a fighter, up from zero. The budget alone added one equipped seat. Some scout aircraft still stayed parked. |
| Queue affordable ships without retiring workers for fleet targets | `8e44a372d5`, `72d9bedf67` | [Four replays and eight fresh starts](CLASSIC_FLEET_POPULATION.md#results) | Default. Removed 422 mistaken deletions in the replays and 13 on a fresh start. Watch for late army collapse and empty carriers on 48407. |
| Bound shore searches and reuse the tower list | `b9c4dfd5fe`, `a40c0a55b0` | [Large Islands](CLASSIC_FINAL_TARGETS.md#large-islands-callback-failures) | Default. 73 interrupted callbacks fell to zero on 48304. Watch for a delayed landing if remembered sites change order. |
| Track upgraded scouts and finish exposed survivors | `3a2ceb794b` | [Two replays and eight fresh starts](CLASSIC_FINAL_TARGETS.md#results) | Default. Closed the eleven-Emissary game and one land encounter. Searching unexplored water remains open. |
| Protect the price of one requested ship on a Deathmatch planet | `98cb189f62` | [Space production](CLASSIC_COVERAGE.md#space-production-results), [purchase test](../../tools/classic_ai/space_purchase_tests.lua) | Default. The eight active seats on new Earth maps fielded ships by minute 20, up from seven. Check ground pressure and ship use separately. |
| December 28 release | `3287277b25` | [32 fresh maps, five games each](CLASSIC_RELEASE_2026_12_28.md#results) and [coverage](CLASSIC_COVERAGE.md) | 28–28, eight open against the previous release. 58–0, four open against December 19. No evidence of a new win advantage over the previous release. |
| Longer escape under covering fire | Trial only | [11 encounters and a 16-game screen](CLASSIC_CREW_STEP.md) | Hold. Earlier survival did not persist on the fresh starts. |
| Pull one nearby wood crew out of a land raid | `1d8dd883e0` | [94 workers on 20 starts](CLASSIC_LAND_CREWS.md#did-those-particular-workers-survive) | Default. [114 more workers](CLASSIC_RELEASE_2026_12_28.md#where-play-changed) on fresh maps. Ten-minute deaths fell from 49 to 26. Watch town losses. |
| Request a replacement when regular hiring is paused | `1d8dd883e0` | [Hiring decisions](CLASSIC_LABOR_RECOVERY.md) and [41 combined starts](CLASSIC_LAND_CREWS.md) | Default. [Removing this rule](CLASSIC_LABOR_RECOVERY.md#removal-results) gave mixed results. Check the next batch. |
| Allow one hire against distant age savings in a severe shortage | `1d8dd883e0` | [Hiring and payment](CLASSIC_LABOR_RECOVERY.md) | Default. [Shortfall fell on eight of eight](CLASSIC_LABOR_RECOVERY.md#removal-results). One fewer age purchase in the window. |
| Separate land workers from fishing boats in reports | `b8bd73272a` | [Job counts](CLASSIC_WORKFORCE.md) | Reporting correction. Retain accurate counts. |
| Protect the last gold for Dark | `5fa4b0bfbd` | [41 starts](CLASSIC_DARK_BALANCE.md#full-games-from-prehistoric) | Default. Watch for delayed replacement of soldiers. |
| Redirect coastal workers to inland wood and protect the walk | `96bd743675`, `12525924db` | [Ship contacts and deliveries](CLASSIC_INLAND_WOOD.md) | Default. Applies to a crew facing a lethal ship. |
| Identify a cutter by the active job before cargo | `5d796dfa66` | [Known mixed jobs](CLASSIC_INLAND_WOOD.md#use-the-workers-current-job) | Corrected classification. |
| Protect metal for one gun | `77adc43b08` | [Production through fort hits](CLASSIC_GUN_BUDGET.md) | Default. A paid gun still needs a party. |
| Recall a small surplus shore crew only on lethal fire | `57025c5e53`, `1933a43cd4` | [Naval alarms](CLASSIC_SHORE_WATCH.md) | Default. Later extended to seek another tree. |
| Keep foot archers alongside cavalry | `07bbaf3eab` | [Before gun infantry](CLASSIC_BOW_LINE.md) | Default. Review with the local enemy mix. |
| Protect an imminent advance during an alarm | `e5d423a200` | [Late alarms](CLASSIC_LATE_ALARMS.md) | Default with a staffed defense. |
| Decrease the weight of distant threats and guards | `7fff29b408` | [Guard range](CLASSIC_RELIEF_POSTS.md) | Corrected distance weighting. |
| Keep a small mounted counter and let gun infantry close first | `b5525a7f1f`, `0e2fcd7094` | [Roster](CLASSIC_TABLE_STARTS.md) and [approach](CLASSIC_COUNTER_APPROACH.md) | Default outside siege escorts. |
| Defer routine siege purchases during a home alarm | `166c74b378` | [Defensive artillery](CLASSIC_DEFENSIVE_GUNS.md) | Default. Counter-battery fire is a separate need. |
| Switch unfilled infantry requests to guns | `cb6c70b0ef` | [Renaissance orders](CLASSIC_GUN_ORDERS.md) | Default. Check the troop delivered, including upgrades. |
| Mix Imperial gun types | `e1bbabc600` | [Payment and assembly](CLASSIC_BATTERY_ORDERS.md) | Default. Check the guns that join the assault. |

## How to use this record

For a new rule, include the exact commit, the evidence, the opponent
and map set or a link to them, the decision and a specific unresolved
risk. For changes to an existing rule keep the earlier comparison.
Mark a prototype or a reverted default explicitly. Do not count a sweep
of settings as independent evidence for the selected one.

The [method review](CLASSIC_METHOD_REVIEW.md) prompted the
[December 28 registration](CLASSIC_RELEASE_2026_12_28.md).
The prior release comparison isolates the latest **bundle** against a
fixed opponent. To price an individual decision, disable just that
decision on the same release. For example, keep recruitment enabled
while switching off the exception for reserved food, then test the
reverse. Look at the first changed payment and later age timing. The
[historical review](CLASSIC_STRATEGY_REVIEW.md#where-the-21-went)
contains repeated trials and entire policy comparisons, so its 21
positive comparisons cannot serve as a count of useful rules.

## What the methodology review changed

The [review](CLASSIC_METHOD_REVIEW.md) found a real gap in release
validation. The selected games behind `1d8dd883e0` could demonstrate
a rescue. They could not establish a stronger strategy. The
[confirmation rules](CLASSIC_ROLL_PROTOCOL.md#what-can-change-a-default)
now distinguish those questions. Register comparisons before opening
fresh maps, retain unsuccessful runs, and check a batch against two
fixed versions. Use [other settings](CLASSIC_COVERAGE.md) to find
failures that the usual Prehistoric start rarely exposes.

A few parts of the review need qualification.

* **Finish the games.** At minute 150, 45 of 64 games against the
  previous release were open. At minute 300, eight were. The minute
  90 [metal forecast](CLASSIC_RELEASE_2026_12_28.md#recent-metal)
  got 53 of 53 resolved cases right against that release, but missed
  seven of 50 against December 19. No confirmed change of winner
  tested its ability to distinguish a close improvement. The current
  [sequential test](../../tools/sim_sprt.py) scores a population
  comparison. Neither measure can award a win here.
* **Verify what is keeping the game alive.** On [3047](CLASSIC_GENERATIONS.md#what-kept-3047-alive),
  nine warships were still fighting at four hours. The game ended
  three minutes later with the fishing boat alive. [48017](CLASSIC_FINAL_TARGETS.md)
  provided a better test. The player could see surviving Emissaries
  but had trouble sending the right units.
* **Report how often the choice arose.** Prefer another independent
  map for estimating strength. Reserve extra draws on one map for
  understanding how a specific fight can swing. If few games exercise
  a rule, replay the relevant age and terrain separately. A large
  sample in which most commands never change can hide a serious
  failure. The [sea carrier comparison](CLASSIC_AIRCRAFT.md#carrier-results)
  put all 27 additional launches on one map.
* **Preserve the evidence.** Keep existing results and negative
  pilots identifiable. Start new investigations from this ledger
  and the playable cases. Use a small summary table and
  [compressed local runs](CLASSIC_RELEASE_2026_12_28.md#rescoring-archived-panels)
  for a new release. Test removing individual rules before proposing
  deletions based on a historical score.

For a human playtest starting in Prehistoric, watch for citizens
returning to a raid, the time it takes to replace a lost army, and
whether a push brings enough siege to get through the outer towers.
In Space, look for empty decks and repeated granaries. A timestamped
chat note can be matched to orders and payments in the game log.
