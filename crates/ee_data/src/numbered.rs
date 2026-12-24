//! Enums whose numbers records, tables, scripts and messages hold.

/// A numbered enum with `from_id`, for the numbers that records, tables and scripts hold.
#[macro_export]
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
