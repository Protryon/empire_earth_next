//! Where the forms' controls stand, and their colours and sizes.

use super::*;

/// Converts fractional `dbuicontrols.csv` offsets into 1024 x 768 design coordinates.
const fn frac_rect(left: f32, top: f32, right: f32, bottom: f32) -> [f32; 4] {
    [left * DESIGN.width, top * DESIGN.height, right * DESIGN.width, bottom * DESIGN.height]
}

// Form 7 rectangles (`dbuicontrols.csv`)
pub(super) const RECT_TITLE: [f32; 4] = frac_rect(0.287_859_83, 0.116_861_43, 0.674_593_27, 0.153_589_31);

pub(super) const RECT_NEW_CIV: [f32; 4] = frac_rect(0.663_329_2, 0.136_894_82, 0.738_423_05, 0.168_614_36);

pub(super) const RECT_LOAD_BTN: [f32; 4] = frac_rect(0.305_381_72, 0.881_469_13, 0.377_972_45, 0.978_297_2);

pub(super) const RECT_PURCHASED_LABEL: [f32; 4] = frac_rect(0.150_187_73, 0.200_333_9, 0.386_733_4, 0.232_053_43);

pub(super) const RECT_PURCHASED_COST: [f32; 4] = frac_rect(0.387_985, 0.200_333_9, 0.486_858_58, 0.232_053_43);

pub(super) const RECT_AVAILABLE_LABEL: [f32; 4] = frac_rect(0.495_619_54, 0.200_333_9, 0.750_938_65, 0.232_053_43);

pub(super) const RECT_AVAILABLE_COST: [f32; 4] = frac_rect(0.742_177_7, 0.200_333_9, 0.841_051_34, 0.232_053_43);

pub(super) const RECT_AVAILABLE_LIST: [f32; 4] = frac_rect(0.500_625_8, 0.242_070_12, 0.844_806, 0.782_971_6);

pub(super) const RECT_PURCHASED_LIST: [f32; 4] = frac_rect(0.168_961_2, 0.242_070_12, 0.486_858_58, 0.782_971_6);

pub(super) const RECT_SPENT_LABEL: [f32; 4] = frac_rect(0.143_929_91, 0.792_988_3, 0.424_280_35, 0.824_707_87);

pub(super) const RECT_SPENT_VALUE: [f32; 4] = frac_rect(0.431_789_73, 0.789_649_4, 0.505_632_04, 0.821_368_93);

pub(super) const RECT_LEFT_LABEL: [f32; 4] = frac_rect(0.162_703_38, 0.818_030_06, 0.424_280_35, 0.849_749_57);

pub(super) const RECT_LEFT_VALUE: [f32; 4] = frac_rect(0.431_789_73, 0.821_368_93, 0.505_632_04, 0.853_088_5);

pub(super) const RECT_SAVE_BTN: [f32; 4] = frac_rect(0.415_519_4, 0.881_469_13, 0.488_110_13, 0.978_297_2);

pub(super) const RECT_ACCEPT_BTN: [f32; 4] = frac_rect(0.525_657_06, 0.881_469_13, 0.598_247_8, 0.978_297_2);

pub(super) const RECT_EXIT_BTN: [f32; 4] = frac_rect(0.635_794_76, 0.881_469_13, 0.708_385_47, 0.978_297_2);

// Form 15 rectangles (`civbuilder_new_civilization_form`, `dbuiforms.csv` row 15)
pub(super) const RECT_NAME_BG: [f32; 4] = frac_rect(0.250_312_9, 0.333_889_8, 0.749_687_14, 0.666_110_16);

pub(super) const RECT_NAME_LABEL: [f32; 4] = frac_rect(0.275_344_2, 0.400_667_8, 0.724_655_8, 0.442_404);

pub(super) const RECT_NAME_EDIT: [f32; 4] = frac_rect(0.350_438_06, 0.459_098_5, 0.649_561_94, 0.492_487_5);

pub(super) const RECT_NAME_OK: [f32; 4] = frac_rect(0.350_438_06, 0.565_943_24, 0.493_116_4, 0.599_332_2);

