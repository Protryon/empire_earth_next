import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from unit_opcodes import sites


class OpcodeSites(unittest.TestCase):
    def test_arguments_and_locations(self):
        name = "ee_sim/src/units/a.rs"
        text = '''h.op(EE_UNITS_UC_FIRST, 0);
        h.read(
            crate::ops::EE_UNITS_ACT_SECOND);
        // skipped(EE_UNITS_ACT_COMMENT)
        /* skipped(EE_UNITS_ACT_COMMENT) */
        let s = "skipped(EE_UNITS_UC_TEXT)";
        match k { EE_UNITS_UC_FIRST => (), _ => () }
        #[cfg(test)]
        mod tests { fn foo() { h.op(EE_UNITS_ACT_TEST); } }
        '''
        files = [("ee_sim", name, text), ("ee_sim", name.replace("a.rs", "a_tests.rs"), text),
                 ("ee_sim", name.replace("units", "other"), text)]
        self.assertEqual(list(sites(files)), [
            ("UC", name, 1, "EE_UNITS_UC_FIRST"),
            ("ACT", name, 3, "EE_UNITS_ACT_SECOND"),
        ])


if __name__ == "__main__":
    unittest.main()
