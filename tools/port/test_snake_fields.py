"""Tests of snake_fields.py: python -I tools/port/test_snake_fields.py"""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import snake_fields as sf  # noqa: E402


class Names(unittest.TestCase):
    def test_the_rule(self):
        for old, new in {'mPlayerID': 'player_id', 'mUIScale': 'ui_scale', 'mPlayerIDs': 'player_ids', 'mX': 'x',
                         'mMaxPTsPerSecond': 'max_pts_per_second', 'mF1955F4': 'f1955f4', 'mB0A': 'b0a',
                         'mEffect09C': 'effect09c', 'mIntValue1Max': 'int_value1_max', 'mGraphicEffectID1':
                         'graphic_effect_id1', 'mTileX': 'tile_x', 'mType': 'kind'}.items():
            self.assertEqual(sf.new_name(old), new)


class Texts(unittest.TestCase):
    def test_structs_are_found_with_their_old_fields(self):
        text = "struct A<'a> { pub mID: u32, b: fn(mNo: u8) -> [u8; 2], #[x] mName: Option<&'a str> } struct B(u8);"
        self.assertEqual([(name, fields, [old for _, old in places]) for name, fields, places in sf.structs(text)],
                         [('A', ['mID', 'b', 'mName'], ['mID', 'mName'])])

    def test_quotes_and_strings_stay(self):
        text = ('// `mID`, mID, `mUnit->mID`, a->mID, `EEUnit::mID`, `Unit::mID`\nlet a = "mID";\n'
                "let c = ('\\'', '\"', x.mID);\n")
        files = {'a.rs': text}
        sf.rename_the_rest(files, {'mID'}, {('Unit', 'mID')})
        self.assertEqual(files['a.rs'], '// `id`, id, `mUnit->mID`, a->mID, `EEUnit::mID`, `Unit::id`\n'
                         'let a = "mID";\n' + "let c = ('\\'', '\"', x.id);\n")

    def test_a_file_has_one_name(self):
        span = {'is_primary': True, 'byte_start': 1, 'byte_end': 4, 'line_start': 1, 'expansion': None}
        names = ('crates/ee_sim/examples/support/physics.rs', 'crates/ee_sim/tests/../examples/support/physics.rs')
        found = {place for name in names for place in sf.places_in({'spans': [{**span, 'file_name': name}]})}
        self.assertEqual(found, {(names[0], 1, 4, 1)})

    def test_a_column_of_a_table_stays(self):
        files = {'a.rs': '// `dbuiback`: `mTexture`\n// `mTexture`\n/* dbmusic.csv mTexture\nmTexture */\n'}
        sf.rename_the_rest(files, {'mTexture'}, set())
        self.assertEqual(files['a.rs'],
                         '// `dbuiback`: `mTexture`\n// `texture`\n/* dbmusic.csv mTexture\ntexture */\n')

    def test_a_field_named_as_its_value_is_written_once(self):
        text = 'let A { id: id, name: ref name, x: y } = A { id: id, name: name.x, x: x };'
        self.assertEqual(sf.shorten('', text, {'id', 'name', 'x'}),
                         'let A { id, ref name, x: y } = A { id, name: name.x, x };')

    def test_only_names_and_line_breaks_may_differ(self):
        old = "#[allow(non_snake_case, dead_code)]\nstruct A { mID: u8 }\nfn f(id: u8) -> A { A { mID: id } } // `mID` \n"
        new = '#[allow(dead_code)]\nstruct A {\n    id: u8,\n}\nfn f(id: u8) -> A {\n    A { id }\n} // `id`\n'
        self.assertEqual(sf.meaning(old), sf.meaning(new))
        for other in (new.replace('u8,', 'u16,'), new.replace('dead_code', 'unused'), new.replace('`id`', '`it`'),
                      new.replace('A { id }', 'A { id: 1 }'), old + 'const B: &str = "mID";'):
            self.assertNotEqual(sf.meaning(old), sf.meaning(other))
        self.assertNotEqual(sf.meaning('"mID"'), sf.meaning('"id"'))


class Functions(unittest.TestCase):
    def test_a_name_that_stands_by_itself(self):
        for text, alone in (('x.load(); a::load(); Self::load()', False), ('let load = 1;', True),
                            ('fn load() {}', True), ('use a::load;', True), ('use a::{b, load}; x::load()', True),
                            ('use a::load::b;', False), ('load::<u8>()', True), ('// load\n"load"', False)):
            self.assertEqual(sf.stands_alone(text, 'load'), alone, text)

    def test_the_order_of_imports_does_not_count(self):
        sf.know_functions('# all\nee_sim ee_units_map_load map_load')
        old = 'use a::{ee_units_map_load, get};\npub use b::c;\nuse a::z;\n// use of ee_units_map_load; b a\nfn f() {}'
        new = 'use a::{get, map_load};\nuse a::z;\npub use b::c;\n// use of map_load; b a\nfn f() {}'
        self.assertEqual(sf.meaning(old), sf.meaning(new))
        for other in (new.replace('a::z', 'a::y'), new.replace('b a', 'a b'), new.replace('pub use', 'use'),
                      new.replace('fn f', 'pub fn f')):
            self.assertNotEqual(sf.meaning(old), sf.meaning(other))


class Allowances(unittest.TestCase):
    def test_the_nearest_one_that_covers_a_line(self):
        own, item = '#![allow(non_snake_case)]\n', '#[allow(dead_code)]\n#[allow(non_snake_case)]\n'
        before = {'crates/a/src/lib.rs': own, 'crates/a/src/x.rs': own, 'crates/a/src/y/mod.rs': item}
        for path, found in {'crates/a/src/x.rs': [('crates/a/src/x.rs', 0)],
                            'crates/a/src/x/z.rs': [('crates/a/src/x.rs', 0)],
                            'crates/a/src/y/mod.rs': [('crates/a/src/y/mod.rs', 1)],
                            'crates/a/src/y/z.rs': [('crates/a/src/lib.rs', 0)],
                            'crates/b/tests/t.rs': []}.items():
            self.assertEqual(sf.covering(before, path, 1), found, path)


if __name__ == '__main__':
    unittest.main()
