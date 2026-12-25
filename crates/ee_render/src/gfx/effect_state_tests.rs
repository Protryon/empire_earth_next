//! The effects' own steps and what they save.

use super::*;
use crate::gfx::effect_aged::{aged_step, load_aged, save_aged, timed_step, EeGfxEffectAged, EeGfxTimedTick};
use crate::gfx::effect_damage::{
    damaged_step, load_damaged, save_damaged, DamagedHost, EeGfxDamagedTick, EeGfxEffectLists,
};
use crate::gfx::effect_decal::{ambient_new, ambient_step, load_ambient, save_ambient, EeGfxAmbientNew};
use crate::gfx::effect_file_mock::TypedFile;
use crate::gfx::effect_icons::{marching_offsets, square_icon, square_radius};
use crate::gfx::effect_particle::{
    load_particle, particle_set_up, particle_step, particle_update, save_particle, EeGfxEffectParticle,
    EeGfxParticleSetUp, EeGfxParticleTick, ParticleGround,
};
use crate::gfx::effect_particles::{
    emitter_begin, emitter_burst, emitter_move, load_emitter, save_emitter, EeGfxEmitterBurst, EeGfxEmitterMove,
    EmitterHost,
};
use crate::gfx::effect_parts::{load_plume, plume_new, plume_step, save_plume, EeGfxEffectPlume, EeGfxPlumeTick};
use crate::gfx::effect_record::{of, own, own_mut, seen};
use crate::gfx::effect_smoke::{
    load_smoke, save_smoke, smoke_set_up, smoke_step, EeGfxEffectSmoke, EeGfxSmokeSetUp, EeGfxSmokeTick, SmokeHost,
    SmokeUnit,
};
use ee_base::fs::FsWrite;
use ee_base::math::um;
use ee_base::random::URandom;
use ee_sim::world::effect_store::lifetime::AgeStep;
use ee_sim::world::graphic_effects::GraphicKind;

#[derive(Default)]
struct Parts(Vec<EeGfxEffectPart>, Option<Error>);

impl EffectParts for Parts {
    fn push(&mut self, part: &EeGfxEffectPart) -> Result<()> {
        if let Some(error) = self.1 {
            return Err(error);
        }
        self.0.push(*part);
        Ok(())
    }
    fn count(&mut self) -> u32 {
        self.0.len() as u32
    }
    fn get(&mut self, i: u32) -> EeGfxEffectPart {
        self.0[i as usize]
    }
}

fn sample() -> EeGfxEffectRecord {
    let mut r = EeGfxEffectRecord::new(GraphicKind::SMOKE_GENERATOR);
    r.base.handle = 77;
    r.base.region = Some((3, -1));
    r.base.keeps_unit = true;
    r.base.transformation.m[0][3] = 12.5;
    r.base.transformation.m[2][1] = -0.25;
    r.base.bounding_radius = 1.75;
    r.base.position = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    *own_mut!(r, Smoke) = EeGfxEffectSmoke { time: 10.0, since_emit: 2.5, radius: 0.5 };
    r
}

#[test]
fn new_records_hold_init_s_values() {
    let r = EeGfxEffectRecord::new(GraphicKind::MUZZLE_FLASH);
    assert_eq!(
        (r.base.kind, r.base.handle, r.base.local_to, r.base.region),
        (GraphicKind::MUZZLE_FLASH, 0, None, None)
    );
    assert!(!r.base.keeps_unit && r.base.saved);
    assert_eq!(r.base.transformation, identity());
    let mut s = sample();
    s.base.local_to = ee_sim::ids::PlayerId::new(4);
    s.base.saved = false;
    s.base.init();
    assert_eq!(
        (s.base.handle, s.base.local_to, s.base.region, s.base.keeps_unit, s.base.saved),
        (0, None, None, false, true)
    );
    assert_eq!(s.base.kind, GraphicKind::SMOKE_GENERATOR);
}

#[test]
fn the_base_and_3d_save_in_the_original_s_order_and_types() {
    let mut r = sample();
    let mut f = TypedFile::default();
    assert_eq!(save_base(&r.base, &mut f, 41, None), Ok(()));
    assert_eq!(save_3d(&r.base, &mut f), Ok(()));
    assert_eq!(save_smoke(seen!(r, Smoke), &mut f), Ok(()));
    let types: String = f.items.iter().map(|i| i.0).collect();
    assert_eq!(types, "iiiuub".to_owned() + &"f".repeat(17) + "ff");
    assert_eq!(f.items[0].1, 41);
    assert_eq!(f.items[2].1, u32::MAX);
    assert_eq!(f.items[3].1, u32::MAX);
    assert_eq!(f.items[4].1, 77);
    // the reads take back what was written (the file's types checked)
    let mut back = EeGfxEffectRecord::new(GraphicKind::SMOKE_GENERATOR);
    let mut g = TypedFile {
        items: f.items.iter().map(|&(t, v)| (if t == 'i' && v == 41 { 'u' } else { t }, v)).collect(),
        ..Default::default()
    };
    // the graphic effect id is written as a long and read as an unsigned long
    g.items[3].0 = 'u';
    let mut out = EeGfxEffectLoaded::default();
    assert_eq!(load_base(&mut back.base, &mut g, &mut out), Ok(()));
    assert_eq!(load_3d(&mut back.base, &mut g), Ok(()));
    assert_eq!(load_smoke(of!(back, Smoke), &mut g), Ok(()));
    assert_eq!(out, EeGfxEffectLoaded { graphic_effect: Some(41), unit: Some(u32::MAX) });
    assert_eq!((back.base.region, back.base.handle, back.base.keeps_unit), (Some((3, -1)), 77, true));
    assert_eq!(
        (back.base.transformation, back.base.bounding_radius, own!(back, Smoke).time),
        (r.base.transformation, 1.75, 10.0)
    );
    assert_eq!(own!(back, Smoke).radius, 0.0);
}

