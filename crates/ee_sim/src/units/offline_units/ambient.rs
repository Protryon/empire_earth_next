//! The installed class owns its script and command addresses. Legacy leaf
//! actions bind by name. Linked actions require the full script signature.
use crate::{
    ids::ActionHandle,
    unit_ids::{EEUnitActionID, EEUnitCategory},
    units::script,
    world::{Unit, UnitClass},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};

#[derive(Clone, Debug, PartialEq)]
enum Definition {
    Leaf(Vec<u8>),
    Linked(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ambient {
    script: Definition,
    action: EEUnitActionID,
    complex: i32,
    pub(super) remaining: i32,
}

impl Ambient {
    pub(super) fn capture(world: &World, unit: &Unit) -> Result<Option<Self>, &'static str> {
        let Some(command) = unit.complex.command else { return Ok(None) };
        let class = unit.unit.unit_class.and_then(|id| world.class(id)).ok_or("command without class")?;
        let action = script::registered_command(world, Some(command)).ok_or("unregistered unit command")?;
        let (script, handle) = if let Some((name, handle)) = script::leaf_command(world, class, action) {
            if name.is_empty() || u16::try_from(name.len()).is_err() {
                return Err("invalid ambient script name");
            }
            (Definition::Leaf(name.to_vec()), handle)
        } else {
            let (handle, hash) = script::command_signature(world, class, action).ok_or("unsupported script action")?;
            (Definition::Linked(hash), handle)
        };
        let value =
            Self { script, action, complex: class.fields.is_complex, remaining: unit.complex.rotting_away_time };
        if handle != command || !value.valid() || class.fields.category != EEUnitCategory::kUnitCategoryAmbient {
            return Err("unsupported ambient command");
        }
        Ok(Some(value))
    }

    fn valid(&self) -> bool {
        matches!(self.complex, 0 | 1)
            && match self.action {
                EEUnitActionID::kActionIdle => self.remaining == 0,
                EEUnitActionID::kActionUnitRotting => self.remaining >= 0,
                _ => false,
            }
    }

    pub(super) fn resolve(&self, world: &World, class: &UnitClass) -> Result<ActionHandle, &'static str> {
        if class.fields.category != EEUnitCategory::kUnitCategoryAmbient || class.fields.is_complex != self.complex {
            return Err("ambient definition mismatch");
        }
        match &self.script {
            Definition::Leaf(expected) => script::leaf_command(world, class, self.action)
                .filter(|(name, _)| *name == expected.as_slice())
                .map(|(_, command)| command),
            Definition::Linked(expected) => script::command_signature(world, class, self.action)
                .filter(|(_, hash)| hash == expected)
                .map(|(command, _)| command),
        }
        .ok_or("ambient definition mismatch")
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        match &self.script {
            Definition::Leaf(name) => {
                file.write_u16(name.len() as u16)?;
                for &byte in name {
                    file.write_u8(byte)?;
                }
            }
            Definition::Linked(hash) => {
                // Zero was never a valid name length in the leaf format.
                file.write_u16(0)?;
                file.write_u32(*hash as u32)?;
                file.write_u32((*hash >> 32) as u32)?;
            }
        }
        file.write_u32(self.action as u32)?;
        file.write_i32(self.complex)?;
        file.write_i32(self.remaining)
    }

    pub(super) fn read(file: &mut MemoryBuffer) -> ee_base::fs::Result<Self> {
        let script = match file.read_u16()? {
            0 => Definition::Linked(u64::from(file.read_u32()?) | (u64::from(file.read_u32()?) << 32)),
            len => Definition::Leaf((0..len).map(|_| file.read_u8()).collect::<ee_base::fs::Result<_>>()?),
        };
        let action = EEUnitActionID::from_id(file.read_u32()?).ok_or(Error::Failed)?;
        let value = Self { script, action, complex: file.read_i32()?, remaining: file.read_i32()? };
        if !value.valid() {
            return Err(Error::Failed);
        }
        Ok(value)
    }
}

impl super::Row {
    pub(super) fn command(&self, world: &World) -> Result<Option<ActionHandle>, &'static str> {
        let Some(idle) = &self.idle else { return Ok(None) };
        idle.check_behavior(world)?;
        if let Some(worker) = &idle.worker {
            let class = self.binding.class.as_ref().and_then(|c| world.class(c.id)).ok_or("missing worker class")?;
            if worker.has_turrets() {
                worker.check_turrets(world, self.stats(world)?)?;
            }
            return worker.resolve(world, class);
        }
        let Some(command) = &idle.ambient else {
            return Ok(None);
        };
        let class = self.binding.class.as_ref().and_then(|c| world.class(c.id)).ok_or("missing ambient class")?;
        command.resolve(world, class).map(Some)
    }
}
