"""Run directly with python -I tools/port/test_sim_globals.py."""
from contextlib import redirect_stdout
import io
import json
import re
from pathlib import Path
import runpy
import subprocess
import tempfile
import tomllib
import unittest

sim = runpy.run_path(str(Path(__file__).with_name('sim_globals.py')))
SRC = 'crates/ee_sim/src/'


def rows(text, **extra):
    files = [('lib.rs', text), *extra.items()]
    return sim['census']((SRC + path, body) for path, body in files)


class CensusTests(unittest.TestCase):
    def test_action_tables_in_class_folder(self):
        sites = rows('', **{'units/classes/script_names.rs': '''
            static ACTION_NAMES: [(&[u8], EEUnitActionID); 167] = init();
            static TRIGGER_NAMES: [(&[u8], EEUnitTriggerID); 250] = init();
            static OTHER: EEUnitTriggerID = init();
        '''})
        self.assertEqual({s['name']: s['category'] for s in sites}, {
            'ACTION_NAMES': 'immutable', 'TRIGGER_NAMES': 'immutable', 'OTHER': 'ambiguous',
        })

    def test_model_table_in_movement_folder(self):
        sites = rows('', **{'units/movement/pm/steps.rs': '''
            static MODELS: [Kind; 12] = init();
            static OTHER: [Kind; 12] = init();
        '''})
        self.assertEqual({s['name']: s['category'] for s in sites}, {
            'MODELS': 'immutable', 'OTHER': 'ambiguous',
        })

    def test_trait_services_and_declaration_specific_physics_models(self):
        sites = rows('', **{'units/player.rs': """
            static PLAYER_HOST: std::sync::OnceLock<&'static dyn PlayerServices> = init();
            static OTHER: std::sync::OnceLock<&'static dyn PlayerServices> = init();
        """, 'units/pm/steps.rs': """
            static MODELS: [Kind; 12] = init();
            static EXTRA: [Kind; 12] = init();
            static LOCK: Mutex<[Kind; 12]> = init();
        """, 'units/script_names.rs': """
            static ACTION_NAMES: [(&[u8], EEUnitActionID); 167] = init();
            static LAST_ACTION: EEUnitActionID = init();
            static TRIGGER_NAMES: [(&[u8], EEUnitTriggerID); 250] = init();
            static LAST_TRIGGER: EEUnitTriggerID = init();
            static HELD: Mutex<EEUnitTriggerID> = init();
        """})
        self.assertEqual({s['name']: s['category'] for s in sites}, {
            'PLAYER_HOST': 'service', 'OTHER': 'service', 'MODELS': 'immutable',
            'EXTRA': 'ambiguous', 'LOCK': 'mutable',
            'ACTION_NAMES': 'immutable', 'LAST_ACTION': 'ambiguous',
            'TRIGGER_NAMES': 'immutable', 'LAST_TRIGGER': 'ambiguous', 'HELD': 'mutable',
        })

    def test_simulation_has_no_workspace_host_dependency(self):
        # Cargo resolves renamed and inherited dependencies. Inspect all platform
        # declarations, including build scripts, without fetching dependencies.
        packages = json.loads(subprocess.check_output(
            ['cargo', 'metadata', '--format-version=1', '--no-deps', '--offline'],
            cwd=sim['ROOT'], text=True, encoding='utf-8'))['packages']
        graph = {p['name']: p['dependencies'] for p in packages}
        pending = [('ee_sim',)]
        seen = set()
        while pending:
            path = pending.pop()
            if path[-1] in seen:
                continue
            seen.add(path[-1])
            for edge in graph[path[-1]]:
                target = edge['name']
                if target not in graph or edge['kind'] == 'dev':
                    continue
                chain = (*path, target)
                self.assertFalse(target in {'ee_game', 'ee_render', 'ee_audio', 'ee_iced', 'ee_net'}
                                 or target.startswith(('ee_net_', 'ee_won_')), ' -> '.join(chain))
                pending.append(chain)

    def test_workspace_global_storage(self):
        # Keep the absolute limit even when the PR base predates the cleanup.
        sites = sim['census'](sim['sources'](sim['ROOT']))
        for site in sites:
            if site['scope'] == 'production':
                self.assertEqual(site['category'], 'immutable', site)
        # The slots of tests, each one a thread's own: the shared fixture, and two tests whose callbacks must find
        # the store that called them.
        found = [(s['path'].removeprefix(SRC), s['name'], s['type'], s['category'], 'thread_local' in s['tags'])
                 for s in sites if s['category'] in ('mutable', 'ambiguous')]
        self.assertEqual(found, [
            ('ai/lua_host.rs', 'DRIVER', 'RefCell<Option<Rc<WorldStore>>>', 'mutable', True),
            ('world/game_hooks.rs', 'TEST_WORLD', 'WorldAccess', 'mutable', True),
            ('world/load_queue.rs', 'OWNER', 'super::WorldStore', 'mutable', True),
        ])

    def test_process_input_calls_exclude_comments_and_test_helpers(self):
        sites = rows('''
            fn read() { std::env::var_os("A"); game_hooks::is_installed(); }
            fn poll() { ee_base::time::ee_time_get(); active.then(std::time::Instant::now); ee_util_shutdown_in_progress(); }
            fn fail() { std::process::exit(3); }
            // std::env::vars()
            #[cfg(test)]
            fn helper() { std::env::var("B"); }
        ''')
        counts = sim['summarize'](sites)
        self.assertEqual(counts['production']['process_exit'], 1)
        self.assertEqual(counts['production']['shutdown'], 1)
        self.assertEqual(counts['production']['wall_clock'], 2)
        self.assertEqual(counts['production']['environment'], 1)
        self.assertEqual(counts['production']['registration'], 1)
        self.assertEqual(counts['test']['environment'], 1)

    def test_shared_database_calls_and_local_rows(self):
        sites = rows('''
            use ee_data::{tables::ee_data_world_entry as entry, world_constants::EEWorldConstant};
            use ee_data::tables::{ee_data_list_count, EeDataList};
            use ee_data::ffi as database;
            use ee_data::db_tables;
            fn load() {
                database::game_rules_mut();
                db_tables::terrains();
                ee_data::ffi::game_rules();
                ee_data::db_tables::animals();
                entry(2);
                for i in 0..ee_data_list_count(EeDataList::UnitBehaviors) {}
                SimulationData::capture();
                rule.as_float();
                world.data.entry(2);
                ee_data::tables::graphic_object_default();
            }
            #[cfg(test)]
            fn fixture() { ee_data::tables::game_variant(1); }
        ''')
        counts = sim['summarize'](sites)
        self.assertEqual(counts['production']['shared_data'], 8)
        self.assertEqual(counts['test']['shared_data'], 1)

    def test_no_implicit_world_access_in_production(self):
        scanner = runpy.run_path(str(Path(__file__).with_name('unsafe_census.py')))
        files = (('ee_sim', path, text) for path, text in sim['sources'](sim['ROOT']))
        self.assertEqual(list(scanner['world_sites'](files)), [])

    def production_methods(self, trait):
        source = (sim['ROOT'] / SRC / 'world/game_hooks.rs').read_text(encoding='utf-8')
        code = sim['clean'](source)
        self.assertNotRegex(code, r'\bstruct\s+GameHooks\b')
        owner = re.search(rf'\btrait\s+{trait}\b[^{{;]*\{{', code)
        self.assertIsNotNone(owner)
        start = owner.end() - 1
        end = sim['end_of'](code, start, '')
        fixtures = list(sim['test_ranges'](code, source))
        methods = re.compile(r'\bfn\s+\w+[^;{]*[;{]')
        return [''.join(m[0].split()) for m in methods.finditer(code, start + 1, end - 1)
                if not sim['inside'](m.start(), fixtures)]

    def test_fixture_variant_does_not_hide_a_following_production_static(self):
        sites = rows('''
            enum Access {
                Live,
                #[cfg(any(test, feature = "test-world"))]
                Fixture,
            }
            static STATE: Mutex<u32> = Mutex::new(0);
        ''')
        self.assertEqual(sim['summarize'](sites)['production']['mutable'], 1)

    def test_game_owner_only_selects_the_store(self):
        # An owner must never receive a gameplay closure to run, repeat or skip.
        self.assertEqual(self.production_methods('GameWorld'), [
            "fnaccess(&self,caller:&'staticLocation<'static>)->Access<'_>;",
        ])

    def test_hosts_only_run_an_edit_and_deliver_outputs(self):
        # A host locks, runs what the simulation hands it and takes finished outputs. It gets no way to run gameplay.
        self.assertEqual(self.production_methods('TickHost'), [
            "fncommit(&self,caller:&'staticLocation<'static>,edit:&mutdynFnMut(&mutcrate::World));",
        ])
        self.assertEqual(self.production_methods('Host'), [
            "fnsession(&self)->&Arc<SharedWorld>;",
            "fnread(&self,caller:&'staticLocation<'static>,read:&mutdynFnMut(&crate::World));",
            "fnpresent(&self,outputs:Vec<Output>,world:&mutcrate::World);",
            "fnpresent_waiting(&self,world:&mutcrate::World);",
        ])
        self.assertEqual(self.production_methods('LocalHost'), [
            "fnstore(&self)->&WorldStore;",
            "fndeliver(&self,outputs:Vec<Output>){",
            "fndeliver_in(&self,outputs:Vec<Output>,_world:&mutcrate::World){",
        ])

    def test_legacy_combat_folders_hold_mutable_batches(self):
        sites = rows('', **{'combat/capture_fold.rs': 'static FOLDERS: [Folder; 6] = init();'})
        prod = sim['summarize'](sites)['production']
        self.assertEqual(prod['mutable'], 1)
        self.assertEqual(prod['mutex'], 1)

    def test_reviewed_tables_do_not_hide_added_storage(self):
        sites = rows('', **{'world/game_hooks.rs': """
            use std::sync::Mutex as Guard;
            struct Nested { values: Guard<Vec<u32>> }
            struct GameHooks { callback: fn(&AtomicBool), data: [Nested; 6] }
            static HOOKS: OnceLock<(GameHooks, bool)> = x;
        """})
        self.assertEqual(sites[0]['category'], 'mutable')
        self.assertEqual(sites[0]['tags'], ['mutex', 'wrapped'])

    def test_single_count_per_declaration(self):
        sites = rows("""
            pub(crate) static ONE
                : std::sync::OnceLock<
                    Option<std::sync::Mutex<[std::sync::atomic::AtomicBool; 8]>>
                 > = OnceLock::new();
            fn f() { static TWO: RwLock<X> = foo(); }
            static mut THREE: u32 = 5;
            static FOUR: LazyLock<Mutex<u32>> = LazyLock::new(|| Mutex::new(42));
        """)
        self.assertEqual([(s['name'], s['line']) for s in sites],
                         [('ONE', 2), ('TWO', 6), ('THREE', 7), ('FOUR', 8)])
        prod = sim['summarize'](sites)['production']
        self.assertEqual(prod['mutable'], 4)
        self.assertEqual(prod['mutex'], 2)
        self.assertEqual(prod['atomic'], 1)
        self.assertEqual(prod['static_mut'], 1)
        self.assertEqual(prod['rwlock'], 1)
        self.assertEqual(prod['once'], 0)

    def test_comments_literals_and_lifetimes(self):
        sites = rows(r"""
        // static LINE: AtomicU64 = 0;
        /* /* static BLOCK: Mutex<i32> = 0; */ static BLOCK2: i32 = 0; */
        fn f() -> &'static std::sync::Mutex<X> {
            let s = br##"hello"# static RAW: Mutex = x; {"##;
            let c = '}'; let d = '\''; let s = "quote \" static TEXT: Mutex = x;";
            static REAL /* } */ : Mutex<X> = x;
            &REAL
        }""")
        self.assertEqual([(s['name'], s['line']) for s in sites], [('REAL', 7)])

    def test_thread_local_groups_and_inline_tests(self):
        sites = rows("""
            #[cfg(test)] #[allow(unused)]
            mod abc { thread_local! { static A: Cell<i32> = const { Cell::new(1) }; } }
            std::thread_local! (
                static B: [RefCell<u32>; 3] = x;
                #[cfg(test)] pub static C: u64 = y;
            );
            #[cfg(not(test))] static D: AtomicPtr<X> = x;
            #[cfg(all(unix, test))] fn foo() { static E: Mutex<X> = x; }
            #[cfg(any(test, feature="x"))] static F: AtomicU32 = x;
            #[test] fn other() { static G: Cell<u64> = x; }
            mod bar { #![cfg(test)] static H: Mutex<X> = x; }
            static I: u64 = 0;
        """)
        self.assertEqual([s['name'] for s in sites if s['scope'] == 'test'], list('ACEGH'))
        self.assertEqual([s['name'] for s in sites if 'thread_local' in s['tags']], list('ABC'))
        self.assertEqual(sites[-1]['category'], 'immutable')

    def test_world_fixture_is_only_a_dev_dependency(self):
        fixture = rows("""
            #[cfg(any(test, feature = "test-world"))]
            thread_local! { static FIXTURE: Fixture = build(); }
            #[cfg(any(test, feature = "test_profile"))]
            thread_local! { static PROFILE: Cell<u32> = init(); }
            #[cfg(any(test, feature = "test-world", windows))]
            static MIXED: AtomicBool = init();
        """)
        self.assertEqual([s['scope'] for s in fixture], ['test', 'production', 'production'])
        self.assertEqual(sim['summarize'](fixture)['test']['mutable'], 1)

        self.assert_fixture_owners('ee_sim', 'test-world', {'ee_game', 'ee_render'}, implies=['test-rng'])

    def test_draw_observers_are_only_a_dev_dependency(self):
        # No crate asks for it by itself: the others get it through test-world, ee_sim's tests from the command line.
        self.assert_fixture_owners('ee_sim', 'test-rng', set(), through={'test-world': ['test-rng']})

    def test_integration_tests_that_watch_draws_require_the_feature(self):
        crate = sim['ROOT'] / 'crates/ee_sim'
        manifest = tomllib.loads((crate / 'Cargo.toml').read_text(encoding='utf-8'))
        required = {t['name'] for t in manifest['test'] if t['required-features'] == ['test-rng']}
        watching = {p.stem for p in crate.glob('tests/*.rs') if 'observe_draws' in p.read_text(encoding='utf-8')}
        self.assertEqual(required, watching)
        # What a plain run prints about them names each one.
        note = (crate / 'tests/standalone_world.rs').read_text(encoding='utf-8')
        note = note[note.index('#[ignore = "left out: '):].split(';')[0].split('left out: ')[1]
        self.assertEqual(set(note.split(', ')), required)

    def test_output_records_do_not_carry_immediate_reply_slots(self):
        for source in ('world/outputs.rs', 'units/unit/audio.rs'):
            raw = (sim['ROOT'] / SRC / source).read_text(encoding='utf-8')
            code = sim['clean'](raw)
            tests = list(sim['test_ranges'](code, raw))
            for m in re.finditer(r'\b(?:OnceLock|OnceCell|Reply|SyncSender|Sender|FnOnce)\b', code):
                self.assertTrue(sim['inside'](m.start(), tests), (source, m[0]))

    def assert_fixture_owners(self, crate, feature, expected, implies=(), through=None):
        # Check every workspace manifest for accidental activation by normal
        # dependencies, feature forwarding, platform overrides or defaults.
        owners = set()
        root = sim['ROOT']
        for path in [root / 'Cargo.toml', *root.glob('crates/*/Cargo.toml')]:
            manifest = tomllib.loads(path.read_text(encoding='utf-8'))
            if path.parent.name == crate:
                self.assertEqual(manifest['features'].pop(feature), list(implies))
                for target in manifest.get('test', []):
                    target.pop('required-features', None)
                for other, features in (through or {}).items():
                    self.assertEqual(manifest['features'].pop(other), features)
            support = manifest.get('dev-dependencies', {}).get(crate, {})
            if isinstance(support, dict) and feature in support.get('features', []):
                owners.add(path.parent.name)
                support['features'].remove(feature)
            self.assertNotIn(feature, json.dumps(manifest), str(path))
        self.assertEqual(owners, expected)

    def test_tests_and_out_of_line_modules(self):
        decl = "static SLOT: AtomicU32 = 0;"
        sites = rows("""
            #[cfg(test)] mod replay;
            #[path = "other.rs"] #[cfg(test)] mod check;
            #[cfg(test)] #[path = "custom.rs"] mod unit;
        """, **{p: decl for p in ['replay.rs', 'other.rs', 'custom.rs', 'tests/x.rs', 'abc_tests.rs',
                                   'tests.rs', 'normal.rs']}, **{'disabled.rs': '#![cfg(test)]\n' + decl})
        self.assertEqual([s['path'] for s in sites if s['scope'] == 'production'], [SRC + 'normal.rs'])

    def test_nested_and_shared_modules(self):
        sites = rows("""
            #[cfg(test)] mod helpers;
            #[cfg(test)] #[path = "common.rs"] mod test_common;
            #[cfg(not(test))] mod common;
        """, **{'helpers/mod.rs': 'pub mod details;',
                'helpers/details.rs': 'static TEST: AtomicBool = x;',
                'common.rs': 'static COMMON: Mutex<X> = x;'})
        self.assertEqual([(s['name'], s['scope']) for s in sites],
                         [('COMMON', 'production'), ('TEST', 'test')])

    def test_registration_and_unknown_payloads(self):
        sites = rows("""
            type Callback = fn(&Mutex<X>, &AtomicBool) -> bool;
            static TABLE: OnceLock<Callback> = OnceLock::new();
            static SWITCH: std::sync::OnceLock<bool> = OnceLock::new();
            static GLOBAL: OnceLock<Opaque> = OnceLock::new();
            static OTHER: Handle = handle();
            static TUPLE: (fn(&Mutex<X>), RwLock<u8>) = x;
            static THING: OnceLock<Arc<UnsafeCell<u32>>> = x;
        """)
        self.assertEqual([s['category'] for s in sites],
                         ['service', 'once', 'ambiguous', 'ambiguous', 'mutable', 'mutable'])
        self.assertEqual(sites[-2]['tags'], ['rwlock'])

    def test_only_callback_tables_are_immutable(self):
        sites = rows("""
            struct Services {
                pub apply: fn(Command<'_>),
                pub zoom: fn() -> f32,
                pub progress: fn() -> (u32, u32),
            }
            struct Mixed { pub apply: fn(), pub state: Opaque }
            struct Locked { pub zoom: fn() -> f32, pub state: Mutex<u32> }
            static A: OnceLock<Services> = x;
            static B: OnceLock<Mixed> = x;
            static C: OnceLock<Locked> = x;
        """)
        self.assertEqual([s['category'] for s in sites], ['service', 'ambiguous', 'mutable'])

    def test_aliases_and_reviewed_wrappers(self):
        sites = rows("""
            use std::sync::Mutex as Guard;
            type Locked = Guard<X>;
            static A: OnceLock<Locked> = x;
            static B: Registry<c_void> = x;
        """, **{'units/ffi.rs': 'static R: Registry<c_void> = Registry::new();',
                'app/capture.rs': 'static FILTER: Filters = x;'})
        self.assertEqual({s['name']: s['category'] for s in sites},
                         {'A': 'mutable', 'B': 'ambiguous', 'R': 'mutable', 'FILTER': 'mutable'})
        self.assertEqual(sum('reviewed' in s['tags'] for s in sites), 2)

    def test_git_ratchet_includes_untracked_and_shows_evidence(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            src = root / SRC
            src.mkdir(parents=True)
            (src / 'lib.rs').write_text('static N: AtomicU8 = zero();')
            for cmd in (['init', '-q'], ['add', '.'],
                        ['-c', 'user.name=Test', '-c', 'user.email=t@example.com',
                         'commit', '-qm', 'baseline']):
                subprocess.run(['git', *cmd], cwd=root, check=True)
            out = root / 'report.json'
            log = io.StringIO()
            with redirect_stdout(log):
                for decl, expected in [
                    ('#[cfg(test)] static A: Mutex<X> = x;', 0),
                    ('static A: OnceLock<u64> = x;', 1),
                    ('static A: [u32; 1] = [1];', 0),
                    ('static A: OnceLock<fn()> = x;', 1),
                    ('static A: OnceLock<Unknown> = x;', 1),
                    ('static A: AtomicBool = x;', 1),
                ]:
                    (src / 'extra file.rs').write_text(decl)
                    args = ['--ratchet', 'HEAD', '--list', '--files', '--json', str(out)]
                    self.assertEqual(sim['main'](args, root), expected)
            self.assertIn('extra file.rs:1 production mutable', log.getvalue())
            self.assertIn('lib.rs production mutable=1', log.getvalue())
            self.assertIn('+ ' + SRC + 'extra file.rs:1 mutable A: AtomicBool', log.getvalue())
            report = json.loads(out.read_text())
            self.assertEqual(report['counts']['production']['mutable'], 2)
            self.assertEqual(len(report['sites']), 2)


if __name__ == '__main__':
    unittest.main()
