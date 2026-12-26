//! Unit diagnostics for Describe and DescribeLong. Both use the per-player
//! sequence number and the signed tile captured with the rest of the unit.

use crate::game_ids::ResourceType;
use crate::ids::{ClassId, SavedUnitId};

/// The fields the texts show.
#[derive(Clone, Debug)]
pub struct DescribeFields {
    pub id: SavedUnitId,
    pub tile: [i32; 2],
    pub resource_type: ResourceType,
    pub resource_amount: i32,
    pub unit_type: ClassId,
    pub hit_points: i32,
    pub max_hit_points: i32,
    pub complex: bool,
    pub has_resource: bool,
    pub class_name: String,
}

/// `Describe(text)`'s text: the base text, the resource type and amount, the class type and the hit points (the
/// `%ld`s of the C++, the unsigned members as signed).
pub fn describe_text(f: &DescribeFields) -> String {
    let [x, y] = f.tile;
    format!(
        "uid {}, at {x},{y}:res {} / {}:obj {}:hp {}:",
        f.id.sequence(),
        f.resource_type.raw(),
        f.resource_amount,
        f.unit_type.raw(),
        f.hit_points
    )
}

/// `DescribeLong(text)`'s text: a simple unit's header, the base long text, a simple unit's class, the resource (if
/// any) and the health.
pub fn describe_long_text(f: &DescribeFields) -> String {
    let header = if f.complex { "" } else { "\n======] SIMPLE UNIT [======\n" };
    let [x, y] = f.tile;
    let mut s = format!("{header}UnitID:{}\nTile:({x},{y})\n", f.id.sequence());
    if !f.complex {
        s.push_str(&format!("Object Type and Name: {}, {}\n", f.unit_type.raw(), f.class_name));
    }
    if f.has_resource {
        s.push_str(&format!("Resource Type/Amount:{} / {}\n", f.resource_type.raw(), f.resource_amount));
    }
    let share = f64::from(f.hit_points as f32 / f.max_hit_points as f32);
    s.push_str(&format!("Health: {} / {} ({share:.2}%)\n", f.hit_points, f.max_hit_points));
    s
}

impl DescribeFields {
    /// Read the base-unit text fields alongside any derived unit diagnostics.
    pub fn read(w: &crate::World, unit: &crate::world::Unit, long: bool) -> Self {
        let class = unit.unit.unit_class.and_then(|id| w.class(id));
        let complex = unit.unit.complex_unit.is_some();
        Self {
            id: SavedUnitId::new(unit.rts.unit_id),
            tile: unit.rts.tile_or_far(),
            resource_type: unit.unit.resource_type,
            resource_amount: unit.unit.resource_amount,
            hit_points: unit.unit.hit_points,
            complex,
            unit_type: class.map(|c| c.fields.unit_type).unwrap_or_default(),
            max_hit_points: unit.unit.stats.and_then(|id| w.upgrade(id)).map_or(0, |s| s.fields.max_hit_points),
            has_resource: unit.unit.resource_type != ResourceType::NONE,
            class_name: class.filter(|_| long && !complex).map(|c| c.name_str().to_owned()).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_map_diagnostics_keep_the_sequence_and_both_signed_coordinates() {
        let w = crate::World::new();
        let mut unit = crate::world::Unit::new(false);
        unit.rts.unit_id = 0x81ff_fffe;
        unit.rts.tile_xy = None;
        let fields = DescribeFields::read(&w, &unit, true);
        assert_eq!(fields.id, SavedUnitId::new(0x81ff_fffe));
        assert!(describe_text(&fields).starts_with("uid 16777214, at -10000,-10000:"));
        assert!(describe_long_text(&fields).contains("UnitID:16777214\nTile:(-10000,-10000)\n"));
    }

    #[test]
    fn the_texts_are_the_sprintfs() {
        let f = DescribeFields {
            id: SavedUnitId::new(0x0300_0012),
            tile: [4, -1],
            resource_type: ResourceType::GOLD,
            resource_amount: 7,
            unit_type: ClassId::new(42),
            hit_points: 3,
            max_hit_points: 8,
            class_name: "Rock".into(),
            complex: false,
            has_resource: false,
        };
        assert_eq!(describe_text(&f), "uid 18, at 4,-1:res 5 / 7:obj 42:hp 3:");
        let simple = "\n======] SIMPLE UNIT [======\nUnitID:18\nTile:(4,-1)\nObject Type and Name: 42, Rock\n";
        assert_eq!(describe_long_text(&f), format!("{simple}Health: 3 / 8 (0.38%)\n"));
        let f = DescribeFields {
            complex: true,
            has_resource: true,
            resource_type: ResourceType::FOOD,
            max_hit_points: 3,
            ..f
        };
        let long = "UnitID:18\nTile:(4,-1)\nResource Type/Amount:2 / 7\nHealth: 3 / 3 (1.00%)\n";
        assert_eq!(describe_long_text(&f), long);
    }
}
