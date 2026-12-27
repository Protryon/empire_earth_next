"""TEST ONLY: the Internet game gate (docs/progress/lobby-protocol-plan.md, "Gates"): a lobby service on loopback,
two players through it, a game launched and played through the relay.

  python -I tools/harness/internet_game.py [--slot K] [--out DIR] [--no-build] [--relay-bytes N] [--timeout S]
  python -I tools/harness/internet_game.py --with-game [--exe EXE] [--data TREE] [--play-seconds 60]
                                           [--no-return] [--again-seconds 20] [--share-file saved]

Stages, each a `STAGE <name> PASS|FAIL ...` line; the last line is `RESULT PASS internet-game` or
`RESULT FAIL internet-game <stage>`:

  server      tools/lobby_server.py: a fresh database in the lobby_test_db.sh container, ee-lobby-server on
              127.0.0.1:37080 + 16 (K + 1), /healthz answering
  bots        two ee-lobby-bot processes (the ee_lobby_client binary): bot A and bot B sign up, meet in a room and chat,
              A hosts, B finds and joins the game, both ready, A launches, both receive their launch; then
  relay       both open the relay: A sends --relay-bytes to B on the game and the transfer streams, B echoes them,
              A checks every byte
  With --with-game (off by default: it needs the Internet screens on the new lobby client and the relay adapter,
  lanes K and H, and the fixture commands listed in tools/harness/README.md "The Internet game gate"):
  game-signin two game instances (lan_game.py's ends, config.yaml lobby.server = the local service,
              lobby.allow_insecure_loopback = true) sign in through the Internet login screen
  game-chat   both in the room; a line typed in one is seen by the other
  game-host   the host creates a game; game-join: the joiner finds it in the game list and joins
  game-launch both ready, the host starts; game-play: --play-seconds of play, physics advancing on both ends
  game-save   (with --share-file saved) the host saves the game from the pause menu as GateShare
  game-return (unless --no-return) the joiner, then the host, quit to the post-game summary and close it: both
              are back in the lobby, signed in, in the room, out of the staging room, and the server shows nobody
              in the room in a game (presence)
  game-again  a second game hosted, joined and launched as the first, --again-seconds of play
  game-logout (after game-again) a third game: the joiner logs out in its room and answers the question with OK. Its
              login screen comes and the host stays in the game without it. The joiner signs in and joins again, and
              the host logs out from the Lobby tab: its login screen comes and the joiner is back in the lobby
  game-file   (with --share-file saved, in game-again before its launch) the host plays the saved game: Game Type
              Saved Game lists the stage's saved games, its row, Load. The saved game's players are the room's two,
              so each keeps their seat with their saved team and colour. The joiner may not ready until its service
              has fetched the file (its Ready stays disabled, the server refuses it); both then hold it and the
              server counts both. The save is deleted before the launch: the launch writes it again from the
              lobby's bytes (checked), so the second game loads what the lobby carried. The joiner runs from its own
              stage (<stage>-joiner): its copy of the save is deleted before the share, and after the launch its
              file must equal the host's (fetched from the lobby, not saved)

Evidence: --out (default build/internet_game/<time>[-s<K>]): lobby-server.log, files/, bot-a.log, bot-b.log,
host/ and joiner/ (with --with-game), summary.json. Exit 0 on PASS.
"""
import argparse
import json
import pathlib
import subprocess
import sys
import threading
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent))
import lobby_server
import slot as harness_slot

ROOM = 'Gate Room'
BOT_A, BOT_B = 'GateBotA', 'GateBotB'
GAME_PLAYERS = ('GateHost', 'GateJoiner')   # the game instances' accounts (--with-game)
# the steps each bot must report ok, by stage
BOT_STAGES = (
    ('signup', dict(a=('info', 'signup'), b=('info', 'signup'))),
    ('chat', dict(a=('room', 'members', 'say', 'chat'), b=('room', 'members', 'say', 'chat'))),
    ('host-join', dict(a=('host', 'players'), b=('join',))),
    ('ready', dict(a=('ready',), b=('ready',))),
    ('launch', dict(a=('launch', 'launched'), b=('launched',))),
    ('relay', dict(a=('relay', 'done'), b=('relay', 'done'))),
)


