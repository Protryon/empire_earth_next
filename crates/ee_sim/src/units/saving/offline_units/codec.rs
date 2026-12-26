//! On-disk rows and ordered sections of a portable unit archive.
//! Each optional header wraps the remaining archive. Its payload follows
//! the wrapped archive, so the decoder reads bodies in reverse header order.

use super::*;
use ee_data::value_codecs::{transform_load, transform_save};
use lifetime::Mark;
use placement::PlacementFormat;

/// Row layout is independent of the optional sections that wrap it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowLayout {
    Ordinary,
    Mixed,
    Placed(PlacementFormat),
}

impl RowLayout {
    fn from_word(word: u32) -> Result<Self, &'static str> {
        use PlacementFormat::*;
        Ok(match &word.to_le_bytes() {
            b"EEU1" => Self::Ordinary,
            b"EEU2" => Self::Mixed,
            b"EEU3" => Self::Placed(Tiled),
            b"EEU4" => Self::Placed(Chain),
            b"EEUE" => Self::Placed(TileFootprints),
            b"EEUH" => Self::Placed(RegionFootprints),
            _ => return Err("unknown unit archive"),
        })
    }

    fn word(self) -> u32 {
        use PlacementFormat::*;
        u32::from_le_bytes(*match self {
            Self::Ordinary => b"EEU1",
            Self::Mixed => b"EEU2",
            Self::Placed(Tiled) => b"EEU3",
            Self::Placed(Chain) => b"EEU4",
            Self::Placed(TileFootprints) => b"EEUE",
            Self::Placed(RegionFootprints) => b"EEUH",
        })
    }
}

impl Row {
    fn write(&self, id: SavedUnitId, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        let b = &self.binding;
        file.write_u32(id.raw())?;
        file.write_u32(b.previous.map_or(u32::MAX, SavedUnitId::raw))?;
        file.write_u32(b.next.map_or(u32::MAX, SavedUnitId::raw))?;
        file.write_u8(
            u8::from(b.first)
                | u8::from(b.last) << 1
                | u8::from(b.registered) << 2
                | u8::from(b.indexed) << 3
                | u8::from(self.valid) << 4
                | u8::from(self.node_freed) << 5
                | u8::from(b.class.is_some()) << 6
                | u8::from(b.class.as_ref().is_some_and(|c| c.max_hp.is_some())) << 7,
        )?;
        if let Some(class) = &b.class {
            file.write_u16(class.id.raw())?;
            file.write_u32(class.kind.raw().into())?;
            file.write_u32(class.category as u32)?;
            if let Some(max) = class.max_hp {
                file.write_i32(max)?;
            }
        }
        file.write_i32(self.tile[0])?;
        file.write_i32(self.tile[1])?;
        file.write_i32(self.hit_points)?;
        file.write_u32(self.resource)?;
        file.write_i32(self.amount)?;
        transform_save(&self.location, file)?;
        file.write_f32(self.scale)?;
        file.write_u32(self.frame)
    }

    fn read(file: &mut MemoryBuffer) -> ee_base::fs::Result<(SavedUnitId, Self)> {
        let id = SavedUnitId::new(file.read_u32()?);
        let owner = id.player().ok_or(ee_base::fs::Error::Failed)?;
        let link = |id| (id != u32::MAX).then_some(SavedUnitId::new(id));
        let previous = link(file.read_u32()?);
        let next = link(file.read_u32()?);
        let bits = file.read_u8()?;
        let class = if bits & 64 != 0 {
            Some(Class {
                id: ClassId::new(file.read_u16()?),
                kind: ClassId::from_record(file.read_i32()?).ok_or(ee_base::fs::Error::Failed)?,
                category: EEUnitCategory::from_id(file.read_u32()?).ok_or(ee_base::fs::Error::Failed)?,
                max_hp: if bits & 128 != 0 { Some(file.read_i32()?) } else { None },
            })
        } else if bits & 128 != 0 {
            return Err(ee_base::fs::Error::Failed);
        } else {
            None
        };
        let binding = Binding {
            owner,
            class,
            previous,
            next,
            first: bits & 1 != 0,
            last: bits & 2 != 0,
            stored: false,
            registered: bits & 4 != 0,
            indexed: bits & 8 != 0,
        };
        Ok((
            id,
            Self {
                model: None,
                angles: None,
                binding,
                idle: None,
                resources: Resources::default(),
                tile: [file.read_i32()?, file.read_i32()?],
                valid: bits & 16 != 0,
                node_freed: bits & 32 != 0,
                dying: false,
                retired: false,
                ghost_tile: false,
                hit_points: file.read_i32()?,
                resource: file.read_u32()?,
                amount: file.read_i32()?,
                location: transform_load(file)?,
                scale: file.read_f32()?,
                frame: file.read_u32()?,
            },
        ))
    }
}

