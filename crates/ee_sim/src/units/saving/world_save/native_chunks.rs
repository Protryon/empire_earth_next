//! Current EE-SIM save framing. The directory describes the set of
//! persistent objects, not necessarily the order of their bodies. Keep
//! display and still-uninstalled sections available to the caller.
use super::{NativeHeader, NativeRoster, NativeSeats, NativeStart};
use crate::save_versions::SaveVersion;
use crate::units::save_prim::NativeFields;
use ee_base::{codec::compression, error::checksum::ErrorChecksum};
use std::collections::BTreeMap;

pub struct NativeChunks {
    pub header: NativeHeader,
    pub seats: NativeSeats,
    pub start: NativeStart,
    pub roster: NativeRoster,
    pub checksum: ErrorChecksum,
    /// Initial game seed. The resumed random stream is in `physics`.
    pub seed: u32,
    pub camera: [f32; 3],
    pub map: Vec<u8>,
    pub players: Vec<u8>,
    pub scenario: Vec<u8>,
    pub world: Vec<u8>,
    pub physics: Vec<u8>,
    pub effects: Vec<u8>,
    pub calamities: Vec<u8>,
    pub weather: Vec<u8>,
    world_suffix: usize,
}

impl NativeChunks {
    /// Decode one complete save. A successful read checks the container,
    /// player counts and world roster. Payload-specific checks and content
    /// compatibility remain the responsibility of the installation passes.
    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut input = NativeFields(bytes);
        if input.number()? as usize != input.0.len() {
            return Err("native save length mismatch");
        }
        let header = NativeHeader::read(&mut input.0)?;
        let mut sections = sections(input.0, header.version, &header.tags)?;
        let mut take = |tag| sections.remove(&tag).ok_or("missing native section");
        let seed = u32::from_le_bytes(take(2)?.try_into().map_err(|_| "invalid native seed")?);
        let camera = take(3)?;
        let mut point = NativeFields(&camera);
        let mut camera = [0.; 3];
        for coordinate in &mut camera {
            *coordinate = f32::from_bits(point.number()?);
        }
        if !point.0.is_empty() || !camera.iter().all(|v| v.is_finite()) {
            return Err("invalid native camera");
        }
        let players = take(5)?;
        let mut records = players.as_slice();
        let seats = NativeSeats::read(&mut records)?;
        if seats.maximum != header.maximum || records.is_empty() {
            return Err("invalid native player section");
        }
        let world = take(7)?;
        let mut tail = world.as_slice();
        let start = NativeStart::read(&mut tail, header.version)?;
        let roster = NativeRoster::read(&mut tail, header.version, seats)?;
        if tail.is_empty() {
            return Err("missing native terrain types");
        }
        let world_suffix = world.len() - tail.len();
        Ok(Self {
            header,
            seats,
            start,
            roster,
            checksum: read_checksum(&take(1)?)?,
            seed,
            camera,
            map: take(4)?,
            players,
            scenario: take(6)?,
            world,
            physics: take(8)?,
            effects: take(10)?,
            calamities: take(11)?,
            weather: take(12)?,
            world_suffix,
        })
    }

    /// Build a private candidate through manager installation. Weather
    /// display is an input because this setting is absent from the save.
    /// No gameplay tick is available before the remaining repair passes.
    #[cfg(not(test))]
    pub fn stage(
        &self,
        world: crate::World,
        objects: &super::NativeCatalog,
        tech: &super::NativeTechnologies,
        engines: &[crate::ai::manifest::Entry],
        display_weather: bool,
    ) -> Result<super::NativeSetup, &'static str> {
        self.header.check_rows(world.tech().rows())?;
        // Lua scripts use the original map seed. Physics resumes from its
        // separate random stream in chunk 8.
        let mut world = world;
        world.set_ai_seed(self.seed);
        let players =
            super::NativePlayers::read(&self.players, &self.header, objects, tech, &self.roster, engines, &mut world)?;
        let terrain = super::NativeTerrain::from_suffix(&self.map, self.terrain_types()?, self.header.version)?;
        let setup = players
            .stage(world, &self.header, &self.start, &self.physics)?
            .stage_terrain(terrain, &self.roster, &self.start)?
            .stage_units(&self.roster)?
            .stage_projectiles(&self.effects)?;
        // The weather manager consumes saved effect footprints. Rebuilding
        // them must not make new storm rolls on the match's random stream.
        let seed = setup.gameplay_seed();
        let setup = setup.stage_weather(self, display_weather)?;
        debug_assert_eq!(setup.gameplay_seed(), seed);
        setup.stage_calamities(&self.calamities)?.stage_scenario(&self.scenario)
    }

    /// Reconstruct the complete candidate before admitting its first
    /// input. An error discards the candidate and any acquired references.
    /// Repair callbacks run once. The returned setup has already passed
    /// the native save checksum and needs no further restore pass.
    #[cfg(not(test))]
    pub fn prepare(
        &self,
        world: crate::World,
        objects: &super::NativeCatalog,
        tech: &super::NativeTechnologies,
        engines: &[crate::ai::manifest::Entry],
        display_weather: bool,
    ) -> Result<super::NativeSetup, &'static str> {
        self.stage(world, objects, tech, engines, display_weather)?
            .stage_links()?
            .finish_units()?
            .apply_unit_overrides()?
            .apply_first_tick_repairs()?
            .verify(self)
    }

    pub fn terrain_types(&self) -> Result<&[u8], &'static str> {
        self.world.get(self.world_suffix..).ok_or("truncated native terrain types")
    }
}

