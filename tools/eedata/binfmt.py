"""The binary side: what a text table compiles to, the records and containers the game loads.

A table in memory: Table(name, rows, epochs). A row is Row(rec, lead, lst): the record bytes, the leading strings
(bytes; dbsounds/dbterrain/dbgraphics) and the trailing list (ints; dbevents/dbtechtree). None in a row list is a
hole: an empty database row, written as the table's hole record (hole_record: the struct's defaults plus the table's
hole values, no lead text, empty list). dbtechtree keeps its rows in epochs: [Epoch(record row, slots: [Row|None])].
"""
import struct
from dataclasses import dataclass, field

import scalars

SIZES = {'s8': 1, 'u8': 1, 'bool': 1, 's16': 2, 'u16': 2, 's32': 4, 'u32': 4, 'f32': 4, 'pair_f32': 8, 'str': 1,
         'raw': 1, 'pad': 1}
INT_FMT = {'s8': 'b', 'u8': 'B', 'bool': 'B', 's16': 'h', 'u16': 'H', 's32': 'i', 'u32': 'I'}


class FormatError(Exception):
    pass


@dataclass
class Row:
    rec: bytes
    lead: list = field(default_factory=list)
    lst: list = field(default_factory=list)


@dataclass
class Epoch:
    epoch: Row
    nodes: list


@dataclass
class Table:
    name: str
    rows: list = None          # [Row | None] (all containers but techtree)
    epochs: list = None        # [Epoch] (techtree)


def lead_count(tspec):
    n = 0
    for name in tspec.get('lead', []):
        n += 2 * int(name.split('[')[1][:-1]) if '|' in name else (int(name.split('[')[1][:-1]) if '[' in name else 1)
    return n


def exported(fields):
    return [f for f in fields if f['cls'] in ('named', 'label')]


def _put_raw_int(f, buf, v):
    n = SIZES[f['type']] * f['count']
    buf[f['off']:f['off'] + n] = (v & ((1 << (8 * n)) - 1)).to_bytes(n, 'little')


def base_record(st):
    """The record the importer starts every row from: zero, plus the struct's defaults for unread fields."""
    buf = bytearray(st['size'])
    for f in st['fields']:
        if f['name'] in st['defaults']:
            v = st['defaults'][f['name']]
            if f['type'] == 'raw':
                _put_raw_int(f, buf, v)
            else:
                put_field(f, buf, v if f['count'] == 1 or isinstance(v, list) else [v] * f['count'])
    return bytes(buf)


def hole_record(tspec, st):
    """An empty database row: the base record plus the table's hole values (a scalar for an array fills it)."""
    buf = bytearray(base_record(st))
    for f in st['fields']:
        if f['name'] in tspec['hole']:
            v = tspec['hole'][f['name']]
            if f['type'] == 'str':
                v = (scalars.encode_str(v), b'')
            elif f['count'] > 1 and not isinstance(v, list):
                v = [v] * f['count']
            put_field(f, buf, v)
    return bytes(buf)


def serialize(t, spec):
    """Table -> the db file bytes."""
    tspec = spec['tables'][t.name]
    st = spec['structs'][tspec['struct']]
    size = st['size']
    kind = tspec['container']
    signed = tspec.get('list', ('', 's32'))[1] == 's32'
    out = bytearray()
    hole = Row(hole_record(tspec, st), [b''] * lead_count(tspec), [])

    def rec(r):
        if len(r.rec) != size:
            raise FormatError(f'{t.name}: record of {len(r.rec)} bytes, want {size}')
        out.extend(r.rec)

    def lst(r):
        out.extend(struct.pack('<I', len(r.lst)))
        out.extend(struct.pack('<%d%s' % (len(r.lst), 'i' if signed else 'I'), *r.lst))

    if kind == 'techtree':
        for e in t.epochs:
            out.extend(struct.pack('<I', len(e.nodes)))
            rec(e.epoch)
            lst(e.epoch)
            for r in e.nodes:
                r = r or hole
                rec(r)
                lst(r)
        return bytes(out)
    rows = [r or hole for r in t.rows]
    if kind in ('count', 'lead'):
        out.extend(struct.pack('<I', len(rows)))
    k = lead_count(tspec)
    for r in rows:
        if kind == 'lead':
            if len(r.lead) != k:
                raise FormatError(f'{t.name}: {len(r.lead)} lead strings, want {k}')
            for s in r.lead:
                out.extend(struct.pack('<I', len(s)))
                out.extend(s)
        rec(r)
        if kind == 'events':
            lst(r)
    return bytes(out)


# ---- record fields ----

def field_value(f, b):
    """Decode one field from record bytes -> python value (by type; see scalars for the text forms):
    ints -> int, f32 -> int bits, str -> (text bytes, tail bytes), raw/pad -> bytes; arrays -> list."""
    o, t, n = f['off'], f['type'], f['count']
    if t == 'str':
        s = b[o:o + n]
        z = s.find(b'\0')
        return (s, b'') if z < 0 else (s[:z], s[z + 1:])
    if t in ('raw', 'pad'):
        return b[o:o + n]
    if t == 'f32':
        v = list(struct.unpack_from('<%dI' % n, b, o))
    elif t == 'pair_f32':
        flat = struct.unpack_from('<%dI' % (2 * n), b, o)
        v = [list(flat[2 * i:2 * i + 2]) for i in range(n)]
    else:
        v = list(struct.unpack_from('<%d%s' % (n, INT_FMT[t]), b, o))
    return v[0] if n == 1 else v


def put_field(f, buf, v):
    """Inverse of field_value into bytearray buf."""
    o, t, n = f['off'], f['type'], f['count']
    if t == 'str':
        text, tail = v
        raw = text + (b'\0' + tail if len(text) < n else b'')
        if len(text) > n or len(raw) > n:
            raise FormatError(f'{f["name"]}: {len(text)} characters (+ tail {len(tail)}) do not fit char[{n}]')
        buf[o:o + len(raw)] = raw
        return
    if t in ('raw', 'pad'):
        if len(v) != n:
            raise FormatError(f'{f["name"]}: {len(v)} bytes, want {n}')
        buf[o:o + n] = v
        return
    vals = [v] if n == 1 else list(v)
    if len(vals) != n:
        raise FormatError(f'{f["name"]}: {len(vals)} values, want {n}')
    if t == 'pair_f32':
        struct.pack_into('<%dI' % (2 * n), buf, o, *[x for p in vals for x in p])
    elif t == 'f32':
        struct.pack_into('<%dI' % n, buf, o, *vals)
    else:
        lo, hi = scalars.int_range(t)
        for x in vals:
            if not lo <= x <= hi:
                raise FormatError(f'{f["name"]}: {x} out of range for {t}')
        struct.pack_into('<%d%s' % (n, INT_FMT[t]), buf, o, *vals)
