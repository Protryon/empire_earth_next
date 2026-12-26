//! Reports waiting for the per-unit script. The script's unit numbers can outlive the units.
//! Only the six-word save and the Lua binding share the overloaded slots of `UnitsEvent`.

use super::super::units_save::{UnitEventKind, UnitsEvent};
use crate::ids::{ClassId, PlayerId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::ai) struct Report {
    pub unit: i32,
    pub time: i32,
    pub what: Happened,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::ai) enum Happened {
    /// The damage callback also sends sentinel player numbers. A hidden attacker has no unit number.
    Attacked {
        attacker: Option<i32>,
        player: i32,
        damage: i32,
    },
    Died {
        killer: Option<i32>,
        unit_type: Option<ClassId>,
    },
    Created(ClassId),
    Built(ClassId),
    Idle(ClassId),
    Swapped {
        new: i32,
        unit_type: ClassId,
    },
    Converted {
        killer: Option<i32>,
        unit_type: Option<ClassId>,
    },
    AttackPlayer(PlayerId),
    DefendPlayer(PlayerId),
    Flare {
        player: PlayerId,
        x: i32,
        y: i32,
    },
    /// Older blocks can have out-of-range subjects or data in unused fields.
    /// Keep those words intact until the script reads the report.
    Recorded {
        kind: UnitEventKind,
        other: i32,
        unit_type: i32,
        amount: i32,
    },
}

impl From<Report> for UnitsEvent {
    fn from(event: Report) -> Self {
        use Happened::*;
        use UnitEventKind as Kind;
        let (kind, other, unit_type, amount) = match event.what {
            Attacked { attacker, player, damage } => (Kind::Attacked, attacker.unwrap_or(0), player, damage),
            Died { killer, unit_type } => (Kind::Died, killer.unwrap_or(0), ClassId::to_record(unit_type), 0),
            Created(class) => (Kind::Created, 0, class.raw().into(), 0),
            Built(class) => (Kind::Built, 0, class.raw().into(), 0),
            Idle(class) => (Kind::Idle, 0, class.raw().into(), 0),
            Swapped { new, unit_type } => (Kind::Swapped, new, unit_type.raw().into(), 0),
            Converted { killer, unit_type } => (Kind::Converted, killer.unwrap_or(0), ClassId::to_record(unit_type), 0),
            AttackPlayer(player) => (Kind::AttackPlayer, player.raw().into(), -1, 0),
            DefendPlayer(player) => (Kind::DefendPlayer, player.raw().into(), -1, 0),
            Flare { player, x, y } => (Kind::Flare, player.raw().into(), x, y),
            Recorded { kind, other, unit_type, amount } => (kind, other, unit_type, amount),
        };
        Self { kind, unit: event.unit, time: event.time, other, unit_type, amount }
    }
}

impl From<UnitsEvent> for Report {
    fn from(event: UnitsEvent) -> Self {
        use Happened::*;
        use UnitEventKind as Kind;
        let UnitsEvent { kind, unit, time, other, unit_type, amount } = event;
        let seen = (other != 0).then_some(other);
        let class = ClassId::from_record(unit_type);
        let player = PlayerId::from_index(other as usize);
        let what = match kind {
            Kind::Attacked => Some(Attacked { attacker: seen, player: unit_type, damage: amount }),
            Kind::Died => Some(Died { killer: seen, unit_type: class }),
            Kind::Created => class.map(Created),
            Kind::Built => class.map(Built),
            Kind::Idle => class.map(Idle),
            Kind::Swapped => class.map(|unit_type| Swapped { new: other, unit_type }),
            Kind::Converted => Some(Converted { killer: seen, unit_type: class }),
            Kind::AttackPlayer => player.map(AttackPlayer),
            Kind::DefendPlayer => player.map(DefendPlayer),
            Kind::Flare => player.map(|player| Flare { player, x: unit_type, y: amount }),
        };
        if let Some(what) = what {
            let report = Self { unit, time, what };
            if UnitsEvent::from(report) == event {
                return report;
            }
        }
        Self { unit, time, what: Recorded { kind, other, unit_type, amount } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_report_retains_its_fields_and_save_code() {
        use Happened::*;
        let class = ClassId::new(u16::MAX);
        let player = PlayerId::new(16).unwrap();
        for (index, what) in [
            Attacked { attacker: None, player: -1, damage: i32::MAX },
            Died { killer: Some(400), unit_type: None },
            Created(class),
            Built(class),
            Idle(class),
            Swapped { new: 200, unit_type: class },
            Converted { killer: None, unit_type: Some(class) },
            AttackPlayer(player),
            DefendPlayer(player),
            Flare { player, x: -5, y: 0 },
        ]
        .into_iter()
        .enumerate()
        {
            let report = Report { unit: 7, time: 18, what };
            let saved = UnitsEvent::from(report);
            assert_eq!(saved.kind as usize, index + 1);
            assert_eq!(Report::from(saved), report);
        }
    }
}
