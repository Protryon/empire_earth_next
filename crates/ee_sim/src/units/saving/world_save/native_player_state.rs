//! Current player record after the unit buckets. A computer player's AI
//! block follows the returned record and must be decoded before the next
//! controller. All unit references here are unresolved saved IDs.
use super::super::group_obj::NO_FORMATION;
use super::{NativeCatalog, NativeResearch, NativeRoster, NativeTechnologies, StagedPlayer};
use crate::formations::FormationKind;
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::{
    cp::{file::SaveFile, herd::EeHerdFields},
    game_ids::EEImprovementKind,
    ids::{CivUpgrade, ClassId, PlayerId, SavedUnitId},
    units::{
        atc::EeUnitsAtc,
        atc_save,
        patrol_group::{GroupFields, PatrolSave},
        player_civ::EeGameCivFields,
        player_events::{self, EeUnitsPlayerEvent},
        player_lists::{self, EeUnitsOffMapInfo},
        player_stats::{self, EeUnitsPlayerStats},
        save_prim::NativeFields,
    },
    wide_text::WideText,
    world::player_fields::{EeUnitsPlayerSaved, EeUnitsQueued},
};
use std::collections::BTreeSet;

#[derive(Default, Debug, PartialEq, Eq)]
pub struct NativeGroup {
    /// `None` keeps the existing formation.
    pub formation: Option<FormationKind>,
    pub members: Vec<SavedUnitId>,
}

pub struct NativePlayerState {
    pub staged: StagedPlayer,
    pub research: Option<NativeResearch>,
    pub saved: EeUnitsPlayerSaved,
    pub patrols: Vec<PatrolSave>,
    pub statistics: EeUnitsPlayerStats,
    pub statistics_name: Vec<u8>,
    pub end_time: u32,
    pub air: [EeUnitsAtc; 4],
    pub selection: NativeGroup,
    pub selected_slot: Option<usize>,
    pub groups: [NativeGroup; 20],
    pub civilization: EeGameCivFields,
    pub civilization_file: Vec<u8>,
    pub queued: EeUnitsQueued,
    pub sites: Vec<SavedUnitId>,
    pub herds: Vec<EeHerdFields>,
    pub events: Vec<EeUnitsPlayerEvent>,
    pub off_map: Vec<EeUnitsOffMapInfo>,
    pub wonders: Vec<SavedUnitId>,
}

