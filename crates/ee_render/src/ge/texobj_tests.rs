//! The texture manager's golden replay (`golden_texman.txt`): sequences of calls recorded by a C++ driver over the
//! original GETextureManager.cpp with traced fakes of the objects it calls (the lock, the paths, the textures and
//! their surfaces and frames, the file lookup), replayed here on the Rust object through a mock host that must make
//! the trace's calls in its order. The line kinds are those of the model manager's replay (retired with the model
//! manager, R4.5b step 6); a texture's fields the original read or
//! wrote directly are a world the lines keep (`~tex` after a load, `~surf` for a surface), checked against the
//! driver's `state` lines after every call.

use super::*;
use crate::ge::cppobj::testing;
use std::cell::RefCell;
use std::collections::BTreeMap as Map;

// ---- the trace's tokens (were the model manager's replay's, shared)

/// A trace token's object (`M5`: the letter in the high bits, the number in the low ones; `0`: none).
fn id(tok: &[u8]) -> usize {
    if tok == b"0" {
        return 0;
    }
    let n: usize = std::str::from_utf8(&tok[1..]).unwrap().parse().unwrap();
    ((tok[0] as usize) << 32) | n
}

/// The replay's screen `v` (None for 0) as the shell the manager holds: a real screen record the mock answers for by
/// its token.
fn screen_of(v: usize) -> Option<ScreenShell> {
    (v != 0).then(|| SHELLS.with_borrow_mut(|(screens, _)| *screens.entry(v).or_insert_with(testing::screen)))
}

/// The replay's surface `v`, as [`screen_of`]: a real counted surface.
fn surface_of(v: usize) -> SurfaceShell {
    SHELLS.with_borrow_mut(|(_, surfaces)| *surfaces.entry(v).or_insert_with(testing::surface))
}

/// A held screen's token (0 for none).
fn screen_id(s: Option<ScreenShell>) -> usize {
    s.map_or(0, |s| {
        SHELLS.with_borrow(|(screens, _)| screens.iter().find(|&(_, &x)| x == s).map(|(&v, _)| v)).expect("a screen")
    })
}

/// A surface's token.
fn surface_id(s: SurfaceShell) -> usize {
    SHELLS.with_borrow(|(_, surfaces)| surfaces.iter().find(|&(_, &x)| x == s).map(|(&v, _)| v)).expect("a surface")
}

/// The trace token of an object.
fn tok(v: usize) -> Vec<u8> {
    if v == 0 {
        return b"0".to_vec();
    }
    let mut s = vec![(v >> 32) as u8];
    s.extend_from_slice((v & 0xffff_ffff).to_string().as_bytes());
    s
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// The bracketed name of a line and the tokens around it.
fn split_named(line: &[u8]) -> (Vec<&[u8]>, Vec<u8>, Vec<&[u8]>) {
    let open = line.iter().position(|&c| c == b'[').unwrap();
    let close = line.iter().rposition(|&c| c == b']').unwrap();
    let before = line[..open].split(|&c| c == b' ').filter(|t| !t.is_empty()).collect();
    let after = line[close + 1..].split(|&c| c == b' ').filter(|t| !t.is_empty()).collect();
    (before, line[open + 1..close].to_vec(), after)
}

fn num(t: &[u8]) -> i64 {
    std::str::from_utf8(t).unwrap().parse().unwrap()
}

fn sequences(golden: &[u8]) -> Vec<(usize, Vec<Vec<u8>>)> {
    let mut out: Vec<(usize, Vec<Vec<u8>>)> = Vec::new();
    for line in golden.split(|&c| c == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if let Some(n) = line.strip_prefix(b"seq ") {
            out.push((num(n) as usize, Vec::new()));
        } else if !line.is_empty() {
            out.last_mut().unwrap().1.push(line.to_vec());
        }
    }
    out
}

#[derive(Clone, Default)]
struct Tex {
    refs: i64,
    managed: bool,
    pack: bool,
    pack_mips: i64,
    drop: u64,
    shift: u64,
    promoted: bool,
    /// alpha, color, mag, min, mip, bias bits, addressing (`EeGeTexStage` order less one)
    stage: [u64; 7],
    frame_format: u64,
    count: u64,
    mips: bool,
    alloc: u64,
    surface: usize,
    frames: Vec<usize>,
}

#[derive(Default)]
struct World {
    tex: Map<usize, Tex>,
    /// format, depth, volatility, 3D, transparency
    surf: Map<usize, [u64; 5]>,
    depth: Map<usize, i64>,
    paths: Map<usize, i64>,
    locks: i64,
    files: i64,
    dumps: Map<usize, Vec<u8>>,
}

struct Replay {
    lines: Vec<Vec<u8>>,
    at: usize,
    world: World,
    last_dump: usize,
    /// The driver's texture pack (`ext pack`), carried from sequence to sequence as the original's statics were;
    /// the manager loads through it from its next call.
    pack: TexturePack,
}

thread_local! {
    /// The replay the mock host serves (the one running on this thread), and its manager (made by its `new` call,
    /// freed by its `free` call). The manager is re-entered from its own calls out, as the C++ driver's fakes did
    /// (a texture's load or dereference calling it again), so it is reached by its pointer.
    static REPLAY: RefCell<(Option<Replay>, *mut EeGeTextureManager<Mock>)> =
        const { RefCell::new((None, std::ptr::null_mut())) };
    /// The shells the manager holds for the replay's screens and surfaces, by token.
    static SHELLS: RefCell<(Map<usize, ScreenShell>, Map<usize, SurfaceShell>)> = RefCell::default();
}

/// `f` on the running replay (no call into the manager is made while it runs).
fn replay<R>(f: impl FnOnce(&mut Replay) -> R) -> R {
    REPLAY.with_borrow_mut(|(replay, _)| f(replay.as_mut().expect("a running replay")))
}

/// The replay's manager, re-entered from its own calls out (the driver's nested calls).
fn manager<'a>() -> &'a mut EeGeTextureManager<Mock> {
    let manager = REPLAY.with_borrow(|(_, manager)| *manager);
    assert!(!manager.is_null(), "a made manager");
    // SAFETY: the manager `new` leaked, live until `free`; the driver's calls reach it one statement at a time, a
    // nested call only inside the trace line that made it
    unsafe { &mut *manager }
}

fn words(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&c| c == b' ').collect()
}

