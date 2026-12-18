//! Research is already reflected in the seat, class upgrades and live units.
//! Restore the current decisions directly. The native load lists in mSaved
//! are instructions to replay effects and do not belong to this checkpoint.
//! Buttons, media ownership, player links and definitions stay local.

use crate::{
    ids::{PlayerId, TechNodeId, TechTreeId},
    tech::{nodes::EeTechNodeFields, tree::PREREQUISITE_ALL},
    units::save_prim::NativeFields,
    World,
};
use std::collections::BTreeSet;

const MISMATCH: &str = "research catalog mismatch";

struct Catalog {
    seat: PlayerId,
    tree: TechTreeId,
    nodes: Vec<TechNodeId>,
}

// Each epoch precedes its nodes in increasing technology ID order. Check
// the live lookup as well as the lists: production resolves through it.
fn catalog(world: &World) -> Result<Vec<Catalog>, &'static str> {
    let store = world.tech();
    let mut result = Vec::new();
    let mut trees = BTreeSet::new();
    for (seat, player) in world.players() {
        let Some(tree) = player.objects.mTechnologies else { continue };
        let fields = store.tree(tree).ok_or(MISMATCH)?;
        if Some(tree) == store.existing_global_tree() || !trees.insert(tree) {
            return Err("shared player research tree");
        }
        let matches_seat = if fields.mPlayer.is_null() {
            fields.mPlayerIndex == i32::from(seat.raw())
        } else {
            fields.mPlayer.raw() as u64 == player.as_handle()
        };
        if !matches_seat {
            return Err("research owner mismatch");
        }
        if fields.epochs().len() != store.epoch_count() as usize || !(1..=1000).contains(&store.epoch_count()) {
            return Err(MISMATCH);
        }
        let mut nodes = Vec::new();
        for (index, &epoch) in fields.epochs().iter().enumerate() {
            let children = &store.lists(epoch).ok_or(MISMATCH)?.nodes;
            let rows = std::iter::once((index as i32, epoch)).chain(children.iter().map(|(&id, &node)| (id, node)));
            for (id, key) in rows {
                let row = store.node(key).ok_or(MISMATCH)?;
                if row.fields.mTree != Some(tree)
                    || row.is_epoch() != (key == epoch)
                    || (!row.is_epoch() && (row.fields.mRequiredSOL != 0 || row.fields.mCurrentSOL != 0))
                    || store.node_data(key).ok_or(MISMATCH)?.fields.mID != id
                    || store.epoch_of(id) != index as i32
                    || store.tree_get(tree, id) != Some(key)
                {
                    return Err(MISMATCH);
                }
                nodes.push(key);
            }
        }
        result.push(Catalog { seat, tree, nodes });
    }
    Ok(result)
}

struct Node {
    id: i32,
    required: i32,
    current: i32,
    delay: i32,
    flags: u8,
    prerequisites: u8,
}

impl Node {
    fn install(&self, fields: &mut EeTechNodeFields) {
        fields.mIsResearched = self.flags & 1 != 0;
        fields.mIsObsolete = self.flags & 2 != 0;
        fields.mIsAvailable = self.flags & 4 != 0;
        fields.mIsAllowed = self.flags & 8 != 0;
        fields.mScenEditorObsoleted = self.flags & 16 != 0;
        fields.mIsCountingSOL = self.flags & 32 != 0;
        fields.mPrerequisiteFlags = self.prerequisites;
        fields.mCurrentSOL = self.current;
        fields.mResearchDelay = self.delay;
    }
}

struct Progress {
    seat: PlayerId,
    current: i32,
    start: i32,
    end: i32,
    before_wonders: i32,
    name: i32,
    loaded: bool,
    nodes: Vec<Node>,
}

/// The seat count makes a truncation between two seats detectable. Each
/// epoch has an explicit child count, so moving a node to a different
/// epoch cannot silently retain the same serialised technology sequence.
pub(super) fn capture(world: &World) -> Result<Vec<u8>, &'static str> {
    let seats = catalog(world)?;
    if seats.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = vec![seats.len() as u8];
    let store = world.tech();
    for seat in seats {
        let tree = store.tree_fields(seat.tree);
        out.push(seat.seat.raw());
        for word in [tree.mCurrentEpoch, tree.mStartEpoch, tree.mEndEpoch, tree.mEpochsBeforeWonders, tree.mEpochNameID]
        {
            out.extend(word.to_le_bytes());
        }
        out.push(tree.mIsLoaded.into());
        out.extend(store.epoch_count().to_le_bytes());
        for key in seat.nodes {
            let f = store.fields(key);
            if let Some(lists) = store.lists(key) {
                out.extend((lists.nodes.len() as u32).to_le_bytes());
                out.extend(f.mRequiredSOL.to_le_bytes());
                out.extend(f.mCurrentSOL.to_le_bytes());
            } else {
                out.extend(store.node_data(key).ok_or(MISMATCH)?.fields.mID.to_le_bytes());
            }
            out.extend(f.mResearchDelay.to_le_bytes());
            out.push(
                u8::from(f.mIsResearched)
                    | u8::from(f.mIsObsolete) << 1
                    | u8::from(f.mIsAvailable) << 2
                    | u8::from(f.mIsAllowed) << 3
                    | u8::from(f.mScenEditorObsoleted) << 4
                    | u8::from(f.mIsCountingSOL) << 5,
            );
            out.push(f.mPrerequisiteFlags);
        }
    }
    validate(&out)?;
    Ok(out)
}

