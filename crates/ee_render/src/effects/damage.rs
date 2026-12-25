//! The damage controller: the fires and smokes on a damaged unit, its children, and their handles in a save.

use crate::gfx::effect_state::{OpResult, SaveVersion, Stop};
use ee_base::fs::{FileIo, Result};
use ee_sim::world::effect_store::damage::{Action as DamageAction, Child};
pub use ee_sim::world::effect_store::damage::{Children as EeGfxEffectLists, DamageTick as EeGfxDamagedTick};

/// `EEEDamagedEffect`'s state: its child effects' handles (owned: made on first use, freed with the record) and the
/// finished flag (the fire functor sets it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxEffectDamaged {
    pub lists: Option<Box<EeGfxEffectLists>>,
    pub finished: bool,
}

impl EeGfxEffectDamaged {
    /// The finished flag and the children's handles (made on first use).
    fn parts(&mut self) -> (&mut bool, &mut EeGfxEffectLists) {
        (&mut self.finished, self.lists.get_or_insert_with(Box::default))
    }

    /// `EEEDamagedEffect::Step`: `Ended` at its end.
    pub fn step(&mut self, tick: &EeGfxDamagedTick, host: &mut impl DamagedHost) -> OpResult {
        let (finished, lists) = self.parts();
        damaged_step(finished, lists, tick, host)
    }

    /// `EEEDamagedEffect::Load`'s own reads.
    pub fn load(&mut self, file: &mut impl FileIo, version: SaveVersion) -> Result<()> {
        let (finished, lists) = self.parts();
        load_damaged(finished, lists, file, version)
    }

    /// `EEEDamagedEffect::Save`'s own writes (`has_linked2`: the graphic effect's linked effect 2 is set).
    pub fn save(&mut self, file: &mut impl FileIo, has_linked2: bool) -> Result<()> {
        let (finished, lists) = self.parts();
        save_damaged(*finished, lists, file, has_linked2)
    }
}

/// The world the damage controller's tick calls into, in the original's order.
pub trait DamagedHost {
    /// `CreateUnitEffect(unit, linked effect 1 or 2, &handle, 0, index, 0)`: the handle
    fn create(&mut self, secondary: bool, index: u32) -> u32;
    /// `DestroyEffect(handle)`
    fn destroy(&mut self, handle: u32);
}

/// `EEEDamagedEffect::Step`: one child effect (and its secondary) per damage tag point, more as the health drops;
/// none on a hidden unit; once finished, destroys them all and returns 7.
pub fn damaged_step<H: DamagedHost>(
    finished: &mut bool,
    lists: &mut EeGfxEffectLists,
    t: &EeGfxDamagedTick,
    host: &mut H,
) -> OpResult {
    let mut changes = t.step(finished, lists);
    while let Some(action) = changes.next_action(lists) {
        match action {
            DamageAction::Create(child, index) => {
                let handle = host.create(child == Child::Secondary, index);
                lists.created(child, handle);
            }
            DamageAction::Destroy(handle) => host.destroy(handle),
        }
    }
    if changes.expired {
        Err(Stop::Ended)
    } else {
        Ok(())
    }
}

/// `EEEDamagedEffect::Load`'s own reads after the base's (ignored): whether secondaries were saved, the handles,
/// and from 0.249 the finished flag; the first error.
pub fn load_damaged<F: FileIo>(
    finished: &mut bool,
    lists: &mut EeGfxEffectLists,
    f: &mut F,
    version: SaveVersion,
) -> Result<()> {
    let has_second = f.read_bool()?;
    for _ in 0..f.read_u32()? {
        lists.primary.push(f.read_u32()?);
        if has_second {
            lists.secondary.push(f.read_u32()?);
        }
    }
    if version >= SaveVersion::minor(0xf9) {
        *finished = f.read_bool()?;
    }
    Ok(())
}

/// `EEEDamagedEffect::Save`'s own writes after the base's (ignored): whether linked effect 2 is set, the handles
/// (each primary with its secondary), the finished flag; the first error.
pub fn save_damaged<F: FileIo>(finished: bool, lists: &EeGfxEffectLists, f: &mut F, has_linked2: bool) -> Result<()> {
    f.write_bool(has_linked2)?;
    f.write_u32(lists.primary.len() as u32)?;
    for (i, &primary) in lists.primary.iter().enumerate() {
        f.write_u32(primary)?;
        if has_linked2 {
            f.write_u32(lists.secondary.get(i).copied().unwrap_or(0))?;
        }
    }
    f.write_bool(finished)
}