#[test]
fn a_failed_read_stops_where_the_original_does() {
    let r = sample();
    let mut f = TypedFile::default();
    assert_eq!(save_base(&r.base, &mut f, 5, Some(9)), Ok(()));
    f.items[0].0 = 'u';
    // the unit's read fails: its id is still taken, the rest is not read
    let mut g = TypedFile { items: f.items.clone(), fail_at: Some(3), ..Default::default() };
    let mut back = EeGfxEffectRecord::new(GraphicKind(1));
    let mut out = EeGfxEffectLoaded::default();
    assert_eq!(load_base(&mut back.base, &mut g, &mut out), Err(Error::EndOfFile));
    assert_eq!(out, EeGfxEffectLoaded { graphic_effect: Some(5), unit: Some(5) });
    assert_eq!((back.base.region, back.base.handle), (Some((3, -1)), 0));
    let mut g = TypedFile { items: f.items.clone(), fail_at: Some(0), ..Default::default() };
    let mut out = EeGfxEffectLoaded::default();
    assert_eq!(load_base(&mut EffectBase::new(GraphicKind(1)), &mut g, &mut out), Err(Error::EndOfFile));
    assert_eq!(out, EeGfxEffectLoaded::default());
    // a failed write stops the save
    let mut h = TypedFile { fail_at: Some(2), ..Default::default() };
    assert_eq!(save_base(&r.base, &mut h, 5, Some(9)), Err(Error::Failed));
    assert_eq!(h.items.len(), 2);
    // the destruction smoke's radius result is the one returned
    let mut d = EeGfxEffectRecord::new(GraphicKind::DESTRUCTION_SMOKE);
    let mut m = TypedFile {
        items: vec![('f', 1.0f32.to_bits()), ('f', 2.0f32.to_bits()), ('f', 4.0f32.to_bits())],
        ..Default::default()
    };
    assert_eq!(load_smoke(of!(d, Smoke), &mut m), Ok(()));
    assert_eq!(*own!(d, Smoke), EeGfxEffectSmoke { time: 1.0, since_emit: 2.0, radius: 4.0 });
    let mut m = TypedFile { items: vec![('f', 1.0f32.to_bits())], ..Default::default() };
    assert_eq!(load_smoke(of!(d, Smoke), &mut m), Err(Error::EndOfFile));
}

#[test]
fn the_2d_state_saves_its_parts_and_loads_the_kept_ones() {
    let r = sample();
    let mut parts = Parts::default();
    parts.0.push(EeGfxEffectPart {
        position: Ge3DPoint { x: 4.0, y: 5.0, z: 6.0 },
        tag: 10000,
        frame: 3,
        time: 0.5,
        done: false,
    });
    parts.0.push(EeGfxEffectPart { position: Ge3DPoint::default(), tag: 2, frame: 0, time: 0.0, done: true });
    let mut f = TypedFile::default();
    assert_eq!(save_2d(&r.base, &mut f, &mut parts), Ok(()));
    let types: String = f.items.iter().map(|i| i.0).collect();
    assert_eq!(types, "ffffi".to_owned() + "fffuufb" + "fffuufb");
    let mut back = EeGfxEffectRecord::new(GraphicKind(1));
    let mut got = Parts::default();
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_2d(&mut back.base, &mut g, &mut got), Ok(()));
    assert_eq!(got.0, parts.0);
    assert_eq!((back.base.position, back.base.bounding_radius), (r.base.position, 1.75));
    // a part whose media fails stops the load (not kept)
    let mut bad = Parts(Vec::new(), Some(Error::Failed));
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_2d(&mut back.base, &mut g, &mut bad), Err(Error::Failed));
    assert_eq!((bad.0.len(), g.at), (0, 12));
}

#[test]
fn the_puffs_save_load_and_step() {
    let mut r = EeGfxEffectRecord::new(GraphicKind::VELOCITY_PARTICLE);
    own_mut!(r, Plume).plume = EeGfxEffectPlume {
        age: 0.25,
        start: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
        rotation: 0.5,
        brightness: 0.75,
        velocity: Ge3DPoint { x: 0.5, y: -0.5, z: 0.125 },
    };
    let mut f = TypedFile::default();
    assert_eq!(save_plume(seen!(r, Plume), &mut f), Ok(()));
    let types: String = f.items.iter().map(|i| i.0).collect();
    assert_eq!(types, "ffffffff".to_owned() + "f");
    let mut back = EeGfxEffectRecord::new(GraphicKind::VELOCITY_PARTICLE);
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_plume(of!(back, Plume), &mut g), Ok(()));
    assert_eq!(own!(back, Plume).plume, own!(r, Plume).plume);
    // a plain puff stops before the velocity
    let mut puff = EeGfxEffectRecord::new(GraphicKind::SMOKE_PLUME);
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_plume(of!(puff, Plume), &mut g), Ok(()));
    assert_eq!((g.at, own!(puff, Plume).plume.velocity), (6, Ge3DPoint::default()));

    // the velocity particle: damped by int param 1, carried by the wind, rising as it ages
    let t = EeGfxPlumeTick {
        tick_seconds: 0.1,
        tick_time: 100.0,
        wind: Ge3DPoint { x: 0.01, y: 0.0, z: 0.0 },
        duration: 1000,
        glide_time: 500,
        rise: 0.001,
        still: false,
    };
    let mut moved = false;
    let mut v = r;
    assert_eq!(plume_step(of!(v, Plume), &t, &mut moved), Ok(()));
    assert!(moved);
    let age = 0.25f32 + 100.0 / 1000.0;
    let d = 1.0 - age * 1000.0 / 500.0;
    assert_eq!(own!(v, Plume).plume.age, age);
    assert_eq!(own!(v, Plume).plume.start.x, 1.0 + (0.5 * d + 0.01 * 12.5));
    assert_eq!(own!(v, Plume).plume.start.z, 3.0 + ((1.0 - age) * 0.001 * 100.0 + 0.125 * d + 0.0 * 12.5));
    own_mut!(v, Plume).plume.age = 0.95;
    assert_eq!(plume_step(of!(v, Plume), &t, &mut moved), Err(Stop::Ended));
    assert!(!moved);
    // the puff: its age by the tick's seconds; flag 1 holds it in place
    let mut p = EeGfxEffectRecord::new(GraphicKind::SMOKE_PLUME);
    own_mut!(p, Plume).plume.start = Ge3DPoint { x: 1.0, y: 1.0, z: 1.0 };
    assert_eq!(plume_step(of!(p, Plume), &t, &mut moved), Ok(()));
    assert!(!moved);
    assert_eq!(own!(p, Plume).plume.start.x, 1.0 + 0.1 * 0.01 * 25.0);
    assert_eq!(own!(p, Plume).plume.start.z, 1.0 + (0.9 * 0.001 * 100.0 + 0.0 * 0.1 * 25.0));
    let mut q = EeGfxEffectRecord::new(GraphicKind::SMOKE_PLUME);
    assert_eq!(plume_step(of!(q, Plume), &EeGfxPlumeTick { still: true, ..t }, &mut moved), Ok(()));
    assert_eq!((own!(q, Plume).plume.age, own!(q, Plume).plume.start), (0.1, Ge3DPoint::default()));
}

