"""Check the model-only fixture routes without a game or graphics device."""

import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import fixture_game as fg


def state(form, *keys, command=0):
    return dict(form=form, iced_top_form=form, iced={i: dict(key=k) for i, k in enumerate(keys)}, command=command)


def game(*states, verdict='iced-clicked'):
    g = Mock()
    snapshots = iter(states)

    def wait(predicate, what, timeout):
        st = next(snapshots)
        if not predicate(st):
            raise AssertionError(f'{what} failed at {st}')
        return st

    g.wait.side_effect = wait
    g.command.return_value = 7
    g.verdict.return_value = verdict
    return g


class FixtureRoutes(unittest.TestCase):
    def test_main_menu_uses_key_after_stale_listing(self):
        stale = state(fg.MAIN, 'game_tools')
        stale['iced_top_form'] = fg.EDITORS
        g = game(stale, state(fg.EDITORS, command=7))
        g.state.return_value = state(fg.MAIN, 'single_player', 'game_tools')
        coverage = {}
        with patch.object(fg.time, 'sleep'):
            fg.press(g, coverage, fg.MAIN, 'game_tools', (fg.EDITORS,), 'editors')
        g.command.assert_called_once_with(f'iclick {fg.MAIN} 1')
        self.assertEqual(coverage[str(fg.MAIN)]['clicked'], ['game_tools'])

    def test_missing_widget_never_falls_back_to_control_or_pixel(self):
        for form, key in ((fg.MAIN, 'single_player'), (fg.MESSAGE_BOX, 'no'), (fg.IN_GAME_LOAD, 'cancel'),
                          (fg.LOBBY, 'map_size'), (fg.EDITORS, 'scenario_editor')):
            for keys in ((), ('unexpected',)):
                with self.subTest(form=form, keys=keys):
                    g = game(state(form, *keys))
                    with patch.object(fg.time, 'monotonic', side_effect=[0, 61]):
                        with self.assertRaisesRegex(RuntimeError, key):
                            fg.press(g, {}, form, key, (fg.GAME,), 'missing')
                    g.command.assert_not_called()

    def test_rejected_click_does_not_count_for_coverage(self):
        g = game(state(fg.SETTINGS, 'audio_tab'), verdict='rejected')
        coverage = {}
        with self.assertRaisesRegex(RuntimeError, 'rejected'):
            fg.press(g, coverage, fg.SETTINGS, 'audio_tab', (fg.SETTINGS,), 'audio')
        self.assertFalse(coverage)

    def test_dialog_requires_all_keys(self):
        raw = 'modal_dialog mode question\n'
        self.assertNotEqual(fg.modal_dialog_view(raw), 'modal_dialog:question')
        self.assertNotEqual(fg.modal_dialog_view(raw + 'iced 1 no\n'), 'modal_dialog:question')
        self.assertEqual(fg.modal_dialog_view(raw + 'iced 1 no\niced 2 ok\n'), 'modal_dialog:question')

    def test_map_popup_needs_an_iced_probe_but_editor_can_use_toolkit(self):
        self.assertEqual(fg.editor_combo_view('comboopen 2'), 'combo_open')
        self.assertEqual(fg.combo_open_view('comboopen 2'), 'none')
        self.assertEqual(fg.combo_open_view('iced 2 map_size'), 'combo_closed')
        self.assertEqual(fg.combo_open_view('iced 2 map_size\niced 4 combo_popup'), 'combo_open')

    def test_stale_hud_flag_still_uses_iced_buttons(self):
        a = SimpleNamespace(config=['ui_iced.hud=false'])
        self.assertIn('hud', fg.iced_switches(a))
        g = game(state(fg.GAME, 'hud_options'), state(fg.PAUSE, command=7))
        fg.press(g, {}, fg.GAME, 'hud_options', (fg.PAUSE,), 'pause')
        g.command.assert_called_once_with(f'iclick {fg.GAME} 0')


if __name__ == '__main__':
    unittest.main()
