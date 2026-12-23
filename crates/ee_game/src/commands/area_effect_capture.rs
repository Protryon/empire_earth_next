//! TEST ONLY: the area effects' records of the simulation capture (`ee/EEAECapture.h`; tools/sim_capture.py, every
//! profile; was `EEAECapture.cpp`'s bodies, UI lane round 12) in Rust over the one-statement shims of that unit. It
//! reads the world and writes nothing to it:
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
use ee_sim::tech::area_effect::{self as ae, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS};

use crate::ui_host::game_cpp::AreaCpp;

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

/// A media's table index (-1 for none, -2 when the table does not hold it).
fn media_index<C: AreaCpp + ?Sized>(c: &mut C, media: usize) -> i64 {
    if media == 0 {
        return -1;
    }
    let mut i = 0;
    while i < c.aec_media_count() {
        if c.aec_media_at(i) == media {
            return i as i64;
        }
        i += 1;
    }
    -2
}

fn listed(effect: usize) -> AreaEffectHandle {
    AreaEffectHandle::from_raw(effect).expect("an effect in a unit's list")
}

/// An effect as its owner's id and its index in the owner's own list (the last match), and its kind.
fn reference<C: AreaCpp + ?Sized>(
    _world: &crate::sim_world::WorldCell,
    c: &mut C,
    r: &mut Record,
    effect: AreaEffectHandle,
    sim_world: &ee_sim::World,
) {
    let snapshot = {
        let w = sim_world;
        w.area_effects.snapshot(effect)
    };
    let owner = ee_sim::ids::AreaOwnerHandle::opt_raw(snapshot.fields.mUnit);
    let mut index: i64 = -1;
    if owner != 0 {
        let mut i = 0;
        while i < c.aes_own_count(owner, sim_world) {
            if c.aes_own_at(owner, i, sim_world) == effect.raw() {
                index = i as i64;
            }
            i += 1;
        }
    }
    r.u32(if owner != 0 { c.aes_unit_id(owner, sim_world) as u32 } else { 0xffff_ffff });
    r.i32(index);
    r.i32(snapshot.template.mKind as i64);
}

/// An own effect's state.
fn own(_world: &crate::sim_world::WorldCell, r: &mut Record, effect: AreaEffectHandle, sim_world: &ee_sim::World) {
    ({
        let w = sim_world;
        let records = &w.area_effects;
        let snapshot = records.snapshot(effect);
        let e = snapshot.fields;
        let cover = e.mUnit.and_then(|owner| UnitHandle::from_raw(owner.raw())).map_or(2, |owner| {
            records
                .coverage_in(w, effect, owner, Some((e.mPlayer, e.mLocation)))
                .is_some_and(|check| check.covers_in(w)) as u32
        });
        let tf = snapshot.template;
        r.i32(tf.mKind as i64);
        r.i32(tf.mID as i64);
        r.i32(e.mPlayer as i64);
        let (x, y) = (e.mLocation.x, e.mLocation.y);
        r.f32(x);
        r.f32(y);
        let unit_id = e
            .mUnit
            .and_then(|unit| w.units().get_by_handle(unit.raw() as u64))
            .map_or(0, |unit| unit.rts.mUnitID as i32);
        r.i32(ae::checksum(&e, e.mLocation, unit_id) as i64);
        let mut host = snapshot.modifier_owner(w);
        r.i32(ae::strength(&mut host, &e, &tf) as i64);
        r.f32(ae::radius(&mut host, &tf));
        r.f32(ae::scale(&mut host));
        r.u32(ee_sim::tech::area_effect::is_immunity(&e) as u32);
        for kind in 1..=3 {
            let out = ae::modify(&mut host, &e, &tf, kind, 1000);
            r.u32(out.is_some() as u32);
            r.i32(out.unwrap_or(-12345) as i64);
        }
        let morale = e.mKind == EE_AREA_EFFECT_MORALE_FROM_BUILDINGS;
        let (dirty, max, count): (bool, i32, i32) = if morale { (e.mDirty, e.mMax, e.mCount) } else { (false, 0, 0) };
        r.u32(morale as u32 | (dirty as u32) << 1);
        r.i32(max as i64);
        r.i32(count as i64);
        r.u32(cover);
    });
}

