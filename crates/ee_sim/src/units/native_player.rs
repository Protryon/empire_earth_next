//! Structural native player import. The catalog is the enabled dbobjects
//! layout, without publishing unlinked media or scripts into the world.
use crate::{
    ids::{ClassId, PlayerId, SavedUnitId},
    units::{
        improvement::LEVELS,
        player_objects::EE_UNITS_PLAYER_UNIT_BUCKETS,
        player_save,
        save_prim::{self, NativeFields},
        uc_class::ClassRows,
        unit_load,
    },
};
use ee_data::tables::EE_DATA_OBJECT_RECORD;
use std::collections::{BTreeMap, BTreeSet};

/// Class IDs and physics models from the object table compiled by ee_data.
/// This checks save layout compatibility, not equality of every gameplay stat.
pub struct NativeCatalog {
    classes: BTreeMap<ClassId, bool>,
    #[cfg(not(test))]
    pub(super) rows: ClassRows,
}

fn class_id(value: u32) -> Result<ClassId, &'static str> {
    Ok(ClassId::new(value.try_into().map_err(|_| "class ID too large")?))
}

impl NativeCatalog {
    pub fn decode(objects: &[u8]) -> Result<Self, &'static str> {
        let mut file = NativeFields(objects);
        let count = file.number()? as usize;
        let (rows, _) = file.0.as_chunks::<EE_DATA_OBJECT_RECORD>();
        if count > usize::from(u16::MAX) + 1 {
            return Err("too many object classes");
        }
        let rows = ClassRows::decode(rows.get(..count).ok_or("truncated object catalog")?);
        let mut classes = BTreeMap::new();
        for (kind, complex) in rows.saved_classes() {
            if classes.insert(class_id(kind as u32)?, complex).is_some() {
                return Err("duplicate object class");
            }
        }
        if classes.is_empty() {
            return Err("empty object catalog");
        }
        Ok(Self {
            classes,
            #[cfg(not(test))]
            rows,
        })
    }

    pub fn class_count(&self) -> usize {
        self.classes.len()
    }
}

pub struct NativeUpgrade {
    pub name: Vec<u8>,
    pub levels: [i32; LEVELS],
    /// The live loader recomputes this when applying levels against the
    /// improvement table. Keep the original here for validation.
    pub saved_cost: i32,
}

impl NativeUpgrade {
    pub(super) fn check_levels(&self, max_purchases: i32) -> Result<(), &'static str> {
        // CanImprove permits buying at level == mMaxLevel. A saved record
        // includes the last purchase, e.g. Tower with max 1 and range level 2.
        if self.levels.iter().any(|&level| level < 1 || level - 1 > max_purchases.max(0)) {
            return Err("invalid native upgrade level");
        }
        Ok(())
    }
}

pub struct NativePlayer {
    pub computer: bool,
    pub variables: [u32; 10],
    pub upgrades: BTreeMap<ClassId, NativeUpgrade>,
    pub save_visibility: bool,
    pub sees_all: bool,
    pub next_unique_id: u32,
    pub player: PlayerId,
    pub color: [f32; 3],
    pub name: Vec<u8>,
    pub unit_count: u32,
}

/// One player's decoded roster, in the native bucket order. The global
/// and player chain orders remain in the separate world chunk. No partial
/// player is published if a unit has a goal that cannot be staged.
pub struct StagedPlayer {
    pub player: NativePlayer,
    pub units: Vec<(NativeUnitBase, Option<Box<super::NativeComplex>>)>,
    pub observer: bool,
    pub goal_counter: u32,
    pub has_tech_tree: bool,
}

impl StagedPlayer {
    /// Start just after NativeSeats, or at the next controller type. On
    /// success the next section is the player's tech tree if present, or
    /// the population limit otherwise.
    pub fn read(
        bytes: &mut &[u8],
        version: (u32, u32),
        catalog: &NativeCatalog,
        expected: PlayerId,
        roster: &[SavedUnitId],
        sim_world: &mut crate::World,
    ) -> Result<Self, &'static str> {
        if !((0, 283)..=crate::save_versions::CURRENT).contains(&version) {
            return Err("unsupported native player version");
        }
        let mut tail = *bytes;
        let player = NativePlayer::read(&mut tail, catalog)?;
        if player.player != expected {
            return Err("unexpected player ID");
        }
        let mut buckets = player.units(roster, catalog)?;
        let mut units = Vec::new();
        while let Some(base) = buckets.read_base(&mut tail)? {
            let record = if base.complex {
                Some(Box::new(super::NativeComplex::read(&mut tail, version, sim_world)?))
            } else {
                None
            };
            units.push((base, record));
        }
        let mut file = NativeFields(tail);
        let observer = file.flag()?;
        let goal_counter = file.number()?;
        let has_tech_tree = file.flag()?;
        *bytes = file.0;
        Ok(Self { player, units, observer, goal_counter, has_tech_tree })
    }
}

