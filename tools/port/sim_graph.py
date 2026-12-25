"""What ee_sim's lines are and which of its modules use which (docs/progress/sim-split.md).

  python -I tools/port/sim_graph.py lines            lines per module: code, tests, golden text
  python -I tools/port/sim_graph.py edges [--tests]  paths from module to module (production code, or the tests')
  python -I tools/port/sim_graph.py items FROM TO    the items that FROM's production code names in TO, by files
  python -I tools/port/sim_graph.py world            files per module that name the World (or a view of it), and not
  python -I tools/port/sim_graph.py cycles           the strongly connected modules, at file level too
  python -I tools/port/sim_graph.py units            units' files grouped by the prefix of their names
  python -I tools/port/sim_graph.py folders          unit modules, module files, code and tests per subject folder

A path is counted once where it is written: `use crate::units::rec;` is one path however often `rec::` follows.
Comments and strings are blanked first (rust_source.py). A `#[cfg(test)]` item or file is a test.
"""
import argparse
import collections
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "tools" / "port"))
import rust_source  # noqa: E402

SRC = ROOT / "crates" / "ee_sim" / "src"
TEST_ATTR = re.compile(r"#\[\s*(?:cfg\s*\(\s*(?:test|all\s*\(\s*test\b[^\]]*|any\s*\(\s*test\b[^\]]*)\s*\)|test)\s*\]")


def item_end(code, i):
    """The end of the item that starts at or after `i`: its `;`, or the brace that closes its body."""
    depth = 0
    while i < len(code):
        c = code[i]
        if c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif c == ";" and depth == 0:
            return i + 1
        elif c == "," and depth == 0:
            return i + 1
        elif c == "{":
            d = 1
            i += 1
            while d and i < len(code):
                d += (code[i] == "{") - (code[i] == "}")
                i += 1
            return i
        elif c == "}" and depth == 0:
            return i
        i += 1
    return i


def test_spans(code):
    out, last = [], 0
    for m in TEST_ATTR.finditer(code):
        if m.start() < last:
            continue
        last = item_end(code, m.end())
        out.append((m.start(), last))
    return out


class File:
    def __init__(self, path, module, is_test, is_mod_rs):
        self.path, self.module, self.is_test, self.is_mod_rs = path, module, is_test, is_mod_rs
        self.text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
        self.code = rust_source.strip_code(self.text)
        self.spans = [(0, len(self.code))] if is_test else test_spans(self.code)
        self.inlines = rust_source.inline_modules(self.code)
        self.krate, self.root_kind = "ee_sim", "lib"

    @property
    def top(self):
        return self.module[0] if self.module else "(root)"

    def in_test(self, pos):
        return any(s <= pos < e for s, e in self.spans)

    def lines(self):
        total = self.text.count("\n")
        if self.is_test:
            return 0, total
        tests = sum(self.text.count("\n", s, e) + 1 for s, e in self.spans)
        return total - tests, tests


def load():
    out, seen = [], set()

    def walk(path, module, is_test, is_mod_rs):
        if path in seen:
            return
        seen.add(path)
        f = File(path, module, is_test, is_mod_rs)
        out.append(f)
        for m in rust_source.MOD_DECL.finditer(f.code):
            if m.group(3) != ";":
                continue
            name = m.group(2)
            inner = rust_source.enclosing_inline(f.inlines, m.start())
            attrs = f.text[max(0, m.start() - 400):m.start()]
            pm = re.search(r'#\[\s*path\s*=\s*"([^"]+)"\s*\](?:\s*#\[[^\]]*\]|\s*pub(?:\([^)]*\))?)*\s*$', attrs)
            base = path.parent if is_mod_rs else path.parent / path.stem
            if pm:
                base = path.parent if not inner else base
                child = (base.joinpath(*inner) / pm.group(1)).resolve()
                child_mod = child.name == "mod.rs"
            else:
                child, child_mod = base.joinpath(*inner) / f"{name}.rs", False
                if not child.is_file():
                    child, child_mod = base.joinpath(*inner) / name / "mod.rs", True
            if not child.is_file():
                print(f"warning: {path.relative_to(ROOT)}: mod {name} has no file", file=sys.stderr)
                continue
            walk(child, module + inner + [name], is_test or f.in_test(m.start()), child_mod)

    walk(SRC / "lib.rs", [], False, True)
    return out


