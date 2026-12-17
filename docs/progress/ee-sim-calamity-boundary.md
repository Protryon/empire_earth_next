# Moving calamity execution into ee_sim

Review of `d283d2c410`, round 130. The acceptance test is the same cast, tick,
save and retirement with the game output consumer disconnected.

## Where gameplay still crosses the boundary

[CastOrder::issue](../../crates/ee_sim/src/tech/calamity_record.rs#L249)
activates special attack and special location directly. Rejected orders and
these two starts need only `ObserveCalamity` when recording. The other **18 of
20 class kinds** still emit `StartCalamity` on admission. The game
[start_cast](../../crates/ee_game/src/gamecpp/calamity_objects.rs#L380)
loads media, binds the target, creates any helper and calls the CALT recorder.
Even with capture off, that recorder runs the class. Its Boolean controls
`PublishedCast::register`. The issue result means admission, so a later start
failure must not undo power payment or the attempt statistic.

[CalamityPhase](../../crates/ee_sim/src/units/tick_driver.rs) supplies time
and the active cursor. The game still drives updates, stop and release.
[ClassRun](../../crates/ee_game/src/gamecpp/calamity_io.rs#L194) implements
`CalamityHost` through `calamity_call` and numbered `ClassStep` operations.
Moving the start output alone leaves this second dependency.

## Smallest complete migration — conscription

1. Return pending simulation work alongside admission. Resume it after the
   issuing edit drops its world borrow, at the old synchronous delivery point,
   before the next candidate. Use one simulation driver for goal animation,
   scenario scans, projectile ignition and `CastSweep::advance`. Preserve
   ordering with earlier effects and nested casts. Never depend on draining
   presentation outputs to advance this work.
2. Conscription needs no startup media or helper. Retain the caster, bind the
   target and assign the player. Run [OrderPhase::Conscript](../../crates/ee_sim/src/tech/calamity_orders.rs)
   here instead of entering through game `class_run`. Check the complex
   target's HP, price technology 1920 using the caster class and player,
   then pay once and apply both 0x138d effects in their existing order.
   Dead targets and failed affordability still produce a successful start
   without payment. Bracket these mutations with before/after observations.
   The special orders' identical-state CALT shortcut would lose the change.
3. Own the active record and retained unit IDs in simulation. Use a stable
   cast ID and retain list order for saves. Keep native addresses confined
   to the compatibility bridge. Return status 7 on the first update, run no
   class stop logic and release target before caster. Exercise this same
   path on restore and teardown. Remove the game conscription route and
   prove this class works with neither `StartCalamity` nor `CalamityHost`.

## Remaining class groups

| Group | Operations to move together |
| --- | --- |
| Special attack, special location | Run the existing prepared order on update. Observe the target part before clearing goals, then install the goal, attack flag if applicable and action notification. |
| Line of sight | Snapshot bonus and lifetime. Remove visibility, edit complex sight and restore visibility. Subtract the bonus only for a living caster on stop. |
| Morale, logic bomb, cloaking | Preserve counted buffs, protection checks, disable and wonder restoration, cloak membership and cleanup. |
| Teleport, time warp, drop object | Preserve placement searches, hold and release, aircraft orders and the drop on stop. |
| Fire, plague, leprosy, area effect, extra damage, mind control | Move contagion creation, immunity, helper ticks and teardown. Fire and plague create helpers before player assignment. Area effect can defer creation until impact. |
| Earthquake, hurricane, volcano, meteor storm | Pin variant and asset timing inputs. Preserve tile and victim order, damage, spawning and RNG draws, including sound delays. |

Extend `ClassSnapshot` with the rule inputs now read by `run_class`. Replace
host calls with borrowed operations and explicit resumptions after releases
or spawns. Send ordered media requests and capture observations outward.
Delete each unused operation and finally the host trait and start output.

## Verification

* Test affordable, unaffordable, dead and linked targets with capture on,
  off and no sink. Compare resources, holder counts, active order and RNG.
  Include a cast appended during update. Keep the retiring slot visible
  through stop and destruction, then revisit the shifted slot.
* Preserve CALT → CALS → CALK on success → CALC, and CALW → CALU → aged
  CALK before stop CALT. Compare nested CONT and pricing records. Check
  pre-0.30 exclusions for plague, leprosy and fire.
* Run the [Rust gate, capture and save/load checks](../PORTING.md#the-checks).
  Run then check `calamity`, `effects`, `units`, `scenario`, `oracle` and
  `late` against existing goldens. Include the calamity save/load matrix at
  1000 and 1900 seconds. Investigate the first differing record.
