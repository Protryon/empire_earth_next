//! The work inside the library's own functions that a count of instructions does not see. A pattern can try as many
//! ways to match as there are splits of its text, and `table.move` walks any range, both within one instruction, so a
//! host's limit on instructions would never end them.
//!
//! [`limit_library`] puts a function before each of these. It counts the work first, by the text and the pattern only,
//! so that every machine gets the same count, and stops the call that is too large; the library's function then does
//! the work.

use crate::{Callback, Context, Function, LUA_REGISTRYINDEX, LUA_TNUMBER, LUA_TSTRING};
use std::ffi::CStr;
use std::marker::PhantomData;
use std::ops::Range;

/// Steps that cost about as much as one instruction.
const STEPS_PER_INSTRUCTION: u64 = 2;
/// The steps that the call's own instructions pay for: a short search costs nothing more.
const FREE_STEPS: u64 = 100;
/// The most steps of one call: some hundredths of a second.
const MOST_STEPS: u64 = 20_000_000;
/// The library's limit on how deep one attempt goes (lstrlib.c MAXCCALLS).
const MOST_DEEP: u32 = 200;

/// Where a host counts instructions.
pub trait Meter: 'static {
    /// Adds to the running call's count; raises the host's error when that is over its limit.
    fn charge(l: Context<'_>, instructions: u64);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Search {
    /// `string.find`: up to the first match; `plain`, or a pattern with no special character, is looked for as it is.
    Find { plain: bool },
    /// `string.match`: up to the first match.
    First,
    /// `string.gsub`: every match.
    All,
    /// `string.gmatch`: every match, and `^` stands for itself.
    Each,
}

/// Puts the counts before the functions of the global `string` and `table`.
pub fn limit_library<M: Meter>(l: Context<'_>) {
    let top = l.get_top();
    l.push_global_table();
    let functions: [(&CStr, &CStr, Function); 5] = [
        (c"string", c"find", Function::new::<Find<M>>()),
        (c"string", c"match", Function::new::<Match<M>>()),
        (c"string", c"gmatch", Function::new::<Gmatch<M>>()),
        (c"string", c"gsub", Function::new::<Gsub<M>>()),
        (c"table", c"move", Function::new::<Move<M>>()),
    ];
    for (library, name, f) in functions {
        l.get_field(top + 1, library);
        l.get_field(-1, name);
        l.push_cclosure(f, 1);
        l.set_field(-2, name);
        l.pop(1);
    }
    l.set_top(top);
}

struct Find<M>(PhantomData<M>);
impl<M: Meter> Callback for Find<M> {
    fn invoke(l: Context<'_>) -> i32 {
        search::<M>(l, Search::Find { plain: l.get_top() >= 4 && l.to_boolean(4) })
    }
}

struct Match<M>(PhantomData<M>);
impl<M: Meter> Callback for Match<M> {
    fn invoke(l: Context<'_>) -> i32 {
        search::<M>(l, Search::First)
    }
}

struct Gmatch<M>(PhantomData<M>);
impl<M: Meter> Callback for Gmatch<M> {
    fn invoke(l: Context<'_>) -> i32 {
        search::<M>(l, Search::Each)
    }
}

struct Gsub<M>(PhantomData<M>);
impl<M: Meter> Callback for Gsub<M> {
    fn invoke(l: Context<'_>) -> i32 {
        search::<M>(l, Search::All)
    }
}

struct Move<M>(PhantomData<M>);
impl<M: Meter> Callback for Move<M> {
    fn invoke(l: Context<'_>) -> i32 {
        let (from, to) = (l.check_integer(2), l.check_integer(3));
        let count = to.checked_sub(from).map_or(u64::MAX, |n| n.saturating_add(1).max(0) as u64);
        // (an entry read and an entry written)
        done::<M>(l, count.saturating_mul(4))
    }
}

fn is_text(l: Context<'_>, arg: i32) -> bool {
    l.get_top() >= arg && matches!(l.type_of(arg), LUA_TSTRING | LUA_TNUMBER)
}

