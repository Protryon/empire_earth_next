//! `texobj_tex.rs`'s tests: the golden replay (`golden_gtex.txt`: the first sequences of the scratch driver over
//! the original GETexture.cpp and traced fakes) and a few direct checks of the object.
//!
//! The replay keeps a world of the driver's objects (textures and surfaces by construction serial, two managers,
//! two screens), makes each "do" line's call on the Rust objects, and writes every line the fakes and the driver
//! would write; each must equal the golden's (pixel hashes, `#...`, aside). The fakes' random answers (a failed
//! surface creation, lock, copy or promotion) and a frame that does not fit its surface are read from the golden.

use super::*;
use crate::ge::cppobj::{testing, TextureShell};
use crate::gestate::{PixelFormatId, SurfaceType};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

const GOLDEN: &str = include_str!("golden_gtex.txt");
/// The fakes' decoded file.
const FILE: FakeFile = FakeFile;

/// `Load`'s arguments over the fake file.
fn file_load(
    description: &mut EeGeSurfaceDescription,
    create_mipmaps: bool,
    num_mip_levels_to_drop: i32,
    frame_format: u32,
) -> crate::ge::texobj::TextureLoad<'_, dyn TextureFile> {
    crate::ge::texobj::TextureLoad { file: &FILE, description, create_mipmaps, num_mip_levels_to_drop, frame_format }
}
const MANAGER_BASE: usize = 0x1000;

#[derive(Clone, Copy)]
struct Surf {
    desc: EeGeSurfaceDescription,
    screen: usize,
    next: usize,
    shift: u32,
}

struct Obj {
    surf: Option<Surf>,
    tex: Option<TextureShell>,
    refs: u32,
    alive: bool,
}

#[derive(Default)]
struct World {
    objects: BTreeMap<usize, Obj>,
    serial: usize,
    caches: [BTreeSet<usize>; 2],
    lines: Vec<String>,
    at: usize,
    side: i32,
    file: [u32; 3],
    errors: Vec<String>,
    /// The surface the last successful lock locked.
    locked: Option<usize>,
    /// The shells the textures hold for the fake's surfaces and screens, by number.
    surface_shells: BTreeMap<usize, SurfaceShell>,
    screen_shells: BTreeMap<usize, ScreenShell>,
}

thread_local! {
    static WORLD: RefCell<World> = RefCell::new(World::default());
}

fn with<R>(f: impl FnOnce(&mut World) -> R) -> R {
    WORLD.with(|w| f(&mut w.borrow_mut()))
}

/// The golden's next line without its hash.
fn peek() -> String {
    with(|w| w.lines.get(w.at).map(|l| l.split(" #").next().unwrap_or("").to_string()).unwrap_or_default())
}

/// A line the replay writes: it must be the golden's next.
fn emit(line: String) {
    with(|w| {
        let line = if w.side > 0 { format!("~{line}") } else { line };
        let want = w.lines.get(w.at).map(|l| l.split(" #").next().unwrap_or("").to_string()).unwrap_or_default();
        if want != line && w.errors.len() < 5 {
            w.errors.push(format!("line {}: want [{want}] got [{line}]", w.at));
        }
        w.at += 1;
    })
}

/// The number after `= ` in the golden's next line (the fakes' answer), or 0.
fn answer() -> isize {
    let l = peek();
    l.split(" = ").nth(1).and_then(|r| r.split(' ').next()).and_then(|r| r.parse().ok()).unwrap_or(0)
}

fn name(o: usize) -> String {
    if o == 0 {
        return "0".into();
    }
    with(|w| match w.objects.get(&o) {
        None => "?".into(),
        Some(x) => format!("{}{o}{}", if x.surf.is_some() { 'S' } else { 'T' }, if x.alive { "" } else { "+" }),
    })
}

fn bits(f: f32) -> String {
    format!("{:08x}", f.to_bits())
}

fn desc_text(d: &EeGeSurfaceDescription) -> String {
    format!(
        "{{{} {} {} {}x{} {} ml{} d{} {}{}{}}}",
        d.kind as u32,
        d.pixel_format as u32,
        d.surface_volatility,
        d.width,
        d.height,
        d.m14,
        d.mip_level_count,
        d.pixel_depth,
        d.is_3d_renderable as u8,
        d.is_transparency_enabled as u8,
        d.no_alpha as u8
    )
}