fn list(file: &mut NativeFields<'_>) -> Result<Vec<u32>, &'static str> {
    let mut entries = Vec::new();
    for _ in 0..file.number()? {
        entries.push(file.number()?);
    }
    Ok(entries)
}

fn ids(file: &mut NativeFields<'_>) -> Result<Vec<SavedUnitId>, &'static str> {
    Ok(list(file)?.into_iter().map(SavedUnitId::new).collect())
}

fn improvements(file: &mut NativeFields<'_>) -> Result<EeUnitsQueued, &'static str> {
    let mut queued = EeUnitsQueued::default();
    for _ in 0..file.number()? {
        let class = u16::try_from(file.number()?).map_err(|_| "invalid improvement class")?;
        let timer = f32::from_bits(file.number()?);
        let kinds: Option<_> = list(file)?.into_iter().map(EEImprovementKind::from_id).collect();
        let kinds = kinds.ok_or("invalid improvement queue")?;
        if queued.map.insert(ClassId::new(class), (timer, kinds)).is_some() {
            return Err("duplicate queued improvement");
        }
    }
    Ok(queued)
}

fn group(file: &mut NativeFields<'_>, known: &BTreeSet<SavedUnitId>) -> Result<NativeGroup, &'static str> {
    let formation = match file.number()? {
        NO_FORMATION => None,
        kind => Some(FormationKind::from_id(kind).ok_or("invalid saved group")?),
    };
    let members = ids(file)?;
    let mut seen = BTreeSet::new();
    if members.iter().any(|id| !known.contains(id) || !seen.insert(*id)) {
        return Err("invalid saved group");
    }
    Ok(NativeGroup { formation, members })
}

fn read_civilization(file: &mut NativeFields<'_>, version: SaveVersion) -> Result<EeGameCivFields, &'static str> {
    let mut civilization = EeGameCivFields::default();
    for _ in 0..file.number()? {
        civilization.purchased_upgrades.push(CivUpgrade::from_record(file.number()?));
    }
    civilization.available_points = file.number()?;
    civilization.max_points = file.number()?;
    civilization.no_points_added = file.flag()?;
    civilization.unchanged = file.flag()?;
    civilization.name = WideText::from_bytes(file.text()?);

    // Even a game without modded units writes the count before the hotkeys.
    if version.has(SaveFeature::ReplacedUnits) {
        for _ in 0..file.number()? {
            let old = file.number()? as i32;
            let new = file.number()? as i32;
            let pair = crate::tech::traits::ReplacedUnit::from_numbers(old, new)
                .map_err(|_| "invalid native civilization unit replacement")?;
            civilization.replaced_units.push(pair);
        }
    }
    Ok(civilization)
}

/// Native Load restores the purchased list, not its effects. Replay needs the
/// complete roster and is responsible for rebuilding deferred upgrades.
fn install_civilization(
    world: &mut crate::World,
    id: PlayerId,
    civilization: &EeGameCivFields,
    queued: &EeUnitsQueued,
) -> Result<(), &'static str> {
    let bought = &civilization.purchased_upgrades;
    let deferred = &civilization.deferred_upgrades;
    if bought.count != bought.as_slice().len() || deferred.count != 0 || !deferred.as_slice().is_empty() {
        return Err("invalid native civilization lists");
    }
    if !bought.known_in(world) {
        return Err("unknown native civilization upgrade");
    }
    let player = world.player(id).ok_or("missing native civilization owner")?;
    queued.validate_saved()?;
    queued.check_classes(world, player)?;
    let player = world.player_mut(id).expect("validated native civilization owner");
    player.civilization.clone_from(civilization);
    player.fields.queued.clone_from(queued);
    Ok(())
}

impl NativePlayerState {
    #[cfg(not(test))]
    pub(super) fn stage_civilization(&self, world: &mut crate::World) -> Result<(), &'static str> {
        install_civilization(world, self.staged.player.player, &self.civilization, &self.queued)
    }

    /// Stage one EEPlayer including its full base roster. No partial
    /// player state or cursor advances escape on a rejected group or ID.
    pub fn read(
        bytes: &mut &[u8],
        version: SaveVersion,
        objects: &NativeCatalog,
        tech: &NativeTechnologies,
        owner: PlayerId,
        roster: &NativeRoster,
        sim_world: &mut crate::World,
    ) -> Result<Self, &'static str> {
        let own = roster.players.get(owner.index()).ok_or("missing player order")?;
        let mut tail = *bytes;
        let staged = StagedPlayer::read(&mut tail, version, objects, owner, own, sim_world)?;
        let research = staged.has_tech_tree.then(|| NativeResearch::read(&mut tail, tech)).transpose()?;
        let mut file = NativeFields(tail);
        let mut saved = EeUnitsPlayerSaved {
            scenario_variables: staged.player.variables,
            pop_limit: file.number()? as i32,
            ..Default::default()
        };
        if file.number()? as usize != saved.resource_caps.len() {
            return Err("invalid resource cap count");
        }
        for cap in &mut saved.resource_caps {
            *cap = file.number()? as i32;
        }
        let mut patrols = Vec::new();
        for _ in 0..file.number()? {
            let id = file.number()?;
            let ids = list(&mut file)?;
            let fields = GroupFields { id, is_loop: file.flag()?, is_town_patrol: file.flag()? };
            patrols.push(PatrolSave { fields, ids, next_id: file.number()? });
        }

        let statistics_name = file.text()?.to_vec();
        let mut statistics = EeUnitsPlayerStats::default();
        let mut end_time = 0;
        if player_stats::load(&mut statistics, &mut end_time, &mut file).is_err() {
            return Err("invalid player statistics");
        }
        saved.population_count = file.number()? as i32;
        saved.end_of_game_count = file.number()? as i32;
        for (enemy, chat) in saved.enemies.iter_mut().zip(&mut saved.send_chat_message) {
            *enemy = file.number()?;
            *chat = file.flag()?;
        }
        let mut air: [EeUnitsAtc; 4] = Default::default();
        if file.number()? as usize != air.len() {
            return Err("invalid air controller count");
        }
        for controller in &mut air {
            if atc_save::load(controller, &mut file).is_err() {
                return Err("invalid air controller");
            }
        }
        // An active selection may include foreign units. Hotkeys are owned.
        let known = roster.players.iter().flatten().copied().collect();
        let selection = group(&mut file, &known)?;
        let selected_slot = match file.number()? {
            u32::MAX => None,
            slot if slot < 20 => Some(slot as usize),
            _ => return Err("invalid selected group index"),
        };
        saved.combat_state = file.number()?;
        saved.num_capitols = file.number()? as i32;
        saved.shared_los = file.flag()?;
        saved.chat_type = file.number()?;
        let civilization = read_civilization(&mut file, version)?;
        let members = own.iter().copied().collect();
        let mut groups: [NativeGroup; 20] = Default::default();
        for hotkey in &mut groups {
            *hotkey = group(&mut file, &members)?;
        }
        let civilization_file = file.text()?.to_vec();
        let queued = improvements(&mut file)?;
        let sites = ids(&mut file)?;
        let mut herds = Vec::new();
        for _ in 0..file.number()? {
            let mut herd = EeHerdFields::default();
            if herd.load_saved(version.major, version.minor, &mut SaveFile::new(&mut file)) != 0 {
                return Err("invalid saved herd");
            }
            herds.push(herd);
        }

        if file.number()? != 2 || file.number()? != 5 {
            return Err("invalid tribute dimensions");
        }
        for tribute in &mut saved.tributes {
            *tribute = file.number()?;
        }
        saved.game_result = file.number()?;
        let mut events = Vec::new();
        for _ in 0..file.number()? {
            let mut event = EeUnitsPlayerEvent::default();
            if player_events::load_event(&mut event, &mut file).is_err() {
                return Err("invalid player event");
            }
            events.push(event);
        }
        saved.high_ground_bonus = f32::from_bits(file.number()?);
        saved.heal_timer = f32::from_bits(file.number()?);
        saved.disconnected = file.flag()?;
        saved.civilization_locked = file.flag()?;
        saved.civilization_chosen = file.flag()?;
        saved.civ_upgrades_purchased = file.flag()?;
        let mut off_map = Vec::new();
        for _ in 0..file.number()? {
            let mut entry = EeUnitsOffMapInfo::default();
            if player_lists::off_map_load(&mut entry, &mut file).is_err() {
                return Err("invalid off map unit");
            }
            off_map.push(entry);
        }
        let wonders = ids(&mut file)?;
        saved.free_unit_counter = file.number()?;
        for amount in saved.resource_trade.iter_mut().chain(&mut saved.insurance_refunds) {
            *amount = file.number()? as i32;
        }
        saved.num_vital_buildings = file.number()? as i32;
        saved.free_unit_interval = file.number()?;
        *bytes = file.0;
        Ok(Self {
            staged,
            research,
            saved,
            patrols,
            statistics,
            statistics_name,
            end_time,
            air,
            selection,
            selected_slot,
            groups,
            civilization,
            civilization_file,
            queued,
            sites,
            herds,
            events,
            off_map,
            wonders,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civilization_replacements_end_at_the_first_hotkey_from_296() {
        use crate::tech::traits::ReplacedUnit;
        use ee_base::fs::MemoryBuffer;
        let mut civ = EeGameCivFields {
            name: WideText::from_bytes(b"Rome"),
            available_points: 12,
            max_points: 45,
            unchanged: true,
            ..Default::default()
        };
        civ.purchased_upgrades.push(CivUpgrade::new(3, 1));
        let mut empty = MemoryBuffer::new(128, true, 1);
        civ.save(&mut empty).unwrap();
        let old = &empty.contents()[..empty.contents().len() - 4];
        let marker = NO_FORMATION.to_le_bytes();
        for (minor, bytes) in [(295, old), (296, empty.contents()), (304, empty.contents())] {
            let record = [bytes, &marker].concat();
            let mut input = NativeFields(&record);
            assert_eq!(read_civilization(&mut input, SaveVersion::minor(minor)).unwrap(), civ);
            assert_eq!(input.0, marker);
        }

        for (old, new) in [(27, 412), (682, 51)] {
            civ.replaced_units.push(ReplacedUnit::from_numbers(old, new).unwrap());
        }
        let mut data = MemoryBuffer::new(128, true, 1);
        civ.save(&mut data).unwrap();
        let record = [data.contents(), &marker].concat();
        for minor in [296, 303, 304] {
            let mut input = NativeFields(&record);
            assert_eq!(read_civilization(&mut input, SaveVersion::minor(minor)).unwrap(), civ);
            assert_eq!(input.0, marker);
        }
        for len in old.len()..data.contents().len() {
            let mut input = NativeFields(&record[..len]);
            assert!(read_civilization(&mut input, SaveVersion::CURRENT).is_err(), "length {len}");
        }
        let mut bad = data.contents().to_vec();
        bad[old.len() + 4..old.len() + 8].copy_from_slice(&(-1_i32).to_le_bytes());
        assert!(read_civilization(&mut NativeFields(&bad), SaveVersion::CURRENT).is_err());
    }

    #[test]
    fn civilization_install_keeps_pending_order_and_rejects_missing_inputs_before_writing() {
        use crate::{
            game_ids::EEImprovementKind::*,
            world::{Player, UnitClassUpgrade},
        };
        use ee_data::generated::rules_gen::CivAttribute;
        let mut world = crate::World::new();
        let id = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.objects.upgrades.push(Some(world.register_upgrade(UnitClassUpgrade::new(Some(ClassId::new(0))))));
        world.set_player(id, player);
        let mut civ =
            EeGameCivFields { available_points: u32::MAX, name: WideText::from_bytes(b"Saved"), ..Default::default() };
        for level in [21, 2] {
            civ.purchased_upgrades.push(CivUpgrade::new(0, level));
            std::sync::Arc::make_mut(&mut world.data)
                .rules
                .civ_builder
                .attributes
                .push(CivAttribute { level: level as i32, ..Default::default() });
        }
        let mut queued = EeUnitsQueued::default();
        queued
            .map
            .insert(ClassId::new(0), (1.25, vec![kImprovementHitPoints, kImprovementAttack, kImprovementHitPoints]));
        assert!(install_civilization(&mut world, id, &civ, &queued).is_err());
        world.tech_mut().civ_mut().add_category(&Default::default());
        install_civilization(&mut world, id, &civ, &queued).unwrap();
        let player = world.player(id).unwrap();
        assert_eq!(player.civilization, civ);
        assert_eq!(player.fields.queued, queued);
        let mut changed = civ.clone();
        changed.available_points = 5;
        for (class, time, kind) in
            [(1, 1., kImprovementAttack), (0, f32::NAN, kImprovementHitPoints), (0, -1., kImprovementHitPoints)]
        {
            let mut invalid = queued.clone();
            invalid.map.insert(ClassId::new(class), (time, vec![kind]));
            assert!(install_civilization(&mut world, id, &changed, &invalid).is_err());
        }
        changed.deferred_upgrades.push(CivUpgrade::new(0, 21));
        assert!(install_civilization(&mut world, id, &changed, &queued).is_err());
        let player = world.player(id).unwrap();
        assert_eq!(player.civilization, civ);
        assert_eq!(player.fields.queued, queued);
    }

    #[test]
    fn improvements_reject_numbers_that_name_no_class_or_kind() {
        let read = |class: u32, kind: u32| {
            let words = [1, class, 1.25f32.to_bits(), 1, kind];
            let bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            improvements(&mut NativeFields(&bytes))
        };
        let queued = read(7, 9).unwrap();
        assert_eq!(queued.map[&ClassId::new(7)], (1.25, vec![EEImprovementKind::kImprovementHitPoints]));
        assert_eq!(read(0x1_0000, 9), Err("invalid improvement class"));
        for kind in [13, 16, u32::MAX] {
            assert_eq!(read(7, kind), Err("invalid improvement queue"));
        }
    }

    #[test]
    fn selections_preserve_order_and_hotkeys_reject_missing_or_duplicate_members() {
        let ids = [SavedUnitId::new(0x1000004), SavedUnitId::new(0x1000002)];
        let known = BTreeSet::from(ids);
        let read = |formation, second| {
            let bytes: Vec<u8> = [formation, 2, ids[0].raw(), second].into_iter().flat_map(u32::to_le_bytes).collect();
            group(&mut NativeFields(&bytes), &known)
        };
        let group = read(8, ids[1].raw()).unwrap();
        assert_eq!(group.formation, None);
        assert_eq!(group.members, ids);
        assert!(read(0, ids[0].raw()).is_err());
        assert!(read(0, 128).is_err());
        assert!(read(9, ids[1].raw()).is_err());
    }

    #[test]
    fn invalid_point_or_herd_counts_fail_before_resizing() {
        let mut stats = EeUnitsPlayerStats::default();
        let mut bytes = vec![0; 13];
        bytes[4] = 1;
        bytes.extend(u32::MAX.to_le_bytes());
        let before = stats.series[0].points.len();
        assert!(player_stats::load(&mut stats, &mut 0, &mut NativeFields(&bytes)).is_err());
        assert_eq!(stats.series[0].points.len(), before);
        let mut herd = EeHerdFields::default();
        let mut bytes = vec![0; 32 + 2 + 4 + 1 + 36 + 2 + 4 + 16];
        bytes.extend(u32::MAX.to_le_bytes());
        assert_ne!(herd.load_saved(0, 285, &mut SaveFile::new(&mut NativeFields(&bytes))), 0);
        assert!(herd.lists.units.is_empty());
    }
}
