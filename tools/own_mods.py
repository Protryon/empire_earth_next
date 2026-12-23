"""The mods that come with the game (mods/ in this repository): copied to the Mods folder beside Data.

  python -I tools/own_mods.py ROOT     # ROOT: the folder that holds Data

Each of them replaces its own folder there. The player's other mods, the switches (config.yaml) and the settings
(<mod>.ini beside a mod's folder) stay.
"""
import pathlib
import shutil
import sys

MODS = pathlib.Path(__file__).resolve().parent.parent / 'mods'


def install(root):
    """The repository's mods copied to root/Mods -> their names."""
    names = []
    for source in sorted(p for p in MODS.iterdir() if (p / 'mod.ini').is_file()):
        target = pathlib.Path(root) / 'Mods' / source.name
        if target.is_symlink() or target.resolve() == source:
            print(f'{target}: a link: left as it is', file=sys.stderr)
            continue
        if target.exists():
            shutil.rmtree(target)
        shutil.copytree(source, target)
        names.append(source.name)
    return names


if __name__ == '__main__':
    if len(sys.argv) != 2 or sys.argv[1].startswith('-'):
        sys.exit(__doc__)
    print('Mods: ' + ', '.join(install(sys.argv[1])))
