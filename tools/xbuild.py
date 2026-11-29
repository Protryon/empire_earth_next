"""Cross-platform builds: the platform layer's tests, the portable test programs and the Linux/macOS compile census.

  python -I tools/xbuild.py test     [--target T] [--no-run] [--no-network]     platform layer tests (tests/platform)
  python -I tools/xbuild.py fonttest [--target T] [--no-run]                    text rasteriser test (PlatFont)
  python -I tools/xbuild.py tcptest  [--target T] [--no-run]                    TCP/IP plug-in loopback (tools/tcp_test)
  python -I tools/xbuild.py wontest  [--target T] [--no-run] [PROGRAM ...]      WON wire format, crypto, sockets, ops (tests/won)
  python -I tools/xbuild.py nettest  [--target T] [--no-run] [PROGRAM ...]      the Network Engine's goldens (tests/net)
  python -I tools/xbuild.py sdl3     [--target T]                               SDL3 as a static library (CMake)
  python -I tools/xbuild.py sdltest  [--target T] [--no-run] [--frames N]       SDL3 window + GX presentation test
  python -I tools/xbuild.py census   [--target T] [--dialect ms|gnu] [-j N] [--only TEXT] [module ...]
  python -I tools/xbuild.py game     [--target T] [-j N] [--debug] [--incremental] [--smoke] [--sanitize address|undefined]
                                                                                the game (POSIX targets): ee-aoc,
                                                                                and ee-sim beside it (a link)
  python -I tools/xbuild.py sim      [the game's options]                       the same build for a bench machine:
                                                                                no macOS app bundle; ee-sim is the
                                                                                headless simulation (tools/sim.py)
  python -I tools/xbuild.py targets                                             what each target needs, and if it is here

Targets (--target, default: the host):
  windows-x86_64   clang-cl, the MSVC runtime and the Windows SDK (VS 2022 Build Tools; tools/ee.py), src/Platform/Win32
  linux-x86_64     clang --target=x86_64-linux-gnu: native on Linux, else against the Debian sysroot that
                   tools/fetch_posix.py fetches (cross-compiles and links here; runs only on Linux); src/Platform/Posix
  macos-arm64      clang -arch arm64 / x86_64 with the Xcode SDK: native on macOS only (the SDK may not be copied to
  macos-x86_64     another system: see PORT_LEARNINGS.md "Linux and macOS"); src/Platform/Posix

The census compiles every unit of the game (tools/units.py, the same list as the Windows build) for a POSIX target
with -fsyntax-only and include/compat/ in front (the Windows-only headers: <windows.h> -> platform/wintypes.h, types
and macros only, and the MSVC runtime headers on the platform layer). It writes <out>/census.tsv (unit, result,
first error) and <out>/census_errors.tsv (every error), ranks the blockers (missing names by the units they stop,
error classes) and prints the units that compile. --dialect ms keeps the Microsoft language extensions the Windows
build uses (-fms-extensions -fms-compatibility -fdelayed-template-parsing); gnu drops them.

Outputs go to build/xbuild/<target>/ (env EE_XBUILD_OUT overrides). Nothing here touches tools/build.py's outputs.
wontest runs each program under a memory cap (EE_TEST_MEM_MB, default 2048; 0 turns it off): on Windows a job
object, elsewhere RLIMIT_AS at twice the cap. A program past it is killed and fails.
"""
import argparse
import concurrent.futures
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import ee  # noqa: E402  (paths and the Windows toolchain)
import rust_build

ROOT = ee.ROOT
TC = ee.TOOLCHAIN
OUT = pathlib.Path(os.environ.get("EE_XBUILD_OUT", ROOT / "build" / "xbuild"))
IS_WINDOWS = sys.platform == "win32"
IS_LINUX = sys.platform.startswith("linux")
IS_MACOS = sys.platform == "darwin"

PLATFORM_HEADERS = ROOT / "include"
# the platform layer that is still C++; the rest is Rust (rust/crates/ee_base/src/plat_core and ee_plat_sys, in ee_rust:
# rust_libs below)
POSIX_IMPL = []
WIN32_IMPL = []
COMMON_IMPL = []                  # src/Platform/Common: the same code on every system
WIN32_SYSLIBS = ["kernel32.lib", "user32.lib", "advapi32.lib", "ole32.lib", "winmm.lib", "ws2_32.lib",
                 "iphlpapi.lib", "shell32.lib", "gdi32.lib", "imm32.lib", "version.lib", "setupapi.lib",
                 "oleaut32.lib", "uuid.lib", "cfgmgr32.lib", "propsys.lib", "d3d12.lib", "dxgi.lib",
                 "d3dcompiler.lib", "opengl32.lib", "ntdll.lib", "bcrypt.lib", "userenv.lib", "dwmapi.lib",
                 "runtimeobject.lib", "synchronization.lib", "ws2_32.lib"]

# ---- targets


class Target:
    def __init__(self, name):
        self.name = name
        self.os = name.split("-")[0]
        self.arch = name.split("-")[1]
        self.out = OUT / name

    @property
    def posix(self):
        return self.os in ("linux", "macos")

    @property
    def exe_suffix(self):
        return ".exe" if self.os == "windows" else ""

    def native(self):
        """True when this machine runs the target's programs."""
        host = host_target_name()
        if host == self.name:
            return True
        return IS_MACOS and self.os == "macos" and self.arch == "x86_64" and platform.machine() == "arm64" \
            and shutil.which("arch") is not None and os.environ.get("EE_XBUILD_ROSETTA") == "1"

    # --- the compiler
    def sysroot(self):
        if self.os == "linux" and not IS_LINUX:
            root = TC / "sysroot" / "debian_bullseye_amd64"
            if not root.exists():
                sys.exit(f"{root} is missing: python -I tools/fetch_posix.py sysroot")
            return root
        return None

    def clang(self, cxx=True):
        if self.os == "windows":
            return str(ee.CLANG)
        env = os.environ.get("CXX" if cxx else "CC")
        if env:
            return env
        if IS_WINDOWS:
            return str(ee.LLVM / ("clang++.exe" if cxx else "clang.exe"))
        return "clang++" if cxx else "clang"

    def base_flags(self):
        """Target flags for a POSIX compile (no language or warning flags)."""
        if self.os == "linux":
            f = ["--target=x86_64-linux-gnu"]
            root = self.sysroot()
            if root:
                f += [f"--sysroot={root}"]
            return f
        if self.os == "macos":
            arch = "arm64" if self.arch == "arm64" else "x86_64"
            f = ["-arch", arch, "-mmacosx-version-min=" + ("11.0" if arch == "arm64" else "10.15")]
            if IS_MACOS:
                sdk = subprocess.run(["xcrun", "--show-sdk-path"], capture_output=True, text=True).stdout.strip()
                if sdk:
                    f += ["-isysroot", sdk]
            else:
                f = [f"--target={'arm64' if arch == 'arm64' else 'x86_64'}-apple-macos11"]
            return f
        raise SystemExit(f"{self.name}: not a POSIX target")

    def link_flags(self):
        if self.os == "linux":
            f = self.base_flags()
            if not IS_LINUX:
                f += ["-fuse-ld=lld"]
            return f + ["-pthread"]
        return self.base_flags()

    def can_build(self):
        """'' when this machine can build for the target, else why not."""
        if self.os == "windows":
            return "" if IS_WINDOWS else "Windows builds run on Windows only"
        if self.os == "macos" and not IS_MACOS:
            return "macOS builds need the Xcode SDK: they run on macOS (CI: macos-latest)"
        if self.os == "linux" and not IS_LINUX and not (TC / "sysroot" / "debian_bullseye_amd64").exists():
            return "no Linux sysroot: python -I tools/fetch_posix.py sysroot"
        return ""


def host_target_name():
    m = platform.machine().lower()
    arch = "arm64" if m in ("arm64", "aarch64") else "x86_64"
    if IS_WINDOWS:
        return "windows-x86_64"
    if IS_MACOS:
        return f"macos-{arch}"
    return f"linux-{arch}"


TARGETS = ["windows-x86_64", "linux-x86_64", "macos-arm64", "macos-x86_64"]


