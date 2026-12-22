//! A portable checkpoint records the civilization after its effects have
//! reached the roster and class tables. Replaying purchases here would grant
//! them twice. Keep pending population upgrades separately, in replay order.
use super::sections::{put_bytes, Reader};
use crate::{
    ids::PlayerId,
    tech::{civ::LEVEL_MASK, civilization::EE_TECH_CIV_DEFERRED_INDEX},
    units::player_civ::EeGameCivFields,
    wide_text::WideText,
    World,
};

const MAGIC: &[u8; 5] = b"EECV\x01";
const NO_POINTS_ADDED: u8 = 1;
const UNCHANGED: u8 = 2;
const NAME: u8 = 4;

fn check_catalog(world: &World, civ: &EeGameCivFields) -> Result<(), &'static str> {
    if !civ.mPurchasedUpgrades.known_in(world) || !civ.mDeferredUpgrades.known_in(world) {
        return Err("unknown civilization upgrade");
    }
    Ok(())
}

fn check_lists(civ: &EeGameCivFields) -> Result<(), &'static str> {
    for list in [&civ.mPurchasedUpgrades, &civ.mDeferredUpgrades] {
        if list.mCount != list.as_slice().len() || list.as_slice().iter().any(|u| u & LEVEL_MASK == 0) {
            return Err("invalid civilization upgrades");
        }
    }
    if civ.mDeferredUpgrades.as_slice().iter().any(|u| u & LEVEL_MASK != EE_TECH_CIV_DEFERRED_INDEX) {
        return Err("invalid deferred civilization upgrade");
    }
    Ok(())
}

pub(super) fn capture(world: &World) -> Result<Vec<u8>, &'static str> {
    let mut seats = 0u32;
    let mut out = Vec::new();
    for (id, player) in world.players() {
        let civ = &player.civilization;
        if *civ == EeGameCivFields::default() {
            continue;
        }
        check_lists(civ)?;
        check_catalog(world, civ)?;
        if !civ.mReplacedUnits.is_empty() {
            return Err("units replaced by a mod are not in a portable match");
        }
        if seats == 0 {
            out.extend(MAGIC);
            out.extend(0u32.to_le_bytes());
        }
        seats |= 1 << id.index();
        let mut flags = if civ.mNoPointsAdded { NO_POINTS_ADDED } else { 0 };
        if civ.mUnchanged {
            flags |= UNCHANGED;
        }
        if !civ.mName.is_null() {
            flags |= NAME;
        }
        out.push(flags);
        out.extend(civ.mAvailablePoints.to_le_bytes());
        out.extend(civ.mMaxPoints.to_le_bytes());
        if flags & NAME != 0 {
            put_bytes(&mut out, civ.mName.bytes())?;
        }
        for list in [&civ.mPurchasedUpgrades, &civ.mDeferredUpgrades] {
            let count = u32::try_from(list.mCount).map_err(|_| "too many civilization upgrades")?;
            out.extend(count.to_le_bytes());
            for value in list.as_slice() {
                out.extend(value.to_le_bytes());
            }
        }
    }
    if seats != 0 {
        out[MAGIC.len()..][..4].copy_from_slice(&seats.to_le_bytes());
    }
    Ok(out)
}

fn decode(bytes: &[u8]) -> Result<Vec<(PlayerId, EeGameCivFields)>, &'static str> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let mut input = Reader(bytes);
    if input.read::<5>()? != *MAGIC {
        return Err("invalid civilization header");
    }
    let mut seats = u32::from_le_bytes(input.read()?);
    if seats == 0 || seats >> PlayerId::MAX_SLOTS != 0 {
        return Err("invalid civilization seats");
    }
    let mut records = Vec::new();
    while seats != 0 {
        let id = PlayerId::from_index(seats.trailing_zeros() as usize).expect("checked seats");
        seats &= seats - 1;
        let [flags] = input.read()?;
        if flags & !(NO_POINTS_ADDED | UNCHANGED | NAME) != 0 {
            return Err("invalid civilization flags");
        }
        let mut civ = EeGameCivFields {
            mNoPointsAdded: flags & NO_POINTS_ADDED != 0,
            mUnchanged: flags & UNCHANGED != 0,
            mAvailablePoints: u32::from_le_bytes(input.read()?),
            mMaxPoints: u32::from_le_bytes(input.read()?),
            ..Default::default()
        };
        if flags & NAME != 0 {
            let name = input.bytes()?;
            if name.contains(&0) {
                return Err("invalid civilization name");
            }
            civ.mName = WideText::from_bytes(name);
        }
        for list in [&mut civ.mPurchasedUpgrades, &mut civ.mDeferredUpgrades] {
            let count = u32::from_le_bytes(input.read()?) as usize;
            if count > input.0.len() / 4 {
                return Err("invalid civilization upgrade count");
            }
            for _ in 0..count {
                list.push(u32::from_le_bytes(input.read()?));
            }
        }
        check_lists(&civ)?;
        if civ == EeGameCivFields::default() {
            return Err("redundant empty civilization");
        }
        records.push((id, civ));
    }
    if !input.0.is_empty() {
        return Err("trailing civilization bytes");
    }
    Ok(records)
}

pub(super) fn validate(bytes: &[u8]) -> Result<(), &'static str> {
    decode(bytes).map(|_| ())
}

pub(super) fn install(world: &mut World, bytes: &[u8]) -> Result<(), &'static str> {
    let records = decode(bytes)?;
    for (id, civ) in &records {
        world.player(*id).ok_or("missing civilization owner")?;
        check_catalog(world, civ)?;
    }
    for (id, civ) in records {
        world.player_mut(id).expect("checked civilization owner").civilization = civ;
    }
    Ok(())
}