fn unum(t: &[u8]) -> u64 {
    std::str::from_utf8(t).unwrap().parse().unwrap()
}

fn desc_text(d: &EeGeSurfaceDescription) -> Vec<u8> {
    format!(
        "{},{},{},{},{},{}",
        d.pixel_format as u32,
        d.surface_volatility,
        d.pixel_depth,
        d.is_3d_renderable as u8,
        d.is_transparency_enabled as u8,
        d.no_alpha as u8
    )
    .into_bytes()
}

fn new_tex(frames: usize) -> Tex {
    Tex { refs: 1, count: 1, frames: vec![frames], ..Tex::default() }
}

impl Replay {
    fn peek(&self) -> &[u8] {
        self.lines.get(self.at).map_or(b"", |l| l.as_slice())
    }

    fn fail(&self, what: &str) -> ! {
        let around: Vec<String> = self.lines[self.at.saturating_sub(8)..(self.at + 3).min(self.lines.len())]
            .iter()
            .map(|l| String::from_utf8_lossy(l).into_owned())
            .collect();
        panic!("{what} at line {} of the sequence:\n{}", self.at, around.join("\n"));
    }

    fn t(&mut self, x: usize) -> &mut Tex {
        self.world.tex.get_mut(&x).unwrap_or_else(|| panic!("no texture {}", String::from_utf8_lossy(&tok(x))))
    }