fn parse_desc(t: &str) -> EeGeSurfaceDescription {
    let t = t.trim_matches(|c| c == '{' || c == '}');
    let f: Vec<&str> = t.split(' ').collect();
    let (w, h) = f[3].split_once('x').unwrap();
    let flags = f[7].as_bytes();
    EeGeSurfaceDescription {
        kind: SurfaceType::from_u32(f[0].parse().unwrap()).unwrap(),
        pixel_format: PixelFormatId::from_u32(f[1].parse().unwrap()).unwrap(),
        surface_volatility: f[2].parse().unwrap(),
        width: w.parse().unwrap(),
        height: h.parse().unwrap(),
        m14: f[4].parse().unwrap(),
        mip_level_count: f[5][2..].parse().unwrap(),
        pixel_depth: f[6][1..].parse().unwrap(),
        is_3d_renderable: flags[0] == b'1',
        is_transparency_enabled: flags[1] == b'1',
        no_alpha: flags[2] == b'1',
    }
}

/// The fakes' surface: a chain of halving levels, each holding the next (serials in construction order).
fn new_surface(desc: EeGeSurfaceDescription, screen: usize, levels: i32) -> usize {
    let s = with(|w| {
        w.serial += 1;
        let s = w.serial;
        w.objects
            .insert(s, Obj { surf: Some(Surf { desc, screen, next: 0, shift: 0 }), tex: None, refs: 1, alive: true });
        s
    });
    if levels > 1 {
        let mut d = desc;
        d.width = if desc.width > 1 { desc.width / 2 } else { 1 };
        d.height = if desc.height > 1 { desc.height / 2 } else { 1 };
        d.mip_level_count = levels - 1;
        let next = new_surface(d, screen, levels - 1);
        with(|w| w.objects.get_mut(&s).unwrap().surf.as_mut().unwrap().next = next);
    }
    s
}

fn surf(s: usize) -> Surf {
    with(|w| w.objects[&s].surf.unwrap())
}

/// The shell a texture holds for the fake's surface `n`: a real counted surface the fake answers for by its number.
fn sh(n: usize) -> SurfaceShell {
    with(|w| *w.surface_shells.entry(n).or_insert_with(crate::ge::cppobj::testing::surface))
}

/// The shell for the fake's screen `n` (None for 0), as [`sh`].
fn scr(n: usize) -> Option<ScreenShell> {
    (n != 0).then(|| with(|w| *w.screen_shells.entry(n).or_insert_with(crate::ge::cppobj::testing::screen)))
}

/// A held surface's fake number (0 for none).
fn num(s: Option<SurfaceShell>) -> usize {
    s.map_or(0, |s| with(|w| w.surface_shells.iter().find(|&(_, &x)| x == s).map(|(&n, _)| n).expect("a fake surface")))
}

/// A held screen's fake number (0 for none).
fn screen_num(s: Option<ScreenShell>) -> usize {
    s.map_or(0, |s| with(|w| w.screen_shells.iter().find(|&(_, &x)| x == s).map(|(&n, _)| n).expect("a fake screen")))
}

fn bytes_per_row(d: &EeGeSurfaceDescription) -> u32 {
    (d.width + 1) * if d.pixel_depth == 32 { 4 } else { 2 }
}

fn surf_dereference(s: usize) {
    let gone = with(|w| {
        let o = w.objects.get_mut(&s).unwrap();
        o.refs -= 1;
        o.refs == 0
    });
    if gone {
        emit(format!("destroy {}", name(s)));
        with(|w| w.side += 1);
        let next = surf(s).next;
        with(|w| w.objects.get_mut(&s).unwrap().alive = false);
        if next != 0 {
            surf_dereference(next);
        }
        with(|w| w.side -= 1);
    }
}

fn new_texture(manager: usize) -> usize {
    let t = with(|w| {
        w.serial += 1;
        let t = w.serial;
        w.objects.insert(t, Obj { surf: None, tex: None, refs: 1, alive: true });
        t
    });
    let shell = testing::texture(EeGeTexture::new(&FAKE, t, manager));
    with(|w| w.objects.get_mut(&t).unwrap().tex = Some(shell));
    t
}

/// The live texture `t`'s object, borrowed for the caller's statement.
fn tex(t: usize) -> crate::ge::cppobj::Edit<EeGeTexture> {
    with(|w| w.objects[&t].tex).expect("a live texture").get()
}

fn base_dereference(t: usize) {
    let gone = with(|w| {
        let o = w.objects.get_mut(&t).unwrap();
        o.refs -= 1;
        o.refs == 0
    });
    if gone {
        emit(format!("destroy {}", name(t)));
        with(|w| w.side += 1);
        // a live texture of the world at its last reference
        let shell = with(|w| w.objects[&t].tex).expect("a live texture");
        shell.shared().release(&mut crate::ge::cppobj::outer_gx());
        with(|w| {
            let o = w.objects.get_mut(&t).unwrap();
            o.alive = false;
            o.tex = None;
        });
        with(|w| w.side -= 1);
    }
}

