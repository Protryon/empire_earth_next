//! Keys that a table issues for its records, in place of the records' addresses.
//!
//! A key names one record for good. A table never issues the same key twice, so a late reference to a removed record
//! finds nothing rather than whatever took its place. Every key carries its [`KeyKind`], so a key given to the wrong
//! table finds nothing either.

use core::marker::PhantomData;
use core::num::NonZeroU64;

/// Every kind of issued key. The discriminant is part of the key's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum KeyKind {
    AreaEffect = 1,
    ScriptAction,
    Script,
    GraphicEffect,
    Cast,
    Upgrade,
    Graphic,
    PathingArea,
    Town,
    Herd,
    ResourceCenter,
    Button,
    Sound,
    Song,
    Unit,
    Player,
    Map,
    Tile,
    UnitClass,
    UiEvent,
    HotKey,
    UiManager,
    Archive,
    Campaign,
    CalamityClass,
    CalamityHelper,
    Environment,
    EffectManager,
}

/// A key type whose values come from a [`KeyIssuer`].
pub trait IssuedKey: Copy {
    const KIND: KeyKind;

    /// Wrap a value made by the issuer.
    fn from_issued(value: NonZeroU64) -> Self;
}

/// The bits of a key below its kind.
pub const SERIAL_BITS: u32 = 48;
const CATALOG_BITS: u32 = 32;

/// Issues fixed-width identities. Bits 48..64 hold the kind, bits 32..48 the
/// catalog, and bits 0..32 the serial within that catalog, even on wasm32.
///
/// The owner keeps its issuer when it drops the records. Sibling tables can
/// use distinct catalogs. The current kinds keep every key below 2^53, so
/// their values are exact in an `f64`.
pub struct KeyIssuer<K> {
    issued: u64,
    key: PhantomData<fn() -> K>,
}

impl<K> KeyIssuer<K> {
    pub const fn new() -> Self {
        Self::in_catalog(0)
    }

    pub const fn in_catalog(catalog: u16) -> Self {
        Self { issued: (catalog as u64) << CATALOG_BITS, key: PhantomData }
    }

    /// An issuer for the table that will replace this one.
    pub fn continued(&self) -> Self {
        Self { issued: self.issued, key: PhantomData }
    }

    /// Whether all of the last `count` keys were issued after those of `earlier`, in the same catalog.
    pub fn follows(&self, earlier: &Self, count: usize) -> bool {
        self.catalog() == earlier.catalog() && self.issued >= earlier.issued + count as u64
    }

    /// Leave out the serials up to `serial`.
    pub fn skip_to(&mut self, serial: u32) {
        self.issued = self.issued.max(u64::from(self.catalog()) << CATALOG_BITS | u64::from(serial));
    }

    /// Whether no key was issued yet.
    pub fn is_unused(&self) -> bool {
        self.issued as u32 == 0
    }

    /// The catalog this issuer numbers its keys in.
    pub fn catalog(&self) -> u16 {
        (self.issued >> CATALOG_BITS) as u16
    }
}

impl<K: IssuedKey> KeyIssuer<K> {
    pub fn issue(&mut self) -> K {
        assert_ne!(self.issued as u32, u32::MAX, "record keys exhausted");
        self.issued += 1;
        let value = (K::KIND as u64) << SERIAL_BITS | self.issued;
        K::from_issued(NonZeroU64::new(value).expect("a kind is not zero"))
    }

    /// The key for a record that joins the table: the one it holds from an earlier stay, or a new one if it has none
    /// or another record of the table has the same. A key taken back is not issued again.
    pub fn admit(&mut self, held: Option<K>, taken: impl FnOnce(K) -> bool) -> K
    where
        K: Into<NonZeroU64>,
    {
        let Some(key) = held.filter(|&key| !taken(key)) else { return self.issue() };
        let serial = key.into().get() & ((1 << SERIAL_BITS) - 1);
        debug_assert_eq!(serial >> CATALOG_BITS, u64::from(self.catalog()), "a key of another catalog");
        self.issued = self.issued.max(serial);
        key
    }
}

impl<K> Default for KeyIssuer<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> core::fmt::Debug for KeyIssuer<K> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("KeyIssuer").field("issued", &self.issued).finish()
    }
}

/// The catalog an issued key was numbered in.
pub fn catalog_of(key: u64) -> u16 {
    (key >> CATALOG_BITS) as u16
}

/// Declare key types with the kind each one carries.
#[macro_export]
macro_rules! issued_keys {
    ($($(#[$meta:meta])* $vis:vis $name:ident = $kind:ident;)*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            $vis struct $name(core::num::NonZeroU64);

            impl $name {
                /// The value carried by interfaces that still take numbers.
                $vis fn raw(self) -> u64 {
                    self.0.get()
                }
            }

            impl $crate::keys::IssuedKey for $name {
                const KIND: $crate::keys::KeyKind = $crate::keys::KeyKind::$kind;

                fn from_issued(value: core::num::NonZeroU64) -> Self {
                    Self(value)
                }
            }
        )*
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    issued_keys! {
        First = Button;
        Second = Sound;
    }

    #[test]
    fn keys_differ_between_kinds_and_catalogs_and_are_exact_as_f64() {
        let mut first = KeyIssuer::<First>::new();
        let (a, b) = (first.issue(), first.issue());
        assert!(a < b);
        let mut next = first.continued();
        assert!(next.follows(&first, 0) && !next.follows(&first, 1));
        assert_eq!(next.issue().raw(), b.raw() + 1);
        assert!(next.follows(&first, 1));
        assert_ne!(KeyIssuer::<Second>::new().issue().raw(), a.raw());
        let mut last = KeyIssuer::<Second>::in_catalog(u16::MAX);
        assert!(last.is_unused());
        let key = last.issue().raw();
        assert!(!last.is_unused());
        assert_eq!((catalog_of(key), last.catalog(), catalog_of(a.raw())), (u16::MAX, u16::MAX, 0));
        assert_eq!(key as f64 as u64, key);
    }

    #[test]
    fn the_highest_catalog_keeps_its_kind_and_all_32_serial_bits() {
        let mut keys = KeyIssuer::<First>::in_catalog(u16::MAX);
        assert_eq!(keys.issue().raw(), 0x000c_ffff_0000_0001);
        keys.skip_to(u32::MAX - 1);
        let last = keys.issue().raw();
        assert_eq!(last, 0x000c_ffff_ffff_ffff);
        assert_eq!(last as f64 as u64, last);
        assert_eq!(catalog_of(last), u16::MAX);
        assert_eq!(size_of::<Option<First>>(), 8);
    }

    #[test]
    #[should_panic(expected = "record keys exhausted")]
    fn a_catalog_never_runs_into_the_next_one() {
        let mut keys = KeyIssuer::<First>::in_catalog(3);
        keys.skip_to(u32::MAX);
        keys.issue();
    }
}