    /// The world's part of a line.
    fn apply(&mut self, line: &[u8]) {
        let line = line.strip_prefix(b"~").unwrap_or(line);
        let t = words(line);
        match t[0] {
            b"TexNew" => {
                self.world.tex.insert(id(t[1]), new_tex(id(t[1])));
            }
            b"TexNewFromSurface" => {
                let mut x = new_tex(id(t[1]));
                x.surface = id(t[2]);
                self.world.tex.insert(id(t[1]), x);
            }
            b"tex" => {
                let x = id(t[1]);
                let e = self.world.tex.entry(x).or_insert_with(|| new_tex(x));
                e.frame_format = unum(t[3]);
                e.count = unum(t[5]);
                e.drop = unum(t[7]);
                e.mips = t[9] == b"1";
                e.alloc = unum(t[11]);
                e.surface = id(t[13]);
                let st: Vec<&[u8]> = t[15].split(|&c| c == b',').collect();
                for (i, v) in st.iter().enumerate() {
                    e.stage[i] = if i == 5 {
                        u64::from_str_radix(std::str::from_utf8(v).unwrap(), 16).unwrap()
                    } else {
                        unum(v)
                    };
                }
                e.frames = t[17..].iter().map(|f| id(f)).collect();
            }
            b"surf" => {
                let v = [unum(t[2]), unum(t[3]), unum(t[4]), unum(t[5]), unum(t[6])];
                self.world.surf.insert(id(t[1]), v);
            }
            b"Reference" => self.t(id(t[1])).refs += 1,
            b"BaseDereference" => self.t(id(t[1])).refs -= 1,
            b"destroy" => {
                self.world.tex.remove(&id(t[1]));
            }
            b"TexSetStage" => {
                let i = unum(t[2]) as usize - 1;
                let v = unum(t[3]);
                self.t(id(t[1])).stage[i] = v;
            }
            b"TexSetPromoted" => self.t(id(t[1])).promoted = t[2] == b"1",
            b"TexSetLogicalShift" => self.t(id(t[1])).shift = unum(t[2]),
            b"ext" => match t[1] {
                b"ref" => self.t(id(t[2])).refs += 1,
                b"deref" => self.t(id(t[2])).refs -= 1,
                b"made" => managers::set_texture_number_for_test(unum(t[2]) as u32),
                b"pack" => {
                    let (_, dir, after) = split_named(line);
                    let dir = if dir == b"(null)" { Vec::new() } else { dir };
                    let (s, m) = (num(after[0]) as i32, num(after[1]) as i32);
                    self.pack.set(&dir, s, m);
                }
                _ => {}
            },
            b"LockEnter" => *self.world.depth.entry(id(t[1])).or_default() += 1,
            b"LockLeave" => *self.world.depth.entry(id(t[1])).or_default() -= 1,
            b"LockCreate" => self.world.locks += 1,
            b"LockDestroy" => self.world.locks -= 1,
            b"PathReference" => *self.world.paths.entry(id(t[1])).or_insert(1) += 1,
            b"PathDereference" => *self.world.paths.entry(id(t[1])).or_insert(1) -= 1,
            b"TexFindFile" if line.ends_with(b"= 2") => {}
            b"TexFindFile" => self.world.files += 1,
            b"TexFreeFile" => self.world.files -= 1,
            _ => {}
        }
    }

    fn take(&mut self) {
        let line = self.peek().to_vec();
        self.apply(&line);
        self.at += 1;
        self.sides();
    }

    /// The fakes' own lines (`~`).
    fn sides(&mut self) {
        while self.peek().starts_with(b"~") {
            let side = self.peek().to_vec();
            self.apply(&side);
            self.at += 1;
        }
    }

    fn expect(&mut self, want: &[u8]) {
        if self.peek() != want {
            self.fail(&format!("expected `{}`", String::from_utf8_lossy(want)));
        }
        self.take();
    }

    fn expect_answer(&mut self, want: &[u8]) -> Vec<Vec<u8>> {
        let line = self.peek().to_vec();
        let prefix = cat(&[want, b" = "]);
        if !line.starts_with(&prefix) {
            self.fail(&format!("expected `{} = ...`", String::from_utf8_lossy(want)));
        }
        self.take();
        line[prefix.len()..].split(|&c| c == b' ').map(|t| t.to_vec()).collect()
    }

    /// A line naming a new object (`TexNew X5 G`): the object.
    fn expect_new(&mut self, kind: &[u8], args: &[&[u8]]) -> usize {
        let line = self.peek().to_vec();
        let t = words(&line);
        if t.len() != args.len() + 2 || t[0] != kind || t[2..] != *args {
            self.fail(&format!("expected {}", String::from_utf8_lossy(kind)));
        }
        let x = id(t[1]);
        self.take();
        x
    }

    fn description(t: &[&[u8]]) -> EeGeTextureDescription {
        EeGeTextureDescription {
            surface_volatility: unum(t[0]) as u32,
            frame_format: unum(t[1]) as u32,
            pixel_depth: unum(t[2]) as u32,
            num_mip_levels_to_drop: num(t[3]) as i32,
            is_3d_renderable: t[4] == b"1",
            is_transparency_enabled: t[5] == b"1",
            has_alpha: t[6] == b"1",
            create_mipmaps: t[7] == b"1",
            use_texture_pack: t[8] == b"1",
        }
    }

