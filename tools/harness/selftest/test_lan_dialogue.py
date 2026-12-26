"""The LAN scenarios and voice probe need no game files for these checks."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock
import wave

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import lan_dialogue as dialogue


class Dialogue(unittest.TestCase):
    def test_all_effect_references_exist_and_the_last_order_ends_each_trigger(self):
        for case in dialogue.CASES:
            triggers, effects = dialogue.script(case)
            for trigger in triggers:
                entries = trigger['effs']
                self.assertEqual([op for _, op, _ in entries], [1] * (len(entries) - 1) + [0])
                for _, _, index in entries:
                    self.assertGreater(index, 0)
                    self.assertEqual(effects[index - 1]['mID'], index)

    def test_voice_plays_the_last_effect_from_the_third_packet(self):
        triggers, effects = dialogue.script('voice')
        speech = [e for e in effects if e['mFileName'] != dialogue.scn.EMPTY]
        self.assertEqual(len(speech), 130)
        self.assertEqual(triggers[0]['effs'][1][2], speech[-1]['mID'])

    def test_losing_the_host_cannot_discard_the_second_cinematic(self):
        triggers, effects = dialogue.script('migration')
        scenes = [t for t in triggers if t['mIsInCinematic']]
        self.assertEqual(len(scenes), 2)
        self.assertEqual(scenes[0]['mConditionDuration'], 0)
        # EndCinematic drops all scheduled cinematic actions. A delay on
        # the second scene's effects alone would lose the next start.
        self.assertEqual(scenes[1]['mConditionDuration'], dialogue.SECOND_SCENE)
        for scene in scenes:
            start, line, end = [effects[i - 1] for _, _, i in scene['effs']]
            self.assertEqual((start['mGameAction'], end['mGameAction']), (4, 5))
            self.assertEqual(line['mMessagePlayer'], dialogue.EVERYONE)
            self.assertGreater(line['mDuration'], dialogue.SECOND_SCENE)

    def test_host_only_recording_leaves_existing_files_intact(self):
        with TemporaryDirectory() as temp:
            host, guest = Path(temp) / 'host', Path(temp) / 'guest'
            rel = Path('Data/Sounds') / dialogue.VOICE
            for root in (host, guest):
                (root / rel).parent.mkdir(parents=True)
            dialogue.stage_voice(host, guest)
            self.assertFalse((guest / rel).exists())
            with wave.open(str(host / rel)) as sound:
                self.assertEqual(sound.getnframes(), 7 * sound.getframerate())
            with self.assertRaises(FileExistsError):
                dialogue.stage_voice(host, guest)
            (guest / rel).write_bytes(b'preexisting')
            with self.assertRaises(RuntimeError):
                dialogue.stage_voice(host, guest)
            self.assertEqual((guest / rel).read_bytes(), b'preexisting')

    def test_equal_ticks_alone_cannot_pass_a_voice_measured_as_zero(self):
        end = Mock(label='host')
        end.wait.return_value = {'telemetry': {'game_ms': 12743}}
        with self.assertRaisesRegex(RuntimeError, 'ended early'):
            dialogue.check_wait([end], 'voice')
        end.wait.return_value = {'telemetry': {'game_ms': 26138}}
        self.assertEqual(dialogue.check_wait([end], 'voice'), {'host': 26138})
