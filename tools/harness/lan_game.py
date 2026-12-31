"""TEST ONLY: a LAN game between two instances of the game on this machine, through the game's LAN page.

The host and joiner open Other Multiplayer, create and discover a LAN game, join,
ready up, launch, and confirm that physics advances on both ends. The harness clicks
named iced widgets and checks the lobby's state through the in-process fixture.

  python -I tools/harness/lan_game.py [--exe EXE] [--data TREE] [--out DIR] [--play-seconds 60] [--timeout 900] [--slot K]

The LAN page runs on the lobby protocol (docs/progress/lan-on-lobby-protocol-plan.md): the host's pocket lobby, the
discovery browser and the Internet's staging room, read through the fixture's `lannet` line (tools/harness/README.md,
"The LAN game gate"). --direct-join: the joiner adds the host's address on the Direct Connect tab and joins by it
instead of the LAN list. --lobby-only and --launch-holds capture the lobby's screens for iced_compare --exercise won.

With --chat-smoke: a staging chat line each way.
With --share-file saved: the host saves the game, both leave it and the host hosts another that plays the save. The
joiner runs on a second stage without the save, so it can only have it from the host's pocket lobby.
The joiner has another file of that name, which the game must keep under a new one.
With --mods DIR both ends run with the mods in DIR (those with DefaultOn=1). --joiner-without-mods gives them to the
host only: the run passes when the join is refused with a message. --host-only-mods is the same for cosmetic mods, with
which the game must be joined and stay in step.
With --leave-launch back|dissolve|tab|close: the joiner stops answering before the launch, so the host waits for it, and
the host leaves: its game by Dissolve Game, then also the lobby by Logout, the lobby at once by Logout (and OK) from the LAN tab over
its game, or the program by its window's close. The launch must be given up and must not go on past its 90 s; after Logout
the lobby is opened again and a random map is played.
With --lost-client two more players join, and the joiner stops answering (`silent`) or closes its game (`leaves`) while
the host still waits for the last one: the host's server must give the joiner's seat up, the third player must see it,
and the others play without it. With --lost-in-play too the joiner is lost after 15 s of play, and the game of the
others must go on; summary.json has how long it stood still (`stalls`). There it can also leave by the pause menu
(`exits`), or resign first and then leave (`resigns`). With `kicked` the host kicks the joiner from the
staging room instead, before the launch.
With --close-window the joiner or the host of two closes its window, in the room or in play, and its program must end
within 2 s, also when the other one answers nothing; --lost-client leaves and --lost-host leaves check that too.
With --lost-host a third player joins. The host closes its window (`leaves`), uses Exit game (`exits`) or dies
without warning (`crash`). One of the two others must become the host, and an order of the other must run at both.
With --dialogue migration the host closes its window during a cinematic. Check that it ends on departure and
that the new host alone can skip the next one. Compare both remaining players' checksums throughout.
With --return-via-summary, the joiner exits through the pause menu and the post-game summary.
Both the summary and the resumed LAN lobby must draw before the run passes (the joiner back on the LAN page, out of
the game).
The Internet lobby is tools/harness/internet_game.py's (--with-game drives its screens).

Evidence: --out (default build/lan_game/<time>[-s<K>]): host/ and joiner/ (game.log, ui/, the frames), summary.json.
Exit 0 on PASS.
Slot: --slot K (else EE_HARNESS_SLOT; tools/harness/slot.py run) holds both ends: they share the stage
build/fixture_game/stage-s<K> and one port offset 16 * (K + 1) (the game's port 33334, the LAN discovery
broadcast 8585 and the lobby port 8888: the joiner reaches the host's game port by its own offset, and another slot's
games broadcast on another port, so its LAN list shows only this slot's game); the mutexes are s<K>-host and
s<K>-joiner. Unslotted, the ends use the default ports: then no other LAN game may run.
"""
import argparse
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import threading
import json
import os
import pathlib
import re
import shutil
import signal
import socket
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import fixture_driver
import fixture_game
import lan_dialogue
from ai_game import GAME
from fixture_driver import MAIN

SHARED_SAVE = 'GateShare'    # --share-file saved: the multiplayer saved game's name
LEGACY_GAME_FORM = 30        # the retired lobby return form must stay off the stack


def parse_lannet(text):
    """The fixture's `lannet` line (README "The LAN game gate") -> dict(protocol=..., page=, ingame=, hosting=, found=,
    direct=, staging=, ready=, chat=, file=, dialog=, launched=, computers=), or None without the line."""
    for line in text.splitlines():
        p = line.split()
        if p[:2] == ['lannet', 'protocol'] and len(p) >= 3:
            out = dict(protocol=p[2])
            for i in range(3, len(p) - 1, 2):
                try:
                    out[p[i]] = int(p[i + 1])
                except ValueError:
                    pass
            return out
    return None


def parse_seats(text):
    """The fixture's `seats` line -> dict(server=, state=, seats=[(kind, connected, name)]), or None without a session."""
    for line in text.splitlines():
        p = line.split()
        if p[:2] == ['seats', 'server'] and len(p) >= 5:
            seats = [seat.split(':', 2) for seat in p[5:]]
            return dict(server=int(p[2]), state=int(p[4]), seats=[(int(k), int(r), name) for k, r, name in seats])
    return None


def parse_lobby(text):
    """The fixture's lobby lines -> dict(open, lobby={shown, screen, lan, login, modal}, lobby_subview, lobby_dialog)"""
    out = dict(open=False, lobby=None, lobby_subview=None, lobby_dialog=None)
    for line in text.splitlines():
        p = line.split()
        try:
            if p[:2] == ['lobbyopen', '1']:
                out['open'] = True
            elif p[:1] == ['lobby'] and len(p) >= 11:
                out['lobby'] = {p[k]: int(p[k + 1]) for k in range(1, 11, 2)}
            elif p[:1] == ['lobbyview'] and len(p) >= 5 and p[1] == 'subview' and p[3] == 'dialog':
                out['lobby_subview'] = p[2]
                out['lobby_dialog'] = p[4]
        except (IndexError, ValueError):
            pass
    return out


def read_checksums(path, offset=0):
    """EE_TEST_CHECKSUMS' file -> [{field: text}] in order, without a last line the game was stopped in. A tick that
    waited for the other end's orders wrote the line before it again: once is enough."""
    with pathlib.Path(path).open('rb') as file:
        file.seek(offset)
        text = file.read().decode('ascii')
    lines = text[:text.rfind('\n') + 1].splitlines()
    return [dict(word.split('=', 1) for word in line.split())
            for before, line in zip([None] + lines, lines) if line != before]


def compare_checksums(host, joiner):
    """Both ends' rows, tick by tick up to the end of the shorter -> dict(ticks=compared, first=, last=, difference=None
    or dict(pt=, fields={name: [host, joiner]}))."""
    if not host or not joiner:
        raise RuntimeError(f'no checksums: host {len(host)} rows, joiner {len(joiner)}')
    out = dict(ticks=0, first=int(host[0]['pt']), last=None, difference=None)
    for a, b in zip(host, joiner):
        fields = {k: [a.get(k), b.get(k)] for k in sorted(a.keys() | b.keys()) if a.get(k) != b.get(k)}
        if fields:
            out['difference'] = dict(pt=int(a['pt']), fields=fields)
            break
        out['ticks'] += 1
        out['last'] = int(a['pt'])
    return out


class End(fixture_game.Game):
    """One end of the LAN game: the staged exe under the fixture, its evidence in out/<label>."""

    def __init__(self, a, out, label, stage=None):
        self.label = label
        self.rows = []   # the milestones' rows with their views (summary.json "milestones")
        # its own single-instance mutex (EECreateInstanceMutex, TEST ONLY: EE_TEST_INSTANCE <label> or s<K>-<label>)
        super().__init__(a, pathlib.Path(out) / label, label, stage)

    def note(self, text):
        super().note(f'[{self.label}] {text}')

    def lobby(self):
        return parse_lobby(self.raw())

    def wait_net(self, pred, what, timeout=60):
        """Waits for the `lannet` line (the LAN page on the lobby protocol) to satisfy `pred`."""
        end = time.monotonic() + timeout
        while True:
            self.check_alive()
            st = parse_lannet(self.raw())
            if st is not None and st.get('protocol') == 'lobby' and pred(st):
                return st
            if time.monotonic() > end:
                raise RuntimeError(f'[{self.label}] timeout waiting for {what}: lannet {st}')
            time.sleep(0.25)

    def wait_lobby(self, pred, what, timeout=60):
        end = time.monotonic() + timeout
        while True:
            self.check_alive()
            st = self.lobby()
            if pred(st):
                return st
            if time.monotonic() > end:
                lines = [v for v in self.raw().splitlines()
                         if v.split(' ')[0] in ('lobbyopen', 'lobby', 'lobbyview', 'iced', 'iced_top_form', 'form', 'stack')]
                raise RuntimeError(f'[{self.label}] timeout waiting for {what}; the lobby state:\n' + '\n'.join(lines))
            time.sleep(0.25)

    def lobby_verdict(self, seq, timeout=15):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            self.check_alive()
            found = re.findall(rf'^TEST UI (lobby-\S+) .*\(seq {seq}, top form', self.game_output(), re.M)
            done = [v for v in found if v != 'lobby-posted']
            if done:
                return done[-1]
            if found and self.proc.poll() is not None:
                break
            time.sleep(0.2)
        return None

    def iced_widget(self, key, what, timeout=60):
        """Read the active form and widget index from one fixture snapshot."""
        end = time.monotonic() + timeout
        while True:
            self.check_alive()
            st = self.state()
            found = [i for i, w in st['iced'].items() if w['key'] == key]
            if found and st.get('iced_top_form'):
                return st['iced_top_form'], found[0]
            if time.monotonic() > end:
                raise RuntimeError(f'[{self.label}] timeout waiting for the iced widget {key} ({what}); iced {st["iced"]}')
            time.sleep(0.25)

    def iced_verdict(self, seq, want, what, timeout=10):
        end = time.monotonic() + timeout
        while self.verdict(seq) is None and time.monotonic() < end:
            time.sleep(0.1)
        verdict = self.verdict(seq)
        if verdict != want:
            raise RuntimeError(f'[{self.label}] {what}: the fixture says {verdict!r}')

    def iclick(self, key, what, timeout=60):
        """Clicks the iced LAN lobby's widget `key` (once it is listed)."""
        form, n = self.iced_widget(key, what, timeout)
        seq = self.command(f'iclick {form} {n}')
        self.iced_verdict(seq, 'iced-clicked', what)
        self.note(f'ICED {what}: {key} clicked')
        time.sleep(0.5)   # the click's message runs at the next frame, its action at the next lobby pass
        return form

    def ichoose(self, key, index, what):
        """Opens the drop-down list of the iced combo box `key` and clicks its entry `index`: the list opens under the
        box, each entry as high as the box, and must fit there. Its entries have no widgets of their own."""
        self.iclick(key, what)
        st = self.state()
        x, y, w, h = next(widget['rect'] for widget in st['iced'].values() if widget['key'] == key)
        at = f'{int(x + w / 2)} {int(y + h + 1 + round(h) * (index + 0.5))}'
        self.iced_verdict(self.command(f'lclick {st["form"]} {at}'), 'clicked', what)
        self.note(f'ICED {what}: entry {index} of {key} clicked')
        time.sleep(1)   # the press comes after 300 ms, the release after 200 ms more

    def itype(self, key, text, what):
        """Focuses the iced input `key`, clears it and types `text`."""
        form = self.iclick(key, what)
        for ch in [None, *text]:
            seq = self.command(f'itype {form} {0 if ch is None else ord(ch)}')
            self.iced_verdict(seq, 'iced-typed', what)
            time.sleep(0.05)
        self.note(f'ICED {what}: typed {text!r}')
        time.sleep(0.5)

    def capture(self, name, view=None):
        """The frame `<label>-<name>`; with `view` (a function of the ui-state text) its row names the view this run
        shows (tools/iced_compare.py EXPECTED_VIEWS checks it on both runs)."""
        raw = self.raw() if view is not None else None
        try:
            pixels = fixture_driver.capture_frame(self, f'{self.label}-{name}')
            (self.out / f'{self.label}-{name}.txt').write_text(self.raw(), encoding='latin-1')
        except RuntimeError as error:   # evidence only
            self.note(f'CAPTURE {name} skipped: {error}')
            return None
        if view is not None:
            self.rows.append(dict(milestone=f'{self.label}-{name}', view=view(raw)))
            self.note(f'VIEW {name}: {self.rows[-1]["view"]}')
        return pixels


def iced_keys(raw):
    return {line.split()[2] for line in raw.splitlines() if line.split()[:1] == ['iced'] and len(line.split()) >= 3}


def lobby_dialog(raw):
    """The lobby's active lobbyops / logicshell dialog kind (the fixture's "lobbyview ... dialog <kind>"), or None."""
    kind = parse_lobby(raw).get('lobby_dialog')
    return None if kind in (None, 'none') else kind


# A view and the iced widgets it draws when iced stands in for the lobby (its probe keys)
LOBBY_VIEW_KEYS = {'lan_password_prompt': {'lan_join_password', 'lan_join_confirm', 'lan_join_cancel'},
                   'message_box': {'lobby_error_back'},
                   'lan_name': {'lobby_lan_name_input', 'lobby_lan_name_ok', 'lobby_lan_name_cancel'},
                   'lan_port': {'lobby_lan_port_input', 'lobby_lan_port_ok', 'lobby_lan_port_cancel'},
                   'direct_connect': {'lobby_dc_name', 'lobby_dc_address', 'lobby_dc_add', 'lobby_dc_cancel'}}


def lobby_view(raw):
    """Identify the active model dialog and report missing or unexpected widget sets."""
    st = parse_lobby(raw)
    keys = iced_keys(raw)
    kind = lobby_dialog(raw)
    if kind == 'password' and st.get('lobby_subview') == 'lan':
        view = 'lan_password_prompt'   # the LAN logic's PasswordDialog (logicshell LanPasswordDialog)
    elif kind is not None:
        view = kind
    elif keys & LOBBY_VIEW_KEYS['lan_password_prompt']:
        view = 'lan_password_prompt'
    elif st['lobby'] is not None and st['lobby']['modal'] == 1:
        view = 'modal'
    else:
        view = 'none'
    want = LOBBY_VIEW_KEYS.get(view)
    if view == 'lan_password_prompt' and kind == 'password':
        want = {'lobby_password_input', 'lobby_password_ok', 'lobby_password_cancel'}
    if want is not None and not want <= keys:
        view += ':iced=' + ','.join(sorted(keys))
    return view


def close_lobby_dialog(g, kind, cancel_key):
    g.iclick(cancel_key, f'Cancel ({kind})')
    g.wait_lobby(lambda s: s.get('lobby_dialog') == 'none' and s['lobby'] is not None and s['lobby']['modal'] == 0,
                 f'the {kind} dialog closed', 30)


