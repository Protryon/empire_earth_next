"""The rules documents (docs/DATA_FORMATS.md 8.8): named settings that were literals in the game code, as YAML next
to the db tables (data/db). The game reads them in Rust (crates/ee_data/src/rules.rs), whose defaults, for a key left
out, come from rules_schema.json; this module validates them (every key known, every reference an id of its table).

  combat.yaml       the damage function's constants, the elevation rule's categories, morale, regeneration ticks
  gameoptions.yaml  map sizes, speeds, difficulties (with the damage table rule), unit limit, wonders
  civbuilder.yaml   what each civilization builder attribute raises; the special powers category
  civpowers.yaml    what granting each civ power does
  aipersonalities.yaml  the computer players' personalities (epoch pressure, economy tuning) and their assignment
"""
import json
import pathlib
import re

import scalars
from textio import Scalar, TextError, parse_yaml

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent

DOCS = ['combat', 'gameoptions', 'civbuilder', 'civpowers', 'aipersonalities']

SCHEMA = json.loads((pathlib.Path(__file__).resolve().parent / 'rules_schema.json').read_text(encoding='utf-8'))
CATEGORIES = SCHEMA['enums']['unit_category']['names']
STATS = SCHEMA['enums']['stat']['names']
MODES = SCHEMA['enums']['mode']['names']
ACTIONS = SCHEMA['enums']['action']['names']
WORLD_VALUE = re.compile(r'^([a-z][a-z0-9_]*)\.(F|F2|L|L2)$')


# the computer players' cheats (ee/EERules.h EEAICheat, by bit): a difficulty's ai_cheats lists the ones it keeps
AI_CHEATS = tuple(SCHEMA['enums']['ai_cheat']['names'])


def attribute_levels(texts):
    """{attribute id: level} from civbuilder.yaml."""
    if 'civbuilder' not in texts:
        raise TextError('civbuilder: referenced by dbcivilization, but it has no text here')
    doc = parse_yaml(texts['civbuilder'].decode('utf-8'))
    out = {}
    for a in doc.get('attributes') or []:
        if isinstance(a, dict) and isinstance(a.get('id'), str):
            out[a['id']] = _int(a.get('level'), 'civbuilder', 'level')
    return out


AI_FLOOR = ('food', 'wood', 'stone', 'gold', 'iron')


# ---------------------------------------------------------------- validation

class _Map:
    def __init__(self, m, doc, what):
        if not isinstance(m, dict):
            raise TextError(f'{doc}: {what} must be a mapping')
        self.m, self.doc, self.used = m, doc, set()

    def where(self, v=None):
        line = getattr(v, 'line', 0) or getattr(self.m, 'line', 0)
        if not line:
            for x in self.m.values():
                line = getattr(x, 'line', 0)
                if line:
                    break
        return f'{self.doc} line {line}'

    def get(self, k):
        self.used.add(k)
        v = self.m.get(k)
        return None if v is None or (isinstance(v, Scalar) and not v.quoted and v in ('', '~', 'null')) else v

    def done(self):
        extra = [k for k in self.m if k not in self.used]
        if extra:
            raise TextError(f'{self.where()}: unknown key {extra[0]!r}')


def _int(v, w, k):
    try:
        return scalars.parse_int(v, 's32')
    except Exception as e:
        raise TextError(f'{w}: {k}: {e}') from None


def _float(v, w, k):
    try:
        return scalars.parse_f32(v)
    except Exception as e:
        raise TextError(f'{w}: {k}: {e}') from None


def _number(v, w, k, spec):
    m = WORLD_VALUE.match(v) if isinstance(v, str) else None
    if m:
        rows = spec['row_names']['dbworld']
        fields = spec['tables']['dbworld'].get('row_fields', {})
        row = next((r for r, n in rows.items() if n == m.group(1)), None)
        want = {'F': 'mFloatValue', 'F2': 'mFloatValue2', 'L': 'mLongValue', 'L2': 'mLongValue2'}[m.group(2)]
        if row is None:
            raise TextError(f'{w}: {k}: {v!r}: {m.group(1)!r} is not a dbworld id')
        if want not in fields.get(row, []):
            raise TextError(f'{w}: {k}: {v!r}: dbworld\'s {m.group(1)} has no {m.group(2)}')
        return v
    return _float(v, w, k)