class Stages:
    """The stage lines and the summary's record of them."""

    def __init__(self, summary):
        self.summary = summary
        summary['stages'] = []

    def record(self, name, ok, detail=''):
        line = f'STAGE {name} {"PASS" if ok else "FAIL"}' + (f' {detail}' if detail else '')
        print(line, flush=True)
        self.summary['stages'].append(dict(name=name, result='PASS' if ok else 'FAIL', detail=detail))
        if not ok:
            raise StageFailed(name, detail)


class StageFailed(Exception):
    def __init__(self, stage, detail):
        super().__init__(f'{stage}: {detail}')
        self.stage = stage


class Bot:
    """One ee-lobby-bot process; its lines go to <out>/bot-<label>.log and are parsed as they come."""

    def __init__(self, exe, label, args, out):
        self.label = label
        self.cmd = [str(exe)] + args
        self.log = open(out / f'bot-{label}.log', 'w', encoding='utf-8')
        self.log.write(' '.join(self.cmd) + '\n')
        self.steps = {}       # step -> 'ok ...' / 'fail ...'
        self.order = []
        self.proc = subprocess.Popen(self.cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                     stdin=subprocess.DEVNULL, encoding='utf-8', errors='replace')
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()

    def _read(self):
        for line in self.proc.stdout:
            line = line.rstrip('\n')
            self.log.write(line + '\n')
            self.log.flush()
            print(f'[bot {self.label}] {line}', flush=True)
            part = line.split(' ', 3)
            if len(part) >= 3 and part[0] == 'BOT':
                self.steps[part[1]] = ' '.join(part[2:])
                self.order.append(part[1])

    def wait(self, timeout):
        try:
            self.proc.wait(timeout)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
        self.reader.join(5)
        self.log.close()
        return self.proc.returncode

    def failure(self):
        """(step, why) of the step that failed, or None."""
        for step in self.order:
            if self.steps[step].startswith('fail'):
                return step, self.steps[step][5:]
        return None


def bot_args(a, server_url, name, role):
    common = ['--server', server_url, '--insecure-loopback', '--name', name, '--sign-up',
              '--timeout', str(int(a.step_timeout)), '--room', ROOM, '--room-members', '2', '--expect-chat', '1',
              '--say', f'hello from {name}', '--ready', '--relay', '--relay-bytes', str(a.relay_bytes)]
    game = f'gate{"" if a.slot is None else a.slot}'
    if role == 'host':
        return common + ['--create-room', '--host', game, '--launch']
    return common + ['--join', game]


def run_bots(a, server, out, stages, summary):
    bots = dict(a=Bot(a.bot_exe, 'a', bot_args(a, server.url, BOT_A, 'host'), out))
    time.sleep(0.5)   # A creates the room; B finds it (and would wait for it anyway)
    bots['b'] = Bot(a.bot_exe, 'b', bot_args(a, server.url, BOT_B, 'join'), out)
    codes = {label: bot.wait(a.timeout) for label, bot in bots.items()}
    summary['bots'] = {label: dict(code=codes[label], steps=bot.steps) for label, bot in bots.items()}
    for stage, wanted in BOT_STAGES:
        missing = []
        for label, steps in wanted.items():
            for step in steps:
                result = bots[label].steps.get(step, '')
                if not result.startswith('ok'):
                    missing.append(f'{label}.{step}' + (f' ({result})' if result else ''))
        if missing:
            failed = [f'{label}: {f[0]} {f[1]}' for label, bot in bots.items() if (f := bot.failure())]
            stages.record(stage, False, '; '.join(failed or missing))
        detail = {'relay': bots['a'].steps.get('relay', '')[3:], 'launch': bots['b'].steps.get('launched', '')[3:]}
        stages.record(stage, True, detail.get(stage, ''))
    for label, code in codes.items():
        if code != 0:
            stages.record('bots', False, f'bot {label} exited {code}')


# ---- the game stages (--with-game): need the Internet screens on the new lobby and the fixture lines below ----

def parse_lobbynet(text):
    """The fixture's `lobbynet` line (README "The Internet game gate"): lobbynet signedin <0/1> room <0/1>
    chat <lines> games <n> staging <players> ready <n> launched <launches> away <room members in a game>
    file <0/1: the staging room's file held> files <its people holding it>"""
    for line in text.splitlines():
        p = line.split()
        if p[:1] == ['lobbynet'] and len(p) >= 17:
            try:
                return {p[i]: int(p[i + 1]) for i in range(1, len(p) - 1, 2)}
            except ValueError:
                return None
    return None


