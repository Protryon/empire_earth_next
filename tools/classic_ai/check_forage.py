"""Check both test seats. sim_bench reports Lua failures separately from its process status."""
import json
from pathlib import Path
import sys

bench = Path(sys.argv[1])
runs = json.loads((bench / "results.json").read_text())["runs"]
if not runs:
    sys.exit("missing fixture games")
for run in runs:
    if run["rc"] or run["lua_errors"]:
        sys.exit(f'{run["id"]} failed or reported Lua errors')
    text = (bench / "runs" / (run["id"] + ".trace.txt")).read_text()
    for seat in (2, 3):
        if text.count(f" p{seat} next next.print forage regression passed |") != 1:
            sys.exit(f'{run["id"]} missing or repeated confirmation for p{seat}')
print(f"{len(runs)} games passed in both seats")
