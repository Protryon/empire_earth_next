//! ASCII case-insensitive compares for the directory search: `PlatPosix::CompareNoCase` / `WildcardMatch` of the C++
//! (NTFS orders names close to an upper-case ordinal compare). Used on every system.

use std::cmp::Ordering;

/// The order of two names by their bytes, ASCII letters as upper case.
pub fn compare_no_case(left: &[u8], right: &[u8]) -> Ordering {
    left.iter().map(u8::to_ascii_uppercase).cmp(right.iter().map(u8::to_ascii_uppercase))
}

/// Case-insensitive match of a name against a Windows pattern (`*` and `?`; `*.*` matches everything).
pub fn wildcard_match(pattern: &[u8], name: &[u8]) -> bool {
    if pattern == b"*.*" || pattern == b"*" {
        return true;
    }
    // "*." names what has no extension, and the dot entries
    if let Some(stem) = pattern.strip_suffix(b".").filter(|stem| stem.ends_with(b"*")) {
        let extension = name.contains(&b'.') && name != b"." && name != b"..";
        return !extension && wildcard_match(stem, name);
    }
    let at = |s: &[u8], i: usize| s.get(i).copied().unwrap_or(0);
    let mut star: Option<usize> = None;
    let mut resume = 0;
    let (mut p, mut n) = (0, 0);
    while n < name.len() {
        let c = at(pattern, p);
        if c == b'*' {
            star = Some(p);
            p += 1;
            resume = n;
        } else if c == b'?' || c.eq_ignore_ascii_case(&name[n]) {
            p += 1;
            n += 1;
        } else if let Some(s) = star {
            p = s + 1;
            resume += 1;
            n = resume;
        } else {
            return false;
        }
    }
    // the name is used up: what is left of the pattern must match nothing (stars; "?" and a final "." match the end,
    // as Win32's matcher does: "name.*" matches "name", "a?" matches "a")
    loop {
        let c = at(pattern, p);
        if c == b'*' || c == b'?' || (c == b'.' && (at(pattern, p + 1) == b'*' || at(pattern, p + 1) == 0)) {
            p += 1;
        } else {
            return c == 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Golden results of PlatPosix::WildcardMatch (src/Platform/Posix/PlatPath.cpp), but for "*.": that one took every
    // name, and Windows' own search (fs/golden_spec.txt) takes those without an extension.
    #[test]
    fn wildcard_golden() {
        for (pattern, name, expected) in [
            ("*.*", "anything", true),
            ("*", "", true),
            ("*.dat", "A.DAT", true),
            ("*.DAT", "unit.dat", true),
            ("*.dat", "unit.txt", false),
            ("a?c", "abc", true),
            ("a?c", "ac", false),
            ("a?", "a", true),
            ("name.*", "name", true),
            ("name.*", "name.txt", true),
            ("name.", "name", true),
            ("*.", "name", true),
            ("*.", "c.dat", false),
            ("*.", "..", true),
            ("n*.", "name", true),
            ("n*.", "name.txt", false),
            ("na*e", "name", true),
            ("na*e", "nam", false),
            ("*a*b", "xxaxxb", true),
            ("*a*b", "xxaxxc", false),
            ("?", "", true),
            ("", "x", false),
            ("x", "", false),
            ("*.none", "a.dat", false),
        ] {
            assert_eq!(wildcard_match(pattern.as_bytes(), name.as_bytes()), expected, "{pattern} vs {name}");
        }
    }

    #[test]
    fn compare_orders_case_insensitively() {
        assert_eq!(compare_no_case(b"Hello", b"hELLO"), Ordering::Equal);
        assert_eq!(compare_no_case(b"abc", b"ABD"), Ordering::Less);
        assert_eq!(compare_no_case(b"b", b"A"), Ordering::Greater);
        assert_eq!(compare_no_case(b"ab", b"abc"), Ordering::Less);
        assert_eq!(compare_no_case(b"abc", b"ab"), Ordering::Greater);
        // upper-casing: '_' (0x5f) sorts after 'A'..'Z' (0x41..0x5a)
        assert_eq!(compare_no_case(b"_", b"a"), Ordering::Greater);
    }
}
