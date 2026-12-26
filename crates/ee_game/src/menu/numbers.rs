/// A screen's events or controls and their numbers. Some are only read from a number, others only written as one.
macro_rules! screen_events {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$doc:meta])* $event:ident = $number:literal,)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum $name {
            $($(#[$doc])* $event = $number,)*
        }

        #[allow(dead_code)]
        impl $name {
            pub(crate) fn from_number(number: u32) -> Option<Self> {
                match number {
                    $($number => Some(Self::$event),)*
                    _ => None,
                }
            }

            /// Its number: a control's for its row, an event's for the recorded cases only.
            pub(crate) fn number(self) -> u32 {
                self as u32
            }
        }
    };
}
pub(crate) use screen_events;