def capture_lan_name_port(g):
    """Open, capture and cancel the name and port dialogs on the Options tab."""
    g.iclick('lan_opt_user_add', 'Add (LAN name)')
    g.wait_lobby(lambda s: s.get('lobby_dialog') == 'lan_name' and lobby_view(g.raw()) == 'lan_name',
                 'the LAN name dialog and its widgets', 30)
    fixture_game.wait_iced_synced(g, 'LAN name drawn')
    g.capture('dialog-lan-name', view=lobby_view)
    close_lobby_dialog(g, 'lan_name', 'lobby_lan_name_cancel')
    g.iclick('lan_opt_change_port', 'Change (LAN port)')
    g.wait_lobby(lambda s: s.get('lobby_dialog') == 'lan_port' and lobby_view(g.raw()) == 'lan_port',
                 'the LAN port dialog and its widgets', 30)
    fixture_game.wait_iced_synced(g, 'LAN port drawn')
    g.capture('dialog-lan-port', view=lobby_view)
    close_lobby_dialog(g, 'lan_port', 'lobby_lan_port_cancel')


def capture_staging_team_chat(host, joiner):
    for g in (host, joiner):
        g.iclick('ws_tab_team_chat', 'Team Chat tab')
    time.sleep(1)
    host.capture('staging-team-chat')
    joiner.capture('staging-team-chat')


SPLASH = 23                  # the loading screen (form 23)
PAUSE = 28                   # the pause menu (form 28)
MP_HALT_PT = 60              # the tick both ends stand at for the multiplayer pause menu (the same in runs A and B)
MP_FROZEN_MS = 10000         # their graphics clock, pinned (fixture_game.py ICED_FROZEN_MS)
MP_SEED = 2                  # EE_TEST_SEED of both ends with --launch-holds: the same map in runs A and B


def splash_line(raw):
    """The fixture's loading screen line -> dict(load=(cur, max), players=n, rows=[(name, cur, max)]) or None."""
    for line in raw.splitlines():
        p = line.split()
        if p[:2] == ['splash', 'load'] and len(p) >= 7 and p[3] == 'players' and p[5] == 'rows':
            cur, mx = (int(v) for v in p[2].split('/'))
            rows = []
            if p[6] != '-':
                for r in p[6].split(','):
                    name, bar = r.rsplit(':', 1)
                    rc, rm = (int(v) for v in bar.split('/'))
                    rows.append((name, rc, rm))
            return dict(load=(cur, mx), players=int(p[4]), rows=rows)
    return None


def load_held(raw):
    """The fixture's load hold has been reached ("loadhold 1 1")."""
    return any(line.split() == ['loadhold', '1', '1'] for line in raw.splitlines())


def splash_view(raw):
    """The held loading screen needs the main bar and a complete row for each named peer."""
    st = fixture_driver.parse_state(raw)
    sp = splash_line(raw)
    if st.get('form') != SPLASH or sp is None:
        return f'form {st.get("form")}'
    if (sp['load'] == (100, 100) and sp['players'] == 2
            and sp['rows'] == [('lanhost', 100, 100), ('lanjoiner', 100, 100)]
            and 'load_progress' in iced_keys(raw)):
        return 'splash_multiplayer'
    return f'splash load {sp["load"]} rows {sp["rows"]} iced {sorted(iced_keys(raw))}'


def pause_view(raw):
    """The pause menu's view: 'pause_menu_multiplayer' (form 28 in a multiplayer session; its iced Return to Game when
    iced draws)."""
    st = fixture_driver.parse_state(raw)
    multiplayer = fixture_driver.parse_telemetry(raw).get('multiplayer')
    if st.get('form') != PAUSE:
        return f'form {st.get("form")}'
    view = 'pause_menu_multiplayer' if multiplayer else 'pause_menu_single'
    keys = iced_keys(raw)
    if keys and 'return_to_game' not in keys:
        view += ':iced=' + ','.join(sorted(keys))
    return view


def iced_drawn(raw):
    """The fixture's 'iced_drawn <frames> <screens...>' line: the graphics thread's iced frames and the screens its
    last one drew (None without the line)."""
    for line in raw.splitlines():
        part = line.split()
        if part[:1] == ['iced_drawn'] and len(part) >= 2:
            return int(part[1]), part[2:]
    return None


def wait_iced_drawn(g, screen, what, frames=3, timeout=60):
    """Waits until the graphics thread drew `frames` more iced frames, the last with `screen` up."""
    start = iced_drawn(g.raw())
    if start is None:
        raise RuntimeError(f'[{g.label}] {what}: the fixture reports no iced_drawn line')
    end = time.monotonic() + timeout
    while True:
        now = iced_drawn(g.raw())
        if now and now[0] >= start[0] + frames and screen in now[1]:
            g.note(f'ICED {what}: frame {now[0]} drew {" ".join(now[1])}')
            return now
        if time.monotonic() > end:
            raise RuntimeError(f'[{g.label}] {what}: iced_drawn {now} (from {start}) within {timeout} s')
        time.sleep(0.2)


def fixture_cmd(g, line, want, what, timeout=15):
    """A fixture command and its verdict."""
    seq = g.command(line)
    end = time.monotonic() + timeout
    while g.verdict(seq) is None and time.monotonic() < end:
        time.sleep(0.1)
    if g.verdict(seq) != want:
        raise RuntimeError(f'[{g.label}] {what}: the fixture says {g.verdict(seq)!r} for {line!r}')
    g.note(f'FIXTURE {what}: {line}')


def launch_holds(host, joiner, a, launch, summary):
    """--launch-holds: the staged game started with both ends' load held (the test profile's loadhold), the loading
    screens captured at the same frame (bars full, waiting for the players), then both ends halted at MP_HALT_PT and
    the host's pause menu captured over the same world in both runs."""
    ends = (host, joiner)
    for g in ends:   # set before the start (any top form): the load must not report itself loaded before the hold
        fixture_cmd(g, 'loadhold 0 0 1', 'load-held', 'the load hold')
    launch()
    for g in ends:
        g.wait_net(lambda s: s['launched'] >= 1, 'the launch handed to the game', 60)
    for g in ends:
        g.wait(lambda s: s['form'] == SPLASH, 'the loading screen', 180)
    for g in ends:
        g.wait(lambda s, g=g: load_held(g.raw()), 'the load held', 240)
    # the players' 100 percent reaches the other end as a message; then both screens stand still
    for g in ends:
        g.wait(lambda s, g=g: splash_view(g.raw()) == 'splash_multiplayer', 'both players loaded', 60)
    for g in ends:   # the pointer at one place in both runs (an iced Start click moved it)
        fixture_driver.pointer(g, SPLASH, *fixture_driver.PARK)
    time.sleep(1)
    for g in ends:
        fixture_game.wait_iced_synced(g, 'the loading screen drawn loaded')
    for g in ends:
        g.capture('splash-mp', view=splash_view)
        fixture_cmd(g, f'halt {SPLASH} 0 {MP_HALT_PT}', 'halted', 'the halt')
        fixture_cmd(g, f'freeze {SPLASH} 1 {MP_FROZEN_MS}', 'frozen', 'the frozen clock')
    for g in ends:
        fixture_cmd(g, 'loadhold 0 0 0', 'load-held', 'the load released')
    for g in ends:
        g.wait(lambda s: s['form'] == GAME and s['telemetry'].get('map') and s['telemetry'].get('ticks', 0) >= MP_HALT_PT,
               f'PT {MP_HALT_PT}', 240)
    time.sleep(1)
    for g in ends:
        ticks = g.state()['telemetry'].get('ticks')
        if ticks != MP_HALT_PT:
            raise RuntimeError(f'[{g.label}] the halt at PT {MP_HALT_PT} landed on PT {ticks}')
        fixture_driver.dismiss(g, g.state())
    summary['halt_pt'] = MP_HALT_PT
    fixture_game.press(host, {}, fixture_game.GAME, 'hud_options', (PAUSE,), 'the pause menu')
    # the halted multiplayer game presents few frames: an iced menu takes some seconds to reach one. With the iced
    # pause menu on, wait for its widgets (its frame drawn: up to 60 s on a loaded machine); then the same wait in
    # both runs
    host.iced_widget('return_to_game', 'the iced pause menu drawn', timeout=60)
    time.sleep(5)
    fixture_driver.pointer(host, PAUSE, *fixture_driver.PARK)   # off the menu, at one place in both runs
    # Wait for frames drawn after the pointer moved in the halted game.
    wait_iced_drawn(host, 'PauseMenu', 'the iced pause menu drawn after the pointer moved')
    host.capture('pause-menu-mp', view=pause_view)
    fixture_game.press(host, {}, PAUSE, 'return_to_game', (GAME,), 'the pause menu closed')


