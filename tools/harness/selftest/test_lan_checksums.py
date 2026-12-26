"""The comparison of both LAN ends' checksums names the first tick and fields that differ."""

from pathlib import Path
from types import SimpleNamespace
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import lan_game


def rows(*ticks):
    return [dict(pt=str(pt), rng='00000001', units=units) for pt, units in ticks]


def rows_of(text):
    return [dict(pt=word[:-1], units=word[-1]) for word in text.split()]


class LanChecksums(unittest.TestCase):
    def test_a_half_written_last_line_is_left_out(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'checksums.txt'
            path.write_text('pt=1 rng=0a units=2/0b\npt=2 rn')
            self.assertEqual(lan_game.read_checksums(path), [dict(pt='1', rng='0a', units='2/0b')])

    def test_a_tick_that_waited_counts_once_but_a_change_without_a_tick_stays(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'checksums.txt'
            path.write_text('pt=1 units=a\npt=1 units=a\npt=1 units=b\npt=2 units=b\n')
            self.assertEqual(lan_game.read_checksums(path), rows_of('1a 1b 2b'))

    def test_saved_game_starts_its_own_comparison_after_different_exit_ticks(self):
        with tempfile.TemporaryDirectory() as folder:
            paths = [Path(folder) / label for label in ('host', 'joiner')]
            for path, old in zip(paths, ('pt=1 units=a\npt=2 units=b\n', 'pt=1 units=a\n')):
                path.write_bytes(old.encode('ascii'))
            starts = [path.stat().st_size for path in paths]
            for path in paths:
                with path.open('ab') as file:
                    file.write(b'pt=1 units=a\r\npt=2 units=c\r\npt=')
            rows = [lan_game.read_checksums(path, start) for path, start in zip(paths, starts)]
            self.assertEqual(rows, [rows_of('1a 2c')] * 2)
            self.assertEqual(lan_game.compare_checksums(*rows)['ticks'], 2)

    def test_the_longer_end_is_compared_up_to_the_shorter(self):
        host = rows((1, 'a'), (2, 'b'), (3, 'c'))
        self.assertEqual(lan_game.compare_checksums(host, host[:2]), dict(ticks=2, first=1, last=2, difference=None))

    def test_the_first_difference_is_named(self):
        found = lan_game.compare_checksums(rows((1, 'a'), (2, 'b'), (3, 'c')), rows((1, 'a'), (2, 'x'), (3, 'y')))
        self.assertEqual(found['difference'], dict(pt=2, fields=dict(units=['b', 'x'])))

    def test_a_missing_tick_is_a_difference(self):
        found = lan_game.compare_checksums(rows((1, 'a'), (2, 'a')), rows((1, 'a'), (3, 'a')))
        self.assertEqual(found['difference'], dict(pt=2, fields=dict(pt=['2', '3'])))

    def test_an_end_without_checksums_fails(self):
        with self.assertRaises(RuntimeError):
            lan_game.compare_checksums(rows((1, 'a')), [])


class Survivors(unittest.TestCase):
    def test_only_the_two_surviving_players_need_to_keep_their_seats(self):
        opts = SimpleNamespace(checksums=False)
        seen = {}
        lan_game.check_survivors(opts, (), {2, 3}, dict(role='host', observers=[1, 4]), seen)
        lan_game.check_survivors(opts, (), {2, 3}, dict(role='client', observers=[1, 3]), seen)
        with self.assertRaisesRegex(RuntimeError, 'made surviving players'):
            lan_game.check_survivors(opts, (), {2, 3}, dict(role='host', observers=[1, 3]), seen)
        self.assertEqual(seen['dropped_survivors'], [3])

    def test_peer_removed_after_an_incomplete_turn_shows_the_first_different_input(self):
        with tempfile.TemporaryDirectory() as folder:
            ends = [SimpleNamespace(label=name, out=Path(folder) / name) for name in ('joiner', 'third')]
            for end, count in zip(ends, (4, 0)):
                end.out.mkdir()
                (end.out / 'checksums.txt').write_text(f'pt=705 inputs=0\npt=706 inputs={count}\n')
            seen = {}
            with self.assertRaisesRegex(RuntimeError, 'PT 706.*inputs joiner 4 third 0'):
                lan_game.check_survivors(SimpleNamespace(checksums=True), ends, {2, 3},
                                         dict(role='host', observers=[1, 3]), seen)
            self.assertEqual(seen['dropped_survivors'], [3])
            self.assertEqual(seen['checksums']['last'], 705)


class TicksSince(unittest.TestCase):
    def test_a_late_pause_does_not_hide_the_ticks_before_it(self):
        rows = [(0.0, 100), (1.0, 140), (2.0, 180), (31.5, 1360), (32.3, 1361), (40.0, 1700)]
        self.assertEqual(lan_game.ticks_since(rows, 0.3), 1600)
        self.assertEqual(lan_game.ticks_since(rows, 32.0), 340)

    def test_a_game_that_stands_runs_no_ticks(self):
        self.assertEqual(lan_game.ticks_since([(0.0, 100)], 5.0), 0)
        self.assertEqual(lan_game.ticks_since([(0.0, 100), (2.0, 180)], 5.0), 0)
        self.assertEqual(lan_game.ticks_since([(2.0, 180), (3.0, 220)], 1.0), 40)


if __name__ == '__main__':
    unittest.main()
