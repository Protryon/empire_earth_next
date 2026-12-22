"""posix_game random-game with a capture after the box selection and after a click at the view centre."""
import os, sys, time, pathlib
ROOT = pathlib.Path(os.environ.get('EE_ROOT', '.')).resolve()   # the checkout (run from its root)
sys.path.insert(0, str(ROOT / 'tools' / 'harness'))
import fixture_driver, posix_game

orig = fixture_driver.box_select


def box_select(g, form):
    r = orig(g, form)
    time.sleep(2)
    g.capture('box_selected')
    for i, (fx, fy) in enumerate([(0.5, 0.45), (0.5, 0.4), (0.45, 0.42)]):
        fixture_driver.pointer(g, form, fx, fy, op='lclick')
        time.sleep(2)
        g.capture(f'click{i}')
    return r


fixture_driver.box_select = box_select

# another ee-aoc (the owner's) may run: this one is renamed, and the window capture looks for its name
import os, subprocess
NAME = os.environ.get('EE_CAPTURE_NAME', 'ee-aoc')
_run = subprocess.run


def run(cmd, *args, **kw):
    if isinstance(cmd, list) and cmd[1:] == ['ee-aoc']:
        cmd = [cmd[0], NAME]
    return _run(cmd, *args, **kw)


posix_game.subprocess.run = run
posix_game.main()
