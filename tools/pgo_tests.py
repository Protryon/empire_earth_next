"""Exercise native release decisions without downloading media or building the game."""
import contextlib
import io
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_game
import pgo
import sim
import xbuild


class NativeProfiles(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory(prefix="native profile ")))
        (self.root / ".git").mkdir()
        self.enterContext(mock.patch.object(pgo, "ROOT", self.root))
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.enterContext(mock.patch.object(sim, "main_checkout", return_value=self.root))

    def test_native_toolchains_and_recordings(self):
        for platform, host in [("darwin", "aarch64-apple-darwin"), ("linux", "x86_64-unknown-linux-gnu"),
                               ("win32", "x86_64-pc-windows-msvc")]:
            with self.subTest(host=host), mock.patch.object(sys, "platform", platform), \
                    mock.patch.object(pgo, "rust_info", return_value=(host, "23")):
                folder = self.root / "build/pgo"
                self.assertEqual(pgo.store(), folder if platform == "win32" else folder / host)
                target = host.replace("-", "_")
                for make, flag in [(pgo.recording, "generate"), (pgo.using, "use")]:
                    env = make(self.root / "clang", self.root)
                    rust = env["CARGO_ENCODED_RUSTFLAGS"].split("\x1f")
                    self.assertIn(f"-Cprofile-{flag}={self.root.as_posix()}", rust)
                    self.assertEqual("--cfg=pgo_gen" in rust, flag == "generate")
                    self.assertEqual("-Ctarget-feature=+crt-static" in rust, platform == "win32")
                    self.assertEqual(any("NODEFAULTLIB" in arg for arg in rust), platform == "win32" and flag == "generate")
                    self.assertEqual(env[f"CC_{target}"], str(self.root / "clang"))
                    self.assertIn(f"-fprofile-{flag}={self.root.as_posix()}", shlex.split(env[f"CFLAGS_{target}"]))

    def test_mac_skips_apple_clang_and_mismatched_merger(self):
        host = "aarch64-apple-darwin"
        clang = self.root / "clang"
        clang.touch()
        clang.with_name("llvm-profdata").touch()
        homebrew = self.root / "opt/llvm/bin"
        homebrew.mkdir(parents=True)
        (homebrew / "clang").touch()
        (homebrew / "llvm-profdata").touch()
        with mock.patch.dict(os.environ, HOMEBREW_PREFIX=str(self.root)), mock.patch.object(sys, "platform", "darwin"), \
                mock.patch.object(pgo, "rust_info", return_value=(host, "23")), \
                mock.patch("shutil.which", side_effect=lambda name: str(clang) if name == "clang" else None), \
                mock.patch.object(subprocess, "check_output") as version:
            version.side_effect = ["Apple clang version 23.0", "clang version 23.1", "LLVM version 23.1"]
            self.assertEqual(pgo.tools(), (homebrew / "clang", homebrew / "llvm-profdata"))
            version.side_effect = ["Apple clang version 23.0", "clang version 23.1", "LLVM version 22.1"]
            with self.assertRaises(pgo.Unavailable):
                pgo.tools()

    def test_sparse_merge_excludes_stale_files_and_requires_rust_and_lua(self):
        with mock.patch.object(subprocess, "run") as run, mock.patch.object(subprocess, "check_output") as show:
            show.side_effect = ["Total functions: 100", "Functions shown: 92", "Functions shown: 0"]
            pgo.merge("profdata", self.root, "merged")
            self.assertEqual(run.call_args.args[0], ["profdata", "merge", "--sparse", "--failure-mode=any", "-o",
                                                     "merged", *(self.root / f"{i}.profraw" for i in range(8))])
            with self.assertRaisesRegex(SystemExit, "luaV_"):
                pgo.check_coverage("profdata", "merged")

    def test_native_wrapper_passes_options(self):
        with mock.patch.object(xbuild, "host_target_name", return_value="linux-x86_64"), \
                mock.patch.object(xbuild, "ROOT", self.root), mock.patch.object(xbuild, "OUT", self.root), \
                mock.patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as run:
            self.assertEqual(xbuild.main(["sim", "--pgo", "--data", str(self.root)]), 0)
            args = run.call_args.args[0]
            self.assertIn("--pgo", args)
            self.assertNotIn("--target", args)
            self.assertEqual(args[args.index("--data") + 1], str(self.root.resolve()))
            self.assertEqual(xbuild.main(["game", "--no-pgo"]), 0)
            self.assertIn("--no-pgo", run.call_args.args[0])

    def test_no_training_on_debug_or_cross_builds(self):
        with contextlib.redirect_stderr(io.StringIO()), mock.patch.object(build_game, "build_with_profile") as build:
            for args in [["--debug"], ["--target", "aarch64-apple-darwin"]]:
                with self.assertRaises(SystemExit):
                    build_game.main(["--pgo", *args])
            build.assert_not_called()


if __name__ == "__main__":
    unittest.main()
