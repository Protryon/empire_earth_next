//! An attack queue owns one target reference. Its attacker is the queue owner.
//! Rebind both only after every unit and spatial node is installed.
use super::UnitArchive;
use crate::{
    combat::{goal_attack::EeCombatAttackGoal, goal_objects::AttackActivity},
    ids::SavedUnitId,
    world::{unit::UnitsById, UnitClass},
    World,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Attack {
    pub target: SavedUnitId,
    pub tile: [i32; 2],
    pub location: [u32; 3],
    pub sidestep: u32,
    pub convert: bool,
    pub player_counted: bool,
    pub nonhuman: bool,
}

const RESTORE: AttackActivity = AttackActivity::Restore { live: true };

impl Attack {
    pub fn capture(
        world: &World,
        ids: &UnitsById,
        owner: SavedUnitId,
        goal: EeCombatAttackGoal,
    ) -> Result<Self, &'static str> {
        let unit = |handle| world.units().get_by_handle(handle).ok_or("missing attack unit");
        let class = |handle| {
            world.class(unit(handle)?.unit.mUnitClass.ok_or("classless attack unit")?).ok_or("missing attack class")
        };
        if ids.saved(world, goal.attacker) != Ok(owner)
            || goal.convert > 1
            || class(goal.attacker)?.fields.mIsProjectile
        {
            return Err("unsupported attack owner");
        }
        let player = world.player(owner.player().ok_or("invalid attack owner")?).ok_or("missing attack player")?;
        Ok(Self {
            target: ids.saved(world, goal.target).map_err(|_| "missing attack target")?,
            tile: goal.tile,
            location: goal.location,
            sidestep: goal.sidestep,
            convert: goal.convert != 0,
            player_counted: RESTORE.counts(class(goal.target)?.fields.mFamily),
            nonhuman: !player.is_human(),
        })
    }

    // Validate dependencies before allocating units. A change of player kind
    // or target family could change which counters the destructor decrements.
    pub fn check_content(self, world: &World, archive: &UnitArchive, owner: SavedUnitId) -> Result<(), &'static str> {
        let class = |id| -> Result<&UnitClass, &'static str> {
            let binding = &archive.rows.get(&id).ok_or("missing attack unit")?.binding;
            world.class(binding.class.as_ref().ok_or("classless attack unit")?.id).ok_or("missing attack class")
        };
        let player = world.player(owner.player().ok_or("invalid attack owner")?).ok_or("missing attack player")?;
        if class(owner)?.fields.mIsProjectile
            || player.is_human() == self.nonhuman
            || RESTORE.counts(class(self.target)?.fields.mFamily) != self.player_counted
        {
            return Err("mismatched attack accounting");
        }
        Ok(())
    }

    pub fn bind(self, world: &mut World, ids: &UnitsById, attacker: u64, fresh: bool) -> EeCombatAttackGoal {
        let key = ids.resolve(self.target).expect("validated attack target");
        let target = world.units().handle_of(key).expect("installed attack target");
        if fresh {
            world.units_mut().add_holder(key).expect("retained attack target");
            RESTORE.apply(world, attacker, target);
        }
        // Row::apply resets the complex fields, even on in-place restore.
        let u = world.units_mut().get_mut(key).unwrap();
        if self.nonhuman && u.rts.mTileNode.is_some() {
            u.complex.mNumAttackers += 1;
        }
        EeCombatAttackGoal {
            attacker,
            target,
            tile: self.tile,
            location: self.location,
            sidestep: self.sidestep,
            convert: u8::from(self.convert),
        }
    }
}
