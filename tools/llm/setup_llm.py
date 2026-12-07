#!/usr/bin/env python3
"""Set up a local LLM server (llama.cpp) and download one of LiquidAI's LFM models.

Empire Earth: Age of AI can talk to any OpenAI-compatible chat server (LM Studio,
Ollama, llama.cpp). This script removes that prerequisite: it downloads the
llama.cpp server for this machine (if it is not already present) and one of the
three LFM models below, then prints the lines to put into your config.yaml.

Usage:
    python -I tools/setup_llm.py            # interactive: asks which model
    python -I tools/setup_llm.py --model 2   # pick option 2 without prompting
    python -I tools/setup_llm.py --gpu vulkan
    python -I tools/setup_llm.py --start     # launch the server after installing
    python -I tools/setup_llm.py --force     # re-download even if present

No third-party Python packages are required (standard library only).
"""

import argparse
import json
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
INSTALL = ROOT / "build" / "llm"
MODELS_DIR = INSTALL / "models"
LLAMA_DIR = INSTALL / "llama.cpp"
SERVER_NAME = "llama-server.exe" if sys.platform == "win32" else "llama-server"

MODELS = [
    {
        "num": 1,
        "name": "LFM2.5-350M (Q4_K_M)",
        "repo": "LiquidAI/LFM2.5-350M-GGUF",
        "file": "LFM2.5-350M-Q4_K_M.gguf",
        "size": "~210 MB download, ~300 MB RAM",
        "desc": "Smallest and fastest. Best on low-end PCs and laptops; replies are short "
                "and quick. Recommended if you just want the AI to talk in character.",
    },
    {
        "num": 2,
        "name": "LFM2.5-1.2B-Instruct (Q4_K_M)",
        "repo": "LiquidAI/LFM2.5-1.2B-Instruct-GGUF",
        "file": "LFM2.5-1.2B-Instruct-Q4_K_M.gguf",
        "size": "~730 MB download, ~1 GB RAM",
        "desc": "A good middle ground: noticeably better wording and instruction following "
                "than the 350M, still comfortable on a modern PC.",
    },
    {
        "num": 3,
        "name": "LFM3-1.7B (Q4_K_M)",
        "repo": "LiquidAI/LFM3-1.7B-GGUF",
        "file": "LFM3-1.7B-Q4_K_M.gguf",
        "size": "~1.0 GB download, ~1.5 GB RAM",
        "desc": "Best quality of the three and the most coherent in conversation, but slower "
                "on CPU and heavier in RAM. Pick this if you have spare memory and CPU.",
    },
]

LLAMA_RELEASE_API = "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest"


def progress_hook(block_num, block_size, total_size):
    if total_size <= 0:
        return
    downloaded = block_num * block_size
    pct = min(100.0, downloaded * 100.0 / total_size)
    mb = downloaded / 1e6
    tot = total_size / 1e6
    sys.stdout.write(f"\r  {mb:7.1f} / {tot:7.1f} MB  ({pct:5.1f}%)")
    sys.stdout.flush()
    if downloaded >= total_size:
        sys.stdout.write("\n")