/// AETP: every template.
fn templates<C: AreaCpp + ?Sized>(
    _world: &crate::sim_world::WorldCell,
    c: &mut C,
    commit: &mut impl FnMut(u32, &[u8]),
    sim_world: &ee_sim::World,
) {
    let slots = {
        let w = sim_world;
        w.area_templates
            .iter()
            .map(|slot| slot.as_ref().map(|template| w.shared.areas.capture_template(template)))
            .collect::<Vec<_>>()
    };
    for (i, slot) in slots.into_iter().enumerate() {
        let mut r = Record::default();
        r.u32(i as u32);
        r.u32(u32::from(slot.is_some()));
        if let Some((f, indices, media)) = slot {
            for v in [f.mKind, f.mID, f.mShape, f.mMode] {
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
            r.i32(media_index(c, media));
        }
        commit(tag(b"AETP"), &r.0);
    }
}

/// AEFX after a tick of `elapsed` (the templates' records first, once).
/// `commit` writes a record (tag, payload).
pub(crate) fn tick<C: AreaCpp + ?Sized>(
    world: &crate::sim_world::WorldCell,
    c: &mut C,
    elapsed: f32,
    mode: AreaTick,
    commit: &mut impl FnMut(u32, &[u8]),
    sim_world: &ee_sim::World,
) {
    match mode {
        AreaTick::Inactive => return,
        AreaTick::WithTemplates => templates(world, c, commit, sim_world),
        AreaTick::EffectsOnly => {}
    }
    let mut r = Record::default();
    r.f32(elapsed);
    let mut units = 0u32;
    for p in 1..c.cbh_num_players(sim_world) {
        let mut unit = c.civh_first_unit(p as i32, sim_world);
        while unit != 0 {
            let u = c.aes_unit_complex(unit, sim_world);
            if u != 0 && (c.aes_own_count(u, sim_world) != 0 || c.aes_affecting_count(u, sim_world) != 0) {
                units += 1;
                r.u32(c.aes_unit_id(u, sim_world) as u32);
                r.i32(c.aeh_hit_points(u, sim_world) as i64);
                r.u32(c.aec_cloakable(u, sim_world) as u32 | (c.aec_cloaked(u, sim_world) as u32) << 1);
                let n = c.aes_own_count(u, sim_world);
                r.u32(n as u32);
                for i in 0..n {
                    let effect = listed(c.aes_own_at(u, i, sim_world));
                    own(world, &mut r, effect, sim_world);
                }
                let n = c.aes_affecting_count(u, sim_world);
                r.u32(n as u32);
                for i in 0..n {
                    let effect = listed(c.aes_affecting_at(u, i, sim_world));
                    reference(world, c, &mut r, effect, sim_world);
                }
            }
            unit = c.aec_next_unit(unit, sim_world);
        }
    }
    r.u32(units);
    // Capture and save share the same active list, including duplicates and
    // the last matching index in each owner's generated list.
    let state = {
        let world = sim_world;
        let state = world.shared.areas.running(world);
        r.u32(state.active.len() as u32);
        for (&handle, saved) in world.active_area_effects.items().iter().zip(&state.active) {
            r.u32(saved.mOwner);
            r.i32(i64::from(saved.mIndex));
            r.i32(i64::from(world.area_effects.affecting_template(handle).0));
        }
        state
    };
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
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn off_it_records_nothing() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        tick(
            &crate::sim_world::WorldCell::isolated(),
            &mut fake,
            2000.0,
            AreaTick::Inactive,
            &mut |_, _: &[u8]| panic!("no record"),
            sim_world,
        );
        assert_eq!(fake.calls(), "");
    }

    #[test]
    fn templates_come_before_the_first_effect_frame() {
        let mut fake = Fake::default();
        let world = crate::sim_world::WorldCell::isolated();
        world.update(std::panic::Location::caller(), |w| w.area_templates.push(None));
        let mut records = Vec::new();
        for mode in [AreaTick::WithTemplates, AreaTick::EffectsOnly] {
            (&world as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| {
                tick(&world, &mut fake, 1.0, mode, &mut |tag, p| records.push((tag, p.to_vec())), sim_world)
            });
        }
        assert_eq!(records.len(), 3);
        assert_eq!(records[0], (tag(b"AETP"), vec![0; 8]));
        assert_eq!(records[1].0, tag(b"AEFX"));
        assert_eq!(records[1], records[2]);
    }

    #[test]
    fn active_capture_and_save_use_the_same_duplicate_references() {
        use crate::commands::area_effect_store::fixture;
        use ee_sim::ids::AreaOwnerHandle;
        use ee_sim::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields};
        let world = crate::sim_world::WorldCell::isolated();
        world.update(std::panic::Location::caller(), |w| {
            let template = fixture::template(w, EeAreaEffectTemplateFields { mKind: 3, ..Default::default() });
            let mut u = Box::new(ee_sim::world::Unit::new(true));
            u.rts.mUnitID = 77;
            let (key, unit) = w.units_mut().insert(u, false);
            let handle = fixture::effect(
                w,
                template,
                EeAreaEffectFields { mUnit: AreaOwnerHandle::from_u64(unit), ..Default::default() },
            );
            w.units_mut().get_mut(key).unwrap().complex.mAreaEffects.items.extend([handle, handle]);
            w.active_area_effects.items.extend([handle, handle]);
        });
        let mut fake = Fake::default();
        let mut frames = Vec::new();
        (&world as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| {
            tick(
                &world,
                &mut fake,
                1.,
                AreaTick::EffectsOnly,
                &mut |tag, bytes| frames.push((tag, bytes.to_vec())),
                sim_world,
            )
        });
        let words = [1f32.to_bits(), 0, 2, 77, 1, 3, 77, 1, 3, 24, 0, 2, 77, 1, 77, 1];
        let expected: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        assert_eq!(frames, [(tag(b"AEFX"), expected)]);
    }

    #[test]
    fn the_indexes_of_media() {
        let mut fake = Fake::default();
        fake.answer("aec_media_count", &[2, 2, 2, 2, 2, 2]);
        fake.answer("aec_media_at", &[10, 11, 10, 11]);
        assert_eq!(media_index(&mut fake, 0), -1);
        assert_eq!(media_index(&mut fake, 11), 1);
        assert_eq!(media_index(&mut fake, 12), -2);
    }

    #[test]
    fn an_empty_world_records_its_counts_and_the_save() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("cbh_num_players", &[2, 0]).answer("civh_first_unit", &[0]);
        let mut records = Vec::new();
        tick(
            &crate::sim_world::WorldCell::isolated(),
            &mut fake,
            2000.0,
            AreaTick::EffectsOnly,
            &mut |t, p: &[u8]| records.push((t, p.to_vec())),
            sim_world,
        );
        assert_eq!(fake.calls(), "cbh_num_players()\ncivh_first_unit(1)");
        let mut want = 2000.0f32.to_le_bytes().to_vec();
        want.extend_from_slice(&[0; 8]);
        want.extend_from_slice(&8u32.to_le_bytes());
        want.extend_from_slice(&[0; 8]);
        assert_eq!(records, [(tag(b"AEFX"), want)]);
    }

    #[test]
    fn a_unit_without_effects_is_skipped_and_a_reference_names_its_owner() {
        let mut fake = Fake::default();
        let world = crate::sim_world::WorldCell::isolated();
        use crate::commands::area_effect_store::fixture;
        fake.answer("aes_own_count", &[2, 2, 2]);
        let effect = world.update(std::panic::Location::caller(), |w| {
            let t = fixture::template(w, ae::EeAreaEffectTemplateFields { mKind: 3, ..Default::default() });
            fixture::effect(
                w,
                t,
                ae::EeAreaEffectFields { mUnit: ee_sim::ids::AreaOwnerHandle::from_raw(30), ..Default::default() },
            )
        });
        fake.answer("aes_unit_id", &[77]).answer("aes_own_at", &[40, effect.raw() as i64]);
        let mut r = Record::default();
        (&world as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| reference(&world, &mut fake, &mut r, effect, sim_world));
        assert_eq!(r.0, [77, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0]);
    }

    #[test]
    fn ownerless_morale_captures_template_strength_and_unscaled_radius() {
        use crate::commands::area_effect_store::fixture;
        let world = crate::sim_world::WorldCell::isolated();
        let effect = world.update(std::panic::Location::caller(), |w| {
            let template = fixture::template(
                w,
                ae::EeAreaEffectTemplateFields {
                    mKind: ae::EE_AREA_EFFECT_MORALE,
                    mRadius: 2.,
                    mLevel: 3,
                    ..Default::default()
                },
            );
            fixture::effect(w, template, ae::init(ae::EE_AREA_EFFECT_MORALE, 4, 0))
        });
        let mut record = Record::default();
        (&world as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| own(&world, &mut record, effect, sim_world));
        let (words, trailing) = record.0.as_chunks::<4>();
        assert!(trailing.is_empty());
        let words: Vec<_> = words.iter().copied().map(u32::from_le_bytes).collect();
        assert_eq!(&words[6..9], &[3, 2f32.to_bits(), 1f32.to_bits()]);
        assert_eq!(words.last(), Some(&2));
    }
}
