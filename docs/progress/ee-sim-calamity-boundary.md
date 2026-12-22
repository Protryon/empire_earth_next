# Moving calamity execution into ee_sim

Rounds 131–143. The acceptance test is the same cast, tick, save
and retirement with the game output consumer disconnected.

## All 20 supported classes run in simulation

[CastOrder::issue](../../crates/ee_sim/src/tech/calamity_record.rs) returns a
`CastAdmission`. The caller counts attempts and charges power according to
admission, even if a later start fails. Finish immediately after the issuing
world borrow ends and before advancing to the next candidate. Animation,
scenario, projectile, fixture and capture sweep callers all follow this rule.

* Special attack and special location register during admission. On update
  they resolve the target part, observe the order, clear goals and install
  the new action. A dead attack target expires without a goal.
* Conscription checks the complex target and prices technology 1920 using
  the caster's player and class. When affordable it pays once and runs both
  0x138d effects. Dead and unaffordable targets still yield a successful
  start. Restoring a paid cast must never replay this transaction.
* Line of sight removes the old visible circle, edits complex sight and
  reapplies visibility. It ages through the shared lifetime rule. Stop
  subtracts the bonus only when the retained caster is alive.
* [Morale](../../crates/ee_sim/src/tech/calamity_orders.rs) can create a
  beam immediately. At the delay it replaces the beam if the target part
  has a morale graphic, and increments the positive or negative counter
  on its complex unit. The saved first flag says whether this cast owes
  a decrement. Crossing both delay and expiry in one tick applies and
  removes the buff in the original order.
* [Logic bomb](../../crates/ee_sim/src/tech/calamity_bomb.rs) rejects a
  protected target after admission. Record CALS false, release media and
  both links, then record CALC true. No active slot or Stop is due. On a
  successful start, use independent saved thresholds for the terrain mark
  and disable action. Only the disable visual supplies the stored handle.
  A gate opens in place of the usual halt. Stop re-enables the target and
  resamples its technology after the action change to restore wonder credit.
  [Effect placement](../../crates/ee_sim/src/tech/calamity_bomb_fx.rs)
  uses the cast location for the mark and the live complex unit at disable.
* [Cloaking](../../crates/ee_sim/src/tech/calamity_cloak.rs) installs
  template 46 using the current variant. A capitol follows the player's
  chains within twice the area radius. Preserve duplicate visits when
  several neighbors qualify. Remove one generated area before stopping
  the primary sound and clearing the flag.
* [Drop Object](../../crates/ee_sim/src/tech/calamity_drop.rs) emits an
  unreserved launch. On stop a living casting part can drop a projectile
  next to the target. Resolve the complex part again across goal changes.
* [Teleport](../../crates/ee_sim/src/tech/calamity_teleport.rs) remembers
  the departure point at hold. Search the destination first and then
  the departure point. Failure of both searches kills the caster.
  The two saved flags prevent repeating either action.
* [Time Warp](../../crates/ee_sim/src/tech/calamity_warp.rs) keeps the
  original return tile, height, facing and departure and return flags.
  Preserve tint changes, sound order and the aircraft action on release.
  Commit only simulation fields after media delivery.
* [Fire, plague, leprosy and three area effects](../../crates/ee_sim/src/tech/calamity_disease.rs)
  keep infection creation, immunity, spread and retirement in simulation.
  Fire and plague create their helpers before player assignment. An area
  effect can defer creation until impact. Preserve original draw order for
  scatter and the saved helper identity.
* [Meteor storm and volcano](../../crates/ee_sim/src/tech/calamity_disaster.rs)
  use the session random stream. Launch deadlines advance from the previous
  deadline, sound deadlines from the current age. Volcano can erupt on its
  last tick. Volcano and hurricane release their spawned units after stop.
* [Hurricane](../../crates/ee_sim/src/tech/calamity_hurricane.rs) and
  [earthquake](../../crates/ee_sim/src/tech/calamity_quake.rs) share
  ordered victim selection. The wave uses the previous age, the variant
  damage factor and the class speed. Source travel and crack draws run even
  if the local renderer cannot load or create the corresponding visual.
  Local shake strength and location survive simulation record updates.

[CalamityTick::advance](../../crates/ee_sim/src/tech/calamity_record.rs) runs
the entire live list, including casts appended by an earlier update. A surviving entry advances the cursor. A retiring entry stays visible
through stop and target-then-caster release, then the shifted slot is visited.
Teardown stops the entire list before releasing references. Wholesale
`World::clear` discards owned entries before draining the unit arena.

The active list owns boxed records. Save repair transfers ownership in file
order, preserving existing references. Native addresses still serve the
legacy save and capture readers. They are session-local and cannot serve as
portable replay identities. `ObserveOrder` delivers synchronous capture
points between edits. `OrderMedia` synchronously loads and releases assets
and manages audio nodes. Neither output queues live handles for standalone
delivery. Reserve a handle for a disable visual that the cast must later
destroy. Launch and mark discard their handles. The game assigns those
after setup, so the mark's explosion and smoke get IDs before their parent.
The shared sequence still makes visual IDs sensitive to delivery timing.
Do not use those IDs as portable gameplay identities.
[Standalone tests](../../crates/ee_sim/tests/standalone_cast.rs) exercise
payment, holder counts, repaired links, reset, visibility and expiry.

## Saving a pending disaster unit

A hurricane or volcano can bind its unit while the unit is still pending
registration. The cast then caches `u32::MAX` as its target ID. Registration
assigns the unit its permanent ID, while the live sync checksum continues
to use the cast's cached value. [Saving](../../crates/ee_game/src/gamecpp/persist_parts.rs)
writes the unit's current ID without changing the active cast or checksum.

The legacy format stores only one target ID. Restore uses that ID to
reconnect the unit, so the restored checksum can differ from uninterrupted
play while the cast is active. The file does not say whether the unit was
pending when the cast bound it.

## Between-tick simulation checkpoint

[CalamityCheckpoint](../../crates/ee_sim/src/tech/calamity_checkpoint.rs)
stores class slots, numeric state, the current IDs of held units, helper
membership and the next helper ID. It keeps current links separate from
the cached checksum fields. Restore into an empty manager after restoring
the matching classes and units. Include dying units that still have holders.
The destination must already include gameplay effects such as sight bonuses.

Restoration validates all links and holder counts before installing the
first order. It does not repeat casting, payment or media creation. Saved
data contains no live address or visual reservation. The checkpoint is
typed in-memory data for this subsystem. It does not change the legacy
file layout or constitute a full match archive.

## Remaining boundaries

The former game start output, class execution adapter and capture-driven
update have been deleted. The game still reads and writes legacy records,
resolves sound and art, projects camera shake and records observations.
Class checks operate on world views. These changes do not by themselves
establish portable save identity, identical effect handles with delayed
delivery, or a complete game-independent match loader.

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
