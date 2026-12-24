"""Where a click acts that gives the game's window the focus (Linux/X11 only).

In a running game another window takes the focus, the display's mouse goes over the game, and the click comes right
after the focus, as a window manager gives them. Then: the game's pointer stayed where it was while the focus was gone,
the map did not scroll although that was at the edge, and the click is where the display's mouse is. Bare Xvfb only:
with a window manager the focus would not go where this program sends it.

    python -I tools/harness/slot.py run --owner <branch> -- xvfb-run -s "-screen 0 1280x960x24" \\
        python -I tools/harness/focus_click.py --exe <the test-profile ee-aoc> [--data build/data-root]

Evidence goes to build/focus_click/<time>/: summary.json, game.log."""
import argparse
import ctypes as ct
import json
import pathlib
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))

import fixture_driver as fd  # noqa: E402
import fixture_game as fg  # noqa: E402
import posix_game  # noqa: E402
from posix_game import GAME, LOBBY, MAIN, SINGLE  # noqa: E402

LEFT, RIGHT = 1, 3
CLICKS = ((LEFT, 300, 250), (RIGHT, 700, 450), (RIGHT, 220, 400))


class Display:
    """The X server's focus and mouse, with a window of this program's own."""

    def __init__(self, pid):
        ptr, num, win = ct.c_void_p, ct.c_int, ct.c_ulong
        self.x, self.test = ct.CDLL('libX11.so.6'), ct.CDLL('libXtst.so.6')
        x = self.x
        x.XOpenDisplay.restype, x.XOpenDisplay.argtypes = ptr, [ct.c_char_p]
        x.XDefaultRootWindow.restype, x.XDefaultRootWindow.argtypes = win, [ptr]
        x.XCreateSimpleWindow.restype = win
        x.XCreateSimpleWindow.argtypes = [ptr, win, num, num, ct.c_uint, ct.c_uint, ct.c_uint, win, win]
        x.XMapWindow.argtypes = [ptr, win]
        x.XSync.argtypes = [ptr, num]
        x.XSetInputFocus.argtypes = [ptr, win, num, win]
        x.XTranslateCoordinates.argtypes = [ptr, win, win, num, num, ptr, ptr, ptr]
        self.test.XTestFakeMotionEvent.argtypes = [ptr, num, num, num, win]
        self.test.XTestFakeButtonEvent.argtypes = [ptr, ct.c_uint, num, win]
        self.dpy = x.XOpenDisplay(None)
        if not self.dpy:
            raise RuntimeError('no X display')
        self.game = fd.xvfb_window(x, self.dpy, pid)
        root = x.XDefaultRootWindow(self.dpy)
        self.other = x.XCreateSimpleWindow(self.dpy, root, 1200, 900, 20, 20, 0, 0, 0)
        x.XMapWindow(self.dpy, self.other)
        x.XSync(self.dpy, 0)
        left, top = ct.c_int(), ct.c_int()
        x.XTranslateCoordinates(self.dpy, self.game, root, 0, 0, ct.byref(left), ct.byref(top), ct.byref(win()))
        self.origin = left.value, top.value
        time.sleep(1)

    def focus(self, window):
        self.x.XSetInputFocus(self.dpy, window, 2, 0)   # RevertToParent, CurrentTime

    def move(self, x, y):
        """The mouse to a place in the game's window."""
        self.test.XTestFakeMotionEvent(self.dpy, -1, self.origin[0] + x, self.origin[1] + y, 0)
        self.x.XSync(self.dpy, 0)

    def button(self, button, down):
        self.test.XTestFakeButtonEvent(self.dpy, button, down, 0)
        self.x.XSync(self.dpy, 0)


def telemetry(g):
    """The next poll's pointer and camera."""
    time.sleep(1.2)
    g.check_alive()
    t = g.state()['telemetry']
    return t['mouse'], t['camera']


def near(mouse, x, y, by=12):
    return abs(mouse['x'] - x) <= by and abs(mouse['y'] - y) <= by


def play(g, a, summary):
    g.wait(lambda s: s['form'] == MAIN, 'the main menu', 180)
    time.sleep(2)
    fg.press(g, None, MAIN, 'single_player', (SINGLE,), 'single player')
    fg.press(g, None, SINGLE, 'random_map', (LOBBY,), 'random map setup')
    fd.setup_lobby(g, argparse.Namespace(ai_players=1, map_size='Small', map_type='Continental', difficulty='Easy',
                                         game_speed='Standard', lobby=[], lobby_check=['215=1']))
    fg.press(g, None, LOBBY, 'start_game', (GAME,), 'start game', timeout=300)
    fd.wait_running(g)
    fd.focus_game(g)
    time.sleep(1)
    left, top, right, bottom = fd.box_state(g.raw())['view']
    fd.box_step(g, GAME, 'select', 'select', (left + 40, top + 40, right - 40, bottom - 40))
    display, failed = Display(g.proc.pid), []
    for button, x, y in CLICKS:
        # to the window's left edge, where the map scrolls, and away with the focus
        width, height = fd.window_state(g)['window']
        seq = g.command(f'pointer {GAME} 0 {height // 2}')
        g.wait(lambda s: s['command'] >= seq, 'the pointer at the edge', 30)
        display.focus(display.other)
        display.move(x, y)
        gone, before = telemetry(g)
        still, after = telemetry(g)
        display.focus(display.game)
        display.button(button, 1)
        time.sleep(.15)
        display.button(button, 0)
        back, _ = telemetry(g)
        row = dict(button=button, click=(x, y), window=(width, height), gone=gone, back=back,
                   stayed=near(gone, 0, height // 2) and near(still, 0, height // 2),
                   scrolled=before != after, placed=near(back, x, y))
        summary['clicks'].append(row)
        g.note(f'CLICK {row}')
        if not (row['stayed'] and row['placed']) or row['scrolled']:
            failed.append((x, y))
    if failed:
        raise RuntimeError(f'the clicks {failed} did not act where the mouse was')


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0], epilog=__doc__.split('\n', 2)[2],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--exe', type=pathlib.Path, required=True, help='the test-profile game')
    ap.add_argument('--data', type=pathlib.Path, default=ROOT / 'build' / 'data-root', help='the data root')
    ap.add_argument('--out', default=str(ROOT / 'build' / 'focus_click' / time.strftime('%Y%m%d-%H%M%S')))
    ap.add_argument('--config', action='append', default=[], help='block.key=VALUE in the fresh config.yaml')
    a = ap.parse_args()
    a.config = ['graphics.texture_filtering=1'] + a.config   # (lavapipe can draw one anisotropic frame for ever)
    if not sys.platform.startswith('linux'):
        ap.error('Linux with an X server only')
    summary = dict(exe=str(a.exe), result='FAIL', clicks=[])
    g = posix_game.Game(a)
    try:
        play(g, a, summary)
        summary['result'] = 'PASS'
    except Exception as e:
        summary['error'] = str(e)
        g.note(f'FAIL {e}')
    finally:
        g.stop()
        fd.fail_on_exit(summary, [g])
        summary['log'] = g.log_lines
        (g.out / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    print(f'EVIDENCE {g.out}')
    print(f'RESULT {summary["result"]} focus-click' + (f' error: {summary["error"]}' if 'error' in summary else ''))
    return summary['result'] != 'PASS'


if __name__ == '__main__':
    sys.exit(main())
