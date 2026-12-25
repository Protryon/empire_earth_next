//! A unit's `roles` (`ee_data::unit_roles`): what the rules let its type do that no column says, one list of names.
//! They go by the unit type, so every unit of the type has them, and OpenEE64's rules keep that from surprising a mod.

use crate::database::UNITS;
use crate::table::Serial;
use crate::things::{whole_list, Arg, Done, RowRef, Things};
use ee_data::ids::ClassId;
use ee_data::unit_category::EEUnitCategory;
use ee_data::unit_roles::{Role, Roles, SetRoles};
use std::collections::BTreeMap;

const GIVEN_WHOLE: &str = "roles is a list of role names given whole, { \"farm\", ... }";

/// The roles the mods set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeclaredRoles {
    pub by_type: SetRoles,
    /// The rows they were set on, each with its unit type then.
    rows: BTreeMap<Serial, ClassId>,
}

impl DeclaredRoles {
    /// The roles of a unit type of a category: the mods', or those the rules give it.
    /// A row without a unit type is no class, and has none.
    fn of(&self, unit_type: Option<ClassId>, category: Option<EEUnitCategory>) -> Roles {
        let of = |t| self.by_type.get(&t).copied().unwrap_or_else(|| Roles::given(t, category));
        unit_type.map(of).unwrap_or_default()
    }
}

impl Things {
    /// The unit type of a unit's row and its category.
    fn unit_kind(&mut self, row: RowRef) -> Done<(Option<ClassId>, Option<EEUnitCategory>)> {
        let (t, place) = self.at(row)?;
        Ok((
            ClassId::from_record(t.number(place, "mUnitType") as i32),
            EEUnitCategory::from_id(t.number(place, "mCategory") as u32),
        ))
    }

    /// `unit "Farm".roles`, in the roles' order.
    pub fn roles(&mut self, row: RowRef) -> Done<Vec<String>> {
        let (unit_type, category) = self.unit_kind(row)?;
        Ok(self.declared.roles.of(unit_type, category).iter().map(|role| role.name().to_string()).collect())
    }

    /// `roles = { "farm", ... }`: the unit's type has these and no other.
    pub fn set_roles(&mut self, row: RowRef, value: &Arg, title: &str) -> Done<()> {
        let names = if let Arg::Table(entries) = value { whole_list(entries) } else { None };
        let names = names.ok_or_else(|| format!("{title}: {GIVEN_WHOLE}"))?;
        let role = |name: &Arg| {
            let name = name.text().ok_or_else(|| format!("{title}: {GIVEN_WHOLE}"))?;
            Role::find(&name).ok_or_else(|| format!("{title}: there is no role \"{name}\""))
        };
        let roles: Roles = names.into_iter().map(role).collect::<Done<Vec<_>>>()?.into_iter().collect();
        let (Some(unit_type), _) = self.unit_kind(row)? else {
            return Err(format!("{title}: it has no unit type, and its roles go by its unit type"));
        };
        let units = self.db.open(UNITS)?;
        let others = (0..units.rows.len()).filter(|&i| {
            !units.is_hole(i)
                && units.rows[i].serial != row.serial
                && ClassId::from_record(units.number(i, "mUnitType") as i32) == Some(unit_type)
        });
        let category = |i| EEUnitCategory::from_id(units.number(i, "mCategory") as u32);
        let others: Vec<_> = others.map(|i| (units.row_name(i), category(i))).collect();
        let differs = |category| self.declared.roles.of(Some(unit_type), category) != roles;
        if let Some((name, _)) = others.iter().find(|(_, category)| differs(*category)) {
            return Err(format!(
                "{title}: its unit type is also unit \"{name}\"'s, which has other roles, and they go by the unit \
                 type: give it a unit type of its own"
            ));
        }
        self.declared.roles.by_type.insert(unit_type, roles);
        self.declared.roles.rows.insert(row.serial, unit_type);
        Ok(())
    }

    /// Refuses a unit type that would part a unit from the roles a mod set on it, or give it another unit's.
    pub fn check_unit_type(&mut self, row: RowRef, value: &Arg, title: &str) -> Done<()> {
        let (unit_type, _) = self.unit_kind(row)?;
        let wanted = match value {
            Arg::Number(n) if unit_type.is_none_or(|t| *n != f64::from(t.raw())) => *n,
            _ => return Ok(()), // (the same again, or no number: the field refuses that itself)
        };
        let rows = &self.declared.roles.rows;
        if rows.contains_key(&row.serial) {
            return Err(format!(
                "{title}: its roles were set, and they go by its unit type: give it its unit type before its roles"
            ));
        }
        if rows.values().any(|set| f64::from(set.raw()) == wanted) {
            return Err(format!(
                "{title}: its unit type would be one whose roles a script set on another unit, and they go by the \
                 unit type: give it a unit type of its own"
            ));
        }
        Ok(())
    }
}