pub(super) const RECT_NAME_CANCEL: [f32; 4] = frac_rect(0.506_883_6, 0.565_943_24, 0.649_561_94, 0.599_332_2);

// Form 16 rectangles (`civbuilder_save_civilization_form`; background row 42 clipped to form rect `dbuiforms.csv`)
pub(super) const RECT_DIALOG_BG: [f32; 4] = frac_rect(0.250_312_9, 0.250_417_35, 0.749_687_14, 0.749_582_65);

pub(super) const RECT_SAVE_PANEL_BG: [f32; 4] = frac_rect(0.250_312_9, 0.250_417_35, 0.750_938_65, 0.751_252_1);

pub(super) const RECT_SAVE_TITLE: [f32; 4] = frac_rect(0.275_344_2, 0.267_111_87, 0.724_655_8, 0.310_517_52);

pub(super) const RECT_SAVE_NAME_LABEL: [f32; 4] = frac_rect(0.275_344_2, 0.317_195_33, 0.460_575_73, 0.348_914_86);

pub(super) const RECT_SAVE_NAME_EDIT: [f32; 4] = frac_rect(0.463_078_86, 0.317_195_33, 0.724_655_8, 0.348_914_86);

pub(super) const RECT_SAVE_LIST: [f32; 4] = frac_rect(0.275_344_2, 0.367_278_78, 0.724_655_8, 0.682_804_7);

pub(super) const RECT_SAVE_DELETE: [f32; 4] = frac_rect(0.275_344_2, 0.701_168_6, 0.424_280_35, 0.732_888_16);

pub(super) const RECT_SAVE_OK: [f32; 4] = frac_rect(0.425_531_92, 0.701_168_6, 0.574_468_1, 0.732_888_16);

pub(super) const RECT_SAVE_CANCEL: [f32; 4] = frac_rect(0.575_719_65, 0.701_168_6, 0.724_655_8, 0.732_888_16);

// Form 17 rectangles (`civbuilder_load_civilization_form`)
pub(super) const RECT_LOAD_TITLE: [f32; 4] = frac_rect(0.275_344_2, 0.273_789_64, 0.724_655_8, 0.323_873_13);

pub(super) const RECT_LOAD_LIST: [f32; 4] = frac_rect(0.275_344_2, 0.333_889_8, 0.724_655_8, 0.666_110_16);

pub(super) const RECT_LOAD_DELETE: [f32; 4] = frac_rect(0.275_344_2, 0.684_474_1, 0.424_280_35, 0.716_193_7);

pub(super) const RECT_LOAD_OK: [f32; 4] = frac_rect(0.425_531_92, 0.684_474_1, 0.574_468_1, 0.716_193_7);

pub(super) const RECT_LOAD_CANCEL: [f32; 4] = frac_rect(0.575_719_65, 0.684_474_1, 0.724_655_8, 0.716_193_7);

// Colours (`dbuicontrols.csv` & `civ_list.rs`)
pub(super) const DARK_BLUE_TEXT: Color = Color::from_rgb8(0, 0, 100);

pub(super) const UPGRADE_SELECTED_BG: Color = Color::from_rgba8(240, 245, 67, 0.72);

pub(super) const UPGRADE_HOVER_BG: Color = Color::from_rgba8(240, 245, 67, 0.35);

pub(super) const FILE_LIST_BG: Color = Color::from_rgba8(0, 0, 0, 0.5);

pub(super) const FILE_SELECTED_BG: Color = Color::from_rgba8(50, 90, 150, 0.85);

pub(super) const FILE_HOVER_BG: Color = Color::from_rgba8(40, 60, 95, 0.65);

/// Scrollbar width and button size in the original list layout.
pub(crate) const SCROLL_BAR_WIDTH: f32 = 20.0;

pub(super) const SCROLL_BUTTON_SIZE: f32 = 20.0;

pub(super) const UPGRADE_SCROLL_BG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.2);

pub(super) const UPGRADE_ROW_HEIGHT: f32 = 15.0;

pub(super) const FILE_ROW_HEIGHT: f32 = 16.0;