fn read_checksum(bytes: &[u8]) -> Result<ErrorChecksum, &'static str> {
    let mut input = NativeFields(bytes);
    let mut sum = ErrorChecksum::new(input.flag()?);
    let count = input.number()? as usize;
    // Every entry needs a length, terminal NUL and a 32-bit value.
    if count == 0 || count > input.0.len() / 9 || (!sum.verbose && count != 1) {
        return Err("invalid native checksum count");
    }
    for _ in 0..count {
        let name = input.text()?;
        if name.contains(&0) {
            return Err("embedded zero in native checksum name");
        }
        sum.push(name, input.number()?);
    }
    if !input.0.is_empty() {
        return Err("trailing native checksum bytes");
    }
    Ok(sum)
}

#[test]
fn checksum_entries_preserve_labels_order_and_wrapping_totals() {
    let mut bytes = vec![1, 2, 0, 0, 0];
    for (label, value) in [(b'A', u32::MAX), (b'B', 2u32)] {
        bytes.extend([2, 0, 0, 0, label, 0]);
        bytes.extend(value.to_le_bytes());
    }
    let sum = read_checksum(&bytes).unwrap();
    assert_eq!(sum.total(), 1);
    assert_eq!(sum.entries[0].description, b"A");
    assert_eq!(sum.entries[1].description, b"B");
    for end in 0..bytes.len() {
        assert!(read_checksum(&bytes[..end]).is_err());
    }
    bytes[0] = 0;
    assert!(read_checksum(&bytes).is_err());
    bytes[0] = 1;
    bytes.push(0);
    assert!(read_checksum(&bytes).is_err());
}

fn sections(bytes: &[u8], version: SaveVersion, tags: &[i32]) -> Result<BTreeMap<i32, Vec<u8>>, &'static str> {
    // Unlike editor documents, resumable matches include both the
    // multiplayer clock and the environment. Tag 9 is unused.
    let mut listed = tags.to_vec();
    listed.sort_unstable();
    if listed != [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12] {
        return Err("unsupported native section set");
    }
    let mut input = NativeFields(bytes);
    let mut decoded = BTreeMap::new();
    for _ in tags {
        if SaveVersion::new(input.number()?, input.number()?) != version {
            return Err("native section version mismatch");
        }
        let tag = input.number()? as i32;
        if !tags.contains(&tag) || decoded.contains_key(&tag) {
            return Err("unexpected native section");
        }
        let size = input.number()? as usize;
        if size == 0 || size > i32::MAX as usize {
            return Err("invalid native section length");
        }
        let (body, rest) = input.0.split_at_checked(size).ok_or("truncated native section")?;
        input.0 = rest;
        let payload = if compression::is_compressed(body) {
            let expected = compression::decompressed_size(body).unwrap_or(0);
            // A DCL copy token uses at least a byte and expands to at
            // most 518 bytes. Reject impossible lengths before allocating.
            if expected == 0
                || expected > i32::MAX as u32
                || expected as usize > size.saturating_mul(compression::MAX_EXPANSION)
            {
                return Err("invalid native expanded length");
            }
            let mut data = vec![0; expected as usize];
            if compression::decompress(body, &mut data) != Ok(expected) {
                return Err("invalid compressed native section");
            }
            data
        } else {
            body.to_vec()
        };
        decoded.insert(tag, payload);
    }
    if !input.0.is_empty() {
        return Err("trailing native sections");
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::fs::{Chunk, FsWrite, MemoryBuffer};

    const TAGS: [i32; 11] = [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12];

    fn stream() -> Vec<u8> {
        let mut file = MemoryBuffer::new(1024, true, 1);
        for tag in TAGS.into_iter().rev() {
            let mut chunk = Chunk::new();
            let body = vec![tag as u8; if tag == 12 { 1024 } else { 4 }];
            assert_eq!(chunk.begin_save_mut().unwrap().write_bytes(&body).unwrap(), body.len());
            chunk.finish_save(0, 283, tag);
            chunk.save_to_file(&mut file).unwrap();
        }
        file.contents().to_vec()
    }

    #[test]
    fn native_directory_resolves_mixed_payloads_in_file_order() {
        let data = stream();
        assert!(compression::is_compressed(&data[16..]));
        let parts = sections(&data, SaveVersion::minor(283), &TAGS).unwrap();
        assert_eq!(parts[&12], [12; 1024]);
        for tag in 1..=8 {
            assert_eq!(parts[&tag], [tag as u8; 4]);
        }
        assert!(sections(&data, SaveVersion::minor(284), &TAGS).is_err());
        assert!(sections(&data[..data.len() - 1], SaveVersion::minor(283), &TAGS).is_err());
        assert!(sections(&data, SaveVersion::minor(283), &TAGS[..10]).is_err());
        let mut trailing = data;
        trailing.push(0);
        assert!(sections(&trailing, SaveVersion::minor(283), &TAGS).is_err());
    }

    #[test]
    fn native_sections_reject_duplicates_and_impossible_lengths() {
        let data = stream();
        for (offset, value) in [(8, 11), (8, 9), (12, 0), (12, i32::MAX), (20, -1), (20, 1023)] {
            let mut changed = data.clone();
            changed[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(sections(&changed, SaveVersion::minor(283), &TAGS).is_err());
        }
    }
}