    fn state_line(&self, x: usize, e: &Tex) -> Vec<u8> {
        let s = e.stage;
        cat(&[
            b"state ",
            &tok(x),
            format!(
                " r {} m {} p {} pm {} d {} sh {} pr {} st {},{},{},{},{},{:08x},{}",
                e.refs,
                e.managed as u8,
                e.pack as u8,
                e.pack_mips,
                e.drop,
                e.shift,
                e.promoted as u8,
                s[0],
                s[1],
                s[2],
                s[3],
                s[4],
                s[5],
                s[6]
            )
            .as_bytes(),
        ])
    }

    /// The sequence's next line other than a call: true at its end.
    fn step(&mut self) -> bool {
        let line = self.peek().to_vec();
        if line.starts_with(b"state ") {
            // the driver's states, every live texture in id order
            let states: Vec<Vec<u8>> = self.world.tex.iter().map(|(x, e)| self.state_line(*x, e)).collect();
            for s in states {
                if self.peek() != s.as_slice() {
                    self.fail(&format!("expected `{}`", String::from_utf8_lossy(&s)));
                }
                self.at += 1;
            }
            // the next block (a call that traced nothing) starts again at the first texture
            let first = states_first(&self.world);
            if self.peek().starts_with(b"state ") && Some(words(self.peek())[1].to_vec()) != first {
                self.fail("a texture the world does not have");
            }
        } else if let Some(text) = line.strip_prefix(b"file ") {
            let got = self.world.dumps.remove(&self.last_dump).unwrap_or_default();
            let got: Vec<u8> = got.iter().map(|&c| if c == b'\n' { b'|' } else { c }).collect();
            if got != text {
                self.fail("a different dump");
            }
            self.at += 1;
        } else if line.starts_with(b"end ") {
            let w = &self.world;
            let paths: Vec<String> = (1..=3)
                .map(|i| w.paths.get(&id(format!("P{i}").as_bytes())).copied().unwrap_or(1).to_string())
                .collect();
            let want =
                format!("end textures {} paths {} locks {} files {}", w.tex.len(), paths.join(" "), w.locks, w.files);
            if line != want.as_bytes() {
                self.fail(&format!("expected `{want}`"));
            }
            return true;
        } else {
            // the driver's own actions and what the fakes did for them (a texture released by its holder)
            self.take();
        }
        false
    }
}

/// The driver's nested calls (a fake that called the manager again).
fn nested() {
    while replay(|r| r.peek().starts_with(b"call ")) {
        call();
    }
}

/// The fake texture's `Load`: the trace's line, its nested calls, then its result.
fn replay_load(obj: usize, l: TextureLoad<'_, usize>, screen: usize) -> i32 {
    let o = tok(obj);
    let d = l.description;
    let want = cat(&[
        b"TexLoad ",
        &o,
        b" ",
        &tok(*l.file),
        b" ",
        &tok(screen),
        format!(" mips {} drop {} ff {} desc ", l.create_mipmaps as u8, l.num_mip_levels_to_drop, l.frame_format)
            .as_bytes(),
        &desc_text(d),
    ]);
    replay(|r| r.expect(&want));
    nested();
    replay(|r| {
        r.sides();
        let line = r.peek().to_vec();
        let t = words(&line);
        if t.len() != 4 || t[0] != b"=>" || t[2] != b"desc" {
            r.fail("expected the load's result");
        }
        let v: Vec<u64> = t[3].split(|&c| c == b',').map(unum).collect();
        d.pixel_format = PixelFormatId::from_u32(v[0] as u32).unwrap();
        d.surface_volatility = v[1] as u32;
        d.pixel_depth = v[2] as u32;
        d.is_3d_renderable = v[3] != 0;
        d.is_transparency_enabled = v[4] != 0;
        d.no_alpha = v[5] != 0;
        r.take();
        num(t[1]) as i32
    })
}

