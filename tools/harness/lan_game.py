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
With --return-via-summary, the joiner exits through the pause menu and the post-game summary.
Both the summary and the resumed LAN lobby must draw before the run passes (the joiner back on the LAN page, out of
the game).
The Internet lobby is tools/harness/internet_game.py's (--with-game drives its screens).

Evidence: --out (default build/lan_game/<time>[-s<K>]): host/ and joiner/ (game.log, ui/, the frames), summary.json.
Exit 0 on PASS.
Slot: --slot K (else EE_HARNESS_SLOT; tools/harness/slot.py run) holds both ends: they share the stage
build/fixture_game/stage-s<K> and one port offset 16 * (K + 1) (the TCP protocol's 33334/33335, the LAN discovery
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
import socket
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import fixture_driver
import fixture_game
from ai_game import GAME
from fixture_driver import MAIN

SHARED_SAVE = 'GateShare'    # --share-file saved: the multiplayer saved game's name
LEGACY_GAME_FORM = 30        # the retired lobby return form must stay off the stack


def parse_lannet(text):
    """The fixture's `lannet` line (README "The LAN game gate") -> dict(protocol=..., page=, ingame=, hosting=, found=,
    direct=, staging=, ready=, chat=, file=, dialog=, launched=), or None without the line."""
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
    wait_launched(ends, 1)
    play(a, ends, out, summary)
    if saves is not None:
        share_saved_game(a, host, joiner, ends, out, summary, saves)
    if a.return_via_summary:
        net_return_via_summary(joiner)
        summary['return_via_summary'] = True
    summary['result'] = 'PASS'


def wait_lobby_port_free(slot_num, timeout=75):
    """Wait for the slot's TCP ports (33334, 33335, 8888 + offset) to leave TIME_WAIT after an earlier run."""
    import slot as harness_slot
    offset = harness_slot.port_offset(slot_num)
    ports = [33334 + offset, 33335 + offset, 33336 + offset, 8888 + offset]
    end = time.monotonic() + timeout
    announced = False
    while True:
        busy = []
        for port in ports:
            s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            try:
                s.bind(('0.0.0.0', port))
            except OSError:
                busy.append(port)
            finally:
                s.close()
        if not busy or time.monotonic() >= end:
            return
        if not announced:
            print(f'waiting for TCP port(s) {busy} to leave TIME_WAIT...', flush=True)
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
        exercise_lobby(a, host, joiner, ends, out, summary, password, saves)
    except Exception as e:
        summary['error'] = str(e)
        print(f'FAIL {e}', flush=True)
    finally:
        for g in ends:
            g.stop()
        try:
            summary['game_logs'] = [str(p) for p in (fixture_game.STAGE / 'Logs').glob('game-*.log')]
            fixture_driver.copy_game_logs(fixture_game.STAGE, out)
            if joiner_stage is not None:
                fixture_driver.copy_game_logs(joiner_stage, out)
        except OSError as error:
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
    ap.add_argument('--return-via-summary', action='store_true',
                    help='after play the joiner exits via the summary and verifies that the LAN lobby resumes')
    ap.add_argument('--discovery-timeout', type=float, default=120, help='seconds for the LAN list to show the game')
    ap.add_argument('--direct-join', action='store_true',
                    help='the joiner adds the host\'s address (127.0.0.1) on the Direct Connect tab and joins by it')
    ap.add_argument('--game-name', help='the hosted game (default lantest, lantest<K> in slot K: a game of another '
                    'slot fails the name check at the join)')
    ap.add_argument('--pt-rate', type=int, help='pin the PT rate (network.pt_rate.min = max = N)')
    a = ap.parse_args()
    a.time_factor = None
    a.seed = MP_SEED if a.launch_holds else None
    a.no_render = False
    a.render_key_ms = 1000
    a.exe = a.exe.resolve()
    if a.return_via_summary and a.lobby_only:
        ap.error('--return-via-summary requires a played LAN match')
    if a.share_file and a.lobby_only:
        ap.error('--share-file needs a played LAN match')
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
