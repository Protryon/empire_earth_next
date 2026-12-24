//! Premade civilization list presentation for the builder.

use crate::civilization::civ_list::CivilizationLine;
use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::civ_whole::CivCatalog;

/// `FillCivilizationList` of the eras' name ids and the premade civilizations' era and name ids: the list `list`
/// emptied, then per era with a name its heading and a line per civilization of that era with a name (its line 0
/// selected by the caller when it takes tabs).
pub(crate) fn fill_civilization_list_of<H: CivCatalog>(
    h: &mut H,
    list: &mut CivListBox<CivilizationLine>,
    eras: &[i32],
    civilizations: &[(i32, i32)],
) {
    list.delete_all();
    for &era in eras {
        let Some(name) = h.string(era as u32).found() else { continue };
        list.lines.push(CivilizationLine::Era(name));
        for &(_, name_id) in civilizations.iter().filter(|&&(e, _)| e == era) {
            list.lines.extend(h.string(name_id as u32).found().map(CivilizationLine::Civilization));
        }
    }
}