/// The live texture `t`'s object, read.
fn view<R>(t: usize, f: impl FnOnce(&EeGeTexture) -> R) -> R {
    f(&tex(t))
}

/// The live texture `t`'s object, changed.
fn change<R>(t: usize, f: impl FnOnce(&mut EeGeTexture) -> R) -> R {
    f(&mut tex(t))
}

/// A status as the driver writes it (0 for success).
fn code(r: Result<(), i32>) -> i32 {
    r.err().unwrap_or(OK)
}

fn remove_texture(manager: usize, t: usize) -> i32 {
    let m = manager - MANAGER_BASE;
    emit(format!("RemoveTexture M{m} {}", name(t)));
    if with(|w| w.caches[m - 1].remove(&t)) {
        with(|w| w.side += 1);
        base_dereference(t);
        with(|w| w.side -= 1);
        0
    } else {
        3
    }
}

/// The fakes' decoded frame (`FileFrame`): an empty one when the golden locks the surface next (the frame fits and
/// stores nothing), else one larger than any surface (refused before the lock).
fn file_frame(frame: u32) -> EeOfTextureFrame<'static> {
    emit(format!("FileFrame {frame}"));
    let size = if peek().trim_start_matches('~').starts_with("Lock ") { 0 } else { u32::MAX };
    EeOfTextureFrame { width: size, height: size, channels: 4, pixels: &[] }
}

/// The fakes' decoded file: the world's size and frame count, its frames as [`file_frame`] makes them.
struct FakeFile;

impl TextureFile for FakeFile {
    fn info(&self) -> EeOfTextureInfo {
        let [width, height, frame_count] = with(|w| w.file);
        EeOfTextureInfo { width, height, frame_count }
    }
    fn frame(&self, index: u32) -> EeOfTextureFrame<'_> {
        file_frame(index)
    }
}

fn rect(r: &GeRectangle) -> String {
    format!("({} {} {} {})", bits(r.left), bits(r.top), bits(r.right), bits(r.bottom))
}

/// The driver's fakes (GETexture's surfaces, screens, file, managers), over the thread's world.
struct Fake;

static FAKE: Fake = Fake;