def target(f, pos, segs):
    """The path from the crate's root that a path written at `pos` names."""
    cur = [] if segs[0] == "crate" else f.module + rust_source.enclosing_inline(f.inlines, pos)
    i = 1 if segs[0] == "crate" else 0
    while i < len(segs) and segs[i] in ("self", "super"):
        if segs[i] == "super":
            cur = cur[:-1]
        i += 1
    return cur + segs[i:]


def reexports(files, mods):
    """(module path, name) -> the path that a `pub use` there gives the name; `*` maps to a list of modules."""
    out = {}
    for f in files:
        for m in re.finditer(r"\bpub(?:\s*\([^)]*\))?\s+use\s+", f.code):
            end = f.code.index(";", m.end())
            here = tuple(f.module + rust_source.enclosing_inline(f.inlines, m.start()))
            for segs in rust_source.parse_use_tree(f.code[m.end():end]):
                name = segs[-1].split(" as ")[-1].strip()
                segs = [x.split(" as ")[0].strip() for x in segs]
                if segs[0] not in ("crate", "self", "super"):
                    if here + (segs[0],) not in mods:
                        continue
                    segs = ["self"] + segs
                full = target(f, m.start(), segs)
                if name == "*":
                    out.setdefault((here, "*"), []).append(full[:-1])
                else:
                    out[here, name if name != "self" else full[-1]] = full
    return out


DECL = re.compile(r"\b(?:fn|struct|enum|union|trait|const|static|type|macro_rules!)\s+(?:mut\s+)?([A-Za-z_]\w*)")


def declared(files):
    out = collections.defaultdict(set)
    for f in files:
        for m in DECL.finditer(f.code):
            out[tuple(f.module + rust_source.enclosing_inline(f.inlines, m.start()))].add(m.group(1))
    return out


def refs(f, mods, aliases, decls):
    """(offset, in a test, target module path, item) of every path that starts at crate, self or super."""
    found, covered = [], []
    for start, end in rust_source.use_spans(f.code):
        covered.append((start, end))
        for segs in rust_source.parse_use_tree(f.code[start:end]):
            segs = [x.split(" as ")[0] for x in segs if x]
            if segs and segs[0] in ("crate", "self", "super"):
                found.append((start, segs))
    for m in rust_source.PATH.finditer(f.code):
        if m.group(2) not in ("crate", "self", "super") or any(s <= m.start() < e for s, e in covered):
            continue
        found.append((m.start(2), [m.group(2)] + [x.strip() for x in m.group(3).split("::") if x.strip()]))
    for pos, segs in found:
        full = target(f, pos, segs)
        for _ in range(8):   # a name that a module re-exports belongs to the module that declares it
            n = len(full)
            while n and tuple(full[:n]) not in mods:
                n -= 1
            here, rest = tuple(full[:n]), full[n:]
            if not rest or rest[0] == "*" or rest[0] in decls.get(here, ()):
                break
            if (here, rest[0]) in aliases:
                full = aliases[here, rest[0]] + rest[1:]
                continue
            through = next((x for x in aliases.get((here, "*"), ()) if rest[0] in decls.get(tuple(x), ())), None)
            if through is None:
                break
            full = through + rest
        yield pos, f.in_test(pos), full[:n], (full[n] if n < len(full) else "")