fn search<M: Meter>(l: Context<'_>, search: Search) -> i32 {
    for arg in [1, 2] {
        if !is_text(l, arg) {
            l.check_bytes(arg); // (its error)
        }
    }
    let start = if search != Search::All && is_text(l, 3) { l.to_integer(3) } else { 1 };
    done::<M>(l, l.search_steps(start, search))
}

/// Charges the steps and calls the library's function with the same arguments.
fn done<M: Meter>(l: Context<'_>, steps: u64) -> i32 {
    M::charge(l, steps.min(MOST_STEPS).saturating_sub(FREE_STEPS) / STEPS_PER_INSTRUCTION);
    if steps > MOST_STEPS {
        return l.error_msg(c"too much work for one call");
    }
    let arguments = l.get_top();
    l.push_value(LUA_REGISTRYINDEX - 1); // the first upvalue
    l.insert(1);
    l.call_for_all(arguments)
}

/// The steps the library takes for a search, up to a few past MOST_STEPS.
pub(crate) fn steps(text: &[u8], pattern: &[u8], start: i64, search: Search) -> u64 {
    let start = match start {
        1.. => start as u64 - 1,
        0 => 0,
        _ => (text.len() as u64).saturating_sub(start.unsigned_abs()),
    };
    if start > text.len() as u64 {
        return 0;
    }
    let mut at = start as usize;
    let special = |c: &u8| b"^$*+?.([%-".contains(c);
    if matches!(search, Search::Find { plain } if plain || !pattern.iter().any(special)) {
        return plain_steps(&text[at..], pattern);
    }
    let anchored = search != Search::Each && pattern.first() == Some(&b'^');
    let mut m = Matcher { text, pattern, steps: 0, captures: [(0, Capture::Open); 32], level: 0, deep: 0 };
    let mut last = None;
    loop {
        m.level = 0;
        m.deep = 0;
        match m.matches(at, usize::from(anchored)) {
            Err(Stop) => return m.steps,
            Ok(Some(_)) if matches!(search, Search::Find { .. } | Search::First) => return m.steps,
            Ok(Some(end)) if last != Some(end) => {
                at = end;
                last = Some(end);
            }
            _ if at < text.len() => at += 1,
            _ => return m.steps,
        }
        if anchored {
            return m.steps;
        }
    }
}

fn plain_steps(text: &[u8], pattern: &[u8]) -> u64 {
    let (Some(first), true) = (pattern.first(), pattern.len() <= text.len()) else { return 0 };
    let mut steps = 0;
    for from in 0..=text.len() - pattern.len() {
        steps += 1;
        if text[from] == *first {
            let same = text[from..].iter().zip(pattern).take_while(|(a, b)| a == b).count();
            steps += same as u64;
            if same == pattern.len() || steps > MOST_STEPS {
                break;
            }
        }
    }
    steps
}

#[derive(Clone, Copy)]
enum Capture {
    Open,
    Place,
    Text(usize),
}

/// The search ends here: too many steps, or a pattern with a fault that the library reports.
struct Stop;

/// lstrlib.c's matcher, which counts what it looks at.
struct Matcher<'a> {
    text: &'a [u8],
    pattern: &'a [u8],
    steps: u64,
    captures: [(usize, Capture); 32],
    level: usize,
    deep: u32,
}

