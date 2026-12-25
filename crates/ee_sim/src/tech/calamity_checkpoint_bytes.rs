//! ECAL v1. Little-endian words and one-byte booleans. Each order uses the
//! regular calamity field stream, with a separate pair of live unit IDs
//! because cached IDs can predate registration. No viewer data or effect
//! handles. Helper bodies use the save revision with both spread timers.
use super::{CalamityCheckpoint, Error, SavedCalamity, SavedContagion, SavedUnitId};
use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::CalamityId;
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::tech::calamity_class::kind_number;
use crate::tech::calamity_record::{self as record, CalamityFile, CalamityIo};
use crate::tech::contagion_save::{self, ContagionFile, ContagionNumber};

const HEADER: &[u8] = b"ECAL\x01";

enum Stream<'a> {
    Read(&'a [u8]),
    Write(Vec<u8>),
}

impl Stream<'_> {
    fn transfer<const N: usize>(&mut self, bytes: &mut [u8; N]) -> Result<(), Error> {
        match self {
            Self::Write(out) => out.extend_from_slice(bytes),
            Self::Read(input) => {
                let (value, tail) = input.split_first_chunk::<N>().ok_or(Error::InvalidBytes)?;
                *bytes = *value;
                *input = tail;
            }
        }
        Ok(())
    }

    fn word(&mut self, value: u32) -> Result<u32, Error> {
        let mut bytes = value.to_le_bytes();
        self.transfer(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn count(&mut self, len: usize) -> Result<usize, Error> {
        let count = self.word(u32::try_from(len).map_err(|_| Error::Oversized)?)? as usize;
        // Every element in every variable-length list uses at least one word.
        if matches!(self, Self::Read(input) if count > input.len() / 4) {
            return Err(Error::InvalidBytes);
        }
        Ok(count)
    }

    fn link(&mut self, id: Option<SavedUnitId>) -> Result<Option<SavedUnitId>, Error> {
        if id.is_some_and(|id| id.raw() == u32::MAX) {
            return Err(Error::InvalidOrder);
        }
        let raw = self.word(id.map_or(u32::MAX, SavedUnitId::raw))?;
        Ok((raw != u32::MAX).then(|| SavedUnitId::new(raw)))
    }

    fn float(&mut self, value: &mut f32) -> Result<(), Error> {
        *value = f32::from_bits(self.word(value.to_bits())?);
        Ok(())
    }
}

fn status(result: Result<(), Error>) -> i32 {
    i32::from(result.is_err())
}

impl ContagionFile for Stream<'_> {
    fn number(&mut self, number: ContagionNumber<'_>) -> i32 {
        use ContagionNumber::*;
        status(match number {
            ReadUlong(v) => self.word(0).map(|n| *v = n),
            ReadLong(v) => self.word(0).map(|n| *v = n as i32),
            ReadFloat(v) => self.float(v),
            WriteUlong(v) => self.word(v).map(drop),
            WriteLong(v) => self.word(v as u32).map(drop),
            WriteFloat(v) => self.word(v.to_bits()).map(drop),
        })
    }
}

#[derive(PartialEq)]
enum Layout {
    Portable,
    Native,
}

struct Order<'a, 'b> {
    layout: Layout,
    stream: &'a mut Stream<'b>,
    row: SavedCalamity,
}

impl CalamityIo for Order<'_, '_> {
    fn read_ulong(&mut self, out: &mut u32) -> i32 {
        self.stream.number(ContagionNumber::ReadUlong(out))
    }
    fn read_long(&mut self, out: &mut i32) -> i32 {
        self.stream.number(ContagionNumber::ReadLong(out))
    }
    fn read_f32(&mut self, out: &mut f32) -> i32 {
        self.stream.number(ContagionNumber::ReadFloat(out))
    }
    fn read_bool(&mut self, out: &mut bool) -> i32 {
        let mut flag = [0];
        if self.stream.transfer(&mut flag).is_err() || flag[0] > 1 {
            return 1;
        }
        *out = flag[0] == 1;
        0
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        self.stream.number(ContagionNumber::WriteUlong(value))
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.stream.number(ContagionNumber::WriteLong(value))
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.stream.number(ContagionNumber::WriteFloat(value))
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        status(self.stream.transfer(&mut [u8::from(value)]))
    }
}