def run(cmd, env=None, cwd=None, quiet=False):
    if not quiet:
        print("  " + " ".join(str(c) for c in cmd[:6]) + (" ..." if len(cmd) > 6 else ""), flush=True)
    r = subprocess.run([str(c) for c in cmd], env=env, cwd=cwd, capture_output=True, text=True,
                       creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    if r.returncode:
        sys.stdout.write(r.stdout + r.stderr)
        sys.exit(f"failed ({r.returncode}): {cmd[0]}")
    return r


def windows_env():
    """INCLUDE / LIB for clang-cl and lld-link (x64): the MSVC runtime and the Windows SDK. PATH gets the SDK's x64
    tools first (mt.exe, rc.exe): a plain shell does not have them, and CMake's compiler check for SDL3 then fails
    with MT-NOTFOUND."""
    msvc, sdk, sdk_lib, sdk_bin = ee.modern_dirs()
    env = dict(os.environ)
    env["INCLUDE"] = os.pathsep.join([str(msvc / "include"), str(sdk / "ucrt"), str(sdk / "um"), str(sdk / "shared"),
                                      str(sdk / "winrt")])
    env["LIB"] = os.pathsep.join([str(msvc / "lib" / "x64"), str(sdk_lib / "ucrt" / "x64"),
                                  str(sdk_lib / "um" / "x64")])
    env["PATH"] = os.pathsep.join([str(sdk_bin / "x64"), env.get("PATH", "")])
    return env


# -ffp-contract=off everywhere (RUST_PLAN.md 2.1): no fused multiply-add, so a float expression rounds the same on
# x86_64 and arm64 (the Lua VM and the game's simulation; tools/ee.py MODULE_FLAGS for the Windows build)
WIN_CXX = ["--target=x86_64-pc-windows-msvc", "/nologo", "/std:c++17", "/EHsc", "/MT", "/O1", "/GS-", "/W3",
           "-Wno-deprecated-declarations", "/clang:-ffp-contract=off"]
POSIX_CXX = ["-std=c++17", "-O1", "-g", "-Wall", "-Wno-unused-function", "-ffp-contract=off"]


def build_program(target, name, sources, includes=(), defines=(), libs=(), extra_link=(), c_sources=()):
    """Compiles and links one test program -> its path."""
    out = target.out / name
    out.mkdir(parents=True, exist_ok=True)
    exe = out / (name + target.exe_suffix)
    objs = []
    if target.os == "windows":
        env = windows_env()
        for src in [*sources, *c_sources]:
            obj = out / (pathlib.Path(src).stem + ".obj")
            is_c = str(src).endswith(".c")
            flags = [f for f in WIN_CXX if not (is_c and f.startswith("/std"))]
            run([target.clang(), *flags, "/c", *[f"/I{i}" for i in includes], *[f"/D{d}" for d in defines],
                 f"/Fo{obj}", src], env=env)
            objs.append(obj)
        run([ee.LLD_LINK, "/nologo", f"/OUT:{exe}", "/SUBSYSTEM:CONSOLE", "/DEBUG", *objs, *libs,
             "libcmt.lib", "libvcruntime.lib", "libucrt.lib", "libcpmt.lib", "oldnames.lib", *WIN32_SYSLIBS,
             *extra_link], env=env)
        return exe
    base = target.base_flags()
    for src in [*sources, *c_sources]:
        obj = out / (pathlib.Path(src).stem + ".o")
        is_c = str(src).endswith(".c")
        flags = ["-std=c11", "-O1", "-g", "-ffp-contract=off"] if is_c else POSIX_CXX
        run([target.clang(cxx=not is_c), *base, *flags, "-c", *[f"-I{i}" for i in includes],
             *[f"-D{d}" for d in defines], "-o", obj, src])
        objs.append(obj)
    run([target.clang(), *target.link_flags(), "-o", exe, *objs, *libs, *extra_link])
    return exe


def rust_libs(target):
    """The Rust library (the platform layer lives in it) and what its objects need from the system."""
    lib = str(rust_build.ensure(target.name))
    if target.os == "windows":
        return [lib]
    # the sound device (cpal): ALSA on Linux (libasound2-dev to build), Core Audio on macOS
    if target.os == "linux":
        return [lib, "-lasound", "-lpthread", "-ldl", "-lm"]
    return [lib, "-framework", "Foundation", "-framework", "Security", "-framework", "CoreFoundation",
            "-framework", "CoreAudio", "-framework", "AudioToolbox", "-framework", "AudioUnit", "-liconv"]


def platform_sources(target):
    impl = ROOT / "src" / "Platform" / ("Win32" if target.os == "windows" else "Posix")
    names = WIN32_IMPL if target.os == "windows" else POSIX_IMPL
    return [impl / n for n in names] + [ROOT / "src" / "Platform" / "Common" / n for n in COMMON_IMPL]


def job_info_type():
    """JOBOBJECT_EXTENDED_LIMIT_INFORMATION (Windows)."""
    import ctypes
    from ctypes import wintypes

    class Basic(ctypes.Structure):
        _fields_ = [("PerProcessUserTimeLimit", ctypes.c_longlong), ("PerJobUserTimeLimit", ctypes.c_longlong),
                    ("LimitFlags", wintypes.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
                    ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wintypes.DWORD),
                    ("Affinity", ctypes.c_size_t), ("PriorityClass", wintypes.DWORD),
                    ("SchedulingClass", wintypes.DWORD)]

    class Extended(ctypes.Structure):
        _fields_ = [("Basic", Basic), ("Io", ctypes.c_ulonglong * 6), ("ProcessMemoryLimit", ctypes.c_size_t),
                    ("JobMemoryLimit", ctypes.c_size_t), ("PeakProcessMemoryUsed", ctypes.c_size_t),
                    ("PeakJobMemoryUsed", ctypes.c_size_t)]
    return Extended


def memory_job(limit):
    """Windows: a job object that kills its processes when they commit more than `limit` bytes together, or when
    this process ends (its handle closes); None elsewhere or if it cannot be made."""
    if not IS_WINDOWS:
        return None
    import ctypes
    from ctypes import wintypes
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.CreateJobObjectW.restype = wintypes.HANDLE
    job = k32.CreateJobObjectW(None, None)
    if not job:
        return None
    info = job_info_type()()
    info.Basic.LimitFlags = 0x2000 | 0x200   # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_JOB_MEMORY
    info.JobMemoryLimit = limit
    if not k32.SetInformationJobObject(wintypes.HANDLE(job), 9, ctypes.byref(info), ctypes.sizeof(info)):
        k32.CloseHandle(wintypes.HANDLE(job))
        return None
    return job


def job_peak(job):
    """The job's peak committed memory in bytes (0 if unknown)."""
    import ctypes
    from ctypes import wintypes
    info = job_info_type()()
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    if not k32.QueryInformationJobObject(wintypes.HANDLE(job), 9, ctypes.byref(info), ctypes.sizeof(info), None):
        return 0
    return info.PeakJobMemoryUsed


# a test program's memory cap (MB; env EE_TEST_MEM_MB overrides, 0 = none): above it the program is killed and fails,
# so a leaking test can never exhaust the machine (won_cfgtab_test once grew 70 MB/s past 10 GB)
TEST_MEM_MB = int(os.environ.get("EE_TEST_MEM_MB", "2048"))


def run_program(target, exe, args=(), env=None, cwd=None, timeout=None, mem_mb=None):
    """Runs a built test; with `timeout` (seconds) a program still running then is killed and counts as a failure.
    With `mem_mb` (default TEST_MEM_MB for the WON drivers' callers), a program that commits more is killed and fails
    (a Windows job object; elsewhere RLIMIT_AS, at twice the cap: address space, not commit)."""
    if not target.native():
        print(f"{exe.name}: built for {target.name}; this machine cannot run it (not run)")
        return 0
    print(f"running {exe.name} {' '.join(args)}", flush=True)
    limit = (mem_mb or 0) * 1024 * 1024
    preexec = None
    if limit and not IS_WINDOWS:
        def preexec():
            import resource
            try:
                resource.setrlimit(resource.RLIMIT_AS, (2 * limit, 2 * limit))
            except (ValueError, OSError):
                pass
    job = memory_job(limit) if limit else None
    flags = 0x4 if job else 0   # CREATE_SUSPENDED: in the job before its first instruction
    proc = subprocess.Popen([str(exe), *args], env=env, cwd=cwd, creationflags=flags, preexec_fn=preexec)
    if job:
        import ctypes
        from ctypes import wintypes
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.AssignProcessToJobObject(wintypes.HANDLE(job), wintypes.HANDLE(int(proc._handle)))
        resume_process(proc.pid)
    try:
        code = proc.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
        print(f"{exe.name}: FAILED, still running after {timeout} s (killed)", flush=True)
        return 1
    finally:
        if job:
            peak = job_peak(job)
            ctypes.WinDLL("kernel32").CloseHandle(wintypes.HANDLE(job))
    if job and peak >= limit - (64 << 20):
        print(f"{exe.name}: FAILED, over its memory cap ({mem_mb} MB; peak {peak >> 20} MB; killed)", flush=True)
        return code or 1
    print(f"{exe.name}: exit {code}" + (f" (peak {peak >> 20} MB)" if job else ""))
    return code


def resume_process(pid):
    """Resumes every thread of a process started suspended (Windows)."""
    import ctypes
    from ctypes import wintypes

    class Entry(ctypes.Structure):
        _fields_ = [("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD), ("th32ThreadID", wintypes.DWORD),
                    ("th32OwnerProcessID", wintypes.DWORD), ("tpBasePri", wintypes.LONG),
                    ("tpDeltaPri", wintypes.LONG), ("dwFlags", wintypes.DWORD)]
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    k32.OpenThread.restype = wintypes.HANDLE
    snap = k32.CreateToolhelp32Snapshot(0x4, 0)   # TH32CS_SNAPTHREAD
    e = Entry()
    e.dwSize = ctypes.sizeof(Entry)
    ok = k32.Thread32First(wintypes.HANDLE(snap), ctypes.byref(e))
    while ok:
        if e.th32OwnerProcessID == pid:
            h = k32.OpenThread(0x2, False, e.th32ThreadID)   # THREAD_SUSPEND_RESUME
            if h:
                k32.ResumeThread(wintypes.HANDLE(h))
                k32.CloseHandle(wintypes.HANDLE(h))
        ok = k32.Thread32Next(wintypes.HANDLE(snap), ctypes.byref(e))
    k32.CloseHandle(wintypes.HANDLE(snap))


# ---- test / fonttest


def cmd_test(a):
    t = Target(a.target)
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    srcs = [*platform_sources(t), ROOT / "tests" / "platform" / "plat_test.cpp"]
    libs = rust_libs(t)
    exe = build_program(t, "plat_test", srcs, includes=[PLATFORM_HEADERS], libs=libs)
    print(f"built {exe}")
    if a.no_run:
        return 0
    return run_program(t, exe, ["--no-network"] if a.no_network else [])


def font_dir():
    d = TC / "fonts"
    if not (d / "LiberationSans-Regular.ttf").exists():
        sys.exit(f"{d} has no Liberation fonts: python -I tools/fetch_posix.py fonts")
    return d


def cmd_fonttest(a):
    t = Target(a.target)
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    # PlatFont is Rust (rust/crates/ee_base/src/plat_ui, in ee_rust); nothing else of the library pulls SDL in
    srcs = [ROOT / "tests" / "platform" / "font_test.cpp"]
    exe = build_program(t, "font_test", srcs, includes=[PLATFORM_HEADERS], libs=rust_libs(t))
    print(f"built {exe}")
    if a.no_run:
        return 0
    return run_program(t, exe, [str(font_dir())])


# ---- tcptest: the TCP/IP network plug-in over 127.0.0.1 (tools/tcp_test/tcp_test.cpp)

# the engine units the plug-in links with (tcp_test.cpp stands in for the rest; the engine calls the plug-in makes are
# ee_base's, the C++ shim TCP Protocol.cpp is gone)
TCP_ENGINE_UNITS = []   # (the strings are header classes over ee_base since LLE round 8, NEProtocol is ee_net's;
# TSEvent and TSCriticalSection are header classes over ee_ts since the Thread System moved to Rust)


def cmd_tcptest(a):
    t = Target(a.target)
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    out = t.out / "tcp_test"
    out.mkdir(parents=True, exist_ok=True)
    exe = out / ("tcp_test" + t.exe_suffix)
    game = [*TCP_ENGINE_UNITS, ROOT / "tools" / "tcp_test" / "tcp_test.cpp"]
    # the game's include path and dialect (tools/clang_build.py; on POSIX the census's, include/compat/ first)
    inc = [ROOT / "include", *[ROOT / "src" / d for d in ee.EEX_INCLUDE_DIRS]]
    defs = ["EE_STATIC", "WIN32", "NDEBUG", "_WINDOWS"]
    # the engine units with the engine's module define (tools/ee.py MODULE_FLAGS "lle")
    unit_defs = lambda src: [*defs, *(["LOWLEVELENGINE_EXPORTS"] if src in TCP_ENGINE_UNITS else [])]
    rust_lib = rust_build.ensure(t.name)   # the plug-in itself (rust/crates/ee_net/src/net_tcp)
    objs = []
    if t.os == "windows":
        env = windows_env()
        game_flags = ["-fms-compatibility", "-fms-extensions", "-fms-compatibility-version=19.44", "/Zc:wchar_t",
                      "-fdelayed-template-parsing", "-fno-strict-aliasing", "-fwrapv", "/GR", "-Wno-everything"]
        for src in [*game, *platform_sources(t)]:
            obj = out / (pathlib.Path(src).stem.replace(" ", "_") + ".obj")
            flags = WIN_CXX + (game_flags if src in game else [])
            if src in TCP_ENGINE_UNITS:   # no exported inline members or vtables of the engine classes it does not link
                flags = flags + ["/Zc:dllexportInlines-"]
            run([t.clang(), *flags, "/c", *[f"/I{i}" for i in inc], *[f"/D{d}" for d in unit_defs(src)],
                 f"/Fo{obj}", src], env=env)
            objs.append(obj)
        # the session drivers define Rust functions the engine's inlines call (their stand-ins): theirs come first
        multiple = ["/FORCE:MULTIPLE"] if name.startswith("ee_session") else []
        run([ee.LLD_LINK, "/nologo", f"/OUT:{exe}", "/SUBSYSTEM:CONSOLE", "/DEBUG", *multiple, *objs, *rust_libs(t), "libcmt.lib",
             "libvcruntime.lib", "libucrt.lib", "libcpmt.lib", "oldnames.lib", *WIN32_SYSLIBS], env=env)
    else:
        base = t.base_flags()
        game_flags = ["-fms-extensions", "-fms-compatibility", "-fdelayed-template-parsing",
                      "-fms-compatibility-version=19.44", "-fno-strict-aliasing", "-fwrapv", "-ffp-contract=off", "-w"]
        for src in [*game, *platform_sources(t)]:
            obj = out / (pathlib.Path(src).stem.replace(" ", "_") + ".o")
            if src in game:
                # -O0: with __OPTIMIZE__ glibc's inline string.h needs the GNU macros -fms-compatibility hides
                flags = ["-std=c++17", "-O0", "-g", *game_flags, f"-I{COMPAT}", *[f"-I{i}" for i in inc],
                         *[f"-D{d}" for d in unit_defs(src)]]
            else:
                flags = [*POSIX_CXX, f"-I{PLATFORM_HEADERS}"]
            run([t.clang(), *base, *flags, "-c", "-o", obj, src])
            objs.append(obj)
        run([t.clang(), *t.link_flags(), "-o", exe, *objs, *rust_libs(t), *(["-ldl"] if t.os == "linux" else [])])
    print(f"built {exe}")
    if a.no_run:
        return 0
    return run_program(t, exe)


# ---- wontest: the WON library's wire format and socket layer (tests/won), built like the game's units

WON_SRC = ROOT / "src" / "Empire Earth" / "WONAPI"
# program -> the WON units it links besides its test source and the platform layer
WON_TESTS = {
    "won_wire_test": [],
    # the message buffers' script (golden: rust/crates/ee_won_net/src/golden_buffer.txt, recorded over the C++ classes)
    "won_buffer_test": [],
    # the forwarders to ee_won (rust/crates/ee_won_net)
    "won_crypto_test": [],  # (the crypto classes are header-only since net round 28)
    "won_socket_test": "won_ops_test",
    # the socket ops, BlockingSocket / QueueSocket, the async op machinery and WONAPICore's threads
    "won_ops_test": [WON_SRC / "WONCommon" / "AsyncOp.cpp"],  # (WONAPICore is header-only: ee_won apicore.rs)
    # the async machinery's events (golden: rust/crates/ee_won_net/src/golden_asyncop.txt, recorded over the C++ classes)
    "won_asyncop_test": "won_ops_test",
    # the socket classes' events (golden: rust/crates/ee_won_net/src/golden_sockobj.txt, recorded over the C++ classes)
    "won_sockobj_test": "won_ops_test",
    # the references and lifetimes of the queue socket, the UDP manager and its ops, the timer, the op container and
    # the socket thread (golden: rust/crates/ee_won_net/src/golden_core.txt, recorded over QueueSocket.cpp, UDPManager.cpp,
    # SocketThread.cpp and AsyncOp.cpp before their hooks were answered in Rust, net round 25)
    "won_core_test": "won_ops_test",
    # the lobby hosts' network cases answered in Rust (ee_won_lobby netops.rs) against the deleted cases
    # (tests/won/won_netops_orig.h) over the real classes on 127.0.0.1
    "won_netops_test": "won_ops_test",
    # ServerConnection and ServerConnectionConnectOp over 127.0.0.1 with a stand-in peer authentication (golden:
    # rust/crates/ee_won_net/src/golden_servconn.txt, recorded over the C++ classes), then RoutingConnection's op list
    # and reply dispatch; its units are won_ops_test's (ServerConnection is header-only since R6 WONLobby round 12;
    # the driver binds the deleted unit's hooks, tests/won/won_servconn_cpp.h), set below the table
    "won_servconn_test": [],
    # SmartRoutingConnection (the client, group and member model, the ignore list, the chat commands, the snapshots)
    # over 127.0.0.1 with a routing server stand-in (golden: rust/crates/ee_won_net/src/golden_smartroute.txt, recorded
    # over the C++ class); its units (won_servconn_test's, the smart connection's, StringUtil) are set below the table
    "won_smartroute_test": [],
    # WONRouting's request helpers and its request and notification ops over 127.0.0.1 with a routing server
    # stand-in (golden: rust/crates/ee_won_net/src/golden_routeops.txt, recorded over the C++ op classes); its units
    # (won_servconn_test's, StringUtil) are set below the table
    "won_routeops_test": [],
    # the LAN lobby's messages, the original's WriteBuffer statements against ee_won's lan module
    "won_lan_test": [],
    # the lobby's game room (StagingLogic, LobbyGame's rules and summary), the original's statements against ee_won's
    # staging module
    "won_staging_test": [],
    # StagingLogic as a whole Rust object (stagingobj.rs): the original's methods over a scripted host against the
    # Rust object's calls out, op for op (golden: rust/crates/ee_won_lobby/src/golden_stagingobj.txt)
    "won_stagingobj_test": [],
    # the lobby's saved settings (LobbyPersistentData's files and rules), the original's statements against ee_won's
    # persist module
    "won_persist_test": [],
    # LobbyPersistentData and the Lobby* functions over it as one Rust object (persistobj.rs, R6 WONLobby round 15):
    # the original's statements (won_persistobj_orig.h) against the game's forwards, the state and files compared
    # after every step
    "won_persistobj_test": [],
    # the lobby's data model (LobbyModel's client, group, game and server lists), the original's statements against
    # ee_won's model module
    "won_model_test": [],
    # LanLogic's flow (what a message, a closed socket, a summary, a join status or a command does), the original's
    # statements against ee_won's lanlogic module
    "won_lanlogic_test": [],
    # LanLogic as a whole Rust object (lanobj.rs): the original's methods over a scripted host against the Rust
    # object's calls out, op for op (golden: rust/crates/ee_won_lobby/src/golden_lanobj.txt)
    "won_lanobj_test": [],
    # the game's LanLogic holding the shell's members (lanown.rs) against the golden's over LanLogicHost.cpp's cases
    # as they were, on the model's objects
    "won_lanmodel_test": [],
    # TextArea as a whole Rust object (textobj.rs): the original's methods and its segments' layout virtuals over a
    # scripted host against the Rust object's calls out, op for op (golden: rust/crates/ee_won_gui/src/golden_textobj.txt)
    "won_textobj_test": [],
    # InputBox as a whole Rust object (inputobj.rs): the original's methods over a scripted host against the Rust
    # object's calls out, op for op (golden: rust/crates/ee_won_gui/src/golden_inputobj.txt)
    "won_inputobj_test": [],
    # Label as a whole Rust object (labelobj.rs), the same way (golden: rust/crates/ee_won_gui/src/golden_labelobj.txt)
    "won_labelobj_test": [],
    # Splitter as a whole Rust object (splitobj.rs), the same way (golden: rust/crates/ee_won_gui/src/golden_splitobj.txt)
    "won_splitobj_test": [],
    # ListArea as a whole Rust object (listobj.rs), the same way (golden: rust/crates/ee_won_gui/src/golden_listobj.txt)
    "won_listobj_test": [],
    # MultiListArea, its rows and header as whole Rust objects (multiobj.rs), the same way (golden:
    # rust/crates/ee_won_gui/src/golden_multiobj.txt)
    "won_multiobj_test": [],
    # TreeArea and TreeItem as whole Rust objects (treeobj.rs), the same way (golden:
    # rust/crates/ee_won_gui/src/golden_treeobj.txt)
    "won_treeobj_test": [],
    # PopupMenu as a whole Rust object (menuobj.rs), the same way (golden: rust/crates/ee_won_gui/src/golden_menuobj.txt)
    "won_menuobj_test": [],
    # Scrollbar as a whole Rust object (barobj.rs), the same way; the scroll event traced as the type the C++ fires
    # (golden: rust/crates/ee_won_gui/src/golden_barobj.txt)
    "won_barobj_test": [],
    # Scroller and ScrollbarScroller as one whole Rust object (scrollerobj.rs) over real Rust bars, the same way
    # (golden: rust/crates/ee_won_gui/src/golden_scrollerobj.txt)
    "won_scrollerobj_test": [],
    # TextListItem's and MenuItem's measure and MenuItem's paint, the original statements over a recording
    # Graphics against ee_won's guidraw (golden: rust/crates/ee_won_gui/src/golden_itemobj.txt)
    "won_itemobj_test": [],
    # ScrollArea as a whole Rust object (paneobj.rs), the same way as Scrollbar's (golden:
    # rust/crates/ee_won_gui/src/golden_paneobj.txt)
    "won_paneobj_test": [],
    # Container as a whole Rust object (ctobj.rs), over a scripted world of components (golden:
    # rust/crates/ee_won_gui/src/golden_ctobj.txt)
    "won_ctobj_test": [],
    # Dialog as a whole Rust object (dialogobj.rs) over the container goldens' world (golden:
    # rust/crates/ee_won_gui/src/golden_dialogobj.txt)
    "won_dialogobj_test": [],
    # TabBar and TabCtrl as whole Rust objects (tabobj.rs) over the container goldens' world (golden:
    # rust/crates/ee_won_gui/src/golden_tabobj.txt)
    "won_tabobj_test": [],
    # ComboBox as a whole Rust object (comboobj.rs) over the container goldens' world and a model of its parts (golden:
    # rust/crates/ee_won_gui/src/golden_comboobj.txt)
    "won_comboobj_test": [],
    # RootContainer as a whole Rust object (rootobj.rs) over the container goldens' world, the grabbers, the images and
    # the window (golden: rust/crates/ee_won_gui/src/golden_rootobj.txt)
    "won_rootobj_test": [],
    # Button as a whole Rust object (btnobj.rs) over the container goldens' world: the radio groups, the default
    # buttons, the click sound and the event (golden: rust/crates/ee_won_gui/src/golden_btnobj.txt)
    "won_btnobj_test": [],
    # The child layouts (the manager and the eight instruction classes) as whole Rust objects (layoutobj.rs) over a
    # world of components (golden: rust/crates/ee_won_gui/src/golden_layoutobj.txt)
    "won_layoutobj_test": [],
    # Window as a whole Rust object (winobj.rs) over a world that models the platform window, the root and the
    # manager as logged host ops (golden: rust/crates/ee_won_gui/src/golden_winobj.txt)
    "won_winobj_test": [],
    # WindowManager's popup stack, modal dialog, message loop and focus as a Rust object (wmobj.rs) over a world
    # that models the platform, the windows and the components as logged host ops (golden:
    # rust/crates/ee_won_gui/src/golden_wmobj.txt)
    "won_wmobj_test": [],
    # MSButtonBase and the check box and radio button over it as whole Rust objects (msbtnobj.rs) over a logged draw
    # world (golden: rust/crates/ee_won_gui/src/golden_msbtnobj.txt)
    "won_msbtnobj_test": [],
    # WONButton as a whole Rust object (wonbtnobj.rs) over a logged world of texts, images and fonts with reference
    # counts (golden: rust/crates/ee_won_gui/src/golden_wonbtnobj.txt)
    "won_wonbtnobj_test": [],
    # the Windows skin's drawing helpers and MS control paints as Rust plans (mspaint.rs) against the original
    # statements over a logged Graphics (golden: rust/crates/ee_won_gui/src/golden_mspaint.txt)
    "won_mspaint_test": [],
    # the software raster surface as a whole Rust object (surface.rs) against the WON SDK's Surface.cpp
    # (golden: rust/crates/ee_won_gui/src/golden_surface.txt)
    "won_surface_test": [],
    # the skins' layouts (skinlay.rs: the combo boxes', scroll containers' and list controls' Virtual08, the column
    # headers, three desired sizes) against the original statements (golden: rust/crates/ee_won_gui/src/golden_skinlay.txt)
    "won_skinlay_test": [],
    # BackgroundGrabber as a whole Rust object (grabobj.rs) against the original statements over a traced world
    # (golden: rust/crates/ee_won_gui/src/golden_grabobj.txt)
    "won_grabobj_test": [],
    # Component wholly in Rust (compobj.rs) against the original statements over a traced world of components,
    # windows, events and grabbers (golden: rust/crates/ee_won_gui/src/golden_compobj.txt)
    "won_compobj_test": [],
    # WrappedText as a Rust object (wrapobj.rs) against the original statements over stand-in texts and fonts
    # (golden: rust/crates/ee_won_gui/src/golden_wrapobj.txt)
    "won_wrapobj_test": [],
    # StretchImage's settings as a Rust object (stretchobj.rs) against the original statements over stand-in images
    # (golden: rust/crates/ee_won_gui/src/golden_stretchobj.txt)
    "won_stretchobj_test": [],
    # the image and rectangle components' paints as Rust plans (guidraw.rs image_component_paint, rectangle_paint,
    # rectangle_3d_paint) against the original statements (golden: rust/crates/ee_won_gui/src/golden_compaint.txt)
    "won_compaint_test": [],
    # StretchImageFilter's pixel work (imgfilter.rs stretch_run) against the original CopyRawImage and RawStretch over
    # guidraw's plan (golden: rust/crates/ee_won_gui/src/golden_stretchpx.txt)
    "won_stretchpx_test": [],
    # the raw images' transparency masks (imgfilter.rs mask32, mask8) against Image.cpp's GetNative loops
    # (golden: rust/crates/ee_won_gui/src/golden_imgmask.txt)
    "won_imgmask_test": [],
    # the image filters' pixel loops (imgfilter.rs) against the original statements over stand-in raw images
    # (golden: rust/crates/ee_won_gui/src/golden_imgfilter.txt)
    "won_imgfilter_test": [],
    # PlatGraphics' hooks (platgfx.rs) against their original statements on copies of one real surface, at every
    # pixel scale (golden: rust/crates/ee_won_gui/src/golden_platgfx.txt)
    "won_platgfx_test": [],
    # PlatNativeImage's pixel work (platimg.rs: draws, scaled draws, raw copies, the raw images' native images, the
    # texture pack's copies, the hand cursor) against the original statements over one stand-in world (golden:
    # rust/crates/ee_won_gui/src/golden_platimg.txt)
    "won_platimg_test": [],
    # PlatGUIFont as a Rust object (platfont.rs) against its original statements on the platform fonts (golden-free:
    # the Rust tests check the font over the same face)
    "won_platfont_test": [],
    # PlatWindowManager as a Rust object (platwm.rs) against its original statements over one stand-in world of
    # windows and the platform's window system
    "won_platwm_test": [],
    # PlatGUIWindow as a Rust object (platwin.rs) against its original statements over one stand-in world of the
    # Window base, its root and events, the platform manager and the cursors
    "won_platwin_test": [],
    # the GUI hosts' cases R6 WON round 33 composed in Rust (guisplit.rs) against the deleted cases over a stand-in world
    "won_guisplit33_test": [],
    # ComponentConfig::ReadConfig_Unsafe in Rust (R6 WON round 34: cfgload.rs) against its original body over a stand-in
    # world: the failure paths, the exceptions and the parse-time report no LAN game reaches; each host op mutated
    "won_cfgload34_test": [],
    # the config subclasses' bodies in Rust (R6 WON round 34: cfgbody.rs) against their original statements over a
    # stand-in world: the branches the lobby's files never take; each host op mutated
    "won_cfgbody34_test": [],
    # StagingLogic's and InitLogic's flows (hosting, joining, leaving, readying, kicks, game actions; the start-up
    # checks and the advert's lines), the original's statements against ee_won's flow module
    "won_flow_test": [],
    # RoutingLogic's decisions (room flags, Quick Play's pick, the friend search, the default server), the original's
    # statements against ee_won's routing module
    "won_routing_test": [],
    # WONServer's exchange (ServerRequestOp's RunHook and CallbackHook over scripted servers, the time limits, the
    # ping requests and replies, MultiPingOp's rules and order, the context's shuffle), the original's statements
    # against ee_won's server module
    "won_server_test": [],
    # WONGUI's layout arithmetic (rectangles, sizes, the child layout instructions and layouts, the LAYOUT rule), the
    # original's statements against ee_won's guilayout module
    "won_guilayout_test": [],
    # WONGUI's scrolling (the scrollbar's thumb and steps, the scroll area's clamp and view, the scrollers'
    # conditions), the original's statements against ee_won's guiscroll module
    "won_guiscroll_test": [],
    # WONGUI's input box text model (the selection, cursor moves, deletes, paste limit, blink, mouse character and
    # scroll), the original's statements against ee_won's guiedit module
    "won_guiedit_test": [],
    # WONGUI's list lines and selection (the line at a y, visibility, stacking, the selectable walk, the keys, the
    # scrolls of inserts, refreshes and deletes), the original's statements against ee_won's guilist module
    "won_guilist_test": [],
    # WONGUI's focus rules, hit-test verdict and buttons' state machine, the original's statements against ee_won's
    # guifocus module
    "won_guifocus_test": [],
    # WONGUI's word wrap (WrappedText's breaks and rewrap rule), the original's loop against ee_won's guiwrap module
    "won_guiwrap_test": [],
    # WONGUI's rich text area (the chat: segments on lines, the wrap, limits, renumbering, the segment and
    # character under a point, the selection, scrolls, the text splits and the lobby's format commands), the
    # original's statements against ee_won's guitext module
    "won_guitext_test": [],
    # WONGUI's compound controls (the combo box's list size and keys, the tab control's bars, scroll, page and
    # arrow keys, the splitter's split, panes and bars), the original's statements against ee_won's guictl module
    "won_guictl_test": [],
    # WONGUI's multi-column lists and tree rows (the column resizes and places, the header's buttons, sorts and
    # resize edges, the tree's +/- box and child places), the original's statements against ee_won's guimulti module
    "won_guimulti_test": [],
    # WONGUI's tree list (the walks over the items, the range, last-child, open, scroll, insert, remove, sort and
    # mouse rules), the original's statements against ee_won's guitree module
    "won_guitree_test": [],
    # WONGUI's menus' keys and choices (a popup menu's keys and submenus, the menu bar's keys, items, menus,
    # presses and events), the original's statements against ee_won's guimenu module
    "won_guimenu_test": [],
    # WONGUI's event dispatch decisions (a window's mouse, keys, double click, resize, hover and cursor; the window
    # manager's timer step, popups, focus and capture; the root's window drag; a container's mouse child, desired
    # size and insert place), the original's statements against ee_won's guievent module
    "won_guievent_test": [],
    # WONGUI's config readers' key tables (the instruction keys, the flag and value names), the original's compares
    # against ee_won's guiconf tables, the names through the real GUIString
    # the resource configs' table reader (cfgtab.rs) against the 45 handlers' original statements over the shipped
    # resource files and random instructions (golden: rust/crates/ee_won_gui/src/golden_cfgtab.txt)
    "won_cfgtab_test": "won_guiconf_test",
    "won_guiconf_test": [],
    # WONGUI's config readers' integer expressions and operand names, the original's statements against ee_won's
    # guicfg module (the port's exception-carrying wrapper included)
    "won_guicfg_test": [],
    # WONGUI's popups' places, mouse windows and ending presses, the modality and the popup menus' timing, the
    # original's statements against ee_won's guiwin module
    "won_guiwin_test": [],
    # the lobby dialogs' decisions (the create and OK buttons, the skill, the LAN port, the adapters' order, the
    # status dialog's sizes), the original's statements against ee_won's dialogs module
    "won_dialogs_test": [],
    # the lobby's eight small dialogs as one Rust object (golden: rust/crates/ee_won_lobby/src/golden_lobbydlg.txt)
    "won_lobbydlg_test": [],
    # DialogLogic and its status and OK/Cancel boxes in Rust (golden: rust/crates/ee_won_lobby/src/golden_dlglogic.txt)
    "won_dlglogic_test": [],
    # RoomDialog, TOUDialog, BadUserDialog and ChooseNetworkAdapterDialog as lobby dialog kinds (golden:
    # rust/crates/ee_won_lobby/src/golden_lobbyscr.txt)
    "won_lobbyscr_test": [],
    # the credits: ScrollingTextComponent (golden: rust/crates/ee_won_lobby/src/golden_scrolltext.txt) and CreditsDialog as
    # a lobby dialog kind (golden_credits.txt)
    "won_credits_test": [],
    # ClientOptionsPopup, GameOptionsPopup and FriendOptionsPopup as one Rust object (golden:
    # rust/crates/ee_won_lobby/src/golden_lobbypopup.txt)
    "won_lobbypopup_test": [],
    # GameBrowserCtrl, GameStagingCtrl, LobbyOptionsCtrl and GameUserListCtrl as one Rust object (golden:
    # rust/crates/ee_won_lobby/src/golden_lobbyctl.txt)
    "won_lobbyctl_test": [],
    # ServerListCtrl and its rows as lobbyctl.rs kind ServerList (srvlistctl.rs): the original statements over a
    # scripted host against the Rust object's calls out, op for op (golden: rust/crates/ee_won_lobby/src/golden_srvlist.txt)
    "won_srvlist_test": [],
    # ChatCtrl as lobbyctl.rs kind Chat (chatctl.rs), the same way (golden: rust/crates/ee_won_lobby/src/golden_chatctl.txt)
    "won_chatctl_test": [],
    # the other Internet controls as lobbyctl.rs kinds (netctl.rs), the same way (golden:
    # rust/crates/ee_won_lobby/src/golden_netctl.txt)
    "won_netctl_test": [],
    # the lobby's rows (RoomListItem, FriendsListItem, UserListItem, GameUserListItem) as Rust rows (rows.rs over
    # rowobj.rs's shells): the original statements over a stand-in world of lists, graphics, fonts, images and model
    # objects (golden: rust/crates/ee_won_lobby/src/golden_rowobj.txt)
    "won_rowobj_test": [],
    # EELobbyGame and its player slots as one Rust object (golden: rust/crates/ee_won_lobby/src/golden_eegame.txt)
    "won_eegame_test": [],
    # EELobbyConnectDialog and EELobbyFileDialog as lobby dialog kinds (golden: rust/crates/ee_won_lobby/src/golden_eedlg.txt)
    "won_eedlg_test": [],
    # EELobbyColorButton and its chooser as Rust objects (golden: rust/crates/ee_won_lobby/src/golden_eecolor.txt)
    "won_eecolor_test": [],
    # the EE lobby's glue (EELobbyInit, EELobbyMisc, EELobbyInterface's decisions) in Rust (golden:
    # rust/crates/ee_won_lobby/src/golden_eeglue.txt)
    "won_eeglue_test": [],
    # GetWONStatusString's choice (statusstr.rs) against the original switch over every status
    "won_statusstr_test": [],
    # the lobby shells' event choices (evmap.rs, R6 WONLobby round 29) against the original switches over every type
    "won_evmap_test": [],
    # the control hosts' cases made Rust (hostops.rs, R6 WONLobby round 29) against the deleted code over a stand-in
    # world (tests/won/won_hostops_world.h)
    "won_hostops_test": [],
    # StagingLogic's and LanLogic's host cases made Rust (lobbyops.rs, R6 WONLobby round 29) against the deleted
    # cases over a stand-in world (tests/won/won_lobbyops_world.h)
    "won_lobbyops_test": [],
    # the round 32 moves no LAN game runs (netdisp.rs, lobbyrun.rs, lobbycfg.rs, rootscreen.rs, gluesplit.rs) against
    # their deleted C++ over a stand-in world, with mutations (R6 WON round 33)
    "won_split32_test": [],
    # the EE lobby window's functions made Rust (eewindow.rs, R6 WONLobby round 29) against the deleted functions
    # over a stand-in world (tests/won/won_eewindow_world.h)
    "won_eewindow_test": [],
    # the game's WON front end made whole Rust (ee_won_lobby wonnet.rs, R6 WON round 31) against the deleted
    # EEWonNet.cpp over a stand-in world (tests/won/won_wonnet_world.h; the host's statements are ee/EEWonNetHost.inl)
    "won_wonnet_test": [],
    # WONLobbyPrv's methods and the lobby model's buffer methods made Rust (ee_won_lobby lobbyprv.rs, modelbuf.rs, R6 WON
    # round 33) against the deleted bodies over a stand-in world (tests/won/won_lobby33_world.h)
    "won_lobby33_test": [],
    # EELobbyFileTransfer, its SendFileOp and the EE lobby's sounds as Rust objects (golden:
    # rust/crates/ee_won_lobby/src/golden_eexfer.txt)
    "won_eexfer_test": [],
    # PingLogic (with PingGameOp), AccountLogic and InitLogic as Rust objects (golden:
    # rust/crates/ee_won_lobby/src/golden_logics.txt)
    "won_logics_test": [],
    # RoutingLogic as a Rust object (golden: rust/crates/ee_won_lobby/src/golden_routelogic.txt)
    "won_routelogic_test": [],
    # RoutingLogic's connection requests (routelogic.rs conn_request) against the RoutingLogic.cpp cases and
    # RoutingConnection helpers they replaced (golden: rust/crates/ee_won_lobby/src/golden_routeconn.txt)
    "won_routeconn_req_test": [],
    # the lobby model (LobbyModel.cpp's classes) as Rust objects over stand-in shells (golden:
    # rust/crates/ee_won_lobby/src/golden_modelobj.txt)
    "won_modelobj_test": [],
    # WONGUI's PNG and JPEG decoders over the lobby's pictures and every PNG colour type (golden:
    # tests/won/won_image_golden.txt, recorded over the original libpng 1.0 and libjpeg 6b decoders; both are
    # Rust now: ee_won_gui's imgdec.rs and ee_base's jpeg.rs, R6 WON round 41). won_jpeg_test, JPGDecoder's
    # statements on libjpeg 6b against jpeg.rs, left with libjpeg (2026-11-17); its golden
    # (rust/crates/ee_won_gui/src/golden_jpeg.txt) is replayed by cargo
    "won_image_test": [],
    # the image classes whole in Rust (R6 WONLobby round 24: imgobj.rs, the images, filters and decoders) against the
    # original statements (tests/won/won_imgobj_orig.h) over one world: random sequences, the decoders and the pack
    "won_imgobj_test": [],
    # ComponentConfig's readers, look-ups, map and instructions, ResourceConfig and ResourceConfigTable whole in Rust
    # (R6 WONLobby round 25: compcfg.rs) against the deleted units' statements (tests/won/won_compcfg_orig.h) over one
    # world: random runs of the tree's steps, traces and censuses
    "won_compcfg_test": [],
    # StringUtil's case maps and compares (D6: ASCII only), the original's loops against the forwarders
    "won_strcase_test": [],
    # StringParser, the forwarders to ee_won's parser (golden: rust/crates/ee_won_net/src/golden_parse.txt)
    "won_parse_test": [],
    # FileReader / FileWriter (golden: rust/crates/ee_won_net/src/golden_file.txt)
    "won_file_test": [],
    # ConfigParser, the lobby's .cfg reader (golden: rust/crates/ee_won_net/src/golden_config.txt)
    "won_config_test": [],
    # ConfigParser whole in Rust (WON round 21): the original statements (tests/won/won_cfgparser_orig.h) against the
    # game's class over ee_won_net cfgparser.rs, random sequences
    "won_cfgparser_test": [],
    # AuthContext's secrets, community data and hashes, and its login data as one object: the original's statements
    # against ee_won's authctx and authlogin modules (golden: rust/crates/ee_won_net/src/golden_authlogin.txt)
    "won_auth_test": [],
    # the directory server's entity replies (golden: rust/crates/ee_won_net/src/golden_dir.txt)
    "won_dir_test": [],
    # the directory server's ops (every request's bytes, the status replies, the multi-directory accounting, the
    # find's parser choice, the listing's grouping), the original's statements against ee_won's dirops module
    "won_dirops_test": [],
    # WONDir's entity changes as whole ops (every op's request and status replies), the original's statements
    # against the Rust ops (ee_won dirchange.rs) through their C ABI (golden: rust/crates/ee_won_net/src/golden_dirop.txt)
    "won_dirop_test": [],
    # the routing server's protocol (every routing op's request and reply, the notifications, the user status
    # datagram, the group list request, the connection's header, dispatch rule and table), the original's
    # statements against include/ee/wonapi/WONRoutingMsg.h over ee_won's routemsg module
    "won_routemsg_test": [],
    # WONDB (ProfileData's shim over the Rust profile (the drivers' copy), the DBProxy family's, the contest's and the event report's
    # requests and replies), the original's statements against tests/won/won_db_msg.h over ee_won's db module
    "won_db_test": [ROOT / "tests" / "won" / "won_profiledata.cpp"],
    # GetCertOp (its requests, replies and the whole op's steps), the original's statements against the Rust op
    # (ee_won getcert.rs) through its hooks over stand-ins (goldens: rust/crates/ee_won_net/src/golden_cert.txt,
    # golden_getcert.txt)
    "won_cert_test": [],
    # WONMisc's HTTP (HTTPGetOp's dates, lines, request and URL split, URL, HTTPCache's ids and names), the
    # original's statements against tests/won/won_http_glue.h over ee_won's http module and the URL unit
    # (golden: rust/crates/ee_won_net/src/golden_http.txt)
    "won_http_test": [],
    # WONMisc's FTP and patch code (FTPGetOp's URL, commands and reply steps; the version and patch records; the
    # version filter; the patch ops' requests and replies), the original's statements against
    # tests/won/won_ftp_msg.h and won_patch_msg.h over ee_won's ftp and patch modules
    "won_misc_test": [],
    # DetectFirewallOp as a whole op (its steps over scripted sockets and receive ops), the original's statements
    # against the Rust op (ee_won fwop.rs) through its hooks (golden: rust/crates/ee_won_net/src/golden_fwop.txt)
    "won_fwop_test": [],
    # WONInternal's admin ops (the key ops', account's, version and patch ops' requests and replies), the original's
    # statements against tests/won/won_admin_msg.h over ee_won's admin module
    "won_admin_test": [],
    # WONInternal's admin ops as whole ops (every op's request and replies), the original's statements against the
    # Rust ops (ee_won adminop.rs) through their C ABI (golden: rust/crates/ee_won_net/src/golden_adminop.txt)
    "won_adminop_test": [ROOT / "tests" / "won" / "won_profiledata.cpp"],
    # WONDB's contest call and event report ops, WONMisc's patch status report and WONServer's ping op as whole ops
    # (requests, replies, Reset), the original's statements against the Rust ops (ee_won reqops.rs) through their C
    # ABI (golden: rust/crates/ee_won_net/src/golden_reqops.txt)
    "won_reqops_test": [],
    # WONDir's list, multi-list, alias, find and get-service ops and WONDB's get and update account ops as whole ops
    # (requests, replies, Reset, the results), the original's statements against the Rust ops (ee_won reqdir.rs)
    # through their C ABI (golden: rust/crates/ee_won_net/src/golden_reqdir.txt)
    "won_reqdir_test": [ROOT / "tests" / "won" / "won_profiledata.cpp"],
    # WONDB's create account op and WONRouting's group list request op as whole ops (requests, replies, Reset, the
    # keys, the group map read again), the original's statements against the Rust ops (ee_won reqlast.rs) through
    # their C ABI (golden: rust/crates/ee_won_net/src/golden_reqlast.txt)
    "won_reqlast_test": [ROOT / "tests" / "won" / "won_profiledata.cpp"],
    # WONMisc's GetVersionOp and FindPatchOp as whole ops (the directory request, the versions and patches read from
    # its listing, the version checks and patch lists), the original's statements against the Rust ops (ee_won
    # verop.rs) through their C ABI (golden: rust/crates/ee_won_net/src/golden_verop.txt)
    "won_verop_test": [],
    # the Rust op base and the ops on it (MultiPingOp, FilePushOp, FTPGetOp): the original's statements against the
    # Rust ops (ee_won hostop.rs, multiping.rs, filepush.rs, ftpop.rs) through the base's one call over a stand-in
    # (golden: rust/crates/ee_won_net/src/golden_hostop.txt)
    "won_hostop_test": [],
    # WONInternal's TitleConfig and CommunityConfig (the instructions' children and errors, PostParse's rules, the
    # texts), the original's statements against tests/won/won_titlecfg_msg.h over ee_won's titlecfg module
    # (golden: rust/crates/ee_won_net/src/golden_titlecfg.txt)
    "won_titlecfg_test": [],
    # TitleConfig and CommunityConfig whole in Rust (WON round 22): the C++ classes as they were
    # (tests/won/won_titlecfg_orig.h, over the game's ConfigObject) against ee_won_net titleobj.rs, random title files
    "won_titleobj_test": [WON_SRC / "WONConfig" / "ConfigObject.cpp"],
    # WONAuth's peer authentication (PeerAuthClient's and PeerAuthServer's handshake) and AuthSession, the original's
    # statements against tests/won/won_peerauth_msg.h over ee_won's peerauth module and its session object
    # (golden: rust/crates/ee_won_net/src/golden_peerauth.txt)
    "won_peerauth_test": [],
    # the certificate classes, the peer data and PeerAuthClient / PeerAuthServer: the original's statements
    # (tests/won/won_auth_orig.h) against the game's classes over ee_won's peerobj module (golden:
    # rust/crates/ee_won_net/src/golden_peerobj.txt)
    "won_peerobj_test": [],
    # PeerAuthOp and PeerAuthServerOp: the original's statements against the Rust ops on the op base (golden:
    # rust/crates/ee_won_net/src/golden_peerop.txt)
    "won_peerop_test": "won_peerobj_test",
    # AuthContext's peer sessions and certificate flow, the original's statements against ee_won's authflow object
    # over the same stand-ins (golden: rust/crates/ee_won_net/src/golden_authflow.txt)
    "won_authctx_test": [],
    # HTTPEngine (HTTPSession, HTTPConnection), the original's statements against ee_won's httpengine objects over the
    # same stand-ins (golden: rust/crates/ee_won_net/src/golden_httpengine.txt)
    "won_httpengine_test": [],
    # FindPatchOp's patch choice, DetectFirewallOp's request, reply and wait, RegAuth's password and port, the
    # original's statements against tests/won/won_miscops_glue.h over ee_won's miscops module
    # (golden: rust/crates/ee_won_net/src/golden_miscops.txt)
    "won_miscops_test": [],
    # HTTPCache's index file (cachemap.dat read and written on the Rust file layer, the kept entries and the deleted
    # files), the original's statements over the real FileReader / FileWriter against won_cachemap_glue.h over ee_won's
    # cachemap module
    "won_cachemap_test": [],
    # WONFile's path logic (golden: rust/crates/ee_won_net/src/golden_path.txt)
    "won_path_test": [],
    # RegKey on config.yaml (golden: rust/crates/ee_won_net/src/golden_regkey.txt)
    "won_regkey_test": [],
    # RegAuth's settings on config.yaml through the Rust RegKey (golden: rust/crates/ee_won_net/src/golden_regauth.txt,
    # recorded over RegAuth.cpp before its port in net round 27)
    "won_regauth_test": [],
    # the lobby's chat command parser (golden: rust/crates/ee_won_lobby/src/golden_chat.txt)
    "won_chat_test": [],
    # ChatCommandParser whole in Rust (chatobj.rs, R6 WONLobby round 17): ChatCommandParser.cpp's statements as they
    # were (tests/won/won_chatparser_orig.h) against the game's forwards, each over real model shells
    "won_chatparser_test": [],
    # the lobby dialogs', popups' and controls' strings as resource rows (string_row, R6 WONLobby round 17) against
    # the switches they replaced (LobbyDialogHost.cpp's AdminString and PopupString, LobbyCtrlHost.cpp's CtlString)
    "won_restext_test": [],
    # the Windows skin's concrete widgets as shell kinds (shell_ms.rs, R6 WONLobby round 20): the deleted classes'
    # statements over a scripted world against the kinds, op for op
    "won_shell_test": [],
    # the table setters that call a widget's Rust object (cfgset.rs, R6 WONLobby round 27): WONCfgTable.inl's cases
    # as they were (tests/won/won_cfgset_orig.h) over the game's classes, their forwards' Rust calls traced, against
    # cfgset.rs's descriptions; and the census of the setters it answers
    "won_cfgset_test": [],
    # the WON skin's widgets and the skin as Rust (shell_won.rs, skinobj.rs, R6 WONLobby round 23): the deleted classes'
    # statements over a scripted world against the kinds and the skin, op for op
    "won_wonskin_test": [],
    # the lobby's events as Rust objects (lobbyevt.rs, R6 WONLobby round 18): the original 43 classes
    # (tests/won/won_lobbyevt_orig.h) against the makers and readers of WONLobbyEvents.h, members and references
    "won_lobbyevt_test": [],
    # WONGUI's GUIStringData (golden: rust/crates/ee_won_gui/src/golden_guistring.txt)
    "won_guistring_test": [],
    # GUIStringData's buffer: the original's edits against guistrobj.rs (golden: rust/crates/ee_won_gui/src/golden_guistrobj.txt)
    "won_guistrobj_test": [],
    # Graphics: the original's statements against gfxobj.rs under traced hooks (golden: rust/crates/ee_won_gui/src/golden_gfxobj.txt)
    "won_gfxobj_test": [],  # (Graphics.cpp as it was: won_gfxobj_port.h)
    # Window::GetFont's font cache: the original's std::map statements against fontmap.rs (no units)
    "won_fontmap_test": [],
    # ConfigObject / ConfigValue, the .cfg grammar (golden: rust/crates/ee_won_net/src/golden_cfgobj.txt)
    "won_cfgobj_test": [WON_SRC / "WONConfig" / "ConfigObject.cpp"],
    # ConfigObject whole in Rust (WON round 21): the original statements (tests/won/won_cfgobject_orig.h) against the
    # game's class over ee_won_net cfgobject.rs, random config files through one subclass on each
    "won_cfgobject_test": [WON_SRC / "WONConfig" / "ConfigObject.cpp"],
    # LobbyConfig a Rust record (R6 WON lobby/net round 40: lobbyconf.rs): the original class over the original
    # ConfigObject against the game's over cfgobject.rs, the same WONLobby.cfg texts, every value compared
    "won_lobbyconf_test": [WON_SRC / "WONConfig" / "ConfigObject.cpp"],
    # R6 WON GUI round 35: the cursors as one Rust object (cursorobj.rs) against the original Cursor, CursorRef,
    # ComponentCursor and PlatCursor, the standard cursors' table and the window's cursor change over a counted world;
    # every host op mutated; the clipboard (clipobj.rs) against PlatClipboard.cpp's bodies
    "won_win35_test": [],
}
WON_TESTS["won_servconn_test"] = [*WON_TESTS["won_ops_test"],
                                  *[f for f in sorted((WON_SRC / "WONRouting").glob("Routing*.cpp"))]]
WON_TESTS["won_routeops_test"] = [*WON_TESTS["won_servconn_test"]]
# WONRouting's RoutingGetUserStatusOp over 127.0.0.1 with a routing server stand-in (golden:
# rust/crates/ee_won_net/src/golden_userstatus.txt, recorded over the C++ class); its units are won_ops_test's (the op
# is header-only since net round 26)
WON_TESTS["won_userstatus_test"] = WON_TESTS["won_ops_test"]
# RustServerOp's host calls that need no C++ object (the clock, the CRT's random numbers, an address, the op's file,
# the files it measures, the web proxy file) through the op's own call path (golden:
# rust/crates/ee_won_net/src/golden_serverop.txt, recorded over ServerOp.cpp's HostCall); its units are
# won_ops_test's (the maker of the Rust ops' C++ op is AsyncOp.cpp's since R6 WON round 38)
WON_TESTS["won_serverop_test"] = [*WON_TESTS["won_ops_test"]]
# RustServerOp's certificate and auth context calls and the AuthContext class, through the op's own call path with
# real certificates (golden: rust/crates/ee_won_net/src/golden_authhost.txt, recorded over ServerOp.cpp's HostCall and
# AuthContext.cpp); the same units as won_serverop_test
WON_TESTS["won_authhost_test"] = WON_TESTS["won_serverop_test"]
# the HTTP cache and its entries through the HTTP get op's own cache calls (golden:
# rust/crates/ee_won_net/src/golden_httpcache.txt, recorded over HTTPCache.cpp and ServerOp.cpp's HostCall, before the
# classes moved into ee_won httpcache.rs); the same units as won_serverop_test
WON_TESTS["won_httpcache_test"] = WON_TESTS["won_serverop_test"]
# the peer sessions over real sockets on 127.0.0.1: a real peer authentication's sessions and keys, the transforms
# (ADD_CRYPT) and messages through them, the auth context's session cache, sessions made with a known key (golden:
# rust/crates/ee_won_net/src/golden_authsession.txt, recorded over AuthSession.cpp and ServerOp.cpp's HostCall before
# the session became an ee_won handle in round 22: hostauth.rs); the same units as won_serverop_test
WON_TESTS["won_authsession_test"] = WON_TESTS["won_serverop_test"]
# the op base's socket and op calls over real sockets on 127.0.0.1: the sockets' bind, listen, port, length field,
# flags, close and kill, the blocking connect, sends and receives, the socket ops' results and settings, the ops'
# status, kill and runs, the queue (golden: rust/crates/ee_won_net/src/golden_hostsock.txt, recorded over ServerOp.cpp's
# HostCall before these calls were answered in Rust in net round 23: hostsock.rs); the same units as
# won_serverop_test
WON_TESTS["won_hostsock_test"] = WON_TESTS["won_serverop_test"]
# the op base's own calls and the AsyncOp machinery behind them over real sockets on 127.0.0.1: the op's status, mode,
# time left, timeout and Finish, ServerOp's members, the tracker, the timers' and repeating receives' completions, a
# completion called, references, another Rust op's numbers and bytes, a server context's addresses, an HTTP session's
# AddOp, a new peer authentication op (golden: rust/crates/ee_won_net/src/golden_opcore.txt, recorded over ServerOp.cpp's
# HostCall, AsyncOp.cpp and AsyncOpWithTracker.cpp before they moved into Rust in net round 24); the same units as
# won_serverop_test
WON_TESTS["won_opcore_test"] = WON_TESTS["won_serverop_test"]
# HTTPSession and HTTPConnection over real sockets on 127.0.0.1 with a server stand-in: a get on a new connection,
# the socket reused, a new one after the server closed, a kill of queued gets (golden:
# rust/crates/ee_won_net/src/golden_httpsession.txt, recorded over HTTPEngine.cpp before its hooks moved into Rust in
# net round 26: httpcpp.rs); the same units as won_serverop_test
WON_TESTS["won_httpsession_test"] = WON_TESTS["won_serverop_test"]
# GameSpySupport and the GameSpy Query & Reporting SDK over 127.0.0.1 with a master server stand-in (golden:
# rust/crates/ee_won_net/src/golden_gamespy.txt, recorded over GameSpySupport.cpp, gqueryreporting.c and nonport.c before
# they moved into ee_won gamespy.rs in net round 28); the same units as won_serverop_test (the service lookup's op)
WON_TESTS["won_gamespy_test"] = WON_TESTS["won_serverop_test"]
# CDKey's registry and file storage (ee_won cdkeystore.rs) against the original statements of AuthContext.cpp,
# run against run on a scratch config.yaml; the same units as won_serverop_test
WON_TESTS["won_cdkeystore_test"] = WON_TESTS["won_serverop_test"]
# R6 WON round 33's network moves (CDKey whole, DirMakeEntity, RustServerOp's settings and requests, RoutingOp's
# members, the user status op's settings, ThreadBase::Stop) against the original statements copied into the driver
WON_TESTS["won_net33_test"] = WON_TESTS["won_serverop_test"]
# R6 WON round 34: the directory's entities whole in Rust (dirlist.rs, dirread.rs, the C++ DirList) against
# DirEntity and its readers as they were (won_direntity_orig.h and the driver's copies)
WON_TESTS["won_dir34_test"] = []
# R6 WON round 34 (net, second batch): DNSTestOp whole in Rust (dnstest.rs) against the classes as they were; the
# op machinery and the core: won_serverop_test's units
WON_TESTS["won_net34_test"] = WON_TESTS["won_serverop_test"]
# the lobby model reading the routing server's records in Rust (modelobj.rs route_record_op) against RoutingOp.cpp's
# copies, RoutingLogic.cpp's cases and LobbyModelHost.cpp's reads as they were, on real routing ops (golden:
# rust/crates/ee_won_lobby/src/golden_routerec.txt); won_servconn_test's units (a connection binds the core)
WON_TESTS["won_routemodel_test"] = WON_TESTS["won_servconn_test"]
# WONAPICore as a Rust object (apicore.rs) against WONAPI.cpp's statements copied into the driver, over the same op
# container, timer and thread shims; won_ops_test's units
WON_TESTS["won_apicore_test"] = WON_TESTS["won_ops_test"]
WON_TESTS["won_smartroute_test"] = [*WON_TESTS["won_servconn_test"],
                                    *sorted((WON_SRC / "WONRouting").glob("SmartRouting*.cpp"))]
# the lobby dialog host's and the EE game host's compound cases R6 WON round 34 composed in Rust (dlgsplit.rs, the
# bad user row rows.rs BadUser) against the deleted code over a stand-in world, with mutations
WON_TESTS["won_dlg34_test"] = []
# the control host's compound cases R6 WON round 35 composed in Rust (hostops.rs split_op, lobbycfgrd.rs's
# SetComponent calls) against the deleted LobbyNetCtrlHost.cpp code over a stand-in world, every new op skipped in turn
WON_TESTS["won_ctl35_test"] = []
# the lobby logics' host cases R6 WON lobby and network round 35 composed in Rust (logicsplit.rs) against the deleted
# cases over a stand-in world, every new op skipped in turn
WON_TESTS["won_logic35_test"] = []
# the lobby logics' one shell (R6 WON lobby and network round 36: logicshell.rs's routes, dialog rows and completions)
# against the six classes as they were, every route spoiled in turn
WON_TESTS["won_shell36_test"] = []
# the logics' host cases R6 WON lobby and network round 36 composed in Rust (lobbyops.rs) that no LAN game reaches,
# against the deleted cases, every new op skipped in turn
WON_TESTS["won_host36_test"] = []
# the lobby's ping op (R6 WON lobby and network round 36: a UDPManagerSendRecvOp with a Rust body) against the
# original PingGameOp over a real UDPManager on 127.0.0.1, with mutations; its units are won_ops_test's
WON_TESTS["won_ping36_test"] = WON_TESTS["won_ops_test"]
# EEAWonNet whole in Rust (R6 WON lobby and network round 37, fork A: ee_won_lobby wonaction.rs) against the class as
# it was (tests/won/won_action37a_orig.h) over a stand-in UI with real lists and labels, every host op skipped in turn
WON_TESTS["won_action37a_test"] = []
# the network library's moves of R6 WON lobby and network round 37 that no other driver covers (InitLogic's SaveTOU:
# ee_won_lobby flow.rs) against the original statements over real files
WON_TESTS["won_net37_test"] = []


# A WON or network test program links the game's Rust library without the game's C++ and SDL. The objects it takes
# from the library's merged crates also hold calls into those (the crate restructure, docs/progress/
# crate-restructure.md R1), which the program never makes: its linker leaves them unresolved.
TEST_LINK_LOOSE = {"windows": ["/FORCE:UNRESOLVED"], "linux": ["-Wl,--unresolved-symbols=ignore-all"],
                   "macos": ["-Wl,-undefined,dynamic_lookup"]}


def test_include_path(first_inc=None):
    """The include path of a tests/won or tests/net program's game units."""
    inc = [*([first_inc] if first_inc else []), ROOT / "include", *[ROOT / "src" / d for d in ee.EEX_INCLUDE_DIRS]]
    # the original units' copies (tests/net/orig_*) include the Rust headers by the names they had before the crate
    # restructure: forwarding headers to the module headers, after the include path
    inc.append(ROOT / "tests" / "net" / "rust_names")
    # the WON classes' members only the drivers use (ee/wonapi/WONDriver.h: EE_WON_DRV)
    inc.append(ROOT / "tests" / "won" / "drv")
    return inc


TEST_DEFINES = ["EE_STATIC", "WIN32", "NDEBUG", "_WINDOWS", "EE_WON_DRIVER"]
LLE_SRC = ROOT / "src" / "Low-Level Engine"


def test_unit_defines(src):
    """A test program unit's defines: an engine unit gets the engine's module define (tools/ee.py MODULE_FLAGS "lle"),
    as tcptest's do."""
    return [*TEST_DEFINES, *(["LOWLEVELENGINE_EXPORTS"] if LLE_SRC in pathlib.Path(src).parents else [])]


WIN_GAME_FLAGS = ["-fms-compatibility", "-fms-extensions", "-fms-compatibility-version=19.44", "/Zc:wchar_t",
                  "-fdelayed-template-parsing", "-fno-strict-aliasing", "-fwrapv", "/GR", "/EHsc", "-Wno-everything"]


def win_test_compile(t, src, inc, game=True):
    """The clang-cl command (without /c and /Fo) of one Windows test program unit: a game unit (its source and the
    units it links) in the game's dialect, else standard code."""
    flags = WIN_CXX + (WIN_GAME_FLAGS if game else [])
    if LLE_SRC in pathlib.Path(src).parents:   # no exported inline members of the classes it does not link
        flags = flags + ["/Zc:dllexportInlines-"]
    return [t.clang(), *flags, *[f"/I{i}" for i in inc], *[f"/D{d}" for d in test_unit_defines(src)], str(src)]


def test_game_units():
    """Every game unit the tests/won and tests/net programs compile, once: [(program, source, first_inc)]. The
    include trims (tools/include_trim.py) count them among a header's users: the drivers compile game headers and
    .inl hosts outside the exe's units."""
    seen, res = set(), []
    progs = [("won", n, u, None) for n, u in WON_TESTS.items()]
    progs += [("net", n, *(u if isinstance(u, tuple) else (u, None))) for n, u in NET_TESTS.items()]
    for folder, name, units, first_inc in progs:
        if isinstance(units, str):
            units = WON_TESTS[units]
        for src in [ROOT / "tests" / folder / f"{name}.cpp", *units]:
            key = (str(src).lower(), str(first_inc))
            if key not in seen:
                seen.add(key)
                res.append((name, pathlib.Path(src), first_inc))
    return res


def build_won_test(t, name, units, folder="won", first_inc=None):
    """One tests/won (or tests/<folder>) program: its source and units in the game's dialect and include path (module
    won's defines), the platform layer as standard code -> the executable. first_inc: a directory searched before the
    include path (stand-in headers)."""
    out = t.out / f"{folder}_test" / name
    out.mkdir(parents=True, exist_ok=True)
    exe = out / (name + t.exe_suffix)
    game = [ROOT / "tests" / folder / f"{name}.cpp", *units]
    inc = test_include_path(first_inc)
    unit_defs = test_unit_defines
    objs = []
    if t.os == "windows":
        env = windows_env()
        for src in [*game, *platform_sources(t)]:
            obj = out / (pathlib.Path(src).stem.replace(" ", "_") + ".obj")
            cmd = win_test_compile(t, src, inc, src in game)
            run([*cmd[:-1], "/c", f"/Fo{obj}", cmd[-1]], env=env)
            objs.append(obj)
        # the session drivers define Rust functions the engine's inlines call (their stand-ins): theirs come first
        multiple = ["/FORCE:MULTIPLE"] if name.startswith("ee_session") else []
        run([ee.LLD_LINK, "/nologo", f"/OUT:{exe}", "/SUBSYSTEM:CONSOLE", "/DEBUG", *multiple, *objs, *rust_libs(t), "libcmt.lib",
             "libvcruntime.lib", "libucrt.lib", "libcpmt.lib", "oldnames.lib", *WIN32_SYSLIBS, *TEST_LINK_LOOSE["windows"]],
            env=env)
    else:
        base = t.base_flags()
        for src in [*game, *platform_sources(t)]:
            obj = out / (pathlib.Path(src).stem.replace(" ", "_") + ".o")
            if src in game:
                # -O0: with __OPTIMIZE__ glibc's inline string.h needs the GNU macros -fms-compatibility hides
                flags = ["-std=c++17", "-O0", "-g", *game_dialect_flags(t, True), "-fno-strict-aliasing", "-fwrapv",
                         "-w", f"-I{COMPAT}", *[f"-I{i}" for i in inc], *[f"-D{d}" for d in unit_defs(src)]]
            else:
                flags = [*POSIX_CXX, f"-I{PLATFORM_HEADERS}"]
            run([t.clang(), *base, *flags, "-c", "-o", obj, src])
            objs.append(obj)
        run([t.clang(), *t.link_flags(), "-o", exe, *objs, *rust_libs(t),
             *(["-ldl", "-lpthread"] if t.os == "linux" else []), *TEST_LINK_LOOSE[t.os]])
    return exe


# a WON test program still running after this long has hung: it is killed and fails, so the gate chain goes on
WON_TEST_TIMEOUT = 20 * 60


def cmd_wontest(a):
    t = Target(a.target)
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    result = 0
    failed = []
    for name, units in WON_TESTS.items():
        if a.programs and name not in a.programs:
            continue
        if isinstance(units, str):   # the same units as another program
            units = WON_TESTS[units]
        exe = build_won_test(t, name, units)
        print(f"built {exe}")
        if not a.no_run:
            # each program in its own directory: their scratch files (won_regkey.yaml as $EE_CONFIG, the config,
            # file and persist tests' files) are relative to the current directory, and two runs, or two programs,
            # sharing one would see each other's
            scratch = exe.parent / "run"
            scratch.mkdir(exist_ok=True)
            code = run_program(t, exe, cwd=scratch, timeout=WON_TEST_TIMEOUT, mem_mb=TEST_MEM_MB)
            if code:
                failed.append(name)
            result |= code
    if failed:
        print(f"wontest: {len(failed)} failed: {' '.join(failed)}")
    return result


# ---- nettest: the Network Engine's whole Rust classes against the original units (tests/net)

SESSION_STAND = ROOT / "tests" / "net" / "ee_stand"
SESSION_UNITS = [ROOT / "src" / p for p in (
    "Low-Level Engine/Network Engine/NEMessage.cpp", "Empire Earth/Communications/EEMRecord.cpp",
    "Empire Earth/Communications/EEMessageCapture.cpp")]   # the records' C++ reads (gamecpp mrecord.rs: ee_gamecpp)

# program -> the units it links besides its source (the originals it compares are #included over tests/net/orig's
# stand-in headers)
NET_TESTS = {
    # NEMessageManager (golden: rust/crates/ee_net/src/net/golden_msgmgr.txt; `--print FILE` writes it)
    "ne_msgmgr_test": [],
    # NELagLossSimulator, NERecordPlayback, NETimestampedMessage (golden: rust/crates/ee_net/src/net/golden_queues.txt)
    "ne_queues_test": [],
    # NESynchronousClient (golden: rust/crates/ee_net/src/net/golden_client.txt; the original unit is tests/net/orig_c)
    "ne_client_test": [],
    # NESynchronousServer's tuning and booting (golden: rust/crates/ee_net/src/net/golden_tune.txt; the original members are
    # tests/net/orig_s/NESynchronousServerTune.inc)
    "ne_tune_test": [],
    # NESynchronousServer (golden: rust/crates/ee_net/src/net/golden_server.txt; the original unit is
    # tests/net/orig_s/NESynchronousServer.cpp)
    "ne_server_test": [],
    # NEProtocol, NEConnection, NEServer over a stand-in plug-in (golden: tests/net/golden_protocol.txt, made by the
    # original units with the TCP shim's entry table)
    # (the golden: built with NE_PROTOCOL_ORIG over tests/net/orig_p's NEProtocol.cpp and TCP Protocol.cpp, `--print
    # FILE`; since round 7 the class is ee_net's Rust, driven through tests/net/ne_protocol_members.h)
    "ne_protocol_test": [],
    # the engine messages as their senders and the factory see them (golden: tests/net/golden_message.txt, made over
    # the original 28 classes)
    "ne_message_test": [ROOT / "src" / "Low-Level Engine" / p for p in (
        "Network Engine/NEMessage.cpp",)],
    # the game's server and client (EEServer.cpp, EEClient.cpp) over a stand-in world (tests/net/ee_stand: every game
    # header they include; golden: tests/net/golden_session.txt, made by the original units, tests/net/orig_ee)
    "ee_session_test": (SESSION_UNITS + [ROOT / "src" / "Empire Earth" / "Communications" / u
                                         for u in ("EEServer.cpp", "EEClient.cpp")], SESSION_STAND),
    # the same driver over the original units (tests/net/orig_ee: EEServer.cpp and EEClient.cpp before round 6)
    "ee_session_orig": (SESSION_UNITS + [ROOT / "tests" / "net" / "orig_ee" / u for u in ("EEServer.cpp", "EEClient.cpp")],
                        SESSION_STAND),
}


def cmd_nettest(a):
    t = Target(a.target)
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    result = 0
    for name, units in NET_TESTS.items():
        if a.programs and name not in a.programs:
            continue
        units, first_inc = units if isinstance(units, tuple) else (units, None)
        exe = build_won_test(t, name, units, folder="net", first_inc=first_inc)
        print(f"built {exe}")
        if not a.no_run:
            result |= run_program(t, exe, cwd=exe.parent)
    return result


# ---- SDL3


SDL_VERSION = "3.4.18"


def sdl_source():
    d = TC / "src" / f"SDL3-{SDL_VERSION}"
    if not (d / "CMakeLists.txt").exists():
        sys.exit(f"{d} is missing: python -I tools/fetch_posix.py sdl3")
    return d


def sdl_prefix(t):
    return t.out / "sdl3"


def cmake_exe():
    for c in (os.environ.get("EE_CMAKE"), shutil.which("cmake"), r"C:\Program Files\CMake\bin\cmake.exe"):
        if c and pathlib.Path(c).exists():
            return c
    sys.exit("cmake not found (winget install Kitware.CMake; apt install cmake; brew install cmake)")


def ninja_exe():
    for c in (os.environ.get("EE_NINJA"), shutil.which("ninja"),
              os.path.expandvars(r"%LOCALAPPDATA%\Microsoft\WinGet\Links\ninja.exe")):
        if c and pathlib.Path(c).exists():
            return c
    return None


# SDL subsystems the game uses: video (window, events, keyboard/mouse, clipboard, text input/IME), the message box.
# Audio is the Rust library's (cpal), so SDL's audio, camera, haptic, joystick, sensor, HID and GPU are off; X11 and Wayland
# (Linux), Cocoa/Metal (macOS) and Win32 come with video.
SDL_OPTIONS = ["-DSDL_STATIC=ON", "-DSDL_SHARED=OFF", "-DSDL_TEST_LIBRARY=OFF", "-DSDL_TESTS=OFF",
               "-DSDL_EXAMPLES=OFF", "-DSDL_INSTALL=ON", "-DSDL_AUDIO=OFF", "-DSDL_CAMERA=OFF", "-DSDL_HAPTIC=OFF",
               "-DSDL_JOYSTICK=OFF", "-DSDL_SENSOR=OFF", "-DSDL_HIDAPI=OFF", "-DSDL_POWER=OFF", "-DSDL_GPU=OFF",
               "-DSDL_RENDER=OFF", "-DSDL_DIALOG=OFF", "-DSDL_TRAY=OFF", "-DCMAKE_BUILD_TYPE=Release",
               "-DSDL_DISABLE_INSTALL_DOCS=ON"]


def cmd_sdl3(a):
    t = Target(a.target)
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    src = sdl_source()
    build = t.out / "sdl3-build"
    prefix = sdl_prefix(t)
    cmake = cmake_exe()
    # CMake reads backslashes in -D values as escapes: forward slashes throughout
    gen = ["-G", "Ninja", f"-DCMAKE_MAKE_PROGRAM={pathlib.Path(ninja_exe()).as_posix()}"] if ninja_exe() else []
    if (build / "CMakeCache.txt").exists() and a.fresh:
        shutil.rmtree(build)
    args = [cmake, "-S", src, "-B", build, *gen, f"-DCMAKE_INSTALL_PREFIX={prefix.as_posix()}", *SDL_OPTIONS]
    env = dict(os.environ)
    if t.os == "windows":
        env = windows_env()
        args += [f"-DCMAKE_C_COMPILER={ee.CLANG.as_posix()}", f"-DCMAKE_CXX_COMPILER={ee.CLANG.as_posix()}",
                 f"-DCMAKE_LINKER={ee.LLD_LINK.as_posix()}", f"-DCMAKE_AR={ee.LLVM_LIB.as_posix()}",
                 "-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded", "-DCMAKE_C_FLAGS=--target=x86_64-pc-windows-msvc",
                 "-DCMAKE_RC_COMPILER=" + (ee.LLVM / "llvm-rc.exe").as_posix(), "-DSDL_LIBC=ON"]
    elif t.os == "linux" and not IS_LINUX:
        tcf = build.parent / "linux-x86_64.toolchain.cmake"
        build.parent.mkdir(parents=True, exist_ok=True)
        root = t.sysroot().as_posix()
        llvm = ee.LLVM.as_posix()
        tcf.write_text(f"""set(CMAKE_SYSTEM_NAME Linux)
set(CMAKE_SYSTEM_PROCESSOR x86_64)
set(CMAKE_SYSROOT "{root}")
set(CMAKE_C_COMPILER "{llvm}/clang.exe")
set(CMAKE_CXX_COMPILER "{llvm}/clang++.exe")
set(CMAKE_C_COMPILER_TARGET x86_64-linux-gnu)
set(CMAKE_CXX_COMPILER_TARGET x86_64-linux-gnu)
set(CMAKE_AR "{llvm}/llvm-ar.exe")
set(CMAKE_RANLIB "{llvm}/llvm-ranlib.exe")
set(CMAKE_EXE_LINKER_FLAGS_INIT "-fuse-ld=lld")
set(CMAKE_SHARED_LINKER_FLAGS_INIT "-fuse-ld=lld")
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
""")
        # no pkg-config and no wayland-scanner on Windows: X11 only in a cross build (CI builds Wayland too)
        args += [f"-DCMAKE_TOOLCHAIN_FILE={tcf}", "-DSDL_WAYLAND=OFF", "-DSDL_X11=ON", "-DSDL_X11_SHARED=ON",
                 "-DSDL_PIPEWIRE=OFF", "-DSDL_PULSEAUDIO=OFF", "-DSDL_ALSA=OFF", "-DSDL_JACK=OFF",
                 "-DSDL_SNDIO=OFF", "-DSDL_DBUS=OFF", "-DSDL_IBUS=OFF", "-DSDL_LIBUDEV=OFF",
                 "-DSDL_KMSDRM=OFF", "-DSDL_OPENGL=ON", "-DSDL_VULKAN=ON"]
    elif t.os == "macos":
        args += [f"-DCMAKE_OSX_ARCHITECTURES={'arm64' if t.arch == 'arm64' else 'x86_64'}",
                 "-DCMAKE_OSX_DEPLOYMENT_TARGET=" + ("11.0" if t.arch == "arm64" else "10.15")]
    run(args, env=env)
    run([cmake, "--build", build, "--config", "Release", "-j", str(a.j)], env=env)
    run([cmake, "--install", build, "--config", "Release"], env=env)
    print(f"SDL3 {SDL_VERSION} (static) -> {prefix}")
    return 0


def sdl_libs(t):
    prefix = sdl_prefix(t)
    if t.os == "windows":
        lib = prefix / "lib" / "SDL3-static.lib"
        if not lib.exists():
            sys.exit(f"{lib} is missing: python -I tools/xbuild.py sdl3 --target {t.name}")
        return [lib]
    lib = prefix / "lib" / "libSDL3.a"
    if not lib.exists():
        lib64 = prefix / "lib64" / "libSDL3.a"
        if lib64.exists():
            lib = lib64
        else:
            sys.exit(f"{lib} is missing: python -I tools/xbuild.py sdl3 --target {t.name}")
    if t.os == "linux":
        return [lib, "-ldl", "-lm", "-lpthread", "-lrt"]
    return [lib, "-framework", "Cocoa", "-framework", "IOKit", "-framework", "CoreVideo", "-framework", "Metal",
            "-framework", "QuartzCore", "-framework", "Carbon", "-framework", "ForceFeedback",
            "-framework", "GameController", "-framework", "CoreHaptics", "-framework", "UniformTypeIdentifiers",
            "-framework", "AVFoundation", "-framework", "CoreMedia", "-framework", "CoreAudio",
            "-framework", "AudioToolbox", "-liconv"]


def rust_lib(t):
    """The Rust static library (GX and wgpu are inside)."""
    return rust_build.ensure(t.name)


def cmd_sdltest(a):
    t = Target(a.target)
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    wlib = rust_lib(t)
    # the window layer (rust/crates/ee_base/src/plat_sdl) with the platform layer it uses, all in the Rust library; it comes
    # before SDL on the link line (it references SDL, and a POSIX link scans each archive once)
    srcs = [ROOT / "tools" / "sdl_test" / "sdl_test.cpp"]   # GX's shims are inline (include/gx/GX.h)
    libs = [wlib, *sdl_libs(t)]
    if t.os == "linux":
        libs += ["-lm", "-ldl"]
    exe = build_program(t, "sdl_test", srcs,
                        includes=[sdl_prefix(t) / "include", *([COMPAT] if t.posix else []), PLATFORM_HEADERS],
                        libs=libs, defines=["SDL_MAIN_HANDLED"])
    print(f"built {exe}")
    if a.no_run:
        return 0
    args = ["--frames", str(a.frames)]
    if (TC / "fonts" / "LiberationSans-Regular.ttf").exists():
        args += ["--fonts", str(TC / "fonts")]
    return run_program(t, exe, args)


# ---- the compile census

COMPAT = ROOT / "include" / "compat"
DIAG = re.compile(r"^(.*?):(\d+):(\d+): (error|fatal error): (.*)$", re.M)
UNDECLARED = re.compile(r"use of undeclared identifier '([^']+)'|unknown type name '([^']+)'|"
                        r"no type named '([^']+)' in the global namespace|"
                        r"no member named '([^']+)' in the global namespace|"
                        r"'([^']+)' file not found|use of undeclared label '([^']+)'")


def classify(msg):
    """An error class with names masked (the census's ranking key)."""
    return re.sub(r"'[^']*'", "'X'", re.sub(r"\(aka '[^']*'\)", "", msg)).strip()


# what clang-cl's Microsoft mode lets through on Windows that a GNU target with the same dialect flags refuses (the
# Windows build compiles them): the address of a temporary (`&GE3DPoint(...)` arguments) and narrowing in braced
# initializers (Windows' long and unsigned long are both 32-bit; LP64's are not, the values are small)
MS_DIALECT_LENIENCE = ["-Wno-address-of-temporary", "-Wno-c++11-narrowing"]

# Linux: -fms-compatibility on a GNU target hides clang's __GCC_ATOMIC_* macros, which libstdc++ reads: atomic_flag
# (reached through <memory>) wants __GCC_ATOMIC_TEST_AND_SET_TRUEVAL and <atomic>'s is_always_lock_free the
# *_LOCK_FREE values (EETestFixture.cpp). These are what clang defines for x86_64 in GNU mode (2: always lock-free).
LINUX_GCC_ATOMIC_DEFINES = ["-D__GCC_ATOMIC_TEST_AND_SET_TRUEVAL=1"] + \
    [f"-D__GCC_ATOMIC_{k}_LOCK_FREE=2" for k in ("BOOL", "CHAR", "CHAR8_T", "CHAR16_T", "CHAR32_T", "WCHAR_T",
                                                  "SHORT", "INT", "LONG", "LLONG", "POINTER")]
# Linux: without __GNUC__ (the same -fms-compatibility), glibc's <sys/cdefs.h> defines __attribute__(xyz) away and
# clang's intrinsics headers (LLVM 23's mmintrin.h, through LowLevelEngineCore.h's <xmmintrin.h>) lose their vector
# types: every unit failed there. include/compat/glibc_attribute.h, forced in first, takes the macro back.
LINUX_GLIBC_ATTRIBUTE = ["-include", str(COMPAT / "glibc_attribute.h")]


def census_flags(t, dialect):
    f = [*t.base_flags(), "-fsyntax-only", "-ferror-limit=0", "-fno-color-diagnostics", "-w",
         "-fno-strict-aliasing", "-fwrapv", "-DNDEBUG"]
    if dialect == "ms":
        f += ["-fms-extensions", "-fms-compatibility", "-fdelayed-template-parsing",
              "-fms-compatibility-version=19.44", *MS_DIALECT_LENIENCE, *MACOS_GNUC(t)]
        if t.os == "linux":   # as the game build (game_dialect_flags): libstdc++'s atomics need them
            f += LINUX_GCC_ATOMIC_DEFINES + LINUX_GLIBC_ATTRIBUTE
    elif dialect == "msext":   # the extensions without -fms-compatibility (which retypes va_list on Darwin)
        f += ["-fms-extensions", "-fdelayed-template-parsing"]
    return f


def census_job(t, job, dialect, inc, logdir):
    mod, src, flags = job
    import verify   # unit_flags: the module flags plus a unit's // UNIT-FLAGS: defines
    defs = [x for x in verify.unit_flags(src, flags).split() if x.startswith(("-D", "/D"))]
    defs = ["-D" + d[2:] for d in defs]
    is_c = str(src).lower().endswith(".c")
    # the Microsoft dialect is the game's (C++ units); C code, the vendored libraries and the platform layer are
    # standard code (-fms-compatibility on a GNU target also hides __STDC__ and the __GCC_ATOMIC_* macros that zlib
    # and libstdc++'s <atomic> test)
    rel = pathlib.Path(src).resolve().relative_to(ROOT / "src").as_posix()
    if is_c or rel.startswith(("ThirdParty/", "Platform/")):
        dialect = "gnu"
    std = ["-x", "c", "-std=gnu11"] if is_c else ["-x", "c++", "-std=gnu++17" if dialect != "ms" else "-std=c++17"]
    own = []
    p = pathlib.Path(src).resolve()
    third = ROOT / "src" / "ThirdParty"
    if p.is_relative_to(third):
        lib = third / p.relative_to(third).parts[0]
        if (lib / "include_dirs.txt").exists():
            own = [str(lib / d.strip()) for d in (lib / "include_dirs.txt").read_text().splitlines() if d.strip()]
    cmd = [t.clang(cxx=not is_c), *census_flags(t, dialect), *std, *defs, f"-I{p.parent}",
           *[f"-I{i}" for i in own], *[f"-I{i}" for i in inc], str(p)]
    r = subprocess.run(cmd, capture_output=True, text=True, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    log = (r.stdout + r.stderr)
    return job, r.returncode == 0, log


def cmd_census(a):
    t = Target(a.target)
    if not t.posix:
        sys.exit("the census is for a POSIX target (the Windows build is tools/build.py)")
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    import units
    mods = a.modules or units.MODULES
    jobs = [j for m in mods for j in units.jobs_for(m)]
    jobs = [j for j in jobs if "Platform/Win32" not in units.rel_src(j[1]).as_posix()]
    if a.only:
        jobs = [j for j in jobs if a.only in str(j[1])]
    # the include path of the Windows build (verify.include_paths) minus the MSVC/SDK directories, with the compat
    # headers first; the platform layer's POSIX implementation replaces src/Platform/Win32 (compiled as units here)
    inc = [COMPAT, ROOT / "include", *[ROOT / "src" / d for d in ee.EEX_INCLUDE_DIRS]]
    if (TC / "src" / f"SDL3-{SDL_VERSION}" / "include").exists():   # the window layer (src/Platform/SDL)
        inc.append(TC / "src" / f"SDL3-{SDL_VERSION}" / "include")
    if (TC / "fonts").exists():   # the built-in fonts for compilers without #embed
        inc.append(font_arrays(t))
    have = {pathlib.Path(j[1]).resolve() for j in jobs}
    for s in platform_sources(t):
        if pathlib.Path(s).resolve() not in have:
            jobs.append(("platform", s, ""))
    out = t.out / f"census-{a.dialect}"
    out.mkdir(parents=True, exist_ok=True)
    logdir = out / "log"
    if logdir.exists():
        shutil.rmtree(logdir)
    t0 = time.time()
    results = []
    with concurrent.futures.ThreadPoolExecutor(max(1, a.j)) as ex:
        for job, ok, log in ex.map(lambda j: census_job(t, j, a.dialect, inc, logdir), jobs):
            results.append((job, ok, log))
    rows, errs = [], []
    by_class, by_name, by_header, by_file = {}, {}, {}, {}
    mod_counts = {}
    lp64_only = 0   # units whose only errors are the record-size asserts (the LP64 work, PORT.md)
    for job, ok, log in results:
        rel = units.rel_src(job[1]).as_posix()
        mc = mod_counts.setdefault(job[0], [0, 0])
        mc[0 if ok else 1] += 1
        diags = DIAG.findall(log)
        first = ""
        names, classes, files = set(), set(), set()
        for f, line, col, kind, msg in diags:
            fp = pathlib.Path(f)
            try:
                frel = fp.resolve().relative_to(ROOT).as_posix()
            except (ValueError, OSError):
                frel = f
            errs.append((rel, frel, line, msg))
            if not first:
                first = f"{pathlib.Path(frel).name}:{line}: {msg}"
            classes.add(classify(msg))
            files.add(frel)
            m = UNDECLARED.search(msg)
            if m:
                names.add(next(g for g in m.groups() if g))
            if kind == "fatal error" and "file not found" in msg:
                by_header[msg] = by_header.get(msg, 0) + 1
        for c in classes:
            by_class[c] = by_class.get(c, 0) + 1
        for n in names:
            by_name[n] = by_name.get(n, 0) + 1
        for fl in files:
            by_file[fl] = by_file.get(fl, 0) + 1
        if not ok and classes and all(c.startswith("static assertion failed") and "on-disk record" in c
                                      for c in classes):
            lp64_only += 1
        if not ok:
            (logdir / (rel.replace("/", "__") + ".log")).parent.mkdir(parents=True, exist_ok=True)
            (logdir / (rel.replace("/", "__") + ".log")).write_text(log, encoding="utf-8")
        rows.append((job[0], rel, "ok" if ok else "fail", str(len(diags)), first))
    rows.sort()
    (out / "census.tsv").write_text("".join("\t".join(r) + "\n" for r in rows), encoding="utf-8")
    (out / "census_errors.tsv").write_text("".join("\t".join(map(str, e)) + "\n" for e in sorted(set(errs))),
                                           encoding="utf-8")
    n_ok = sum(1 for r in rows if r[2] == "ok")
    print(f"\n{t.name} census ({a.dialect} dialect): {n_ok}/{len(rows)} units compile "
          f"({time.time() - t0:.0f} s) -> {out}")
    for m, (ok, bad) in sorted(mod_counts.items()):
        print(f"  {m:9} {ok:4} compile  {bad:4} fail")
    print(f"  {lp64_only} more fail only on the on-disk record size asserts (long is 64-bit: the LP64 work)")
    print("\nfiles the errors are in (units; first 25):")
    for fl, k in sorted(by_file.items(), key=lambda kv: -kv[1])[:25]:
        print(f"  {k:5}  {fl}")
    print("\nmissing names (units they stop; first 40):")
    for n, k in sorted(by_name.items(), key=lambda kv: -kv[1])[:40]:
        print(f"  {k:5}  {n}")
    print("\nerror classes (units; first 30):")
    for c, k in sorted(by_class.items(), key=lambda kv: -kv[1])[:30]:
        print(f"  {k:5}  {c[:150]}")
    if by_header:
        print("\nmissing headers:")
        for h, k in sorted(by_header.items(), key=lambda kv: -kv[1])[:20]:
            print(f"  {k:5}  {h}")
    summary = out / "summary.txt"
    with open(summary, "w", encoding="utf-8") as f:
        f.write(f"{t.name} {a.dialect}: {n_ok}/{len(rows)} units compile, {lp64_only} more fail only on the "
                f"record-size asserts\n")
        for m, (ok, bad) in sorted(mod_counts.items()):
            f.write(f"{m}\t{ok}\t{bad}\n")
        f.write("\n# files the errors are in\n")
        for fl, k in sorted(by_file.items(), key=lambda kv: -kv[1]):
            f.write(f"{k}\t{fl}\n")
        f.write("\n# missing names\n")
        for n, k in sorted(by_name.items(), key=lambda kv: -kv[1]):
            f.write(f"{k}\t{n}\n")
        f.write("\n# error classes\n")
        for c, k in sorted(by_class.items(), key=lambda kv: -kv[1]):
            f.write(f"{k}\t{c}\n")
    return 0


# ---- the game


GAME_NAME = "ee-aoc"
SIM_NAME = "ee-sim"   # the game started as the headless simulation (cmd_game links it beside ee-aoc)


FONT_ARRAYS = [("kSansRegular", "LiberationSans-Regular.ttf"), ("kSansBold", "LiberationSans-Bold.ttf"),
               ("kSansItalic", "LiberationSans-Italic.ttf"), ("kSansBoldItalic", "LiberationSans-BoldItalic.ttf"),
               ("kSerifRegular", "LiberationSerif-Regular.ttf"), ("kSerifBold", "LiberationSerif-Bold.ttf"),
               ("kSerifItalic", "LiberationSerif-Italic.ttf"), ("kSerifBoldItalic", "LiberationSerif-BoldItalic.ttf"),
               ("kMonoRegular", "LiberationMono-Regular.ttf"), ("kMonoBold", "LiberationMono-Bold.ttf"),
               ("kMonoItalic", "LiberationMono-Italic.ttf"), ("kMonoBoldItalic", "LiberationMono-BoldItalic.ttf")]


def font_arrays(t):
    """<out>/gen/PlatFontDataArrays.h: the built-in fonts as C arrays, for compilers without #embed (clang < 19,
    Apple clang) -> the directory"""
    gen = t.out / "gen"
    header = gen / "PlatFontDataArrays.h"
    sources = [TC / "fonts" / f for _, f in FONT_ARRAYS]
    for s in sources:
        if not s.exists():
            sys.exit(f"{s} is missing: python -I tools/fetch_posix.py fonts")
    if header.exists() and all(header.stat().st_mtime > s.stat().st_mtime for s in sources):
        return gen
    gen.mkdir(parents=True, exist_ok=True)
    lines = ["/* GENERATED by tools/xbuild.py from toolchain/fonts (src/Platform/Common/PlatFontData.c) */"]
    for name, f in FONT_ARRAYS:
        data = (TC / "fonts" / f).read_bytes()
        lines.append(f"static const unsigned char {name}[] = {{")
        for k in range(0, len(data), 32):
            lines.append(",".join(str(b) for b in data[k:k + 32]) + ",")
        lines.append("};")
    header.write_text("\n".join(lines) + "\n")
    return gen


GAME_ICON = ROOT / "src" / "Empire Earth" / "res" / "icon102.ico"   # the exe's icon (EE-AOC.rc ICON 102)


def icon_bgra():
    """The game icon's largest 32-bit image -> (size, BGRA rows top-down)"""
    import struct
    data = GAME_ICON.read_bytes()
    best = None
    for i in range(struct.unpack_from("<H", data, 4)[0]):
        w, h, _, _, _, bpp, size, off = struct.unpack_from("<BBBBHHII", data, 6 + 16 * i)
        w = w or 256
        if bpp == 32 and data[off:off + 4] != b"\x89PNG" and (best is None or w > best[0]):
            best = (w, off)
    if best is None:
        sys.exit(f"{GAME_ICON}: no 32-bit image")
    w, off = best
    header = struct.unpack_from("<I", data, off)[0]   # BITMAPINFOHEADER; rows bottom-up, BGRA
    pixels = data[off + header: off + header + w * w * 4]
    rows = [pixels[(w - 1 - y) * w * 4:(w - y) * w * 4] for y in range(w)]
    return w, b"".join(rows)


def icon_header(t):
    """<out>/gen/PlatIconData.h: the game icon as BGRA (the platform layer's window icon off Windows)"""
    gen = t.out / "gen"
    header = gen / "PlatIconData.h"
    if header.exists() and header.stat().st_mtime > GAME_ICON.stat().st_mtime:
        return
    gen.mkdir(parents=True, exist_ok=True)
    size, bgra = icon_bgra()
    lines = [f"/* GENERATED by tools/xbuild.py from {GAME_ICON.relative_to(ROOT).as_posix()} (src/Platform/SDL/PlatWindowIcon.c) */",
             f"static const int kPlatIconSize = {size};", "static const unsigned char kPlatIconBGRA[] = {"]
    for k in range(0, len(bgra), 32):
        lines.append(",".join(str(b) for b in bgra[k:k + 32]) + ",")
    lines.append("};")
    header.write_text("\n".join(lines) + "\n")


def macos_icns(out_file):
    """AppIcon.icns for the app bundle: the 32x32 icon enlarged pixel for pixel (nearest neighbour) to every size an
    iconset has; iconutil makes the .icns"""
    import tempfile
    import zlib
    import struct
    size, bgra = icon_bgra()

    def png(n):
        raw = bytearray()
        for y in range(n):
            raw.append(0)
            sy = y * size // n
            for x in range(n):
                sx = x * size // n
                b, g, r, a = bgra[(sy * size + sx) * 4:(sy * size + sx) * 4 + 4]
                raw += bytes((r, g, b, a))

        def chunk(kind, body):
            return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xffffffff)
        return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)) +
                chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b""))
    with tempfile.TemporaryDirectory() as temp:
        iconset = pathlib.Path(temp) / "AppIcon.iconset"
        iconset.mkdir()
        for n in (16, 32, 128, 256, 512):
            (iconset / f"icon_{n}x{n}.png").write_bytes(png(n))
            (iconset / f"icon_{n}x{n}@2x.png").write_bytes(png(n * 2))
        subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(out_file)], check=True)


