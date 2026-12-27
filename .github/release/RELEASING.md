# Releases

For installation, see the [setup guide included in each package](README.txt).

## Rolling desktop and browser builds

Every push to `main` starts [release](https://github.com/Protryon/empire_earth_next/actions/workflows/release.yml).
A running release finishes before the latest queued push starts. No version tag is needed.

- Windows x86-64, Linux x86-64 and macOS Apple Silicon build from one commit. Each package checks the
  lobby identity embedded in its executable and records it in `BUILD.txt`. Linux and macOS unpack the
  archive and run the game's 30-frame startup test. Check for a warning if the Mac runner lacks a display
  or Metal adapter.
- Once all three packages are ready, the [WebAssembly job](../workflows/wasm.yml) tests the game and lobby,
  deploys both to [play.eenext.workers.dev](https://play.eenext.workers.dev/) and compares the live files
  with the tested build. Only `main` can deploy to the [production environment](../../tools/wasm/README.md#continuous-deployment).
- After all four jobs pass, [the rolling release](https://github.com/Protryon/empire_earth_next/releases/tag/rolling)
  receives the game archives, separate Windows and Linux symbols, `README.txt` and `SHA256SUMS`.
  The old `windows-exe` download URLs still serve the executable and symbols from the same Windows package.
  If a desktop build fails, the browser and downloads stay on the previous release. GitHub updates the
  downloads just after the live check. During that short interval, the new browser can reject older builds.

If a Mac runner is unavailable or another step fails, rerun the failed jobs on the latest push.
To redeploy only the browser and lobby from the current `main`, use
[WASM on Cloudflare](https://github.com/Protryon/empire_earth_next/actions/workflows/wasm.yml).
This bypasses the desktop build check. Verify that `main` matches the rolling package's `BUILD.txt` first.
Check that **Publish to Cloudflare** and **Verify the live deployment** both succeeded.

## Test packages without publishing

In **Actions → release → Run workflow**, choose `main`, enter a branch or tag, and leave **Publish** off.
To test the full versioned build on a branch, select **Train native profiles**. Download the three desktop
artifacts from the run. The equivalent command for a profile-guided preview is

```sh
gh workflow run release.yml -R Protryon/empire_earth_next --ref main -f tag=main -F publish=false -F pgo=true
```

Check `BUILD.txt` against the intended commit. Unpack the matching media as described in the setup guide,
start a game and check that the same version can join across platforms.

## Versioned releases

After testing a commit, push a new version tag on that commit. Replace the example version before running.

```sh
git fetch origin main
git tag -a v0.1.0 origin/main -m "Release v0.1.0"
git push origin refs/tags/v0.1.0
```

Tags such as `v0.1.0-rc1` produce prereleases. To rebuild an existing version tag, run the workflow
from `main`, enter that tag and turn **Publish** on. It preserves hand-written notes and replaces matching
assets. Version tags leave the rolling downloads and the live Worker alone.

## Profile-guided optimization

Version tags train a fresh profile on each desktop runner. Rolling `main` builds and ordinary branch
previews skip training. The WebAssembly build is independent of these native profiles.

Each runner plays the same [eight Classic games](../../tools/pgo.py) with an instrumented simulator.
It merges the counters for functions that ran, then builds the game with those counts. Linux x86-64
and macOS Apple Silicon also replay a separate seed in the packaged game and compare every simulation
tick with the simulator. A mismatch blocks publication.

The workflow installs Clang and `llvm-profdata` matching the LLVM major in `rustc -vV`. When upgrading
Rust, check the pinned Windows Chocolatey package, the Ubuntu LLVM repository and Homebrew's LLVM formula.
See [local builds](../../docs/DEVELOPING.md#profile-guided-builds) for prerequisites and commands.

## Media releases

The media archives are independent releases. When republishing media, check the links in the
[root README](../../README.md) and [package guide](README.txt), the pinned browser and training ranges
in [fetch_assets.py](../../tools/wasm/fetch_assets.py), and the directory layout after extraction.