impl Matcher<'_> {
    fn step(&mut self, count: usize) -> Result<(), Stop> {
        self.steps += count as u64;
        if self.steps > MOST_STEPS {
            Err(Stop)
        } else {
            Ok(())
        }
    }

    fn at(&self, p: usize) -> Option<u8> {
        self.pattern.get(p).copied()
    }

    fn matches(&mut self, s: usize, p: usize) -> Result<Option<usize>, Stop> {
        if self.deep == MOST_DEEP {
            return Err(Stop);
        }
        self.deep += 1;
        let end = self.attempt(s, p);
        self.deep -= 1;
        end
    }

    /// Where the match of the pattern from `p` on ends, for the text from `s` on.
    fn attempt(&mut self, mut s: usize, mut p: usize) -> Result<Option<usize>, Stop> {
        loop {
            self.step(1)?;
            let Some(c) = self.at(p) else { return Ok(Some(s)) };
            match (c, self.at(p + 1)) {
                (b'(', next) => {
                    let place = next == Some(b')');
                    let kind = if place { Capture::Place } else { Capture::Open };
                    *self.captures.get_mut(self.level).ok_or(Stop)? = (s, kind);
                    self.level += 1;
                    let end = self.matches(s, if place { p + 2 } else { p + 1 })?;
                    self.level -= usize::from(end.is_none());
                    return Ok(end);
                }
                (b')', _) => {
                    let open = |c: &(usize, Capture)| matches!(c.1, Capture::Open);
                    let i = self.captures[..self.level].iter().rposition(open).ok_or(Stop)?;
                    self.captures[i].1 = Capture::Text(s - self.captures[i].0);
                    let end = self.matches(s, p + 1)?;
                    if end.is_none() {
                        self.captures[i].1 = Capture::Open;
                    }
                    return Ok(end);
                }
                (b'$', None) => return Ok((s == self.text.len()).then_some(s)),
                (b'%', Some(b'b')) => {
                    let Some(end) = self.balance(s, p + 2)? else { return Ok(None) };
                    (s, p) = (end, p + 4);
                    continue;
                }
                (b'%', Some(b'f')) => {
                    p += 2;
                    if self.at(p) != Some(b'[') {
                        return Err(Stop);
                    }
                    let end = self.class_end(p)?;
                    let before = if s == 0 { 0 } else { self.text[s - 1] };
                    let here = self.text.get(s).copied().unwrap_or(0);
                    if self.in_set(before, p, end) || !self.in_set(here, p, end) {
                        return Ok(None);
                    }
                    p = end;
                    continue;
                }
                (b'%', Some(digit @ b'0'..=b'9')) => {
                    let i = usize::from(digit).checked_sub(usize::from(b'1')).ok_or(Stop)?;
                    let Some(&(from, Capture::Text(len))) = self.captures[..self.level].get(i) else {
                        return Err(Stop);
                    };
                    self.step(len)?;
                    if !self.text[s..].starts_with(&self.text[from..from + len]) {
                        return Ok(None);
                    }
                    (s, p) = (s + len, p + 2);
                    continue;
                }
                _ => {}
            }
            let end = self.class_end(p)?;
            let one = self.single(s, p..end);
            match self.at(end) {
                Some(b'?') => {
                    if one {
                        if let Some(end) = self.matches(s + 1, end + 1)? {
                            return Ok(Some(end));
                        }
                    }
                    p = end + 1;
                }
                Some(b'+') if !one => return Ok(None),
                Some(again @ (b'*' | b'+')) => {
                    let least = usize::from(again == b'+');
                    let mut count = 0;
                    while self.single(s + count, p..end) {
                        self.step(end - p)?;
                        count += 1;
                    }
                    for count in (least..=count).rev() {
                        if let Some(end) = self.matches(s + count, end + 1)? {
                            return Ok(Some(end));
                        }
                    }
                    return Ok(None);
                }
                Some(b'-') => loop {
                    if let Some(end) = self.matches(s, end + 1)? {
                        return Ok(Some(end));
                    }
                    if !self.single(s, p..end) {
                        return Ok(None);
                    }
                    s += 1;
                },
                _ if !one => return Ok(None),
                _ => (s, p) = (s + 1, end),
            }
        }
    }

    /// The place after the class that starts at `p`.
    fn class_end(&mut self, p: usize) -> Result<usize, Stop> {
        let end = match self.at(p).ok_or(Stop)? {
            b'%' => (p + 2 <= self.pattern.len()).then_some(p + 2).ok_or(Stop)?,
            b'[' => {
                let mut at = p + 1 + usize::from(self.at(p + 1) == Some(b'^'));
                // (a `]` right at the start is one of the set)
                loop {
                    let c = self.at(at).ok_or(Stop)?;
                    at += if c == b'%' { 2 } else { 1 };
                    if self.at(at) == Some(b']') {
                        break at + 1;
                    }
                }
            }
            _ => p + 1,
        };
        self.step(end - p)?;
        Ok(end)
    }

    fn single(&self, s: usize, item: Range<usize>) -> bool {
        let Some(&c) = self.text.get(s) else { return false };
        match self.pattern[item.start] {
            b'.' => true,
            b'%' => in_class(c, self.pattern[item.start + 1]),
            b'[' => self.in_set(c, item.start, item.end),
            own => own == c,
        }
    }

    /// Whether the set `[...]` at `p`, which ends before `end`, holds the character.
    fn in_set(&self, c: u8, p: usize, end: usize) -> bool {
        let not = self.pattern[p + 1] == b'^';
        let set = &self.pattern[p + 1 + usize::from(not)..end - 1];
        let mut i = 0;
        while i < set.len() {
            if set[i] == b'%' && i + 1 < set.len() {
                if in_class(c, set[i + 1]) {
                    return !not;
                }
                i += 2;
            } else if i + 2 < set.len() && set[i + 1] == b'-' {
                if (set[i]..=set[i + 2]).contains(&c) {
                    return !not;
                }
                i += 3;
            } else {
                if set[i] == c {
                    return !not;
                }
                i += 1;
            }
        }
        not
    }

    fn balance(&mut self, s: usize, p: usize) -> Result<Option<usize>, Stop> {
        let (Some(open), Some(close)) = (self.at(p), self.at(p + 1)) else { return Err(Stop) };
        if self.text.get(s) != Some(&open) {
            return Ok(None);
        }
        let mut count = 1;
        for at in s + 1..self.text.len() {
            self.step(1)?;
            let c = self.text[at];
            if c == close {
                count -= 1;
                if count == 0 {
                    return Ok(Some(at + 1));
                }
            } else if c == open {
                count += 1;
            }
        }
        Ok(None)
    }
}