def game_dialect_flags(t, cxx_game):
    """The game's C++ units keep the Microsoft dialect of the Windows build (with the lenience clang-cl's Microsoft
    mode has, MS_DIALECT_LENIENCE); C, the vendored libraries and the platform layer are standard code. Optimised
    builds undefine __OPTIMIZE__ for the headers only: glibc's optimised inline string functions need GNU mode
    (__asm__ labels, __extern_always_inline), which -fms-compatibility switches off; the code is optimised all the
    same."""
    if not cxx_game:
        return []
    # libstdc++ compares type_info inline only when the compiler says it supports weak symbols (__GXX_WEAK__, which
    # -fms-compatibility does not define); otherwise it calls an out-of-line operator== the library does not export
    f = ["-fms-extensions", "-fdelayed-template-parsing", *MS_DIALECT_LENIENCE, "-D__GXX_TYPEINFO_EQUALITY_INLINE=1",
         "-fms-compatibility", "-fms-compatibility-version=19.44", *MACOS_GNUC(t)]
    # Linux: -fms-compatibility also hides the __GCC_ATOMIC_* macros libstdc++ reads (LINUX_GCC_ATOMIC_DEFINES)
    if t.os == "linux":
        f += LINUX_GCC_ATOMIC_DEFINES + LINUX_GLIBC_ATTRIBUTE
        # Linux: functions returning std::string mangle with libstdc++'s [abi:cxx11] tag or without it depending on
        # whether glibc's <string.h> came before <string> in the unit (in this dialect); units that include the
        # compat <windows.h> first get it first, units that start with <string> did not, and the two halves of a call
        # did not link (GUIStringData::GetString). Every game unit sees <string.h> first.
        f += ["-include", "string.h"]
    return f


