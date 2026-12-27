"""Make an experimental Classic overlay for a fixed number of extra Copper draws."""
from __future__ import annotations

import argparse
import re
from pathlib import Path

EPOCH = "    if cp.epoch ~= view.epoch then\n"
PROBE = """        if view.era == ERA.copper then
            local values = {}
            for i = 1, COUNT do values[i] = ai.random(0, 65535) end
            print(string.format("classic_lua rng.copper time=%d count=%d draws=%s",
                view.time, COUNT, table.concat(values, ",")))
        end
"""

FAVORITE = "    cp.favorite_land = choose_favorite(view, \"land\", ARMY.favorite_land_ok) or cp.favorite_land\n"
ALIGN = """    if view.era == ERA.copper then
        local pad = {}
        for i = 1, PAD do pad[i] = ai.random(0, 65535) end
        print(string.format("classic_lua rng.align land=%s count=%d draws=%s",
            cp.favorite_land or "none", PAD, table.concat(pad, ",")))
    end
"""
PICK = """    local chosen = l[ai.random(1, #l)]
    if view.era == ERA.copper and domain == "land" then
        local options, use = {}, chosen
        for _, kind in ipairs(keys) do
            for _, class in ipairs(lines[kind]) do
                options[#options + 1] = class
                if class == "PICK" then use = class end
            end
        end
        print(string.format("classic_lua rng.land rolled=%s used=%s choices=%s",
            chosen, use, table.concat(options, ",")))
        return use
    end
    return chosen
"""
GOLD = """if chosen == "inf03_maceman" and class == "cav03_horseman" then
                    local iron = U.cost(chosen).iron
                    local price = U.cost(class)
                    if view.stock.iron < iron and view.stock.food >= price.food
                            and view.stock.gold >= price.gold then use = class end
                    print(string.format("classic_lua rng.price iron=%d food=%d gold=%d", iron, price.food, price.gold))
                end"""


def inject(main: bytes, count: int, focus: str = "all") -> bytes:
    if not 0 <= count <= 10:
        raise ValueError("expected 0..10 extra draws")
    anchor = EPOCH.encode()
    if main.count(anchor) != 1 or b"rng.copper" in main:
        raise ValueError("expected one unmodified epoch transition")
    data = main.replace(anchor, anchor + PROBE.replace("COUNT", str(count)).encode())
    return data if focus == "all" else inject_choice(data, count, focus)


def inject_choice(data: bytes, count: int, focus: str) -> bytes:
    # The two ordinary favorite rolls still happen, even for a forced
    # choice. Padding after those draws aligns all runs with offset ten.
    if focus == "land":
        line = FAVORITE.encode()
        if data.count(line) != 1:
            raise ValueError("missing favorite assignment")
        data = data.replace(line, line + ALIGN.replace("PAD", str(10-count)).encode())
        focus = "record"
    if not re.fullmatch("[a-z][a-z0-9_]*", focus):
        raise ValueError("invalid class")
    line = b"    return l[ai.random(1, #l)]\n"
    if data.count(line) != 1:
        raise ValueError("missing favorite draw")
    pick = (PICK.replace('if class == "PICK" then use = class end', GOLD)
            if focus == "sparegold" else PICK.replace("PICK", focus))
    return data.replace(line, pick.encode())


def probe_modules(source: Path, count: int, focus: str, namespace=b"classic_lua") -> dict[str, bytes]:
    """Use the epoch hook and the module that owns the choice in this build."""
    def read(path):
        return path.read_bytes().replace(namespace + b".", b"classic_lua.")

    original = read(source)
    if focus == "all" or FAVORITE.encode() in original:
        return {source.name: inject(original, count, focus)}
    purchase = source.with_name("purchasing.lua")
    if source.name != "strategy.lua" or not purchase.is_file():
        raise ValueError("missing favorite module")
    return {source.name: inject(original, count),
            purchase.name: inject_choice(read(purchase), count, focus)}


def write_overlay(source: Path, output: Path, count: int, focus: str) -> None:
    modules = probe_modules(source, count, focus)
    files = {output if name == source.name else output.with_name(name): data
             for name, data in modules.items()}
    if len(files) != len(modules):
        raise ValueError("epoch and choice modules need separate names")
    output.parent.mkdir(parents=True, exist_ok=True)
    for path in files:
        if path.exists():
            raise FileExistsError(path)
    for path, data in files.items():
        with path.open("xb") as dst:
            dst.write(data)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="Classic strategy.lua or archived main.lua")
    parser.add_argument("output", type=Path, help="matching overlay strategy.lua or main.lua")
    parser.add_argument("count", type=int)
    parser.add_argument("--focus", default="all", help="all, land (pad), record, sparegold, or a preferred class")
    args = parser.parse_args()
    write_overlay(args.source, args.output, args.count, args.focus)


if __name__ == "__main__":
    main()
