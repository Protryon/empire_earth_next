"""Route the LAN cinematic fixture's real key press to the topmost form."""
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import lan_game


@patch.object(lan_game.fixture_driver, 'focus_game')
@patch.object(lan_game.fixture_driver, 'hold_key')
class CinematicKey(unittest.TestCase):
    def test_hud_and_its_ok_notice_receive_both_keys(self, hold, focus):
        self.assertEqual(lan_game.fixture_driver.DIK['f1'], 0x3b)
        player = Mock()
        for form in (lan_game.GAME, 0xfffffffe):
            player.state.return_value = dict(form=form)
            player.raw.return_value = 'modal_dialog mode message\niced 0 ok 451 465 122 26\n'
            for key in ('escape', 'f1'):
                lan_game.cinematic_key(player, key)
                focus.assert_called_with(player, take=True)
                hold.assert_called_with(player, form, key, 150)

    def test_unrelated_dialog_fails_the_exercise(self, hold, focus):
        player = Mock()
        player.state.return_value = dict(form=0xfffffffe)
        player.raw.return_value = 'modal_dialog mode question\niced 0 ok 1 2 3 4\niced 1 no 5 6 7 8\n'
        with self.assertRaisesRegex(RuntimeError, 'expected the HUD'):
            lan_game.cinematic_key(player, 'escape')
        hold.assert_not_called()