def MACOS_GNUC(t):
    """macOS: -fms-compatibility stops clang defining __GNUC__, and the SDK then types __darwin_va_list as void*
    against clang's __builtin_va_list (every unit failed on it): claim GCC 4.2.1 as clang normally does"""
    return ["-fgnuc-version=4.2.1"] if t.os == "macos" else []


def game_job_command(t, job, out, inc, opt):
    mod, src, flags = job
    import verify
    src = pathlib.Path(src).resolve()
    rel = src.relative_to(ROOT / "src").as_posix()
    is_c = src.suffix.lower() == ".c"
    plain = is_c or rel.startswith(("ThirdParty/", "Platform/"))
    defs = ["-D" + d[2:] for d in verify.unit_flags(src, flags).split() if d.startswith(("-D", "/D"))]
    own = []
    third = ROOT / "src" / "ThirdParty"
    if src.is_relative_to(third):
        lib = third / src.relative_to(third).parts[0]
        if (lib / "include_dirs.txt").exists():
            own = [str(lib / d.strip()) for d in (lib / "include_dirs.txt").read_text().splitlines() if d.strip()]
    std = ["-x", "c", "-std=gnu11"] if is_c else ["-x", "c++", "-std=gnu++17" if plain else "-std=c++17"]
    obj = out / "obj" / (rel.replace("/", "__").replace(" ", "_") + ".o")
    cmd = [t.clang(cxx=not is_c), *t.base_flags(), "-c", *std, *opt, "-g", "-w", "-fno-strict-aliasing", "-fwrapv",
           "-ffp-contract=off",
           "-U__OPTIMIZE__", "-DNDEBUG", *game_dialect_flags(t, not plain), *defs,
           f"-I{src.parent}", *[f"-I{i}" for i in own], *[f"-I{i}" for i in inc], "-o", str(obj), str(src)]
    return obj, cmd