def _named(v, w, k, names, what):
    if v not in names:
        raise TextError(f'{w}: {k}: {v!r} is not {what}')
    return names.index(v)


def _ref(content, table, v, w, k):
    idx = content.index(table)
    if not isinstance(v, str) or v not in idx:
        raise TextError(f'{w}: {k}: {v!r} is not an id of {table}')
    return idx[v]


def _list(v, w, k):
    if v is None:
        return []
    if not isinstance(v, list):
        raise TextError(f'{w}: {k} must be a list')
    return v


def _check_entries(entries, w, what):
    seen = set()
    for e in entries:
        if e in seen:
            raise TextError(f'{w}: duplicate {what} id {e!r}')
        seen.add(e)


def validate(name, text, content, spec):
    """Parses a rules document and checks every key and reference (tables.Content resolves the ids); raises
    TextError naming the line. The game's reader (ee_data rules.rs) applies the same rules."""
    try:
        doc = parse_yaml(text.decode('utf-8'))
    except UnicodeDecodeError as e:
        raise TextError(f'{name}: not UTF-8 ({e})') from None
    top = _Map(doc, name, 'the document')
    if str(top.get('eedata') or name) != name:
        raise TextError(f'{name}: the file says it is {doc.get("eedata")!r}')
    if top.get('format') is not None and str(top.get('format')) != str(spec['format']):
        raise TextError(f'{name}: format {doc["format"]}, this tool reads format {spec["format"]}')

    def sub(m, k, fn):
        v = m.get(k)
        if v is not None:
            x = _Map(v, name, k)
            fn(x)
            x.done()

    def entries(m, k, fn):
        out = []
        for e in _list(m.get(k), m.where(), k):
            x = _Map(e, name, 'an entry')
            out.append(fn(x))
            x.done()
        return out

    if name == 'combat':
        def damage(x):
            for k in ('minimum', 'trample_damage'):
                if x.get(k) is not None:
                    _int(x.get(k), x.where(), k)
            for k in ('elevation_step', 'ally_factor', 'herd_ally_factor', 'dead_food_share', 'trample_threshold'):
                if x.get(k) is not None:
                    _float(x.get(k), x.where(), k)
            if x.get('fanatic_factor') is not None:
                _number(x.get('fanatic_factor'), x.where(), 'fanatic_factor', spec)

        def elevation(x):
            for k in ('attackers', 'launchers', 'targets'):
                for c in _list(x.get(k), x.where(), k):
                    _named(c, x.where(c), k, CATEGORIES, 'a unit category')

        def morale(x):
            for k in ('positive_factor', 'negative_factor'):
                if x.get(k) is not None:
                    _float(x.get(k), x.where(), k)
            for u in _list(x.get('buildings'), x.where(), 'buildings'):
                _ref(content, 'dbobjects', u, x.where(u), 'buildings')

        def ticks(x):
            for k in ('regeneration', 'power_regeneration'):
                if x.get(k) is not None:
                    _int(x.get(k), x.where(), k)
        sub(top, 'damage', damage)
        sub(top, 'elevation', elevation)
        sub(top, 'morale', morale)
        sub(top, 'ticks', ticks)
    elif name == 'gameoptions':
        def size(x):
            for k in ('name', 'tiles', 'script_size'):
                if x.get(k) is not None:
                    _int(x.get(k), x.where(), k)
            if x.get('script_size') is not None and not 0 <= _int(x.get('script_size'), x.where(), 'k') <= 5:
                raise TextError(f'{x.where()}: script_size is a random map script size class, 0 .. 5')
            return x.get('id')

        def speed(x):
            if x.get('name') is not None:
                _int(x.get('name'), x.where(), 'name')
            if x.get('factor') is not None:
                _number(x.get('factor'), x.where(), 'factor', spec)
            return x.get('id')

        def difficulty(x):
            for k in ('name', 'ai_level'):
                if x.get(k) is not None:
                    _int(x.get(k), x.where(), k)
            if x.get('ai_level') is not None and not 0 <= _int(x.get('ai_level'), x.where(), 'ai_level') <= 2:
                raise TextError(f'{x.where()}: ai_level is 0, 1 or 2')
            for k in ('damage_scale_human_target', 'damage_scale_human_attacker'):
                if x.get(k) is not None:
                    _number(x.get(k), x.where(), k, spec)
            for c in _list(x.get('ai_cheats'), x.where(), 'ai_cheats'):
                if str(c) not in AI_CHEATS:
                    raise TextError(f'{x.where()}: ai_cheats: {c!r} is not one of {", ".join(AI_CHEATS)}')
            return x.get('id')
        lists = {}
        for k, fn in (('map_sizes', size), ('speeds', speed), ('difficulties', difficulty)):
            lists[k] = entries(top, k, fn)
            _check_entries(lists[k], top.where(), k)
        for k, lk in (('map_size_default', 'map_sizes'), ('speed_default', 'speeds')):
            v = top.get(k)
            if v is not None and lists[lk] and v not in lists[lk]:
                raise TextError(f'{top.where(v)}: {k}: {v!r} is not an entry of {lk}')

        def limit(x):
            for k in ('minimum', 'maximum', 'default'):
                if x.get(k) is not None:
                    _number(x.get(k), x.where(), k, spec)
            if x.get('step') is not None:
                _int(x.get('step'), x.where(), 'step')

        def wonders(x):
            if x.get('maximum') is not None:
                _number(x.get('maximum'), x.where(), 'maximum', spec)
            if x.get('default') is not None:
                _int(x.get('default'), x.where(), 'default')
        sub(top, 'unit_limit', limit)
        sub(top, 'wonders_for_victory', wonders)
        if top.get('defeat_without_recovery') is not None and str(top.get('defeat_without_recovery')) not in (
                '0', '1', 'true', 'false'):
            raise TextError(f'{top.where()}: defeat_without_recovery: true or false')
        for v in _list(top.get('maps_left_out'), top.where(), 'maps_left_out'):
            if not isinstance(v, str) or not v:
                raise TextError(f'{top.where()}: maps_left_out: {v!r} is not a random map script\'s name')
    elif name == 'civbuilder':
        levels = set()

        def attribute(x):
            if x.get('name') is not None:
                _int(x.get('name'), x.where(), 'name')
            lv = _int(x.get('level'), x.where(), 'level')
            if lv < 1 or lv in levels:
                raise TextError(f'{x.where()}: level {lv}: at least 1, one attribute per level')
            levels.add(lv)
            for ap in _list(x.get('applies'), x.where(), 'applies'):
                y = _Map(ap, name, 'an apply')
                st = _named(y.get('stat'), y.where(), 'stat', STATS, 'a stat')
                if y.get('mode') is not None and _named(y.get('mode'), y.where(), 'mode', MODES, 'a mode') != 0 and                         STATS[st] in ('hit_points', 'armor', 'power'):
                    raise TextError(f'{y.where()}: {STATS[st]} has only the share mode')
                slot = y.get('slot')
                if (STATS[st] == 'gather_time') != (slot is not None) or \
                        (slot is not None and not 0 <= _int(slot, y.where(), 'slot') <= 6):
                    raise TextError(f'{y.where()}: slot belongs to gather_time (0 .. 6), and only there')
                for k in ('only_category', 'except_category'):
                    if y.get(k) is not None:
                        _named(y.get(k), y.where(), k, CATEGORIES, 'a unit category')
                pw = y.get('power')
                if (STATS[st] == 'power') != (pw is not None):
                    raise TextError(f'{y.where()}: power names the civ power of stat power, and only there')
                if pw is not None:
                    _ref(content, 'dbcivpowers', pw, y.where(), 'power')
                y.done()
            return x.get('id')
        _check_entries(entries(top, 'attributes', attribute), top.where(), 'attribute')

        def powers(x):
            if x.get('id') is not None and not re.match(r'^[a-z][a-z0-9_]*$', str(x.get('id'))):
                raise TextError(f'{x.where()}: id {x.get("id")!r} is not an id')
            if x.get('name') is not None:
                _int(x.get('name'), x.where(), 'name')
            if x.get('unit_set') is not None:
                _ref(content, 'dbunitset', x.get('unit_set'), x.where(), 'unit_set')
            if x.get('cost') is not None:
                _number(x.get('cost'), x.where(), 'cost', spec)
            if x.get('level_value') is not None:
                _float(x.get('level_value'), x.where(), 'level_value')
        sub(top, 'powers_category', powers)
    elif name == 'aipersonalities':
        def personality(x):
            e = x.get('epoch_pressure')
            if e is not None:
                y = _Map(e, name, 'epoch_pressure')
                st = _float(y.get('start'), y.where(), 'start') if y.get('start') is not None else 0.3
                fu = _float(y.get('full'), y.where(), 'full') if y.get('full') is not None else 0.8
                if not (st >= 0 and fu > st):
                    raise TextError(f'{y.where()}: epoch_pressure: 0 <= start < full')
                if y.get('stone_span') is not None and _float(y.get('stone_span'), y.where(), 'stone_span') < 0:
                    raise TextError(f'{y.where()}: epoch_pressure: stone_span must be 0 or more')
                if y.get('safe_bonus') is not None and _float(y.get('safe_bonus'), y.where(), 'safe_bonus') < 0:
                    raise TextError(f'{y.where()}: epoch_pressure: safe_bonus must be 0 or more')
                y.done()
            c = x.get('economy')
            if c is not None:
                y = _Map(c, name, 'economy')
                for k in ('early_town_centers', 'early_trainers'):
                    if y.get(k) is not None and _int(y.get(k), y.where(), k) < 0:
                        raise TextError(f'{y.where()}: economy: {k} must be 0 or more')
                for k in ('surplus', 'low_stock', 'wood_slots', 'moves_per_cycle'):
                    if y.get(k) is not None:
                        _int(y.get(k), y.where(), k)
                for k in ('surplus_cut', 'max_citizen_share'):
                    if y.get(k) is not None:
                        _float(y.get(k), y.where(), k)
                for k in ('demand_split', 'coast_fishing', 'forage_patches', 'claim_needed', 'patch_expand'):
                    if y.get(k) is not None and str(y.get(k)) not in ('0', '1', 'true', 'false'):
                        raise TextError(f'{y.where()}: {k}: true or false')
                f = y.get('floor')
                if f is not None:
                    z = _Map(f, name, 'floor')
                    for k in AI_FLOOR:
                        if z.get(k) is not None:
                            _float(z.get(k), z.where(), k)
                    z.done()
                y.done()
            m = x.get('military')
            if m is not None:
                y = _Map(m, name, 'military')
                if y.get('standing_army') is not None and _float(y.get('standing_army'), y.where(), 'standing_army') < 0:
                    raise TextError(f'{y.where()}: military: standing_army must be 0 or more')
                if y.get('army_floor') is not None:
                    _float(y.get('army_floor'), y.where(), 'army_floor')
                for k in ('militia', 'militia_towers', 'prehistoric_attacks', 'stone_attacks', 'naval_flee'):
                    if y.get(k) is not None and str(y.get(k)) not in ('0', '1', 'true', 'false'):
                        raise TextError(f'{y.where()}: {k}: true or false')
                if y.get('prehistoric_army') is not None and _int(y.get('prehistoric_army'), y.where(), 'prehistoric_army') < 0:
                    raise TextError(f'{y.where()}: military: prehistoric_army must be 0 or more')
                y.done()
            x.get('next_script')   # obsolete (the AI manifest Data/ai/ais.json names the scripts): older documents load
            return x.get('id')
        found = entries(top, 'personalities', personality)
        _check_entries(found, top.where(), 'personalities')
        for a in _list(top.get('assign'), top.where(), 'assign'):
            if found and a not in found:
                raise TextError(f'{top.where(a)}: assign: {a!r} is not a personality')
    elif name == 'civpowers':
        refs = {'tech': 'dbtechtree', 'if_researched': 'dbtechtree', 'sound': 'dbsounds', 'effect': 'dbgfxeffects',
                'unit_type': 'dbobjects'}
        takes = {'research_if_researched': {'if_researched', 'tech'}, 'load_sound': {'sound'},
                 'load_effect': {'effect'}, 'pulse_sight': {'unit_type'}, 'allow_tech': {'tech'},
                 'disallow_tech': {'tech'}}

        def power(x):
            p = x.get('power')
            _ref(content, 'dbcivpowers', p, x.where(), 'power')
            for e in _list(x.get('effects'), x.where(), 'effects'):
                y = _Map(e, name, 'an effect')
                act = ACTIONS[_named(y.get('do'), y.where(), 'do', ACTIONS, 'a power effect')]
                given = set()
                for k, t in refs.items():
                    if y.get(k) is not None:
                        _ref(content, t, y.get(k), y.where(), k)
                        given.add(k)
                if given != takes.get(act, set()):
                    raise TextError(f'{y.where()}: {act} takes {sorted(takes.get(act, set())) or "nothing"}')
                y.done()
            return p
        _check_entries(entries(top, 'powers', power), top.where(), 'power')
    top.done()


