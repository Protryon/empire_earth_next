//! Stage the computer extension of a native player without creating a VM,
//! binding saved unit IDs, rebasing timers or running any script. The
//! destination must still resolve the named engine against its manifest.
use super::{NativeCatalog, NativeHeader, NativePlayerState, NativeRoster, NativeSeats, NativeTechnologies};
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::{
    ai::{manifest, next_save, next_value, units_save::checkpoint::Checkpoint, units_state::UnitsState},
    cp::{
        fields::EeCpFields,
        file::{SaveFile, FAILED, OK},
        lists::CpCenter,
        resource_center,
        save::{self, EeCpLoaded, Sections},
    },
    units::save_prim::NativeFields,
};

/// The complete players chunk, in seat order. Unit links are still saved
/// IDs. No partial roster is returned if any seat fails to decode.
pub struct NativePlayers {
    pub seats: NativeSeats,
    pub players: Vec<(NativePlayerState, Option<NativeComputer>)>,
}

impl NativePlayers {
    pub fn read(
        chunk: &[u8],
        header: &NativeHeader,
        objects: &NativeCatalog,
        tech: &NativeTechnologies,
        roster: &NativeRoster,
        engines: &[manifest::Entry],
        sim_world: &mut crate::World,
    ) -> Result<Self, &'static str> {
        let mut tail = chunk;
        let seats = NativeSeats::read(&mut tail)?;
        if seats.maximum != header.maximum || seats.count != roster.players.len() {
            return Err("native roster dimensions mismatch");
        }
        let mut players = Vec::with_capacity(seats.count);
        for index in 0..seats.count {
            let owner = crate::ids::PlayerId::from_index(index).ok_or("invalid player index")?;
            let state = NativePlayerState::read(&mut tail, header.version, objects, tech, owner, roster, sim_world)?;
            let computer = if state.staged.player.computer {
                let ai = NativeComputer::read(&mut tail, header.version, sim_world)?;
                let _ = ai.resolve_engine(engines)?;
                Some(ai)
            } else {
                None
            };
            players.push((state, computer));
        }
        if !tail.is_empty() {
            return Err("trailing native player data");
        }
        Ok(Self { seats, players })
    }
}

pub struct NativeComputer {
    /// Only fields serialized by EEComputerPlayer should be applied during
    /// installation. Other fields come from the destination's AI definitions.
    pub fields: EeCpFields,
    pub town: [i32; 2],
    pub centers: Vec<CpCenter>,
    pub running: EeCpLoaded,
    /// None denotes the legacy classic controller, distinct from AI "none".
    pub engine: Option<Vec<u8>>,
    pub strategy: Option<next_save::NextSave>,
    pub strategy_len: usize,
    /// Validated bytes including the scan and wall planner, when present.
    /// The map and request arena are not available until all seats are linked.
    pub units: Option<Box<[u8]>>,
    /// From 0.286, the seat may override the match difficulty.
    pub own_difficulty: Option<u8>,
    /// From 0.305: the game named this player.
    pub default_name: bool,
}

struct Pending {
    minor: u32,
    town: [i32; 2],
    centers: Vec<CpCenter>,
}

impl Sections for Pending {
    fn load_placement(&mut self, file: &mut SaveFile, _sim_world: &mut crate::World) -> i32 {
        save::town_section(file, &mut self.town, true)
    }

    fn town_tile(&self) -> [i32; 2] {
        self.town
    }
    fn set_town_tile(&mut self, town: [i32; 2], _sim_world: &mut crate::World) {
        self.town = town;
    }

    fn load_center(&mut self, file: &mut SaveFile, _sim_world: &mut crate::World) -> i32 {
        let mut center = CpCenter::default();
        let result = resource_center::load_into(file, self.minor, &mut center);
        if result == OK {
            self.centers.push(center);
        }
        result
    }

    fn save_placement(&mut self, file: &mut SaveFile, _sim_world: &mut crate::World) -> i32 {
        save::town_section(file, &mut self.town, false)
    }
    fn save_center(&mut self, _: &mut SaveFile, _: usize, _sim_world: &mut crate::World) -> i32 {
        // Saving centres requires resolved live units, unavailable in staging.
        FAILED
    }
}

fn block<'a>(file: &mut NativeFields<'a>, limit: usize) -> Result<&'a [u8], &'static str> {
    let len = file.number()? as usize;
    if len > limit {
        return Err("oversized AI block");
    }
    let (data, rest) = file.0.split_at_checked(len).ok_or("truncated AI block")?;
    file.0 = rest;
    Ok(data)
}