def quit_to_lobby(g):
    """Ends `g`'s game as a player does (the pause menu's Exit, the post-game summary's Exit): back in the lobby."""
    import fixture_driver
    import fixture_game as fg

    fixture_driver.dismiss(g, g.state())
    fg.press(g, None, fg.GAME, 'hud_options', (fg.PAUSE,), 'the pause menu')
    seq = g.command(f'screenevent {fg.PAUSE} {fg.EV["go_exit_yes"]}')
    g.wait(lambda s: s['command'] >= seq and s['form'] == fg.POST_GAME, 'the post-game summary', 120)
    seq = g.command(f'screenevent {fg.POST_GAME} {fg.EV["pgs_exit"]}')
    g.wait(lambda s: s['command'] >= seq and s['form'] != fg.POST_GAME, 'the post-game summary closed', 120)
    g.wait_lobby(lambda s: s['lobby'] is not None and s['lobby']['shown'] == 1, 'the lobby shown again', 120)
    g.note('LOBBY shown again after the game')


def run_game(a, server, out, stages, summary):
    import fixture_driver
    import fixture_game
    import lan_game

    # the accounts the game instances sign in to (the account screens are tested by hand; the gate signs in)
    for name in GAME_PLAYERS:
        bot = Bot(a.bot_exe, name.lower(), ['--server', server.url, '--insecure-loopback', '--name', name,
                                             '--sign-up'], out)
        if bot.wait(60) != 0:
            stages.record('game-signin', False, f'creating the account {name}: {bot.failure()}')
    a.config += [f'lobby.server={server.url}', 'lobby.allow_insecure_loopback=true']
    ends = []

    def wait_net(g, pred, what, timeout=60):
        end = time.monotonic() + timeout
        while True:
            g.check_alive()
            st = parse_lobbynet(g.raw())
            if st is not None and pred(st):
                return st
            if time.monotonic() > end:
                raise RuntimeError(f'[{g.label}] timeout waiting for {what}: lobbynet {st}')
            time.sleep(0.25)

    def sign_in(g, name):
        g.itype('lobby_login_username', name, 'the account')
        g.itype('lobby_login_password', f'{name}-bot-password', 'the password')
        g.iclick('lobby_login_submit', 'Log In')
        wait_net(g, lambda s: s['signedin'] == 1, 'signed in', 60)

    def log_out(g, button):
        """Logout in a game, the question answered with OK: the login screen."""
        g.iclick(button, 'Logout in a game')
        g.wait_lobby(lambda s: lan_game.lobby_dialog(g.raw()) == 'yes_no', 'the question before Logout', 30)
        g.iclick('lobby_confirm_ok', 'OK (leave the game)')
        wait_net(g, lambda s: s['signedin'] == 0 and s['staging'] == 0, 'signed out, out of the game', 30)
        g.iced_widget('lobby_login_username', 'the login screen')

    stage = 'game-signin'
    shared = joiner_shared = joiner_stage = None
    try:
        summary['config'] = fixture_game.stage(a, fixture_game.data_tree(a))
        if a.share_file == 'saved':
            # the stage's saved games: the list's rows are these files, sorted as the game sorts them
            saves = pathlib.Path(fixture_game.STAGE) / 'Data' / 'Saved Games'
            shared = saves / (lan_game.SHARED_SAVE + '.ees')
            shared.unlink(missing_ok=True)
            # the joiner on its own install: every player writes the multiplayer save, and it must fetch the share
            joiner_stage = fixture_game.second_stage('joiner')
            joiner_shared = joiner_stage / 'Data' / 'Saved Games' / shared.name
        host = lan_game.End(a, out, 'host')
        ends.append(host)
        time.sleep(3)   # the game log's name is the start second
        joiner = lan_game.End(a, out, 'joiner', joiner_stage)
        ends.append(joiner)
        for g, name in zip(ends, GAME_PLAYERS):
            lan_game.open_lobby(g)
            # the lobby opens on its Internet page (the login) unless it was left on the LAN's
            end = time.monotonic() + 90
            while not {'lobby_login_username', 'lobby_tab_internet'} & lan_game.iced_keys(g.raw()):
                g.check_alive()
                if time.monotonic() > end:
                    raise RuntimeError(f'[{g.label}] timeout waiting for the lobby\'s login or its Internet tab')
                time.sleep(0.25)
            if 'lobby_login_username' not in lan_game.iced_keys(g.raw()):
                g.iclick('lobby_tab_internet', 'the Internet lobby', 90)
            sign_in(g, name)
        stages.record(stage, True)

        stage = 'game-chat'
        for g in ends:
            wait_net(g, lambda s: s['room'] == 1, 'in a room', 60)
        before = wait_net(joiner, lambda s: True, 'the chat count')['chat']
        host.itype('lobby_chat_input', 'hello through the lobby', 'a chat line')
        host.iclick('lobby_chat_send', 'Send')
        wait_net(joiner, lambda s: s['chat'] > before, 'the host\'s line at the joiner', 30)
        stages.record(stage, True)

        def host_game(name):
            host.iclick('lobby_game_host', 'Host')
            host.itype('lobby_create_name', name, 'the game name')
            host.iclick('lobby_create_ok', 'Create')
            wait_net(host, lambda s: s['staging'] >= 1, 'the host in staging', 60)

        def join_game():
            joiner.iclick('lobby_tab_game', 'the game list')
            joiner.iclick('lobby_game_refresh', 'Refresh')
            wait_net(joiner, lambda s: s['games'] >= 1, 'the game listed', 60)
            joiner.iclick('lobby_game_0', 'the game row')
            joiner.iclick('lobby_game_join', 'Join')
            wait_net(host, lambda s: s['staging'] >= 2, 'both in staging', 60)
            for g, room in ((host, 'ws_launch'), (joiner, 'ws_ready')):
                # the lobby stays usable behind the game, and its Game tab leads back
                g.iced_widget(room, 'the game room')
                time.sleep(1)
                g.capture('internet-room')
                g.iclick('ws_lobby', 'the lobby over the game')
                g.iced_widget('lobby_chat_input', 'the lobby shown over the game')
                time.sleep(1)
                g.capture('internet-room-lobby')
                g.iclick('lobby_tab_game', 'back to the Game tab')
                g.iced_widget(room, 'the same game room')
                lan_game.stay_in_room(g, 'ws_logout', 'internet-room-logout')
                lan_game.stay_in_room(g, 'ws_leave')
                g.iced_widget(room, 'the same game room')
                wait_net(g, lambda s: s['staging'] >= 2, 'still in the game', 30)

        def launch(launches):
            # the host has Start Game, no Ready: the joiner's ready is what the launch waits for
            joiner.iclick('ws_ready', 'Ready')
            wait_net(host, lambda s: s['ready'] >= 1, 'the joiner ready', 30)
            host.iclick('ws_launch', 'Start Game')
            for g in ends:
                wait_net(g, lambda s: s['launched'] >= launches, f'launch {launches}', 60)
            tel = {g.label: fixture_driver.wait_running(g, timeout=240) for g in ends}
            if tel['host']['world_players'] != tel['joiner']['world_players']:
                raise RuntimeError(f'the ends see different player counts: {tel}')
            fixture_driver.check_all_play(tel)
            return tel

        def play(seconds, tel, samples_name):
            start, samples = time.monotonic(), []
            while time.monotonic() - start < seconds:
                time.sleep(5)
                row = dict(wall_s=round(time.monotonic() - start, 1))
                for g in ends:
                    g.check_alive()
                    st = g.state()
                    fixture_driver.dismiss(g, st)
                    t = st['telemetry']
                    row[g.label] = dict(pt=t.get('ticks'), ct=t.get('ct'), over=t.get('over'),
                                        multiplayer=t.get('multiplayer'))
                    if t.get('over'):
                        raise RuntimeError(f'[{g.label}] the game ended at PT {t.get("ticks")}')
                samples.append(row)
            (out / samples_name).write_text(json.dumps(samples, indent=1) + '\n')
            final = {g.label: g.state()['telemetry'] for g in ends}
            for g in ends:
                if final[g.label].get('ticks', 0) <= tel[g.label]['ticks']:
                    raise RuntimeError(f'[{g.label}] no physics tick during the play')
                if not final[g.label].get('multiplayer'):
                    raise RuntimeError(f'[{g.label}] the communications are not a multiplayer session')
            fixture_driver.check_all_play(final)   # the drop can come just after the start
            return final

        def share_saved_game():
            # the joiner cannot ready before it holds the file: its Ready shows disabled until then
            rows = lan_game.choose_saved_game(host, shared)
            got = {}
            for g in ends:
                got[g.label] = wait_net(g, lambda s: s['file'] == 1, 'the shared file held', 120)
            both = wait_net(host, lambda s: s['files'] >= 2, 'the server counting both holding the file', 60)
            if both['ready'] != 0:
                raise RuntimeError(f'a player is ready across the file change: {both}')
            return dict(held=got, counted=both, rows=rows)

        def both_back():
            # the joiner first: the host's leaving ends the game on the service for everyone
            for g in (joiner, host):
                quit_to_lobby(g)
            back = {}
            for g in ends:
                back[g.label] = wait_net(g, lambda s: s['signedin'] == 1 and s['room'] == 1 and s['staging'] == 0
                                         and s['away'] == 0, 'signed in, in the room, nobody in a game', 60)
            return back

        stage = 'game-host'
        host_game(a.game_name)
        stages.record(stage, True)

        stage = 'game-join'
        join_game()
        stages.record(stage, True)

        stage = 'game-launch'
        summary['start'] = tel = launch(1)
        stages.record(stage, True)

        stage = 'game-play'
        summary['final'] = final = play(a.play_seconds, tel, 'samples.json')
        stages.record(stage, True, ' '.join(f'{k} PT {v.get("ticks")}' for k, v in final.items()))

        if shared is not None:
            stage = 'game-save'
            summary['saved'] = size = lan_game.save_game(host, shared)
            stages.record(stage, True, f'{shared.name} ({size} bytes)')

        if not a.no_return:
            stage = 'game-return'
            summary['returned'] = both_back()
            stages.record(stage, True)

            stage = 'game-again'
            host_game(a.game_name + 'b')
            join_game()
            if shared is not None:
                stage = 'game-file'
                # the joiner's own copy of the save gone: it holds the file only by fetching the share
                joiner_shared.unlink(missing_ok=True)
                summary['file'] = share_saved_game()
                stages.record(stage, True, f'{shared.name} ({shared.stat().st_size} bytes) at both ends')
                stage = 'game-again'
                shared.unlink()   # the launch writes it again from the lobby's bytes
            tel2 = launch(2)
            if shared is not None:
                # both ends write the lobby's bytes at the launch: the joiner's copy only from the share
                for path in (shared, joiner_shared):
                    if not path.is_file():
                        raise RuntimeError(f'the launch did not write {path} from the lobby\'s file')
                if joiner_shared.read_bytes() != shared.read_bytes():
                    raise RuntimeError(f'{joiner_shared} is not the host\'s {shared.name}')
            final2 = play(a.again_seconds, tel2, 'samples-again.json')
            summary['again'] = dict(start=tel2, final=final2)
            stages.record(stage, True, ' '.join(f'{k} PT {v.get("ticks")}' for k, v in final2.items()))

            stage = 'game-logout'
            both_back()
            host_game(a.game_name + 'c')
            join_game()
            log_out(joiner, 'ws_logout')
            wait_net(host, lambda s: s['staging'] == 1, 'the joiner gone, the host still in its game', 30)
            host.iced_widget('ws_launch', 'the host\'s game room')
            sign_in(joiner, GAME_PLAYERS[1])
            wait_net(joiner, lambda s: s['room'] == 1, 'the joiner in the room again', 60)
            join_game()
            host.iclick('ws_lobby', 'the lobby over the game')
            log_out(host, 'lobby_logout')
            wait_net(joiner, lambda s: s['staging'] == 0 and s['signedin'] == 1, 'the joiner out of the ended game', 30)
            joiner.iced_widget('lobby_chat_input', 'the lobby at the joiner')
            time.sleep(1)
            joiner.capture('internet-host-gone')
            stages.record(stage, True)
    except StageFailed:
        raise
    except Exception as error:   # noqa: BLE001 (the stage's failure, whatever raised it)
        stages.record(stage, False, str(error))
    finally:
        for g in ends:
            g.stop()
        try:
            fixture_driver.copy_game_logs(fixture_game.STAGE, out)
            if joiner_stage is not None:
                (out / 'joiner').mkdir(exist_ok=True)
                fixture_driver.copy_game_logs(joiner_stage, out / 'joiner')   # (both name a log by the second)
        except OSError as error:
            summary['game_log_error'] = str(error)
        summary['log'] = sum((g.log_lines for g in ends), [])
    fixture_driver.fail_on_exit(summary, ends)
    if summary.get('error'):
        stages.record('game-exit', False, summary['error'])


