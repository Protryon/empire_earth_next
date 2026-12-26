//! The db tables and rules a game was loaded with. The loading code fills one set and publishes it; a simulation
//! holds the set it was given and never sees a later change. A behavior or upgrade is linked by its slot plus one, media and buttons by the key their table issued. Zero is no
//! row.

use super::*;
use crate::db_tables::Button;
use crate::rules::{RuleNumber, Rules};
use std::sync::{Arc, Weak};

pub type ButtonRef = (u64, Weak<dyn Button>);

#[derive(Clone, Debug)]
pub struct SimulationData {
    pub rules: Rules,
    pub world_entries: Vec<EeDataWorldEntry>,
    pub variants: Vec<EeDataGameVariantFields>,
    pub starting_resources: Vec<EeDataStartingResourcesFields>,
    pub terrain_types: Vec<EeDataTerrainTypeFields>,
    pub cp_behaviors: [EeDataCpBehavior; EE_DATA_CP_BEHAVIORS],
    pub targeting: Option<[i32; 30]>,
    pub hit_factors: [[f32; 6]; 6],
    pub colors: Vec<Option<EeDataPlayerColors>>,
    pub animals: Vec<(EeDataAnimalFields, u64)>,
    pub behaviors: Vec<Option<(u64, EeDataUnitBehaviorFields)>>,
    pub upgrades: Vec<Option<(u64, EeDataUpgradeFields)>>,
    pub media: Vec<u64>,
    pub buttons: Vec<Option<ButtonRef>>,
    /// What the running mods say of civilizations.
    pub civilizations: std::sync::Arc<crate::traits::CivilizationMods>,
    /// The unit types that running mods gave a list of roles.
    pub set_roles: std::sync::Arc<crate::unit_roles::SetRoles>,
}

impl Default for SimulationData {
    fn default() -> Self {
        Self {
            rules: Rules::default(),
            world_entries: Vec::new(),
            variants: Vec::new(),
            starting_resources: Vec::new(),
            terrain_types: Vec::new(),
            cp_behaviors: [EeDataCpBehavior::default(); EE_DATA_CP_BEHAVIORS],
            targeting: None,
            hit_factors: [[0.; 6]; 6],
            colors: Vec::new(),
            animals: Vec::new(),
            behaviors: Vec::new(),
            upgrades: Vec::new(),
            media: Vec::new(),
            buttons: Vec::new(),
            civilizations: Default::default(),
            set_roles: Default::default(),
        }
    }
}

/// Why a simulation input was refused; nothing of the call was installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputError {
    /// This compiled table's row count and length disagree, or it has not the rows the game needs.
    Table(&'static str),
    /// gameoptions.yaml does not read: the reader's own message.
    GameOptions(crate::text::Failure),
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InputError::Table(name) => write!(f, "invalid {name} table"),
            InputError::GameOptions(e) => write!(f, "invalid gameoptions document: {e}"),
        }
    }
}

impl std::error::Error for InputError {}

// Validate the entire counted table before any row reaches the fixed-layout
// codecs. Those codecs also support partial records and zero-fill short reads.
fn compiled_rows(bytes: &[u8], width: usize) -> Option<std::slice::ChunksExact<'_, u8>> {
    let (count, payload) = bytes.split_first_chunk::<4>()?;
    let rows = payload.chunks_exact(width);
    (rows.remainder().is_empty() && rows.len() == u32::from_le_bytes(*count) as usize).then_some(rows)
}

/// Rows with the link each slot has: its position plus one. A slot without a row keeps none.
pub fn linked<T>(rows: impl IntoIterator<Item = Option<T>>) -> Vec<Option<(u64, T)>> {
    rows.into_iter().enumerate().map(|(slot, row)| Some((slot as u64 + 1, row?))).collect()
}

/// The to-hit table from its records: None unless there are six.
pub fn hit_factors(records: &[DbToHit]) -> Option<[[f32; 6]; 6]> {
    let records: &[DbToHit; 6] = records.try_into().ok()?;
    Some(records.each_ref().map(to_hit_factors))
}

