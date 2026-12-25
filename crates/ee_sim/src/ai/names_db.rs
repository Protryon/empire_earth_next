//! Class and technology names follow the world's loaded database. Startup publishes
//! both indexes after the class and technology tables have compiled.

use crate::ids::ClassId;
use std::borrow::Cow;
use std::sync::OnceLock;

use super::names::Names;
use crate::world::ClassView;

/// The two tables: 0 dbobjects (the classes), 1 dbtechtree (the techs).
const TABLES: [(&str, &[u8]); 2] = [("dbobjects", b"dbobjects_"), ("dbtechtree", b"dbtechtree_")];

/// Set once, when startup has compiled both tables. The names never change in a session.
#[derive(Debug, Default)]
pub(super) struct Tables(OnceLock<[Names; 2]>);

fn lookup<R>(session: &super::Session, table: usize, f: impl FnOnce(&Names) -> R) -> R {
    match session.names.0.get() {
        Some(tables) => f(&tables[table]),
        None => f(&Names::new([], TABLES[table].1)),
    }
}

/// Publish the ids of both tables. A second call keeps the names the session already uses.
pub fn capture(session: &super::Session, content: &mut ee_data::content::Content) {
    let tables = TABLES.map(|(name, prefix)| {
        let ids = content.ids(name).ok();
        let rows = ids.iter().flat_map(|table| table.ids.iter()).map(|(&key, id)| (i64::from(key as i32), id.to_vec()));
        Names::new(rows, prefix)
    });
    let _ = session.names.0.set(tables);
}

/// `EECPNextClassName`: a class's data id ("dbobjects_<n>" without one).
pub fn class_name(session: &super::Session, class: i64) -> Vec<u8> {
    class_name_ref(session, class).into_owned()
}

pub(super) fn class_name_ref(session: &super::Session, class: i64) -> Cow<'_, [u8]> {
    match session.names.0.get() {
        Some(tables) => tables[0].name_of(class),
        None => Cow::Owned(lookup(session, 0, |table| table.name_of(class).into_owned())),
    }
}

/// `EECPNextTechName`: a tech's data id ("dbtechtree_<n>" without one).
pub fn tech_name(session: &super::Session, tech: i64) -> Vec<u8> {
    lookup(session, 1, |table| table.name_of(tech).into_owned())
}

pub(super) fn class_at(world: &crate::World, unit_type: Option<ClassId>) -> Option<ClassView<'_>> {
    world.class(unit_type?).map(ClassView::from_class)
}

/// Resolve the data ID first, before the caller checks the active class table.
pub(super) fn class_key(session: &super::Session, name: &[u8]) -> i64 {
    lookup(session, 0, |table| table.key_of(name))
}

/// `EECPNextTechByName`: the tech of a data id, -1 for none.
pub fn tech_by_name(session: &super::Session, name: &[u8]) -> i64 {
    lookup(session, 1, |table| table.key_of(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TechnologyId;

    #[test]
    fn names_survive_map_reset_but_are_local_to_a_world() {
        let mut a = crate::World::new();
        let b = crate::World::new();
        let names = [Names::new([(1, b"worker".to_vec())], TABLES[0].1), Names::new([], TABLES[1].1)];
        a.ai_session.names.0.set(names).unwrap();
        a.clear();
        assert_eq!(class_name(&a.ai_session, 1), b"worker");
        assert_eq!(class_name(&b.ai_session, 1), b"dbobjects_1");
        assert_eq!(tech_name(&a.ai_session, 1), b"dbtechtree_1");
        assert_eq!(class_key(&a.ai_session, b"worker"), 1);
        assert_eq!(class_key(&b.ai_session, b"worker"), -1);
    }

    #[test]
    fn reads_only_filled_slots_in_the_requested_world() {
        let mut w = crate::World::new();
        let mut class = crate::world::unit_class::UnitClass::new();
        class.fields.technology = Some(TechnologyId::new(-3));
        w.unit_classes_mut().insert(crate::ids::ClassId::new(2), class);
        assert_eq!(class_at(&w, Some(ClassId::new(2))).unwrap().technology(), Some(TechnologyId::new(-3)));
        for i in [-1, 1, 3] {
            assert!(class_at(&w, ClassId::from_record(i)).is_none());
        }
        assert!(class_at(&crate::World::new(), Some(ClassId::new(2))).is_none());
    }
}
