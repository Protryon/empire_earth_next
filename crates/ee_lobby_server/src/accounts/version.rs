//! Client versions: dotted numbers (`0.10.2`), compared number by number.

use std::cmp::Ordering;

/// The numbers of a version. Missing parts count as 0 (`1.2` is `1.2.0`); each part counts its leading digits only, so
/// a suffix such as `-dev` or `+abc` is ignored, and a part with no digits is 0.
fn parts(version: &str) -> Vec<u64> {
    let core = version.trim().split(['-', '+']).next().unwrap_or_default();
    let mut parts: Vec<u64> = core
        .split('.')
        .map(|part| {
            let digits = part.find(|c: char| !c.is_ascii_digit()).map_or(part, |end| &part[..end]);
            digits.parse().unwrap_or(if digits.is_empty() { 0 } else { u64::MAX })
        })
        .collect();
    while parts.last() == Some(&0) {
        parts.pop();
    }
    parts
}

/// `a` against `b` as versions.
pub fn compare(a: &str, b: &str) -> Ordering {
    parts(a).cmp(&parts(b))
}

/// Whether `client` is older than `minimum`.
pub fn is_older(client: &str, minimum: &str) -> bool {
    compare(client, minimum) == Ordering::Less
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_compare_as_numbers() {
        assert!(is_older("0.9.0", "0.10.0"));
        assert!(!is_older("0.10.0", "0.9.0"));
        assert!(!is_older("0.1.0", "0.1.0"));
        assert_eq!(compare("1.2", "1.2.0"), Ordering::Equal);
        assert_eq!(compare("1.2.0.0", "1.2"), Ordering::Equal);
        assert!(is_older("1.2", "1.2.1"));
        assert!(!is_older("2", "1.99.99"));
        assert_eq!(compare("0.2.0-dev", "0.2.0"), Ordering::Equal);
        assert_eq!(compare("0.2.0+abc", "0.2"), Ordering::Equal);
        assert!(is_older("", "0.1.0"));
        assert!(is_older("garbage", "0.1.0"));
        assert!(!is_older("0.1.0", ""));
    }
}