fn in_class(c: u8, class: u8) -> bool {
    let is = match class.to_ascii_lowercase() {
        b'a' => c.is_ascii_alphabetic(),
        b'c' => c.is_ascii_control(),
        b'd' => c.is_ascii_digit(),
        b'g' => c.is_ascii_graphic(),
        b'l' => c.is_ascii_lowercase(),
        b'p' => c.is_ascii_punctuation(),
        b's' => c == b' ' || (9..=13).contains(&c),
        b'u' => c.is_ascii_uppercase(),
        b'w' => c.is_ascii_alphanumeric(),
        b'x' => c.is_ascii_hexdigit(),
        _ => return class == c,
    };
    is != class.is_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Vm, LUA_OK};

    struct Free;
    impl Meter for Free {
        fn charge(_: Context<'_>, _: u64) {}
    }
    struct Raise;
    impl Meter for Raise {
        fn charge(l: Context<'_>, instructions: u64) {
            if instructions > 100 {
                l.error_msg(c"over the limit");
            }
        }
    }

    fn run<M: Meter>(chunk: &str) -> String {
        let vm = Vm::new((), usize::MAX, 1);
        let l = vm.context();
        for (name, open) in [(c"_G", Function::BASE), (c"table", Function::TABLE), (c"string", Function::STRING)] {
            l.requiref(name, open, true);
        }
        l.set_top(0);
        limit_library::<M>(l);
        assert_eq!(l.get_top(), 0);
        assert_eq!(l.load_buffer_text(chunk.as_bytes(), c"=t"), LUA_OK);
        l.pcall(0, 1, 0);
        let text = l.tolstring_aux(-1).unwrap().to_string_lossy().into_owned();
        text
    }

    #[test]
    fn a_pattern_that_tries_every_split_is_stopped() {
        let calls = [
            r#"string.find(("a"):rep(200), ("a*"):rep(30) .. "b")"#,
            r#"(("a"):rep(200)):match(("a-"):rep(30) .. "b")"#,
            r#"string.gsub(("a"):rep(200), ("a?"):rep(60) .. ("a"):rep(60) .. "b", "")"#,
            r#"string.gmatch(("a"):rep(200), ("a+"):rep(30) .. "b")"#,
            r#"string.find(("a"):rep(200000), ("a"):rep(100000) .. "b", 1, true)"#,
            r#"string.find(("a"):rep(200000), ("a"):rep(100000) .. "b")"#,
            r#"table.move({}, 1, 1 << 40, 2)"#,
        ];
        for (i, call) in calls.iter().enumerate() {
            if i % 3 == 0 {
                assert_eq!(run::<Free>(&format!("return {call}")), "t:1: too much work for one call", "{call}");
            }
            assert_eq!(run::<Raise>(&format!("return {call}")), "t:1: over the limit", "{call}");
        }
    }

    /// The same results and errors as the library's own functions.
    #[test]
    fn the_functions_answer_as_before() {
        let chunk = r#"
            local s = "The (quick (brown)) fox, x_a10 = 12.5; THE end\0zero  "
            local out = {}
            local function add(...)
                local all = table.pack(...)
                for i = 1, all.n do all[i] = tostring(all[i]) end
                out[#out + 1] = all.n .. ":" .. table.concat(all, "|")
            end
            for _, p in ipairs { "%a+", "^The", "end$", "()", "(%w+) (%b())", "%f[%w]%w+", "([%a_]-)_(%d*)", "[^%s]+",
                                 "[]a]", "[a-c%d]+", "(.)%1", "x?_?a", ".-", "%s*$", "nothing", "%", "[a", "(a", "%2",
                                 "a)", "%bx", "^", "", "[%a-z]", "%g*%p" } do
                add(p, pcall(string.find, s, p))
                add(p, pcall(string.find, s, p, 10))
                add(p, pcall(string.find, s, p, -5))
                add(p, pcall(string.find, s, p, 99))
                add(p, pcall(string.find, s, p, 1, true))
                add(p, pcall(string.match, s, p, 3))
                add(p, pcall(string.gsub, s, p, "<%0>"))
                add(p, pcall(string.gsub, s, p, "", 2))
                add(p, pcall(function() for a, b in s:gmatch(p) do add(a, b) end end))
            end
            add(pcall(string.find, 1234, 23))
            local moved = table.move({ 1, 2, 3 }, 2, 3, 1)
            add(moved[1], moved[2], moved[3], pcall(table.move, {}, 1))
            return (table.concat(out, "\n"):gsub("\0", "?"))
        "#;
        let vm = Vm::new((), usize::MAX, 1);
        let l = vm.context();
        for (name, open) in [(c"_G", Function::BASE), (c"table", Function::TABLE), (c"string", Function::STRING)] {
            l.requiref(name, open, true);
        }
        l.set_top(0);
        assert_eq!(l.load_buffer_text(chunk.as_bytes(), c"=t"), LUA_OK);
        l.pcall(0, 1, 0);
        let library = l.tolstring_aux(-1).unwrap().to_string_lossy().into_owned();
        assert!(library.lines().count() > 200, "{library}");
        // (called from a function of ours, the library does not know the name it is called by)
        let named = |text: &str| {
            let names = ["'find'", "'match'", "'gsub'", "'gmatch'", "'move'"];
            names.iter().fold(text.to_string(), |text, name| text.replace(name, "'?'"))
        };
        for (ours, theirs) in named(&run::<Free>(chunk)).lines().zip(named(&library).lines()) {
            assert_eq!(ours, theirs);
        }
    }

    #[test]
    fn an_ordinary_pattern_costs_next_to_nothing() {
        let count = |text: &str, pattern: &str| steps(text.as_bytes(), pattern.as_bytes(), 1, Search::All);
        assert!(count("x11a_transport_c_47", "^(%a+)(%d+)") < 60);
        assert!(count(&"word ".repeat(2000), "%a+") < 60_000);
    }
}
