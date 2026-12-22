//! The epochs the game's rules speak of, whatever places the data gives them.
//!
//! An epoch's number is its place in epochs.yaml, and a mod may add epochs anywhere. A rule such as "from the atomic
//! age on" is therefore never about a number: it asks which [`Era`] a place belongs to. Every place belongs to the
//! last epoch up to it that the game knows, so an epoch a mod adds plays as the one before it, and an era the data
//! leaves out never comes.

/// The epochs the game knows, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Era {
    Prehistoric,
    Stone,
    Copper,
    Bronze,
    Dark,
    Middle,
    Renaissance,
    Imperial,
    Industrial,
    AtomicWw1,
    AtomicWw2,
    AtomicModern,
    Digital,
    Nano,
    Space,
}

impl Era {
    /// Every era, with its epoch's id in epochs.yaml and its name in the computer players' scripts.
    pub const ALL: [(Era, &'static str, &'static str); 15] = [
        (Era::Prehistoric, "prehistoric_age", "prehistoric"),
        (Era::Stone, "stone_age", "stone"),
        (Era::Copper, "copper_age", "copper"),
        (Era::Bronze, "bronze_age", "bronze"),
        (Era::Dark, "dark_age", "dark"),
        (Era::Middle, "middle_ages", "middle"),
        (Era::Renaissance, "renaissance", "renaissance"),
        (Era::Imperial, "imperial_age", "imperial"),
        (Era::Industrial, "industrial_age", "industrial"),
        (Era::AtomicWw1, "atomic_age_ww1", "atomic_ww1"),
        (Era::AtomicWw2, "atomic_age_ww2", "atomic_ww2"),
        (Era::AtomicModern, "atomic_age_modern", "atomic_modern"),
        (Era::Digital, "digital_age", "digital"),
        (Era::Nano, "nano_age", "nano"),
        (Era::Space, "space_age", "space"),
    ];
}

/// The era of every place of the loaded epochs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eras(Vec<Era>);

impl Default for Eras {
    /// The game's own fifteen epochs.
    fn default() -> Self {
        Self(Era::ALL.map(|(era, ..)| era).to_vec())
    }
}

impl Eras {
    /// The eras of the epochs with these ids, in their order. Epochs before the first known one are prehistoric.
    pub fn of_ids<'a>(ids: impl IntoIterator<Item = &'a [u8]>) -> Self {
        let mut era = Era::Prehistoric;
        let places = ids.into_iter().map(|id| {
            if let Some(known) = Era::ALL.iter().find(|known| known.1.as_bytes() == id) {
                era = known.0;
            }
            era
        });
        Self(places.collect())
    }

    /// The era of an epoch's place (`None`: there is no such epoch).
    pub fn at(&self, epoch: i32) -> Option<Era> {
        self.0.get(usize::try_from(epoch).ok()?).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_epochs_are_their_own_eras() {
        let own = Eras::of_ids(Era::ALL.iter().map(|known| known.1.as_bytes()));
        assert_eq!(own, Eras::default());
        assert_eq!((own.at(-1), own.at(0), own.at(14)), (None, Some(Era::Prehistoric), Some(Era::Space)));
        assert_eq!(own.at(15), None);
    }

    #[test]
    fn the_scripts_list_is_the_same() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/ai/lib/era.lua");
        let text = std::fs::read_to_string(path).unwrap();
        let rows: Vec<&str> = text.lines().filter(|l| l.starts_with("    ")).map(str::trim).collect();
        assert_eq!(rows, Era::ALL.map(|(era, _, name)| format!("{name} = {},", era as i32)));
    }

    #[test]
    fn an_added_epoch_plays_as_the_one_before_it() {
        let ids: [&[u8]; 6] = [b"ice_age", b"prehistoric_age", b"stone_age", b"wood_age", b"bronze_age", b"tin_age"];
        let eras = Eras::of_ids(ids);
        use Era::{Bronze, Prehistoric, Stone};
        assert_eq!(eras.0, [Prehistoric, Prehistoric, Stone, Stone, Bronze, Bronze]);
    }
}
