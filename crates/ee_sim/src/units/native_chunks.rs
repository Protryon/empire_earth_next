//! Current EE-SIM save framing. The directory describes the set of
//! persistent objects, not necessarily the order of their bodies. Keep
//! display and still-uninstalled sections available to the caller.
use super::{NativeHeader, NativeRoster, NativeSeats, NativeStart};
use crate::units::save_prim::NativeFields;
use ee_base::codec::compression;
use std::collections::BTreeMap;

pub struct NativeChunks {
    pub header: NativeHeader,
    pub seats: NativeSeats,
    pub start: NativeStart,
    pub roster: NativeRoster,
    pub checksum: Vec<u8>,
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
        let start = NativeStart::read(&mut tail)?;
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
            checksum: take(1)?,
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
        let players = super::NativePlayers::read(&self.players, &self.header, objects, tech, &self.roster, engines)?;
        let terrain = super::NativeTerrain::decode(&self.map, self.terrain_types()?)?;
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

    pub fn terrain_types(&self) -> Result<&[u8], &'static str> {
        self.world.get(self.world_suffix..).ok_or("truncated native terrain types")
    }
}

fn sections(bytes: &[u8], version: (u32, u32), tags: &[i32]) -> Result<BTreeMap<i32, Vec<u8>>, &'static str> {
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
        if (input.number()?, input.number()?) != version {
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
            let (_, expected) = compression::decompressed_size(body);
            // A DCL copy token uses at least a byte and expands to at
            // most 518 bytes. Reject impossible lengths before allocating.
            if expected == 0 || expected > i32::MAX as u32 || expected as usize > size.saturating_mul(518) {
                return Err("invalid native expanded length");
            }
            let mut data = vec![0; expected as usize];
            if compression::decompress(body, &mut data) != (compression::CODE_OK, expected) {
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