def cmd_game(a):
    """Builds the game for a POSIX target: every unit of the Windows exe (tools/units.py) with the POSIX platform
    layer, SDL3 and the Rust library, one link -> <out>/game/ee-aoc (macOS: also <out>/game/Empire Earth AoC.app)."""
    t = Target(a.target)
    if not t.posix:
        sys.exit("the game for Windows is tools/build.py")
    why = t.can_build()
    if why:
        sys.exit(f"{t.name}: {why}")
    import units
    if not (sdl_prefix(t) / "include" / "SDL3" / "SDL.h").exists():
        cmd_sdl3(argparse.Namespace(target=t.name, j=a.j, fresh=False))
    wlib = rust_lib(t)
    out = t.out / ("game" if not a.sanitize else f"game-{a.sanitize}")
    (out / "obj").mkdir(parents=True, exist_ok=True)
    mods = units.TARGET_MODULES["exe"]
    jobs = [j for m in mods for j in units.jobs_for(m)]
    jobs = [j for j in jobs if "Platform/Win32" not in units.rel_src(j[1]).as_posix()]
    have = {pathlib.Path(j[1]).resolve() for j in jobs}
    for s in platform_sources(t):
        if pathlib.Path(s).resolve() not in have:
            jobs.append(("platform", s, ""))
    # the window icon's pixels (the generated gen/PlatIconData.h) handed to the Rust window layer at start-up
    jobs.append(("platform", ROOT / "src" / "Platform" / "SDL" / "PlatWindowIcon.c", ""))
    inc = [COMPAT, ROOT / "include", *[ROOT / "src" / d for d in ee.EEX_INCLUDE_DIRS],
           sdl_prefix(t) / "include", font_arrays(t)]
    icon_header(t)   # gen/PlatIconData.h, beside the font arrays
    opt = ["-O1"] if not a.debug else ["-O0"]
    san = [f"-fsanitize={a.sanitize}", "-fno-omit-frame-pointer"] if a.sanitize else []
    opt += san
    t0 = time.time()
    commands = [(j,) + game_job_command(t, j, out, inc, opt) for j in jobs]

    def compile_one(item):
        job, obj, cmd = item
        if a.incremental and obj.exists() and obj.stat().st_mtime > pathlib.Path(job[1]).stat().st_mtime:
            return job, obj, True, ""
        r = subprocess.run([str(c) for c in cmd], capture_output=True, text=True,
                           creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        return job, obj, r.returncode == 0, r.stdout + r.stderr
    failed, objs = [], []
    with concurrent.futures.ThreadPoolExecutor(max(1, a.j)) as ex:
        for job, obj, ok, log in ex.map(compile_one, commands):
            if ok:
                objs.append((job, obj))
            else:
                failed.append(job)
                print(f"FAILED {units.rel_src(job[1])}\n{log[-1500:]}", flush=True)
    print(f"{len(commands) - len(failed)}/{len(commands)} units compiled in {time.time() - t0:.0f} s -> {out / 'obj'}")
    if failed:
        return 1
    # link order as build.py's: the engine and the plug-ins (and their libraries) first, then the game
    first = [o for j, o in objs if j[0] != "exe"]
    game = [o for j, o in objs if j[0] == "exe"]
    (out / "libexeimg.a").unlink(missing_ok=True)   # the image libraries' archive (libpng, zlib) of older builds
    exe = out / GAME_NAME
    rsp = out / "link.rsp"
    rsp.write_text("".join(f'"{pathlib.Path(o).as_posix()}"\n' for o in [*first, *game]))
    # the Rust library references SDL (the window layer), so it comes before SDL: a POSIX link scans each archive once
    libs = [wlib, *sdl_libs(t)]
    # (and the sound device, cpal: ALSA, Core Audio)
    if t.os == "linux":
        libs += ["-lasound", "-ldl", "-lm", "-lpthread"]
    else:
        libs += ["-framework", "Metal", "-framework", "QuartzCore", "-framework", "Foundation",
                 "-framework", "CoreAudio", "-framework", "AudioToolbox", "-framework", "AudioUnit"]
    # the entry point is the Rust library's (ee_game gamecpp posix_main.rs ee_game_main): a `main` in the library would
    # clash with the test programs' own, which link it too
    entry = ["-Wl,-e,_ee_game_main"] if t.os == "macos" else ["-Wl,-u,ee_game_main", "-Wl,--defsym=main=ee_game_main"]
    run([t.clang(), *t.link_flags(), *san, *entry, "-o", exe, f"@{rsp}", *libs])
    print(f"built {exe} ({exe.stat().st_size // 1024} KB) in {time.time() - t0:.0f} s")
    # ee-sim: the same exe under the name that starts the headless simulation (EE-SIM.exe's driver, EESim.cpp; the
    # POSIX main takes the name as "ee-aoc --sim"); a link, so it is never older than ee-aoc
    sim = out / SIM_NAME
    sim.unlink(missing_ok=True)
    try:
        os.link(exe, sim)
    except OSError:
        shutil.copy2(exe, sim)
    print(f"headless simulation {sim} (tools/sim.py, tools/sim_bench.py)")
    if getattr(a, "sim", False):   # xbuild.py sim: no app bundle; --smoke runs ee-sim --help
        return run_program(t, sim, ["--help"]) if a.smoke and t.native() else 0
    if t.os == "macos":
        app = out / "Empire Earth AoC.app" / "Contents"
        if app.parent.exists():
            shutil.rmtree(app.parent)
        (app / "MacOS").mkdir(parents=True)
        (app / "Resources").mkdir()
        shutil.copy2(exe, app / "MacOS" / GAME_NAME)
        (app / "Info.plist").write_text(MACOS_INFO_PLIST)
        macos_icns(app / "Resources" / "AppIcon.icns")   # the original icon (EE-AOC.rc ICON 102)
        print(f"app bundle {app.parent} (put the game's data in Contents/Resources, or set EE_DATA_ROOT)")
    if a.smoke and t.native():
        return run_program(t, exe, ["--smoke-test"])
    return 0


MACOS_INFO_PLIST = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>ee-aoc</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundleIdentifier</key><string>net.empire-earth-next.aoc</string>
    <key>CFBundleName</key><string>Empire Earth AoC</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>1.0</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><false/>
</dict>
</plist>
"""


def cmd_targets(a):
    host = host_target_name()
    for name in TARGETS:
        t = Target(name)
        why = t.can_build()
        print(f"{name:16} {'host' if name == host else '    '}  {'builds here' if not why else why}"
              f"{'; runs here' if not why and t.native() else ''}")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("test", "fonttest", "tcptest", "wontest", "nettest", "sdl3", "sdltest", "census", "game", "sim",
                 "targets"):
        p = sub.add_parser(name)
        p.add_argument("--target", default=host_target_name(), choices=TARGETS)
        p.add_argument("-j", type=int, default=3)
        if name in ("test", "fonttest", "tcptest", "wontest", "nettest", "sdltest"):
            p.add_argument("--no-run", action="store_true")
        if name == "test":
            p.add_argument("--no-network", action="store_true")
        if name == "wontest":
            p.add_argument("programs", nargs="*", help="only these tests/won programs (default: all)")
        if name == "nettest":
            p.add_argument("programs", nargs="*", help="only these tests/net programs (default: all)")
        if name == "sdltest":
            p.add_argument("--frames", type=int, default=60)
        if name == "sdl3":
            p.add_argument("--fresh", action="store_true", help="configure from scratch")
        if name in ("game", "sim"):
            p.add_argument("--debug", action="store_true", help="-O0")
            p.add_argument("--incremental", action="store_true", help="keep objects newer than their unit")
            p.add_argument("--smoke", action="store_true", help="run the built game with --smoke-test, ee-sim with "
                                                                "--help (native only)")
            p.add_argument("--sanitize", choices=["address", "undefined"],
                           help="clang sanitizer build -> <out>/game-<sanitizer>/ (POSIX debugging)")
        if name == "census":
            p.add_argument("--dialect", choices=["ms", "msext", "gnu"], default="ms")
            p.add_argument("--only")
            p.add_argument("modules", nargs="*")
    a = ap.parse_args()
    a.sim = a.cmd == "sim"
    sys.exit({"test": cmd_test, "fonttest": cmd_fonttest, "tcptest": cmd_tcptest, "wontest": cmd_wontest, "nettest": cmd_nettest, "sdl3": cmd_sdl3, "sdltest": cmd_sdltest,
              "census": cmd_census, "game": cmd_game, "sim": cmd_game, "targets": cmd_targets}[a.cmd](a))


if __name__ == "__main__":
    main()
