"""Check the public Worker against the exact files we just tested."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import static_site  # noqa: E402

SITE = HERE.parents[1] / "build/wasm-client/site"
PLAY = "https://play.eenext.workers.dev/"


def check(path, revision):
    url = PLAY + ("" if path == "index.html" else path)
    body = subprocess.check_output(["curl", "--silent", "--show-error", "--fail", "--max-time", "90",
                                    "--compressed", url])
    if path == "v1/info":
        if json.loads(body).get("apiVersion") != "1":
            raise ValueError(f"Desktop lobby is unavailable at {url}")
        return
    if path == "api/rooms":
        lobby = json.loads(body)
        if lobby.get("revision") != revision or not isinstance(lobby.get("games"), list):
            raise ValueError(f"Lobby revision mismatch at {url}")
        return
    with (SITE / path).open("rb") as src:
        if hashlib.sha256(body).digest() != hashlib.file_digest(src, "sha256").digest():
            raise ValueError(f"Unexpected content at {url}")


def main():
    match = json.loads((SITE / "match.json").read_bytes())
    files = ["match.json", "api/rooms", "v1/info", *sorted(static_site.SHELL - {"_headers", "match.json"})]
    for key in ("maps", "duels", "parts"):
        if match.get(key):
            files.append("assets/" + match[key][0]["name"])
    for path in files:
        for attempt in range(6):
            try:
                check(path, match["revision"])
                break
            except (ValueError, subprocess.CalledProcessError):
                if attempt == 5:
                    raise
                time.sleep(2 ** attempt)
    print(f"Verified {len(files) - 2} files and both lobby routes for {match['revision']} on {PLAY}")


if __name__ == "__main__":
    main()