impl TextureHost for Fake {
    fn surface_reference(&self, surface: SurfaceShell) {
        let surface = num(Some(surface));
        with(|w| w.objects.get_mut(&surface).unwrap().refs += 1);
    }
    fn surface_release(&self, _gx: &mut dyn Gx, surface: SurfaceShell) {
        let surface = num(Some(surface));
        surf_dereference(surface);
    }
    fn surface_screen(&self, surface: SurfaceShell) -> ScreenShell {
        let surface = num(Some(surface));
        scr(surf(surface).screen).expect("a screen")
    }
    fn surface_allocated_size(&self, surface: SurfaceShell) -> u32 {
        let surface = num(Some(surface));
        let s = surf(surface);
        let bytes = if s.desc.pixel_depth == 32 { 4 } else { 2 };
        (s.desc.width + 1) * bytes * s.desc.height + 16 + if s.next != 0 { 7 } else { 0 }
    }
    fn surface_logical_shift(&self, surface: SurfaceShell) -> u32 {
        let surface = num(Some(surface));
        surf(surface).shift
    }
    fn set_surface_logical_shift(&self, surface: SurfaceShell, shift: u32) {
        let surface = num(Some(surface));
        emit(format!("SetLogicalShift {} {shift}", name(surface)));
        with(|w| w.objects.get_mut(&surface).unwrap().surf.as_mut().unwrap().shift = shift);
    }
    fn surface_lock(&self, _gx: &mut dyn Gx, surface: SurfaceShell) -> i32 {
        let surface = num(Some(surface));
        let r = answer() as i32;
        emit(format!("Lock {} = {r}", name(surface)));
        with(|w| w.locked = (r == OK).then_some(surface));
        r
    }
    fn surface_unlock(&self, _gx: &mut dyn Gx, surface: SurfaceShell) -> i32 {
        let surface = num(Some(surface));
        let r = answer() as i32;
        emit(format!("Unlock {} = {r}", name(surface)));
        r
    }
    fn with_locked_bytes(&self, _gx: &mut dyn Gx, surface: SurfaceShell, f: &mut dyn FnMut(&mut [u8], u32)) {
        let surface = num(Some(surface));
        // a scratch image of the locked surface's size: the stored frames are empty
        let desc = surf(surface).desc;
        let bytes_per_row = bytes_per_row(&desc);
        f(&mut vec![0; bytes_per_row as usize * desc.height as usize], bytes_per_row);
    }
    fn surface_description(&self, surface: SurfaceShell) -> EeGeSurfaceDescription {
        let surface = num(Some(surface));
        surf(surface).desc
    }
    fn surface_attached(&self, surface: SurfaceShell) -> Option<SurfaceShell> {
        let surface = num(Some(surface));
        Some(surf(surface).next).filter(|&n| n != 0).map(sh)
    }
    fn surface_size(&self, surface: SurfaceShell) -> (u32, u32) {
        let surface = num(Some(surface));
        let s = surf(surface);
        (s.desc.width >> s.shift, s.desc.height >> s.shift)
    }
    fn copy_with_filter(&self, _gx: &mut dyn Gx, from: SurfaceShell, to: SurfaceShell, copy: &EeGeTexCopy) {
        let from = num(Some(from));
        let to = num(Some(to));
        emit(format!("CopyWithFilter {} {} {} {}", name(from), name(to), rect(&copy.source), rect(&copy.destination)));
    }
    fn copy_to(&self, _gx: &mut dyn Gx, from: SurfaceShell, to: SurfaceShell, copy: &EeGeTexCopy) -> i32 {
        let from = num(Some(from));
        let to = num(Some(to));
        let r = answer() as i32;
        emit(format!("CopyTo {} {} {} {} 0 = {r}", name(from), name(to), rect(&copy.source), rect(&copy.destination)));
        r
    }
    fn create_surface(
        &self,
        _gx: &mut dyn Gx,
        screen: ScreenShell,
        d: &mut EeGeSurfaceDescription,
    ) -> Result<SurfaceShell, i32> {
        let screen = screen_num(Some(screen));
        if peek().ends_with("= 8") {
            emit(format!("CreateSurface W{screen} {} = 8", desc_text(d)));
            return Err(8);
        }
        let levels = if d.kind == SurfaceType::MipMappedTexture { d.mip_level_count.min(12) } else { 1 };
        let s = new_surface(*d, screen, levels);
        emit(format!("CreateSurface W{screen} {} = 0 {}", desc_text(d), name(s)));
        Ok(sh(s))
    }
    fn texture_new(&self, manager: usize) -> usize {
        new_texture(manager)
    }
    fn texture(&self, texture: usize) -> crate::ge::cppobj::Edit<EeGeTexture> {
        // a live texture of the fake world, distinct from the caller's
        tex(texture)
    }
    fn texture_reference_count(&self, texture: usize) -> u32 {
        with(|w| w.objects[&texture].refs)
    }
    fn texture_release(&self, _gx: &mut dyn Gx, texture: usize) {
        base_dereference(texture);
    }
    fn manager_remove(&self, _gx: &mut dyn Gx, manager: usize, texture: usize) -> i32 {
        remove_texture(manager, texture)
    }
    fn manager_promote(&self, manager: usize, texture: usize) -> i32 {
        let r = answer() as i32;
        emit(format!("PromoteTexture M{} {} = {r}", manager - MANAGER_BASE, name(texture)));
        if r == 0 {
            change(texture, |t| t.set_promoted(true));
        }
        r
    }
    fn handle_created(&self, texture: usize, surface: SurfaceShell) {
        let surface = num(Some(surface));
        emit(format!("CreateHandle {} {}", name(texture), name(surface)));
    }
    fn handle_destroyed(&self, texture: usize, surface: Option<SurfaceShell>) {
        let surface = num(surface);
        emit(format!("DestroyHandle {} {}", name(texture), name(surface)));
    }
}

