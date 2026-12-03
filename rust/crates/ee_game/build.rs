//! The build script: the link of this crate's test programs, and the commit the lobby checksum starts from (see
//! below).

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    // cargo's test and example programs of this crate link objects whose calls into the game's C++ they never
    // make (docs/progress/crate-restructure.md R1): the linker leaves those unresolved. The game's static library is
    // linked by tools/build.py and tools/xbuild.py, which this does not reach.
    let triple = std::env::var("TARGET").unwrap_or_default();
    let ignore = if triple.contains("msvc") {
        "/FORCE:UNRESOLVED"
    } else if triple.contains("apple") {
        "-Wl,-undefined,dynamic_lookup"
    } else {
        "-Wl,--unresolved-symbols=ignore-all"
    };
    println!("cargo:rustc-link-arg={ignore}");
    println!("cargo:rerun-if-changed=build.rs");
    commit_hash();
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