#[test]
fn the_marching_icons_lie_on_their_circle_and_square() {
    assert!(marching_offsets(GraphicKind::SQUARE_ICONS, 0, 0.0, 1.0, 1.0).is_empty());
    let c = marching_offsets(GraphicKind::CIRCULAR_ICONS, 4, 0.0, 2.0, 9.0);
    assert_eq!(c.len(), 4);
    assert_eq!(c[0], Ge3DPoint { x: um::um_cos(0.0) * 2.0, y: um::um_cos(1.5707964) * 2.0, z: 0.0 });
    for p in &c {
        assert!(((p.x * p.x + p.y * p.y).sqrt() - 2.0).abs() < 0.01);
    }
    // the square: the right side first (from -1/8 to 1/8 turn), then the top, left and bottom
    let s = marching_offsets(GraphicKind::SQUARE_ICONS, 4, 0.0, 9.0, 1.0);
    assert_eq!(s[0], Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 });
    assert_eq!((s[1].y, s[2].x, s[3].y), (1.0, -1.0, -1.0));
    for p in &s {
        assert!(p.x.abs() <= 1.0 && p.y.abs() <= 1.0);
    }
    // angles past a turn wrap; negative ones by their size
    // (the C++'s subtractions, one turn at a time)
    assert_eq!(square_icon(6.2831855 * 2.0 + 0.1, 1.0), square_icon(6.2831855 * 2.0 + 0.1 - 6.2831855, 1.0));
    assert!((square_icon(6.2831855 + 0.1, 1.0).y - square_icon(0.1, 1.0).y).abs() < 1e-5);
    assert_eq!(square_icon(-0.3, 1.0), square_icon(0.3, 1.0));
    let far = square_icon(1e30, 1.0);
    assert!(far.x.abs() <= 1.0 && far.y.abs() <= 1.0);
    assert_eq!(square_radius(1.0), (2.0f64).sqrt() as f32);
}

struct Flat(f32, bool, bool);

impl ParticleGround for Flat {
    fn is_valid_tile(&mut self, _x: u32, _y: u32) -> bool {
        self.1
    }
    fn is_space_tile(&mut self, _x: u32, _y: u32) -> bool {
        self.2
    }
    fn mesh_z(&mut self, _x: f32, _y: f32) -> f32 {
        self.0
    }
    fn mesh_normal(&mut self, _x: f32, _y: f32) -> Ge3DPoint {
        Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 }
    }
}

#[test]
fn particles_move_bounce_age_and_save() {
    let tick = EeGfxParticleTick {
        now: 100.0,
        game_over: false,
        wind: Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 },
        position: Ge3DPoint { x: 5.0, y: 5.0, z: 0.05 },
        duration: 1000,
        rise: 0.0,
        gravity: 10.0,
        wind_share: 0.5,
        restitution: 0.5,
        drag: 0.0,
        bounces: true,
    };
    // falls onto the ground at 0 and bounces up at half speed
    let mut r = EeGfxEffectRecord::new(GraphicKind::PARTICLE_2D);
    own_mut!(r, Particle2d).particle.velocity = Ge3DPoint { x: 0.0, y: 0.0, z: -1.0 };
    assert_eq!(particle_update(of!(r, Particle2d), &tick, &mut Flat(0.0, true, false)), Ok(()));
    let vz = -10.0f32 * 0.1 + -1.0;
    let bounce = vz * (-1.0 - 0.5) / 1.0;
    let shown = own!(r, Particle2d).display();
    assert_eq!(shown.velocity.z, 1.0 * bounce + vz);
    assert_eq!(shown.draw_position.z, 0.0);
    assert_eq!(shown.draw_position.x, 0.5 * 1.0 * 0.1 + 0.0 * 0.1 + 5.0);
    assert_eq!((shown.age, shown.last_time, shown.draw_age, shown.moved), (100.0, 100.0, 0.1, true));
    // no time passed: nothing
    assert_eq!(particle_update(of!(r, Particle2d), &tick, &mut Flat(0.0, true, false)), Ok(()));
    assert_eq!(own!(r, Particle2d).display().age, 100.0);
    // off the map: the 2D particle ends, the 3D one freezes
    let t2 = EeGfxParticleTick { now: 200.0, ..tick };
    let mut a = r.clone();
    assert_eq!(particle_update(of!(a, Particle2d), &t2, &mut Flat(0.0, false, false)), Err(Stop::Ended));
    let mut b = r.clone();
    b.set_kind(GraphicKind::PARTICLE_3D);
    *own_mut!(b, Particle3d) = own!(r, Particle2d).clone();
    own_mut!(b, Particle3d).view.as_mut().unwrap().moved = false;
    assert_eq!(particle_update(of!(b, Particle3d), &t2, &mut Flat(0.0, false, false)), Ok(()));
    assert!(!own!(b, Particle3d).display().moved);
    // the game over stops the 2D particle only
    let mut g2 = r.clone();
    assert_eq!(
        particle_update(of!(g2, Particle2d), &EeGfxParticleTick { game_over: true, ..t2 }, &mut Flat(0.0, true, false)),
        Ok(())
    );
    assert_eq!(own!(g2, Particle2d).display().age, 100.0);
    // past the duration
    let mut c = r.clone();
    assert_eq!(
        particle_update(of!(c, Particle2d), &EeGfxParticleTick { now: 2000.0, ..tick }, &mut Flat(0.0, true, false)),
        Err(Stop::Ended)
    );
    // the tick applies a moved position once and ends past the duration
    own_mut!(r, Particle2d).particle.duration = 1000.0;
    let saved = own!(r, Particle2d).particle;
    let moved = own!(r, Particle2d).display().draw_position;
    assert_eq!(particle_step(of!(r, Particle2d), 100.0), Ok(Some(moved)));
    assert!(!own!(r, Particle2d).display().moved);
    assert_eq!(particle_step(of!(r, Particle2d), 100.0), Ok(None));
    assert_eq!(particle_step(of!(r, Particle2d), 1001.0), Err(Stop::Ended));
    assert_eq!(own!(r, Particle2d).particle, saved);
    // save and load: the 3D particle's three angles, the clock from 0.218
    let mut s = EeGfxEffectRecord::new(GraphicKind::PARTICLE_3D);
    own_mut!(s, Particle3d).particle = EeGfxEffectParticle {
        velocity: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
        age: 4.0,
        yaw: 5.0,
        pitch: 6.0,
        roll: 7.0,
        brightness: 0.5,
        last_time: 9.0,
        ..Default::default()
    };
    let mut f = TypedFile::default();
    assert_eq!(save_particle(seen!(s, Particle3d), &mut f), Ok(()));
    assert_eq!(f.items.len(), 3 + 6);
    let mut back = EeGfxEffectRecord::new(GraphicKind::PARTICLE_3D);
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    let mut loaded = false;
    assert_eq!(load_particle(of!(back, Particle3d), &mut g, SaveVersion::minor(0x10c), &mut loaded), Ok(()));
    assert!(loaded);
    assert_eq!(own!(back, Particle3d).particle, own!(s, Particle3d).particle);
    let mut old = EeGfxEffectRecord::new(GraphicKind::PARTICLE_3D);
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_particle(of!(old, Particle3d), &mut g, SaveVersion::minor(0xd9), &mut loaded), Ok(()));
    assert_eq!((own!(old, Particle3d).particle.last_time, g.at), (0.0, 8));
    let mut two = EeGfxEffectRecord::new(GraphicKind::PARTICLE_2D);
    own_mut!(two, Particle2d).particle = own!(s, Particle3d).particle;
    let mut f2 = TypedFile::default();
    assert_eq!(save_particle(seen!(two, Particle2d), &mut f2), Ok(()));
    assert_eq!(f2.items.len(), 3 + 4);
}

