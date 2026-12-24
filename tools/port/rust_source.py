"""Reading Rust source without a compiler: comments and strings blanked, inline modules, `use` trees and paths.

The lexer is no parser: it is good for counts and listings (tools/port/sim_graph.py), not for edits.
"""
import re

IDENT = r"[A-Za-z_][A-Za-z0-9_]*"

# The lexer: comments, strings and char literals blanked to spaces (newlines kept), offsets unchanged.
LEX = re.compile(r"""
    (?P<line>//[^\n]*)
  | (?P<block>/\*)
  | (?P<raw>(?<![A-Za-z0-9_])[bc]?r(?P<hashes>\#*)")
  | (?P<str>(?<![A-Za-z0-9_])[bc]?"(?:\\.|[^"\\])*")
  | (?P<chr>(?<![A-Za-z0-9_])b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'\n])')
""", re.X | re.S)


def blank(s):
    return re.sub(r"[^\n]", " ", s)


def strip_code(text):
    """The text with comments, strings and chars blanked; same length, same newlines."""
    out, pos = [], 0
    while True:
        m = LEX.search(text, pos)
        if not m:
            out.append(text[pos:])
            break
        out.append(text[pos:m.start()])
        if m.group("block"):
            depth, i = 1, m.end()
            while depth and i < len(text):
                if text.startswith("/*", i):
                    depth, i = depth + 1, i + 2
                elif text.startswith("*/", i):
                    depth, i = depth - 1, i + 2
                else:
                    i += 1
            out.append(blank(text[m.start():i]))
            pos = i
        elif m.group("raw"):
            close = '"' + m.group("hashes")
            end = text.find(close, m.end())
            end = len(text) if end < 0 else end + len(close)
            out.append(blank(text[m.start():end]))
            pos = end
        else:
            # keep the delimiters of a string, so `include_str!("x")` stays recognisable as a call with a string
            out.append(blank(m.group(0)))
            pos = m.end()
    return "".join(out)


MOD_DECL = re.compile(r"(?<![A-Za-z0-9_])mod\s+(r#)?([A-Za-z_][A-Za-z0-9_]*)\s*([;{])")


def inline_modules(code):
    """(start, end, name) of the inline `mod name { ... }` blocks of a file, nested ones included."""
    out = []
    for m in MOD_DECL.finditer(code):
        if m.group(3) != "{":
            continue
        depth, i = 1, m.end()
        while depth and i < len(code):
            c = code[i]
            depth += (c == "{") - (c == "}")
            i += 1
        out.append((m.start(), i, m.group(2)))
    return out


def enclosing_inline(inlines, pos):
    """The names of the inline modules around an offset, outermost first."""
    return [name for (s, e, name) in sorted(inlines) if s < pos < e]


# Paths in code.
USE = re.compile(r"(?<![A-Za-z0-9_])use\s+")

PATH = re.compile(r"(?<![A-Za-z0-9_:$])(::\s*)?(" + IDENT + r")((?:\s*::\s*(?:" + IDENT + r"|\*))+)")


def use_spans(code):
    """(start, end) of each `use ...;` tree (from after `use` to the `;`)."""
    for m in USE.finditer(code):
        depth, i = 0, m.end()
        while i < len(code):
            c = code[i]
            if c == "{":
                depth += 1
            elif c == "}":
                depth -= 1
            elif c == ";" and depth == 0:
                break
            i += 1
        yield m.end(), i


def parse_use_tree(s):
    """A use tree's text into its leaf paths, each a list of segments (`self`, `*`, `x as y` kept as segments)."""
    s = re.sub(r"\s+", " ", s).strip()
    pos = 0

    def tree(prefix):
        nonlocal pos
        out, seg = [], []
        while pos < len(s):
            c = s[pos]
            if c == " ":
                pos += 1
            elif s.startswith("::", pos):
                pos += 2
            elif c == "{":
                pos += 1
                out.extend(group(prefix + seg))
                seg = None
                return out
            elif c in ",}":
                break
            else:
                m = re.match(r"(" + IDENT + r"|\*)(\s+as\s+" + IDENT + r")?", s[pos:])
                if not m:
                    pos += 1
                    continue
                seg.append(m.group(1) + (m.group(2) or ""))
                pos += m.end()
        if seg is not None:
            out.append(prefix + seg)
        return out

    def group(prefix):
        nonlocal pos
        out = []
        while pos < len(s):
            if s[pos] == "}":
                pos += 1
                return out
            if s[pos] in ", ":
                pos += 1
                continue
            out.extend(tree(prefix))
        return out

    return tree([])