impl NativePlayer {
    /// Read the controller, upgrades and RTS header at a current native
    /// player boundary. Leave the first hash bucket for the unit reader.
    pub fn read(bytes: &mut &[u8], catalog: &NativeCatalog) -> Result<Self, &'static str> {
        let mut file = NativeFields(bytes);
        let computer = match file.number()? {
            0 => false,
            1 => true,
            _ => return Err("unsupported player controller"),
        };
        let mut variables = [0; 10];
        for value in &mut variables {
            *value = file.number()?;
        }
        let count = file.number()? as usize;
        if count != catalog.class_count() || file.number()? != LEVELS as u32 {
            return Err("upgrade catalog mismatch");
        }
        let mut upgrades = BTreeMap::new();
        for _ in 0..count {
            let class = class_id(file.number()?)?;
            if !catalog.classes.contains_key(&class) || upgrades.contains_key(&class) {
                return Err("invalid upgrade class");
            }
            let name = file.text()?.to_vec();
            let mut levels = [0; LEVELS];
            if save_prim::read_levels(&mut file, &mut levels) != 0 {
                return Err("truncated upgrade levels");
            }
            for level in &mut levels {
                *level = i32::from_le(*level);
            }
            let saved_cost = file.number()? as i32;
            upgrades.insert(class, NativeUpgrade { name, levels, saved_cost });
        }
        let save_visibility = file.flag()?;
        let sees_all = file.flag()?;
        let next_unique_id = file.number()?;
        let player = PlayerId::from_index(file.number()? as usize).ok_or("invalid saved player")?;
        let mut color = [0.; 3];
        for channel in &mut color {
            *channel = f32::from_bits(file.number()?);
        }
        let name = file.text()?.to_vec();
        let unit_count = file.number()?;
        *bytes = file.0;
        Ok(Self {
            computer,
            variables,
            upgrades,
            save_visibility,
            sees_all,
            next_unique_id,
            player,
            color,
            name,
            unit_count,
        })
    }

    // Unit-by-ID walks bucket.count links from its first member. Bucket
    // runs may occur in any order but a run cannot reappear after another.
    pub(super) fn check_chain(&self, order: &[SavedUnitId]) -> Result<BTreeSet<SavedUnitId>, &'static str> {
        if order.len() != self.unit_count as usize {
            return Err("unit roster mismatch");
        }
        let mut seen = BTreeSet::new();
        let mut used = [false; EE_UNITS_PLAYER_UNIT_BUCKETS];
        let mut previous = None;
        for &id in order {
            if id.player() != Some(self.player) {
                return Err("unit roster mismatch");
            }
            if !seen.insert(id) {
                return Err("duplicate unit ID");
            }
            let bucket = id.sequence() as usize % used.len();
            if used[bucket] && previous != Some(bucket) {
                return Err("split native owner bucket");
            }
            used[bucket] = true;
            previous = Some(bucket);
        }
        Ok(seen)
    }

    /// Cross-check the players and world chunks before staging a unit.
    pub fn units<'a>(
        &self,
        roster: &[SavedUnitId],
        catalog: &'a NativeCatalog,
    ) -> Result<NativeBuckets<'a>, &'static str> {
        let remaining = self.check_chain(roster)?;
        Ok(NativeBuckets { catalog, remaining, bucket: 0, left: 0 })
    }
}

pub struct NativeBuckets<'a> {
    catalog: &'a NativeCatalog,
    remaining: BTreeSet<SavedUnitId>,
    bucket: u32,
    left: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeUnitBase {
    pub class: ClassId,
    pub complex: bool,
    pub id: SavedUnitId,
    pub tile: [i32; 2],
    pub queued_for_delete: bool,
    pub valid: bool,
    pub resource_type: u32,
    pub resource_amount: i32,
    pub hit_fraction: f32,
}

