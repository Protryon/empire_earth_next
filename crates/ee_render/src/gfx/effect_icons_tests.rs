//! `effect_icons.rs`'s virtuals over the scripted host and the logging rasterizer.

use super::*;
use crate::gfx::effect_2d::{effect2d, effect2d_file};
use crate::gfx::effect_2d_mock::Host;
use crate::gfx::effect_draw::{drawn_effect, TestPictures};
use crate::gfx::effect_file_mock::TypedFile;
use crate::gfx::effect_record::{of, own, own_mut};
use crate::gfx::effect_sprite::EeGfx2DPoint;
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::effect_state::EE_GFX_EFFECT_KIND_CIRCULAR_ICONS;
use crate::gfx::raster::LogRaster;
use ee_base::fs::Error;

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        int_param1: 4,
        int_param2: 90,
        int_param3: 7,
        param1: 2.0,
        size: 0.0,
        tick_time: 1000.0,
        icon: IconFrame::Visible,
        ..Default::default()
    }
}

fn owner() -> Host {
    let mut h = Host {
        unit: EeGfxIconUnit { has_unit: true, has_player: true, player: 3, x: 10.0, y: 20.0, ..Default::default() },
        ..Default::default()
    };
    h.location.m[0][3] = 10.0;
    h.location.m[1][3] = 20.0;
    h.location.m[2][3] = 1.0;
    h
}

#[test]
fn create_takes_the_graphic_effects_values() {
    for (kind, radius) in
        [(EE_GFX_EFFECT_KIND_CIRCULAR_ICONS, 2.0), (EE_GFX_EFFECT_KIND_SQUARE_ICONS, square_radius(2.0))]
    {
        let mut r = EeGfxEffectRecord::new(kind);
        let mut h = Host::default();
        // SAFETY: the record is live and only reached through this pointer during the call
        let _ = effect2d(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h);
        let m = own!(r, Marching);
        assert_eq!((m.count, m.area_type, m.visible, r.base.bounding_radius), (4, 7, false, radius));
        assert_eq!(m.speed, 90.0f32 * (1.0 / 180.0) * 3.141_592_7);
    }
}

#[test]
fn step_lays_out_the_uncovered_icons_and_turns() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_CIRCULAR_ICONS);
    let mut h = owner();
    let mut g = facts();
    // the icon at angle 0 (offset (2, 0)) is under the owner's area effect
    h.covered.push((12.0, 20.0));
    // SAFETY (each call): as above
    {
        let _ = effect2d(EeGfxEffect3DOp::Create(None), &mut r, &g, &mut h);
        assert_eq!(effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
        assert!(own!(r, Marching).visible);
        assert_eq!(lists(of!(r, Marching)).offsets.len(), 3);
        // A quarter turn a second, without changing the save's origin or phase.
        assert!((lists(of!(r, Marching)).angle - 1.570_796_4).abs() < 1e-5);
        assert_eq!(own!(r, Marching).angle, 0.0);
        assert_eq!(r.base.position, Ge3DPoint::default());
        assert_eq!(r.base.display_position(r.base.position), Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 });
        // not selected and no ghosts: hidden, the queue skips it
        g.icon = IconFrame::Hidden;
        assert_eq!(effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Ok(()));
        assert!(!own!(r, Marching).visible);
        assert_eq!(effect2d(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h), Err(Stop::Unseen));
        // ghost units show it again
        g.icon = IconFrame::Visible;
        let _ = effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h);
        assert_eq!(effect2d(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h), Ok(()));
        let l = own!(r, Marching).lists.as_deref().expect("a queued effect's lists");
        assert_eq!(l.shown, l.offsets);
        assert!((l.angle - std::f32::consts::PI).abs() < 1e-5);
        assert_eq!(own!(r, Marching).location, Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 });
    }
    assert!(h.calls.contains(&"queue Water".to_string()));
    // no type: every icon shows, with no area question
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SQUARE_ICONS);
    let mut h = owner();
    let g = EeGfxGraphicFacts { int_param3: 0, ..facts() };
    // SAFETY: as above
    {
        let _ = effect2d(EeGfxEffect3DOp::Create(None), &mut r, &g, &mut h);
        let _ = effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h);
        assert_eq!(lists(of!(r, Marching)).offsets.len(), 4);
    }
    assert!(!h.calls.iter().any(|c| c.starts_with("area")));
}

