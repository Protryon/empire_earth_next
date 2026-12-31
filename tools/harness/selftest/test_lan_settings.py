"""Exercise the actual host controls against a simulated LAN settings acknowledgment."""

from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import lan_game


class LanSettings(unittest.TestCase):
    # Widget bounds from a 1024x768 room. The two long lists open above their controls.
    rows = dict(map_size=(39, 450, 123, 508), resources=(39, 526, 123, 561), unit_limit=(39, 564, 123, 229),
                epoch_end=(228, 450, 312, 414), variant=(228, 488, 312, 546), wonders=(228, 526, 312, 630))

    def host(self):
        host = Mock()
        host.raw.return_value = 'window 1024 768\n'
        widgets = {i: dict(key='ws_' + k, rect=(float(x), float(y), 169.0, 23.0)) for i, (k, (x, y, _, _)) in enumerate(self.rows.items())}
        host.state.return_value = dict(form=12, iced_top_form=30, iced=widgets)
        return host

    @patch.object(lan_game.fixture_game, 'lclick')
    @patch.object(lan_game.fixture_game, 'wait_iced_synced')
    def test_stage_original_match_from_service_defaults(self, synced, pick):
        state = lan_game.parse_lannet('lannet protocol lobby page 1 staging 1 map_size 2 resources 1 '
                                     'unit_limit 400 epoch_end 13 variant 1 wonders 0')
        host = self.host()
        pending = []

        def click(widget, label):
            self.assertFalse(pending)
            pending.append(widget.removeprefix('ws_'))

        def choose(game, form, x, y, label):
            self.assertIs(game, host)
            self.assertEqual(form, 12)
            self.assertEqual((x, y), self.rows[pending[0]][2:])

        def wait(predicate, what, timeout):
            if pending:
                self.assertEqual(pick.call_count, host.iclick.call_count)
                self.assertFalse(predicate(state))
                key = pending.pop()
                state[key] = lan_game.MP_SETTINGS[key]
            self.assertTrue(predicate(state))
            return state.copy()

        host.iclick.side_effect = click
        pick.side_effect = choose
        host.wait_net.side_effect = wait
        lan_game.configure_mp_capture(host)
        self.assertEqual(host.iclick.call_count, 6)
        self.assertEqual(pick.call_count, 6)
        self.assertEqual(synced.call_count, 13)
        self.assertEqual(state, dict(protocol='lobby', page=1, staging=1, map_size=1, resources=0,
                                     unit_limit=500, epoch_end=14, variant=2, wonders=3))
        host.iclick.reset_mock()
        pick.reset_mock()
        lan_game.configure_mp_capture(host)
        host.iclick.assert_not_called()
        pick.assert_not_called()

    @patch.object(lan_game.fixture_game, 'lclick')
    @patch.object(lan_game.fixture_game, 'wait_iced_synced')
    def test_wrong_row_does_not_acknowledge_the_setting(self, synced, pick):
        host = self.host()
        initial = dict(lan_game.MP_SETTINGS, map_size=2)

        def wait(predicate, what, timeout):
            if not pick.called:
                return initial
            self.assertFalse(predicate(dict(initial, map_size=3)))
            raise RuntimeError('missing target')

        host.wait_net.side_effect = wait
        with self.assertRaisesRegex(RuntimeError, 'missing target'):
            lan_game.configure_mp_capture(host)
        host.capture.assert_not_called()

    @patch.object(lan_game.fixture_game, 'lclick')
    @patch.object(lan_game.fixture_game, 'wait_iced_synced')
    def test_unit_limit_reopens_at_each_selected_row_from_default_and_maximum(self, synced, pick):
        # The last page shows 24 rows, then each click advances half a page.
        for initial, pages in [(2000, [1400, 800]), (10000, list(range(8850, 1000, -600)))]:
            with self.subTest(initial=initial):
                host = self.host()
                pick.reset_mock()
                limits = iter([initial, *pages, 500, 500])

                def wait(predicate, what, timeout):
                    state = dict(lan_game.MP_SETTINGS, unit_limit=next(limits))
                    self.assertTrue(predicate(state), what)
                    return state

                host.wait_net.side_effect = wait
                lan_game.configure_mp_capture(host)
                coords = [c.args[2:4] for c in pick.call_args_list]
                self.assertEqual(coords, [(123, 22)] * len(pages) + [(123, 229)])
                self.assertEqual(host.iclick.call_count, len(pages) + 1)

    def test_scroll_offset_follows_a_selection_near_the_end(self):
        # Only 20 rows fit above this control, so the last four push the first four out.
        rect = (100, 462, 168, 23)
        self.assertEqual(lan_game.mp_row_center(rect, 600, 24, 23, 9), (184, 127))
        with self.assertRaisesRegex(RuntimeError, 'outside visible rows'):
            lan_game.mp_row_center(rect, 600, 24, 23, 0)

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


class StartingCitizens(unittest.TestCase):
    def test_first_sample_of_each_slot_at_both_ends(self):
        with TemporaryDirectory() as directory:
            out = Path(directory)

            def log(local, count=8, time=34):
                lines = [f'EE-GAME 0 p0 start seed=17 local={local}']
                for i, n in enumerate((12, 7, count, 5), 1):
                    lines.append(f'EE-GAME {time} p{i} sample epoch=0 citizens={n} boats=0')
                lines.append('EE-GAME 68 p3 sample epoch=0 citizens=8 boats=0')
                (out / f'game-{local}.log').write_text('\n'.join(lines))

            log(1)
            with self.assertRaisesRegex(RuntimeError, 'both ends'):
                lan_game.check_starting_citizens(out, {})
            log(2, count=5)
            with self.assertRaisesRegex(RuntimeError, 'both ends'):
                lan_game.check_starting_citizens(out, {})
            log(2, time=1000)
            with self.assertRaisesRegex(RuntimeError, 'both ends'):
                lan_game.check_starting_citizens(out, {})
            log(2)
            summary = {}
            lan_game.check_starting_citizens(out, summary)
            self.assertEqual(summary['starting_citizens'], {'1': (12, 7, 8, 5), '2': (12, 7, 8, 5)})