impl NativeBuckets<'_> {
    /// Read one entry through EEUnit::Load. Simple records are complete.
    /// When complex is set the caller must read EEComplexUnit::Load's
    /// remaining fields before calling again. None leaves the observer flag.
    pub fn read_base(&mut self, bytes: &mut &[u8]) -> Result<Option<NativeUnitBase>, &'static str> {
        let mut file = NativeFields(bytes);
        let mut bucket = self.bucket;
        let mut left = self.left;
        while left == 0 {
            if bucket == super::super::rts_player_save::BUCKETS {
                if !self.remaining.is_empty() {
                    return Err("missing unit records");
                }
                self.bucket = bucket;
                *bytes = file.0;
                return Ok(None);
            }
            left = file.number()?;
            if left as usize > self.remaining.len() {
                return Err("oversized unit bucket");
            }
            bucket += 1;
        }
        let kind = file.number()?;
        let class = class_id(kind)?;
        if !file.flag()? {
            return Err("missing current unit body");
        }
        let complex = file.flag()?;
        let model = self.catalog.classes.get(&class).map(|&model| (kind, i32::from(model)));
        if !player_save::class_fits(model, complex) {
            return Err("saved unit class mismatch");
        }
        let mut rts = Default::default();
        let mut unit = Default::default();
        if unit_load::unit_load(&mut file, &mut rts, &mut unit) != 0 {
            return Err("invalid saved unit body");
        }
        let hit_fraction = f32::from_bits(unit.mHitPoints as u32);
        if !hit_fraction.is_finite() {
            return Err("nonfinite saved hit fraction");
        }
        let id = SavedUnitId::new(rts.mUnitID);
        if id.sequence() % super::super::rts_player_save::BUCKETS != bucket - 1 || !self.remaining.remove(&id) {
            return Err("unit ID absent from saved bucket");
        }
        self.bucket = bucket;
        self.left = left - 1;
        *bytes = file.0;
        Ok(Some(NativeUnitBase {
            class,
            complex,
            id,
            tile: [rts.mTileX, rts.mTileY],
            queued_for_delete: rts.mIsQueuedForDelete,
            valid: rts.mIsValid,
            resource_type: unit.mResourceType,
            resource_amount: unit.mResourceAmount,
            hit_fraction,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::offset_of;
    use ee_data::tables::DbUnitClass;

    fn catalog() -> NativeCatalog {
        let mut table = 1u32.to_le_bytes().to_vec();
        let mut row = [0; EE_DATA_OBJECT_RECORD];
        row[offset_of!(DbUnitClass, mIsEnabled)] = 1;
        row[offset_of!(DbUnitClass, mUnitType)] = 5;
        table.extend(row);
        assert!(NativeCatalog::decode(&table[..table.len() - 1]).is_err());
        NativeCatalog::decode(&table).unwrap()
    }

    fn words(data: &mut Vec<u8>, values: &[u32]) {
        data.extend(values.iter().flat_map(|word| word.to_le_bytes()));
    }

    fn prefix() -> Vec<u8> {
        let mut data = Vec::new();
        words(&mut data, &[1; 11]);
        words(&mut data, &[1, 16, 5, 2]);
        data.extend(b"x\0");
        words(&mut data, &[2; 16]);
        words(&mut data, &[50]);
        data.extend([0, 1]);
        words(&mut data, &[333, 1, 0, 0, 0, 4]);
        data.extend(b"abc\0");
        words(&mut data, &[1]);
        data
    }

    #[test]
    fn computer_upgrades_and_resource_unit_retain_real_saved_values() {
        let sim_world = &mut crate::World::new();
        let catalog = catalog();
        let mut data = prefix();
        words(&mut data, &[0, 1, 5]);
        data.extend([1, 0]);
        words(&mut data, &[4, 9, 0x01000001]);
        data.extend([0, 0, 1]);
        words(&mut data, &[3]);
        let fraction = data.len();
        words(&mut data, &[0.75f32.to_bits(), 421, 0]);
        words(&mut data, &[0; 126]);
        data.push(1); // observer flag
        words(&mut data, &[391]);
        data.extend([1, 55]);
        let mut tail = data.as_slice();
        let owner = PlayerId::new(1).unwrap();
        let id = SavedUnitId::new(0x01000001);
        let saved = StagedPlayer::read(&mut tail, (0, 285), &catalog, owner, &[id], sim_world).unwrap();
        assert_eq!(tail, &[55]);
        assert_eq!(saved.units[0].0.id, id);
        assert!(saved.observer && saved.has_tech_tree);
        assert_eq!(saved.goal_counter, 391);
        let mut truncated = &data[..data.len() - 3];
        assert!(StagedPlayer::read(&mut truncated, (0, 285), &catalog, owner, &[id], sim_world).is_err());
        assert_eq!(truncated.len(), data.len() - 3);
        let mut input = &data[..data.len() - 6];
        let player = NativePlayer::read(&mut input, &catalog).unwrap();
        assert!(player.computer);
        assert_eq!(player.name, b"abc");
        assert_eq!(player.next_unique_id, 333);
        let upgrade = &player.upgrades[&ClassId::new(5)];
        assert_eq!(upgrade.name, b"x");
        assert_eq!(upgrade.levels, [2; 16]);
        assert_eq!(upgrade.saved_cost, 50);
        let mut buckets = player.units(&[SavedUnitId::new(0x01000001)], &catalog).unwrap();
        let base = buckets.read_base(&mut input).unwrap().unwrap();
        assert_eq!(base.tile, [4, 9]);
        assert_eq!(base.hit_fraction, 0.75);
        assert_eq!(base.resource_amount, 421);
        assert_eq!(buckets.read_base(&mut input).unwrap(), None);
        assert_eq!(input, &[1]);

        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            data[fraction..fraction + 4].copy_from_slice(&invalid.to_le_bytes());
            let mut input = data.as_slice();
            let err = StagedPlayer::read(&mut input, (0, 285), &catalog, owner, &[id], sim_world).err();
            assert_eq!(err, Some("nonfinite saved hit fraction"));
            assert_eq!(input.len(), data.len());
        }
    }

    #[test]
    fn last_legal_upgrade_is_one_past_the_purchase_limit() {
        let mut upgrade = NativeUpgrade { name: Vec::new(), levels: [1; LEVELS], saved_cost: 2 };
        assert!(upgrade.check_levels(0).is_ok());
        upgrade.levels[11] = 2;
        assert!(upgrade.check_levels(1).is_ok());
        assert!(upgrade.check_levels(0).is_err());
        for value in [i32::MIN, 0, 3, i32::MAX] {
            upgrade.levels[11] = value;
            assert!(upgrade.check_levels(1).is_err());
        }
    }

    #[test]
    fn owner_order_requires_contiguous_buckets_and_unique_ids() {
        let mut player = NativePlayer::read(&mut prefix().as_slice(), &catalog()).unwrap();
        player.unit_count = 3;
        let id = |seq| SavedUnitId::from_parts(player.player, seq);
        assert!(player.check_chain(&[id(2), id(130), id(1)]).is_ok());
        assert_eq!(player.check_chain(&[id(2), id(1), id(130)]).unwrap_err(), "split native owner bucket");
        assert_eq!(player.check_chain(&[id(2), id(2), id(1)]).unwrap_err(), "duplicate unit ID");
        assert_eq!(player.check_chain(&[id(2), id(130), SavedUnitId::new(1)]).unwrap_err(), "unit roster mismatch");
    }

    #[test]
    fn mismatches_preserve_the_record_boundary() {
        let catalog = catalog();
        let mut data = prefix();
        for n in 0..data.len() {
            let mut input = &data[..n];
            assert!(NativePlayer::read(&mut input, &catalog).is_err());
            assert_eq!(input.len(), n);
        }
        let player = NativePlayer::read(&mut data.as_slice(), &catalog).unwrap();
        let mut buckets = player.units(&[SavedUnitId::new(0x01000000)], &catalog).unwrap();
        let mut record = Vec::new();
        words(&mut record, &[1, 5]);
        record.extend([1, 1]); // wrong complexity
        let mut input = record.as_slice();
        assert!(buckets.read_base(&mut input).is_err());
        assert_eq!(input, record);
        record[9] = 0;
        words(&mut record, &[4, 9, 0x01000080]); // right bucket, wrong identity
        record.extend([0, 0, 1]);
        words(&mut record, &[3, 1f32.to_bits(), 400, 0]);
        let mut input = record.as_slice();
        assert!(buckets.read_base(&mut input).is_err());
        assert_eq!(input, record);
        data[52] = 6; // first upgrade type is absent
        let mut input = data.as_slice();
        assert!(NativePlayer::read(&mut input, &catalog).is_err());
        assert_eq!(input, data);
    }
}
