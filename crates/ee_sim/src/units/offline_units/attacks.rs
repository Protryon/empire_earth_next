//! An attack queue owns one target reference. Its attacker is the queue owner.
//! Rebind both only after every unit and spatial node is installed.
use super::UnitArchive;
use crate::{
    combat::{goal_attack::EeCombatAttackGoal, goal_objects::AttackActivity},
    ids::{SavedUnitId, UnitHandle},
    world::{unit::UnitsById, UnitClass},
    World,
};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Attack {
    pub target: SavedUnitId,
    pub tile: [i32; 2],
    pub location: [u32; 3],
    pub sidestep: u32,
    pub convert: bool,
    pub player_counted: bool,
    pub nonhuman: bool,
    pub projectile: bool,
}

const RESTORE: AttackActivity = AttackActivity::Restore { live: true };

impl Attack {
    pub fn capture(
        world: &World,
        ids: &UnitsById,
        owner: SavedUnitId,
        goal: EeCombatAttackGoal,
    ) -> Result<Self, &'static str> {
        let attacker = UnitHandle::opt_u64(goal.attacker);
        if ids.saved(world, attacker) != Ok(owner) {
            return Err("unsupported attack owner");
        }
        Self::for_actor(world, ids, attacker, goal)
    }

    // The group retained its own target and booked an attack at construction.
    // After cloning member orders it clears only the attacker handle. The
    // first remaining member represents the same player for count validation.
    pub fn for_actor(
        world: &World,
        ids: &UnitsById,
        actor: u64,
        goal: EeCombatAttackGoal,
    ) -> Result<Self, &'static str> {
        let owner = ids.saved(world, actor).map_err(|_| "missing attack actor")?;
        let target = UnitHandle::opt_u64(goal.target);
        let unit = |handle: u64| world.units().get_by_handle(handle).ok_or("missing attack unit");
        let class = |handle| {
            world.class(unit(handle)?.unit.mUnitClass.ok_or("classless attack unit")?).ok_or("missing attack class")
        };
        if goal.convert > 1 {
            return Err("invalid attack conversion flag");
        }
        let player = world.player(owner.player().ok_or("invalid attack owner")?).ok_or("missing attack player")?;
        Ok(Self {
            target: ids.saved(world, target).map_err(|_| "missing attack target")?,
            tile: goal.tile,
            location: goal.location,
            sidestep: goal.sidestep,
            convert: goal.convert != 0,
            player_counted: RESTORE.counts(class(target)?.fields.mFamily),
            nonhuman: !player.is_human(),
            projectile: class(actor)?.fields.mIsProjectile,
        })
    }

    pub fn write(self, f: &mut MemoryBuffer) -> ee_base::fs::Result<u8> {
        f.write_u32(self.target.raw())?;
        for v in self.location {
            f.write_u32(v)?;
        }
        for v in self.tile {
            f.write_i32(v)?;
        }
        f.write_u32(self.sidestep)?;
        Ok(u8::from(self.convert) << 3 | u8::from(self.player_counted) << 4 | u8::from(self.nonhuman) << 5)
    }

    pub fn read(f: &mut MemoryBuffer) -> ee_base::fs::Result<(Self, u8)> {
        let target = SavedUnitId::new(f.read_u32()?);
        let location = [f.read_u32()?, f.read_u32()?, f.read_u32()?];
        let tile = [f.read_i32()?, f.read_i32()?];
        let sidestep = f.read_u32()?;
        let flags = f.read_u8()?;
        Ok((
            Self {
                target,
                location,
                tile,
                sidestep,
                convert: flags & 8 != 0,
                player_counted: flags & 16 != 0,
                nonhuman: flags & 32 != 0,
                // The queue tag or group flags carry the owner classification.
                projectile: false,
            },
            flags,
        ))
    }

    // Validate dependencies before allocating units. A change of player kind,
    // projectile status or target family could change which counters the destructor decrements.
    pub fn check_content(self, world: &World, archive: &UnitArchive, owner: SavedUnitId) -> Result<(), &'static str> {
        let class = |id| -> Result<&UnitClass, &'static str> {
            let binding = &archive.rows.get(&id).ok_or("missing attack unit")?.binding;
            world.class(binding.class.as_ref().ok_or("classless attack unit")?.id).ok_or("missing attack class")
        };
        let player = world.player(owner.player().ok_or("invalid attack owner")?).ok_or("missing attack player")?;
        if class(owner)?.fields.mIsProjectile != self.projectile
            || player.is_human() == self.nonhuman
            || RESTORE.counts(class(self.target)?.fields.mFamily) != self.player_counted
        {
            return Err("mismatched attack accounting");
        }
        Ok(())
    }

    // StartAttack and EndAttack count projectile orders on the player,
    // but never register a projectile as an attacker of the target.
    pub fn counts_on_target(self) -> bool {
        self.nonhuman && !self.projectile
    }

    pub fn restore_target_count(self, world: &mut World, key: crate::ids::UnitId) {
        let u = world.units_mut().get_mut(key).unwrap();
        if self.counts_on_target() && u.rts.mTileNode.is_some() {
            u.complex.mNumAttackers = u.complex.mNumAttackers.wrapping_add(1);
        }
    }

    pub fn bind(self, world: &mut World, ids: &UnitsById, attacker: u64, fresh: bool) -> EeCombatAttackGoal {
        let key = ids.resolve(self.target).expect("validated attack target");
        let target = world.units().key_of(key);
        let attacker = UnitHandle::from_u64(attacker);
        if fresh {
            world.units_mut().add_holder(key).expect("retained attack target");
            RESTORE.apply(world, attacker, target);
        }
        // Row::apply resets the complex fields, even on in-place restore.
        self.restore_target_count(world, key);
        EeCombatAttackGoal {
            attacker,
            target,
            saved: None,
            tile: self.tile,
            location: self.location,
            sidestep: self.sidestep,
            convert: u8::from(self.convert),
        }
    }
}