/// The driver's state line of a live texture (`GETextureManager::TraceTexture` in the fakes).
fn state_line(t: usize) -> String {
    let x = view(t, |x| {
        (
            *x.stage(),
            x.corner(),
            x.frame_uv_size(),
            x.frames.clone(),
            num(x.surface()),
            screen_num(x.screen()),
            x.frame_texture().unwrap_or(0),
            x.frame_format(),
        )
    });
    let (stage, corner, uv, frames, surface, screen, frame, format) = x;
    let refs = with(|w| w.objects[&t].refs);
    let (managed, data, frame_no, count, per_row, mips, drop, compressed, promoted, changed, create, pack) =
        view(t, |x| {
            (
                x.is_managed() as u8,
                x.data(),
                x.frame(),
                x.frame_count(),
                x.frames_per_row(),
                x.mip_level_count(),
                x.num_mip_levels_to_drop(),
                x.is_compressed() as u8,
                x.is_promoted() as u8,
                x.has_changed() as u8,
                x.create_mipmaps() as u8,
                x.pack(),
            )
        });
    let mut l = format!(
        "tex {} r{refs} m{managed} st[{} {} {} {} {} {} {} {}] c({} {}) ft{} d{data:x} uv{} ff{format} f{frame_no} fc{count} fpr{per_row} ml{mips} drop{drop} {compressed}{promoted}{changed}{create} pack{}/{} sur{} scr{screen} fr{}",
        name(t),
        name(stage.texture),
        stage.color_mode,
        stage.alpha_mode,
        stage.texture_addressing_mode,
        stage.min_filter_mode,
        stage.mag_filter_mode,
        stage.mip_filter_mode,
        bits(stage.mip_map_bias),
        bits(corner.u),
        bits(corner.v),
        name(frame),
        bits(uv),
        pack.0 as u8,
        pack.1,
        name(surface),
        if frames.is_some() { "" } else { "0" }
    );
    if format == 0 {
        if let Some(f) = &frames {
            for &x in f.iter().take(count as usize) {
                l += &format!(" {}", name(x.unwrap_or(0)));
            }
        }
    }
    if frame != 0 && with(|w| w.objects.get(&frame).is_some_and(|o| o.alive)) {
        let (fs, fd, (fc, fp)) = view(t, |x| (num(x.frame_surface()), x.frame_data(), x.frame_flags()));
        l += &format!(" | d{fd:x} {}{} fs{}", fc as u8, fp as u8, name(fs));
        if fs != 0 {
            let s = surf(fs);
            let (w, h) = ((s.desc.width >> s.shift) as f32, (s.desc.height >> s.shift) as f32);
            l += &format!(" fw{} fh{} pf{}", bits(w * uv), bits(h * uv), s.desc.pixel_format as u32);
        }
    }
    if surface != 0 {
        let s = surf(surface);
        l += &format!(" w{} h{}", s.desc.width >> s.shift, s.desc.height >> s.shift);
    }
    if frames.is_some() {
        let first = view(t, |x| x.frame_texture_at(0)).unwrap_or(0);
        l += &format!(" gft{} st{}", name(first), name(stage.texture));
    }
    l
}

fn live_textures() -> Vec<usize> {
    with(|w| w.objects.iter().filter(|(_, o)| o.alive && o.surf.is_none()).map(|(&k, _)| k).collect())
}

fn object(token: &str) -> usize {
    token.trim_end_matches('+')[1..].parse().unwrap()
}