/// The computer players' targeting weights from their records, row by row: None unless there are three.
pub fn targeting_weights(records: &[DbAiTargeting]) -> Option<[i32; 30]> {
    let records: &[DbAiTargeting; 3] = records.try_into().ok()?;
    let mut weights = [0; 30];
    for (dest, record) in weights.as_chunks_mut::<10>().0.iter_mut().zip(records) {
        *dest = ai_targeting_row(record);
    }
    Some(weights)
}

impl SimulationData {
    /// Weapon damage uses every row of dbweapontohit. Reject a partial
    /// matrix before replacing any factors in this session.
    pub fn install_hit_factors(&mut self, bytes: &[u8]) -> Result<(), InputError> {
        let refused = InputError::Table("dbweapontohit");
        let rows = compiled_rows(bytes, DbToHit::SIZE).ok_or(refused.clone())?;
        self.hit_factors = hit_factors(&rows.map(DbToHit::from_bytes).collect::<Vec<_>>()).ok_or(refused)?;
        Ok(())
    }

    /// Target searches use the same three scoring rows as the loading host.
    /// Validate the complete compiled table before replacing any weights.
    pub fn install_targeting(&mut self, bytes: &[u8]) -> Result<(), InputError> {
        let refused = InputError::Table("dbaiunittargeting");
        let rows = compiled_rows(bytes, DbAiTargeting::SIZE).ok_or(refused.clone())?;
        let weights = targeting_weights(&rows.map(DbAiTargeting::from_bytes).collect::<Vec<_>>()).ok_or(refused)?;
        self.targeting = Some(weights);
        Ok(())
    }

    /// Install complete compiled dbunitbehavior, dbupgrade and dbanimals
    /// tables before binding any classes.
    /// Animals keep load order and have no presentation resources.
    pub fn install_class_inputs(
        &mut self,
        unit_behavior: &[u8],
        upgrades: &[u8],
        animals: &[u8],
    ) -> Result<(), InputError> {
        let behaviors =
            compiled_rows(unit_behavior, DbUnitBehavior::SIZE).ok_or(InputError::Table("dbunitbehavior"))?;
        let upgrades = compiled_rows(upgrades, DbUpgrade::SIZE).ok_or(InputError::Table("dbupgrade"))?;
        let animals = compiled_rows(animals, DbAnimal::SIZE).ok_or(InputError::Table("dbanimals"))?;
        self.behaviors = linked(behaviors.map(|bytes| unit_behavior_fields(&DbUnitBehavior::from_bytes(bytes))));
        self.upgrades = linked(upgrades.map(|bytes| upgrade_fields(&DbUpgrade::from_bytes(bytes))));
        self.animals = animals.map(|bytes| (animal_fields(&DbAnimal::from_bytes(bytes)).0, 0)).collect();
        Ok(())
    }

    /// Game variants use a dense index after skipping disabled rows, just
    /// like the list populated by the connected database loader.
    pub fn install_game_variants(&mut self, variants: &[u8]) -> Result<(), InputError> {
        let rows =
            compiled_rows(variants, std::mem::size_of::<DbGameVariant>()).ok_or(InputError::Table("dbgamevariant"))?;
        self.variants = rows.filter_map(|row| game_variant_fields(&DbGameVariant::from_bytes(row))).collect();
        Ok(())
    }

    /// Install compiled dbworld entries in constant ID order.
    pub fn install_world_entries(&mut self, world: &[u8]) -> Result<(), InputError> {
        let rows = compiled_rows(world, EeDataWorldEntry::SIZE).ok_or(InputError::Table("dbworld"))?;
        self.world_entries = rows.map(EeDataWorldEntry::from_bytes).collect();
        Ok(())
    }

