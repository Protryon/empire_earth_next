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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tech::civ::make_upgrade, world::Player};
    use ee_data::generated::rules_gen::CivAttribute;

    fn seat(world: &mut World, raw: u8) -> PlayerId {
        let id = PlayerId::new(raw).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = u32::from(raw);
        world.set_player(id, player);
        id
    }

    fn definitions(world: &mut World) {
        world.tech_mut().civ_mut().add_category(&Default::default());
        let attributes = &mut std::sync::Arc::make_mut(&mut world.data).rules.civ_builder.attributes;
        for level in [2, 21] {
            attributes.push(CivAttribute { level, ..Default::default() });
        }
    }

    #[test]
    fn sparse_civilizations_restore_without_charging_or_replaying() {
        let mut source = World::new();
        let gaia = seat(&mut source, 0);
        let last = seat(&mut source, 16);
        assert!(capture(&source).unwrap().is_empty());
        definitions(&mut source);
        source.player_mut(gaia).unwrap().civilization.mName = WideText::new();
        let civ = &mut source.player_mut(last).unwrap().civilization;
        civ.mName = WideText::from_bytes("México".as_bytes());
        civ.mMaxPoints = 100;
        civ.mAvailablePoints = u32::MAX;
        civ.mUnchanged = true;
        civ.mNoPointsAdded = true;
        for level in [21, 2, 21] {
            civ.mPurchasedUpgrades.push(make_upgrade(0, level));
        }
        civ.mDeferredUpgrades.push(make_upgrade(0, 21));
        let bytes = capture(&source).unwrap();
        validate(&bytes).unwrap();
        let mut dest = World::new();
        seat(&mut dest, 0);
        assert_eq!(install(&mut dest, &bytes), Err("missing civilization owner"));
        seat(&mut dest, 16);
        assert_eq!(install(&mut dest, &bytes), Err("unknown civilization upgrade"));
        assert!(dest.player(gaia).unwrap().civilization.mName.is_null());
        definitions(&mut dest);
        dest.player_mut(last).unwrap().fields.mPopulationLimitBonus = 17;
        for _ in 0..2 {
            install(&mut dest, &bytes).unwrap();
            for id in [gaia, last] {
                assert_eq!(dest.player(id).unwrap().civilization, source.player(id).unwrap().civilization);
            }
            assert_eq!(dest.player(last).unwrap().fields.mPopulationLimitBonus, 17);
            assert!(!dest.has_outputs());
            assert_eq!(capture(&dest).unwrap(), bytes);
        }
    }

    #[test]
    fn damaged_civilizations_fail_before_installation() {
        let mut world = World::new();
        let id = seat(&mut world, 3);
        definitions(&mut world);
        let civ = &mut world.player_mut(id).unwrap().civilization;
        civ.mName = WideText::from_bytes(b"A");
        civ.mDeferredUpgrades.push(make_upgrade(0, 21));
        let bytes = capture(&world).unwrap();
        validate(&[]).unwrap();
        for len in 1..bytes.len() {
            assert!(validate(&bytes[..len]).is_err());
        }
        let mut invalid = bytes.clone();
        invalid.push(0);
        assert!(validate(&invalid).is_err());
        let mut invalid = bytes.clone();
        invalid[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(validate(&invalid).is_err());
        let mut invalid = bytes.clone();
        invalid[9] |= 0x80;
        assert!(validate(&invalid).is_err());
        let end = bytes.len();
        for (offset, value) in [(end - 8, u32::MAX), (end - 4, make_upgrade(0, 2))] {
            let mut invalid = bytes.clone();
            invalid[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(install(&mut world, &invalid).is_err());
        }
        assert_eq!(capture(&world).unwrap(), bytes);
        world.player_mut(id).unwrap().civilization.mDeferredUpgrades.mCount = 0;
        assert!(capture(&world).is_err());
    }
}