impl CalamityFile for Order<'_, '_> {
    fn rectangle(&mut self) -> i32 {
        let r = &mut self.row.rectangle;
        let coordinates = match self.layout {
            Layout::Portable => [&mut r.bottom, &mut r.left, &mut r.right, &mut r.top],
            Layout::Native => [&mut r.left, &mut r.top, &mut r.right, &mut r.bottom],
        };
        status(coordinates.into_iter().try_for_each(|v| self.stream.float(v)))
    }
    fn target_location(&mut self) -> i32 {
        let p = &mut self.row.location;
        status([&mut p.x, &mut p.y, &mut p.z].into_iter().try_for_each(|v| self.stream.float(v)))
    }
    fn shake_location(&mut self) -> i32 {
        if self.layout == Layout::Native {
            return status(self.stream.transfer(&mut [0; 12]));
        }
        0
    }
    fn effect_generation(&mut self) -> i32 {
        let values = &mut self.row.generations;
        let Ok(count) = self.stream.count(values.len()) else { return 1 };
        values.resize(count, 0);
        status(values.iter_mut().try_for_each(|v| self.stream.word(*v as u32).map(|n| *v = n as i32)))
    }
    fn class(&mut self) -> i32 {
        let row = self
            .stream
            .word(self.row.calamity.raw().into())
            .and_then(|n| u16::try_from(n).map_err(|_| Error::MissingClass));
        status(row.map(|n| self.row.calamity = CalamityId::new(n)))
    }
    fn tile_x(&mut self) -> i32 {
        status(self.stream.word(self.row.tile.x).map(|n| self.row.tile.x = n))
    }
    fn tile_y(&mut self) -> i32 {
        status(self.stream.word(self.row.tile.y).map(|n| self.row.tile.y = n))
    }
    fn effect_handle(&mut self) -> i32 {
        if self.layout == Layout::Native {
            return status(self.stream.transfer(&mut [0; 4]));
        }
        0
    }
    fn target_id(&mut self, _sim_world: &crate::World) -> u32 {
        self.row.fields.target_unit_id
    }
    fn caster_id(&mut self, _sim_world: &crate::World) -> u32 {
        self.row.fields.originating_unit_id
    }
}

impl CalamityCheckpoint {
    /// Serialize a captured checkpoint. The destination still supplies class
    /// definitions and the unit archive, as for [Self::restore].
    pub fn encode(&self, sim_world: &crate::World) -> Result<Vec<u8>, Error> {
        self.validate()?;
        let mut stream = Stream::Write(HEADER.to_vec());
        stream.count(self.orders.len())?;
        for order in &self.orders {
            stream.word(kind_number(order.kind) as u32)?;
            stream.link(order.target)?;
            stream.link(order.caster)?;
            u32::try_from(order.generations.len()).map_err(|_| Error::Oversized)?;
            let mut file = Order { layout: Layout::Portable, stream: &mut stream, row: order.clone() };
            record::save_fields(&mut file, &order.fields, sim_world).map_err(|_| Error::InvalidBytes)?;
        }
        stream.count(self.helpers.len())?;
        for helper in &self.helpers {
            stream.word(helper.order)?;
            u32::try_from(helper.units.len()).map_err(|_| Error::Oversized)?;
            let ids: Vec<_> = helper.units.iter().map(|id| id.raw()).collect();
            if ids.contains(&u32::MAX) {
                return Err(Error::InvalidHelper(helper.fields.helper_id));
            }
            if contagion_save::helper_save(&mut stream, &ids, &helper.fields) != 0 {
                return Err(Error::InvalidBytes);
            }
        }
        stream.word(self.next_helper_id as u32)?;
        let Stream::Write(bytes) = stream else { unreachable!() };
        Ok(bytes)
    }

    /// Parse a complete checkpoint without acquiring any destination holders.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        let mut stream = Stream::Read(bytes.strip_prefix(HEADER).ok_or(Error::InvalidBytes)?);
        let mut checkpoint = Self::default();
        for _ in 0..stream.count(0)? {
            let row = SavedCalamity {
                kind: Calamity::from_id(stream.word(0)?),
                target: stream.link(None)?,
                caster: stream.link(None)?,
                calamity: CalamityId::new(0),
                fields: Default::default(),
                location: Default::default(),
                rectangle: Default::default(),
                tile: Default::default(),
                generations: Vec::new(),
            };
            let mut fields = Default::default();
            let mut file = Order { layout: Layout::Portable, stream: &mut stream, row };
            record::load_fields(&mut file, &mut fields).map_err(|_| Error::InvalidBytes)?;
            file.row.fields = fields;
            checkpoint.orders.push(file.row);
        }
        for _ in 0..stream.count(0)? {
            let order = stream.word(0)?;
            let mut fields = Default::default();
            let mut ids = Vec::new();
            if contagion_save::helper_load(&mut stream, &mut ids, &mut fields, 0, 273) != 0 {
                return Err(Error::InvalidBytes);
            }
            if ids.contains(&u32::MAX) {
                return Err(Error::InvalidHelper(fields.helper_id));
            }
            let units = ids.into_iter().map(SavedUnitId::new).collect();
            checkpoint.helpers.push(SavedContagion { order, fields, units });
        }
        checkpoint.next_helper_id = stream.word(0)? as i32;
        if !matches!(stream, Stream::Read([])) {
            return Err(Error::InvalidBytes);
        }
        checkpoint.validate()?;
        Ok(checkpoint)
    }
}

