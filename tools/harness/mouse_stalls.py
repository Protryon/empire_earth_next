"""How long the picture takes to follow the mouse, and whether the game ever stops following it (Linux/X11 only).

The display's own mouse (XTest) is moved by small steps, and the picture is read from the X server until the drawn
pointer moves. Four situations: the main menu, a running game, the same with units chosen, and with a building's
ghost at the pointer. A picture later than --late seconds is a stall, and stalls with at most two good motions
between them are one burst: they have one cause, so bursts are counted, not motions. More than --max-bursts fail the
run.

For each stall the summary has what the game's main thread and its UI thread did meanwhile: the milliseconds each
ran and waited for a processor, and where it slept. A UI thread that ran for 0 ms and slept in a futex was waiting
for a lock.

The measurement can be blind for a while: the X server or this program does not get a processor. So a motion is a
stall only if a look that began after --late still showed the pointer at its old place. If the last such look began
in time and the next one came more than 50 ms later, nobody knows when the picture came: the motion is left out.
--self-test shows this on made-up data.

With --stacks N the first N stalls are caught in the act: lldb writes every thread's stack beside the summary, and
the thread that has the lock can be read there. (lldb stops the game for seconds, so those runs are not for
counting.)

What misled earlier versions of this measurement:
- The game's log is written to the disk by a thread of its own. A window event's line there can be seconds late
  while the game is fine. Only the picture counts.
- Xvfb's -fbdir keeps the picture in a file. A busy disk then stops the X server. The picture is asked for instead.
- The game scales every motion by the smallest it has ever seen, so the first two motions are steps of 1.
- Walking units and life bars have the pointer's colour too. Only what turns to that colour near the pointer counts.
- The software renderer (lavapipe, Mesa 22.3) can draw one frame for ever with anisotropic textures: one llvmpipe
  thread stays at 100 % and the picture never comes back. So the game runs with texture_filtering=1 unless --config
  says other.
- With other work on the machine every number is worse. Compare two images in turns, A B then B A, not in two
  blocks.

    python -I tools/harness/slot.py run --owner <branch> -- xvfb-run -s "-screen 0 1024x768x24" \\
        python -I tools/harness/mouse_stalls.py --exe <the test-profile ee-aoc> [--data build/data-root] [--motions 45]

Evidence goes to build/mouse_stalls/<time>/: summary.json, game.log, stack-*.txt."""
import argparse
import ctypes as ct
import json
import os
import pathlib
import random
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))

import fixture_driver as fd  # noqa: E402
import fixture_game as fg  # noqa: E402
import posix_game  # noqa: E402
from posix_game import GAME, LOBBY, MAIN, SINGLE  # noqa: E402

BETWEEN = 2      # good motions inside a burst
FEW = 40         # fewer changed pixels are not the pointer
STEP = 30        # one motion, in the display's units
GIVE_UP = 6.0    # seconds without a picture
BLIND = 0.05     # seconds between two looks after which a time is not known


class XImage(ct.Structure):
    _fields_ = ([(name, ct.c_int) for name in ('width', 'height', 'xoffset', 'format')]
                + [('data', ct.c_void_p)]
                + [(name, ct.c_int) for name in ('byte_order', 'unit', 'bit_order', 'pad', 'depth', 'line', 'bpp')]
                + [(name, ct.c_ulong) for name in ('red', 'green', 'blue')]
                + [('obdata', ct.c_void_p), ('create', ct.c_void_p),
                   ('destroy', ct.CFUNCTYPE(ct.c_int, ct.c_void_p))])


