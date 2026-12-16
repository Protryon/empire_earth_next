//! Inputs for one simulation. Loading code captures these between database
//! phases. Gameplay reads owned rows, never the loader's mutable tables.
//! Addresses in a snapshot are opaque identities for links in legacy records.
use super::*;
use crate::db_tables::Button;
use crate::rules::{RuleNumber, Rules};
use std::sync::{Arc, Weak};

pub type ButtonRef = (usize, Weak<dyn Button>);

#[derive(Clone, Debug)]
pub struct SimulationData {
    pub rules: Rules,
    pub world_entries: Vec<EeDataWorldEntry>,
    pub variants: Vec<EeDataGameVariantFields>,
    pub cp_behaviors: [EeDataCpBehavior; EE_DATA_CP_BEHAVIORS],
    pub targeting: Option<[i32; 30]>,
    pub hit_factors: [[f32; 6]; 6],
    pub colors: Vec<Option<EeDataPlayerColors>>,
    pub animals: Vec<(EeDataAnimalFields, usize)>,
    pub behaviors: Vec<Option<(usize, EeDataUnitBehaviorFields)>>,
    pub upgrades: Vec<Option<(usize, EeDataUpgradeFields)>>,
    pub media: Vec<usize>,
    pub buttons: Vec<Option<ButtonRef>>,
}

impl Default for SimulationData {
    fn default() -> Self {
        Self {
            rules: Rules::default(),
            world_entries: Vec::new(),
            variants: Vec::new(),
            cp_behaviors: [EeDataCpBehavior::default(); EE_DATA_CP_BEHAVIORS],
            targeting: None,
            hit_factors: [[0.; 6]; 6],
            colors: Vec::new(),
            animals: Vec::new(),
            behaviors: Vec::new(),
            upgrades: Vec::new(),
            media: Vec::new(),
            buttons: Vec::new(),
        }
    }
}

impl SimulationData {
    /// Called by the loading host, between table writes and outside World
    /// borrows. Keep sparse slots and the addresses used by saved links.
    pub fn capture() -> Self {
        let rules = crate::ffi::game_rules().clone();
        let world_entries = WORLD.read().unwrap_or_else(|e| e.into_inner()).clone();
        let cp_behaviors = *cp_behaviors();
        let mut target = [0; 30];
        let targeting = ee_data_ai_targeting_table(&mut target).then_some(target);
        let hit_factors = *WEAPON_TO_HIT_FACTORS.read().unwrap_or_else(|e| e.into_inner());
        let media = crate::db_tables::media().snapshot().into_iter().map(|p| p as usize).collect();
        let buttons = crate::db_tables::buttons().simulation_rows();
        let animals = crate::db_tables::animals().simulation_rows();
        let lists = tables();
        let variants = lists[EeDataList::GameVariants as usize]
            .iter()
            .map(|row| {
                let Some(Entry::GameVariant(fields)) = row.as_deref() else { unreachable!("game variants are dense") };
                *fields
            })
            .collect();
        let colors = lists[EeDataList::Colors as usize]
            .iter()
            .map(|row| match row.as_deref() {
                Some(Entry::Color(fields)) => Some(*fields),
                _ => None,
            })
            .collect();
        let behaviors = lists[EeDataList::UnitBehaviors as usize]
            .iter()
            .map(|row| match row.as_deref() {
                Some(Entry::UnitBehavior(fields)) => Some((std::ptr::from_ref(fields) as usize, *fields)),
                _ => None,
            })
            .collect();
        let upgrades = lists[EeDataList::Upgrades as usize]
            .iter()
            .map(|row| match row.as_deref() {
                Some(Entry::Upgrade(fields)) => Some((std::ptr::from_ref(fields) as usize, *fields)),
                _ => None,
            })
            .collect();
        Self {
            rules,
            world_entries,
            variants,
            cp_behaviors,
            targeting,
            hit_factors,
            colors,
            animals,
            behaviors,
            upgrades,
            media,
            buttons,
        }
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
    pub fn weapon_to_hit_factor(&self, weapon: usize, kind: usize) -> f32 {
        self.hit_factors[weapon][kind]
    }
    pub fn player_color(&self, index: usize, which: u32) -> [f32; 3] {
        self.colors.get(index).and_then(Option::as_ref).map_or([1.; 3], |c| c.colors[which.min(3) as usize])
    }
    pub fn behavior_count(&self) -> usize {
        self.behaviors.len()
    }
    pub fn behavior(&self, index: usize) -> Option<EeDataUnitBehaviorFields> {
        Some(self.behaviors.get(index)?.as_ref()?.1)
    }
    pub fn behavior_handle(&self, index: usize) -> usize {
        self.behaviors.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn behavior_index(&self, handle: usize) -> Option<usize> {
        self.behaviors.iter().rposition(|r| r.as_ref().map_or(0, |row| row.0) == handle)
    }
    pub fn upgrade_handle(&self, index: usize) -> usize {
        self.upgrades.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn upgrade_by_addr(&self, addr: usize) -> Option<EeDataUpgradeFields> {
        self.upgrades.iter().flatten().find(|r| r.0 == addr && addr != 0).map(|r| r.1)
    }
    pub fn animal_handle(&self, slot: i32) -> u64 {
        if (slot as usize) < self.animals.len() {
            slot as u64 + 1
        } else {
            0
        }
    }
    fn animal(&self, h: u64) -> Option<&(EeDataAnimalFields, usize)> {
        self.animals.get(usize::try_from(h.checked_sub(1)?).ok()?)
    }
    pub fn animal_fields(&self, h: u64) -> Option<EeDataAnimalFields> {
        Some(self.animal(h)?.0)
    }
    pub fn animal_media(&self, h: u64) -> Option<usize> {
        Some(self.animal(h)?.1)
    }
    pub fn find_animal_id(&self, unit_type: i32) -> Option<i32> {
        self.animals.iter().rev().find(|(a, _)| a.mUnitType == unit_type).map(|(a, _)| a.mAnimalID)
    }
    pub fn media_handle(&self, index: usize) -> usize {
        self.media.get(index).copied().unwrap_or(0)
    }
    pub fn button_handle(&self, index: usize) -> usize {
        self.buttons.get(index).and_then(Option::as_ref).map_or(0, |r| r.0)
    }
    pub fn button(&self, handle: usize) -> Option<Arc<dyn Button>> {
        self.buttons.iter().flatten().find(|r| r.0 == handle)?.1.upgrade()
    }
}