def download(url, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(dest.suffix + ".part")
    print(f"Downloading {url}")
    try:
        urllib.request.urlretrieve(url, tmp, reporthook=progress_hook)
    except Exception as e:
        if tmp.exists():
            tmp.unlink()
        raise RuntimeError(f"download failed: {e}") from e
    tmp.replace(dest)
    return dest


def platform_asset_name(gpu):
    system = platform.system().lower()
    machine = platform.machine().lower()
    is_arm = machine in ("arm64", "aarch64")
    if system == "windows":
        arch = "arm64" if is_arm else "x64"
        if gpu == "cuda":
            return f"llama-*-bin-win-cuda-12.4-{arch}.zip"
        if gpu == "vulkan":
            return f"llama-*-bin-win-vulkan-{arch}.zip"
        return f"llama-*-bin-win-cpu-{arch}.zip"
    if system == "darwin":
        arch = "arm64" if is_arm else "x64"
        return f"llama-*-bin-macos-{arch}.tar.gz"
    # linux
    arch = "arm64" if is_arm else "x64"
    if gpu == "vulkan":
        return f"llama-*-bin-ubuntu-vulkan-{arch}.tar.gz"
    if gpu == "cuda":
        return f"llama-*-bin-ubuntu-cuda-12.8-{arch}.tar.gz"
    return f"llama-*-bin-ubuntu-{arch}.tar.gz"


def find_asset(gpu):
    import fnmatch
    print("Querying latest llama.cpp release with binaries...")
    req = urllib.request.Request(
        "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10",
        headers={"User-Agent": "empire_earth_next-setup_llm"},
    )
    with urllib.request.urlopen(req) as resp:
        releases = json.load(resp)
    pattern = platform_asset_name(gpu)
    for info in releases:
        matches = [a for a in info.get("assets", []) if fnmatch.fnmatch(a["name"], pattern)]
        if matches:
            tag = info["tag_name"]
            print(f"Latest release with binaries: {tag}")
            return tag, matches[0]
    raise RuntimeError(f"no release asset matched {pattern!r} in the last 10 releases")


def extract(archive, dest):
    dest.mkdir(parents=True, exist_ok=True)
    if archive.suffix == ".zip" or archive.name.endswith(".zip"):
        with zipfile.ZipFile(archive) as z:
            z.extractall(dest)
    else:
        with tarfile.open(archive, "r:gz") as t:
            t.extractall(dest)
    # find server binary
    for p in dest.rglob(SERVER_NAME):
        return p
    # maybe named differently
    for p in dest.rglob("llama-server*"):
        if p.is_file():
            return p
    raise RuntimeError(f"llama-server not found after extracting {archive}")


def find_existing_server():
    if not LLAMA_DIR.exists():
        return None
    for p in LLAMA_DIR.rglob(SERVER_NAME):
        if p.is_file():
            return p
    for p in LLAMA_DIR.rglob("llama-server*"):
        if p.is_file() and p.name.startswith("llama-server"):
            return p
    return None


def install_llama(gpu, force):
    existing = find_existing_server()
    if existing and not force:
        print(f"llama.cpp already installed: {existing}")
        return existing
    tag, asset = find_asset(gpu)
    print(f"Latest release: {tag}")
    print(f"Asset: {asset['name']} ({asset['size'] / 1e6:.0f} MB)")
    archive = INSTALL / asset["name"]
    if not archive.exists() or force:
        download(asset["browser_download_url"], archive)
    # clean extraction dir
    if LLAMA_DIR.exists():
        shutil.rmtree(LLAMA_DIR)
    LLAMA_DIR.mkdir(parents=True, exist_ok=True)
    print("Extracting...")
    server = extract(archive, LLAMA_DIR)
    print(f"Installed server: {server}")
    return server


def choose_model(model_arg):
    if model_arg is not None:
        for m in MODELS:
            if m["num"] == model_arg:
                return m
        raise SystemExit(f"--model must be 1, 2 or 3 (got {model_arg})")
    print()
    print("Choose a model to download (Q4_K_M quantization):")
    print()
    for m in MODELS:
        print(f"  {m['num']}. {m['name']}")
        print(f"     {m['size']}")
        print(f"     {m['desc']}")
        print()
    while True:
        choice = input("Enter 1, 2 or 3: ").strip()
        if choice in ("1", "2", "3"):
            return MODELS[int(choice) - 1]
        print("Please type 1, 2 or 3.")


def download_model(model, force):
    dest = MODELS_DIR / model["file"]
    if dest.exists() and not force:
        print(f"Model already present: {dest}")
        return dest
    url = f"https://huggingface.co/{model['repo']}/resolve/main/{model['file']}"
    download(url, dest)
    return dest


def write_launchers(server, model_path):
    INSTALL.mkdir(parents=True, exist_ok=True)
    port = 1234
    if sys.platform == "win32":
        bat = INSTALL / "start_llm.bat"
        bat.write_text(
            "@echo off\r\n"
            f'"{server}" -m "{model_path}" --host 127.0.0.1 --port {port} -c 4096\r\n',
            encoding="utf-8",
        )
        print(f"Wrote {bat}")
    else:
        sh = INSTALL / "start_llm.sh"
        sh.write_text(
            "#!/bin/sh\n"
            f'exec "{server}" -m "{model_path}" --host 127.0.0.1 --port {port} -c 4096\n',
            encoding="utf-8",
        )
        sh.chmod(0o755)
        print(f"Wrote {sh}")


def print_config(model, model_path):
    print()
    print("=" * 72)
    print("Setup complete.")
    print()
    print("Start the server with:")
    if sys.platform == "win32":
        print(f"  {INSTALL / 'start_llm.bat'}")
    else:
        print(f"  {INSTALL / 'start_llm.sh'}")
    print()
    print("Then add these lines to your config.yaml (next to the game exe / data root):")
    print()
    print("  llm:")
    print("    enabled: true")
    print("    url: http://localhost:1234/v1/chat/completions")
    print(f"    model: {model['file'].replace('.gguf', '')}")
    print("    lines: true")
    print("    chat: true")
    print("    timeout: 20")
    print()
    print(f"Model file: {model_path}")
    print(f"Server:     {INSTALL / 'llama.cpp'}")
    print("=" * 72)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--model", type=int, choices=(1, 2, 3), default=None,
                        help="model option 1/2/3 (skip the interactive prompt)")
    parser.add_argument("--gpu", choices=("cpu", "vulkan", "cuda"), default="cpu",
                        help="which llama.cpp build to download (default: cpu)")
    parser.add_argument("--force", action="store_true", help="re-download even if present")
    parser.add_argument("--start", action="store_true", help="launch the server after installing")
    args = parser.parse_args()

    INSTALL.mkdir(parents=True, exist_ok=True)
    MODELS_DIR.mkdir(parents=True, exist_ok=True)

    server = install_llama(args.gpu, args.force)
    model = choose_model(args.model)
    model_path = download_model(model, args.force)
    write_launchers(server, model_path)
    print_config(model, model_path)

    if args.start:
        print("\nStarting server...")
        cmd = [str(server), "-m", str(model_path), "--host", "127.0.0.1", "--port", "1234", "-c", "4096"]
        subprocess.Popen(cmd)
        print("Server launched. Press Ctrl+C in that window to stop it.")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("\nAborted.")
        sys.exit(130)
    except Exception as e:
        print(f"\nERROR: {e}", file=sys.stderr)
        sys.exit(1)
