//! Premade civilization list presentation for the builder.

use crate::civilization::civ_whole::CbHost;

/// `FillCivilizationList` of the eras' name ids and the premade civilizations' era and name ids: the list `list`
/// emptied, then per era with a name its header line (`<era>/0/Category`) and a line per civilization of that era
/// with a name (`<era>/<name>/ / / / / `) (the list's ops through `h`: a model-backed screen's list,
/// `civ_list_state::OwnList`; its line 0 selected by the caller when it takes tabs).
pub(crate) fn fill_civilization_list_of<H: CbHost>(
    h: &mut H,
    list: usize,
    eras: &[i32],
    civilizations: &[(i32, i32)],
    sim_world: &mut ee_sim::World,
) {
    use crate::civilization::civ_whole::{Cb, EE_SCREENS_CBW_L_DELETE_ALL};
    h.v(EE_SCREENS_CBW_L_DELETE_ALL, list, 0, 0, 0, sim_world);
    for &era in eras {
        let (error, category) = h.string(era as i64, sim_world);
        if error != 0 {
            continue;
        }
        let mut header = category.clone();
        header.extend_from_slice(b"/0/Category");
        crate::civilization::civ_list::add_line(h, list, &header, sim_world);
        for &(_, name_id) in civilizations.iter().filter(|&&(e, _)| e == era) {
            let (error, name) = h.string(name_id as i64, sim_world);
            if error != 0 {
                continue;
            }
            let mut line = category.clone();
            line.push(b'/');
            line.extend_from_slice(&name);
            line.extend_from_slice(b"/ / / / / ");
            crate::civilization::civ_list::add_line(h, list, &line, sim_world);
        }
    }
}