/// One of the driver's calls on the manager and its `ret` line.
fn call() {
    let line = replay(|r| {
        let line = r.peek().to_vec();
        r.take();
        line
    });
    let t = words(&line);
    if t[1] == b"new" {
        let pack = replay(|r| r.pack.clone());
        // the textures know their manager by a number (the replay's one manager)
        let made = Box::into_raw(EeGeTextureManager::new(&MOCK, Some(1), MockPath::of(t[2]).as_ref(), pack));
        REPLAY.with_borrow_mut(|(_, manager)| *manager = made);
        replay(|r| r.expect(b"ret"));
        return;
    }
    let m = manager();
    m.pack_mut().clone_from(&replay(|r| r.pack.clone()));
    let code = |r: Result<(), i32>| r.err().unwrap_or(OK).to_string().into_bytes();
    let ret: Vec<u8> = match t[1] {
        b"free" => {
            let made = REPLAY.with_borrow_mut(|(_, manager)| std::mem::replace(manager, std::ptr::null_mut()));
            // SAFETY: the box `new` leaked, at its last use
            unsafe { Box::from_raw(made) }.destroy(&mut crate::ge::cppobj::outer_gx());
            Vec::new()
        }
        b"load" | b"reload" => {
            let (_, name, after) = split_named(&line);
            let d = Replay::description(&after);
            if t[1] == b"load" {
                tok(m.load(&mut crate::ge::cppobj::outer_gx(), &name, &d).unwrap_or(0))
            } else {
                code(m.reload(&mut crate::ge::cppobj::outer_gx(), &name, &d))
            }
        }
        b"make" => tok(m.make(surface_of(id(t[2])))),
        b"promote" => {
            m.promote(id(t[2]));
            b"0".to_vec()
        }
        b"refresh_all" => code(m.refresh_all(&mut crate::ge::cppobj::outer_gx())),
        b"remove" => code(m.remove(&mut crate::ge::cppobj::outer_gx(), id(t[2]))),
        b"remove_all" => code(m.remove_all(&mut crate::ge::cppobj::outer_gx())),
        b"set_path" => {
            m.set_path(MockPath::of(t[2]).as_ref());
            Vec::new()
        }
        b"update_mip" => {
            m.update_mip_filter(unum(t[2]) as u32);
            Vec::new()
        }
        b"dump" => {
            replay(|r| r.last_dump = id(t[2]));
            m.dump(id(t[2]));
            Vec::new()
        }
        b"footprint" => m.footprint().to_string().into_bytes(),
        b"count" => m.count().to_string().into_bytes(),
        b"screen" => tok(screen_id(m.screen())),
        b"path" => tok(m.texture_path().map_or(0, |path| path.id)),
        b"at" => tok(m.texture_at(unum(t[2]) as usize).unwrap_or(0)),
        b"set_screen" => {
            m.set_screen(screen_of(id(t[2])));
            Vec::new()
        }
        _ => replay(|r| r.fail("an unknown call")),
    };
    let want = if ret.is_empty() { b"ret".to_vec() } else { cat(&[b"ret ", &ret]) };
    replay(|r| r.expect(&want));
}

/// A sequence of the driver's: its calls, the states and dumps it wrote, its end.
fn sequence() {
    loop {
        if replay(|r| r.peek().starts_with(b"call ")) {
            call();
        } else if replay(Replay::step) {
            return;
        }
    }
}

/// The first live texture's token (a state block's first line).
fn states_first(w: &World) -> Option<Vec<u8>> {
    w.tex.keys().next().map(|&x| tok(x))
}

/// The traced fakes of the driver: each call out of the manager is the trace's next line (or a world read).
struct Mock;

/// A traced path: the trace's token. The manager's clone is `PathReference`, the drop of that clone
/// `PathDereference`; the replay's own value (`held` false) is neither.
struct MockPath {
    id: usize,
    held: bool,
}

impl MockPath {
    /// The trace's path token (`0`: none).
    fn of(token: &[u8]) -> Option<MockPath> {
        let id = id(token);
        (id != 0).then_some(MockPath { id, held: false })
    }
}

impl Clone for MockPath {
    fn clone(&self) -> Self {
        replay(|r| r.expect(&cat(&[b"PathReference ", &tok(self.id)])));
        MockPath { id: self.id, held: true }
    }
}

impl Drop for MockPath {
    fn drop(&mut self) {
        if self.held {
            replay(|r| r.expect(&cat(&[b"PathDereference ", &tok(self.id)])));
        }
    }
}

static MOCK: Mock = Mock;

/// The stage setting's index in the trace (`EeGeTexStage`: alpha 1 .. addressing 7) and its value (the bias's bits).
fn stage_index(setting: StageSetting) -> (usize, u32) {
    match setting {
        StageSetting::AlphaMode(v) => (1, v),
        StageSetting::ColorMode(v) => (2, v),
        StageSetting::MagFilterMode(v) => (3, v),
        StageSetting::MinFilterMode(v) => (4, v),
        StageSetting::MipFilterMode(v) => (5, v),
        StageSetting::MipMapBias(v) => (6, v.to_bits()),
        StageSetting::TextureAddressingMode(v) => (7, v),
    }
}

