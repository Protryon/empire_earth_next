//! TEST ONLY: the area effects' records of the simulation capture (`ee/EEAECapture.h`; tools/sim_capture.py, every
//! profile; was `EEAECapture.cpp`'s bodies). It reads the world and writes nothing to it:
//!   AETP  every template as `Init` left it, once at the first tick: its index, its numbers, its graphic effects and
//!         media by table index (-1 none, -2 a media not in the table)
//!   AEFX  after each `EEAEManager::Tick`: the elapsed time; per unit (players 1.. in order, each player's units in
//!         order) that owns or is affected by an effect: its id, hit points, cloak flags, each own effect (kind, id,
//!         player, location, checksum, strength, radius, scale, immunity, the three modifiers of 1000, the morale
//!         count, its cover of its own unit) and each affecting effect (as its owner's id, its index in the owner's
//!         list, its kind); the unit count; the active list the same way; the running state's save bytes.
//! The physics session supplies the recording after the manager finishes its passes.

use ee_sim::app::capture::AreaTick;

use ee_sim::ids::{AreaEffectHandle, UnitHandle};
use ee_sim::tech::area_effect::{self as ae, kind_number, AreaModify};
use ee_sim::tech_consts::EEAreaEffectKind;
use ee_sim::world::WorldView;
use ee_sim::World;

fn tag(name: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*name)
}

/// A record's payload (little-endian, as `EESimCaptureRecord`'s).
#[derive(Default)]
pub(crate) struct Record(pub Vec<u8>);

impl Record {
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i64) {
        self.0.extend_from_slice(&(v as i32).to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
}

/// A media's index in `table` (-1 for none, -2 when the table does not hold it).
fn media_index(media: usize, mut table: impl Iterator<Item = usize>) -> i64 {
    match media {
        0 => -1,
        _ => table.position(|row| row == media).map_or(-2, |i| i as i64),
    }
}

/// An effect as its owner's id and its index in the owner's own list (the last match), and its kind.
fn reference(r: &mut Record, effect: AreaEffectHandle, world: &World) {
    let snapshot = world.area_effects.snapshot(effect);
    let owner = snapshot.fields.mUnit.map(|owner| world.units().get_by_handle(owner.raw() as u64).expect("live unit"));
    let index = owner.and_then(|owner| owner.complex.mAreaEffects.items.iter().rposition(|&own| own == effect));
    r.u32(owner.map_or(0xffff_ffff, |owner| owner.rts.mUnitID));
    r.i32(index.map_or(-1, |i| i as i64));
    r.i32(kind_number(snapshot.template.mKind).into());
}

/// An own effect's state.
fn own(r: &mut Record, effect: AreaEffectHandle, w: &World) {
    let records = &w.area_effects;
    let snapshot = records.snapshot(effect);
    let e = snapshot.fields;
    let cover = e.mUnit.and_then(|owner| UnitHandle::from_raw(owner.raw())).map_or(2, |owner| {
        records.coverage_in(w, effect, owner, Some((e.mPlayer, e.mLocation))).is_some_and(|check| check.covers_in(w))
            as u32
    });
    let tf = snapshot.template;
    r.i32(kind_number(tf.mKind).into());
    r.i32(tf.mID as i64);
    r.i32(e.mPlayer as i64);
    let (x, y) = (e.mLocation.x, e.mLocation.y);
    r.f32(x);
    r.f32(y);
    let unit_id =
        e.mUnit.and_then(|unit| w.units().get_by_handle(unit.raw() as u64)).map_or(0, |unit| unit.rts.mUnitID as i32);
    r.i32(ae::checksum(&e, e.mLocation, unit_id) as i64);
    let mut host = snapshot.modifier_owner(w);
    r.i32(ae::strength(&mut host, &e, &tf) as i64);
    r.f32(ae::radius(&mut host, &tf));
    r.f32(ae::scale(&mut host));
    r.u32(ee_sim::tech::area_effect::is_immunity(&e) as u32);
    for what in [AreaModify::Damage, AreaModify::Gather, AreaModify::Cloak] {
        let out = ae::modify(&mut host, &e, &tf, what, 1000);
        r.u32(out.is_some() as u32);
        r.i32(out.unwrap_or(-12345) as i64);
    }
    let morale = e.mKind == Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings);
    let (dirty, max, count): (bool, i32, i32) = if morale { (e.mDirty, e.mMax, e.mCount) } else { (false, 0, 0) };
    r.u32(morale as u32 | (dirty as u32) << 1);
    r.i32(max as i64);
    r.i32(count as i64);
    r.u32(cover);
}

