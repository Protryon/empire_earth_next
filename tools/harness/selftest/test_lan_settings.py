"""Exercise the actual host controls against a simulated LAN settings acknowledgment."""

from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import lan_game


class LanSettings(unittest.TestCase):
    @patch.object(lan_game.fixture_game, 'wait_iced_synced')
    def test_stage_original_match_from_service_defaults(self, synced):
        state = lan_game.parse_lannet('lannet protocol lobby page 1 staging 1 map_size 2 resources 1 '
                                     'unit_limit 400 epoch_end 13 variant 1 wonders 0')
        cycles = dict(map_size=range(6), resources=range(5), unit_limit=range(50, 1201, 50),
                      epoch_end=range(15), variant=range(1, 3), wonders=range(7))
        pending = []
        host = Mock()

        def click(widget, label):
            self.assertFalse(pending)
            pending.append(widget.removeprefix('ws_'))

        def wait(predicate, what, timeout):
            if pending:
                self.assertFalse(predicate(state))
                key = pending.pop()
                values = cycles[key]
                state[key] = values[(values.index(state[key]) + 1) % len(values)]
            self.assertTrue(predicate(state))
            return state.copy()

        host.iclick.side_effect = click
        host.wait_net.side_effect = wait
        lan_game.configure_mp_capture(host)
        self.assertEqual(host.iclick.call_count, 16)
        self.assertEqual(synced.call_count, 17)
        self.assertEqual(state, dict(protocol='lobby', page=1, staging=1, map_size=1, resources=0,
                                     unit_limit=500, epoch_end=14, variant=2, wonders=3))
        host.iclick.reset_mock()
        lan_game.configure_mp_capture(host)
        host.iclick.assert_not_called()

    @patch.object(lan_game.fixture_game, 'wait_iced_synced')
    def test_missing_target_fails_before_capture(self, synced):
        host = Mock()
        host.wait_net.side_effect = [dict(lan_game.MP_SETTINGS, map_size=i) for i in (2, 3, 2)]
        with self.assertRaisesRegex(RuntimeError, 'map_size cycled'):
            lan_game.configure_mp_capture(host)
        host.capture.assert_not_called()

    def test_joiner_waits_for_matching_settings(self):
        joiner = Mock()

        def wait(predicate, what, timeout):
            self.assertFalse(predicate({}))
            self.assertFalse(predicate(dict(lan_game.MP_SETTINGS, unit_limit=400)))
            self.assertTrue(predicate(dict(lan_game.MP_SETTINGS, hosting=0)))

        joiner.wait_net.side_effect = wait
        with patch.object(lan_game.fixture_game, 'wait_iced_synced') as synced:
            lan_game.wait_mp_settings(joiner)
            synced.assert_called_once()
        joiner.iclick.assert_not_called()
