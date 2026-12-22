"""Run directly with python -I tools/port/test_sim_locks.py."""
from pathlib import Path
import runpy
import unittest

sim = runpy.run_path(str(Path(__file__).with_name('sim_locks.py')))
SRC = 'crates/ee_sim/src/'


def names(text, **extra):
    files = [('lib.rs', text), *extra.items()]
    return [(path.removeprefix(SRC), line, name)
            for path, line, name in sim['locks'](((SRC + path, body) for path, body in files))]


class LockTests(unittest.TestCase):
    def test_every_kind_of_lock_is_found(self):
        source = """use parking_lot::{ReentrantMutex, RwLock as Shared};
            struct A(std::sync::Mutex<u8>, std::sync::Condvar, ee_base::ts::ReadWriteLock);
            fn guard() -> ArcRwLockReadGuard<u8> { todo!() }
            type Table = arc_swap::ArcSwap<u8>;"""
        self.assertEqual([name for _, _, name in names(source)], [
            'ReentrantMutex', 'RwLock', 'Mutex', 'Condvar', 'ReadWriteLock', 'ArcRwLockReadGuard',
            'arc_swap', 'ArcSwap'])

    def test_comments_strings_and_cells_are_not_locks(self):
        self.assertEqual(names('// a Mutex\nconst S: &str = "RwLock"; struct A(RefCell<u8>, OnceLock<u8>);'), [])

    def test_test_code_may_lock(self):
        inline = '#[cfg(test)] mod tests { use std::sync::Mutex; }\n#[cfg(not(test))] struct A(Mutex<u8>);'
        self.assertEqual(names(inline), [('lib.rs', 2, 'Mutex')])
        body = 'struct A(Mutex<u8>);'
        self.assertEqual(names('#[cfg(test)] mod fake;', **{'fake.rs': body, 'units/pm_tests.rs': body}), [])
        self.assertEqual(names('mod real;', **{'real.rs': body}), [('real.rs', 1, 'Mutex')])

    def lower(self, base, text):
        prepare, path = sim['prepare'], 'crates/ee_base/src/'
        held = sim['lock_types'](prepare([(path + 'lib.rs', base)]))
        return [(line, name) for _, line, name in sim['lower_locks'](prepare([(SRC + 'lib.rs', text)]), held)]

    def test_a_lock_inside_a_lower_type_is_found(self):
        base = '''pub struct Stream { state: Mutex<State> }
            struct State { seed: u32 }
            pub struct Notice<'a> { stream: &'a Stream }
            pub type Shared = Arc<Stream>;
            pub struct Seed(u32);
            pub struct Watched { seed: u32, #[cfg(test)] seen: Mutex<u8> }'''
        self.assertEqual(self.lower(base, '''use ee_base::{random::{Seed, Notice}, ts::Watched};
            struct A(ee_base::random::Stream);
            fn draw() { ee_base::random::Stream::integer(1); }'''),
            [(1, 'ee_base::Notice'), (2, 'ee_base::Stream'), (3, 'ee_base::Stream')])
        self.assertEqual(self.lower(base, 'use ee_base::random::*;\nstruct A(Shared, Seed);'),
                         [(1, 'ee_base::Shared')])
        self.assertEqual(self.lower(base, '#[cfg(test)] mod tests { use ee_base::Stream; }'), [])

    def test_a_lower_type_must_be_listed_while_it_is_used(self):
        rows = [(SRC + 'a.rs', 1, 'ee_base::Stream')]
        check = sim['check_lower']
        self.assertEqual(list(check(rows, {'ee_base::Stream'})), [])
        self.assertIn('holds a lock', next(check(rows, set())))
        self.assertIn('Remove it', next(check([], {'ee_base::Stream'})))

    def test_the_allowance_must_match_what_is_left(self):
        rows = [(SRC + 'a.rs', 1, 'Mutex'), (SRC + 'a.rs', 2, 'Mutex'), (SRC + 'b.rs', 1, 'RwLock')]
        check = sim['check']
        self.assertEqual(list(check(rows, {'a.rs': 2, 'b.rs': 1})), [])
        self.assertIn('a.rs: 2 lock names, 1 allowed', next(check(rows, {'a.rs': 1, 'b.rs': 1})))
        self.assertIn('Lower its entry', next(check(rows, {'a.rs': 3, 'b.rs': 1})))
        self.assertIn('c.rs: 0 lock names left of 1', next(check(rows, {'a.rs': 2, 'b.rs': 1, 'c.rs': 1})))


if __name__ == '__main__':
    unittest.main()