def scc(graph):
    index, low, stack, on, out = {}, {}, [], set(), []
    sys.setrecursionlimit(10000)

    def visit(v):
        index[v] = low[v] = len(index)
        stack.append(v)
        on.add(v)
        for w in graph.get(v, ()):
            if w not in index:
                visit(w)
                low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], index[w])
        if low[v] == index[v]:
            part = []
            while True:
                w = stack.pop()
                on.discard(w)
                part.append(w)
                if w == v:
                    break
            out.append(sorted(part))

    for v in list(graph):
        if v not in index:
            visit(v)
    return sorted(out, key=len, reverse=True)


def unit_folders(files):
    """Count each unit module once, including files reached through an explicit path."""
    rows = collections.defaultdict(lambda: [0, 0, 0, 0])
    for f in files:
        if f.top != "units" or len(f.module) < 2:
            continue
        parts = f.path.relative_to(SRC / "units").parts
        name = parts[0] if len(parts) > 1 else "(root)"
        row = rows[name]
        code, tests = f.lines()
        row[0] += len(f.module) == 2
        row[1] += 1
        row[2] += code
        row[3] += tests
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("what", choices=["lines", "edges", "items", "world", "cycles", "units", "folders"])
    ap.add_argument("names", nargs="*")
    ap.add_argument("--tests", action="store_true")
    a = ap.parse_args()
    files = load()
    if a.what == "folders":
        for folder, row in sorted(unit_folders(files).items()):
            print(folder, *row)
        return
    mods = {tuple(f.module) for f in files}
    for f in files:
        for s, e, name in f.inlines:
            mods.add(tuple(f.module + rust_source.enclosing_inline(f.inlines, s) + [name]))
    aliases, decls = reexports(files, mods), declared(files)
    owner = {}   # an inline module belongs to its file
    for f in files:
        owner[tuple(f.module)] = f

    def file_of(module):
        n = len(module)
        while tuple(module[:n]) not in owner:
            n -= 1
        return owner[tuple(module[:n])]

    if a.what == "lines":
        rows = collections.defaultdict(lambda: [0, 0, 0, 0, 0, 0])
        for f in files:
            code, tests = f.lines()
            r = rows[f.top]
            r[0] += 1
            r[1] += code
            r[2] += tests if f.is_test else 0
            r[3] += 0 if f.is_test else tests
            r[4] += len(re.findall(r"#\[test\]", f.code))
        for p in SRC.rglob("*"):
            if p.suffix in (".txt", ".lua"):
                rel = p.relative_to(SRC).parts
                rows[rel[0] if len(rel) > 1 else "(root)"][5] += p.read_bytes().count(b"\n")
        print("| Module | Files | Code | Tests in files of their own | Tests beside the code | Test functions | Golden text |")
        print("|---|---:|---:|---:|---:|---:|---:|")
        for top, r in sorted(rows.items(), key=lambda x: -sum(x[1][1:4])):
            print(f"| {top} | " + " | ".join(f"{x:,}" for x in r) + " |")
        print("| all | " + " | ".join(f"{sum(r[i] for r in rows.values()):,}" for i in range(6)) + " |")
        listed = {f.path for f in files}
        for p in sorted(SRC.rglob("*.rs")):
            if p.resolve() not in listed and p not in listed:
                print("not in the module tree:", p.relative_to(ROOT), file=sys.stderr)
        return
    edges = collections.Counter()
    items = collections.defaultdict(set)
    fgraph = collections.defaultdict(set)
    names_world = set()
    for f in files:
        src = "/".join(f.module) or "(root)"
        for pos, test, module, item in refs(f, mods, aliases, decls):
            top = module[0] if module else "(root)"
            if a.what == "world" and not test and top == "world" and re.search(r"World|Unit(s|View)?$|Player(View)?$", item):
                names_world.add(src)
            if test != a.tests:
                continue
            if top != f.top:
                edges[f.top, top] += 1
                items[f.top, top, "::".join(module[1:] + [item])].add(src)
            t = file_of(module)
            if t is not f:
                fgraph[src].add("/".join(t.module) or "(root)")
            fgraph.setdefault(src, set())
    if a.what == "edges":
        tops = sorted({f.top for f in files} - {"(root)"})
        print("| from \\ to | " + " | ".join(tops) + " |")
        print("|---|" + "---:|" * len(tops))
        for s in tops:
            print(f"| {s} | " + " | ".join(str(edges[s, t] or "") if s != t else "-" for t in tops) + " |")
    elif a.what == "items":
        src, dst = a.names
        for (s, t, item), where in sorted(items.items(), key=lambda x: -len(x[1])):
            if s == src and t == dst:
                print(f"{len(where):4d} {item:50s} {', '.join(sorted(where)[:5])}")
    elif a.what == "world":
        count = collections.defaultdict(lambda: [0, 0, 0, 0])
        for f in files:
            if f.is_test:
                continue
            code, _ = f.lines()
            needs = ("/".join(f.module) or "(root)") in names_world
            count[f.top][0 if needs else 2] += 1
            count[f.top][1 if needs else 3] += code
        print("| Module | Files that name the World | Lines | Files that do not | Lines |\n|---|---:|---:|---:|---:|")
        for top, c in sorted(count.items(), key=lambda x: -x[1][1] - x[1][3]):
            print(f"| {top} | " + " | ".join(f"{x:,}" for x in c) + " |")
    elif a.what == "cycles":
        tops = collections.defaultdict(set)
        for (s, t), n in edges.items():
            if s != "(root)" and t != "(root)":
                tops[s].add(t)
        print("modules:", scc(tops))
        size = {("/".join(f.module) or "(root)"): f.lines()[0] for f in files}
        parts = scc(fgraph)
        for p in parts[:6]:
            by = collections.Counter(x.split("/")[0] for x in p)
            print(len(p), "files", sum(size.get(x, 0) for x in p), "lines", dict(by))
        big = set(parts[0])
        free = collections.defaultdict(lambda: [0, 0])
        for name, n in size.items():
            if name not in big:
                free[name.split("/")[0]][0] += 1
                free[name.split("/")[0]][1] += n
        def reach(graph, start):
            seen, todo = set(start), list(start)
            while todo:
                for w in graph.get(todo.pop(), ()):
                    if w not in seen:
                        seen.add(w)
                        todo.append(w)
            return seen
        back = collections.defaultdict(set)
        for s, ts in fgraph.items():
            for t in ts:
                back[t].add(s)
        needs = reach(back, big) - big       # these use the cycle: they could be a crate above it
        used = reach(fgraph, big) - big      # the cycle uses these: they could be a crate below it
        inherent = {("/".join(f.module) or "(root)"): sum(not f.in_test(m.start()) for m in re.finditer(
            r"(?m)^\s*impl(?:<[^>{]*>)?\s+(?:crate::)?(?:world::)?(?:World|Unit|Player|Map|Tile|GameHeader)\b[^;{]*\{", f.code))
            for f in files}
        for title, part in ("below", used - needs), ("above", needs), ("beside", set(size) - big - used - needs):
            by = collections.defaultdict(lambda: [0, 0, 0])
            for name in part:
                b = by[name.split("/")[0]]
                b[0] += 1
                b[1] += size[name]
                b[2] += inherent.get(name, 0)
            print(title, len(part), "files", sum(size[n] for n in part), "lines;", {k: tuple(v) for k, v in sorted(by.items(), key=lambda x: -x[1][1])})
            if a.names and a.names[0] == title:
                for name in sorted(part, key=lambda n: -size[n])[:60]:
                    print("   ", name, size[name], inherent.get(name, 0))
        print("outside the largest cycle:", {k: tuple(v) for k, v in free.items()})
    elif a.what == "units":
        group = collections.defaultdict(lambda: [0, 0, 0])
        for f in files:
            if f.top == "units" and len(f.module) > 1:
                code, tests = f.lines()
                g = group[re.split(r"_", f.module[1])[0]]
                g[0] += 1
                g[1] += code
                g[2] += tests
        for k, v in sorted(group.items(), key=lambda x: -x[1][1]):
            print(k, *v)


if __name__ == "__main__":
    main()