    /// Install a compiled dbcpbehavior table and the corresponding raw
    /// gameoptions.yaml before creating controllers. Neither input is
    /// published until both have passed the game's decoding rules.
    pub fn install_computer_inputs(&mut self, behaviors: &[u8], options: &[u8]) -> Result<(), InputError> {
        let rows = compiled_rows(behaviors, EeDataCpBehavior::SIZE).ok_or(InputError::Table("dbcpbehavior"))?;
        let options = crate::rules::game_options_from_bytes(options).map_err(InputError::GameOptions)?;
        let mut table = [EeDataCpBehavior::default(); EE_DATA_CP_BEHAVIORS];
        for row in rows {
            let bytes = row.try_into().expect("validated CP behavior record");
            cp_behavior_store(&mut table, &EeDataCpBehavior::from_bytes(bytes));
        }
        self.rules.game_options = options;
        self.cp_behaviors = table;
        Ok(())
    }

    pub fn entry(&self, id: u32) -> EeDataWorldEntry {
        self.world_entry(id).unwrap_or_default()
    }
    pub fn world_entry(&self, id: u32) -> Option<EeDataWorldEntry> {
        self.world_entries.get(id as usize).copied()
    }
    pub fn game_variant(&self, index: usize) -> Option<EeDataGameVariantFields> {
        self.variants.get(index).copied()
    }
    pub fn rule_float(&self, n: &RuleNumber) -> f32 {
        n.resolve_float(|row| self.entry(row))
    }
    pub fn cp_behavior(&self, index: usize) -> EeDataCpBehavior {
        self.cp_behaviors[index]
    }
    pub fn starting_resources(&self, index: usize) -> Option<EeDataStartingResourcesFields> {
        self.starting_resources.get(index).copied()
    }
    pub fn terrain_type(&self, index: usize) -> Option<EeDataTerrainTypeFields> {
        self.terrain_types.get(index).copied()
    }
    /// Colour `which` (0 the main, 1 the second, 2 the dark shade, 3 the fourth) of player colour `index`; white past
    /// the table or for a row not loaded.
    pub fn player_color(&self, index: usize, which: u32) -> [f32; 3] {
        self.colors.get(index).and_then(Option::as_ref).map_or([1.; 3], |c| c.colors[(which as usize).min(3)])
    }
    /// The first player colour whose main colour is this one, else 0.
    pub fn find_player_color(&self, main: [f32; 3]) -> usize {
        self.colors.iter().position(|row| row.as_ref().is_some_and(|c| c.colors[0] == main)).unwrap_or(0)
    }
    pub fn minimap_color(&self, index: usize, unit: bool) -> [f32; 3] {
        self.colors.get(index).and_then(Option::as_ref).map_or([1.; 3], |c| c.colors[if unit { 1 } else { 2 }])
    }
    pub fn behavior_count(&self) -> usize {
        self.behaviors.len()
    }
    pub fn behavior(&self, index: usize) -> Option<EeDataUnitBehaviorFields> {
        Some(self.behaviors.get(index)?.as_ref()?.1)
    }
    pub fn behavior_handle(&self, index: usize) -> u64 {
        self.behaviors.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn behavior_index(&self, handle: u64) -> Option<usize> {
        self.behaviors.iter().rposition(|r| r.as_ref().map_or(0, |row| row.0) == handle)
    }
    pub fn upgrade_handle(&self, index: usize) -> u64 {
        self.upgrades.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn upgrade_by_addr(&self, handle: u64) -> Option<EeDataUpgradeFields> {
        self.upgrades.iter().flatten().find(|r| r.0 == handle && handle != 0).map(|r| r.1)
    }
    pub fn animal_handle(&self, slot: i32) -> u64 {
        if (slot as usize) < self.animals.len() {
            slot as u64 + 1
        } else {
            0
        }
    }
    fn animal(&self, h: u64) -> Option<&(EeDataAnimalFields, u64)> {
        self.animals.get(usize::try_from(h.checked_sub(1)?).ok()?)
    }
    pub fn animal_fields(&self, h: u64) -> Option<EeDataAnimalFields> {
        Some(self.animal(h)?.0)
    }
    pub fn animal_media(&self, h: u64) -> Option<u64> {
        Some(self.animal(h)?.1)
    }
    pub fn find_animal_id(&self, unit_type: i32) -> Option<i32> {
        self.animals.iter().rev().find(|(a, _)| a.unit_type == unit_type).map(|(a, _)| a.animal_id)
    }
    pub fn media_handle(&self, index: usize) -> u64 {
        self.media.get(index).copied().unwrap_or(0)
    }
    pub fn button_handle(&self, index: usize) -> u64 {
        self.buttons.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn button_ref(&self, handle: u64) -> Option<&Weak<dyn Button>> {
        Some(&self.buttons.iter().flatten().find(|r| r.0 == handle)?.1)
    }
    pub fn button(&self, handle: u64) -> Option<Arc<dyn Button>> {
        self.button_ref(handle)?.upgrade()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_colours_read_white_without_a_row() {
        let mut r = DbColor::zeroed();
        (r.color_red, r.color_green, r.color2_red) = (0.5, 0.25, 1.0);
        let data = SimulationData { colors: vec![None, Some(player_colors(&r))], ..Default::default() };
        assert_eq!(data.player_color(1, 2), [0.6, 0.0, 0.0]);
        assert_eq!(data.player_color(0, 0), [1.0; 3], "a row not loaded reads white");
        assert_eq!(data.player_color(5, 0), [1.0; 3], "past the table reads white");
        assert_eq!(data.find_player_color([0.5, 0.25, 0.0]), 1);
        assert_eq!(data.find_player_color([0.5, 0.25, 0.1]), 0);
        assert_eq!(DbColor::SIZE, 168);
    }

    #[test]
    fn a_linked_slot_keeps_its_place_and_a_missing_row_reads_as_none() {
        assert_eq!(linked([Some('a'), None, Some('b')]), [Some((1, 'a')), None, Some((3, 'b'))]);
        let data = SimulationData::default();
        assert_eq!(data.starting_resources(usize::MAX), None);
        assert_eq!(data.entry(5), EeDataWorldEntry::default());
        assert_eq!((EeDataWorldEntry::SIZE, DbUpgrade::SIZE), (28, 240));
    }

    #[test]
    fn upgrade_lookups_distinguish_handles_with_the_same_low_word() {
        let low = EeDataUpgradeFields { max_level: 1, ..Default::default() };
        let high = EeDataUpgradeFields { max_level: 2, ..Default::default() };
        let key = 0x1_0000_0001;
        let data = SimulationData { upgrades: vec![Some((1, low)), Some((key, high))], ..Default::default() };
        assert_eq!(data.upgrade_handle(1), key);
        assert_eq!(data.upgrade_by_addr(key), Some(high));
        assert_eq!(data.upgrade_by_addr(1), Some(low));
        assert_eq!(data.upgrade_by_addr(key + (1 << 32)), None);
    }

    #[test]
    fn targeting_rows_keep_load_order_and_reject_partial_updates() {
        let mut data = SimulationData::default();
        let other = data.clone();
        let mut bytes = 3u32.to_le_bytes().to_vec();
        for i in 0..3 {
            let mut row = DbAiTargeting::zeroed();
            row.unused_index = 2 - i;
            row.attacker_bonus = 40 + i;
            row.immobile_target_bonus = -20 - i;
            row.unused1 = 99;
            row.max_value = 70 + i;
            bytes.extend(row.to_bytes());
        }
        data.install_targeting(&bytes).unwrap();
        let weights = data.targeting.unwrap();
        assert_eq!([weights[0], weights[10], weights[20]], [40, 41, 42]);
        assert_eq!(weights[28..], [-22, 72]);
        assert_eq!(other.targeting, None);
        assert!(data.install_targeting(&bytes[..bytes.len() - 1]).is_err());
        bytes[..4].copy_from_slice(&2u32.to_le_bytes());
        bytes.truncate(bytes.len() - std::mem::size_of::<DbAiTargeting>());
        assert!(data.install_targeting(&bytes).is_err());
        assert_eq!(data.targeting, Some(weights));
    }

    #[test]
    fn weapon_rows_are_ordered_complete_and_local_to_the_match() {
        let mut data = SimulationData::default();
        let other = data.clone();
        let mut bytes = 6u32.to_le_bytes().to_vec();
        for i in 0..6 {
            let mut row = DbToHit::zeroed();
            row.percents[i] = 100;
            row.percents[(i + 1) % 6] = 150;
            bytes.extend(row.to_bytes());
        }
        data.install_hit_factors(&bytes).unwrap();
        assert_eq!(data.hit_factors[5], [1.5, 0., 0., 0., 0., 1.]);
        assert_eq!(other.hit_factors[5], [0.; 6]);
        let original = data.hit_factors;
        assert!(data.install_hit_factors(&bytes[..bytes.len() - 1]).is_err());
        bytes[..4].copy_from_slice(&5u32.to_le_bytes());
        bytes.truncate(bytes.len() - std::mem::size_of::<DbToHit>());
        assert!(data.install_hit_factors(&bytes).is_err());
        assert_eq!(data.hit_factors, original);
    }

    #[test]
    fn class_inputs_keep_sparse_slots_and_animal_order_without_media() {
        let mut behavior = DbUnitBehavior::zeroed();
        behavior.index = -1;
        let mut behaviors = 2u32.to_le_bytes().to_vec();
        behaviors.extend(behavior.to_bytes());
        behavior.index = 1;
        behavior.can_flee = 1;
        behaviors.extend(behavior.to_bytes());

        let mut upgrade = DbUpgrade::zeroed();
        upgrade.attack_step = 1.25;
        let mut upgrades = 2u32.to_le_bytes().to_vec();
        upgrades.extend(upgrade.to_bytes());
        upgrade.index = -1;
        upgrades.extend(upgrade.to_bytes());

        let mut animal = DbAnimal::zeroed();
        animal.unit_type = 77;
        animal.min_birth_interval = 3;
        animal.media = 1;
        let mut animals = 2u32.to_le_bytes().to_vec();
        animals.extend(animal.to_bytes());
        animal.animal_id = 1;
        animals.extend(animal.to_bytes());

        let mut data = SimulationData::default();
        data.install_class_inputs(&behaviors, &upgrades, &animals).unwrap();
        assert_eq!(data.behavior_count(), 2);
        assert_eq!(data.behavior_handle(0), 0);
        assert_eq!(data.behavior_index(data.behavior_handle(1)), Some(1));
        assert!(data.behavior(1).unwrap().can_flee);
        assert_eq!(data.upgrade_by_addr(data.upgrade_handle(0)).unwrap().factors[1].offset, 1.25);
        assert_eq!(data.upgrade_handle(1), 0);
        assert_eq!(data.animal_fields(data.animal_handle(0)).unwrap().min_birth_interval, 3000);
        assert_eq!(data.find_animal_id(77), Some(1), "the last row of a kind");
        assert_eq!(data.find_animal_id(9), None);
        assert_eq!((data.animal_handle(-1), data.animal_handle(2)), (0, 0));
        assert_eq!((data.animal_fields(0), data.animal_fields(u64::MAX)), (None, None));
        assert_eq!(data.animal_media(data.animal_handle(1)), Some(0));

        // Reject a bad header, a truncated record or a trailing byte before
        // replacing any of the three tables, even if earlier inputs are valid.
        let empty = 0u32.to_le_bytes();
        let original = data.clone();
        assert!(data.install_class_inputs(&u32::MAX.to_le_bytes(), &empty, &empty).is_err());
        upgrades.pop();
        assert!(data.install_class_inputs(&empty, &upgrades, &empty).is_err());
        animals.push(0);
        assert!(data.install_class_inputs(&empty, &empty, &animals).is_err());
        assert_eq!(data.behaviors, original.behaviors);
        assert_eq!(data.upgrades, original.upgrades);
        assert_eq!(data.animals, original.animals);
    }

    #[test]
    fn compiled_variants_skip_negative_rows_and_reject_partial_input_atomically() {
        let mut row = DbGameVariant::zeroed();
        let mut bytes = 2u32.to_le_bytes().to_vec();
        row.index = -1;
        bytes.extend(row.to_bytes());
        row.index = 9;
        row.morale_bonus = 17;
        bytes.extend(row.to_bytes());
        let mut data = SimulationData::default();
        data.install_game_variants(&bytes).unwrap();
        assert!(data.install_game_variants(&bytes[..bytes.len() - 1]).is_err());
        assert_eq!(data.game_variant(0).unwrap().morale_bonus, 17);
        assert!(data.game_variant(1).is_none());
    }

    #[test]
    fn compiled_world_entries_belong_to_the_receiving_data() {
        let csv =
            b"#eedata dbworld\n#format 3\nrow,id,mFloatValue,mFloatValue2,mLongValue,mLongValue2\n0,solo,1.5,0,-7,2\n";
        let bytes = crate::content::compile_table(b"dbworld", csv).unwrap();
        let mut data = SimulationData::default();
        data.install_world_entries(&bytes).unwrap();
        assert!(data.install_world_entries(&bytes[..3]).is_err());
        let row = data.world_entry(0).unwrap();
        assert_eq!((row.float_value, row.long_value, row.long_value2), (1.5, -7, 2));
        assert!(data.world_entry(1).is_none());
        assert!(SimulationData::default().world_entry(0).is_none());
    }

    #[test]
    fn computer_inputs_bind_indexed_rows_and_difficulty_to_one_session() {
        let mut behaviors = 4u32.to_le_bytes().to_vec();
        for (index, value) in [(48i32, 1.5f32), (5, 2.), (0, 3.), (48, 4.)] {
            let mut bytes = [0u8; EeDataCpBehavior::SIZE];
            bytes[4..8].copy_from_slice(&index.to_le_bytes());
            bytes[48..52].copy_from_slice(&value.to_le_bytes());
            bytes[52] = 2;
            behaviors.extend(bytes);
        }
        let options = b"eedata: gameoptions
difficulties:
  - id: custom
    ai_level: 2
    ai_cheats: [cost, retire]
    damage_scale_human_target: difficulty_damage_scale.F2
";
        let mut data = SimulationData::default();
        let scale = crate::world_constants::EEWorldConstant::kWorldDifficultyDamageScale as usize;
        data.world_entries.resize(scale + 1, EeDataWorldEntry::default());
        data.world_entries[scale].float_value2 = 0.75;
        data.install_computer_inputs(&behaviors, options).unwrap();
        assert_eq!(data.cp_behavior(0), EeDataCpBehavior::default());
        assert_eq!(data.cp_behavior(5).float_value, 2.);
        assert!(data.cp_behavior(5).is_settable);
        assert_eq!(data.cp_behavior(48).float_value, 16.);
        let difficulty = &data.rules.game_options.difficulties[0];
        assert_eq!(difficulty.ai_level, 2);
        assert_eq!(difficulty.ai_cheats, 1 | 1 << 6);
        assert_eq!(data.rule_float(&difficulty.scale_human_target), 0.75);

        let saved = data.clone();
        let empty = 0u32.to_le_bytes();
        for invalid in [
            b"eedata: combat".as_slice(),
            b"format: 999",
            b"difficulties: []",
            b"difficulties:\n  - id: invalid\n    ai_level: 3",
        ] {
            assert!(data.install_computer_inputs(&empty, invalid).is_err());
        }
        assert!(data.install_computer_inputs(&behaviors[1..], b"").is_err());
        assert_eq!(data.cp_behaviors, saved.cp_behaviors);
        assert_eq!(data.rules.game_options, saved.rules.game_options);

        data.install_computer_inputs(&empty, b"").unwrap();
        assert_eq!(data.cp_behavior(48), EeDataCpBehavior::default());
        assert_eq!(data.rules.game_options, Rules::default().game_options);
        assert_eq!(saved.cp_behavior(48).float_value, 16.);
    }
}