#[test]
fn decals_lie_level_or_hide_and_save() {
    let rng = EffectRandom::default();
    rng.set_random_seed(777);
    let mut check = URandom { seed: 777 };
    let n = EeGfxAmbientNew { start_size: 1.0, size: 3.0, int_param1: 2, flag1: true };
    let at = Ge3DPoint { x: 10.0, y: 10.0, z: 0.5 };
    let mut r = EeGfxEffectRecord::new(GraphicKind::DECAL);
    ambient_new(&rng, own_mut!(r, Decal), at, &n, &mut Flat(0.5, true, false));
    let size = 1.0 + check.generate() * (3.0 - 1.0);
    let rot = check.generate() * 6.2831855;
    let a = *own!(r, Decal);
    assert_eq!((a.size, a.rotation, a.hidden, a.age, a.kind, a.on_slope), (size, rot, 0.0, 0.0, 2, false));
    assert_eq!(a.corners[2], Ge3DPoint { x: 10.0 + size * 0.5, y: 10.0 + size * 0.5, z: 0.5 });
    assert_eq!(a.transformation.m[0][3], 10.0);
    // off the map: hidden, expired, no turn drawn
    let mut h = EeGfxEffectRecord::new(GraphicKind::DECAL);
    ambient_new(&rng, own_mut!(h, Decal), at, &n, &mut Flat(0.5, false, false));
    check.generate();
    assert_eq!((own!(h, Decal).hidden, own!(h, Decal).age, own!(h, Decal).transformation), (1.0, 1.0, identity()));
    assert_eq!(rng.random_seed(), check.seed);
    // ages by the tick
    assert_eq!(ambient_step(of!(r, Decal), 0.5, 1000), Ok(()));
    assert_eq!(ambient_step(of!(r, Decal), 0.6, 1000), Err(Stop::Ended));
    // save and load
    let mut f = TypedFile::default();
    assert_eq!(save_ambient(seen!(r, Decal), &mut f), Ok(()));
    assert_eq!(f.items.len(), 16 + 1 + 3 + 1 + 1 + 1 + 1 + 12);
    let mut back = EeGfxEffectRecord::new(GraphicKind::DECAL);
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_ambient(of!(back, Decal), &mut g), Ok(()));
    let mut want = *own!(r, Decal);
    want.hidden = 0.0;
    assert_eq!(*own!(back, Decal), want);
}

#[derive(Default)]
struct Children {
    next: u32,
    log: Vec<(char, u32)>,
}

impl DamagedHost for Children {
    fn create(&mut self, secondary: bool, index: u32) -> u32 {
        self.next += 1;
        self.log.push((if secondary { 's' } else { 'p' }, index));
        self.next
    }
    fn destroy(&mut self, handle: u32) {
        self.log.push(('d', handle));
    }
}

#[test]
fn the_damage_controller_keeps_a_child_per_lost_share_and_saves_them() {
    let mut lists = EeGfxEffectLists::default();
    let mut finished = false;
    let mut h = Children::default();
    let t = EeGfxDamagedTick {
        has_unit: true,
        tag_count: 4,
        hit_points: 25,
        max_hit_points: 100,
        health_limit: 0.5,
        has_linked2: true,
        hidden: false,
    };
    // a quarter of the health with damage below half: ceil((1 - 0.25 / 0.5) * 4) = 2 children, each with its secondary
    assert_eq!(damaged_step(&mut finished, &mut lists, &t, &mut h), Ok(()));
    assert_eq!(lists, EeGfxEffectLists { primary: vec![1, 3], secondary: vec![2, 4] });
    assert_eq!(h.log, vec![('p', 0), ('s', 0), ('p', 1), ('s', 1)]);
    // hidden: all go, last first
    h.log.clear();
    assert_eq!(damaged_step(&mut finished, &mut lists, &EeGfxDamagedTick { hidden: true, ..t }, &mut h), Ok(()));
    assert_eq!(h.log, vec![('d', 3), ('d', 4), ('d', 1), ('d', 2)]);
    // healed past the share: finished (param 2 below 1), then everything goes and it ends
    lists = EeGfxEffectLists { primary: vec![7], secondary: vec![8] };
    h.log.clear();
    assert_eq!(damaged_step(&mut finished, &mut lists, &EeGfxDamagedTick { hit_points: 80, ..t }, &mut h), Ok(()));
    assert!(finished);
    assert_eq!(damaged_step(&mut finished, &mut lists, &t, &mut h), Err(Stop::Ended));
    assert_eq!(h.log, vec![('d', 7), ('d', 8)]);
    // without a unit nothing happens
    let mut f2 = false;
    assert_eq!(damaged_step(&mut f2, &mut lists, &EeGfxDamagedTick { has_unit: false, ..t }, &mut h), Ok(()));
    // save and load
    let full = EeGfxEffectLists { primary: vec![5, 6], secondary: vec![9, 10] };
    let mut f = TypedFile::default();
    assert_eq!(save_damaged(true, &full, &mut f, true), Ok(()));
    let types: String = f.items.iter().map(|i| i.0).collect();
    assert_eq!(types, "buuuuub");
    let mut back = EeGfxEffectLists::default();
    let mut fin = false;
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_damaged(&mut fin, &mut back, &mut g, SaveVersion::minor(0x10c)), Ok(()));
    assert_eq!((back, fin), (full.clone(), true));
    // before 0.249 the flag was not saved
    let mut old = EeGfxEffectLists::default();
    let mut fin2 = false;
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_damaged(&mut fin2, &mut old, &mut g, SaveVersion::minor(0xf8)), Ok(()));
    assert!(!fin2);
}