impl UnitArchive {
    pub fn encode(&self) -> Result<Vec<u8>, &'static str> {
        let mut file = MemoryBuffer::new(256, true, 1);
        let count = u32::try_from(self.rows.len()).map_err(|_| "too many units")?;
        let statuses = self.rows.iter().filter_map(|(&id, row)| {
            let status = row.idle.as_ref()?.status;
            (status != idle::Status::default()).then_some((id, status))
        });
        let status_count = statuses.clone().count() as u32; // bounded by the checked row count
        let model_count = self.rows.values().filter(|row| row.model.is_some()).count() as u32;
        self.past_attacks.header(&mut file)?;
        let ghosts = Mark::GhostTile.header(&self.rows, &mut file)?;
        let moving = self.rows.values().filter(|row| row.angles.is_some()).count() as u32;
        if moving != 0 {
            file.write_u32(MOVING_PARTS).map_err(|_| "cannot write moving part header")?;
        }
        let dying = Mark::Dying.header(&self.rows, &mut file)?;
        let retired = Mark::Retired.header(&self.rows, &mut file)?;
        if self.airports.present() {
            file.write_u32(AIRPORTS).map_err(|_| "cannot write airport header")?;
        }
        if !self.walkers.is_empty() {
            file.write_u32(WALKERS).map_err(|_| "cannot write walker header")?;
        }
        if self.launches.present() {
            file.write_u32(LAUNCHES).map_err(|_| "cannot write launch header")?;
        }
        if self.held.present() {
            file.write_u32(HELD).map_err(|_| "cannot write growth header")?;
        }
        if self.sites.present() {
            file.write_u32(SITES).map_err(|_| "cannot write construction site header")?;
        }
        if self.citizens.present() {
            file.write_u32(CITIZENS).map_err(|_| "cannot write citizen queue header")?;
        }
        if self.parts.present() {
            file.write_u32(PARTS).map_err(|_| "cannot write unit parts header")?;
        }
        if self.herds.present() {
            file.write_u32(HERDS).map_err(|_| "cannot write herd header")?;
        }
        if model_count != 0 {
            file.write_u32(MODELS).map_err(|_| "cannot write model header")?;
        }
        if self.contacts.present() {
            file.write_u32(CONTACTS).map_err(|_| "cannot write contacts header")?;
        }
        if status_count != 0 {
            file.write_u32(STATUS).map_err(|_| "cannot write unit status header")?;
        }
        if self.patrols.present() {
            file.write_u32(PATROLS).map_err(|_| "cannot write patrol header")?;
        }
        let with_pool = self.pool != PoolCheckpoint::default();
        if with_pool {
            file.write_u32(POOL).map_err(|_| "cannot write pool header")?;
        }
        if !self.selections.is_empty() {
            file.write_u32(if self.selections.has_orders() { GROUPS } else { SELECTIONS })
                .map_err(|_| "cannot write selection header")?;
        }
        if !self.cargo.is_empty() {
            file.write_u32(CARGO).map_err(|_| "cannot write cargo header")?;
        }
        if self.queued.present() {
            file.write_u32(if self.queued.tagged() { TAGGED_GOALS } else { LOCATIONS })
                .map_err(|_| "cannot write goal header")?;
        }
        if !self.activity.is_empty() {
            file.write_u32(ACTIVE).map_err(|_| "cannot write active header")?;
        }
        // Preserve the original format byte for byte on ordinary rosters.
        let placement = self.placement.as_ref().map(|order| (order, order.format()));
        let layout = match placement {
            Some((_, format)) => RowLayout::Placed(format),
            None if self.rows.values().any(|row| row.idle.is_some() || row.binding.stored) => RowLayout::Mixed,
            None => RowLayout::Ordinary,
        };
        file.write_u32(layout.word())
            .and_then(|_| file.write_u8(if self.roster_only { ROSTER } else { self.player.map_or(ALL, PlayerId::raw) }))
            .and_then(|_| file.write_u32(count))
            .map_err(|_| "cannot write unit header")?;
        for (&id, row) in &self.rows {
            row.write(id, &mut file).map_err(|_| "cannot write unit")?;
            if layout != RowLayout::Ordinary {
                let extension = if row.idle.as_ref().is_some_and(Idle::has_extension) { WITH_EXTENSION } else { 0 };
                let roll = if row.idle.as_ref().is_some_and(|idle| idle.roll_bits != 0) { WITH_ROLL } else { 0 };
                file.write_u8(
                    u8::from(row.idle.is_some())
                        | u8::from(row.binding.stored) << 1
                        | roll
                        | extension
                        | if row.idle.as_ref().is_some_and(|idle| idle.detached) { DETACHED_FROM_AI } else { 0 }
                        | if row.idle.as_ref().is_some_and(|idle| idle.flight.is_some()) { WITH_FLIGHT } else { 0 }
                        | row.resources.flags(),
                )
                .map_err(|_| "cannot write unit kind")?;
                if let Some(idle) = &row.idle {
                    idle.write(&mut file).map_err(|_| "cannot write idle unit")?;
                    row.resources.write(&mut file).map_err(|_| "cannot write resource links")?;
                }
            }
        }
        if let Some((order, format)) = placement {
            order.write(&mut file, format).map_err(|_| "cannot write unit placement")?;
        }
        if !self.activity.is_empty() {
            self.activity.write(&mut file)?;
        }
        if self.queued.present() {
            self.queued.write(&mut file).map_err(|_| "cannot write queued goals")?;
        }
        if !self.cargo.is_empty() {
            self.cargo.write(&mut file).map_err(|_| "cannot write cargo")?;
        }
        if !self.selections.is_empty() {
            self.selections.write(&mut file).map_err(|_| "cannot write selections")?;
        }
        if with_pool {
            self.pool.write(&mut file).map_err(|_| "cannot write unit pool")?;
        }
        if self.patrols.present() {
            self.patrols.write(&mut file)?;
        }
        if status_count != 0 {
            file.write_u32(status_count).map_err(|_| "cannot write status count")?;
            for (id, status) in statuses {
                file.write_u32(id.raw())
                    .and_then(|_| status.write(&mut file))
                    .map_err(|_| "cannot write unit status")?;
            }
        }
        if self.contacts.present() {
            self.contacts.write(&mut file)?;
        }
        if model_count != 0 {
            models::write(&self.rows, model_count, &mut file).map_err(|_| "cannot write unit models")?;
        }
        if self.herds.present() {
            self.herds.write(&mut file).map_err(|_| "cannot write herd section")?;
        }
        if self.parts.present() {
            self.parts.write(&mut file).map_err(|_| "cannot write unit parts")?;
        }
        if self.citizens.present() {
            self.citizens.write(&mut file).map_err(|_| "cannot write citizen queues")?;
        }
        if self.sites.present() {
            self.sites.write(&mut file).map_err(|_| "cannot write construction sites")?;
        }
        if self.held.present() {
            self.held.write(&mut file).map_err(|_| "cannot write growth links")?;
        }
        if self.launches.present() {
            self.launches.write(&mut file).map_err(|_| "cannot write launches")?;
        }
        if !self.walkers.is_empty() {
            file.write_u32(self.walkers.len() as u32).map_err(|_| "cannot write walker count")?;
            for id in &self.walkers {
                file.write_u32(id.raw()).map_err(|_| "cannot write walker")?;
            }
        }
        if self.airports.present() {
            self.airports.write(&mut file).map_err(|_| "cannot write airports")?;
        }
        Mark::Retired.write(&self.rows, retired, &mut file)?;
        Mark::Dying.write(&self.rows, dying, &mut file)?;
        if moving != 0 {
            moving_parts::write(&self.rows, moving, &mut file).map_err(|_| "cannot write moving parts")?;
        }
        Mark::GhostTile.write(&self.rows, ghosts, &mut file)?;
        self.past_attacks.write(&mut file)?;
        Ok(file.contents().to_vec())
    }

    /// Decode a self-contained unit archive. For units retained only by
    /// terrain images, use [`crate::units::tick_driver::offline::TerrainArchive::decode_pair`].
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let archive = Self::decode_for_terrain(bytes)?;
        archive.validate_ghosts([])?;
        Ok(archive)
    }

    /// The paired decoder checks incoming references once it has read
    /// the image records, which themselves need these rows to resolve IDs.
    pub(in crate::units) fn decode_for_terrain(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut file = MemoryBuffer::over(bytes.into(), 256, true);
        let first = file.read_u32().map_err(|_| "missing unit archive header")?;
        let has_history = first == attack_history::TAG;
        let first = if has_history { file.read_u32().map_err(|_| "missing attack history payload")? } else { first };
        let (has_ghost_tiles, first) = Mark::GhostTile.prefix(first, &mut file)?;
        let has_moving_parts = first == MOVING_PARTS;
        let first = if has_moving_parts { file.read_u32().map_err(|_| "missing moving part payload")? } else { first };
        let (has_dying, first) = Mark::Dying.prefix(first, &mut file)?;
        let (has_retired, first) = Mark::Retired.prefix(first, &mut file)?;
        let has_airports = first == AIRPORTS;
        let first = if has_airports { file.read_u32().map_err(|_| "missing airport payload")? } else { first };
        let has_walkers = first == WALKERS;
        let first = if has_walkers { file.read_u32().map_err(|_| "missing walker payload")? } else { first };
        let has_launches = first == LAUNCHES;
        let first = if has_launches { file.read_u32().map_err(|_| "missing launch payload")? } else { first };
        let has_held = first == HELD;
        let first = if has_held { file.read_u32().map_err(|_| "missing growth payload")? } else { first };
        let has_sites = first == SITES;
        let first = if has_sites { file.read_u32().map_err(|_| "missing construction site payload")? } else { first };
        let has_citizens = first == CITIZENS;
        let first = if has_citizens { file.read_u32().map_err(|_| "missing citizen queue payload")? } else { first };
        let has_parts = first == PARTS;
        let first = if has_parts { file.read_u32().map_err(|_| "missing unit parts payload")? } else { first };
        let has_herds = first == HERDS;
        let first = if has_herds { file.read_u32().map_err(|_| "missing herd payload")? } else { first };
        let has_models = first == MODELS;
        let first = if has_models { file.read_u32().map_err(|_| "missing model payload")? } else { first };
        let has_contacts = first == CONTACTS;
        let first = if has_contacts { file.read_u32().map_err(|_| "missing contact payload")? } else { first };
        let has_status = first == STATUS;
        let first = if has_status { file.read_u32().map_err(|_| "missing status payload")? } else { first };
        let has_patrols = first == PATROLS;
        let first = if has_patrols { file.read_u32().map_err(|_| "missing patrol payload")? } else { first };
        let has_pool = first == POOL;
        let first = if has_pool { file.read_u32().map_err(|_| "missing pool payload")? } else { first };
        let has_orders = first == GROUPS;
        let has_selections = first == SELECTIONS || has_orders;
        let first = if has_selections { file.read_u32().map_err(|_| "missing selection payload")? } else { first };
        let has_cargo = first == CARGO;
        let first = if has_cargo { file.read_u32().map_err(|_| "missing cargo payload")? } else { first };
        let header = if matches!(first, LOCATIONS | TAGGED_GOALS) {
            file.read_u32().map_err(|_| "missing goal payload")?
        } else {
            first
        };
        let version =
            if header == ACTIVE { file.read_u32().map_err(|_| "missing active unit payload")? } else { header };
        let layout = RowLayout::from_word(version)?;
        let scope = file.read_u8().map_err(|_| "missing unit scope")?;
        let roster_only = scope == ROSTER;
        let player = match scope {
            ALL | ROSTER => None,
            slot => Some(PlayerId::new(slot).ok_or("invalid unit seat")?),
        };
        let mut rows = BTreeMap::new();
        for _ in 0..file.read_u32().map_err(|_| "missing unit count")? {
            let (id, mut row) = Row::read(&mut file).map_err(|_| "invalid unit record")?;
            if layout != RowLayout::Ordinary {
                let flags = file.read_u8().map_err(|_| "missing unit kind")?;
                if flags & 1 == 0
                    && flags & (WITH_ROLL | WITH_EXTENSION | DETACHED_FROM_AI | WITH_FLIGHT | resources::FLAGS) != 0
                {
                    return Err("invalid unit kind");
                }
                row.binding.stored = flags & 2 != 0;
                if flags & 1 != 0 {
                    row.idle = Some(Idle::read(&mut file, flags).map_err(|_| "invalid idle unit")?);
                    row.resources = Resources::read(flags, &mut file).map_err(|_| "invalid resource links")?;
                }
            }
            if rows.last_key_value().is_some_and(|(&previous, _)| previous >= id) {
                return Err("unordered unit IDs");
            }
            rows.insert(id, row);
        }
        let placement = if let RowLayout::Placed(format) = layout {
            Some(Placement::read(&mut file, rows.len(), format).map_err(|_| "invalid placement")?)
        } else {
            None
        };
        if layout == RowLayout::Mixed && !rows.values().any(|row| row.idle.is_some() || row.binding.stored) {
            return Err("missing extended unit in mixed archive");
        }
        let activity = if header == ACTIVE { Activity::read(&mut file, rows.len())? } else { Activity::default() };
        let queued = if matches!(first, LOCATIONS | TAGGED_GOALS) {
            QueuedGoals::read(&mut file, first == TAGGED_GOALS).map_err(|_| "invalid queued goals")?
        } else {
            QueuedGoals::default()
        };
        let cargo = if has_cargo {
            Cargo::read(&mut file, rows.len()).map_err(|_| "invalid cargo section")?
        } else {
            Cargo::default()
        };
        let selections = if has_selections {
            Selections::read(&mut file, rows.len(), has_orders).map_err(|_| "invalid selection section")?
        } else {
            Selections::default()
        };
        let pool = if has_pool {
            if player.is_some() {
                return Err("partial unit pool");
            }
            PoolCheckpoint::read(&mut file, rows.len()).map_err(|_| "invalid unit pool")?
        } else {
            PoolCheckpoint::default()
        };
        let patrols = if has_patrols {
            let routes = Patrols::read(&mut file, rows.len())?;
            if player.is_some() || !routes.present() {
                return Err("invalid patrol section");
            }
            routes
        } else {
            Patrols::default()
        };
        if has_status {
            let count = file.read_u32().map_err(|_| "missing status count")? as usize;
            if count == 0 || count > rows.len() {
                return Err("invalid status count");
            }
            let mut previous = None;
            for _ in 0..count {
                let id = SavedUnitId::new(file.read_u32().map_err(|_| "missing status ID")?);
                let unit =
                    rows.get_mut(&id).and_then(|row| row.idle.as_mut()).ok_or("missing complex unit for status")?;
                unit.status = idle::Status::read(&mut file, unit).map_err(|_| "invalid unit status")?;
                if previous.is_some_and(|last| last >= id) || unit.status == idle::Status::default() {
                    return Err("noncanonical unit status");
                }
                previous = Some(id);
            }
        }
        let contacts = if has_contacts { Contacts::read(&mut file, rows.len())? } else { Contacts::default() };
        if has_models {
            models::read(&mut rows, &mut file).map_err(|_| "invalid unit models")?;
        }
        let herds = if has_herds {
            Herds::read(&mut file, rows.len()).map_err(|_| "invalid herd section")?
        } else {
            Herds::default()
        };
        let parts = if has_parts {
            Parts::read(&mut file, rows.len()).map_err(|_| "invalid unit parts")?
        } else {
            Parts::default()
        };
        let citizens = if has_citizens {
            Citizens::read(&mut file, rows.len()).map_err(|_| "invalid citizen queues")?
        } else {
            Citizens::default()
        };
        let sites = if has_sites {
            Sites::read(&mut file, rows.len()).map_err(|_| "invalid construction sites")?
        } else {
            Sites::default()
        };
        let held = if has_held {
            Held::read(&mut file, rows.len()).map_err(|_| "invalid growth links")?
        } else {
            Held::default()
        };
        let launches = if has_launches {
            Launches::read(&mut file, rows.len()).map_err(|_| "invalid launches")?
        } else {
            Launches::default()
        };
        let mut walkers = BTreeSet::new();
        if has_walkers {
            let count = file.read_u32().map_err(|_| "missing walker count")? as usize;
            if count == 0 || count > rows.len() {
                return Err("invalid walker count");
            }
            for _ in 0..count {
                let id = SavedUnitId::new(file.read_u32().map_err(|_| "missing walker")?);
                if walkers.last().is_some_and(|&prior| prior >= id) {
                    return Err("invalid walker order");
                }
                walkers.insert(id);
            }
        }
        let airports = if has_airports {
            Airports::read(&mut file, rows.len()).map_err(|_| "invalid airports")?
        } else {
            Airports::default()
        };
        if has_retired {
            Mark::Retired.read(&mut rows, &mut file)?;
        }
        if has_dying {
            Mark::Dying.read(&mut rows, &mut file)?;
        }
        if has_moving_parts {
            moving_parts::read(&mut rows, &mut file).map_err(|_| "invalid moving parts")?;
        }
        if has_ghost_tiles {
            Mark::GhostTile.read(&mut rows, &mut file)?;
        }
        let past_attacks = if has_history { attack_history::History::read(&mut file)? } else { Default::default() };
        if file.position() as usize != bytes.len() {
            return Err("trailing unit bytes");
        }
        let archive = Self {
            past_attacks,
            airports,
            walkers,
            launches,
            held,
            sites,
            citizens,
            parts,
            herds,
            contacts,
            patrols,
            pool,
            player,
            roster_only,
            rows,
            placement,
            activity,
            queued,
            cargo,
            selections,
        };
        archive.validate()?;
        Ok(archive)
    }
}