/// AETP: every template.
fn templates(commit: &mut impl FnMut(u32, &[u8]), world: &World) {
    for (i, slot) in world.area_templates.iter().enumerate() {
        let slot = slot.as_ref().map(|template| world.shared.areas.capture_template(template));
        let mut r = Record::default();
        r.u32(i as u32);
        r.u32(u32::from(slot.is_some()));
        if let Some((f, indices, media)) = slot {
            for v in [kind_number(f.mKind), f.mID, f.mShape, f.mMode] {
                r.i32(v as i64);
            }
            r.f32(f.mRadius);
            for v in [f.mUnitSet, f.mMaxLevel, f.mLevel, f.mL44, f.mL48, f.mL4C] {
                r.i32(v as i64);
            }
            for v in [f.mRed, f.mGreen, f.mBlue, f.mAlpha, f.mF60] {
                r.f32(v);
            }
            r.u32(
                f.mB64 as u32
                    | (f.mB65 as u32) << 1
                    | (f.mB66 as u32) << 2
                    | (f.mB67 as u32) << 3
                    | (f.mB68 as u32) << 4,
            );
            for v in [f.mColorRed, f.mColorGreen, f.mColorBlue, f.mColorAlpha] {
                r.f32(v);
            }
            for index in indices {
                r.i32(i64::from(index));
            }
            let table = (0..crate::preload_media::media_count()).map(crate::preload_media::media_get);
            r.i32(media_index(media, table));
        }
        commit(tag(b"AETP"), &r.0);
    }
}