struct Lines(Vec<(Ge3DPoint, Ge3DPoint)>);

impl EmitterHost for Lines {
    fn line(&mut self, s: Ge3DPoint, d: Ge3DPoint) -> OpResult {
        self.0.push((s, d));
        Ok(())
    }
}

#[test]
fn the_emitter_moves_bursts_and_saves() {
    let rng = EffectRandom::default();
    let mut r = EeGfxEffectRecord::new(GraphicKind::EMITTER);
    r.base.transformation.m[0][3] = 3.0;
    own_mut!(r, Emitter).velocity = Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 };
    assert_eq!(emitter_begin(of!(r, Emitter), 0.125), 125.0);
    assert_eq!(own!(r, Emitter).time, 125.0);
    let m = EeGfxEmitterMove {
        wind: Ge3DPoint::default(),
        rise: 0.0,
        gravity: 0.0,
        wind_share: 0.0,
        restitution: 0.0,
        drag: 1.0,
        bounces: true,
    };
    let mut out = Ge3DPoint::default();
    assert_eq!(emitter_move(of!(r, Emitter), 0.125, &m, &mut Flat(-5.0, true, false), &mut out), Ok(()));
    let vx = -0.125f32 + 1.0;
    assert_eq!((own!(r, Emitter).velocity.x, out.x), (vx, vx * 0.125 + 3.0));
    assert_eq!(emitter_move(of!(r, Emitter), 0.125, &m, &mut Flat(-5.0, false, false), &mut out), Err(Stop::Ended));
    // the burst: three draws of place (two when flat), pitch, yaw and speed per particle, then the countdown
    rng.set_random_seed(4242);
    let mut check = URandom { seed: 4242 };
    let b = EeGfxEmitterBurst {
        count: 2,
        position_spread: 1.0,
        flat: true,
        pitch: 0.5,
        pitch_spread: 0.1,
        yaw: 0.0,
        yaw_spread: 1.0,
        speed: 2.0,
        speed_spread: 0.5,
        interval: 300,
        interval_spread: 100,
    };
    let mut lines = Lines(Vec::new());
    let t = identity();
    // the last line's result replaces the one so far
    let at = Ge3DPoint { x: 1.0, y: 1.0, z: 1.0 };
    assert_eq!(emitter_burst(&rng, of!(r, Emitter), 10.0, (at, &t), &b, Err(Stop::Unseen), &mut lines), Ok(()));
    assert_eq!(lines.0.len(), 2);
    for (s, d) in &lines.0 {
        let x = (0.5 - check.generate()) * 1.0 + 1.0;
        let y = (0.5 - check.generate()) * 1.0 + 1.0;
        let pitch = (0.5 - check.generate()) * 0.1 + 0.5;
        let yaw = (0.5 - check.generate()) * 1.0 + 0.0;
        let speed = (0.5 - check.generate()) * 0.5 + 2.0;
        assert_eq!(*s, Ge3DPoint { x, y, z: 1.0 });
        let mut turn = identity();
        turn.revolve(yaw, pitch, 0.0);
        let v = turn.apply_vector(ee_base::math::types::GeVector { x: 0.0, y: 0.0, z: 1.0 });
        assert_eq!(*d, Ge3DPoint { x: speed * v.x, y: speed * v.y, z: speed * v.z });
    }
    assert_eq!(own!(r, Emitter).emit_time, (0.5 - check.generate()) * 100.0 + 300.0);
    // no burst while the countdown runs
    let before = Err(Stop::Unseen);
    assert_eq!(emitter_burst(&rng, of!(r, Emitter), 10.0, (Ge3DPoint::default(), &t), &b, before, &mut lines), before);
    assert_eq!(lines.0.len(), 2);
    assert_eq!(rng.random_seed(), check.seed);
    // save and load
    let mut f = TypedFile::default();
    assert_eq!(save_emitter(seen!(r, Emitter), &mut f), Ok(()));
    let mut back = EeGfxEffectRecord::new(GraphicKind::EMITTER);
    let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
    assert_eq!(load_emitter(of!(back, Emitter), &mut g), Ok(()));
    assert_eq!(*own!(back, Emitter), *own!(r, Emitter));
}

