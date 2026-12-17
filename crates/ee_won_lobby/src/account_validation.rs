//! The create account form's birth date check (WON's account rules).

/// `IsValidBirthDate`: month 1-12, day 1-31, year 1890-1999.
pub fn is_valid_birth_date(month: i32, day: i32, year: i32) -> bool {
    !(month <= 0 || day <= 0 || year <= 1889 || month > 12 || day > 31 || year > 1999)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birth_date_matches_the_original_forms_inclusive_ranges() {
        assert!(is_valid_birth_date(1, 1, 1890) && is_valid_birth_date(12, 31, 1999));
        assert!(!is_valid_birth_date(0, 1, 1950) && !is_valid_birth_date(13, 1, 1950));
        assert!(
            !is_valid_birth_date(1, 32, 1950) && !is_valid_birth_date(1, 1, 1889) && !is_valid_birth_date(1, 1, 2000)
        );
    }
}