def validate_epochs(text, content):
    """epochs.yaml's media keys (the tech tree compiler leaves them to the game, EERules.cpp): every epoch's music
    (dbmusic ids) and citizen block."""
    try:
        doc = parse_yaml(text.decode('utf-8'))
    except UnicodeDecodeError as e:
        raise TextError(f'epochs: not UTF-8 ({e})') from None
    for e in doc.get('records') or []:
        if not isinstance(e, dict):
            continue
        m = _Map(e, 'epochs', 'an epoch')
        for s in _list(m.get('music'), m.where(), 'music'):
            _ref(content, 'dbmusic', s, m.where(s), 'music')
        c = m.get('citizen')
        if c is not None:
            x = _Map(c, 'epochs', 'citizen')
            if x.get('high_tech_tools') is not None and str(x.get('high_tech_tools')) not in ('0', '1', 'true', 'false'):
                raise TextError(f'{x.where()}: high_tech_tools: 0 or 1')
            for f in _list(x.get('removal_effects'), x.where(), 'removal_effects'):
                _ref(content, 'dbgfxeffects', f, x.where(f), 'removal_effects')
            for k in ('removal_sound', 'removal_thunder'):
                if x.get(k) is not None:
                    _ref(content, 'dbsounds', x.get(k), x.where(), k)
            if x.get('removal_pitch_offset') is not None:
                _float(x.get('removal_pitch_offset'), x.where(), 'removal_pitch_offset')
            if x.get('removal_thunder_every') is not None and \
                    _int(x.get('removal_thunder_every'), x.where(), 'removal_thunder_every') < 0:
                raise TextError(f'{x.where()}: removal_thunder_every must be 0 (never) or more')
            x.done()


def check_all(texts, content, spec):
    """Validates every rules document in texts and epochs.yaml's media; [(doc, error)]."""
    bad = []
    for n in DOCS:
        if n in texts:
            try:
                validate(n, texts[n], content, spec)
            except TextError as e:
                bad.append((n, str(e)))
    if 'epochs' in texts:
        try:
            validate_epochs(texts['epochs'], content)
        except TextError as e:
            bad.append(('epochs', str(e)))
    return bad