#[test]
fn the_aged_effects_end_by_their_age() {
    let mut s = EeGfxEffectRecord::new(GraphicKind::WATER_SPLASH);
    assert_eq!(aged_step(of!(s, Aged), 0.5, 1000), AgeStep::Active);
    assert_eq!(aged_step(of!(s, Aged), 0.5, 1000), AgeStep::Active);
    assert_eq!(aged_step(of!(s, Aged), 0.001, 1000), AgeStep::Finished);
    let mut f = EeGfxEffectRecord::new(GraphicKind::SCREEN_FLASH);
    assert_eq!(aged_step(of!(f, Aged), 0.5, 1000), AgeStep::Active);
    assert_eq!(aged_step(of!(f, Aged), 0.5, 1000), AgeStep::Finished);
    let mut w = EeGfxEffectRecord::new(GraphicKind::WATER_RIPPLE);
    own_mut!(w, Ripple).transformation.m[0][3] = 3.5;
    own_mut!(w, Ripple).transformation.m[1][3] = -0.5;
    own_mut!(w, Ripple).transformation.m[2][3] = 2.0;
    assert_eq!(aged_step(of!(w, Ripple), 0.5, 1000), AgeStep::CheckBlocked([3, -1]));
    assert_eq!(own!(w, Ripple).transformation.m[2][3], 0.0);
    assert_eq!(aged_step(of!(w, Ripple), 0.6, 1000), AgeStep::Finished);
    let mut m = TypedFile::default();
    assert_eq!(save_aged(seen!(w, Ripple), &mut m), Ok(()));
    assert_eq!(m.items.len(), 17);
    let mut back = EeGfxEffectRecord::new(GraphicKind::WATER_RIPPLE);
    let mut g = TypedFile { items: m.items.clone(), ..Default::default() };
    assert_eq!(load_aged(of!(back, Ripple), &mut g), Ok(()));
    assert_eq!(*own!(back, Ripple), *own!(w, Ripple));
    let mut m2 = TypedFile::default();
    assert_eq!(save_aged(seen!(s, Aged), &mut m2), Ok(()));
    assert_eq!(m2.items.len(), 1);
}

/// A blast wave's age and flags, as the aged effects' files take them.
fn aged_of(r: &mut EeGfxEffectRecord) -> EffectOf<'_, EeGfxEffectAged> {
    EffectOf { base: &mut r.base, own: &mut own_mut!(r, Follow).aged }
}

/// `timed_step` on a blast wave's, teleport's or time warp's record.
fn timed(r: &mut EeGfxEffectRecord, t: &EeGfxTimedTick) -> std::result::Result<bool, Stop> {
    let aged = match &mut r.own {
        EffectState::Follow(state) => &mut state.aged,
        EffectState::Rising(aged) => aged,
        other => panic!("not timed: {other:?}"),
    };
    timed_step(&mut r.base, aged, t)
}

#[test]
fn the_timed_effects_age_and_rise_or_sink() {
    let t = EeGfxTimedTick { tick_seconds: 0.25, tick_time: 250.0, duration: 500, speed: 2.0, sinking: false };
    // the blast wave ages only while aging, by the tick over the duration
    let mut b = EeGfxEffectRecord::new(GraphicKind::BLAST_WAVE);
    assert_eq!(timed(&mut b, &t), Ok(false));
    assert_eq!(own!(b, Follow).aged.age, 0.0);
    own_mut!(b, Follow).aged.aging = true;
    assert_eq!([timed(&mut b, &t), timed(&mut b, &t)], [Ok(false); 2]);
    assert_eq!(own!(b, Follow).aged.age, 1.0);
    assert_eq!(timed(&mut b, &t), Err(Stop::Ended));
    let mut m = TypedFile::default();
    assert_eq!(save_aged(&aged_of(&mut b), &mut m), Ok(()));
    assert_eq!(m.items.len(), 2);
    let mut back = EeGfxEffectRecord::new(GraphicKind::BLAST_WAVE);
    let mut g = TypedFile { items: m.items.clone(), ..Default::default() };
    assert_eq!(load_aged(&mut aged_of(&mut back), &mut g), Ok(()));
    assert_eq!(own!(back, Follow).aged, own!(b, Follow).aged);
    // the teleport rises (the time warp sinks with flag 1) within the duration in ms, then ends
    let mut p = EeGfxEffectRecord::new(GraphicKind::TELEPORT);
    p.base.transformation.m[2][3] = 1.0;
    assert_eq!(timed(&mut p, &t), Ok(true));
    assert_eq!((own!(p, Rising).age, p.base.transformation.m[2][3]), (250.0, 1.5));
    assert_eq!(timed(&mut p, &t), Ok(true));
    assert_eq!(timed(&mut p, &t), Err(Stop::Ended));
    assert_eq!(p.base.transformation.m[2][3], 2.0);
    let mut w = EeGfxEffectRecord::new(GraphicKind::TIME_WARP);
    assert_eq!(timed(&mut w, &EeGfxTimedTick { sinking: true, ..t }), Ok(true));
    assert_eq!(w.base.transformation.m[2][3], -0.5);
    let mut m = TypedFile::default();
    assert_eq!(save_aged(seen!(w, Rising), &mut m), Ok(()));
    assert_eq!(m.items.len(), 1);
}

#[test]
fn regions_floor_then_divide() {
    assert_eq!(EffectBase::region_of(17.9, 0.0, 8), (2, 0));
    assert_eq!(EffectBase::region_of(-0.5, 15.99, 8), (0, 1));
    assert_eq!(EffectBase::region_of(-9.5, 64.0, 8), (-1, 8));
}

#[test]
fn interleaved_plumes_keep_their_session_sequences() {
    let draw = |rng: &EffectRandom| {
        let mut r = EeGfxEffectRecord::new(GraphicKind::SMOKE_PLUME);
        plume_new(rng, of!(r, Plume), Ge3DPoint::default(), 0.5, 0.25, Ge3DPoint::default());
        own!(r, Plume).plume
    };
    let first = EffectRandom::default();
    let second = EffectRandom::default();
    let a = draw(&first);
    let b = draw(&first);
    assert_eq!(second.random_seed(), 1);
    assert_eq!(draw(&second), a);
    assert_eq!(draw(&second), b);
    assert_eq!(first.random_seed(), second.random_seed());
}

/// The generator's draws, checked against an independent URandom.
struct Host<'a> {
    rng: &'a EffectRandom,
    placed: Vec<Ge3DPoint>,
    lines: Vec<(Ge3DPoint, Ge3DPoint)>,
    tags: Vec<Ge3DPoint>,
}

impl SmokeHost for Host<'_> {
    fn tag_point(&mut self, i: u32) -> Ge3DPoint {
        self.tags[i as usize]
    }
    fn place(&mut self, p: Ge3DPoint) -> OpResult {
        self.placed.push(p);
        // a created effect draws too (its constructor's spread): the next puff's draws follow it
        self.rng.random();
        Ok(())
    }
    fn line(&mut self, s: Ge3DPoint, d: Ge3DPoint) {
        self.lines.push((s, d));
    }
}