impl ManagerHost for Mock {
    type Manager = usize;
    type Texture = usize;

    type Lock = usize;
    type File = usize;

    fn lock_create(&self) -> usize {
        id(&replay(|r| r.expect_answer(b"LockCreate"))[0])
    }
    fn lock_destroy(&self, &lock: &usize) {
        replay(|r| {
            let d = r.world.depth.get(&lock).copied().unwrap_or(0).to_string();
            r.expect(&cat(&[b"LockDestroy ", &tok(lock), b" depth ", d.as_bytes()]));
        });
    }
    fn lock_enter(&self, &lock: &usize) {
        replay(|r| r.expect(&cat(&[b"LockEnter ", &tok(lock)])));
    }
    fn lock_leave(&self, &lock: &usize) {
        replay(|r| r.expect(&cat(&[b"LockLeave ", &tok(lock)])));
    }
    type Path = MockPath;
    type DumpFile = usize;

    fn dump_text(&self, file: usize, text: &[u8]) {
        replay(|r| r.world.dumps.entry(file).or_default().extend_from_slice(text));
    }
    fn find_file(&self, path: Option<&MockPath>, name: &[u8]) -> Result<usize, FindError> {
        let path = path.map_or(0, |path| path.id);
        let r = replay(|r| r.expect_answer(&cat(&[b"TexFindFile ", &tok(path), b" [", name, b"]"])));
        // The golden's statuses: 0, else a missing file.
        match num(&r[0]) as i32 {
            OK => Ok(id(&r[1])),
            _ => Err(FindError::NotFound),
        }
    }
    fn free_file(&self, file: usize) {
        replay(|r| r.expect(&cat(&[b"TexFreeFile ", &tok(file)])));
    }
    fn texture_new(&self, _manager: usize) -> usize {
        replay(|r| r.expect_new(b"TexNew", &[b"G"]))
    }
    fn texture_new_on_surface(&self, _manager: usize, surface: SurfaceShell) -> usize {
        let surface = surface_id(surface);
        replay(|r| r.expect_new(b"TexNewFromSurface", &[&tok(surface), b"G"]))
    }
    fn texture_reference_count(&self, texture: usize) -> u32 {
        replay(|r| r.t(texture).refs as u32)
    }
    fn texture_reference(&self, texture: usize) {
        replay(|r| r.expect(&cat(&[b"Reference ", &tok(texture)])));
    }
    fn texture_release(&self, _gx: &mut dyn Gx, texture: usize) {
        replay(|r| r.expect(&cat(&[b"BaseDereference ", &tok(texture)])));
    }
    fn texture_dereference(&self, _gx: &mut dyn Gx, texture: usize) {
        replay(|r| r.expect(&cat(&[b"TexDereference ", &tok(texture)])));
        nested();
    }
    fn texture_load(
        &self,
        _gx: &mut dyn Gx,
        texture: usize,
        load: TextureLoad<'_, usize>,
        screen: Option<ScreenShell>,
    ) -> i32 {
        replay_load(texture, load, screen_id(screen))
    }
    fn texture_facts(&self, texture: usize) -> TextureFacts {
        let x = replay(|r| r.t(texture).clone());
        TextureFacts {
            from_pack: x.pack,
            pack_mip_levels: x.pack_mips as i32,
            drop: x.drop as u32,
            create_mipmaps: x.mips,
            frame_format: x.frame_format as u32,
            frame_count: x.count as u32,
        }
    }
    fn set_texture_pack(&self, texture: usize, from_pack: bool, levels: i32) {
        replay(|r| {
            let x = r.t(texture);
            x.pack = from_pack;
            x.pack_mips = levels as i64;
        });
    }
    fn set_texture_drop(&self, texture: usize, drop: u32) {
        replay(|r| r.t(texture).drop = drop as u64);
    }
    fn set_texture_managed(&self, texture: usize) {
        replay(|r| r.t(texture).managed = true);
    }
    fn set_texture_promoted(&self, texture: usize) {
        replay(|r| r.expect(&cat(&[b"TexSetPromoted ", &tok(texture), b" 1"])));
    }
    fn set_texture_logical_shift(&self, texture: usize, shift: u32) {
        replay(|r| r.expect(&cat(&[b"TexSetLogicalShift ", &tok(texture), b" ", shift.to_string().as_bytes()])));
    }
    fn texture_stage(&self, texture: usize) -> TextureStage {
        let s = replay(|r| r.t(texture).stage);
        TextureStage {
            texture: 0,
            alpha_mode: s[0] as u32,
            color_mode: s[1] as u32,
            mag_filter_mode: s[2] as u32,
            min_filter_mode: s[3] as u32,
            mip_filter_mode: s[4] as u32,
            mip_map_bias: f32::from_bits(s[5] as u32),
            texture_addressing_mode: s[6] as u32,
        }
    }
    fn set_texture_stage(&self, texture: usize, setting: StageSetting) {
        let (index, value) = stage_index(setting);
        replay(|r| {
            r.expect(&cat(&[
                b"TexSetStage ",
                &tok(texture),
                b" ",
                index.to_string().as_bytes(),
                b" ",
                value.to_string().as_bytes(),
                b" -1",
            ]))
        });
    }
    fn texture_frame(&self, texture: usize, frame: u32) -> Option<usize> {
        let x = replay(|r| r.t(texture).clone());
        let frame = if x.frame_format == 0 { x.frames[frame as usize] } else { x.frames[0] };
        (frame != 0).then_some(frame)
    }
    fn texture_surface_description(&self, texture: usize, d: &mut EeGeSurfaceDescription) {
        let s = replay(|r| {
            let surface = r.t(texture).surface;
            r.world.surf[&surface]
        });
        d.pixel_format = PixelFormatId::from_u32(s[0] as u32).unwrap();
        d.pixel_depth = s[1] as u32;
        d.surface_volatility = s[2] as u32;
        d.is_3d_renderable = s[3] != 0;
        d.is_transparency_enabled = s[4] != 0;
    }
    fn texture_recreate(&self, _gx: &mut dyn Gx, texture: usize, screen: Option<ScreenShell>) -> i32 {
        let screen = screen_id(screen);
        let r = replay(|r| r.expect_answer(&cat(&[b"TexRecreate ", &tok(texture), b" ", &tok(screen)])));
        num(&r[0]) as i32
    }
    fn texture_allocated_size(&self, texture: usize) -> u32 {
        replay(|r| r.t(texture).alloc as u32)
    }
    fn texture_pack_log(&self, _texture: usize, _name: &[u8], _dropped: i32) {}
}