/// One "do" line's call.
fn act(line: &str) {
    let f: Vec<&str> = line.split(' ').collect();
    let t = if f.len() > 2 && f[2].starts_with('T') { object(f[2]) } else { 0 };
    match f[1] {
        "New" => {
            let m: usize = f[4][1..].parse().unwrap();
            let t = new_texture(MANAGER_BASE + m);
            emit(format!("do New = {} M{m}", name(t)));
        }
        "NewFromSurface" => {
            let d = parse_desc(&f[3..11].join(" "));
            let screen: usize = f[11][1..].parse().unwrap();
            let m: usize = f[12][1..].parse().unwrap();
            let s = new_surface(d, screen, 1);
            emit(format!("do NewFromSurface {} {} W{screen} M{m}", name(s), desc_text(&d)));
            let t = new_texture(MANAGER_BASE + m);
            change(t, |x| x.construct_on_surface(sh(s)));
            emit(format!("= {}", name(t)));
            surf_dereference(s);
        }
        "Load" => {
            emit(line.to_string());
            let mut d = parse_desc(&f[3..11].join(" "));
            let screen: usize = f[11][1..].parse().unwrap();
            let mips = f[13] == "1";
            let drop: i32 = f[15].parse().unwrap();
            let format: u32 = f[17].parse().unwrap();
            let r = code(change(t, |x| {
                x.load(&mut crate::ge::cppobj::outer_gx(), file_load(&mut d, mips, drop, format), scr(screen))
            }));
            emit(format!("= {r} {}", desc_text(&d)));
        }
        "Dereference" => {
            emit(line.to_string());
            let handles = tex(t).handles();
            handles.dereference(&mut crate::ge::cppobj::outer_gx());
        }
        "Reference" => {
            emit(line.to_string());
            with(|w| w.objects.get_mut(&t).unwrap().refs += 1);
        }
        "Manage" => {
            emit(line.to_string());
            let m: usize = f[3][1..].parse().unwrap();
            with(|w| {
                w.objects.get_mut(&t).unwrap().refs += 1;
                w.caches[m - 1].insert(t);
            });
            change(t, |x| x.set_managed(true));
        }
        "SetStage" => {
            emit(line.to_string());
            let which: u32 = f[3].parse().unwrap();
            let mode: u32 = f[4].parse().unwrap();
            let setting = match which {
                0 => StageSetting::AlphaMode(mode),
                1 => StageSetting::ColorMode(mode),
                2 => StageSetting::MagFilterMode(mode),
                3 => StageSetting::MinFilterMode(mode),
                4 => StageSetting::MipFilterMode(mode),
                5 => {
                    // the driver's "bias" line follows its "do" line
                    let bias = f32::from_bits(u32::from_str_radix(peek().trim_start_matches("bias "), 16).unwrap());
                    with(|w| w.at += 1);
                    StageSetting::MipMapBias(bias)
                }
                _ => StageSetting::TextureAddressingMode(mode),
            };
            change(t, |x| x.set_stage(setting));
        }
        "SetStageTexture" => {
            emit(line.to_string());
            let other = if f[3] == "0" { 0 } else { object(f[3]) };
            change(t, |x| x.set_stage_texture(other));
        }
        "SetFrame" => {
            emit(line.to_string());
            change(t, |x| x.set_frame(f[3].parse().unwrap()));
        }
        "SetSurface" => {
            if f[3] == "same" {
                emit(line.to_string());
                let s = object(f[4]);
                let r = code(change(t, |x| x.set_surface(&mut crate::ge::cppobj::outer_gx(), sh(s))));
                emit(format!("= {r}"));
            } else {
                let d = parse_desc(&f[4..12].join(" "));
                let screen: usize = f[12][1..].parse().unwrap();
                let levels: i32 = f[14].parse().unwrap();
                let s = new_surface(d, screen, levels);
                emit(format!("do SetSurface {} {} {} W{screen} levels {levels}", name(t), name(s), desc_text(&d)));
                let r = code(change(t, |x| x.set_surface(&mut crate::ge::cppobj::outer_gx(), sh(s))));
                emit(format!("= {r}"));
                surf_dereference(s);
            }
        }
        "Lock" => {
            emit(line.to_string());
            let r = change(t, |x| x.lock(&mut crate::ge::cppobj::outer_gx()));
            let mut bpr = 0;
            if r == OK {
                change(t, |x| x.with_locked_bytes(&mut crate::ge::cppobj::outer_gx(), &mut |_, b| bpr = b));
            }
            let surface = view(t, |x| num(x.surface()));
            emit(format!("= {r} {} {bpr}", (with(|w| w.locked) == Some(surface)) as u8));
        }
        "Unlock" => {
            emit(line.to_string());
            let r = change(t, |x| x.unlock(&mut crate::ge::cppobj::outer_gx()));
            emit(format!("= {r}"));
        }
        "Recreate" => {
            emit(line.to_string());
            let r =
                code(change(t, |x| x.recreate(&mut crate::ge::cppobj::outer_gx(), scr(f[3][1..].parse().unwrap()))));
            emit(format!("= {r}"));
        }
        "SetLogicalShift" => {
            emit(line.to_string());
            change(t, |x| x.set_logical_shift(f[3].parse().unwrap()));
        }
        "GetAllocatedSize" => {
            let n = view(t, |x| x.allocated_size());
            emit(format!("do GetAllocatedSize {} = {n}", name(t)));
        }
        "Promote" => {
            emit(line.to_string());
            let handles = tex(t).handles();
            let r = code(handles.promote());
            emit(format!("= {r}"));
        }
        "Demote" => emit(line.to_string()),
        "SetData" => {
            emit(line.to_string());
            let v = usize::from_str_radix(f[3].trim_start_matches("0x").trim_start_matches("0X"), 16).unwrap();
            change(t, |x| x.set_frame_data(v));
        }
        "SetHasChanged" | "ValidateChanges" => {
            emit(line.to_string());
            change(t, |x| x.set_has_changed(f[1] == "SetHasChanged"));
        }
        "SetPack" => {
            emit(line.to_string());
            change(t, |x| {
                x.set_pack(f[3] != "0", f[4].parse().unwrap());
                x.set_num_mip_levels_to_drop(f[5].parse().unwrap());
            });
        }
        "HoldFrame" => {
            emit(line.to_string());
            with(|w| w.objects.get_mut(&object(f[3])).unwrap().refs += 1);
        }
        "ManagerRemove" => {
            emit(line.to_string());
            let m: usize = f[2][1..].parse().unwrap();
            remove_texture(MANAGER_BASE + m, object(f[3]));
        }
        other => panic!("unknown action {other}"),
    }
}

