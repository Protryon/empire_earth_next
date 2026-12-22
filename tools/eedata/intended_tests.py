"""python -I tools/eedata/intended_tests.py: the intended table changes (no retail data needed)."""
import pathlib
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import intended

DB = HERE.parent.parent / 'data' / 'db'
CHANGE = {'t.csv': [('1,a', '1,b', 'test')]}


class Intended(unittest.TestCase):
    def test_only_the_named_line_changes(self):
        got = intended.apply({'t.csv': b'id\n1,a\n11,a\n', 'u.csv': b'1,a\n'}, CHANGE)
        self.assertEqual(got, {'t.csv': b'id\n1,b\n11,a\n', 'u.csv': b'1,a\n'})

    def test_a_retail_line_that_is_gone_or_doubled_is_an_error(self):
        for text in (b'1,b\n', b'1,a\n1,a\n'):
            with self.assertRaises(ValueError):
                intended.apply({'t.csv': text}, CHANGE)
        with self.assertRaises(ValueError):
            intended.apply({}, CHANGE)

    def test_the_committed_tables_have_every_change(self):
        for name, changes in intended.INTENDED.items():
            lines = (DB / name).read_bytes().replace(b'\r\n', b'\n').split(b'\n')
            for retail, ours, why in changes:
                self.assertEqual((lines.count(ours.encode()), lines.count(retail.encode())), (1, 0), why)


if __name__ == '__main__':
    unittest.main()