fn decode(bytes: &[u8]) -> Result<Vec<Progress>, &'static str> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let mut input = NativeFields(bytes);
    let [count] = input.take().ok_or("missing research seats")?;
    if count == 0 || usize::from(count) > PlayerId::MAX_SLOTS {
        return Err("invalid research seat count");
    }
    let mut seats = Vec::new();
    let mut last = None;
    for _ in 0..count {
        let [slot] = input.take().ok_or("missing research seat")?;
        let seat = PlayerId::new(slot).ok_or("invalid research seat")?;
        if Some(seat) <= last {
            return Err("unordered research seats");
        }
        last = Some(seat);
        let current = input.number()? as i32;
        let start = input.number()? as i32;
        let end = input.number()? as i32;
        let before_wonders = input.number()? as i32;
        let name = input.number()? as i32;
        let loaded = input.flag()?;
        let epochs = input.number()? as i32;
        if !(1..=1000).contains(&epochs) || start < 0 || current < start || current > end || end >= epochs {
            return Err("invalid research epoch range");
        }
        let mut nodes = Vec::new();
        let mut seen = BTreeSet::new();
        for epoch in 0..epochs {
            let children = input.number()?;
            let mut last_id = 999;
            for index in 0..=children {
                let (id, required, current) = if index == 0 {
                    (epoch, input.number()? as i32, input.number()? as i32)
                } else {
                    let id = input.number()? as i32;
                    if id <= last_id || !seen.insert(id) {
                        return Err("invalid research technology order");
                    }
                    last_id = id;
                    (id, 0, 0)
                };
                let delay = input.number()? as i32;
                let [flags, prerequisites] = input.take().ok_or("missing research flags")?;
                if flags & !0x3f != 0 || prerequisites & !PREREQUISITE_ALL != 0 || (index != 0 && flags & 32 != 0) {
                    return Err("invalid research flags");
                }
                nodes.push(Node { id, required, current, delay, flags, prerequisites });
            }
        }
        seats.push(Progress { seat, current, start, end, before_wonders, name, loaded, nodes });
    }
    if !input.0.is_empty() {
        return Err("trailing research data");
    }
    Ok(seats)
}

pub(super) fn validate(bytes: &[u8]) -> Result<(), &'static str> {
    decode(bytes).map(|_| ())
}

