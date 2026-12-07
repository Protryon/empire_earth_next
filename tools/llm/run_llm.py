#!/usr/bin/env python3
"""Launch the locally installed LLM server (llama.cpp) for Empire Earth: Age of AI.

Cross-platform (Windows/macOS/Linux). Starts build/llm/llama.cpp/llama-server with
one of the .gguf models in build/llm/models, waits until it answers on
http://localhost:<port>, then prints the ready URL.

Usage:
    python -I tools/llm/run_llm.py                # pick a model if more than one
    python -I tools/llm/run_llm.py --model foo.gguf
    python -I tools/llm/run_llm.py --port 8080
    python -I tools/llm/run_llm.py --foreground   # run in the foreground (Ctrl+C to stop)
"""

import argparse
import os
import signal
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
BASE = ROOT / "build" / "llm"
SERVER_NAME = "llama-server.exe" if sys.platform == "win32" else "llama-server"


def find_server():
    if not (BASE / "llama.cpp").exists():
        return None
    for p in (BASE / "llama.cpp").rglob(SERVER_NAME):
        if p.is_file():
            return p
    for p in (BASE / "llama.cpp").rglob("llama-server*"):
        if p.is_file() and p.name.startswith("llama-server"):
            return p
    return None


def find_models():
    mdir = BASE / "models"
    if not mdir.exists():
        return []
    return sorted(mdir.glob("*.gguf"), key=lambda p: p.stat().st_mtime, reverse=True)


def health_ok(port):
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/health", timeout=2) as r:
            return r.status == 200
    except Exception:
        return False


def already_running(port):
    return health_ok(port)


def choose_model(model_arg, models):
    if model_arg:
        for m in models:
            if m.name == model_arg or m.stem == model_arg:
                return m
        raise SystemExit(f"model not found: {model_arg}\nAvailable: {', '.join(m.name for m in models)}")
    if len(models) == 1:
        return models[0]
    if not models:
        raise SystemExit("No .gguf models found in build/llm/models. Run setup first.")
    print("Available models:")
    for i, m in enumerate(models, 1):
        size = m.stat().st_size / 1e6
        print(f"  {i}. {m.name}  ({size:.0f} MB)")
    while True:
        choice = input("Enter number: ").strip()
        if choice.isdigit() and 1 <= int(choice) <= len(models):
            return models[int(choice) - 1]
        print("Please enter a valid number.")


def list_server_models(port):
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/v1/models", timeout=3) as r:
            import json
            data = json.load(r)
            return [m.get("id", "?") for m in data.get("data", [])]
    except Exception:
        return []


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--model", default=None, help="model filename or stem (skip the prompt)")
    parser.add_argument("--port", type=int, default=1234, help="port to listen on (default 1234)")
    parser.add_argument("--ctx", type=int, default=4096, help="context size (default 4096)")
    parser.add_argument("--foreground", action="store_true", help="run in the foreground")
    args = parser.parse_args()

    server = find_server()
    if not server:
        raise SystemExit("llama-server not found. Run tools/llm/setup_llm.py (or .bat) first.")

    models = find_models()
    if not models:
        raise SystemExit("No .gguf models found in build/llm/models. Run setup first.")

    model = choose_model(args.model, models)

    if already_running(args.port):
        print(f"LLM server already running on http://127.0.0.1:{args.port}")
        ids = list_server_models(args.port)
        if ids:
            print("Models:", ", ".join(ids))
        return

    cmd = [str(server), "-m", str(model), "--host", "127.0.0.1", "--port", str(args.port), "-c", str(args.ctx)]
    print(f"Starting: {server}")
    print(f"Model:    {model.name}")
    print(f"Port:     {args.port}")

    if args.foreground:
        os.execvp(str(server), cmd)

    proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    print(f"PID:      {proc.pid}")

    deadline = time.time() + 60
    ready = False
    while time.time() < deadline:
        time.sleep(2)
        if proc.poll() is not None:
            raise SystemExit(f"llama-server exited (code {proc.returncode}).")
        if health_ok(args.port):
            ready = True
            break

    if not ready:
        proc.terminate()
        raise SystemExit("Server did not become ready within 60 s.")

    ids = list_server_models(args.port)
    print()
    print(f"LLM server ready: http://127.0.0.1:{args.port}/v1/chat/completions")
    if ids:
        print("Models:", ", ".join(ids))
    print(f"Stop with: kill {proc.pid}   (or: pkill -f llama-server)")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("\nAborted.")
        sys.exit(130)
    except SystemExit:
        raise
    except Exception as e:
        print(f"ERROR: {e}", file=sys.stderr)
        sys.exit(1)
