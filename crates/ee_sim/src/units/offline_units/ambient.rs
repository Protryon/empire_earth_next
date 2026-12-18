//! The installed class owns its script and command addresses. Only the
//! identity of a leaf action and the actor's decay clock are portable.
use crate::{
    ids::ActionHandle,
    unit_ids::{EEUnitActionID, EEUnitCategory},
    units::script,
    world::{Unit, UnitClass},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};

const AMBIENT: u32 = EEUnitCategory::kUnitCategoryAmbient as u32;
const IDLE: u32 = EEUnitActionID::kActionIdle as u32;
const ROTTING: u32 = EEUnitActionID::kActionUnitRotting as u32;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ambient {
    script: Vec<u8>,
    action: u32,
    complex: i32,
    pub(super) remaining: i32,
}

impl Ambient {
    pub(super) fn capture(world: &World, unit: &Unit) -> Result<Option<Self>, &'static str> {
        let Some(command) = unit.complex.mCommand else { return Ok(None) };
        let class = unit.unit.mUnitClass.and_then(|id| world.class(id)).ok_or("command without class")?;
        let action = script::registered_command(world, Some(command)).ok_or("unregistered unit command")?;
        let (name, handle) = script::leaf_command(world, class, action).ok_or("unsupported script action")?;
        let value = Self {
            script: name.to_vec(),
            action,
            complex: class.fields.mIsComplex,
            remaining: unit.complex.mRottingAwayTime,
        };
        if handle != command || !value.valid() || class.fields.mCategory != AMBIENT {
            return Err("unsupported ambient command");
        }
        Ok(Some(value))
    }

    fn valid(&self) -> bool {
        !self.script.is_empty()
            && u16::try_from(self.script.len()).is_ok()
            && matches!(self.complex, 0 | 1)
            && match self.action {
                IDLE => self.remaining == 0,
                ROTTING => self.remaining >= 0,
                _ => false,
            }
    }

    pub(super) fn resolve(&self, world: &World, class: &UnitClass) -> Result<ActionHandle, &'static str> {
        let (name, command) = script::leaf_command(world, class, self.action).ok_or("missing ambient action")?;
        if name != self.script || class.fields.mCategory != AMBIENT || class.fields.mIsComplex != self.complex {
            return Err("ambient definition mismatch");
        }
        Ok(command)
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        file.write_u16(self.script.len() as u16)?;
        for &byte in &self.script {
            file.write_u8(byte)?;
        }
        file.write_u32(self.action)?;
        file.write_i32(self.complex)?;
        file.write_i32(self.remaining)
    }

    pub(super) fn read(file: &mut MemoryBuffer) -> ee_base::fs::Result<Self> {
        let script = (0..file.read_u16()?).map(|_| file.read_u8()).collect::<ee_base::fs::Result<_>>()?;
        let value = Self { script, action: file.read_u32()?, complex: file.read_i32()?, remaining: file.read_i32()? };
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
            return worker.resolve(world, class);
        }
        let Some(command) = &idle.ambient else {
            return Ok(None);
        };
        let class = self.binding.class.as_ref().and_then(|c| world.class(c.id)).ok_or("missing ambient class")?;
        command.resolve(world, class).map(Some)
    }
}
