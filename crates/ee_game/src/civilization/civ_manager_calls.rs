//! Premade civilization list presentation for the builder.

use crate::civilization::civ_list::add_line;
use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::civ_whole::CivCatalog;

/// `FillCivilizationList` of the eras' name ids and the premade civilizations' era and name ids: the list `list`
/// emptied, then per era with a name its header line (`<era>/0/Category`) and a line per civilization of that era
/// with a name (`<era>/<name>/ / / / / `) (its line 0 selected by the caller when it takes tabs).
pub(crate) fn fill_civilization_list_of<H: CivCatalog>(
    h: &mut H,
    list: &mut CivListBox,
    eras: &[i32],
    civilizations: &[(i32, i32)],
) {
    list.delete_all();
    for &era in eras {
        let Some(category) = h.string(era as u32).found() else { continue };
        let mut header = category.clone();
        header.extend_from_slice(b"/0/Category");
        add_line(h, list, &header);
        for &(_, name_id) in civilizations.iter().filter(|&&(e, _)| e == era) {
            let Some(name) = h.string(name_id as u32).found() else { continue };
            let mut line = category.clone();
            line.push(b'/');
            line.extend_from_slice(&name);
            line.extend_from_slice(b"/ / / / / ");
            add_line(h, list, &line);
        }
    }
}