/// Replays one sequence; its errors.
fn replay(lines: Vec<String>) -> Vec<String> {
    with(|w| *w = World { lines, ..World::default() });
    loop {
        let (at, n) = with(|w| (w.at, w.lines.len()));
        if at >= n || with(|w| !w.errors.is_empty()) {
            break;
        }
        let l = peek();
        if let Some(rest) = l.strip_prefix("file ") {
            let f: Vec<&str> = rest.split(' ').collect();
            let (w, h) = f[0].split_once('x').unwrap();
            let file = [w.parse().unwrap(), h.parse().unwrap(), f[2].parse().unwrap()];
            with(|x| {
                x.file = file;
                x.at += 1;
            });
        } else if l == "end" {
            with(|x| x.at += 1);
        } else if l.starts_with("tex ") {
            for t in live_textures() {
                emit(state_line(t));
            }
        } else if l.starts_with("left ") {
            let live = with(|w| w.objects.values().filter(|o| o.alive).count());
            emit(format!("left {live}"));
        } else if l.starts_with("do ") {
            act(&l);
        } else {
            let at = with(|w| w.at);
            with(|w| w.errors.push(format!("line {at}: unexpected [{l}]")));
        }
    }
    with(|w| std::mem::take(&mut w.errors))
}

fn sequences() -> Vec<Vec<String>> {
    let mut out: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for l in GOLDEN.lines() {
        let (s, rest) = l.split_once("| ").unwrap();
        out.entry(s.parse().unwrap()).or_default().push(rest.to_string());
    }
    out.into_values().collect()
}

#[test]
fn the_golden_sequences_replay_line_for_line() {
    let seqs = sequences();
    assert!(seqs.len() >= 20);
    let mut lines = 0;
    for (i, s) in seqs.into_iter().enumerate() {
        lines += s.len();
        let errors = replay(s);
        assert!(errors.is_empty(), "sequence {i}: {errors:?}");
    }
    assert!(lines > 1000);
}

#[test]
fn the_replay_fails_on_a_changed_line() {
    let mut s = sequences().swap_remove(0);
    let k = s.iter().position(|l| l.starts_with("tex ")).unwrap();
    s[k] = s[k].replace(" r1 ", " r9 ");
    assert!(!replay(s).is_empty());
}

#[test]
fn a_new_texture_is_one_frame_with_point_filtering_and_clamped_addressing() {
    with(|w| *w = World::default());
    let t = new_texture(MANAGER_BASE + 1);
    view(t, |x| {
        let stage = *x.stage();
        assert_eq!(stage.texture, t);
        assert_eq!((stage.color_mode, stage.alpha_mode), (STAGE_OP_TEXTURE, STAGE_OP_TEXTURE));
        assert_eq!((stage.min_filter_mode, stage.mag_filter_mode, stage.mip_filter_mode), (0, 0, 1));
        assert_eq!(x.frame_texture(), Some(t));
        assert_eq!((x.frame_format(), x.frame_count()), (1, 1));
        assert!(x.has_changed());
        assert_eq!(x.manager(), MANAGER_BASE + 1);
        assert!(x.frames.is_none());
        assert_eq!(x.frame_texture_at(3), None);
        assert_eq!(x.frame_uv_size(), 1.0);
    });
}

#[test]
fn a_grid_frame_moves_the_corner_and_a_stage_setter_marks_only_a_change() {
    with(|w| *w = World { lines: vec![String::new(); 64], ..World::default() });
    let t = new_texture(MANAGER_BASE + 1);
    change(t, |x| {
        x.frames_per_row = 2;
        x.set_frame(3);
        assert_eq!(x.corner(), EeGeTexCoord { u: 0.5, v: 0.5 });
        x.set_has_changed(false);
        x.set_stage(StageSetting::AlphaMode(STAGE_OP_TEXTURE));
        assert!(!x.has_changed());
        x.set_stage(StageSetting::AlphaMode(4));
        assert!(x.has_changed());
        assert_eq!(x.stage().alpha_mode, 4);
    });
}

/// A world without a golden: the lines written are not checked.
fn quiet_world() {
    with(|w| *w = World { lines: vec![String::new(); 4096], ..World::default() });
}

#[test]
fn texture_edits_reject_a_second_edit_and_final_release() {
    quiet_world();
    let t = new_texture(MANAGER_BASE + 1);
    let shell = with(|w| w.objects[&t].tex).unwrap();
    let guard = shell.get();
    assert!(std::panic::catch_unwind(|| shell.get()).is_err());
    assert!(std::panic::catch_unwind(|| shell.shared().release(&mut crate::ge::cppobj::outer_gx())).is_err());
    assert_eq!(shell.shared().count(), 1);
    drop(guard);
    base_dereference(t);
    assert!(std::panic::catch_unwind(|| shell.get()).is_err());
}