/// AEFX after a tick of `elapsed` (the templates' records first, once).
/// `commit` writes a record (tag, payload).
pub(crate) fn tick(elapsed: f32, mode: AreaTick, commit: &mut impl FnMut(u32, &[u8]), world: &World) {
    match mode {
        AreaTick::Inactive => return,
        AreaTick::WithTemplates => templates(commit, world),
        AreaTick::EffectsOnly => {}
    }
    let mut r = Record::default();
    r.f32(elapsed);
    let mut units = 0u32;
    let view = WorldView::from_world(world);
    let players = view.iter().flat_map(|view| (1..view.num_players() as usize).filter_map(|p| view.player(p)));
    for unit in players.flat_map(|player| player.units_in(world)) {
        let Some(u) = unit.complex_unit() else { continue };
        let complex = u.complex_fields();
        let (own_list, affecting) = (&complex.mAreaEffects.items, &complex.mAffectingAreaEffects.items);
        if own_list.is_empty() && affecting.is_empty() {
            continue;
        }
        units += 1;
        r.u32(u.id());
        r.i32(i64::from(u.hit_points() as i32));
        r.u32(complex.mIsCloakable as u32 | (complex.mIsCloaked as u32) << 1);
        r.u32(own_list.len() as u32);
        for &effect in own_list {
            own(&mut r, effect, world);
        }
        r.u32(affecting.len() as u32);
        for &effect in affecting {
            reference(&mut r, effect, world);
        }
    }
    r.u32(units);
    // Capture and save share the same active list, including duplicates and
    // the last matching index in each owner's generated list.
    let state = world.shared.areas.running(world);
    r.u32(state.active.len() as u32);
    for (&handle, saved) in world.active_area_effects.items().iter().zip(&state.active) {
        r.u32(saved.mOwner);
        r.i32(i64::from(saved.mIndex));
        r.i32(kind_number(world.area_effects.affecting_template(handle).0).into());
    }
    let mut file = ee_base::fs::field_io::FileFieldIo(ee_base::fs::MemoryBuffer::new(256, true, 1));
    state.save_to(&mut file);
    let bytes = file.0.contents();
    r.u32(bytes.len() as u32);
    r.0.extend_from_slice(bytes);
    commit(tag(b"AEFX"), &r.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::area_effect_store::fixture;
    use ee_sim::ids::AreaOwnerHandle;
    use ee_sim::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields};

    type Records = Vec<(u32, Vec<u8>)>;

    fn recorded(elapsed: f32, mode: AreaTick, world: &World) -> Records {
        let mut records = Vec::new();
        tick(elapsed, mode, &mut |tag, bytes| records.push((tag, bytes.to_vec())), world);
        records
    }

    fn bytes(words: impl IntoIterator<Item = u32>) -> Vec<u8> {
        words.into_iter().flat_map(u32::to_le_bytes).collect()
    }

    #[test]
    fn off_it_records_nothing() {
        assert!(recorded(2000.0, AreaTick::Inactive, &World::new()).is_empty());
    }

    #[test]
    fn templates_come_before_the_first_effect_frame() {
        let mut world = World::new();
        world.area_templates.push(None);
        let mut records = recorded(1.0, AreaTick::WithTemplates, &world);
        records.extend(recorded(1.0, AreaTick::EffectsOnly, &world));
        assert_eq!(records.len(), 3);
        assert_eq!(records[0], (tag(b"AETP"), vec![0; 8]));
        assert_eq!(records[1].0, tag(b"AEFX"));
        assert_eq!(records[1], records[2]);
    }

    #[test]
    fn active_capture_and_save_use_the_same_duplicate_references() {
        let mut w = World::new();
        let template = fixture::template(
            &w,
            EeAreaEffectTemplateFields {
                mKind: Some(EEAreaEffectKind::kAreaEffectCalamityImmunity),
                ..Default::default()
            },
        );
        let mut u = Box::new(ee_sim::world::Unit::new(true));
        u.rts.mUnitID = 77;
        let (key, unit) = w.units_mut().insert(u, false);
        let fields = EeAreaEffectFields { mUnit: AreaOwnerHandle::from_u64(unit), ..Default::default() };
        let handle = fixture::effect(&mut w, template, fields);
        w.units_mut().get_mut(key).unwrap().complex.mAreaEffects.items.extend([handle, handle]);
        w.active_area_effects.items.extend([handle, handle]);
        let expected = bytes([1f32.to_bits(), 0, 2, 77, 1, 3, 77, 1, 3, 24, 0, 2, 77, 1, 77, 1]);
        assert_eq!(recorded(1., AreaTick::EffectsOnly, &w), [(tag(b"AEFX"), expected)]);
    }

    #[test]
    fn the_indexes_of_media() {
        let table = || [10, 11].into_iter();
        assert_eq!([0, 11, 12].map(|media| media_index(media, table())), [-1, 1, -2]);
    }

    #[test]
    fn an_empty_world_records_its_counts_and_the_save() {
        let want = bytes([2000.0f32.to_bits(), 0, 0, 8, 0, 0]);
        assert_eq!(recorded(2000.0, AreaTick::EffectsOnly, &World::new()), [(tag(b"AEFX"), want)]);
    }

    /// Two units of a player: the one without effects is passed over, the other is recorded with its own effect and
    /// the one that affects it, which names its owner by id and place in the owner's list.
    #[test]
    fn a_unit_without_effects_is_skipped_and_a_reference_names_its_owner() {
        let mut w = World::new();
        let units = [30, 77].map(|id| {
            let mut unit = Box::new(ee_sim::world::Unit::new(true));
            unit.rts.mUnitID = id;
            unit.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mHitPoints = 9;
            unit.complex.mIsCloaked = true;
            w.units_mut().insert(unit, false)
        });
        let template = fixture::template(
            &w,
            EeAreaEffectTemplateFields {
                mKind: Some(EEAreaEffectKind::kAreaEffectCalamityImmunity),
                ..Default::default()
            },
        );
        let owned = EeAreaEffectFields { mUnit: AreaOwnerHandle::from_u64(units[1].1), ..Default::default() };
        let effect = fixture::effect(&mut w, template, owned);
        for (key, _) in units {
            w.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        }
        w.units_mut().get_mut(units[0].0).unwrap().rts.mNext = Some(units[1].0);
        let complex = &mut w.units_mut().get_mut(units[1].0).unwrap().complex;
        complex.mAreaEffects.items.extend([effect, effect]);
        complex.mAffectingAreaEffects.items.push(effect);
        let mut player = Box::new(ee_sim::world::Player::new());
        player.objects.mFirstUnit = ee_sim::ids::UnitHandle::from_raw(units[0].1 as usize);
        w.rts_record.mPlayers[1] = Some(w.name_player(&mut player));
        w.rts_record.mNumPlayers = 2;
        w.set_player(ee_sim::ids::PlayerId::new(1).unwrap(), player);
        // the capture walks the players that the running game has published
        let rts = ee_sim::records::EeRtsWorldFields {
            mNumPlayers: w.rts_record.mNumPlayers,
            mPlayers: w.rts_record.mPlayers,
            ..Default::default()
        };
        let records = ee_sim::world::view::PublishedWorld::standalone(
            rts,
            Default::default(),
            Default::default(),
            Default::default(),
        );
        let _session = ee_sim::world::game_hooks::GameSession::publish(&mut w, records);

        let mut state = Record::default();
        own(&mut state, effect, &w);
        let mut want = bytes([1f32.to_bits(), 77, 9, 2, 2]);
        want.extend([&state.0[..], &state.0[..]].concat());
        want.extend(bytes([1, 77, 1, 3, 1]));
        let [(kind, frame)] = &recorded(1., AreaTick::EffectsOnly, &w)[..] else { panic!("one record") };
        assert_eq!(*kind, tag(b"AEFX"));
        assert_eq!(frame[..want.len()], want);
    }

    #[test]
    fn ownerless_morale_captures_template_strength_and_unscaled_radius() {
        let mut w = World::new();
        let template = fixture::template(
            &w,
            EeAreaEffectTemplateFields {
                mKind: Some(EEAreaEffectKind::kAreaEffectMorale),
                mRadius: 2.,
                mLevel: 3,
                ..Default::default()
            },
        );
        let effect = fixture::effect(&mut w, template, ae::init(EEAreaEffectKind::kAreaEffectMorale, 4, 0));
        let mut record = Record::default();
        own(&mut record, effect, &w);
        let (words, trailing) = record.0.as_chunks::<4>();
        assert!(trailing.is_empty());
        let words: Vec<_> = words.iter().copied().map(u32::from_le_bytes).collect();
        assert_eq!(&words[6..9], &[3, 2f32.to_bits(), 1f32.to_bits()]);
        assert_eq!(words.last(), Some(&2));
    }
}
