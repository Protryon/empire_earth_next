"""Vary the next random number only after a damaged army qualifies to stay."""

import argparse
from pathlib import Path

CHECK = '        if not press then\n            back = "bled"'
REPLACEMENT = '''        if press and not memory.press_draw then
            memory.press_draw = true
            local last = -1
            for _ = 1, DRAWS do last = ai.random(0, 999) end
            print(string.format("classic_lua test.press id=%d n=%d last=%d", g.id, DRAWS, last))
        end
        if OLD or not press then
            back = "bled"'''


def variant(source, offset, retreat):
    if source.count(CHECK) != 1 or 'memory.press_draw' in source:
        raise ValueError("expected the unmodified push.press branch")
    if offset not in (0, 1, 5, 10):
        raise ValueError("expected a registered draw count")
    patch = REPLACEMENT.replace("DRAWS", str(offset)).replace("OLD", "true" if retreat else "false")
    return source.replace(CHECK, patch)


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("source", type=Path, help="army.lua with the press option")
    options.add_argument("out", type=Path, help="army.lua in a new test overlay")
    options.add_argument("offset", type=int)
    options.add_argument("--retreat", action="store_true")
    args = options.parse_args()
    text = variant(args.source.read_text(), args.offset, args.retreat)
    with args.out.open("x") as out:
        out.write(text)


if __name__ == "__main__":
    main()