@contextmanager
def lobby_info_fixture():
    """Simulate an unavailable server until Retry. Only anonymous server info is supported."""
    available = threading.Event()
    answered = threading.Event()

    class Info(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path != '/v1/info':
                self.send_error(404)
                return
            if not available.is_set():
                # Drop the initial connection to exercise the normal offline screen.
                self.close_connection = True
                return
            body = json.dumps(dict(name='Test', apiVersion='1', minClientVersion='0.1.0')).encode()
            self.send_response(200)
            self.send_header('Content-Type', 'application/json')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            answered.set()

    with ThreadingHTTPServer(('127.0.0.1', 0), Info) as server:
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            yield f'http://127.0.0.1:{server.server_port}', available, answered
        finally:
            server.shutdown()
            worker.join()


def open_lobby(g, *, offline=False):
    """Open the lobby from the main menu."""
    g.wait(lambda s: s['form'] == MAIN, 'the main menu', 180)
    g.note('MAIN MENU reached')
    seq = fixture_game.click_widget(g, None, MAIN, 'multiplayer', 'the MultiPlayer click')
    g.wait(lambda s: s['command'] >= seq, 'the MultiPlayer click', 30)

    def shown_or_elsewhere(s):
        # the lobby opens over the main menu: another form means the click reached another button
        shown = s['lobby'] is not None and s['lobby']['shown'] == 1
        st = None if shown else g.state()
        if st is not None and st['form'] != MAIN:
            raise RuntimeError(f'[{g.label}] the MultiPlayer click opened form {st["form"]}, not the lobby '
                               f'(stack {st.get("stack")})')
        return shown
    g.wait_lobby(shown_or_elsewhere, 'the lobby shown', 120)
    g.note('LOBBY shown')
    if offline:
        g.iced_widget('lobby_login_retry', 'the disconnected lobby')
        fixture_game.wait_iced_synced(g, 'Init Failed drawn')
    time.sleep(2)
    g.capture('lobby-open')


def open_lan_screen(g, info=None):
    """Open Other Multiplayer, optionally exercising offline, login and registration views first."""
    open_lobby(g, offline=info is not None)
    if info is not None:
        available, answered = info
        available.set()
        try:
            g.iclick('lobby_login_retry', 'retry the local server')
            if not answered.wait(30):
                raise RuntimeError('the lobby did not retry GET /v1/info')
            g.wait_lobby(lambda s: s['lobby_subview'] == 'login', 'the Login screen', 60)
            g.iced_widget('lobby_login_username', 'the login form')
            fixture_game.wait_iced_synced(g, 'Login drawn')
            g.capture('internet-login')
            g.iclick('lobby_login_create', 'Create New User')
            g.wait_lobby(lambda s: s['lobby_subview'] == 'create_account', 'the registration screen', 60)
            g.iced_widget('lobby_create_user', 'the registration form')
            fixture_game.wait_iced_synced(g, 'Create Account drawn')
            g.capture('internet-create-account')
        finally:
            available.clear()
    g.iclick('lobby_tab_lan', 'Other Multiplayer', 90)
    g.wait_lobby(lambda s: s['lobby'] is not None and s['lobby']['lan'] == 1, 'the LAN screen', 60)
    g.iced_widget('lan_host', 'LAN browser')
    fixture_game.wait_iced_synced(g, 'LAN browser drawn')
    g.capture('lan-screen')


def set_lan_name(g, name):
    """The LAN name in the iced browser's name field (the lobby's name is saved as it changes)."""
    g.itype('lan_player_name', name, 'the LAN name')
    g.wait_lobby(lambda s: s['lobby'] is not None and s['lobby']['lan'] == 1, 'the LAN screen', 30)
    g.note(f'LOBBY LAN name set to {name!r}')


GAME_PASSWORD, WRONG_PASSWORD = 'pw1', 'bad'


# ---- the LAN page on the lobby protocol (the default): its own dialogs and staging room, read through `lannet`

def net_dialog(g, keys, what, timeout=30):
    """Waits for a dialog of the LAN page's (the Direct Connect form, a message, the saved-game list): the `lannet`
    dialog flag and its iced widgets."""
    g.wait_net(lambda s: s.get('dialog') == 1 and set(keys) <= iced_keys(g.raw()), what, timeout)


def net_dialog_closed(g, what, timeout=30):
    g.wait_net(lambda s: s.get('dialog') == 0, what, timeout)


def net_lobby_tabs(g):
    """From the LAN screen: the Direct Connect tab and its Add dialog (the LAN page's), Options with the lobby's
    name and port dialogs, Help; back to the LAN tab."""
    g.iclick('lan_tab_direct', 'Direct Connect tab')
    g.iced_widget('lan_dc_add', 'Direct Connect tab shown')
    g.capture('direct-connect')
    g.iclick('lan_dc_add', 'Add (Direct Connect)')
    net_dialog(g, LOBBY_VIEW_KEYS['direct_connect'], 'the Direct Connect dialog')
    time.sleep(1)
    g.capture('dialog-direct-connect', view=lobby_view)
    g.iclick('lobby_dc_cancel', 'Cancel (direct_connect)')
    net_dialog_closed(g, 'the Direct Connect dialog closed')

    g.iclick('lan_tab_options', 'Options tab')
    g.iced_widget('lan_opt_user_add', 'Options tab shown')
    g.capture('lobby-options')
    capture_lan_name_port(g)

    g.iclick('lan_tab_help', 'Help tab')
    g.iced_widget('lan_help_home', 'Help tab shown')
    fixture_game.wait_iced_synced(g, 'Help tab drawn')
    g.capture('lobby-help')

    g.iclick('lan_tab_lan', 'the LAN tab')
    g.iced_widget('lan_host', 'the LAN tab restored', 30)


def net_add_direct(g, name, address):
    """On the Direct Connect tab: Add `address` as `name` (the LAN page's dialog), listed as the tab's first row."""
    g.iclick('lan_tab_direct', 'Direct Connect tab')
    g.iclick('lan_dc_add', 'Add (Direct Connect)')
    net_dialog(g, LOBBY_VIEW_KEYS['direct_connect'], 'the Direct Connect dialog')
    g.itype('lobby_dc_name', name, 'the Direct Connect name')
    g.itype('lobby_dc_address', address, 'the Direct Connect address')
    g.iclick('lobby_dc_add', 'Add (the Direct Connect dialog)')
    st = g.wait_net(lambda s: s.get('dialog') == 0 and s.get('direct', 0) >= 1, 'the address in the Direct Connect list')
    g.iced_widget('lan_game_row_0', 'the Direct Connect row')
    g.note(f'LOBBY Direct Connect entries: {st.get("direct")}')


# Launch settings from the original two-player exercise. Only unit limit and variant
# are reported in the game's units instead of the staging list's zero-based index.
MP_SETTINGS = dict(map_size=1, resources=0, unit_limit=500, epoch_end=14, variant=2, wonders=3)
MP_ROWS = dict(map_size=6, resources=5, unit_limit=100, epoch_end=16, variant=2, wonders=7)


def wait_mp_settings(g):
    g.wait_net(lambda s: MP_SETTINGS.items() <= s.items(), f'the multiplayer settings {MP_SETTINGS}', 30)
    fixture_game.wait_iced_synced(g, 'the multiplayer settings drawn')


def mp_row(key, value):
    if key == 'unit_limit':
        return value // 50 - 1
    if key == 'variant':
        return value - 1
    return value


def mp_list(rect, height, count, current):
    """LobbyCombo puts the list below when it fits, else above or on the roomier side."""
    left, top, width, h = rect
    line = max(h, 12)
    below = height - top - h
    full = line * count + 2
    down = full <= below or (full > top and below >= top)
    visible = min(count, max(1, int(((below if down else top) - 2) // line)))
    first = min(current - visible // 2, count - visible) if current >= visible else 0
    y = top + h if down else max(0, top - visible * line - 2)
    return range(first, first + visible), (left + width // 2, y + 1 + line // 2, line)


def mp_row_center(rect, height, count, current, target):
    rows, (x, y, line) = mp_list(rect, height, count, current)
    if target not in rows:
        raise RuntimeError(f'staging row {target} outside visible rows {rows.start}..{rows.stop - 1}')
    return x, y + (target - rows.start) * line


def choose_mp_row(g, key, count, current, target):
    """Clicks entry `target` of the staging room's list `ws_<key>`, which has `count` and shows `current`."""
    widget = f'ws_{key}'
    g.iclick(widget, f'open {key}')
    fixture_game.wait_iced_synced(g, f'{key} list drawn')
    st = g.state()
    rect = next((w['rect'] for w in st['iced'].values() if w['key'] == widget), None)
    window = fixture_driver.window_state(g)['window']
    if not rect or not window:
        raise RuntimeError(f'cannot locate {widget} in the staging window')
    # The unit limit now runs to 5,000 in steps of 50. If the requested row is
    # outside the popup, choose its nearest visible edge and reopen around it.
    rows, _ = mp_list(rect, window[1], count, current)
    row = min(max(target, rows.start), rows.stop - 1)
    if abs(row - target) >= abs(current - target):
        raise RuntimeError(f'cannot reach {key} row {target} from row {current}')
    x, y = mp_row_center(rect, window[1], count, current, row)
    fixture_game.lclick(g, st['form'], x, y, f'select {key}: entry {row}')
    return row


def configure_mp_capture(g):
    """Choose the same match on any initial defaults, using the host's actual staging controls."""
    state = g.wait_net(lambda s: MP_SETTINGS.keys() <= s.keys(), 'the LAN launch settings', 30)
    for key, target in MP_SETTINGS.items():
        while state[key] != target:
            row = choose_mp_row(g, key, MP_ROWS[key], mp_row(key, state[key]), mp_row(key, target))
            state = g.wait_net(lambda s: key in s and mp_row(key, s[key]) == row, f'{key} row {row}', 30)
            fixture_game.wait_iced_synced(g, f'{key} drawn')
    wait_mp_settings(g)


def net_host_game(g, name, password=None, launch_holds=False):
    g.iclick('lan_host', 'Host Game')
    g.iced_widget('lan_create_name', 'the Create Game dialog')
    wait_iced_drawn(g, 'LanLobby', 'the Create Game dialog drawn')
    g.capture('create-dialog')
    g.itype('lan_create_name', name, 'the game name')
    if password:
        g.itype('lan_create_password', password, 'the game password')
    g.iclick('lan_create_confirm', 'Create Game')
    st = g.wait_net(lambda s: s['ingame'] == 1 and s['hosting'] == 1 and s['staging'] >= 1, 'the hosted game', 60)
    g.note(f'LOBBY hosting {name!r} (the pocket lobby): {st}')
    g.iced_widget('ws_launch', 'the iced game room')
    if launch_holds:
        configure_mp_capture(g)
    else:
        time.sleep(1)
    g.capture('staging-host')


NET_PASSWORD_KEYS = ('lobby_password_input', 'lobby_password_ok', 'lobby_password_cancel')


def net_password_prompt(g, what, direct):
    """Join the selected game until its password is asked for: the LAN list's own prompt (the row says the game has
    a password), or for a Direct Connect row (which cannot know) the LAN page's prompt after the game refused the
    join without one. -> (the password input's key, its OK's key)"""
    if not direct:
        iced_join_prompt(g, what)
        return 'lan_join_password', 'lan_join_confirm'
    select_joinable_game(g, what)
    g.iclick('lan_join', f'Join Game ({what})')
    net_dialog(g, NET_PASSWORD_KEYS, f'the password asked for ({what})', 60)
    return 'lobby_password_input', 'lobby_password_ok'


def net_join_password(g, direct=False):
    """The protected game's join: its password prompt captured, a wrong password (the lobby's refusal in a message
    box, captured and closed: still out of the game), then the right one."""
    field, ok = net_password_prompt(g, 'the join', direct)
    time.sleep(1)
    g.capture('lan-password', view=lobby_view)
    g.itype(field, WRONG_PASSWORD, 'a wrong password')
    g.iclick(ok, 'OK (wrong password)')
    net_dialog(g, LOBBY_VIEW_KEYS['message_box'], 'the wrong password message', 90)
    time.sleep(1)
    g.capture('dialog-error', view=lobby_view)
    g.iclick('lobby_error_back', 'OK (the message)')
    g.wait_net(lambda s: s.get('dialog') == 0 and s['ingame'] == 0, 'the join ended', 60)
    field, ok = net_password_prompt(g, 'the join again', direct)
    g.itype(field, GAME_PASSWORD, 'the password')
    g.iclick(ok, 'OK (the password)')


def net_join_game(g, timeout, password=False, direct=None, launch_holds=False):
    """Joins the host's game: the first game the LAN list shows (Refresh every 20 s), or with `direct` (a name and
    an address) the Direct Connect entry added for it."""
    if direct is not None:
        net_add_direct(g, *direct)
        g.capture('direct-list')
    else:
        end = time.monotonic() + timeout
        last_refresh = time.monotonic()
        while not any(w['key'] == 'lan_game_row_0' for w in g.state()['iced'].values()):
            g.check_alive()
            if time.monotonic() > end:
                raise RuntimeError(f'[{g.label}] no LAN game appeared in {timeout} s in the iced list')
            if time.monotonic() - last_refresh > 20:
                last_refresh = time.monotonic()
                g.iclick('lan_refresh', 'Refresh')
            time.sleep(1)
        g.capture('lan-list')
    if password:
        net_join_password(g, direct=direct is not None)
    else:
        select_joinable_game(g, 'the join')
        g.iclick('lan_join', 'Join Game')
    st = g.wait_net(lambda s: s['ingame'] == 1 and s['hosting'] == 0 and s['staging'] >= 2, 'the joined game', 90)
    g.note(f'LOBBY joined the game: {st}')
    g.iced_widget('ws_ready', 'the iced game room')
    if launch_holds:
        wait_mp_settings(g)
    else:
        time.sleep(1)
    g.capture('staging-joiner')


def net_refused_join(g, timeout):
    """The join of a game whose mods this end does not have: a message, and still out of the game."""
    end = time.monotonic() + timeout
    while not any(w['key'] == 'lan_game_row_0' for w in g.state()['iced'].values()):
        g.check_alive()
        if time.monotonic() > end:
            raise RuntimeError(f'[{g.label}] no LAN game appeared in {timeout} s in the iced list')
        time.sleep(1)
    select_joinable_game(g, 'the join')
    g.iclick('lan_join', 'Join Game')
    net_dialog(g, LOBBY_VIEW_KEYS['message_box'], 'the refusal of other mods', 90)
    time.sleep(1)
    g.capture('mods-refused', view=lobby_view)
    g.iclick('lobby_error_back', 'OK (the message)')
    g.wait_net(lambda s: s.get('dialog') == 0 and s['ingame'] == 0, 'the join ended', 60)


def ask_leaving(g, button):
    """Leave Game (the host's Dissolve Game) or Logout pressed in a game's room: it asks whether to leave the game."""
    g.iclick(button, f'{button} in the game room')
    g.wait_lobby(lambda s: lobby_dialog(g.raw()) == 'yes_no', 'the question whether to leave the game', 30)
    g.iced_widget('lobby_confirm_cancel', 'the question')


def stay_in_room(g, button, name=None, escape=False):
    """The question answered with Cancel, or with the Escape key. `name`: a picture's."""
    ask_leaving(g, button)
    if name:
        time.sleep(1)
        g.capture(name)
    if escape:
        fixture_driver.press_key(g, 'Escape')
    else:
        g.iclick('lobby_confirm_cancel', 'Cancel')
    g.wait_lobby(lambda s: lobby_dialog(g.raw()) is None, 'the question answered', 30)


def leave_room(a, host, joiner, summary):
    """--leave-room: Leave Game and Dissolve Game ask first. No stays, yes leaves (and the player can join again), and
    the question goes with the room when the host ends the game or kicks the player."""
    stay_in_room(joiner, 'ws_leave', 'leave-question', escape=True)
    stay_in_room(joiner, 'ws_leave')
    time.sleep(2)
    host.wait_net(lambda s: s['staging'] == 2, 'the joiner still in the game', 5)
    ask_leaving(joiner, 'ws_leave')
    joiner.iclick('lobby_confirm_ok', 'OK (leave the game)')
    joiner.wait_net(lambda s: s['ingame'] == 0, 'out of the game', 30)
    host.wait_net(lambda s: s['ingame'] == 1 and s['staging'] == 1, 'the joiner gone', 30)

    net_join_game(joiner, a.discovery_timeout)
    host.wait_net(lambda s: s['staging'] == 2, 'the joiner again', 30)
    stay_in_room(host, 'ws_leave', 'dissolve-question', escape=True)
    stay_in_room(host, 'ws_leave')
    time.sleep(2)
    joiner.wait_net(lambda s: s['ingame'] == 1 and s['staging'] == 2, 'the game still there', 5)
    ask_leaving(joiner, 'ws_leave')
    ask_leaving(host, 'ws_leave')
    host.iclick('lobby_confirm_ok', 'OK (dissolve the game)')
    host.wait_net(lambda s: s['ingame'] == 0 and s['hosting'] == 0, 'the game dissolved', 30)
    joiner.wait_net(lambda s: s['ingame'] == 0, 'the game gone', 30)
    joiner.wait_lobby(lambda s: lobby_dialog(joiner.raw()) != 'yes_no', 'the question gone with the game', 30)
    after = summary['after_dissolve'] = lobby_dialog(joiner.raw())
    joiner.capture('dissolved')
    if after == 'message_box':
        joiner.iclick('lobby_error_back', 'OK')
        joiner.wait_lobby(lambda s: lobby_dialog(joiner.raw()) is None, 'the message closed', 30)

    # (a LAN game does not take a kicked player back, so this comes last)
    net_host_game(host, a.game_name + 'b')
    net_join_game(joiner, a.discovery_timeout)
    ask_leaving(joiner, 'ws_leave')
    host.iclick('ws_slot_kick_1', 'Kick the joiner')
    joiner.wait_net(lambda s: s['ingame'] == 0, 'kicked', 30)
    joiner.wait_lobby(lambda s: lobby_dialog(joiner.raw()) == 'message_box', 'the kick\'s message, not the question', 30)
    joiner.iclick('lobby_error_back', 'OK')
    joiner.wait_lobby(lambda s: lobby_dialog(joiner.raw()) is None, 'no question left', 30)
    host.note(f'LEAVE ROOM asked and answered; the joiner\'s dialog after the end: {after}')


def net_staging_tabs(g, host):
    """The page's other tabs over the game's room: the game goes on behind them, and the Game tab leads back."""
    def same_game(st):
        return st['ingame'] == 1 and st['hosting'] == int(host) and st['staging'] >= 2

    for key, shown, what in (('ws_options', 'lan_opt_user_add', 'Options'), ('ws_help', 'lan_help_home', 'Help'),
                             ('ws_direct', 'lan_dc_add', 'Direct Connect'), ('ws_lan', 'lan_host', 'LAN')):
        g.iclick(key, f'{what} from the game room')
        g.iced_widget(shown, f'{what} shown over the game')
        g.wait_net(same_game, f'still in the game behind {what}', 30)
        g.iclick('lan_tab_game', 'back to the Game tab')
        g.iced_widget('ws_launch' if host else 'ws_ready', 'the same game room')
        g.wait_net(same_game, 'still in the game', 30)
    stay_in_room(g, 'ws_logout', 'lan-room-logout')
    stay_in_room(g, 'ws_leave')
    g.iced_widget('ws_launch' if host else 'ws_ready', 'the same game room')
    g.wait_net(same_game, 'still in the game', 30)
    g.note('LOBBY the tabs over the game room')


def net_staging_chat(host, joiner):
    """A line typed in the staging room's chat reaches the other end, both ways."""
    for g, other, text in ((host, joiner, 'hello from the host'), (joiner, host, 'hello from the joiner')):
        before = (parse_lannet(g.raw()) or {}).get('chat', 0), (parse_lannet(other.raw()) or {}).get('chat', 0)
        g.itype('ws_chat_input', text, 'a staging chat line')
        g.iclick('ws_chat_send', 'Send (staging chat)')
        g.wait_net(lambda s: s['chat'] > before[0], 'the line in the own chat', 30)
        other.wait_net(lambda s: s['chat'] > before[1], 'the line at the other end', 30)
    host.note('STAGING CHAT PASS a line each way through the pocket lobby')


def net_return_via_summary(g):
    """The joiner quits through the summary: back on the LAN page, out of the game (it left the game on the host's
    pocket lobby: its LAN session ended). The host plays on (its lobby is not polled in the game)."""
    fg = fixture_game
    fg.press(g, None, GAME, 'hud_options', (PAUSE,), 'pause menu to leave the LAN match')
    fg.press(g, None, PAUSE, 'exit_game', (fg.MESSAGE_BOX,), 'confirm exit')
    st = fg.press(g, None, fg.MESSAGE_BOX, 'ok', (fg.POST_GAME,), 'LAN post-game summary', 120)
    if GAME in st['stack'] or LEGACY_GAME_FORM in st['stack']:
        raise RuntimeError(f'[{g.label}] unexpected game form under the summary: {st["stack"]}')
    wait_iced_drawn(g, 'PostGame', 'the post-game summary drawn')
    g.iced_widget('exit', 'the summary Exit button')
    if g.capture('lan-summary') is None:
        raise RuntimeError(f'[{g.label}] missing post-game summary frame')
    seq = fg.click_widget(g, None, fg.POST_GAME, 'exit', 'return to LAN lobby')
    g.wait(lambda s: s['command'] >= seq and fg.POST_GAME not in s['stack'] and GAME not in s['stack'],
           'summary and game form closed', 120)
    g.wait_lobby(lambda s: s['open'] and s['lobby'] is not None and s['lobby']['shown'] == 1 and
                 s['lobby_subview'] == 'lan', 'LAN lobby resumed', 120)
    g.wait_net(lambda s: s['page'] == 1 and s['ingame'] == 0, 'out of the LAN game on the LAN page', 60)
    wait_iced_drawn(g, 'LanLobby', 'the resumed LAN lobby drawn')
    g.iced_widget('lan_tab_lan', 'the LAN tab after the game')
    if g.capture('lan-return') is None:
        raise RuntimeError(f'[{g.label}] missing resumed lobby frame')


def iced_lan(raw):
    """The iced LAN lobby's selection line ("iced_lan selected <0|1> joinable <0|1>", while it is the top screen) ->
    (selected, joinable), None without it."""
    for line in raw.splitlines():
        p = line.split()
        if p[:2] == ['iced_lan', 'selected'] and len(p) >= 5 and p[3] == 'joinable':
            return int(p[2]), int(p[4])
    return None


def select_joinable_game(g, what, timeout=90):
    """The first iced LAN game selected, then waited for until the lobby lists it as joinable (its details still
    arriving on a loaded machine): Join is enabled before it is clicked, so one click starts the join. The row is
    clicked again only when the screen says no game is selected (the selection is dropped when the game leaves the
    list)."""
    end = time.monotonic() + timeout
    while True:
        g.check_alive()
        st = iced_lan(g.raw())
        if st == (1, 1):
            g.note(f'ICED {what}: the selected game is joinable')
            return
        if time.monotonic() > end:
            raise RuntimeError(f'[{g.label}] {what}: the iced LAN game is not selected and joinable in {timeout} s '
                               f'(iced_lan {st})')
        if st is not None and st[0] == 0:
            g.iclick('lan_game_row_0', f'the first LAN game ({what})')
            settle = time.monotonic() + 10
            while (iced_lan(g.raw()) or (0, 0))[0] == 0 and time.monotonic() < settle:
                g.check_alive()
                time.sleep(0.1)
        else:
            time.sleep(0.2)


def iced_join_prompt(g, what, timeout=90):
    """The first iced LAN game selected and, once joinable, joined until its password prompt shows."""
    select_joinable_game(g, what, timeout)
    g.iclick('lan_join', f'Join Game ({what})')
    g.iced_widget('lan_join_password', f'the password prompt ({what})', timeout=30)


def save_game(g, path):
    """The pause menu's Save Game: the name of `path` typed, Save. Every player's game writes the save into its own
    Saved Games. -> the size of `path`."""
    fg = fixture_game
    fixture_driver.dismiss(g, g.state())
    fg.press(g, None, fg.GAME, 'hud_options', (fg.PAUSE,), 'the pause menu')
    fg.press(g, None, fg.PAUSE, 'save_game', (fg.SAVE_GAME,), 'Save Game')
    g.itype('save_name', path.stem, 'the save\'s name')
    g.iclick('save', 'Save')
    # back in the game once written; a message the game shows meanwhile is answered with its OK
    end, size = time.monotonic() + 60, -1
    while True:
        g.check_alive()
        st = g.state()
        raw = g.raw()
        if 'ok' in iced_keys(raw):
            text = [line[len('modal_dialog text '):] for line in raw.splitlines()
                    if line.startswith('modal_dialog text ')]
            g.iclick('ok', f'the save\'s message {text}')
        elif st['form'] in (fg.GAME, fg.PAUSE) and path.is_file():
            if path.stat().st_size == size and size > 0:
                break
            size = path.stat().st_size
        if time.monotonic() > end:
            raise RuntimeError(f'no {path} after the save (form {st["form"]})')
        time.sleep(1)
    fixture_driver.dismiss(g, g.state())
    return size


def choose_saved_game(host, path):
    """The staging room's Game Type: Saved Game, which lists the stage's saved games (sorted as here), the row of
    `path`, Load. -> the rows."""
    rows = sorted((p.name for p in path.parent.iterdir() if p.suffix.lower() == '.ees'), key=str.lower)
    host.ichoose('ws_game_mode', 1, 'Game Type: Saved Game')
    host.iclick(f'lobby_file_row_{rows.index(path.name)}', f'the saved game {path.stem}')
    host.iclick('lobby_file_load', 'Load')
    return rows


def choose_scenario(host, path):
    """The staging room's Game Type: Scenario, which lists the stage's scenarios as Saved Game lists the saves."""
    rows = sorted((p.name for p in path.parent.iterdir() if p.suffix.lower() == '.scn'), key=str.lower)
    host.ichoose('ws_game_mode', 2, 'Game Type: Scenario')
    host.iclick(f'lobby_file_row_{rows.index(path.name)}', f'the scenario {path.stem}')
    host.iclick('lobby_file_load', 'Load')


def add_computer(a, host, summary):
    """--computer: the host picks an entry of the third slot's menu (open, each computer at each difficulty, closed)."""
    entry, _, summary['computer'] = a.computer.partition('=')
    host.iclick('ws_slot_kind_2', 'the menu of the third slot')
    host.capture('computer-menu')
    host.iclick('ws_slot_kind_2', 'the menu of the third slot closed')
    host.ichoose('ws_slot_kind_2', int(entry), 'a computer player in the third slot')
    host.capture('computer')


def check_computer(out, summary, stages):
    """The computer player of --computer played on both machines, and they did not part."""
    engines = [p.get('engine') for path in sorted(out.rglob('game-*.log')) for p in
               fixture_driver.game_log_of(path)['players'].values() if p.get('kind') == 'computer']
    summary['engines'] = engines
    if not engines or any(e != summary['computer'] for e in engines):
        raise RuntimeError(f'the computer players are {engines}, not {summary["computer"]}')
    dumps = [str(p) for stage in stages for p in pathlib.Path(stage).rglob('OOS *.log')]
    if dumps:
        raise RuntimeError(f'the machines did not agree: {dumps}')


def ready_and_launch(a, host, joiner, launches):
    """The joiner ready, the game started (this process' launch number `launches`) and loading at both ends."""
    before = host.wait_net(lambda s: s['staging'] >= 2, 'both in the room', 60)['ready']
    joiner.iclick('ws_ready', 'Ready')
    host.wait_net(lambda s: s['ready'] > before, 'the joiner ready', 30)
    host.iclick('ws_launch', 'Start Game')
    wait_launched((host, joiner), launches)


def wait_launched(ends, launches):
    for g in ends:
        g.wait_net(lambda s: s['launched'] >= launches, 'the launch handed to the game', 60)
    for g in ends:
        st = g.wait(lambda s: s['form'] in (SPLASH, GAME), 'loading or running the LAN game', 180)
        if LEGACY_GAME_FORM in st['stack']:
            raise RuntimeError(f'[{g.label}] obsolete lobby return form during launch: {st["stack"]}')
        g.note(f'GAME launch; forms {st["stack"]}')


LAUNCH_WAIT = 90        # lobby_launch::CONNECT_WAIT: how long a host waits for its players
GIVEN_UP = 'the launch is given up'


def launch_goes_on(g):
    """What a launch that was left must never say."""
    log = g.game_output()
    return [v for v in log.splitlines() if 'everyone is connected' in v or 'the launch failed' in v]


def wait_log(g, text, what, timeout=30, alive=True):
    end = time.monotonic() + timeout
    while text not in g.game_output():
        if alive:
            g.check_alive()
        if time.monotonic() > end:
            raise RuntimeError(f'[{g.label}] timeout waiting for {what}: no {text!r} in the log')
        time.sleep(0.25)
    g.note(f'LOG {what}')


def close_window(g):
    """The window manager's request to close the game's window, as its close button makes it (X11)."""
    import ctypes as ct
    x = ct.CDLL('libX11.so.6')
    ptr, win = ct.c_void_p, ct.c_ulong
    x.XOpenDisplay.restype, x.XOpenDisplay.argtypes = ptr, [ct.c_char_p]
    x.XInternAtom.restype, x.XInternAtom.argtypes = win, [ptr, ct.c_char_p, ct.c_int]
    x.XGetInputFocus.argtypes = [ptr, ptr, ptr]
    x.XSendEvent.argtypes = [ptr, win, ct.c_int, ct.c_long, ptr]
    x.XSync.argtypes, x.XCloseDisplay.argtypes = [ptr, ct.c_int], [ptr]

    class ClientMessage(ct.Structure):
        _fields_ = [('type', ct.c_int), ('serial', ct.c_ulong), ('send_event', ct.c_int), ('display', ptr),
                    ('window', win), ('message_type', win), ('format', ct.c_int), ('data', ct.c_long * 5)]

    dpy = x.XOpenDisplay(None)
    if not dpy:
        raise RuntimeError('no X11 display: the window cannot be closed')
    try:
        window = fixture_driver.xvfb_window(x, dpy, g.proc.pid)
        event = (ct.c_char * 192)()   # an XEvent
        message = ClientMessage.from_buffer(event)
        message.type, message.window, message.format = 33, window, 32
        message.message_type = x.XInternAtom(dpy, b'WM_PROTOCOLS', 0)
        message.data[0] = x.XInternAtom(dpy, b'WM_DELETE_WINDOW', 0)
        if not x.XSendEvent(dpy, window, 0, 0, ct.byref(event)):
            raise RuntimeError('the close request was not sent')
        x.XSync(dpy, 0)
    finally:
        x.XCloseDisplay(dpy)
    g.note('WINDOW close requested')


GONE_WAIT = 2.0         # a program whose window is closed in a network game is gone within this time


class Closed:
    """A game whose window is closed now, watched until its program has ended."""
    def __init__(self, g):
        self.g, self.seconds = g, None
        close_window(g)
        self.began = time.monotonic()
        self.watch = threading.Thread(target=self._wait, daemon=True)
        self.watch.start()

    def _wait(self):
        while self.g.proc.poll() is None:
            time.sleep(0.02)
        self.seconds = round(time.monotonic() - self.began, 2)

    def check(self, summary):
        """The program ended by itself, in time and without a fault."""
        self.watch.join(30)
        code = self.g.proc.poll()
        summary['closed'] = dict(end=self.g.label, seconds=self.seconds, exit_code=code)
        self.g.note(f'GONE {self.seconds} s after its window was closed, exit code {code}')
        if code != 0 or self.seconds > GONE_WAIT:
            raise RuntimeError(f'the {self.g.label} ended {self.seconds} s after its window was closed, code {code}')


LOST_WAIT = 80          # less than LAUNCH_WAIT: the host must not wait for a lost player until it gives the launch up
LOST_IN_PLAY_WAIT = 200 # the running game may stand still this long after a player is lost


def ticks_since(rows, second):
    """The ticks run after `second`, from the (second, tick) at which the tick count was seen to change."""
    return rows[-1][1] - next((tick for at, tick in reversed(rows) if at <= second), rows[0][1])


def lost_in_play(a, ends, player, lose):
    """Loses the `player` (its number in the game) by `lose()` and watches the others' ticks: their game may stand still
    for up to LOST_IN_PLAY_WAIT, then it must run for a.play_seconds with no pause over 5 s, and the lost player must be
    an observer in it, which is what a player removed from a running game becomes (the lobby's seats don't change then).
    -> for each end the seconds after the loss at which its longest standstill began and ended, the PTs after it, and those
    of the last a.play_seconds."""
    def removed(g):
        return bool(next(p for p in g.state()['telemetry']['players'] if p['index'] == player)['observer'])

    if a.lost_client != 'resigns':      # (one who resigned watches already)
        for g in ends:
            if removed(g):
                raise RuntimeError(f'player {player} is no player at the {g.label} before it is lost')
    lose()
    start = time.monotonic()
    gone = {}
    moved = {g.label: [(0.0, g.state()['telemetry']['ticks'])] for g in ends}
    while True:
        time.sleep(0.25)
        now = time.monotonic() - start
        for g in ends:
            g.check_alive()
            ticks = g.state()['telemetry']['ticks']
            if ticks != moved[g.label][-1][1]:
                moved[g.label].append((now, ticks))
            if g.label not in gone and removed(g):
                gone[g.label] = round(now, 1)
        # the last pause of over 5 s, the one that still lasts included
        resumed = 0.0
        for rows in moved.values():
            times = [t for t, _ in rows] + [now]
            resumed = max([resumed] + [b for a, b in zip(times, times[1:]) if b - a > 5])
        if now - resumed >= a.play_seconds:
            break
        if resumed > LOST_IN_PLAY_WAIT:
            raise RuntimeError(f'the game stood still {resumed:.0f} s after the player was lost')
    out = {}
    for g in ends:
        rows = moved[g.label]
        (began, at), (ended, _) = max(zip(rows, rows[1:]), key=lambda pair: pair[1][0] - pair[0][0])
        out[g.label] = dict(began=round(began, 1), ended=round(ended, 1), seconds=round(ended - began, 1), at_pt=at,
                            pts_after=rows[-1][1] - at, pts_last=ticks_since(rows, now - a.play_seconds),
                            removed=gone.get(g.label))
        g.note(f'STALL after the loss {out[g.label]}')
        if out[g.label]['pts_last'] < 10 * a.play_seconds:
            raise RuntimeError(f'the game of the {g.label} did not go on: {out[g.label]}')
        if g.label not in gone:
            raise RuntimeError(f'the {g.label} still has the lost player {player} in the game')
    return out


TOLD_WAIT = 20          # a player removed as out of sync must read of it within this time
SILENCE = 95            # without that message it took the host for lost after 80 s, and made a game of its own


def removed_player_stays_out(joiner, began, summary):
    """The player removed as out of sync, told of it: past the time of a lost host it still has its message and is no
    host, and OK takes it out of the game."""
    fg = fixture_game
    while time.monotonic() - began < SILENCE:
        time.sleep(0.5)
        joiner.check_alive()
        form, seats = joiner.state()['form'], parse_seats(joiner.raw())
        if form != fg.MESSAGE_BOX or seats and seats['server']:
            raise RuntimeError(f'{time.monotonic() - began:.0f} s after it was removed the joiner has the form {form} '
                               f'and the seats {seats}')
    fg.click_widget(joiner, None, fg.MESSAGE_BOX, 'ok', 'read that it is out of sync')
    st = joiner.wait(lambda s: s['form'] not in (fg.MESSAGE_BOX, GAME), 'out of the game', 60)
    joiner.note(f'OUT of the game, at the form {st["form"]}')
    summary['removed_player'] = st['form']


def lost_client(a, host, joiner, third, late, summary):
    """The joiner and the third player connect, then the joiner answers nothing more or leaves, while the host still
    waits for the late one. Record what the host and the third player see of its seat. With a.lost_in_play the joiner is
    lost from the running game."""
    started, seen = time.monotonic(), summary.setdefault('seats', [])

    def look():
        for g in (host, third):
            g.check_alive()
            now = parse_seats(g.raw())
            before = next((row['view'] for row in reversed(seen) if row['end'] == g.label), None)
            if now != before:
                seen.append(dict(second=round(time.monotonic() - started, 1), end=g.label, view=now))
                g.note(f'SEATS {seen[-1]["second"]} s: {now}')

    def seat(g, name):
        return next((s for s in (parse_seats(g.raw()) or {}).get('seats', []) if s[2] == name), (0, 0, name))

    def wait_seat(what, pred, timeout):
        end = time.monotonic() + timeout
        while not pred():
            look()
            if time.monotonic() > end:
                raise RuntimeError(f'{what}: not in {timeout} s')
            time.sleep(0.25)
        look()

    def lose_joiner(when):
        if a.lost_client == 'silent':
            os.kill(joiner.proc.pid, signal.SIGSTOP)
            joiner.note(f'STOPPED {when}')
        elif a.lost_client in ('exits', 'resigns'):
            fixture_game.click_widget(joiner, None, fixture_game.MESSAGE_BOX, 'ok', f'leaves {when}')
        elif a.lost_client == 'desync':
            wound_joiner(joiner)
            joiner.wait(lambda s: s['form'] == fixture_game.MESSAGE_BOX, 'the message that it is out of sync', TOLD_WAIT)
            joiner.capture('told')
        else:
            closed.append(Closed(joiner))
            joiner.note(f'CLOSED {when}')

    human, ends, closed = 1, (host, third, late), []
    if a.lost_in_play:
        host.iclick('ws_launch', 'Start Game')
        wait_launched((host, joiner, third, late), 1)
        for g in (host, joiner, third, late):
            fixture_driver.wait_running(g, players=5, timeout=240)
        time.sleep(15)
        player = joiner.state()['telemetry']['local']
        if a.lost_client in ('exits', 'resigns'):
            fg = fixture_game
            if a.lost_client == 'resigns':
                fg.press(joiner, None, GAME, 'hud_options', (PAUSE,), 'the pause menu to resign')
                fg.press(joiner, None, PAUSE, 'resign', (fg.MESSAGE_BOX,), 'the question of Resign')
                fg.press(joiner, None, fg.MESSAGE_BOX, 'ok', (GAME,), 'resigned')
                time.sleep(5)       # the resignation is a message: it takes effect some ticks later
            fg.press(joiner, None, GAME, 'hud_options', (PAUSE,), 'the pause menu to leave')
            fg.press(joiner, None, PAUSE, 'exit_game', (fg.MESSAGE_BOX,), 'the question of Exit game')
        began = time.monotonic()
        try:
            summary['stalls'] = lost_in_play(a, ends, player, lambda: lose_joiner('in the running game'))
            summary['final'] = {g.label: g.state()['telemetry'] for g in ends}
            host.capture('player-lost')
            if a.lost_client == 'desync':
                removed_player_stays_out(joiner, began, summary)
            for one in closed:
                one.check(summary)
            if a.lost_client in ('exits', 'resigns'):
                joiner.wait(lambda s: fixture_game.POST_GAME in s['stack'], 'the summary of the player who left', 30)
        finally:
            if joiner.alive():
                os.kill(joiner.proc.pid, signal.SIGCONT)
        return
    os.kill(late.proc.pid, signal.SIGSTOP)
    late.note('STOPPED before the launch')
    try:
        host.iclick('ws_launch', 'Start Game')
        for name in ('lanjoiner', 'lanthird'):
            wait_seat(f'{name} connected', lambda name=name: seat(third, name)[:2] == (human, 1), 60)
        lose_joiner('after its connection')
        started = time.monotonic()
        for g in (host, third):
            wait_seat(f'the {g.label} without the lost player', lambda g=g: seat(g, 'lanjoiner')[0] != human, LOST_WAIT)
        os.kill(late.proc.pid, signal.SIGCONT)
        late.note('CONTINUED')
        wait_launched(ends, 1)
        for g in ends:
            fixture_driver.wait_running(g, timeout=240)
        look()
        time.sleep(a.play_seconds)
        summary['final'] = {g.label: g.state()['telemetry'] for g in ends}
    finally:
        for g in (joiner, late):
            if g.alive():
                os.kill(g.proc.pid, signal.SIGCONT)


LOST_HOST_WAIT = 240    # the others may take this long to find a new host: 80 s of silence, 7 s, 20 s for the players


def check_survivors(a, ends, survivors, view, summary):
    """Once the new host has made a survivor an observer, waiting longer cannot restore their seat."""
    if view['role'] != 'host':
        return
    lost = sorted(survivors.intersection(view['observers']))
    if not lost:
        return
    summary['dropped_survivors'] = lost
    if a.checksums:
        # A partial final turn can look like a timeout. Report the first mismatch while both logs are available.
        check_checksums(a, ends, summary, None)
    raise RuntimeError(f'the new host made surviving players {lost} observers')


def lost_host(a, host, joiner, third, summary):
    """The host leaves the running game, with or without warning. One of the other two must
    become the host and the other its client, in a game that both play on: an order of the new client must run at both.
    summary.json has what each saw, second by second (`seen`), whatever the outcome."""
    fg, ends = fixture_game, (joiner, third)
    host.iclick('ws_launch', 'Start Game')
    wait_launched((host, *ends), 1)
    live = {g.label: fixture_driver.wait_running(g, players=4 + a.ai_players, timeout=240)
            for g in (host, *ends)}
    survivors = {live[g.label]['local'] for g in ends}
    if a.dialogue == 'migration':
        for g in (host, *ends):
            g.wait(lambda s: s['telemetry'].get('cinematic') == 1 and s['telemetry']['game_ms'] >= 8000,
                   'the cinematic waiting for speech', 90)
    else:
        time.sleep(15)
    if a.lost_host == 'exits':
        fg.press(host, None, GAME, 'hud_options', (PAUSE,), 'the pause menu to leave')
        fg.press(host, None, PAUSE, 'exit_game', (fg.MESSAGE_BOX,), 'the question of Exit game')
        fg.click_widget(host, None, fg.MESSAGE_BOX, 'ok', 'leaves the running game')
    elif a.lost_host == 'crash':
        # Kill only this fixture's own host. It cannot send a goodbye
        # or finish a part-way broadcast to the other two processes.
        host.check_alive()
        host.proc.kill()
        code = host.proc.wait(10)
        if code != -signal.SIGKILL:
            raise RuntimeError(f'the host exited unexpectedly with code {code}')
        summary['killed_host'] = host.proc.pid
        host.note('KILLED in the running game')
    else:
        closed = Closed(host)
        host.note('CLOSED in the running game')
    start = time.monotonic()
    seen = summary['seen'] = {g.label: [] for g in ends}
    moved = {g.label: [(0.0, g.state()['telemetry'].get('ticks'))] for g in ends}

    def look():
        now = time.monotonic() - start
        for g in ends:
            g.check_alive()
            state, seats = g.state(), parse_seats(g.raw())
            tel = state['telemetry']
            view = dict(form=state['form'], role=seats and ('host' if seats['server'] else 'client'),
                        session=seats and seats['state'], multiplayer=tel.get('multiplayer'),
                        cinematic=tel.get('cinematic'),
                        observers=[p['index'] for p in tel.get('players', []) if p['observer']])
            rows = seen[g.label]
            if not rows or rows[-1]['view'] != view:
                rows.append(dict(second=round(now, 1), pt=tel.get('ticks'), view=view))
                g.note(f'HOST LOST {now:.1f} s PT {tel.get("ticks")}: {view}')
            if tel.get('ticks') != moved[g.label][-1][1]:
                moved[g.label].append((now, tel.get('ticks')))
            check_survivors(a, ends, survivors, view, summary)
        return now

    try:
        while True:
            time.sleep(0.25)
            now = look()
            resumed = 0.0       # the end of the last pause of over 5 s, the one that still lasts included
            for rows in moved.values():
                times = [t for t, _ in rows] + [now]
                resumed = max([resumed] + [b for a, b in zip(times, times[1:]) if b - a > 5])
            roles = sorted(str(seen[g.label][-1]['view']['role']) for g in ends)
            if now - resumed >= a.play_seconds and roles == ['client', 'host']:
                break
            if resumed > LOST_HOST_WAIT or now > LOST_HOST_WAIT + a.play_seconds:
                raise RuntimeError(f'no game with a new host {now:.0f} s after the host was lost: {roles}, the last '
                                   f'pause ended at {resumed:.0f} s')
    finally:
        summary['stalls'] = {}
        for g in ends:
            rows = moved[g.label]
            rows = rows + [(time.monotonic() - start, rows[-1][1])]
            (began, at), (ended, _) = max(zip(rows, rows[1:]), key=lambda pair: pair[1][0] - pair[0][0])
            summary['stalls'][g.label] = dict(began=round(began, 1), ended=round(ended, 1),
                                              seconds=round(ended - began, 1), at_pt=at, pts_after=rows[-1][1] - at)
            g.note(f'STALL after the host was lost {summary["stalls"][g.label]}')
        for g in ends:
            if g.alive():
                g.capture('host-lost')
    if a.lost_host == 'leaves':
        closed.check(summary)
    client = next(g for g in ends if seen[g.label][-1]['view']['role'] == 'client')
    if a.dialogue == 'migration':
        new_host = next(g for g in ends if g is not client)
        summary['new_host'] = new_host.label
        for g in ends:
            tel = g.state()['telemetry']
            if tel.get('cinematic') != 0 or tel['game_ms'] >= lan_dialogue.SECOND_SCENE * 1000:
                raise RuntimeError(f'[{g.label}] missed the end of the first cinematic on host departure')
            if not any(p['index'] == 1 and p['observer'] for p in tel['players']):
                raise RuntimeError(f'[{g.label}] the former host is still playing')
            g.note(f'CINEMATIC ended on departure by {tel["game_ms"]} ms')
        skip_cinematic(new_host, client, summary, a.skip_cinematic)
        # The skip key focused the other window. Give the client its
        # mouse back and let the three-second letterbox transition end.
        fixture_driver.focus_game(client, take=True)
        until = client.state()['telemetry']['game_ms'] + 3000
        client.wait(lambda s: s['telemetry']['game_ms'] >= until, 'controls after the cinematic', 30)
        # Peers can still have the map centre in view. Look at the camp
        # where the trigger placed the reinforcements, then give the order.
        x, y = lan_dialogue.CAMP
        fixture_cmd(client, f'camera {GAME} {round(x * 100)} {round(y * 100)}', 'camera-moved', 'the camp')
        client.capture('client-camp')
    joiner_orders(client, summary)
    time.sleep(5)       # the order runs at both ends
    summary['final'] = {g.label: g.state()['telemetry'] for g in ends}
    if a.checksums:
        check_checksums(a, ends, summary, None)


def cinematic_key(g, key):
    """Send a real key through the window queue, including when an OK notice covers the HUD."""
    fixture_driver.focus_game(g, take=True)
    form = g.state()['form']
    if form != GAME and fixture_game.modal_dialog_view(g.raw()) != 'modal_dialog:message':
        raise RuntimeError(f'cinematic: expected the HUD or an OK notice, got form {form}')
    g.note(f'CINEMATIC {key} on form {form}')
    fixture_driver.hold_key(g, form, key, 150)


def skip_cinematic(host, joiner, summary, key):
    """In a scenario with a long opening cinematic, only the host can skip it for everyone."""
    def cinematic(g):
        return g.state()['telemetry'].get('cinematic') == 1

    summary['cinematic_key'] = key
    for g in (host, joiner):
        g.wait(lambda s: s['telemetry'].get('cinematic') == 1, 'the cinematic', 60)
    time.sleep(3)
    host.capture('cinematic')
    cinematic_key(joiner, key)
    end = time.monotonic() + 8
    while time.monotonic() < end:
        if not (cinematic(host) and cinematic(joiner)):
            raise RuntimeError(f"the joiner's {key} ended the cinematic")
        time.sleep(0.2)
    joiner.note(f"CINEMATIC goes on after the joiner's {key}")
    began = time.monotonic()
    cinematic_key(host, key)
    seconds = summary['cinematic_skipped'] = {}
    while len(seconds) < 2:
        for g in (host, joiner):
            if g.label not in seconds and not cinematic(g):
                seconds[g.label] = round(time.monotonic() - began, 1)
        if time.monotonic() - began > 20:
            raise RuntimeError(f"20 s after the host's {key} the cinematic ended only at {list(seconds)}")
        time.sleep(0.1)
    host.note(f'CINEMATIC skipped by the host, gone after {seconds} s')
    host.capture('cinematic-skipped')


def closed_alone(a, host, joiner, summary):
    """--close-window: one of two players closes its window, in the room or in play. `silent`: the other one is stopped
    and answers nothing. The closed program must be gone in time; in the room the other one must see it go."""
    where, who, *silent = a.close_window.split('-')
    one, other = (host, joiner) if who == 'host' else (joiner, host)
    if where == 'play':
        host.iclick('ws_launch', 'Start Game')
        wait_launched((host, joiner), 1)
        for g in (host, joiner):
            fixture_driver.wait_running(g, timeout=240)
        time.sleep(15)
    if silent:
        os.kill(other.proc.pid, signal.SIGSTOP)
        other.note('STOPPED')
        time.sleep(1)
    try:
        closed = Closed(one)
        if where == 'room' and not silent:
            began = time.monotonic()
            left = (lambda s: s['ingame'] == 0) if one is host else (lambda s: s['staging'] == 1)
            other.wait_net(left, f'the room without the {one.label}', 60)
            summary['room_seen_left'] = round(time.monotonic() - began, 2)
            other.note(f'ROOM left after {summary["room_seen_left"]} s')
            other.capture('room-left')
        closed.check(summary)
    finally:
        if silent and other.alive():
            os.kill(other.proc.pid, signal.SIGCONT)
    other.check_alive()


def leave_launch(a, host, joiner, summary):
    """The host leaves while its launch waits for a joiner that does not answer."""
    fg = fixture_game
    os.kill(joiner.proc.pid, signal.SIGSTOP)
    joiner.note('STOPPED before the launch')
    try:
        host.iclick('ws_launch', 'Start Game')
        wait_log(host, "making the game's session as the host", 'the launch waits for the players')
        time.sleep(3)
        if GIVEN_UP in host.game_output() or launch_goes_on(host):
            raise RuntimeError(f'the launch did not wait: {launch_goes_on(host)}')
        if a.leave_launch == 'close':
            close_window(host)
            code = host.proc.wait(60)
            host.note(f'EXIT code {code}')
            summary['exit_code'] = code
            if code:
                raise RuntimeError(f'the game ended with exit code {code} after its window was closed')
            return
        if a.leave_launch == 'tab':
            host.iclick('ws_lan', 'the LAN tab over the game')
        else:
            # not asked while the game starts
            host.iclick('ws_leave', 'Dissolve Game')
            host.wait_net(lambda s: s['ingame'] == 0, 'the host out of its game', 30)
        if a.leave_launch != 'dissolve':
            host.iclick('lan_back', 'Logout')
            if a.leave_launch == 'tab':
                # still in the game
                host.wait_lobby(lambda s: lobby_dialog(host.raw()) == 'yes_no', 'the question before Logout', 30)
                host.iclick('lobby_confirm_ok', 'OK (leave the game)')
            host.wait(lambda s: s['form'] == MAIN, 'the main menu', 60)
            host.wait_lobby(lambda s: not s['open'], 'the lobby closed', 30)
        wait_log(host, GIVEN_UP, 'the launch given up')
        host.note(f'WAIT {LAUNCH_WAIT + 5} s, past the launch\'s time')
        end = time.monotonic() + LAUNCH_WAIT + 5
        while time.monotonic() < end:
            host.check_alive()
            time.sleep(1)
        if a.leave_launch != 'dissolve':
            # the pump that would go on with the launch runs only in the lobby
            open_lan_screen(host)
            time.sleep(5)
            host.iclick('lan_back', 'Logout again')
            host.wait(lambda s: s['form'] == MAIN, 'the main menu again', 60)
            fg.press(host, None, MAIN, 'single_player', (fg.SINGLE,), 'single player')
            fg.press(host, None, fg.SINGLE, 'random_map', (fg.LOBBY,), 'random map setup')
            time.sleep(5)   # local-server readiness and queued lobby updates
            fg.press(host, None, fg.LOBBY, 'start_game', (GAME,), 'the game form', timeout=150)
            fixture_driver.wait_running(host)
            fixture_driver.civ_preempt(host)
            played = fixture_driver.play(host, a, False)
            summary['single_player'] = dict(outcome=played['outcome'], final=host.state()['telemetry'])
        if launch_goes_on(host):
            raise RuntimeError(f'the launch went on after it was left: {launch_goes_on(host)}')
    finally:
        if joiner.alive():
            os.kill(joiner.proc.pid, signal.SIGCONT)


def share_saved_game(a, host, joiner, ends, out, summary, saves):
    """The game saved, left by both and played on from the save in a second LAN game, whose room gives the joiner the
    file. `saves`: the save's path at the host and at the joiner."""
    shared, joiner_shared = saves
    size = save_game(host, shared)
    host.note(f'SAVED {shared.name} ({size} bytes)')
    for g in (joiner, host):
        net_return_via_summary(g)
    net_host_game(host, a.game_name + 'b')
    net_join_game(joiner, a.discovery_timeout)
    own = b'the joiner\'s own file of that name'
    joiner_shared.write_bytes(own)
    kept = joiner_shared.with_name(f'{joiner_shared.stem} (2){joiner_shared.suffix}')
    kept.unlink(missing_ok=True)
    rows = choose_saved_game(host, shared)
    for g in ends:
        g.wait_net(lambda s: s['file'] == 1, 'the saved game held', 120)
    host.note(f'SHARED {shared.name}: held at both ends')
    shared.unlink()   # the launch writes it again, at both ends, from the room's bytes
    again = summary['again'] = dict(saved=size, rows=rows)
    if a.checksums:
        # At rest in the lobby. The same files receive both games, and the
        # ticks between the save and leaving can repeat after restoring.
        again['checksum_offsets'] = {g.label: (g.out / 'checksums.txt').stat().st_size for g in ends}
    ready_and_launch(a, host, joiner, 2)
    for path in saves:
        if not path.is_file():
            raise RuntimeError(f'the launch did not write {path} from the room\'s file')
    if joiner_shared.read_bytes() != shared.read_bytes():
        raise RuntimeError(f'{joiner_shared} is not the host\'s {shared.name}')
    if not kept.is_file() or kept.read_bytes() != own:
        raise RuntimeError(f'the joiner\'s own {shared.name} is not kept as {kept.name}')
    joiner.note(f'KEPT the joiner\'s own {shared.name} as {kept.name} ({len(own)} bytes)')
    if a.dialogue == 'resume':
        again['dialogue_ms'] = lan_dialogue.check_wait(ends, a.dialogue)
    play(a, ends, out, again, 'again')


COMPUTER_ROW = 3     # the slot list's row of the computers added: after Open, the first AI's easy and medium


def computer_menu_rows():
    """Open, one row per available lobby AI difficulty and Closed."""
    ais = json.loads((ROOT / 'data/ai/ais.json').read_bytes())['ais']
    return 2 + sum(len(ai.get('lobby_difficulties', [])) for ai in ais)


def add_computers(host, joiner, count):
    """Computers in the staging room's slots 3 and up (the joiner has the second), each through the slot's own list."""
    rows = computer_menu_rows()
    if count > 6:
        size = host.wait_net(lambda s: 'map_size' in s, 'the current map size', 30)['map_size']
        if size != 4:
            choose_mp_row(host, 'map_size', MP_ROWS['map_size'], size, 4)
            host.wait_net(lambda s: s.get('map_size') == 4, 'Huge map for a full room', 30)
    for n in range(count):
        if n + 2 == 8:
            host.iclick('ws_players_9_16', 'the second page of players')
            fixture_game.wait_iced_synced(host, 'the second page of players drawn')
        key = f'ws_slot_kind_{n + 2}'
        host.iclick(key, f'the list of slot {n + 3}')
        fixture_game.wait_iced_synced(host, f'the list of slot {n + 3} drawn')
        host.capture(f'slot-list-{n + 3}')
        st = host.state()
        rect = next(widget['rect'] for widget in st['iced'].values() if widget['key'] == key)
        height = fixture_driver.window_state(host)['window'][1]
        x, y = mp_row_center(rect, height, rows, 0, COMPUTER_ROW)
        fixture_game.lclick(host, st['form'], x, y, f'a computer in slot {n + 3}')
        for g in (host, joiner):
            g.wait_net(lambda s, n=n: s.get('computers') == n + 1, f'{n + 1} computers in the room', 30)
        fixture_game.wait_iced_synced(host, f'slot {n + 3} drawn')
    host.capture('staging-computers')
    if count > 6:
        host.iclick('ws_players_1_8', 'the first page of players')
        fixture_game.wait_iced_synced(host, 'the first page of players drawn')


# Edit both human slots and the first computer. The second computer keeps the default.
STARTING_CITIZENS = (12, 7, 8, 5)


def choose_starting_citizens(host):
    for slot, count in enumerate(STARTING_CITIZENS[:-1]):
        key = f'slot_citizens_{slot}'
        if choose_mp_row(host, key, 20, 4, count - 1) != count - 1:
            raise RuntimeError(f'cannot select {count} citizens in slot {slot + 1}')
        fixture_game.wait_iced_synced(host, f'citizens for slot {slot + 1} drawn')


def check_starting_citizens(out, summary):
    """Check the units actually spawned on both machines, before training can change the counts."""
    starts = summary['starting_citizens'] = {}
    for path in sorted(out.rglob('game-*.log')):
        lines = path.read_text(errors='replace').splitlines()
        local = next((m[1] for line in lines if (m := re.match(r'EE-GAME \d+ p0 start .*\blocal=(\d+)\b', line))), None)
        if local not in ('1', '2') or local in starts:
            raise RuntimeError(f'{path.name} has unexpected local player {local}')
        samples = {}
        for line in lines:
            m = re.match(r'EE-GAME (\d+) p(\d+) sample .*\bcitizens=(\d+)\b', line)
            if m and int(m[1]) < 1000:
                samples.setdefault(int(m[2]), int(m[3]))
        starts[local] = tuple(samples.get(i + 1) for i in range(len(STARTING_CITIZENS)))
    if starts != {'1': STARTING_CITIZENS, '2': STARTING_CITIZENS}:
        raise RuntimeError(f'expected {STARTING_CITIZENS} starting citizens at both ends, got {starts}')


def wound_joiner(joiner):
    """--desync-check and --lost-client desync: the joiner alone changes a unit of the host -> the ticks between which it did."""
    before = joiner.state()['telemetry']['ticks']
    fixture_cmd(joiner, f'wound {GAME} {WOUNDED_UNIT} {WOUNDED_TO}', 'wounded', 'a unit wounded at one end')
    time.sleep(3)
    return before, joiner.state()['telemetry']['ticks']


WOUNDED_UNIT = 0x01000001    # the first player's first unit
WOUNDED_TO = 7


def check_checksums(a, ends, summary, wounded):
    """The checksums both ends wrote, compared tick by tick; with --desync-check they must differ from the wound on."""
    offsets = summary.get('checksum_offsets', {})
    rows = (read_checksums(g.out / 'checksums.txt', offsets.get(g.label, 0)) for g in ends)
    result = summary['checksums'] = compare_checksums(*rows)
    found = result['difference']
    if wounded is not None:
        result['wounded'] = wounded
        if found is None:
            raise RuntimeError(f'one end changed a unit between PT {wounded[0]} and {wounded[1]}: not one checksum differs')
        if not wounded[0] < found['pt'] <= wounded[1] or 'units' not in found['fields']:
            raise RuntimeError(f'one end changed a unit between PT {wounded[0]} and {wounded[1]}, but the first '
                               f'difference is {found}')
        ends[0].note(f'CHECKSUMS the wound is found at PT {found["pt"]}: {found["fields"]}')
        return
    if found is not None:
        raise RuntimeError(f'the ends differ from PT {found["pt"]} on: '
                           + ', '.join(f'{k} {ends[0].label} {v[0]} {ends[1].label} {v[1]}'
                                       for k, v in found['fields'].items()))
    ends[0].note(f'CHECKSUMS equal at {result["ticks"]} ticks, PT {result["first"]} to {result["last"]}')


def play(a, ends, out, summary, name='play'):
    """Both ends running the launched game: the same players, physics advancing for --play-seconds (or up to
    --max-game-seconds of game time), multiplayer."""
    tel = {}
    for g in ends:
        tel[g.label] = fixture_driver.wait_running(g, timeout=240)
    summary['start'] = tel
    if tel['host']['world_players'] != tel['joiner']['world_players']:
        raise RuntimeError(f'the ends see different player counts: {tel}')
    if tel['host']['world_players'] < 3 + a.ai_players:   # the two humans and Gaia
        raise RuntimeError(f'only {tel["host"]["world_players"]} world players')
    fixture_driver.check_all_play(tel)
    for g in ends:
        g.capture('game' if name == 'play' else f'game-{name}')
    start = time.monotonic()
    samples = []
    last = {g.label: g.state()['telemetry'] for g in ends}
    stalled = {g.label: time.monotonic() for g in ends}
    wanted = (a.max_game_seconds or 0) * 1000
    while time.monotonic() - start < a.play_seconds:
        if wanted and all((last[g.label].get('game_ms') or 0) >= wanted for g in ends):
            break
        time.sleep(5)
        row = dict(wall_s=round(time.monotonic() - start, 1))
        for g in ends:
            g.check_alive()
            st = g.state()
            fixture_driver.dismiss(g, st)
            t = st['telemetry']
            row[g.label] = dict(pt=t.get('ticks'), ct=t.get('ct'), game_ms=t.get('game_ms'), over=t.get('over'),
                                multiplayer=t.get('multiplayer'), form=st['form'])
            if t.get('ticks') != last[g.label].get('ticks'):
                stalled[g.label] = time.monotonic()
            elif time.monotonic() - stalled[g.label] > 60:
                raise RuntimeError(f'[{g.label}] physics stalled for 60 s at PT {t.get("ticks")}')
            last[g.label] = t
            if t.get('over'):
                raise RuntimeError(f'[{g.label}] the game ended at PT {t.get("ticks")}')
            row[g.label]['population'] = {p['index']: p['population'] for p in t.get('players', [])}
        samples.append(row)
        ends[0].note(f'PLAY t+{row["wall_s"]:.0f}s host PT {row["host"]["pt"]} CT {row["host"]["ct"]} joiner PT '
                  f'{row["joiner"]["pt"]} CT {row["joiner"]["ct"]}')
    (out / ('samples.json' if name == 'play' else f'samples-{name}.json')).write_text(json.dumps(samples, indent=1) + '\n')
    summary['final'] = {g.label: g.state()['telemetry'] for g in ends}
    for g in ends:
        g.capture(name)
    for g in ends:
        if summary['final'][g.label].get('ticks', 0) <= tel[g.label]['ticks']:
            raise RuntimeError(f'[{g.label}] no physics tick during the play')
        if not summary['final'][g.label].get('multiplayer'):
            raise RuntimeError(f'[{g.label}] the communications are not a multiplayer session')
    fixture_driver.check_all_play(summary['final'])   # the drop can come just after the start
    if wanted and any((summary['final'][g.label].get('game_ms') or 0) < wanted for g in ends):
        raise RuntimeError(f'{a.max_game_seconds} s of game time not reached in {a.play_seconds} s')
    if a.checksums:
        wounded = wound_joiner(ends[1]) if a.desync_check else None
        check_checksums(a, ends, summary, wounded)


COMMAND_MOD = '''
ee.properties.player { bought = 0 }
ee.command("buy", function(player, food, share, sure, note)
    local p = ee.player(player)
    local had = p:resource("food")
    local paid = p:spend { food = food }
    local kept = ee.properties.player[player]
    if paid then kept.bought = kept.bought + food end
    ee.log(string.format("BOUGHT player %d less %d paid %s food %d share %s sure %s note %s in all %d", player,
        had - p:resource("food"), tostring(paid), food, tostring(share), tostring(sure), note, kept.bought))
end)
ee.command("long", function(player, a, b)
    ee.log(string.format("LONG player %d %d %d %s", player, #a, #b, tostring(a .. b == string.rep("x", #a + #b))))
end)
'''


SCREEN_MOD = '''
ee.text("lan_buy", "Buy")
ee.text("lan_leave", "Leave")
ee.text("lan_bought", "You have {1} food")
ee.command("buy", function(player, food)
    local p = ee.player(player)
    local had = p:resource("food")
    local paid = p:spend { food = food }
    ee.log(string.format("BOUGHT player %d less %d paid %s food %d", player, had - p:resource("food"),
        tostring(paid), food))
end)
ee.ui.form("LAN Market", { based_on = "Diplomacy Screen" })
local function control(name, block)
    block.based_on, block.form = "D OK Button", "LAN Market"
    ee.ui.control(name, block)
end
control("lan_market_title", { control_type = 15, top_offset = 0.4, bottom_offset = 0.44 })
control("lan_market_buy", { string_table_begin = "lan_buy", top_offset = 0.5, bottom_offset = 0.54 })
control("lan_market_leave", { string_table_begin = "lan_leave" })
local function show_food()
    ee.ui.text("lan_market_title", "lan_bought", ee.player(ee.ui.player()):resource("food"))
end
ee.ui.on("LAN Market", "open", show_food)
ee.ui.on("LAN Market", "command", function() ee.log("HEARD") show_food() end)
ee.ui.on("lan_market_buy", "click", function() ee.ui.send("buy", 13) end)
ee.ui.on("lan_market_leave", "click", function() ee.ui.close("LAN Market") end)
ee.ui.on("Scott Main Game Form", "open", function() ee.ui.open("LAN Market", { pause = true }) end)
'''


MAP_MOD = '''
ee.text("lan_map_title", "D LAN Map")   -- second in the list, after Continental
ee.map_size("LAN Vast", { width = 240, height = 240 })
'''
MAP_SCRIPT = '''UseMapGenerator "Default"
StringTableID lan_map_title
#include "LAN Map\\Water"
#include "Plains"
'''


def stage_map_mod(stage):
    folder = stage / 'Mods' / 'LAN Map'
    scripts = folder / 'Data' / 'Random Map Scripts'
    (scripts / 'LAN Map').mkdir(parents=True)
    (folder / 'mod.ini').write_text('[Mod]\nId = lan.map\nVersion = 1\nKind = simulation\nDefaultOn = 1\n')
    (folder / 'main.lua').write_text(MAP_MOD)
    (scripts / 'LAN Map.rmv').write_text(MAP_SCRIPT)
    (scripts / 'LAN Map' / 'Water.rmv').write_text('// a file of the mod that the map includes\n')


def choose_mod_map(g):
    """--mod-map: the host takes the mod's map and its size (240 tiles) in the staging room."""
    # the lists: the game's six sizes and the mod's; the game's scripts, the mod's and Age of AI
    maps = len(list((fixture_game.STAGE / 'Data' / 'Random Map Scripts').glob('*.rmv'))) + 2
    for key, count, target in (('map_size', 7, 6), ('map_type', maps, 1)):
        choose_mp_row(g, key, count, g.wait_net(lambda s: key in s, f'the {key}', 30)[key], target)
        g.wait_net(lambda s: s.get(key) == target, f'{key} set to {target}', 30)
        fixture_game.wait_iced_synced(g, f'{key} drawn')
    g.capture('staging-mod-map')


def check_mod_map(ends, summary):
    """Both machines play on the mod's 240 tiles (the camera counts half tiles)."""
    sizes = {g.label: fixture_driver.wait_running(g, timeout=240)['camera']['size'] for g in ends}
    summary['mod_map'] = sizes
    if set(sizes.values()) != {480}:
        raise RuntimeError(f'the mod\'s map does not have its size on both machines: {sizes}')
    ends[0].note(f'MOD MAP of 240 tiles on both machines: {sizes}')


def stage_command_mod(stage):
    folder = stage / 'Mods' / 'LAN Command'
    folder.mkdir(parents=True)
    (folder / 'mod.ini').write_text('[Mod]\nId = lan.command\nVersion = 1\nKind = simulation\nDefaultOn = 1\n')
    (folder / 'main.lua').write_text(COMMAND_MOD)


def mod_commands(ends, summary):
    """--mod-command: each player sends a command of a mod (ee.command) that spends that player's own food, one of
    them more than there is. Both machines must run each command, for the player that sent it and with the same end:
    the two share Mods/mods.log, so it has every line twice. The joiner's last command is as long as one can be."""
    for g, (food, note) in zip(ends, ((7, 'host'), (11, 'joiner'))):
        for amount in (food, 1000000):
            fixture_cmd(g, f'modcommand {g.state()["form"]} 0 lan.command buy {amount} 0.5 true {note}', 'command-sent',
                        'the command of a mod')
            time.sleep(1)
    joiner = ends[1]
    fixture_cmd(joiner, f'modcommand {joiner.state()["form"]} 0 lan.command long x*255 x*226',
                'command-sent', 'the longest command of a mod')
    log = fixture_game.STAGE / 'Mods' / 'mods.log'
    end = time.monotonic() + 30
    while True:
        lines = [line for line in log.read_text().splitlines() if 'BOUGHT ' in line or 'LONG ' in line]
        if len(lines) >= 10 or time.monotonic() > end:
            break
        time.sleep(1)
    summary['mod_command'] = lines
    longest = [line for line in lines if 'LONG ' in line]
    if len(longest) != 2 or longest[0] != longest[1] or not longest[0].endswith(' 255 226 true'):
        raise RuntimeError(f'the longest command of a mod did not run once on each machine: {longest}')
    lines = [line for line in lines if 'BOUGHT ' in line]
    said = [line.split('BOUGHT ')[1] for line in lines]
    wanted = [f'less {food if paid else 0} paid {str(paid).lower()} food {amount} share 0.5 sure true note {note} '
              f'in all {food}'
              for food, note in ((7, 'host'), (11, 'joiner')) for amount, paid in ((food, True), (1000000, False))]
    players = {}
    for want in wanted:
        found = [line for line in said if line.endswith(want)]
        if len(found) != 2 or found[0] != found[1]:
            raise RuntimeError(f'a command of a mod did not run once on each machine: {want!r} in {said}')
        players.setdefault('host' if ' host ' in want else 'joiner', set()).add(found[0].split()[1])
    if len(said) != 8 or any(len(p) != 1 for p in players.values()) or players['host'] == players['joiner']:
        raise RuntimeError(f'the commands of a mod ran for the wrong players: {said}')
    ends[0].note(f'MOD COMMAND ran on both machines: {said[::2]}')


def joiner_orders(joiner, summary):
    """--joiner-orders: the joiner's units gather and walk. An order executes once the host has sent it back to
    everybody; order_step judges the units after that."""
    form = joiner.state()['form']
    steps = [fixture_driver.order_step(joiner, form, name) for name in ('gather', 'move')]
    summary['joiner_orders'] = [dict(step=s['step'], skipped=s['skipped'], ok=s['ok']) for s in steps]
    if all(s['skipped'] for s in steps):
        raise RuntimeError(f'the joiner could give no order: {steps}')


def check_joiner_orders(out, summary):
    """Only the joiner gave orders: both ends' game logs must hold the same ones, all of one player, not the host's."""
    given = {}
    for path in sorted(out.rglob('game-*.log')):
        lines = [line.split(' ', 2)[2] for line in path.read_text(errors='replace').splitlines()
                 if line.startswith('EE-GAME ') and ' order ' in line]
        given[path.relative_to(out).as_posix()] = lines
    summary['executed_orders'] = given
    logs = [lines for lines in given.values() if lines]   # (nobody gives one in the saved game's second play)
    if len(logs) != 2 or logs[0] != logs[1]:
        raise RuntimeError(f'the ends did not execute the same orders: {given}')
    players = {line.split()[0] for line in logs[0]}
    if len(players) != 1 or players == {'p1'}:
        raise RuntimeError(f'the joiner\'s orders ran for {players}: {given}')
    verbs = [word[5:] for line in logs[0] for word in line.split() if word.startswith('verb=')]
    print(f'JOINER ORDERS on the host\'s machine: {players.pop()} {", ".join(verbs)}', flush=True)


def check_refusals(out):
    """The game's own programs send nothing that the host drops (`players_send` in ee_sim's netmsg/session.rs), and no
    order for what another player has (`claim` in its netmsg/named.rs)."""
    dropped = [f'{path.relative_to(out).as_posix()}: {line}' for path in sorted(out.rglob('game-*.log'))
               for line in path.read_text(errors='replace').splitlines()
               if line.startswith('EE-GAME ') and ' p0 refused ' in line]
    if dropped:
        raise RuntimeError(f'the host dropped messages of the game\'s own joiner: {dropped}')


def stage_screen_mod(stage):
    folder = stage / 'Mods' / 'LAN Screen'
    folder.mkdir(parents=True)
    (folder / 'mod.ini').write_text('[Mod]\nId = lan.screen\nVersion = 1\nKind = simulation\nDefaultOn = 1\n')
    (folder / 'main.lua').write_text(SCREEN_MOD)


def mod_screen(ends, summary):
    """--mod-screen: each player presses a button on the screen of a mod (ee.ui), whose handler sends a command that
    spends that player's food. Both machines must run each command, and both screens hear of it. The game is never
    paused."""
    for g in ends:
        g.iclick('lan_market_buy', 'a button of the mod\'s screen', 120)
        time.sleep(1)
    log = fixture_game.STAGE / 'Mods' / 'mods.log'
    end = time.monotonic() + 30
    while True:
        lines = [line for line in log.read_text().splitlines() if 'BOUGHT ' in line or 'HEARD' in line]
        said = [line.split('BOUGHT ')[1] for line in lines if 'BOUGHT ' in line]
        if (len(said) >= 4 and len(lines) >= 8) or time.monotonic() > end:
            break
        time.sleep(1)
    summary['mod_screen'] = lines
    ends[0].capture('mod-screen')
    players = {line.split()[1] for line in said}
    wanted = sorted(f'player {player} less 13 paid true food 13' for player in players for _ in ends)
    if len(players) != 2 or sorted(said) != wanted or len(lines) != 8:
        raise RuntimeError(f'the buttons of the mod\'s screen did not buy once on each machine: {lines}')
    # the form was opened with pause, which holds a game of one player only: this one goes on under it and after it
    def goes_on(what):
        for g in ends:
            before = g.state()['telemetry']
            g.wait(lambda s: s['telemetry']['ct'] > before['ct'] + 2, f'the game going on {what}', 60)
            if before['paused'] or g.state()['telemetry']['paused']:
                raise RuntimeError(f'[{g.label}] the game is paused {what}')
    goes_on('under the mod\'s screen')
    for g in ends:
        g.iclick('lan_market_leave', 'the mod\'s screen closed')
    goes_on('after the mod\'s screen')
    ends[0].note(f'MOD SCREEN bought on both machines: {said}')


def exercise_lobby(a, host, joiner, ends, out, summary, password, saves=None):
    """The LAN game on the lobby protocol: the host's pocket lobby, the join by discovery (or --direct-join), the
    staging room, the launch over the LAN sockets, the play, the return."""
    net_host_game(host, a.game_name, password=password, launch_holds=a.launch_holds)
    if a.joiner_without_mods:
        net_refused_join(joiner, a.discovery_timeout)
        summary['result'] = 'PASS'
        return
    direct = ('lanhost', '127.0.0.1') if a.direct_join else None
    summary['direct_join'] = bool(direct)
    net_join_game(joiner, a.discovery_timeout, password=bool(password), direct=direct, launch_holds=a.launch_holds)
    st = host.wait_net(lambda s: s['staging'] >= 2, 'the joiner in the host\'s game', 60)
    summary['staging'] = dict(host=st, joiner=parse_lannet(joiner.raw()))
    if not a.launch_holds:
        for g in (host, joiner):
            net_staging_tabs(g, g is host)
        summary['staging_tabs'] = True
    if a.leave_room:
        leave_room(a, host, joiner, summary)
        summary['result'] = 'PASS'
        return
    # (the observer seats are WON's: the lobby protocol's staging room has observer slots instead)
    if a.chat_smoke:
        net_staging_chat(host, joiner)
        summary['chat_smoke'] = True
    if a.ai_players:
        add_computers(host, joiner, a.ai_players)
    if a.check_citizens:
        choose_starting_citizens(host)
    if a.mod_map:
        choose_mod_map(host)
        st = host.wait_net(lambda s: s['staging'] >= 2, 'the joiner still there', 30)
    if a.computer:
        add_computer(a, host, summary)
    if a.scenario:
        choose_scenario(host, fixture_game.STAGE / 'Data' / 'Scenarios' / a.scenario.name)
        for g in (host, joiner):
            st = g.wait_net(lambda s: s['file'] == 1, 'the scenario held', 120)
        summary['scenario'] = str(a.scenario)
        st = host.wait_net(lambda s: s['staging'] >= 2, 'the joiner still there', 30)
    before = st['ready']
    joiner.iclick('ws_ready', 'Ready')
    host.wait_net(lambda s: s['ready'] > before, 'the joiner ready', 30)
    if a.launch_holds:
        wait_mp_settings(host)
    if a.check_citizens:
        fixture_game.wait_iced_synced(joiner, 'starting citizens drawn')
        joiner.capture('staging-citizens')
    host.capture('staging-ready')
    capture_staging_team_chat(host, joiner)
    if a.lobby_only:
        if a.launch_holds:
            launch_holds(host, joiner, a, lambda: host.iclick('ws_launch', 'Start Game'), summary)
        summary['result'] = 'PASS'
        return
    if a.lost_client or a.lost_host:
        for count, g in enumerate(ends[2:], 3):
            net_join_game(g, a.discovery_timeout)
            host.wait_net(lambda s, count=count: s['staging'] >= count, f'the {g.label} player in the host\'s game', 60)
            if a.scenario:
                g.wait_net(lambda s: s['file'] == 1, 'the scenario held', 120)
            g.iclick('ws_ready', 'Ready')
            host.wait_net(lambda s, count=count: s['ready'] >= before + count - 1, f'the {g.label} player ready', 30)
        if a.lost_host:
            lost_host(a, *ends, summary)
            summary['result'] = 'PASS'
            return
        if a.lost_client == 'kicked':
            host.iclick('ws_slot_kick_1', 'Kick the joiner')
            host.wait_net(lambda s: s['staging'] == 3, 'the joiner kicked', 30)
            joiner.wait_net(lambda s: s['ingame'] == 0, 'out of the game', 30)
            joiner.wait_lobby(lambda s: lobby_dialog(joiner.raw()) is not None, 'the message about the kick', 30)
            joiner.capture('kicked')
            joiner.iclick('lobby_error_back', 'OK')
            host.iclick('ws_launch', 'Start Game')
            others = [host, *ends[2:]]
            wait_launched(others, 1)
            for g in others:
                fixture_driver.wait_running(g, players=4, timeout=240)
            time.sleep(a.play_seconds)
            summary['final'] = {g.label: g.state()['telemetry'] for g in others}
            summary['result'] = 'PASS'
            return
        lost_client(a, *ends, summary)
        summary['result'] = 'PASS'
        return
    if a.close_window:
        closed_alone(a, host, joiner, summary)
        summary['result'] = 'PASS'
        return
    if a.leave_launch:
        leave_launch(a, host, joiner, summary)
        summary['leave_launch'] = a.leave_launch
        summary['result'] = 'PASS'
        return
    host.iclick('ws_launch', 'Start Game')
    wait_launched(ends, 1)
    if a.mod_map:
        check_mod_map(ends, summary)
    if a.mod_command:
        for g in ends:
            fixture_driver.wait_running(g, timeout=240)
        mod_commands(ends, summary)
    if a.skip_cinematic:
        for g in ends:
            fixture_driver.wait_running(g, timeout=240)
        if a.dialogue == 'notice':
            for g in ends:
                g.wait(lambda s, g=g: fixture_game.modal_dialog_view(g.raw()) == 'modal_dialog:message',
                       'the OK notice over the game')
        skip_cinematic(host, joiner, summary, a.skip_cinematic)
    elif a.dialogue and a.dialogue != 'resume':
        summary['dialogue_ms'] = lan_dialogue.check_wait(ends, a.dialogue)
    if a.joiner_orders:
        for g in ends:
            fixture_driver.wait_running(g, timeout=240)
        joiner_orders(joiner, summary)
    if a.mod_screen:
        for g in ends:
            fixture_driver.wait_running(g, timeout=240)
        mod_screen(ends, summary)
    play(a, ends, out, summary)
    if saves is not None:
        share_saved_game(a, host, joiner, ends, out, summary, saves)
    if a.return_via_summary:
        net_return_via_summary(joiner)
        summary['return_via_summary'] = True
    summary['result'] = 'PASS'


def wait_lobby_port_free(slot_num, timeout=75):
    """Wait for the slot's lobby port (TCP 8888 + offset) to leave TIME_WAIT after an earlier run."""
    import slot as harness_slot
    offset = harness_slot.port_offset(slot_num)
    port = 8888 + offset
    end = time.monotonic() + timeout
    announced = False
    while True:
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            try:
                s.bind(('0.0.0.0', port))
                return
            except OSError:
                pass
        if time.monotonic() >= end:
            return
        if not announced:
            print(f'waiting for TCP port {port} to leave TIME_WAIT...', flush=True)
            announced = True
        time.sleep(2)


def exercise(a):
    if getattr(a, 'login_captures', False):
        with lobby_info_fixture() as (url, available, answered):
            a.config += [f'lobby.server={url}', 'lobby.allow_insecure_loopback=true']
            return exercise_lan(a, (available, answered))
    return exercise_lan(a)


def exercise_lan(a, info=None):
    out = pathlib.Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    wait_lobby_port_free(getattr(a, 'slot', None))
    tree = fixture_game.data_tree(a)
    pins = fixture_game.stage(a, tree)
    summary = dict(exercise='lan-game', exe=str(a.exe), data=str(tree),
                   config=pins, started=time.strftime('%Y-%m-%d %H:%M:%S'),
                   result='FAIL', game_name=a.game_name)
    ends = []
    saves = joiner_stage = None
    if a.mods:
        shutil.copytree(a.mods, fixture_game.STAGE / 'Mods', dirs_exist_ok=True)
        summary['mods'] = str(a.mods)
    if a.mod_command:
        stage_command_mod(fixture_game.STAGE)
    if a.mod_screen:
        stage_screen_mod(fixture_game.STAGE)
    if a.mod_map:
        stage_map_mod(fixture_game.STAGE)
    if a.joiner_without_mods or a.host_only_mods:
        joiner_stage = fixture_game.second_stage('joiner')
        shutil.rmtree(joiner_stage / 'Mods')
    if a.scenario:
        (fixture_game.STAGE / 'Data' / 'Scenarios').mkdir(exist_ok=True)
        shutil.copy(a.scenario, fixture_game.STAGE / 'Data' / 'Scenarios' / a.scenario.name)
    if a.dialogue:
        a.scenario = lan_dialogue.stage(fixture_game.STAGE, a.dialogue)
        if a.dialogue == 'voice':
            joiner_stage = fixture_game.second_stage('joiner')
            lan_dialogue.stage_voice(fixture_game.STAGE, joiner_stage)
    if a.share_file:
        # the joiner on its own install: every player writes a multiplayer save, and it must fetch the host's
        joiner_stage = fixture_game.second_stage('joiner')
        saves = [pathlib.Path(d) / 'Data' / 'Saved Games' / f'{SHARED_SAVE}.ees' for d in (fixture_game.STAGE, joiner_stage)]
        for path in saves:
            path.unlink(missing_ok=True)
    try:
        host = End(a, out, 'host')
        ends.append(host)
        time.sleep(3)   # the game log's name is the start second
        joiner = End(a, out, 'joiner', joiner_stage)
        ends.append(joiner)
        if a.lost_client or a.lost_host:
            for label in ('third', 'late') if a.lost_client else ('third',):
                time.sleep(3)
                ends.append(End(a, out, label))
        summary['protocol'] = 'lobby'
        open_lan_screen(host, info)
        st = host.wait_net(lambda s: s['page'] == 1, 'the LAN page on the lobby protocol')
        host.note(f'LOBBY the LAN page runs on the lobby protocol: {st}')
        net_lobby_tabs(host)
        open_lan_screen(joiner)
        summary['switches'] = {g.label: fixture_game.switches_taken(g, a) for g in ends}   # the slot's port offset
        summary['iced'] = True
        summary['lobby_staging'] = True
        password = GAME_PASSWORD if getattr(a, 'password_join', False) else None
        summary['password_join'] = bool(password)
        set_lan_name(host, 'lanhost')
        set_lan_name(joiner, 'lanjoiner')
        if a.lost_client or a.lost_host:
            for g in ends[2:]:
                open_lan_screen(g)
                set_lan_name(g, 'lan' + g.label)
        exercise_lobby(a, host, joiner, ends, out, summary, password, saves)
    except Exception as e:
        summary['error'] = str(e)
        print(f'FAIL {e}', flush=True)
    finally:
        for g in ends:
            g.stop()
        fixture_driver.fail_on_exit(summary, [g for g in ends if g.proc.pid != summary.get('killed_host')])
        try:
            summary['game_logs'] = [str(p) for p in (fixture_game.STAGE / 'Logs').glob('game-*.log')]
            fixture_driver.copy_game_logs(fixture_game.STAGE, out)
            if joiner_stage is not None:
                fixture_driver.copy_game_logs(joiner_stage, out / 'joiner')   # (both name a log by the second)
            if summary['result'] == 'PASS':
                check_refusals(out)
                if a.check_citizens:
                    check_starting_citizens(out, summary)
            if (a.joiner_orders or a.lost_host) and summary['result'] == 'PASS':
                check_joiner_orders(out, summary)
            if a.computer and summary['result'] == 'PASS':
                check_computer(out, summary, [s for s in (fixture_game.STAGE, joiner_stage) if s is not None])
        except RuntimeError as error:
            summary.update(result='FAIL', error=str(error))
        except OSError as error:
            if a.check_citizens and summary['result'] == 'PASS':
                summary.update(result='FAIL', error=str(error))
            summary['game_log_error'] = str(error)
        summary['log'] = sum((g.log_lines for g in ends), [])
        summary['milestones'] = sum((g.rows for g in ends), [])
        summary['gx_errors'] = {g.label: fixture_game.gx_errors(g) for g in ends}
        (out / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    return summary


def run(a):
    summary = exercise(a)
    line = f'RESULT {summary["result"]} {summary["exercise"]}'
    if 'final' in summary:
        line += ' PT ' + ' '.join(f'{k}={v.get("ticks")}' for k, v in summary['final'].items())
    if summary.get('error'):
        line += f' error: {summary["error"]}'
    print(f'EVIDENCE {pathlib.Path(a.out).resolve()}', flush=True)
    print(line, flush=True)
    return summary


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0], formatter_class=argparse.RawDescriptionHelpFormatter,
                                 epilog=__doc__.split('\n', 2)[2])
    ap.add_argument('--exe', type=pathlib.Path, default=fixture_game.default_exe())
    ap.add_argument('--data', help='the unified open data tree to stage (default: build/open_data/tree)')
    ap.add_argument('--out', help='the evidence directory (default build/lan_game/<time>[-s<K>])')
    ap.add_argument('--slot', type=int, help='the harness slot (default EE_HARNESS_SLOT; tools/harness/slot.py)')
    ap.add_argument('--timeout', type=float, default=1200, help='wall seconds the whole run may take')
    ap.add_argument('--config', action='append', default=[], help='block.key=VALUE in the fresh config.yaml')
    ap.add_argument('--play-seconds', type=float, default=60, help='wall seconds of play after both ends run')
    ap.add_argument('--chat-smoke', action='store_true',
                    help='verify LAN observer toggles, staging commands and private delivery through the iced controls')
    ap.add_argument('--login-captures', action='store_true',
                    help='exercise offline, Retry, Login and Create Account with a local server-info fixture')
    ap.add_argument('--lobby-only', action='store_true',
                    help='stop with PASS after capturing the LAN lobby and staging screens (for iced_compare --exercise won)')
    ap.add_argument('--password-join', action='store_true',
                    help='host the game with a password; the joiner is asked for it, gives a wrong one first (the '
                         'lobby\'s message box), then the right one (iced_compare --exercise won captures both)')
    ap.add_argument('--launch-holds', action='store_true',
                    help='with --lobby-only: then start the game with both ends\' load held (the loading screens '
                         'captured at the same frame), halt both at a fixed tick and capture the host\'s pause menu '
                         '(iced_compare --exercise won: splash-mp, pause-menu-mp); seeds both ends')
    ap.add_argument('--share-file', choices=('saved',),
                    help='after play the host saves the game, and a second LAN game plays the save, which the joiner '
                         'gets from the host\'s lobby')
    ap.add_argument('--scenario', type=pathlib.Path, metavar='FILE',
                    help='play this scenario (.scn, with two open players) instead of a random map')
    ap.add_argument('--dialogue', choices=lan_dialogue.CASES,
                    help='build a LAN scenario from the Pacific campaign and compare ticks. With notice test the skip '
                         'key. With resume save during a conversation and play the save. With migration close the '
                         'host during a cinematic and test the skip key after another player takes over')
    ap.add_argument('--skip-cinematic', nargs='?', choices=('escape', 'f1'), const='escape', type=str.lower,
                    help="with --scenario and a cinematic of over 20 s, test the joiner's and host's skip key "
                         "(default Escape). Only the host may end it, at both ends")
    ap.add_argument('--mods', type=pathlib.Path, help='a folder of mods for both ends (each on by its DefaultOn=1)')
    ap.add_argument('--mod-command', action='store_true',
                    help='a small mod for both ends, whose command each player sends once the game runs')
    ap.add_argument('--mod-screen', action='store_true',
                    help='a small mod for both ends, on whose screen each player presses a button that spends food')
    ap.add_argument('--host-only-mods', action='store_true',
                    help='only the host has the --mods, all of them cosmetic: the game is played in step all the same')
    ap.add_argument('--joiner-orders', action='store_true',
                    help='the joiner\'s units gather and walk; both ends must execute the same orders, for the joiner')
    ap.add_argument('--mod-map', action='store_true',
                    help='play on the random map and the map size of a mod')
    ap.add_argument('--computer', metavar='ENTRY=AI',
                    help="the host fills the third slot with this entry of its menu (0 is Open), whose computer player "
                         "must be the AI of this id on both machines")
    ap.add_argument('--joiner-without-mods', action='store_true',
                    help='only the host has the --mods: the join must be refused')
    ap.add_argument('--return-via-summary', action='store_true',
                    help='after play the joiner exits via the summary and verifies that the LAN lobby resumes')
    ap.add_argument('--leave-launch', choices=('back', 'dissolve', 'tab', 'close'),
                    help='the host leaves while its launch waits for a joiner that does not answer (POSIX)')
    ap.add_argument('--leave-room', action='store_true',
                    help='no match: Leave Game and Dissolve Game ask first; answered with no and with yes, and the '
                         'question open when the player is kicked and when the host ends the game')
    ap.add_argument('--lost-client', choices=('silent', 'leaves', 'exits', 'resigns', 'kicked', 'desync'),
                    help='two more players join, and the joiner stops answering or leaves while the host waits for '
                         'the last, or is kicked before the launch (POSIX); exits, resigns and desync need '
                         '--lost-in-play')
    ap.add_argument('--lost-in-play', action='store_true',
                    help='with --lost-client: the joiner is lost from the running game; it stops answering (silent), its '
                         'window is closed (leaves), it leaves by the pause menu, resigned before or not, or it alone '
                         'changes a unit and is removed as out of sync (desync)')
    ap.add_argument('--lost-host', choices=('leaves', 'exits', 'crash'),
                    help='a third player joins. The host closes its window, uses Exit game or dies without warning. '
                         'The other players must continue with a new host (POSIX)')
    ap.add_argument('--close-window', metavar='WHERE-WHO[-silent]',
                    choices=[f'{where}-{who}{silent}' for where in ('room', 'play') for who in ('joiner', 'host')
                             for silent in ('', '-silent')],
                    help='the joiner or the host closes its window in the room or in play, the other one stopped or not '
                         '(POSIX): its program must end within 2 s')
    ap.add_argument('--discovery-timeout', type=float, default=120, help='seconds for the LAN list to show the game')
    ap.add_argument('--direct-join', action='store_true',
                    help='the joiner adds the host\'s address (127.0.0.1) on the Direct Connect tab and joins by it')
    ap.add_argument('--game-name', help='the hosted game (default lantest, lantest<K> in slot K: a game of another '
                    'slot fails the name check at the join)')
    ap.add_argument('--pt-rate', type=int, help='pin the PT rate (network.pt_rate.min = max = N)')
    ap.add_argument('--check-citizens', action='store_true',
                    help='set starting citizens for each human and one of two computers and check both game logs')
    ap.add_argument('--ai-players', type=int, default=0, choices=range(15), metavar='N',
                    help='the host adds up to 14 computers alongside the two humans')
    ap.add_argument('--time-factor', help='the harness clock at both ends: the game runs F x real time')
    ap.add_argument('--max-game-seconds', type=float,
                    help='play to this game time; --play-seconds is then the most it may take')
    ap.add_argument('--checksums', type=int, nargs='?', const=1, metavar='N',
                    help='both ends write the simulation\'s checksums after every (Nth) tick (checksums.txt); the run '
                         'fails at the first tick that differs')
    ap.add_argument('--desync-check', action='store_true',
                    help='with --checksums: after the play one end alone changes a unit, and the comparison must find it')
    a = ap.parse_args()
    if a.ai_players > 12 and a.lost_client:
        ap.error('four-human tests allow at most 12 computer players')
    if a.ai_players > 13 and a.lost_host:
        ap.error('three-human tests allow at most 13 computer players')
    if a.dialogue:
        if (a.scenario or a.ai_players or a.computer or a.mod_map or a.lobby_only or a.lost_client or a.lost_host
                or a.joiner_without_mods or a.host_only_mods or a.desync_check):
            ap.error('--dialogue sets up its own scenario and players')
        a.checksums = a.checksums or 1
        if a.dialogue == 'migration':
            a.lost_host = 'leaves'
            a.play_seconds = min(a.play_seconds, 8)   # check the gap before the second cinematic
        if a.dialogue in ('notice', 'migration'):
            a.skip_cinematic = a.skip_cinematic or 'escape'
        if a.dialogue == 'resume':
            a.share_file = 'saved'
            # Keep the save inside the first line at normal game speed.
            a.play_seconds = min(a.play_seconds, 13)
        elif a.share_file:
            ap.error('use --dialogue resume to save the game and continue it')
    a.seed = MP_SEED if a.launch_holds else None
    a.no_render = False
    a.render_key_ms = 1000
    a.exe = a.exe.resolve()
    if a.check_citizens:
        if (a.ai_players not in (0, 2) or a.lobby_only or a.leave_launch or a.leave_room or a.lost_client
                or a.lost_host or a.dialogue or a.close_window or a.share_file or a.scenario or a.mod_map or a.computer or a.joiner_without_mods):
            ap.error('--check-citizens needs a played random map with two humans and two computers')
        a.ai_players = 2
        a.checksums = a.checksums or 1
    if a.return_via_summary and a.lobby_only:
        ap.error('--return-via-summary requires a played LAN match')
    if a.leave_launch and (a.lobby_only or a.share_file or a.return_via_summary):
        ap.error('--leave-launch plays no LAN match')
    if a.leave_room and (a.lobby_only or a.leave_launch or a.lost_client or a.share_file or a.return_via_summary):
        ap.error('--leave-room is a run of its own')
    if a.lost_client and (a.lobby_only or a.leave_launch or a.share_file or a.return_via_summary):
        ap.error('--lost-client is a run of its own')
    if a.lost_in_play and a.lost_client in (None, 'kicked') or a.lost_client in ('exits', 'resigns', 'desync') and not a.lost_in_play:
        ap.error('--lost-in-play goes with --lost-client silent, leaves, exits, resigns or desync, the last three only with it')
    if a.lost_host == 'crash':
        a.checksums = a.checksums or 1
    if a.lost_host and (a.lobby_only or a.leave_launch or a.lost_client or a.share_file or a.return_via_summary
                        or a.joiner_orders or a.desync_check):
        ap.error('--lost-host is a run of its own')
    if (a.leave_launch or a.lost_client or a.lost_host) and not hasattr(signal, 'SIGSTOP'):
        ap.error('--leave-launch, --lost-client and --lost-host stop a player by a signal or an X11 message: not on Windows')
    if a.close_window and (a.lobby_only or a.leave_launch or a.leave_room or a.lost_client or a.lost_host or a.share_file
                           or a.return_via_summary or a.checksums or not hasattr(signal, 'SIGSTOP')):
        ap.error('--close-window is a run of its own, and not on Windows')
    if a.share_file and a.lobby_only:
        ap.error('--share-file needs a played LAN match')
    if (a.joiner_without_mods or a.host_only_mods) and (not a.mods or a.share_file):
        ap.error('--joiner-without-mods and --host-only-mods need --mods, and no --share-file')
    if a.skip_cinematic and not a.scenario and a.dialogue not in ('notice', 'migration'):
        ap.error('--skip-cinematic needs --scenario, --dialogue notice or --dialogue migration')
    if a.scenario and (a.mod_map or a.ai_players or a.computer or not a.scenario.is_file()):
        ap.error('--scenario needs a file, and no --mod-map, --ai-players or --computer')
    if a.desync_check and a.share_file:
        ap.error('--desync-check deliberately breaks the first game and cannot be used with --share-file')
    if a.desync_check and not a.checksums:
        ap.error('--desync-check needs --checksums')
    if a.computer and (a.lobby_only or a.share_file):
        ap.error('--computer needs a played LAN match, and no --share-file')
    if a.launch_holds and not a.lobby_only:
        ap.error('--launch-holds needs --lobby-only')
    if not a.exe.exists():
        ap.error(f'{a.exe} does not exist: python -I tools/build_game.py --test-profile')
    a.out_kind = 'lan_game'
    fixture_game.use_slot(a)
    if a.game_name is None:
        a.game_name = 'lantest' + ('' if a.slot is None else str(a.slot))
    return 0 if run(a)['result'] == 'PASS' else 1


if __name__ == '__main__':
    sys.exit(main())