impl NativeComputer {
    /// Link a private seat after all players and unit groups are installed.
    /// Held and remembered units are historical script IDs, not owning
    /// references. Load the saved subset only, never transient route keys.
    #[cfg(not(test))]
    pub(super) fn stage_controller(
        &self,
        world: &mut crate::World,
        player: crate::ids::PlayerId,
    ) -> Result<(), &'static str> {
        use crate::ai::{next_game, next_state::NextState, units_bind, CpHandle};
        let seat = world.player(player).filter(|p| p.player_id() == player).ok_or("invalid native controller seat")?;
        let objects = &seat.computer().ok_or("missing native computer player")?.objects;
        if objects.has_strategy() || objects.units_state.is_some() {
            return Err("native controller requires a fresh seat");
        }
        let handle = CpHandle::from(seat.handle());
        if let Some(units) = &self.units {
            if !units_bind::checkpoint::restore_player(world, handle, units) {
                return Err("invalid native controller unit memory");
            }
        }
        if let Some(state) = NextState::from_native(self.engine.as_deref(), self.strategy.clone()) {
            next_game::install_unstarted(world, handle, state);
        }
        Ok(())
    }

    /// Preserve the live distinction between an explicitly disabled engine,
    /// the old classic selection, and a named AI missing from the manifest.
    pub fn resolve_engine<'a>(
        &self,
        engines: &'a [manifest::Entry],
    ) -> Result<Option<&'a manifest::Entry>, &'static str> {
        match self.engine.as_deref() {
            None => Ok(engines.iter().find(|entry| entry.classic)),
            Some(b"none") => Ok(None),
            Some(id) => manifest::find_id(engines, id).map(|index| Some(&engines[index])).ok_or("unlisted saved AI"),
        }
    }

    /// Start immediately after NativePlayerState for a computer. On success
    /// the cursor is at the next player's controller or the end of the chunk.
    pub fn read(bytes: &mut &[u8], version: SaveVersion, sim_world: &mut crate::World) -> Result<Self, &'static str> {
        if !super::NativeHeader::supports(version) {
            return Err("unsupported computer version");
        }
        let mut file = NativeFields(bytes);
        let mut pending = Pending { minor: version.minor, town: [0; 2], centers: Vec::new() };
        let mut fields = EeCpFields { lists: Some(Default::default()), ..Default::default() };
        let mut running = EeCpLoaded::default();
        if save::load(&mut pending, &mut SaveFile::new(&mut file), &mut fields, version, OK, &mut running, sim_world)
            != OK
        {
            return Err("invalid computer player state");
        }
        let engine = if file.flag()? {
            let id = block(&mut file, 64)?;
            if !manifest::id_ok(id) {
                return Err("invalid saved AI identifier");
            }
            Some(id.to_vec())
        } else {
            None
        };
        const STATE_LIMIT: usize = 64 << 20;
        let strategy = block(&mut file, STATE_LIMIT)?;
        let strategy_len = strategy.len();
        let strategy = if strategy.is_empty() {
            None
        } else {
            Some(next_save::decode(strategy, next_value::MAX_ORDERS).ok_or("invalid saved AI strategy")?)
        };
        let units = block(&mut file, STATE_LIMIT)?;
        let units = if units.is_empty() {
            None
        } else {
            let saved = Checkpoint::read(units).ok_or("invalid saved AI scan")?;
            if !version.has(SaveFeature::DangerLayers) && (saved.next > 0 || saved.size != (0, 0)) {
                return Err("unexpected saved AI scan");
            }
            if !UnitsState::default().load(saved.units) {
                return Err("invalid saved AI unit state");
            }
            Some(Box::from(units))
        };
        let own_difficulty = if version.has(SaveFeature::ComputerDifficulty) {
            let [value] = file.take().ok_or("truncated computer difficulty")?;
            (value != u8::MAX).then_some(value)
        } else {
            None
        };
        let default_name = version.has(SaveFeature::DefaultNames) && file.flag()?;
        *bytes = file.0;
        Ok(Self {
            fields,
            town: pending.town,
            centers: pending.centers,
            running,
            engine,
            strategy,
            strategy_len,
            units,
            own_difficulty,
            default_name,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cp::file::test_file;
    use crate::ids::ClassId;

    #[test]
    fn oversized_resource_count_is_rejected_before_iteration() {
        let sim_world = &mut crate::World::new();
        let bytes = u32::MAX.to_le_bytes();
        let mut pending = Pending { minor: 283, town: [0; 2], centers: vec![] };
        assert_ne!(pending.load_center(&mut SaveFile::new(&mut NativeFields(&bytes)), sim_world), OK);
        assert!(pending.centers.is_empty());
    }

    #[test]
    fn controller_uses_live_timer_offsets_and_rejects_truncated_or_oversized_extensions() {
        let sim_world = &mut crate::World::new();
        let mut bytes = test_file::Bytes::default();
        let mut fields = EeCpFields {
            lists: Some(Default::default()),
            next_attack_time: 250,
            next_expansion_time: 500,
            ..Default::default()
        };
        fields.lists_mut().history.push((ClassId::new(42), 7));
        let mut pending = Pending { minor: 283, town: [32, -5], centers: vec![] };
        assert_eq!(
            save::save(
                &mut pending,
                &mut test_file::file(&mut bytes),
                &fields,
                SaveVersion::minor(283),
                150,
                OK,
                sim_world
            ),
            OK
        );
        let mut data = bytes.data;
        data.extend([1, 4, 0, 0, 0]);
        data.extend(b"boom");
        let end = data.len();
        data.extend([0; 8]);
        data.push(99);
        let mut input = data.as_slice();
        let mut ai = NativeComputer::read(&mut input, SaveVersion::minor(283), sim_world).unwrap();
        assert_eq!(input, &[99]);
        assert_eq!(ai.own_difficulty, None);
        for (minor, byte, expected) in [(286, 0, Some(0)), (287, 2, Some(2)), (287, 255, None)] {
            let mut saved = data[..data.len() - 1].to_vec();
            let mut truncated = saved.as_slice();
            assert_eq!(
                NativeComputer::read(&mut truncated, SaveVersion::minor(minor), sim_world).err(),
                Some("truncated computer difficulty")
            );
            assert_eq!(truncated, saved.as_slice());
            saved.extend([byte, 99]);
            let mut input = saved.as_slice();
            let loaded = NativeComputer::read(&mut input, SaveVersion::minor(minor), sim_world).unwrap();
            assert_eq!(loaded.own_difficulty, expected);
            assert!(!loaded.default_name);
            assert_eq!(input, &[99]);
        }
        for default_name in [false, true] {
            let mut saved = data[..data.len() - 1].to_vec();
            saved.extend([u8::MAX, default_name.into(), 99]);
            let mut input = saved.as_slice();
            let loaded = NativeComputer::read(&mut input, SaveVersion::CURRENT, sim_world).unwrap();
            assert_eq!((loaded.own_difficulty, loaded.default_name), (None, default_name));
            assert_eq!(input, &[99]);
        }
        // After 0.292 an unsampled controller may still carry just EENU.
        // The planner can also be saved before a scan has run.
        let plain = UnitsState::default().save();
        let mut scan = b"EADG\x01".to_vec();
        for value in [1_i32, 1, 6, 8, -8] {
            scan.extend(value.to_le_bytes());
        }
        scan.extend(&plain);
        let mut route = b"EADG\x02".to_vec();
        route.extend(3_i32.to_le_bytes());
        route.extend([0; 9]);
        route.extend(&plain);
        let record = |payload: &[u8]| {
            let mut out = data[..end].to_vec();
            out.extend(0_u32.to_le_bytes());
            out.extend((payload.len() as u32).to_le_bytes());
            out.extend(payload);
            out.extend([2, 99]);
            out
        };
        for (minor, payload) in [(291, &plain), (292, &plain), (292, &scan), (303, &route), (304, &scan)] {
            let saved = record(payload);
            let mut rest = saved.as_slice();
            let decoded = NativeComputer::read(&mut rest, SaveVersion::minor(minor), sim_world).unwrap();
            assert_eq!(decoded.units.as_deref(), Some(payload.as_slice()));
            assert_eq!(decoded.own_difficulty, Some(2));
            assert_eq!(rest, &[99]);
        }
        for (minor, payload) in
            [(291, &scan[..]), (291, &route[..]), (292, &scan[..22]), (304, &route[..route.len() - 1])]
        {
            let saved = record(payload);
            let mut rest = saved.as_slice();
            assert!(NativeComputer::read(&mut rest, SaveVersion::minor(minor), sim_world).is_err());
            assert_eq!(rest, saved);
        }
        assert_eq!(ai.fields.lists().history, [(ClassId::new(42), 7)]);
        assert_eq!(ai.town, [32, -5]);
        let mut initialized = EeCpFields { seed: 7, lists: Some(Default::default()), ..Default::default() };
        initialized.lists_mut().history.push((ClassId::new(3), 5));
        initialized.lists_mut().kill.push(42);
        save::overlay_current(&mut initialized, &ai.fields);
        assert_eq!(initialized.seed, 7);
        assert_eq!(initialized.lists().kill, [42]);
        assert_eq!(initialized.lists().history, [(ClassId::new(42), 7)]);
        assert_eq!((initialized.next_attack_time, initialized.next_expansion_time), (100, 350));
        assert_eq!(ai.engine.as_deref(), Some(b"boom".as_slice()));
        assert_eq!((ai.fields.next_attack_time, ai.fields.next_expansion_time), (100, 350));
        assert!(ai.strategy.is_none() && ai.units.is_none());
        let engines = [
            manifest::Entry { id: b"boom".to_vec(), ..Default::default() },
            manifest::Entry { id: b"old".to_vec(), classic: true, ..Default::default() },
        ];
        assert_eq!(ai.resolve_engine(&[]), Err("unlisted saved AI"));
        assert_eq!(ai.resolve_engine(&engines), Ok(Some(&engines[0])));
        ai.engine = None;
        assert_eq!(ai.resolve_engine(&engines), Ok(Some(&engines[1])));
        ai.engine = Some(b"none".to_vec());
        assert_eq!(ai.resolve_engine(&engines), Ok(None));
        for len in [3, u32::MAX] {
            data[end..end + 4].copy_from_slice(&len.to_le_bytes());
            let mut input = data.as_slice();
            assert!(NativeComputer::read(&mut input, SaveVersion::minor(283), sim_world).is_err());
            assert_eq!(input, data.as_slice());
        }
    }
}