def exercise(a):
    out = pathlib.Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    summary = dict(exercise='internet-game', started=time.strftime('%Y-%m-%d %H:%M:%S'), result='FAIL',
                   with_game=a.with_game, slot=a.slot)
    stages = Stages(summary)
    server = None
    try:
        if not a.no_build:
            lobby_server.build()
        server = lobby_server.LobbyServer(out, slot=a.slot, port=a.port, server_exe=a.server_exe)
        try:
            server.start()
        except Exception as error:   # noqa: BLE001
            stages.record('server', False, str(error))
        summary['server'] = server.url
        stages.record('server', True, server.url)
        run_bots(a, server, out, stages, summary)
        if a.with_game:
            run_game(a, server, out, stages, summary)
        summary['result'] = 'PASS'
    except StageFailed as failed:
        summary['failed'] = failed.stage
    finally:
        if server is not None:
            server.stop()
        (out / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    return summary


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0], formatter_class=argparse.RawDescriptionHelpFormatter,
                                 epilog=__doc__.split('\n', 2)[2])
    ap.add_argument('--slot', type=int, help='the harness slot (default EE_HARNESS_SLOT; tools/harness/slot.py)')
    ap.add_argument('--out', help='the evidence directory (default build/internet_game/<time>[-s<K>])')
    ap.add_argument('--port', type=int, help='the lobby service\'s port (default 37080 + 16 (K + 1))')
    ap.add_argument('--no-build', action='store_true', help='use the built ee-lobby-server and ee-lobby-bot')
    ap.add_argument('--server-exe', type=pathlib.Path, help='ee-lobby-server (default: the cargo target\'s)')
    ap.add_argument('--bot-exe', type=pathlib.Path, help='ee-lobby-bot (default: the cargo target\'s)')
    ap.add_argument('--relay-bytes', type=int, default=256 * 1024, help='bytes per relay stream (default 256 KiB)')
    ap.add_argument('--step-timeout', type=float, default=30, help='seconds a bot waits in any one step')
    ap.add_argument('--timeout', type=float, default=300, help='seconds the bots may take in all')
    ap.add_argument('--with-game', action='store_true', help='also the game stages (two game instances)')
    ap.add_argument('--exe', type=pathlib.Path, help='the game (with --with-game; default: fixture_game\'s)')
    ap.add_argument('--data', help='the unified open data tree to stage (with --with-game)')
    ap.add_argument('--config', action='append', default=[], help='block.key=VALUE in the fresh config.yaml')
    ap.add_argument('--play-seconds', type=float, default=60, help='wall seconds of play (with --with-game)')
    ap.add_argument('--no-return', action='store_true',
                    help='stop after the play (no game-return, game-again, game-logout)')
    ap.add_argument('--again-seconds', type=float, default=20, help='wall seconds of the second game\'s play')
    ap.add_argument('--share-file', choices=('saved',), help='the host saves the first game and the second plays '
                    'it, shared in the staging room (game-save, game-file; with --with-game)')
    a = ap.parse_args()
    if a.share_file and (not a.with_game or a.no_return):
        ap.error('--share-file needs --with-game and the second game (no --no-return)')
    a.slot = harness_slot.current(a.slot)
    if a.out is None:
        a.out = str(ROOT / 'build' / 'internet_game' / (time.strftime('%Y%m%d-%H%M%S') + harness_slot.suffix(a.slot)))
    a.bot_exe = a.bot_exe or lobby_server.binary('ee-lobby-bot')
    a.game_name = f'inettest{"" if a.slot is None else a.slot}'
    if a.with_game:
        import fixture_game
        a.exe = (a.exe or fixture_game.default_exe()).resolve()
        if not a.exe.exists():
            ap.error(f'{a.exe} does not exist')
        a.time_factor = a.seed = a.pt_rate = None
        a.extra_env = {}
        a.no_render = False
        a.render_key_ms = 1000
        a.out_kind = 'internet_game'
        fixture_game.use_slot(a)
    summary = exercise(a)
    print(f'EVIDENCE {pathlib.Path(a.out).resolve()}', flush=True)
    line = f'RESULT {summary["result"]} internet-game'
    if summary['result'] != 'PASS':
        line += f' {summary.get("failed", "?")}'
    print(line, flush=True)
    return 0 if summary['result'] == 'PASS' else 1


if __name__ == '__main__':
    sys.exit(main())
