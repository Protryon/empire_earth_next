//! Enums whose numbers records, tables, scripts and messages hold.

/// A numbered enum with `from_id`, for the numbers that records, tables and scripts hold.
macro_rules! with_from_id {
    ($(#[$about:meta])* pub enum $name:ident { $($(#[$note:meta])* $case:ident = $id:literal,)+ }) => {
        $(#[$about])*
        pub enum $name { $($(#[$note])* $case = $id,)+ }

        impl $name {
            /// The case with this number, `None` for a number that names none.
            #[inline]
            pub const fn from_id(id: u32) -> Option<Self> {
                match id {
                    $($id => Some(Self::$case),)+
                    _ => None,
                }
            }
        }
    };
}
pub(crate) use with_from_id;

#[cfg(test)]
mod tests {
    use crate::unit_ids::{EEUnitActionID, EEUnitCategory, EEUnitGoalKind, EEUnitTriggerID};

    #[test]
    fn a_number_finds_its_case_or_none() {
        for id in 0..=25_000 {
            assert!(EEUnitActionID::from_id(id).is_none_or(|case| case as u32 == id));
            assert!(EEUnitTriggerID::from_id(id).is_none_or(|case| case as u32 == id));
            assert!(EEUnitCategory::from_id(id).is_none_or(|case| case as u32 == id));
            assert!(EEUnitGoalKind::from_id(id).is_none_or(|case| case as u32 == id));
        }
        assert_eq!(EEUnitTriggerID::from_id(2003), Some(EEUnitTriggerID::kTriggerEnemyUnitDestroyed));
        assert_eq!(EEUnitActionID::from_id(6007), Some(EEUnitActionID::kActionHitTarget));
        assert_eq!(EEUnitCategory::from_id(0x19), Some(EEUnitCategory::kUnitCategoryGate));
        assert_eq!(EEUnitGoalKind::from_id(15), Some(EEUnitGoalKind::kGoalHealUnit));
        assert_eq!(EEUnitGoalKind::from_id(5), None);
        assert_eq!(EEUnitCategory::from_id(u32::MAX), None);
    }
}