/// A frame-format-0 texture of two frames (the texture and one frame texture).
fn two_frames() -> (usize, usize) {
    let t = new_texture(MANAGER_BASE + 1);
    let f = new_texture(MANAGER_BASE + 1);
    tex(t).frame_format = 0;
    tex(t).frame_count = 2;
    tex(t).frames = Some(vec![Some(t), Some(f)]);
    (t, f)
}

#[test]
fn the_destructor_releases_the_frames_through_the_base_reference_count() {
    quiet_world();
    let (t, f) = two_frames();
    // GETexture::Dereference would keep a frame at one reference; the destructor's base release frees it
    base_dereference(t);
    assert!(!with(|w| w.objects[&f].alive));
}

#[test]
fn a_stage_setter_marks_only_the_frames_it_changes() {
    quiet_world();
    let (t, f) = two_frames();
    tex(f).stage.alpha_mode = 4;
    tex(t).has_changed = false;
    tex(f).has_changed = false;
    change(t, |x| x.set_stage(StageSetting::AlphaMode(4)));
    assert_eq!((view(t, |x| x.has_changed()), view(f, |x| x.has_changed())), (true, false));
}

#[test]
fn a_texture_pack_texture_keeps_mip_filtering_only_with_mip_levels() {
    quiet_world();
    let d = EeGeSurfaceDescription {
        kind: SurfaceType::Texture,
        width: 8,
        height: 8,
        pixel_depth: 32,
        ..Default::default()
    };
    let s = new_surface(d, 1, 1);
    with(|w| w.objects.get_mut(&s).unwrap().surf.as_mut().unwrap().shift = 1);
    let t = new_texture(MANAGER_BASE + 1);
    change(t, |x| {
        x.construct_on_surface(sh(s));
        x.set_stage(StageSetting::MipFilterMode(texture::MIP_FILTER_NONE));
        assert_eq!(x.stage().mip_filter_mode, texture::MIP_FILTER_NONE);
        x.create_mipmaps = true;
        x.set_stage(StageSetting::MipFilterMode(texture::MIP_FILTER_NONE));
        assert_eq!(x.stage().mip_filter_mode, texture::MIP_FILTER_POINT);
    });
}

/// R4.5b step 2: the renderer texture a GE texture resolved to is kept (positive only) while its frames change: the
/// frame is the renderer's to pick (`SetFrame` no longer drops it); a reload marks it stale, keeping the id its
/// materials hold so its frames are made again into it.
#[test]
fn the_renderers_frame_loads_are_the_loaded_textures_facts() {
    use crate::renderer::texture_files::{frame_loads, TexturePack, TextureRequest};
    use crate::renderer::textures::TextureLoad;

    quiet_world();
    for (pixel_depth, has_alpha, mip_maps, drop) in [(32, false, true, 1), (16, true, false, 0), (32, true, true, 2)] {
        let t = new_texture(MANAGER_BASE + 1);
        with(|w| w.file = [8, 8, 3]);
        let (_, _, no_alpha) = crate::ge::managers::surface_format(pixel_depth, has_alpha);
        let mut d = EeGeSurfaceDescription { kind: SurfaceType::Texture, pixel_depth, no_alpha, ..Default::default() };
        let _ = change(t, |x| {
            x.load(&mut crate::ge::cppobj::outer_gx(), file_load(&mut d, mip_maps, drop, 0), scr(usize::MAX))
        });
        // as the renderer read them (the GE texture's facts, before R4.5b step 5)
        let load = |x: &EeGeTexture| TextureLoad {
            drop_levels: x.num_mip_levels_to_drop(),
            mip_maps: x.create_mipmaps(),
            opaque: x.no_alpha(),
        };
        let count = view(t, |x| x.frame_count());
        let facts = (0..count)
            .map(|i| {
                let f = view(t, |x| x.frame_texture_at(i)).unwrap_or(0);
                let file = if i == 0 { "textures\\x".to_owned() } else { format!("textures\\x@{i}") };
                (file, view(if f != 0 { f } else { t }, load))
            })
            .collect::<Vec<_>>();
        let request =
            TextureRequest { pixel_depth, has_alpha, mip_maps, drop_levels: drop, frame_format: 0, use_pack: true };
        assert_eq!(
            frame_loads("textures\\x", &request, &TexturePack::default(), false, 3),
            facts,
            "{pixel_depth} {drop}"
        );
    }
}
