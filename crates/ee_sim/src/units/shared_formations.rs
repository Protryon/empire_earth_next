//! The formations that several groups hold together, in a save. An order's group takes the formation of the player's
//! selection by reference, so the groups of all of a computer player's orders share one, and each order that places it
//! turns it for the others: a path that arrives later lays out its steps with the last order's facing. A save of
//! active groups has a copy of the formation for each group, which would part them.

use super::save_prim::SaveIo;
use super::world_save::player_at;
use crate::formations::units::{
    formation_dereference_in, formation_fields_in, formation_fields_mut_in, formation_new_in, replace_group_in,
    EeFormationFields, FormationSource,
};
use crate::ids::GroupId;
use crate::world::{group::GroupKind, World};

const NONE: u32 = u32::MAX;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SharedFormations {
    /// each formation once, in the order in which the groups name them
    formations: Vec<EeFormationFields>,
    /// each player's groups in the order of [`holders`]: the formation's index
    groups: Vec<Vec<Option<u32>>>,
}

/// The groups of the player in `slot` whose formations the simulation reads: the selection that takes the network's
/// orders, the hot-key groups, then the running and the pending groups as the save lists them.
fn holders(world: &World, slot: usize) -> Vec<Option<GroupId>> {
    let Some(player) = player_at(world, slot).and_then(|id| world.player(id)) else { return Vec::new() };
    let objects = &player.objects;
    let mut groups: Vec<_> = std::iter::once(objects.mActiveGroup).chain(objects.mGroups).collect();
    if let Some(lists) = &player.group_lists {
        let active = |id: &GroupId| world.groups().get(*id).is_some_and(|group| group.kind == GroupKind::Active);
        groups.extend(lists.running.iter().chain(&lists.pending).copied().filter(active).map(Some));
    }
    groups
}

impl SharedFormations {
    pub(super) fn capture(world: &World, players: usize) -> Self {
        let mut handles = Vec::new();
        let mut groups = Vec::new();
        for slot in 0..players {
            let formation = |group: Option<GroupId>| world.groups().get(group?).map(|g| g.formation);
            let indices = holders(world, slot).into_iter().map(|group| {
                let handle = formation(group).filter(|&handle| handle != 0)?;
                let index = handles.iter().position(|&h| h == handle).unwrap_or_else(|| {
                    handles.push(handle);
                    handles.len() - 1
                });
                Some(index as u32)
            });
            groups.push(indices.collect());
        }
        let formations = handles.into_iter().map(|handle| *formation_fields_in(world, handle)).collect();
        Self { formations, groups }
    }

    pub(super) fn save<F: SaveIo + ?Sized>(&self, file: &mut F) -> i32 {
        self.write(file).err().unwrap_or(0)
    }

    fn write<F: SaveIo + ?Sized>(&self, file: &mut F) -> Result<(), i32> {
        done(file.write_ulong(self.formations.len() as u32))?;
        for f in &self.formations {
            done(file.write_long(f.mType))?;
            for &value in f.mOrientation.iter().flatten().chain(&f.mCenter).chain([&f.mHeading, &f.mMinRadius]) {
                done(file.write_float(value))?;
            }
            done(file.write_bool(f.mB5C))?;
        }
        done(file.write_ulong(self.groups.len() as u32))?;
        for groups in &self.groups {
            done(file.write_ulong(groups.len() as u32))?;
            for index in groups {
                done(file.write_ulong(index.unwrap_or(NONE)))?;
            }
        }
        Ok(())
    }

    pub(super) fn load<F: SaveIo + ?Sized>(file: &mut F) -> Result<Self, i32> {
        let mut state = Self::default();
        for _ in 0..read_word(file)? {
            let mut f = EeFormationFields::default();
            done(file.read_long(&mut f.mType))?;
            let frame = f.mOrientation.iter_mut().flatten().chain(&mut f.mCenter);
            for value in frame.chain([&mut f.mHeading, &mut f.mMinRadius]) {
                done(file.read_float(value))?;
            }
            done(file.read_bool(&mut f.mB5C))?;
            state.formations.push(f);
        }
        for _ in 0..read_word(file)? {
            let mut groups = Vec::new();
            for _ in 0..read_word(file)? {
                let index = read_word(file)?;
                groups.push((index != NONE).then_some(index));
            }
            state.groups.push(groups);
        }
        Ok(state)
    }

    /// Whether a staged world can take these formations.
    pub(super) fn is_valid(&self, players: usize) -> bool {
        let finite = |f: &EeFormationFields| {
            f.mOrientation.iter().flatten().chain(&f.mCenter).chain([&f.mHeading, &f.mMinRadius]).all(|v| v.is_finite())
        };
        self.groups.len() == players
            && self.formations.iter().all(|f| (0..8).contains(&f.mType) && f.mMinRadius >= 0. && finite(f))
            && self.groups.iter().flatten().flatten().all(|&index| (index as usize) < self.formations.len())
    }

    /// After the active groups are back. Whether every player has the saved groups; one with others keeps the copies.
    pub(super) fn restore(&self, world: &mut World) -> bool {
        let handles: Vec<_> = self
            .formations
            .iter()
            .map(|fields| {
                let handle = formation_new_in(world, fields.mType);
                if handle != 0 {
                    *formation_fields_mut_in(world, handle) = *fields;
                }
                handle
            })
            .collect();
        let mut complete = true;
        for (slot, saved) in self.groups.iter().enumerate() {
            let groups = holders(world, slot);
            if groups.len() != saved.len() {
                complete = false;
                continue;
            }
            for (group, index) in groups.into_iter().zip(saved) {
                let Some(group) = group.filter(|&id| world.groups().get(id).is_some()) else { continue };
                let handle = index.and_then(|index| handles.get(index as usize)).copied().unwrap_or(0);
                if handle != 0 {
                    replace_group_in(world, group, FormationSource::Shared(handle));
                }
            }
        }
        // Only the groups keep them.
        for handle in handles {
            formation_dereference_in(world, handle);
        }
        complete
    }
}

fn done(status: i32) -> Result<(), i32> {
    if status == 0 {
        Ok(())
    } else {
        Err(status)
    }
}

fn read_word<F: SaveIo + ?Sized>(file: &mut F) -> Result<u32, i32> {
    let mut value = 0;
    done(file.read_ulong(&mut value))?;
    Ok(value)
}
