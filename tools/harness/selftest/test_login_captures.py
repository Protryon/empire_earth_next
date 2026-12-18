"""The lobby comparison exercises a disconnected server and recovers through the actual Retry button."""

import http.client
import json
from pathlib import Path
import sys
import threading
import unittest
from unittest.mock import Mock, patch
from urllib.parse import urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import lan_game


class LoginCaptures(unittest.TestCase):
    def test_only_anonymous_server_info_is_available_during_retry(self):
        with lan_game.lobby_info_fixture() as (url, available, answered):
            server = urlsplit(url)
            self.assertEqual(server.hostname, '127.0.0.1')

            def request(path):
                connection = http.client.HTTPConnection(server.hostname, server.port, timeout=3)
                try:
                    connection.request('GET', path)
                    response = connection.getresponse()
                    return response.status, response.read()
                finally:
                    connection.close()

            with self.assertRaises(http.client.RemoteDisconnected):
                request('/v1/info')
            self.assertFalse(answered.is_set())
            available.set()
            self.assertEqual(request('/v1/accounts/me')[0], 404)
            self.assertFalse(answered.is_set())
            status, data = request('/v1/info')
            self.assertEqual(status, 200)
            self.assertEqual(json.loads(data)['apiVersion'], '1')
            self.assertTrue(answered.wait(2))
            available.clear()
            with self.assertRaises(http.client.RemoteDisconnected):
                request('/v1/info')

    def test_lan_dialog_is_not_ready_until_its_widgets_are_listed(self):
        host = Mock()
        def wait(check, what, timeout):
            kind = 'lan_name' if 'name' in what else 'lan_port'
            state = dict(lobby_dialog=kind)
            raw = f'lobbyview subview lan dialog {kind}\n'
            host.raw.return_value = raw
            self.assertFalse(check(state))
            host.raw.return_value += ''.join(f'iced {i} {key}\n'
                                             for i, key in enumerate(lan_game.LOBBY_VIEW_KEYS[kind]))
            self.assertTrue(check(state))
        host.wait_lobby.side_effect = wait
        with patch.object(lan_game, 'close_lobby_dialog'), patch.object(lan_game.fixture_game, 'wait_iced_synced'):
            lan_game.capture_lan_name_port(host)
        self.assertEqual(host.wait_lobby.call_count, 2)
        self.assertEqual([c.args[0] for c in host.capture.call_args_list], ['dialog-lan-name', 'dialog-lan-port'])

    def test_no_account_submission_and_joiner_remains_offline(self):
        host = Mock()
        available, answered = threading.Event(), threading.Event()

        def click(key, *args):
            if key == 'lobby_login_retry':
                self.assertTrue(available.is_set())
                answered.set()
        host.iclick.side_effect = click
        with patch.object(lan_game, 'open_lobby') as open_lobby, patch.object(lan_game.fixture_game, 'wait_iced_synced'):
            lan_game.open_lan_screen(host, (available, answered))
        open_lobby.assert_called_once_with(host, offline=True)
        self.assertEqual([c.args[0] for c in host.iclick.call_args_list],
                         ['lobby_login_retry', 'lobby_login_create', 'lobby_tab_lan'])
        self.assertEqual([c.args[0] for c in host.capture.call_args_list],
                         ['internet-login', 'internet-create-account', 'lan-screen'])
        self.assertFalse(available.is_set())
