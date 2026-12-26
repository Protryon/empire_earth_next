//! Formation IDs used by the HUD, saved games and the simulation.
crate::with_from_id! {
    /// The formations a group can take. The numbers are those of saves, orders and recorded games.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
    pub enum FormationKind {
        #[default]
        ShortLine = 0,
        LongLine = 1,
        LooseLine = 2,
        StaggeredLine = 3,
        DeepWedge = 4,
        ShallowWedge = 5,
        InwardCircle = 6,
        OutwardCircle = 7,
    }
}

impl FormationKind {
    pub const ALL: [Self; 8] = [
        Self::ShortLine,
        Self::LongLine,
        Self::LooseLine,
        Self::StaggeredLine,
        Self::DeepWedge,
        Self::ShallowWedge,
        Self::InwardCircle,
        Self::OutwardCircle,
    ];

    pub fn is_circle(self) -> bool {
        matches!(self, Self::InwardCircle | Self::OutwardCircle)
    }
}