pub(super) fn install(world: &mut World, bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.is_empty() {
        return Ok(());
    }
    let saved = decode(bytes)?;
    let seats = catalog(world)?;
    if saved.len() != seats.len() {
        return Err(MISMATCH);
    }
    // Verify every destination before modifying even the first seat.
    for (progress, seat) in saved.iter().zip(&seats) {
        if progress.seat != seat.seat || progress.nodes.len() != seat.nodes.len() {
            return Err(MISMATCH);
        }
        for (state, &key) in progress.nodes.iter().zip(&seat.nodes) {
            if world.tech().node_data(key).ok_or(MISMATCH)?.fields.mID != state.id
                || world.tech().fields(key).mRequiredSOL != state.required
            {
                return Err(MISMATCH);
            }
        }
    }
    let store = world.tech_mut();
    for (progress, seat) in saved.into_iter().zip(seats) {
        let tree = store.tree_fields_mut(seat.tree);
        tree.mCurrentEpoch = progress.current;
        tree.mStartEpoch = progress.start;
        tree.mEndEpoch = progress.end;
        tree.mEpochsBeforeWonders = progress.before_wonders;
        tree.mEpochNameID = progress.name;
        tree.mIsLoaded = progress.loaded;
        tree.mSaved = None;
        for (state, key) in progress.nodes.into_iter().zip(seat.nodes) {
            state.install(store.fields_mut(key));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(world: &mut World, slot: u8) -> (TechTreeId, TechNodeId, TechNodeId) {
        let store = world.tech_mut();
        let tree = store.new_tree();
        let first = store.prepare_epoch(tree, 0);
        let second = store.prepare_epoch(tree, 1);
        store.node_data_mut(second).unwrap().fields.mID = 1;
        store.fields_mut(second).mEpoch = 1;
        store.fields_mut(second).mRequiredSOL = 5;
        let node = store.prepare_node(first);
        store.node_data_mut(node).unwrap().fields.mID = 1130;
        store.index_database_node(first, 0, node);
        store.finish_database(tree, 2);
        store.tree_fields_mut(tree).mPlayerIndex = slot.into();
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mTechnologies = Some(tree);
        world.set_player(PlayerId::new(slot).unwrap(), player);
        (tree, second, node)
    }

    #[test]
    fn research_binds_new_handles_without_replaying_research_or_reseeding() {
        let mut source = World::new();
        let (tree, age, tech) = player(&mut source, 1);
        player(&mut source, 3);
        let t = source.tech_mut().tree_fields_mut(tree);
        t.mCurrentEpoch = 1;
        t.mEpochsBeforeWonders = 2;
        t.mIsLoaded = true;
        t.mSaved.get_or_insert_with(Box::default).obsolete.push(1130);
        let f = source.tech_mut().fields_mut(age);
        f.mIsCountingSOL = true;
        f.mCurrentSOL = 8;
        f.mIsResearched = true;
        let f = source.tech_mut().fields_mut(tech);
        f.mIsAllowed = false;
        f.mIsAvailable = true;
        f.mScenEditorObsoleted = true;
        f.mPrerequisiteFlags = 0x13;
        f.mResearchDelay = 7;
        let bytes = capture(&source).unwrap();

        let mut dest = World::new();
        let (_, other, _) = player(&mut dest, 3);
        let (local, second, node) = player(&mut dest, 1);
        assert_ne!(tech, node);
        dest.tech_mut().fields_mut(node).mIsUnitMediaLoaded = true;
        let data = dest.tech().fields(node).mData;
        dest.restore_gameplay_seed(721);
        install(&mut dest, &bytes).unwrap();
        assert_eq!(dest.gameplay_seed(), 721);
        assert!(!dest.has_outputs());
        let t = dest.tech().tree_fields(local);
        assert!(t.mSaved.is_none() && t.mIsLoaded);
        assert_eq!((t.mCurrentEpoch, t.mEpochsBeforeWonders), (1, 2));
        let fields = dest.tech().fields(second);
        assert!(fields.mIsResearched && fields.mIsCountingSOL);
        assert_eq!(fields.mCurrentSOL, 8);
        assert_eq!(dest.tech().fields(other).mCurrentSOL, 0);
        let fields = dest.tech().fields(node);
        assert_eq!((fields.mData, fields.mTree), (data, Some(local)));
        assert!(fields.mIsAvailable && !fields.mIsAllowed && !fields.mIsObsolete && fields.mScenEditorObsoleted);
        assert!(fields.mIsUnitMediaLoaded);
        assert_eq!((fields.mPrerequisiteFlags, fields.mResearchDelay), (0x13, 7));
        assert_eq!(capture(&dest).unwrap(), bytes);
    }

    #[test]
    fn research_refuses_late_mismatches_before_installing_any_seat() {
        let mut source = World::new();
        assert!(capture(&source).unwrap().is_empty());
        let (_, first, _) = player(&mut source, 0);
        player(&mut source, 1);
        source.tech_mut().fields_mut(first).mCurrentSOL = 3;
        let mut bytes = capture(&source).unwrap();
        let mut dest = World::new();
        let (_, early, _) = player(&mut dest, 0);
        assert!(install(&mut dest, &bytes).is_err());
        let (_, late, tech) = player(&mut dest, 1);
        dest.tech_mut().fields_mut(late).mRequiredSOL += 1;
        assert!(install(&mut dest, &bytes).is_err());
        assert_eq!(dest.tech().fields(early).mCurrentSOL, 0);
        dest.tech_mut().fields_mut(late).mRequiredSOL -= 1;
        dest.tech_mut().node_data_mut(tech).unwrap().fields.mID = 1131;
        assert!(install(&mut dest, &bytes).is_err());
        assert_eq!(dest.tech().fields(early).mCurrentSOL, 0);
        assert!(validate(&[]).is_ok());
        for end in 1..bytes.len() {
            assert!(validate(&bytes[..end]).is_err());
        }
        bytes.push(0);
        assert!(validate(&bytes).is_err());
        bytes.pop();
        *bytes.last_mut().unwrap() = 0x80;
        assert!(validate(&bytes).is_err());
    }
}