#[test]
fn a_land_building_is_tested_from_its_centre_and_a_retiring_icon_is_hidden() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_CIRCULAR_ICONS);
    let mut h = owner();
    h.unit.land_building = true;
    h.unit.tile_size = 3;
    let g = EeGfxGraphicFacts { int_param1: 1, ..facts() };
    // SAFETY (each call): as above
    {
        let _ = effect2d(EeGfxEffect3DOp::Create(None), &mut r, &g, &mut h);
        let _ = effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h);
        assert_eq!(h.calls.iter().find(|c| c.starts_with("area")).unwrap(), "area 7 13.5 21.5 3");
        let g = EeGfxGraphicFacts { icon: IconFrame::Retire, ..g };
        assert_eq!(effect2d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
    }
    assert!(!own!(r, Marching).visible);
    // without a player nothing shows
    let mut h = owner();
    h.unit.has_player = false;
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_CIRCULAR_ICONS);
    // SAFETY: as above
    {
        let _ = effect2d(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h);
        let _ = effect2d(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h);
        assert!(lists(of!(r, Marching)).offsets.is_empty());
    }
}

#[test]
fn draw_puts_each_icon_on_the_ground_fog_lit() {
    let r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_CIRCULAR_ICONS);
    let ground = |has, x, y, z| EeGfx2DPoint { has, point: Ge3DPoint { x, y, z } };
    let grounds = vec![ground(true, 2.0, 2.0, 2.0), ground(false, -4.0, 2.0, 0.0), ground(true, 1.0, 2.0, 1.0)];
    let mut x = LogRaster { fog: true, fog_value: 0.5, ..Default::default() };
    let g = EeGfxGraphicFacts { has_object: true, alpha_ref: 0.25, ..facts() };
    drawn_effect(&mut x, &r, &g, &TestPictures { grounds, ..Default::default() });
    assert_eq!(&x.calls[..5], ["alpharef 0.25", "zbuffer 2", "blend 1 0", "shading 1", "lighting White"]);
    // the icon off the map is skipped; the size 0 draws at scale 1
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("draw")).count(), 2);
    assert!(x.calls.contains(&"transform 2 2 2.05".to_string()));
    assert!(x.calls.contains(&"scale 1".to_string()));
    assert_eq!(x.calls.last().unwrap(), "draw 1");
}

#[test]
fn files_round_trip_and_a_failed_media_stops_the_load() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SQUARE_ICONS);
    *own_mut!(r, Marching) =
        EeGfxEffectMarching { angle: 1.5, speed: -0.5, count: 6, area_type: 11, ..Default::default() };
    let mut h = Host::default();
    let mut f = TypedFile::default();
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut f, SaveVersion::default(), &mut h), Ok(()));
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SQUARE_ICONS);
    own_mut!(back, Marching).area_type = 5;
    lists(of!(back, Marching)).angle = 2.0;
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut f, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(own!(back, Marching), own!(r, Marching));
    assert_eq!(lists(of!(back, Marching)).angle, 1.5);
    // a short file leaves no type
    let mut f = TypedFile { items: vec![('f', 0)], ..TypedFile::default() };
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SQUARE_ICONS);
    own_mut!(back, Marching).area_type = 5;
    assert_eq!(
        effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut f, SaveVersion::default(), &mut h),
        Err(Error::EndOfFile)
    );
    assert_eq!(own!(back, Marching).area_type, 0);
    h.media = Some(Error::NotOpen);
    let mut f = TypedFile::default();
    assert_eq!(
        effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut f, SaveVersion::default(), &mut h),
        Err(Error::NotOpen)
    );
}
