//! Current player record after the unit buckets. A computer player's AI
//! block follows the returned record and must be decoded before the next
//! controller. All unit references here are unresolved saved IDs.
use super::{NativeCatalog, NativeResearch, NativeRoster, NativeTechnologies, StagedPlayer};
use crate::{
    cp::{file::SaveFile, herd::EeHerdFields},
    ids::{ClassId, PlayerId, SavedUnitId},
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
    /// Eight means keep the existing formation.
    pub formation: u32,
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

fn group(file: &mut NativeFields<'_>, known: &BTreeSet<SavedUnitId>) -> Result<NativeGroup, &'static str> {
    let formation = file.number()?;
    let members = ids(file)?;
    let mut seen = BTreeSet::new();
    if formation > 8 || members.iter().any(|id| !known.contains(id) || !seen.insert(*id)) {
        return Err("invalid saved group");
    }
    Ok(NativeGroup { formation, members })
}

/// Native Load restores the purchased list, not its effects. Replay needs the
/// complete roster and is responsible for rebuilding deferred upgrades.
fn install_civilization(
    world: &mut crate::World,
    id: PlayerId,
    civilization: &EeGameCivFields,
    queued: &EeUnitsQueued,
) -> Result<(), &'static str> {
    use crate::tech::civ::{find_attribute, level_powers, LEVEL_BITS, LEVEL_MASK};
    let bought = &civilization.mPurchasedUpgrades;
    let deferred = &civilization.mDeferredUpgrades;
    if bought.mCount != bought.as_slice().len() || deferred.mCount != 0 || !deferred.as_slice().is_empty() {
        return Err("invalid native civilization lists");
    }
    let tables = world.tech().civ_tables();
    for &upgrade in bought.as_slice() {
        let level = upgrade & LEVEL_MASK;
        if level == 0
            || level > tables.level_count(upgrade >> LEVEL_BITS)
            || find_attribute(&world.data().rules, level as i32).is_none()
            || level_powers(&world.data().rules, level).any(|power| tables.power(power).is_none())
        {
            return Err("unknown native civilization upgrade");
        }
    }
    let player = world.player(id).ok_or("missing native civilization owner")?;
    for (&key, (time, orders)) in &queued.map {
        let class = ClassId::new(key.try_into().map_err(|_| "invalid native improvement class")?);
        let upgrade = player.objects.upgrades.get(class.index()).and_then(|&link| world.upgrade(link));
        if upgrade.and_then(|u| u.class_id()) != Some(class) {
            return Err("missing native improvement class");
        }
        // Empty entries remain until the next advance. Repeated orders are
        // distinct and must stay in purchase order. Stat 13 has no upgrade.
        if !time.is_finite()
            || *time < 0.0
            || orders.iter().any(|&index| index == 13 || index as usize >= crate::units::improvement::LEVELS)
        {
            return Err("invalid native improvement queue");
        }
    }
    let player = world.player_mut(id).expect("validated native civilization owner");
    player.civilization.clone_from(civilization);
    player.fields.mQueued.clone_from(queued);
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
        version: (u32, u32),
        objects: &NativeCatalog,
        tech: &NativeTechnologies,
        owner: PlayerId,
        roster: &NativeRoster,
    ) -> Result<Self, &'static str> {
        let own = roster.players.get(owner.index()).ok_or("missing player order")?;
        let mut tail = *bytes;
        let staged = StagedPlayer::read(&mut tail, version, objects, owner, own)?;
        let research = staged.has_tech_tree.then(|| NativeResearch::read(&mut tail, tech)).transpose()?;
        let mut file = NativeFields(tail);
        let mut saved = EeUnitsPlayerSaved {
            mScenarioVariables: staged.player.variables,
            mPopLimit: file.number()? as i32,
            ..Default::default()
        };
        if file.number()? as usize != saved.mResourceCaps.len() {
            return Err("invalid resource cap count");
        }
        for cap in &mut saved.mResourceCaps {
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
        if player_stats::load(&mut statistics, &mut end_time, &mut file) != 0 {
            return Err("invalid player statistics");
        }
        saved.mPopulationCount = file.number()? as i32;
        saved.mEndOfGameCount = file.number()? as i32;
        for (enemy, chat) in saved.mEnemies.iter_mut().zip(&mut saved.mSendChatMessage) {
            *enemy = file.number()?;
            *chat = file.flag()?;
        }
        let mut air: [EeUnitsAtc; 4] = Default::default();
        if file.number()? as usize != air.len() {
            return Err("invalid air controller count");
        }
        for controller in &mut air {
            if atc_save::load(controller, &mut file) != 0 {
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
        saved.mCombatState = file.number()?;
        saved.mNumCapitols = file.number()? as i32;
        saved.mSharedLOS = file.flag()?;
        saved.mChatType = file.number()?;
        let mut civilization = EeGameCivFields::default();
        for _ in 0..file.number()? {
            civilization.mPurchasedUpgrades.push(file.number()?);
        }
        civilization.mAvailablePoints = file.number()?;
        civilization.mMaxPoints = file.number()?;
        civilization.mNoPointsAdded = file.flag()?;
        civilization.mUnchanged = file.flag()?;
        civilization.mName = WideText::from_bytes(file.text()?);
        let members = own.iter().copied().collect();
        let mut groups: [NativeGroup; 20] = Default::default();
        for hotkey in &mut groups {
            *hotkey = group(&mut file, &members)?;
        }
        let civilization_file = file.text()?.to_vec();
        let mut queued = EeUnitsQueued::default();
        for _ in 0..file.number()? {
            let id = file.number()?;
            let timer = f32::from_bits(file.number()?);
            if queued.map.insert(id, (timer, list(&mut file)?)).is_some() {
                return Err("duplicate queued improvement");
            }
        }
        let sites = ids(&mut file)?;
        let mut herds = Vec::new();
        for _ in 0..file.number()? {
            let mut herd = EeHerdFields::default();
            if herd.load_saved(version.0, version.1, &mut SaveFile::new(&mut file)) != 0 {
                return Err("invalid saved herd");
            }
            herds.push(herd);
        }

        if file.number()? != 2 || file.number()? != 5 {
            return Err("invalid tribute dimensions");
        }
        for tribute in &mut saved.mTributes {
            *tribute = file.number()?;
        }
        saved.mGameResult = file.number()?;
        let mut events = Vec::new();
        for _ in 0..file.number()? {
            let mut event = EeUnitsPlayerEvent::default();
            if player_events::load_event(&mut event, &mut file) != 0 {
                return Err("invalid player event");
            }
            events.push(event);
        }
        saved.mHighGroundBonus = f32::from_bits(file.number()?);
        saved.mHealTimer = f32::from_bits(file.number()?);
        saved.mDisconnected = file.flag()?;
        saved.mCivilizationLocked = file.flag()?;
        saved.mCivilizationChosen = file.flag()?;
        saved.mCivUpgradesPurchased = file.flag()?;
        let mut off_map = Vec::new();
        for _ in 0..file.number()? {
            let mut entry = EeUnitsOffMapInfo::default();
            if player_lists::off_map_load(&mut entry, &mut file) != 0 {
                return Err("invalid off map unit");
            }
            off_map.push(entry);
        }
        let wonders = ids(&mut file)?;
        saved.mFreeUnitCounter = file.number()?;
        for amount in saved.mResourceTrade.iter_mut().chain(&mut saved.mInsuranceRefunds) {
            *amount = file.number()? as i32;
        }
        saved.mNumVitalBuildings = file.number()? as i32;
        saved.mFreeUnitInterval = file.number()?;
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
    fn civilization_install_keeps_pending_order_and_rejects_missing_inputs_before_writing() {
        use crate::{
            tech::civ::make_upgrade,
            world::{Player, UnitClassUpgrade},
        };
        use ee_data::generated::rules_gen::CivAttribute;
        let mut world = crate::World::new();
        let id = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.objects.upgrades.push(world.register_upgrade(UnitClassUpgrade::new(Some(ClassId::new(0)))));
        world.set_player(id, player);
        let mut civ =
            EeGameCivFields { mAvailablePoints: u32::MAX, mName: WideText::from_bytes(b"Saved"), ..Default::default() };
        for level in [21, 2] {
            civ.mPurchasedUpgrades.push(make_upgrade(0, level));
            std::sync::Arc::make_mut(&mut world.data)
                .rules
                .civ_builder
                .attributes
                .push(CivAttribute { level: level as i32, ..Default::default() });
        }
        let mut queued = EeUnitsQueued::default();
        queued.map.insert(0, (1.25, vec![9, 1, 9]));
        assert!(install_civilization(&mut world, id, &civ, &queued).is_err());
        world.tech_mut().civ_mut().add_category(&Default::default());
        install_civilization(&mut world, id, &civ, &queued).unwrap();
        let player = world.player(id).unwrap();
        assert_eq!(player.civilization, civ);
        assert_eq!(player.fields.mQueued, queued);
        let mut changed = civ.clone();
        changed.mAvailablePoints = 5;
        for (class, time, index) in [(1, 1., 1), (0, f32::NAN, 9), (0, -1., 9), (0, 1., 13), (0, 1., 16)] {
            let mut invalid = queued.clone();
            invalid.map.insert(class, (time, vec![index]));
            assert!(install_civilization(&mut world, id, &changed, &invalid).is_err());
        }
        changed.mDeferredUpgrades.push(make_upgrade(0, 21));
        assert!(install_civilization(&mut world, id, &changed, &queued).is_err());
        let player = world.player(id).unwrap();
        assert_eq!(player.civilization, civ);
        assert_eq!(player.fields.mQueued, queued);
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
        assert_eq!(group.formation, 8);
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
        assert_ne!(player_stats::load(&mut stats, &mut 0, &mut NativeFields(&bytes)), 0);
        assert_eq!(stats.series[0].points.len(), before);
        let mut herd = EeHerdFields::default();
        let mut bytes = vec![0; 32 + 2 + 4 + 1 + 36 + 2 + 4 + 16];
        bytes.extend(u32::MAX.to_le_bytes());
        assert_ne!(herd.load_saved(0, 285, &mut SaveFile::new(&mut NativeFields(&bytes))), 0);
        assert!(herd.mLists.units.is_empty());
    }
}