fn host(rng: &EffectRandom) -> Host<'_> {
    Host {
        rng,
        placed: Vec::new(),
        lines: Vec::new(),
        tags: vec![Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, Ge3DPoint { x: -1.0, y: 0.0, z: 8.0 }],
    }
}

#[test]
fn the_smoke_generators_step_draw_and_place_in_the_original_s_order() {
    let rng = EffectRandom::default();
    rng.set_random_seed(12345);
    let mut check = URandom { seed: 12345 };
    // a point generator: puffs once its interval passes, ends after its duration
    let mut r = EeGfxEffectRecord::new(GraphicKind::SMOKE_GENERATOR);
    r.base.transformation.m[0][3] = 10.0;
    r.base.transformation.m[1][3] = 20.0;
    r.base.transformation.m[2][3] = 1.0;
    let t =
        EeGfxSmokeTick { tick_seconds: 0.1, duration: 250, shortest_interval: 150, spread: 2.0, ..Default::default() };
    let mut h = host(&rng);
    assert_eq!(smoke_step(&rng, of!(r, Smoke), &t, &mut h), Ok(()));
    assert_eq!((own!(r, Smoke).time, own!(r, Smoke).since_emit, h.placed.len()), (100.0, 100.0, 0));
    assert_eq!(smoke_step(&rng, of!(r, Smoke), &t, &mut h), Ok(()));
    let x = 2.0 * (0.5 - check.generate()) + 10.0;
    let y = (0.5 - check.generate()) * 2.0 + 20.0;
    let z = (0.5 - check.generate()) * 2.0 + 1.0;
    check.generate();
    assert_eq!(h.placed, vec![Ge3DPoint { x, y, z }]);
    assert_eq!(own!(r, Smoke).since_emit, 50.0);
    // past its duration it still puffs in its last tick
    assert_eq!(smoke_step(&rng, of!(r, Smoke), &t, &mut h), Err(Stop::Ended));
    for _ in 0..4 {
        check.generate();
    }
    assert_eq!((h.placed.len(), own!(r, Smoke).since_emit), (2, 0.0));
    // on a unit: the unit's position, its death ends it
    let mut u = EeGfxEffectRecord::new(GraphicKind::SMOKE_GENERATOR);
    let on = SmokeUnit { position: Ge3DPoint { x: 5.0, y: 5.0, z: 0.0 }, dead: true, ..Default::default() };
    let tu = EeGfxSmokeTick { unit: Some(on), ..t };
    assert_eq!(smoke_step(&rng, of!(u, Smoke), &tu, &mut h), Err(Stop::Ended));
    // the destruction smoke draws and counts down but places nothing
    let mut d = EeGfxEffectRecord::new(GraphicKind::DESTRUCTION_SMOKE);
    own_mut!(d, Smoke).since_emit = 200.0;
    let before = h.placed.len();
    assert_eq!(smoke_step(&rng, of!(d, Smoke), &t, &mut h), Ok(()));
    for _ in 0..3 {
        check.generate();
    }
    assert_eq!((h.placed.len(), own!(d, Smoke).since_emit), (before, 150.0));
    // the damage smoke: below param 2's share, a puff per tag point at its interval
    let mut s = EeGfxEffectRecord::new(GraphicKind::DAMAGE_SMOKE);
    let su = SmokeUnit { hit_points: 25, max_hit_points: 100, tag_points: Some(2), ..Default::default() };
    let ts = EeGfxSmokeTick {
        tick_time: 100.0,
        unit: Some(su),
        shortest_interval: 100,
        longest_interval: 500,
        spread: 1.0,
        health_limit: 0.5,
        ..Default::default()
    };
    // interval: lrintf(400 * 0.5 + 100) = 300
    h.placed.clear();
    assert_eq!(smoke_step(&rng, of!(s, Smoke), &ts, &mut h), Ok(()));
    assert_eq!(smoke_step(&rng, of!(s, Smoke), &ts, &mut h), Ok(()));
    assert!(h.placed.is_empty());
    assert_eq!(smoke_step(&rng, of!(s, Smoke), &ts, &mut h), Ok(()));
    let mut want = Vec::new();
    for p in &h.tags {
        let x = (0.5 - check.generate()) * 1.0 + p.x;
        let y = (0.5 - check.generate()) * 1.0 + p.y;
        let z = (0.5 - check.generate()) * 1.0 + p.z;
        check.generate();
        want.push(Ge3DPoint { x, y, z });
    }
    assert_eq!(h.placed, want);
    assert_eq!(own!(s, Smoke).since_emit, 0.0);
    // healed past param 2's share, or dead: it ends
    assert_eq!(
        smoke_step(
            &rng,
            of!(s, Smoke),
            &EeGfxSmokeTick { unit: Some(SmokeUnit { hit_points: 60, ..su }), ..ts },
            &mut h
        ),
        Err(Stop::Ended)
    );
    assert_eq!(
        smoke_step(&rng, of!(s, Smoke), &EeGfxSmokeTick { unit: Some(SmokeUnit { dead: true, ..su }), ..ts }, &mut h),
        Err(Stop::Ended)
    );
    // time2 below time1: the unsigned difference. The interval rounds to 2^31 + 256, past the `long` range,
    // where the UCRT's lrintf answers 0 (ee_ge um.rs): it puffs at the unit at once
    let mut w = EeGfxEffectRecord::new(GraphicKind::DAMAGE_SMOKE);
    let tw = EeGfxSmokeTick {
        shortest_interval: 500,
        longest_interval: 100,
        unit: Some(SmokeUnit { tag_points: None, ..su }),
        ..ts
    };
    let before = h.placed.len();
    assert_eq!(smoke_step(&rng, of!(w, Smoke), &tw, &mut h), Ok(()));
    assert_eq!(h.placed.len(), before + 1);
    // three draws for the place and the mock host's own (as each tag point's above)
    for _ in 0..4 {
        check.generate();
    }
    assert_eq!(own!(w, Smoke).since_emit, 100.0);
    assert_eq!(rng.random_seed(), check.seed);

    // the destruction smoke's set-up: lines by the radius, three draws each
    let mut e = EeGfxEffectRecord::new(GraphicKind::DESTRUCTION_SMOKE);
    own_mut!(e, Smoke).radius = 2.0;
    e.base.transformation.m[0][3] = 4.0;
    e.base.transformation.m[2][3] = 1.5;
    let su = EeGfxSmokeSetUp { radius_unit: 1.0, speed: 3.0, lines_per_unit: 2 };
    assert_eq!(smoke_set_up(&rng, seen!(e, Smoke), &su, &mut h), Ok(()));
    assert_eq!(h.lines.len(), 4);
    let mut turn = identity();
    for (s, d) in &h.lines {
        let a = check.generate();
        let b = check.generate();
        let dist = (1.0 - a * b) * 2.0;
        turn.set_orientation(ee_base::math::transform::RotationOrder::Ypr, check.generate() * 6.2831855, 0.0, 0.0);
        let rot = turn.apply_point(Ge3DPoint { x: dist, y: 0.0, z: 0.0 });
        assert_eq!(*s, Ge3DPoint { x: rot.x + 4.0, y: rot.y, z: 1.5 });
        assert_eq!(*d, Ge3DPoint { x: rot.x * 3.0, y: rot.y * 3.0, z: 0.0 });
    }
    let mut damage = EeGfxEffectRecord::new(GraphicKind::DAMAGE_SMOKE);
    assert_eq!(smoke_set_up(&rng, seen!(damage, Smoke), &su, &mut h), Ok(()));
    assert_eq!(h.lines.len(), 4);
    // GetEffectRandomLong clamps to the maximum
    let v = rng.random_long(2, 5);
    let want = um::lrintf(check.generate() * 3.0 + 2.0).min(5);
    assert_eq!(v, want);
    assert_eq!(rng.random_float(1.0, 3.0), check.generate_range(1.0, 3.0));

    // a new puff: the rotation, then the brightness, clamped
    let mut p = EeGfxEffectRecord::new(GraphicKind::SMOKE_PLUME);
    plume_new(&rng, of!(p, Plume), Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, 0.5, 0.25, Ge3DPoint::default());
    let rot = check.generate() * 6.2831855;
    let b = check.generate() * (0.75 - 0.25) + 0.25;
    assert_eq!(
        (own!(p, Plume).plume.rotation, own!(p, Plume).plume.brightness, own!(p, Plume).plume.age),
        (rot, b, 0.0)
    );
    plume_new(&rng, of!(p, Plume), Ge3DPoint::default(), 3.0, 0.5, Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 });
    check.generate();
    check.generate();
    assert_eq!((own!(p, Plume).plume.brightness, own!(p, Plume).plume.velocity.x), (1.0, 1.0));
    plume_new(&rng, of!(p, Plume), Ge3DPoint::default(), -3.0, 0.5, Ge3DPoint::default());
    check.generate();
    check.generate();
    assert_eq!(own!(p, Plume).plume.brightness, 0.0);
    assert_eq!(rng.random_seed(), check.seed);

    // the particles' set-ups: the 2D rotation then brightness; the 3D yaw, pitch, roll then brightness
    let mut q = EeGfxEffectRecord::new(GraphicKind::PARTICLE_2D);
    particle_set_up(
        &rng,
        of!(q, Particle2d),
        &EeGfxParticleSetUp { fixed_turn: false, brightness: 0.5, brightness_spread: 0.25 },
    );
    let rot = check.generate() * 6.2831855;
    let b = check.generate() * (0.75 - 0.25) + 0.25;
    assert_eq!((own!(q, Particle2d).particle.yaw, own!(q, Particle2d).particle.brightness), (rot, b));
    particle_set_up(
        &rng,
        of!(q, Particle2d),
        &EeGfxParticleSetUp { fixed_turn: true, brightness: 0.5, brightness_spread: 0.25 },
    );
    check.generate();
    assert_eq!(own!(q, Particle2d).particle.yaw, 0.0);
    let mut d = EeGfxEffectRecord::new(GraphicKind::PARTICLE_3D);
    particle_set_up(
        &rng,
        of!(d, Particle3d),
        &EeGfxParticleSetUp { fixed_turn: false, brightness: 0.5, brightness_spread: 0.25 },
    );
    let y = check.generate() * 6.2831855;
    let pi = check.generate() * 6.2831855;
    let ro = check.generate() * 6.2831855;
    let diff = 0.5f32 - 0.25;
    let b3 = check.generate() * (0.25 + 0.5 - diff) + diff;
    assert_eq!(
        (
            own!(d, Particle3d).particle.yaw,
            own!(d, Particle3d).particle.pitch,
            own!(d, Particle3d).particle.roll,
            own!(d, Particle3d).particle.brightness
        ),
        (y, pi, ro, b3.min(1.0))
    );
    assert_eq!(rng.random_seed(), check.seed);
}

