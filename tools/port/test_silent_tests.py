"""Run directly with python -I tools/port/test_silent_tests.py."""
from pathlib import Path
import runpy
import tempfile
import unittest

survey = runpy.run_path(str(Path(__file__).with_name('silent_tests.py')))['survey']


def surveyed(files):
    """The survey of a crate with `files`"""
    with tempfile.TemporaryDirectory() as folder:
        for path, text in {'Cargo.toml': '[package]\nname = "a"\n', 'src/lib.rs': '', **files}.items():
            path = Path(folder, 'crates/a', path)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding='utf-8')
        return survey(Path(folder))


def result(files):
    """({names of the tests that run}, {name: why it does not}) of a crate with `files`"""
    tree = surveyed(files)
    return {test.name for test in tree.running}, {test.name: why for test, why in tree.silent.items()}


def test(name):
    return f'#[test]\nfn {name}() {{}}\n'


class SilentTests(unittest.TestCase):
    def test_a_module_that_test_builds_leave_out_silences_every_test_below_it(self):
        running, silent = result({
            'src/lib.rs': test('top') + '#[cfg(not(test))]\npub mod game;\n#[cfg(all(unix, not(any(test, windows))))]\n'
                                        'mod inner { mod deep { ' + test('deep') + '} }',
            'src/game.rs': '#[path = "game_part.rs"] mod part;',
            'src/game_part.rs': '#[cfg(test)] mod tests { ' + test('part') + '}',
        })
        self.assertEqual(running, {'top'})
        self.assertEqual(silent['part'], 'crates/a/src/lib.rs:4 has cfg(not(test))')
        self.assertIn('not(any(test,windows))', silent['deep'])

    def test_a_file_can_leave_itself_out(self):
        running, silent = result({'src/lib.rs': 'mod a; mod b;', 'src/a.rs': '#![cfg(not(test))]\n' + test('a'),
                                  'src/b/mod.rs': 'mod c;', 'src/b/c.rs': test('c')})
        self.assertEqual((running, set(silent)), ({'c'}, {'a'}))

    def test_one_way_to_run_is_enough(self):
        files = {'src/lib.rs': '#[cfg(not(test))] mod a;\n#[cfg(test)] #[path = "a.rs"] mod again;',
                 'src/a.rs': test('a')}
        self.assertEqual(result(files), ({'a'}, {}))

    def test_other_conditions_and_ignored_tests_pass(self):
        files = {'src/lib.rs': '#[cfg(windows)] mod w { ' + test('w') + '}\n#[cfg(not(feature = "x"))]\n' + test('x')
                               + '#[ignore]\n#[tokio::test(flavor = "current_thread")]\nasync fn slow() {}'}
        self.assertEqual(result(files), ({'w', 'x', 'slow'}, {}))

    def test_examples_and_benches_run_only_when_asked_to(self):
        files = {'examples/a.rs': 'mod support;', 'examples/support/mod.rs': test('a'), 'benches/b.rs': test('b'),
                 'tests/t.rs': test('t'), 'src/bin/tool.rs': test('tool')}
        running, silent = result(files)
        self.assertEqual((running, set(silent)), ({'t', 'tool'}, {'a', 'b'}))
        files['Cargo.toml'] = '[package]\nname = "a"\n[[example]]\nname = "a"\ntest = true\n'
        self.assertEqual(result(files)[0], {'t', 'tool', 'a'})

    def test_a_file_without_a_module_is_found(self):
        self.assertEqual(result({'src/lost.rs': test('lost')})[1], {'lost': 'no target has this file'})
        files = {'src/lib.rs': '// include!("lost.rs")\nmod a;', 'src/a.rs': '', 'src/lost.rs': 'mod below;',
                 'src/below.rs': '', 'build.rs': '#[path = "made/part.rs"] mod part;', 'made/part.rs': test('part')}
        tree = surveyed(files)
        self.assertEqual(tree.lost, ['crates/a/src/below.rs', 'crates/a/src/lost.rs'])
        self.assertEqual([test.name for test in tree.silent], ['part'])

    def test_an_included_file_belongs_to_the_module_around_it(self):
        files = {'src/lib.rs': 'include!("names.rs");\nfn f() { let x = include!("table.rs"); }\n'
                               'include!(concat!(env!("OUT_DIR"), "/made.rs"));',
                 'src/names.rs': test('named'), 'src/table.rs': '[1, 2]'}
        tree = surveyed(files)
        self.assertEqual(({test.name for test in tree.running}, tree.lost), ({'named'}, []))

    def test_literals_comments_and_macros_do_not_end_a_file(self):
        source = '''
            macro_rules! table { ($x:ident) => { static $x: u8 = 0 } }
            const A: &str = "}"; const B: char = '{'; const C: &[u8] = br#"}" { "#; /* { /* } */ */
            fn f<'a>(x: &'a [u8; 4]) -> &'a [u8] { const D: u8 = b'\\''; x } // }
            impl X { const E: X = X { a: 1 }; ''' + test('method') + '}\n'
        self.assertEqual(result({'src/lib.rs': source + 'mod z;', 'src/z.rs': test('z')}), ({'method', 'z'}, {}))


if __name__ == '__main__':
    unittest.main()