class Display:
    """The X server's picture and its mouse."""

    def __init__(self):
        self.x, self.test = ct.CDLL('libX11.so.6'), ct.CDLL('libXtst.so.6')
        self.x.XOpenDisplay.restype = ct.c_void_p
        self.x.XOpenDisplay.argtypes = [ct.c_char_p]
        self.x.XDefaultRootWindow.restype = ct.c_ulong
        self.x.XDefaultRootWindow.argtypes = [ct.c_void_p]
        self.x.XSync.argtypes = [ct.c_void_p, ct.c_int]
        self.x.XGetImage.restype = ct.POINTER(XImage)
        self.x.XGetImage.argtypes = ([ct.c_void_p, ct.c_ulong] + [ct.c_int] * 2 + [ct.c_uint] * 2
                                     + [ct.c_ulong, ct.c_int])
        self.test.XTestFakeRelativeMotionEvent.argtypes = [ct.c_void_p, ct.c_int, ct.c_int, ct.c_ulong]
        self.display = self.x.XOpenDisplay(None)
        if not self.display:
            raise RuntimeError('no X display')
        self.root = self.x.XDefaultRootWindow(self.display)

    def picture(self, box):
        """The rows of box (left, top, right, bottom), each four bytes a pixel: blue, green, red, unused."""
        left, top, right, bottom = box
        image = self.x.XGetImage(self.display, self.root, left, top, right - left, bottom - top, 0xffffffff, 2)
        if not image:
            raise RuntimeError(f'the X server gives no picture of {box}')
        head = image.contents
        line, width = head.line, head.width * 4
        data = ct.string_at(head.data, line * head.height)
        head.destroy(ct.cast(image, ct.c_void_p))
        return [data[k * line:k * line + width] for k in range(bottom - top)]

    def move(self, dx, dy):
        self.test.XTestFakeRelativeMotionEvent(self.display, dx, dy, 0)
        self.x.XSync(self.display, 0)


def is_gold(row, at):
    """The pointer's own colour."""
    blue, green, red = row[at], row[at + 1], row[at + 2]
    return red > 190 and green > 140 and blue < 130 and red - blue > 100