#[test]
fn a_failed_read_keeps_the_old_value() {
    // wave 7 (877a8bae1) read into a zeroed local and always stored it: a failed read wrote 0 over the value
    let mut f = ee_base::fs::MemoryBuffer::new(1000, true, 1);
    let (mut r, mut out) = (sample(), EeGfxEffectLoaded::default());
    (r.base.region, r.base.bounding_radius) = (Some((-7, -1)), 2.5);
    let kept = r.clone();
    assert!(load_base(&mut r.base, &mut f, &mut out).is_err());
    assert_eq!(out, EeGfxEffectLoaded::default());
    assert!(load_3d(&mut r.base, &mut f).is_err());
    assert_eq!(r, kept);
    // the file ends after the graphic effect's id and the first region number
    assert_eq!((f.write_u32(5), f.write_i32(3)), (Ok(()), Ok(())));
    f.set_position(0, 0).unwrap();
    assert!(load_base(&mut r.base, &mut f, &mut out).is_err());
    assert_eq!(out, EeGfxEffectLoaded { graphic_effect: Some(5), unit: None });
    assert_eq!(
        (r.base.region, r.base.handle, r.base.keeps_unit),
        (kept.base.region, kept.base.handle, kept.base.keeps_unit)
    );
}

#[test]
fn records_are_made_changed_and_reset() {
    let mut r = EffectBase::new(GraphicKind::SMOKE_GENERATOR);
    r.region = Some((4, 0));
    r.handle = 9;
    assert_eq!(EffectBase::region_of(40.5, 3.0, 8), (5, 0));
    assert_eq!(EffectBase::region_of(47.9, 7.9, 8), (5, 0));
    r.transformation.m[0][0] = 3.0;
    r.init();
    assert_eq!((r.handle, r.region, r.transformation.m[0][0]), (0, None, 3.0));
}