impl CalamityCheckpoint {
    /// Native chunk 11. Unlike ECAL, the file saves current unit IDs in
    /// the fields themselves. Resolve only installed player buckets here.
    /// No holder is acquired until the entire checkpoint has been checked.
    pub(crate) fn from_native(world: &crate::World, bytes: &[u8], version: (u32, u32)) -> Result<Self, Error> {
        use crate::tech::calamity_class::ClassKey;
        let mut stream = Stream::Read(bytes);
        let mut checkpoint = Self::default();
        let classes = &world.calamity_classes;
        let live = |id: SavedUnitId| {
            let Some(player) = id.player() else {
                return false;
            };
            world
                .player_key(player)
                .is_some_and(|player| crate::units::player_units::player_unit_in(world, player, id.raw()).is_some())
        };
        let mut slots = Vec::new();
        for _ in 0..stream.count(0)? {
            let row = SavedCalamity {
                kind: None,
                target: None,
                caster: None,
                calamity: CalamityId::new(0),
                fields: Default::default(),
                location: Default::default(),
                rectangle: Default::default(),
                tile: Default::default(),
                generations: Vec::new(),
            };
            let mut file = Order { layout: Layout::Native, stream: &mut stream, row };
            let mut fields = Default::default();
            record::load_fields(&mut file, &mut fields).map_err(|_| Error::InvalidBytes)?;
            let mut row = file.row;
            let class = classes.class(ClassKey::Index(row.calamity)).ok_or(Error::MissingClass)?;
            row.kind = class.kind;
            row.fields = fields;
            row.target = fields.has_target_unit.then(|| SavedUnitId::new(fields.target_unit_id));
            row.fields.target_unit_id = class.named_target(fields.target_unit_id);
            row.caster = (fields.originating_unit_id != u32::MAX).then(|| SavedUnitId::new(fields.originating_unit_id));
            // A cast may hold dead units, which the save lists as ghosts.
            // Native repair deletes casts whose references disappeared. Do
            // not shift later contagion indices when a record is discarded.
            let held = |id: SavedUnitId| live(id) || crate::units::world_save::has_ghost_record(world, id.raw());
            if row.caster.into_iter().chain(row.target).any(|id| !held(id)) {
                slots.push(None);
                continue;
            }
            // FSLoadVector appends to the six entries on the new record.
            row.generations.splice(..0, [0; 6]);
            slots.push(Some(checkpoint.orders.len() as u32));
            checkpoint.orders.push(row);
        }
        for _ in 0..stream.count(0)? {
            let slot = stream.word(0)? as usize;
            let mut fields = Default::default();
            let mut ids = Vec::new();
            if contagion_save::helper_load(&mut stream, &mut ids, &mut fields, version.0, version.1) != 0 {
                return Err(Error::InvalidBytes);
            }
            let Some(&order) = slots.get(slot) else {
                return Err(Error::InvalidHelper(fields.helper_id));
            };
            let Some(order) = order else {
                continue;
            };
            let units = ids.into_iter().map(SavedUnitId::new).filter(|&id| live(id)).collect();
            checkpoint.next_helper_id = checkpoint.next_helper_id.max(fields.helper_id);
            checkpoint.helpers.push(SavedContagion { order, fields, units });
        }
        if SaveVersion::from(version).has(SaveFeature::ContagionCounter) {
            checkpoint.next_helper_id = checkpoint.next_helper_id.max(stream.word(0)? as i32);
        }
        if !matches!(stream, Stream::Read([])) {
            return Err(Error::InvalidBytes);
        }
        checkpoint.validate()?;
        Ok(checkpoint)
    }
}
