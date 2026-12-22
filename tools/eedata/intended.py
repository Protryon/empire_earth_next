"""The committed tables' deliberate differences from retail, line by line.

data/db is the conversion of the retail tables plus these changes. eedata.py check (d) expects exactly them, and
open_data.py db-regen applies them after converting retail, so a regeneration does not undo one. A change to a table
the game ships goes here in the same commit, with its reason.
"""

# file: [(the retail line, the committed line, why)]
INTENDED = {
    'dbworld.csv': [
        ('26,unit_limit_range,,,50,1200', '26,unit_limit_range,,,50,5000', 'population cap raised to 5000 (2259d7aa25)'),
        ('27,unit_limit_default,,,500,', '27,unit_limit_default,,,2000,', 'default population limit 2000 (2259d7aa25)'),
    ],
}


def apply(texts, intended=None):
    """{file name: retail text (bytes)} -> the same with the intended lines in place. Each retail line must occur
    exactly once: ValueError when the conversion no longer makes it."""
    out = dict(texts)
    for name, changes in (INTENDED if intended is None else intended).items():
        if name not in out:
            raise ValueError(f'intended.py: the conversion makes no {name}')
        lines = out[name].split(b'\n')
        for retail, ours, _ in changes:
            at = [i for i, line in enumerate(lines) if line == retail.encode()]
            if len(at) != 1:
                raise ValueError(f'intended.py: {name} has {len(at)} lines {retail!r}, expected one')
            lines[at[0]] = ours.encode()
        out[name] = b'\n'.join(lines)
    return out
