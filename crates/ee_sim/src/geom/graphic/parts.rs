//! The moving parts of a graphic's shared model, found by the names of its sub-models.
use super::super::model_info::ModelInfo;
use super::is_turret_name;

/// The orbiting parts' name prefixes (`gOrbitalClockwisePrefix`, `gOrbitalCounterClockwisePrefix`).
const ORBITAL_CW: &[u8] = b"orbital_cw_";
const ORBITAL_CCW: &[u8] = b"orbital_ccw_";

/// What a model of the part scan is, by its name: a turret part ("turret_", case kept), an orbital ("orbital_cw_"
/// or "orbital_ccw_", any case), else possibly a wheel ([`wheel_radius`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Turret,
    Orbital,
    Other,
}

pub fn part_kind(name: &[u8]) -> PartKind {
    if is_turret_name(name) {
        PartKind::Turret
    } else if is_orbital_name(name) {
        PartKind::Orbital
    } else {
        PartKind::Other
    }
}

/// `EEIsWheelModel`: a wheel's radius, half its model's height (None for another part).
pub fn wheel_radius(info: &ModelInfo) -> Option<f32> {
    starts_ignoring_case(&info.name, b"wheel").then(|| info.bounding_box(0).unwrap_or_default().height * 0.5)
}

fn starts_ignoring_case(name: &[u8], prefix: &[u8]) -> bool {
    name.len() >= prefix.len() && name[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// `sscanf(text, "%f", &value)`: white space, a sign, digits with a point and an exponent (or "inf", "nan"), the
/// longest such prefix; None when nothing converts (the original's value then stayed what the stack held).
pub fn scan_f32(text: &[u8]) -> Option<f32> {
    let mut i = 0;
    while i < text.len() && matches!(text[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let start = i;
    if i < text.len() && (text[i] == b'+' || text[i] == b'-') {
        i += 1;
    }
    let lower: Vec<u8> = text[i..].iter().map(|b| b.to_ascii_lowercase()).collect();
    for word in [&b"infinity"[..], b"inf", b"nan"] {
        if lower.starts_with(word) {
            let negative = text[start] == b'-';
            let v = if word == b"nan" { f32::NAN } else { f32::INFINITY };
            return Some(if negative { -v } else { v });
        }
    }
    let digits_from = i;
    while i < text.len() && text[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - digits_from;
    if i < text.len() && text[i] == b'.' {
        i += 1;
        let f = i;
        while i < text.len() && text[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - f;
    }
    if digits == 0 {
        return None;
    }
    if i < text.len() && (text[i] == b'e' || text[i] == b'E') {
        let mut j = i + 1;
        if j < text.len() && (text[j] == b'+' || text[j] == b'-') {
            j += 1;
        }
        let e = j;
        while j < text.len() && text[j].is_ascii_digit() {
            j += 1;
        }
        if j > e {
            i = j;
        }
    }
    std::str::from_utf8(&text[start..i]).ok()?.parse::<f32>().ok()
}

/// `EEOrbital::IsOrbitalModel` (0x208c9b): the model's name starts with "orbital_cw_" or "orbital_ccw_", any case.
pub fn is_orbital_name(name: &[u8]) -> bool {
    starts_ignoring_case(name, ORBITAL_CW) || starts_ignoring_case(name, ORBITAL_CCW)
}

/// `EEOrbital::Init`'s speed (0x208ce6): the degrees between the prefix and the name's last '_' in radians a
/// second, negative for clockwise; 0 without a number there.
pub fn orbital_speed(name: &[u8]) -> f32 {
    let prefix = if starts_ignoring_case(name, ORBITAL_CW) {
        ORBITAL_CW
    } else if starts_ignoring_case(name, ORBITAL_CCW) {
        ORBITAL_CCW
    } else {
        return 0.0;
    };
    let end = ee_base::ustring::find_backwards(name, b"_", u32::MAX);
    let count = end.wrapping_sub(prefix.len() as u32);
    if count == 0 || count >= end {
        return 0.0;
    }
    let field = &name[prefix.len()..prefix.len() + count as usize];
    let Some(degrees) = scan_f32(field) else { return 0.0 };
    let magnitude = if degrees < 0.0 { -degrees } else { degrees };
    let degrees = if prefix == ORBITAL_CW { -magnitude } else { magnitude };
    degrees * 0.017453292
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_kinds_by_name() {
        assert_eq!(part_kind(b"turret_main"), PartKind::Turret);
        assert_eq!(part_kind(b"Turret_main"), PartKind::Other);
        assert_eq!(part_kind(b"orbital_cw_90_x"), PartKind::Orbital);
        assert_eq!(part_kind(b"ORBITAL_CCW_45_x"), PartKind::Orbital);
        assert_eq!(part_kind(b"wheel_1"), PartKind::Other);
    }

    #[test]
    fn the_orbital_names_give_their_speeds() {
        assert!(is_orbital_name(b"Orbital_CW_30_ring") && is_orbital_name(b"orbital_ccw_45_x"));
        assert!(!is_orbital_name(b"orbital_c") && !is_orbital_name(b"turret_1"));
        assert_eq!(orbital_speed(b"orbital_cw_30_ring"), -30.0 * 0.017453292);
        assert_eq!(orbital_speed(b"ORBITAL_CCW_-45_x"), 45.0 * 0.017453292);
        // the last '_' bounds the number; none after the prefix: no speed
        assert_eq!(orbital_speed(b"orbital_ccw_12_a_b"), scan_f32(b"12_a").unwrap() * 0.017453292);
        assert_eq!(orbital_speed(b"orbital_cw_90"), 0.0);
        assert_eq!(orbital_speed(b"orbital_cw__x"), 0.0);
        assert_eq!(orbital_speed(b"wheel_1"), 0.0);
        assert_eq!(orbital_speed(b"turret_01"), 0.0);
    }

    #[test]
    fn the_scanner_reads_as_percent_f() {
        assert_eq!(scan_f32(b"  2.5e1xyz"), Some(25.0));
        assert_eq!(scan_f32(b"-.5"), Some(-0.5));
        assert_eq!(scan_f32(b"7e"), Some(7.0));
        assert_eq!(scan_f32(b"x1"), None);
        assert_eq!(scan_f32(b"inf"), Some(f32::INFINITY));
    }
}