def moved(before, after):
    """The pixels (x, y) that take or lose the pointer's colour."""
    out = []
    for y, (a, b) in enumerate(zip(before, after)):
        if a != b:
            out += [(at // 4, y) for at in range(0, len(a), 4)
                    if a[at:at + 3] != b[at:at + 3] and is_gold(a, at) != is_gold(b, at)]
    return out


class Threads:
    """The game's main thread and its UI thread (the first one the game starts)."""

    def __init__(self, pid):
        self.pid, self.tasks = pid, pathlib.Path(f'/proc/{pid}/task')
        ids = sorted(int(task.name) for task in self.tasks.iterdir())
        name = lambda tid: (self.tasks / str(tid) / 'comm').read_text().strip()
        self.ids = dict(main=ids[0], ui=next(tid for tid in ids[1:] if name(tid) == 'game'))

    def times(self):
        """Milliseconds on a processor and waiting for one, by thread."""
        out = {}
        for name, tid in self.ids.items():
            ran, waited = (self.tasks / str(tid) / 'schedstat').read_text().split()[:2]
            out[name] = (int(ran) / 1e6, int(waited) / 1e6)
        return out

    def where(self):
        """What each is doing now: R for running, or where in the kernel it sleeps."""
        out = {}
        for name, tid in self.ids.items():
            state = (self.tasks / str(tid) / 'stat').read_text().rsplit(')', 1)[1].split()[0]
            out[name] = state if state == 'R' else (self.tasks / str(tid) / 'wchan').read_text() or state
        return out

    def stacks(self, path):
        """Every thread's stack, to the file path."""
        command = ['lldb', '--batch', '-p', str(self.pid), '-o', 'bt all', '-o', 'detach']
        done = subprocess.run(command, capture_output=True, text=True, timeout=120)
        path.write_text(done.stdout + done.stderr)


def judge(seen, old, late):
    """One motion -> 'late', 'left out' or 'good'. seen: the first look with the pointer moved, old: when the last look
    began that showed it at its old place, both in seconds after the motion."""
    if old > late:
        return 'late'
    return 'left out' if seen - old > BLIND else 'good'


def bursts(verdicts):
    """How many bursts the late motions of one situation make."""
    count, last = 0, None
    for at, verdict in enumerate(verdicts):
        if verdict == 'late':
            count += last is None or at - last > BETWEEN + 1
            last = at
    return count


def self_test():
    """judge and bursts on made-up data: looks of 3 ms, one after the other, none while the measurement is blind."""
    def looks(picture, blind):
        now = old = 0.0
        while True:
            for start, stop in blind:
                if start <= now < stop:
                    now = stop
            end = now + 0.003
            for start, stop in blind:
                if now < start < end:   # stopped in the middle of a look
                    end = stop
            if end >= picture:
                return end, old
            old, now = now, end
    cases = [('a usual picture', 0.06, [], 'good'),
             ('slow, but in time', 0.25, [], 'good'),
             ('a stall', 0.5, [], 'late'),
             ('blind before the picture', 0.08, [(0.02, 0.06)], 'good'),
             ('blind over a usual picture', 0.06, [(0.03, 0.333)], 'left out'),
             ('stopped in the middle of a look', 0.06, [(0.0505, 0.4)], 'left out'),
             ('a stall, blind at its end', 0.5, [(0.4, 0.9)], 'late'),
             ('a stall, blind in its beginning', 0.5, [(0.05, 0.25)], 'late'),
             ('a stall hidden by a blind time', 0.5, [(0.1, 0.6)], 'left out')]
    failed = 0
    for what, picture, blind, wanted in cases:
        said = judge(*looks(picture, blind), 0.3)
        failed += said != wanted
        print(f'{"PASS" if said == wanted else "FAIL"} {what}: {said}')
    for marks, wanted in (('', 0), ('..x...x', 2), ('x..x..x', 1), ('xxx....x', 2), ('x?.x', 1)):
        count = bursts([dict(x='late').get(mark, 'good') for mark in marks])
        failed += count != wanted
        print(f'{"PASS" if count == wanted else "FAIL"} {marks!r}: {count} bursts')
    return failed


class Watch:
    def __init__(self, g, a, summary):
        self.g, self.a, self.summary = g, a, summary
        fd.focus_game(g)
        self.display, self.threads, self.stacks, self.way = Display(), Threads(g.proc.pid), 0, 1
        time.sleep(1)
        self.display.move(1, 1)
        self.display.move(-1, -1)
        time.sleep(1)

    def go(self, dx, dy):
        while dx or dy:
            x, y = max(-12, min(12, dx)), max(-12, min(12, dy))
            self.display.move(x, y)
            time.sleep(.02)
            dx, dy = dx - x, dy - y
        time.sleep(1)

    def find(self):
        """Where the pointer is: what one motion there and back changes."""
        window = fd.window_state(self.g)['window']
        full = (0, 0, *window)
        for _ in range(3):
            spots, own, first = [], set(), self.display.picture(full)
            for _ in range(10):   # what takes the colour without the mouse
                time.sleep(.05)
                own.update(moved(first, self.display.picture(full)))
            for step in (STEP, -STEP):
                before = self.display.picture(full)
                self.display.move(step, 0)
                time.sleep(.9)
                spots += [spot for spot in moved(before, self.display.picture(full)) if spot not in own]
            if len(spots) >= FEW:
                return tuple(sorted(spot[axis] for spot in spots)[len(spots) // 2] for axis in (0, 1)), window
        raise RuntimeError('the pointer is not in the picture')

    def motion(self, what, number, box):
        """One motion -> the seconds until a picture shows it (GIVE_UP without one), its verdict, a stall's evidence."""
        before, times = self.display.picture(box), self.threads.times()
        states, old, start = [], 0.0, time.monotonic()
        self.display.move(STEP * self.way, 0)
        self.way = -self.way
        while True:
            now = time.monotonic() - start
            if now > GIVE_UP or len(moved(before, self.display.picture(box))) >= FEW:
                seen = time.monotonic() - start
                break
            old = now
            if now > .03 * (len(states) + 1):
                states.append(self.threads.where())
            if now > self.a.late and self.stacks < self.a.stacks:
                self.stacks += 1
                path = self.g.out / f'stack-{what.replace(" ", "-")}-{number}.txt'
                self.threads.stacks(path)
                self.g.note(f'STACKS {path}')
            time.sleep(.0005)
        verdict = judge(seen, old, self.a.late)
        if verdict != 'late':
            return seen, verdict, None
        spent = {name: [round(b - a) for a, b in zip(times[name], end)] for name, end in self.threads.times().items()}
        asleep = {name: sorted({state[name] for state in states}) for name in times}
        return seen, verdict, dict(what=what, motion=number, seconds=round(seen, 3), ran_and_waited_ms=spent,
                                   seen_in=asleep)

    def situation(self, what):
        (x, y), (width, height) = self.find()
        box = (max(0, x - 90), max(0, y - 60), min(width, x + 130), min(height, y + 60))
        pause, delays, verdicts, stalls = random.Random(1), [], [], []
        for number in range(self.a.motions):
            time.sleep(.4 + pause.random() * .25)   # the picture at rest, and no fixed rhythm with the game's frames
            self.g.check_alive()
            delay, verdict, stall = self.motion(what, number, box)
            verdicts.append(verdict)
            if verdict != 'left out':
                delays.append(delay)
            if stall:
                stalls.append(stall)
                self.g.note(f'STALL {stall}')
        if len(delays) < self.a.motions / 2:
            raise RuntimeError(f'{what}: the measurement was blind for {self.a.motions - len(delays)} of its motions')
        ranked = sorted(delays)
        result = dict(what=what, motions=len(delays), left_out=verdicts.count('left out'),
                      median_ms=round(ranked[len(ranked) // 2] * 1000),
                      p95_ms=round(ranked[int(.95 * (len(ranked) - 1))] * 1000), worst_ms=round(ranked[-1] * 1000),
                      bursts=bursts(verdicts), load=round(os.getloadavg()[0], 1), stalls=stalls)
        self.summary['situations'].append(result)
        self.g.note('MOUSE ' + ', '.join(f'{k} {v}' for k, v in result.items() if k != 'stalls'))


def play(g, a, summary):
    g.wait(lambda s: s['form'] == MAIN, 'the main menu', 180)
    time.sleep(2)
    watch = Watch(g, a, summary)
    watch.situation('menu')
    fg.press(g, None, MAIN, 'single_player', (SINGLE,), 'single player')
    fg.press(g, None, SINGLE, 'random_map', (LOBBY,), 'random map setup')
    fd.setup_lobby(g, argparse.Namespace(ai_players=1, map_size='Small', map_type='Continental', difficulty='Easy',
                                         game_speed='Standard', lobby=[], lobby_check=['215=1']))
    fg.press(g, None, LOBBY, 'start_game', (GAME,), 'start game', timeout=300)
    fd.wait_running(g)
    watch.go(96, 60)
    watch.situation('game')
    left, top, right, bottom = fd.box_state(g.raw())['view']
    x, y = (right - left) // 10, (bottom - top) // 10
    fd.box_step(g, GAME, 'select', 'select', (left + x, top + y, right - x, bottom - y))
    watch.go(-200, -60)
    watch.situation('units chosen')
    fd.press_key(g, fd.BUILDINGS['house'][0])
    watch.go(12, 0)
    watch.situation('ghost')


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0], epilog=__doc__.split('\n', 2)[2],
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--exe', type=pathlib.Path, help='the test-profile game')
    ap.add_argument('--data', type=pathlib.Path, default=ROOT / 'build' / 'data-root', help='the data root')
    ap.add_argument('--out', default=str(ROOT / 'build' / 'mouse_stalls' / time.strftime('%Y%m%d-%H%M%S')))
    ap.add_argument('--config', action='append', default=[], help='block.key=VALUE in the fresh config.yaml')
    ap.add_argument('--motions', type=int, default=45, help='in each of the four situations')
    ap.add_argument('--late', type=float, default=.3, help='seconds: a later picture is a stall')
    ap.add_argument('--max-bursts', type=int, default=2, help='more bursts of stalls fail the run')
    ap.add_argument('--stacks', type=int, default=0, help='catch this many stalls with lldb')
    ap.add_argument('--self-test', action='store_true', help='judge made-up data; no game')
    a = ap.parse_args()
    a.config = ['graphics.texture_filtering=1'] + a.config   # (a later value wins)
    if a.self_test:
        return self_test()
    if not a.exe:
        ap.error('--exe is needed')
    if not sys.platform.startswith('linux'):
        ap.error('Linux with an X server only')
    summary = dict(exe=str(a.exe), late=a.late, max_bursts=a.max_bursts, result='FAIL', situations=[])
    g = posix_game.Game(a)
    try:
        play(g, a, summary)
        count = sum(s['bursts'] for s in summary['situations'])
        summary['bursts'] = count
        if count > a.max_bursts:
            raise RuntimeError(f'the picture stopped following the mouse in {count} bursts, more than {a.max_bursts}')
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
    print(f'RESULT {summary["result"]} mouse-stalls bursts {summary.get("bursts", "?")}'
          + (f' error: {summary["error"]}' if 'error' in summary else ''))
    return summary['result'] != 'PASS'


if __name__ == '__main__':
    sys.exit(main())
