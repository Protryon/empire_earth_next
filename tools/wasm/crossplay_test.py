"""Play a private game between the normal desktop Iced window and a real browser.

Run with the same game build and data as the site. Both sides use temporary
guests. No lobby accounts, email, manual steps or saved credentials needed.
"""
import argparse
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import time
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / 'tools/harness'))
import fixture_game  # noqa: E402
import internet_game  # noqa: E402
import lan_game  # noqa: E402


class Desktop(lan_game.End):
    def note(self, text):
        # The normal fixture logs every typed character, including a game key.
        super().note(text.split(": typed ", 1)[0] if text.startswith("ICED private game:") else text)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('url')
    parser.add_argument('--exe', type=Path, default=fixture_game.default_exe())
    parser.add_argument('--data')
    parser.add_argument('--slot', type=int)
    parser.add_argument('--out', type=Path)
    parser.add_argument('--native-host', action='store_true')
    parser.add_argument('--ai-players', type=int, choices=range(15), default=0,
                        help='with --native-host, fill up to 14 more seats with computer players')
    parser.set_defaults(time_factor=None, seed=None, pt_rate=None, no_render=False, timeout=300, out_kind='crossplay')
    a = parser.parse_args()
    if a.ai_players and not a.native_host:
        parser.error('--ai-players needs --native-host')
    fixture_game.use_slot(a)
    a.config = ['audio.music.enabled=false']
    if urlsplit(a.url).hostname in ('localhost', '127.0.0.1'):
        a.config.extend([f'lobby.server={a.url}', 'lobby.allow_insecure_loopback=true'])
    out = Path(a.out).resolve()
    out.mkdir(parents=True)
    fixture_game.stage(a, fixture_game.data_tree(a))
    name = 'Duel ' + secrets.token_hex(4)
    nickname = 'Local' + secrets.token_hex(3)
    password = secrets.token_hex(5)
    params = dict(name=name, password=password, nickname=nickname, host=not a.native_host, computers=a.ai_players)
    proc = subprocess.Popen(['node', HERE / 'client/crossplay-test.cjs', a.url, out], stdin=subprocess.PIPE,
                            env=dict(os.environ, NODE_PATH=str(ROOT / 'build/wasm-tools/node_modules'),
                                     PLAYWRIGHT_BROWSERS_PATH=str(ROOT / 'build/wasm-tools/browsers')))
    proc.stdin.write(json.dumps(params).encode())
    proc.stdin.close()
    game = Desktop(a, out, 'desktop')

    def until(check, what, timeout=90):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            game.check_alive()
            if proc.poll() not in (None, 0):
                raise RuntimeError('Browser stopped')
            if value := check():
                return value
            time.sleep(.2)
        raise RuntimeError(f'Timeout waiting for {what}')

    def lobby(check):
        return until(lambda: check(internet_game.parse_lobbynet(game.raw()) or {}), 'lobby')

    def receive(key):
        file = out / (key + '.json')
        until(file.is_file, key)
        return json.loads(file.read_text())

    def send(key):
        file = out / (key + '.json')
        temp = file.with_suffix('.tmp')
        temp.write_text('true')
        temp.rename(file)

    def click(key):
        game.iclick(key, key, 30)

    def press(letter):
        form = game.state()['iced_top_form']
        game.iced_verdict(game.command(f'itype {form} {ord(letter)}'), 'iced-typed', letter)

    def frame(check):
        def current():
            for line in game.raw().splitlines():
                if line.startswith('crossplay '):
                    _, paused, data = line.split(' ', 2)
                    state, _ = json.JSONDecoder().raw_decode(data)
                    state['paused'] = paused == '1'
                    return state if check(state) else None
        return until(current, 'desktop game')

    def compare(desktop, browser):
        for key in ('pt', 'checksum', 'inputs'):
            assert desktop[key] == browser[key], (key, desktop[key], browser[key])
        print(f"PASS in sync at PT {desktop['pt']} after {desktop['inputs']} inputs", flush=True)

    try:
        lan_game.open_lobby(game)
        game.itype('lobby_login_username', nickname, 'nickname')
        click('lobby_login_guest')
        lobby(lambda s: s.get('room') == 1)
        if a.native_host:
            click('lobby_game_host')
            game.itype('lobby_create_name', name, 'title')
            click('lobby_create_password_mode')
            game.itype('lobby_create_password', password, 'private game')
            click('lobby_create_crossplay')
            click('lobby_create_ok')
            lobby(lambda s: s.get('staging') == 1)
            if a.ai_players:
                # Leave slot two for the browser. Require a live colour control
                # for every added computer before inviting the second player.
                game.ichoose('ws_map_size', 4, 'Huge map')
                rows = lan_game.computer_menu_rows()
                for seat in range(2, a.ai_players + 2):
                    if seat == 8:
                        click('ws_players_9_16')
                    lan_game.choose_mp_row(game, f'slot_kind_{seat}', rows, 0, 1)
                    game.iced_widget(f'ws_slot_color_{seat}', f'active seat {seat+1}', 15)
                if a.ai_players > 6:
                    game.capture('staging-second-page')
                    click('ws_players_1_8')
            send('hosted')
            receive('ready')
            lobby(lambda s: s.get('staging') == 2 and s.get('ready', 0) > 0)
            game.capture('staging')
            click('ws_launch')
        else:
            receive('hosted')
            click('lobby_tab_game')
            click('lobby_game_refresh')
            lobby(lambda s: s.get('games', 0) >= 1)
            if internet_game.parse_lobbynet(game.raw())['games'] != 1:
                raise RuntimeError('Use --native-host when the service lists other games')
            click('lobby_game_0')
            click('lobby_game_join')
            game.itype('lobby_password_input', password, 'private game')
            click('lobby_password_ok')
            lobby(lambda s: s.get('staging') == 2)
            game.capture('staging')
            click('ws_ready')
            send('ready')
        start = frame(lambda s: s['pt'] >= 40)
        assert start['local'] == (1 if a.native_host else 2)
        print('PASS desktop and browser launched into their own seats', flush=True)
        press('h')
        frame(lambda s: (s['selected'] or {}).get('name') == 'Capitol')
        press('c')
        frame(lambda s: s['player']['resources'][0] == start['player']['resources'][0] - 50)
        send('trained')
        paused = receive('paused')
        native = frame(lambda s: s['paused'] and s['pt'] >= paused['pt'])
        compare(native, paused)
        assert native['inputs'] >= 6
        game.capture('paused')
        send('resume')
        if a.ai_players:
            # A defeated player stays in lockstep while other armies fight.
            # After the browser resigns, the remaining human also concedes.
            first = receive('resigned')
            frame(lambda s: not s['result'] and s['pt'] >= first['pt'] + 6)
            click('hud_options')
            click('resign')
            click('ok')
        result = receive('result')
        expected = 'Defeat' if a.ai_players else 'Victory'
        compare(frame(lambda s: s['result'] == expected), result)
        assert result['result'] == 'Defeat'
        game.iced_widget('tab_summary', 'post-game summary', 30)
        game.capture('result')
        click('tab_timeline')
        click('next_graph')
        click('exit')
        game.iced_widget('lobby_logout', 'returned to lobby', 30)
        click('lobby_logout')
        lobby(lambda s: s.get('signedin') == 0)
        assert proc.wait(timeout=60) == 0
        print('PASS guest crossplay, orders, pause, results and return')
    except Exception:
        if game.proc.poll() is None:
            game.capture('error')
        raise
    finally:
        game.stop()
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
