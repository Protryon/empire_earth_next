//! The build script: the link of this crate's test programs, and the commit the lobby checksum starts from (see
//! below).

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let triple = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rerun-if-changed=build.rs");
    commit_hash();

    if triple.contains("windows") {
        windows_link_setup();
    }
}

/// Windows system libraries, embedded `.rc` resources (icon/cursor/splash bitmap), and harness `/INCLUDE:` exports
/// for pure `cargo build --bin ee-aoc` / `--bin ee-sim`.
fn windows_link_setup() {
    for lib in [
        "wsock32",
        "ws2_32",
        "iphlpapi",
        "ole32",
        "winmm",
        "user32",
        "gdi32",
        "shell32",
        "advapi32",
        "imm32",
        "setupapi",
        "version",
        "cfgmgr32",
        "dwmapi",
        "propsys",
        "runtimeobject",
        "uuid",
        "synchronization",
        "d3d12",
        "dxgi",
        "d3dcompiler",
        "opengl32",
        "bcrypt",
        "userenv",
        "ntdll",
        "legacy_stdio_definitions",
        "legacy_stdio_wide_specifiers",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
    if std::env::var_os("CARGO_FEATURE_TEST_PROFILE").is_some() {
        for sym in ["EETestCommsRefresh", "gEETestComms"] {
            println!("cargo:rustc-link-arg-bin=ee-aoc=/INCLUDE:{sym}");
        }
    }
    println!("cargo:rustc-link-arg-bin=ee-sim=/SUBSYSTEM:CONSOLE");
    // The name under which dbghelp and debuggers look for the symbols: the one build_game.py stages them as, not
    // Cargo's ee_aoc.pdb. It comes after rustc's own /PDBALTPATH and replaces it (ci.yml checks the built exes).
    for (bin, pdb) in [("ee-aoc", "EE-AOC.pdb"), ("ee-sim", "EE-SIM.pdb")] {
        println!("cargo:rustc-link-arg-bin={bin}=/PDBALTPATH:{pdb}");
    }
    compile_ee_aoc_rc();
}

/// Compiles `src/Empire Earth/EE-AOC.rc` (icon 102, bitmap 112, cursor 104) with `llvm-rc` (or `rc.exe`) and passes
/// the `.res` to the `ee-aoc` binary link. When cross-compiling without an external resource compiler (e.g. macOS
/// `cargo-xwin`), synthesizes the equivalent 32-bit `.res` binary directly from `res/{icon102.ico,bitmap112.bmp,cursor104.cur}`.
fn compile_ee_aoc_rc() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let Some(root) = manifest.parent().and_then(Path::parent) else {
        return;
    };
    let rc_path = root.join("src").join("Empire Earth").join("EE-AOC.rc");
    if !rc_path.is_file() {
        return;
    }
    let rc_dir = rc_path.parent().expect("rc parent");
    println!("cargo:rerun-if-changed={}", rc_path.display());
    for name in ["icon102.ico", "bitmap112.bmp", "cursor104.cur"] {
        println!("cargo:rerun-if-changed={}", rc_dir.join("res").join(name).display());
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let res_path = out_dir.join("ee_aoc.res");
    let candidates = [
        PathBuf::from(r"C:\Program Files\LLVM\bin\llvm-rc.exe"),
        PathBuf::from("llvm-rc.exe"),
        PathBuf::from("llvm-rc"),
        PathBuf::from("rc.exe"),
    ];
    for tool in &candidates {
        let status = Command::new(tool)
            .current_dir(rc_dir)
            .args(["/FO", &res_path.to_string_lossy(), &rc_path.to_string_lossy()])
            .status();
        if let Ok(s) = status {
            if s.success() && res_path.is_file() {
                println!("cargo:rustc-link-arg-bin=ee-aoc={}", res_path.display());
                return;
            }
        }
    }
    match write_ee_aoc_res(&rc_dir.join("res"), &res_path) {
        Ok(()) => println!("cargo:rustc-link-arg-bin=ee-aoc={}", res_path.display()),
        Err(err) => println!(
            "cargo:warning=could not build EE-AOC.rc ({err}); ee-aoc.exe will lack embedded icon/cursor/splash"
        ),
    }
}

/// Writes a standard 32-bit Win32 `.res` file matching `src/Empire Earth/EE-AOC.rc`:
/// `LANGUAGE 0x9, 0x1` (en-US `0x0409`), `102 ICON` (image ids 1..=N), `112 BITMAP`, `104 CURSOR` (image id N+1).
fn write_ee_aoc_res(res_dir: &Path, out_path: &Path) -> Result<(), String> {
    const LANG_EN_US: u16 = 0x0409;
    const RT_CURSOR: u16 = 1;
    const RT_BITMAP: u16 = 2;
    const RT_ICON: u16 = 3;
    const RT_GROUP_CURSOR: u16 = 12;
    const RT_GROUP_ICON: u16 = 14;

    let ico = std::fs::read(res_dir.join("icon102.ico")).map_err(|e| format!("read icon102.ico: {e}"))?;
    let bmp = std::fs::read(res_dir.join("bitmap112.bmp")).map_err(|e| format!("read bitmap112.bmp: {e}"))?;
    let cur = std::fs::read(res_dir.join("cursor104.cur")).map_err(|e| format!("read cursor104.cur: {e}"))?;

    let mut out = Vec::with_capacity(ico.len() + bmp.len() + cur.len() + 1024);
    // 32-bit RES header marker: empty resource with type=0, name=0.
    push_res_entry(&mut out, 0, 0, 0, 0, &[]);

    // 102 ICON "res/icon102.ico" -> RT_ICON ids 1..=count, then RT_GROUP_ICON id 102.
    if ico.len() < 6 {
        return Err("icon102.ico too short".into());
    }
    let ico_count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if ico.len() < 6 + ico_count * 16 {
        return Err("icon102.ico directory truncated".into());
    }
    let mut group_icon = Vec::with_capacity(6 + ico_count * 14);
    group_icon.extend_from_slice(&ico[0..6]);
    for i in 0..ico_count {
        let entry = &ico[6 + i * 16..6 + (i + 1) * 16];
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let img = ico.get(offset..offset + size).ok_or_else(|| format!("icon102.ico image {i} out of bounds"))?;
        let id = (i + 1) as u16;
        push_res_entry(&mut out, RT_ICON, id, 0x1010, LANG_EN_US, img);
        group_icon.extend_from_slice(&entry[0..12]);
        group_icon.extend_from_slice(&id.to_le_bytes());
    }
    push_res_entry(&mut out, RT_GROUP_ICON, 102, 0x1030, LANG_EN_US, &group_icon);

    // 112 BITMAP "res/bitmap112.bmp" -> RT_BITMAP id 112 (strip 14-byte BITMAPFILEHEADER).
    if bmp.len() <= 14 || &bmp[0..2] != b"BM" {
        return Err("bitmap112.bmp is not a valid BMP".into());
    }
    push_res_entry(&mut out, RT_BITMAP, 112, 0x0030, LANG_EN_US, &bmp[14..]);

    // 104 CURSOR "res/cursor104.cur" -> RT_CURSOR ids (ico_count+1).., then RT_GROUP_CURSOR id 104.
    if cur.len() < 6 {
        return Err("cursor104.cur too short".into());
    }
    let cur_count = u16::from_le_bytes([cur[4], cur[5]]) as usize;
    if cur.len() < 6 + cur_count * 16 {
        return Err("cursor104.cur directory truncated".into());
    }
    let mut group_cur = Vec::with_capacity(6 + cur_count * 14);
    group_cur.extend_from_slice(&cur[0..6]);
    for i in 0..cur_count {
        let entry = &cur[6 + i * 16..6 + (i + 1) * 16];
        let hotx = u16::from_le_bytes([entry[4], entry[5]]);
        let hoty = u16::from_le_bytes([entry[6], entry[7]]);
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let dib = cur.get(offset..offset + size).ok_or_else(|| format!("cursor104.cur image {i} out of bounds"))?;
        if dib.len() < 16 {
            return Err(format!("cursor104.cur image {i} DIB header truncated"));
        }
        let width = u32::from_le_bytes([dib[4], dib[5], dib[6], dib[7]]) as u16;
        let height = u32::from_le_bytes([dib[8], dib[9], dib[10], dib[11]]) as u16;
        let planes = u16::from_le_bytes([dib[12], dib[13]]);
        let bit_count = u16::from_le_bytes([dib[14], dib[15]]);
        let mut cursor_res = Vec::with_capacity(4 + dib.len());
        cursor_res.extend_from_slice(&hotx.to_le_bytes());
        cursor_res.extend_from_slice(&hoty.to_le_bytes());
        cursor_res.extend_from_slice(dib);
        let id = (ico_count + i + 1) as u16;
        push_res_entry(&mut out, RT_CURSOR, id, 0x1010, LANG_EN_US, &cursor_res);
        group_cur.extend_from_slice(&width.to_le_bytes());
        group_cur.extend_from_slice(&height.to_le_bytes());
        group_cur.extend_from_slice(&planes.to_le_bytes());
        group_cur.extend_from_slice(&bit_count.to_le_bytes());
        group_cur.extend_from_slice(&(cursor_res.len() as u32).to_le_bytes());
        group_cur.extend_from_slice(&id.to_le_bytes());
    }
    push_res_entry(&mut out, RT_GROUP_CURSOR, 104, 0x1030, LANG_EN_US, &group_cur);

    std::fs::write(out_path, out).map_err(|e| format!("write {}: {e}", out_path.display()))
}

fn push_res_entry(out: &mut Vec<u8>, res_type: u16, res_id: u16, memory_flags: u16, language: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes()); // DataSize
    out.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize (numeric type + numeric name = 32 bytes)
    out.extend_from_slice(&0xffffu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    out.extend_from_slice(&0xffffu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&memory_flags.to_le_bytes()); // MemoryFlags
    out.extend_from_slice(&language.to_le_bytes()); // LanguageId
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    out.extend_from_slice(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// `EE_GIT_COMMIT`, the checkout's `HEAD` commit, which starts the LAN lobby checksum
/// (gamecpp/entry.rs `ee_gamecpp_entry_initialize_network`): builds of one commit join each other on every
/// platform, builds of different commits refuse each other. Uncommitted changes do not change it.
///
/// Without git, or outside a checkout (a source zip, a copy of the tree), it is `unknown`, the same for every such
/// build: they join each other whatever their source. The release packages are built from an `actions/checkout`
/// clone (.github/workflows/release.yml), which has `HEAD` even at depth 1, so they carry the real commit.
fn commit_hash() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let commit = git(&dir, &["rev-parse", "--verify", "HEAD"])
        .filter(|c| c.len() >= 40 && c.bytes().all(|b| b.is_ascii_hexdigit()));
    match &commit {
        Some(commit) => {
            println!("cargo:rustc-env=EE_GIT_COMMIT={commit}");
            watch_head(&dir);
        }
        None => {
            println!("cargo:warning=no git checkout: the lobby checksum starts from `unknown`, not a commit");
            println!("cargo:rustc-env=EE_GIT_COMMIT=unknown");
        }
    }
}

/// Reruns this script when `HEAD` moves: the git dir's `HEAD` (a worktree has a `.git` file, so the dir comes from
/// git) and the ref it names (in the common dir: a worktree shares the main checkout's refs). A ref that is only
/// packed is watched through `packed-refs` and its directory, where the next commit writes it as a loose file.
fn watch_head(dir: &Path) {
    let Some(git_dir) = git(dir, &["rev-parse", "--git-dir"]).map(|d| dir.join(d)) else { return };
    let common = git(dir, &["rev-parse", "--git-common-dir"]).map_or_else(|| git_dir.clone(), |d| dir.join(d));
    rerun_if_exists(&git_dir.join("HEAD"));
    // detached: HEAD itself holds the commit
    let Some(name) = git(dir, &["symbolic-ref", "-q", "HEAD"]) else { return };
    let loose = common.join(&name);
    if loose.is_file() {
        rerun_if_exists(&loose);
    } else {
        rerun_if_exists(&common.join("packed-refs"));
        if let Some(parent) = loose.parent() {
            rerun_if_exists(parent);
        }
    }
}

/// A missing path would rerun the script on every build, so only what exists is watched.
fn rerun_if_exists(path: &Path) {
    if path.exists() {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

/// `git -C dir args`, its trimmed output; `None` without git or outside a checkout.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}
