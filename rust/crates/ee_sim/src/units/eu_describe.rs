//! `EEUnit::Describe` and `DescribeLong` (the units' lane, round 9; were EEUnit.cpp): the debug texts. Units round 22:
//! the texts are made here (the C++ host's `sprintf` statements into its scratch `UWideString` went) and appended to
//! the caller's `UWideString` through ee_base's; only the class name is the C++ host's (`EEUnitClass::mName`).

use std::os::raw::{c_long, c_ulong};

// ---- the statements left (`op`; the answer)
/// `(const char*)mUnitClass->mName`
pub const EE_UNITS_EUM_CLASS_NAME: i32 = 4008;
/// `mResourceType != kResourceNone`
pub const EE_UNITS_EUM_HAS_RESOURCE: i32 = 4009;

/// `RTSUnit::Describe` (`long` false) or `DescribeLong`'s text: the id's low 24 bits and the tile (were ee_game rts
/// units.rs's).
pub fn rts_text(id: c_ulong, x: c_long, y: c_long, long: bool) -> String {
    let id = id & 0xff_ffff;
    if long {
        format!("UnitID:{id}\nTile:({x},{y})\n")
    } else {
        format!("uid {id}, at {x},{y}:")
    }
}

/// The fields the texts show.
#[derive(Clone, Debug, Default)]
pub struct DescribeFields {
    pub id: c_ulong,
    pub tile: (c_long, c_long),
    pub resource_type: c_ulong,
    pub resource_amount: c_long,
    pub unit_type: c_ulong,
    pub hit_points: c_long,
    pub max_hit_points: c_long,
    pub complex: bool,
    pub has_resource: bool,
    pub class_name: String,
}

/// `Describe(text)`'s text: the base text, the resource type and amount, the class type and the hit points (the
/// `%ld`s of the C++, the unsigned members as signed).
pub fn describe_text(f: &DescribeFields) -> String {
    format!(
        "{}res {} / {}:obj {}:hp {}:",
        rts_text(f.id, f.tile.0, f.tile.1, false),
        f.resource_type as c_long,
        f.resource_amount,
        f.unit_type as c_long,
        f.hit_points
    )
}

/// `DescribeLong(text)`'s text: a simple unit's header, the base long text, a simple unit's class, the resource (if
/// any) and the health.
pub fn describe_long_text(f: &DescribeFields) -> String {
    let mut s = String::new();
    if !f.complex {
        s.push_str("\n======] SIMPLE UNIT [======\n");
    }
    s.push_str(&rts_text(f.id, f.tile.0, f.tile.1, true));
    if !f.complex {
        s.push_str(&format!("Object Type and Name: {}, {}\n", f.unit_type as c_long, f.class_name));
    }
    if f.has_resource {
        s.push_str(&format!("Resource Type/Amount:{} / {}\n", f.resource_type as c_long, f.resource_amount));
    }
    let share = f64::from(f.hit_points as f32 / f.max_hit_points as f32);
    s.push_str(&format!("Health: {} / {} ({share:.2}%)\n", f.hit_points, f.max_hit_points));
    s
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::eu_more::{game::Game, EumHost};
    use crate::units::rec;
    use std::os::raw::c_void;

    /// `text += s` on the `UWideString` at `text` (a C++ handle: its state pointer).
    ///
    /// # Safety
    /// `text` is a live `UWideString`.
    pub(crate) unsafe fn append(text: u64, s: &str) {
        let s = std::ffi::CString::new(s).unwrap_or_default();
        // SAFETY: the caller's contract
        unsafe {
            let state = *(text as usize as *const *mut ee_base::ustring::EeUWideString);
            ee_base::ustring::ee_uwstring_append(state, s.as_ptr());
        }
    }

    /// The fields of the live `EEUnit` `unit` (its class name only for `long`'s simple unit).
    unsafe fn fields(unit: u64, long: bool) -> DescribeFields {
        // SAFETY: the caller's contract: a live unit with a class and stats
        unsafe {
            let (r, u) = (&*rec::rts(unit), &*rec::unit(unit));
            let complex = !u.mComplexUnit.is_null();
            let has_resource = Game.eum(EE_UNITS_EUM_HAS_RESOURCE, unit, 0, 0, 0) != 0;
            let class_name = if long && !complex {
                let name = Game.eum(EE_UNITS_EUM_CLASS_NAME, unit, 0, 0, 0) as usize as *const std::ffi::c_char;
                std::ffi::CStr::from_ptr(name).to_string_lossy().into_owned()
            } else {
                String::new()
            };
            DescribeFields {
                id: r.mUnitID,
                tile: (r.mTileX, r.mTileY),
                resource_type: u.mResourceType,
                resource_amount: u.mResourceAmount,
                unit_type: (*rec::class(unit)).mUnitType,
                hit_points: u.mHitPoints,
                max_hit_points: (*rec::stats(unit)).mMaxHitPoints,
                complex,
                has_resource,
                class_name,
            }
        }
    }

    /// `EEUnit::Describe(text)` (`long` false) or `DescribeLong(text)` on `unit`.
    ///
    /// # Safety
    /// `unit` is a live `EEUnit`, `text` a live `UWideString`.
    #[no_mangle]
    pub unsafe extern "C" fn ee_units_eu_describe(unit: *mut c_void, text: *mut c_void, long: bool) {
        let (u, t) = (unit as usize as u64, text as usize as u64);
        // SAFETY: the caller's contract
        unsafe {
            let f = fields(u, long);
            append(t, &if long { describe_long_text(&f) } else { describe_text(&f) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_are_the_sprintfs() {
        let f = DescribeFields {
            id: 0x0300_0012,
            tile: (4, -1),
            resource_type: 5,
            resource_amount: 7,
            unit_type: 42,
            hit_points: 3,
            max_hit_points: 8,
            class_name: "Rock".into(),
            ..Default::default()
        };
        assert_eq!(describe_text(&f), "uid 18, at 4,-1:res 5 / 7:obj 42:hp 3:");
        let simple = "\n======] SIMPLE UNIT [======\nUnitID:18\nTile:(4,-1)\nObject Type and Name: 42, Rock\n";
        assert_eq!(describe_long_text(&f), format!("{simple}Health: 3 / 8 (0.38%)\n"));
        let f = DescribeFields { complex: true, has_resource: true, resource_type: 2, max_hit_points: 3, ..f };
        let long = "UnitID:18\nTile:(4,-1)\nResource Type/Amount:2 / 7\nHealth: 3 / 3 (1.00%)\n";
        assert_eq!(describe_long_text(&f), long);
    }
}