#[test]
fn the_texture_managers_golden_sequences_replay() {
    let golden = include_bytes!("golden_texman.txt");
    let seqs = sequences(golden);
    assert!(seqs.len() >= 40);
    let _globals = managers::test_globals();
    let mut lines_replayed = 0;
    let mut pack = TexturePack::default();
    for (n, lines) in seqs {
        let count = lines.len();
        let r = Replay { lines, at: 0, world: World::default(), last_dump: 0, pack };
        REPLAY.with_borrow_mut(|(replay, _)| *replay = Some(r));
        let result = std::panic::catch_unwind(sequence);
        let r = REPLAY.with_borrow_mut(|(replay, _)| replay.take()).expect("the replay");
        pack = r.pack;
        if let Err(e) = result {
            let what = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            panic!("sequence {n}: {}", what.unwrap_or_default());
        }
        lines_replayed += count;
    }
    assert!(lines_replayed > 10000, "{lines_replayed}");
}

#[test]
fn the_surface_description_follows_the_texture_description() {
    let t = EeGeTextureDescription {
        surface_volatility: 2,
        frame_format: 1,
        pixel_depth: 32,
        num_mip_levels_to_drop: 1,
        is_3d_renderable: true,
        is_transparency_enabled: false,
        has_alpha: false,
        create_mipmaps: true,
        use_texture_pack: true,
    };
    let mut d = EeGeSurfaceDescription { kind: SurfaceType::MipMappedTexture, width: 9, ..Default::default() };
    surface_description_for(&t, &mut d);
    assert_eq!((d.pixel_depth, d.pixel_format, d.no_alpha), (32, PixelFormatId::A8R8G8B8, true));
    assert_eq!((d.surface_volatility, d.is_3d_renderable, d.is_transparency_enabled), (2, true, false));
    assert_eq!((d.kind, d.width), (SurfaceType::MipMappedTexture, 9), "the rest as it was");
    assert_eq!(buffered(vec![b'a'; 100], 64).len(), 63, "the text a 64-byte C buffer holds");
}
