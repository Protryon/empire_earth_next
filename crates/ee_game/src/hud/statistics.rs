//! Statistics panel. Selecting it sets the victory conditions once.
//! Each subsequent refresh only needs the local conversion count.

pub(crate) const STATISTICS_PANEL: u32 = 1;
#[cfg(not(test))]
const CONVERSIONS: u32 = 95;
#[cfg(not(test))]
const WONDERS_TO_WIN: u32 = 96;
#[cfg(not(test))]
const WONDERS_AVAILABLE: u32 = 97;

fn shown_epoch(start: i32, end: i32) -> i32 {
    (start + 2).min(end).max(3)
}

// Resource text uses the game's byte encoding. Its fields occupy exactly
// eighteen bytes, even when the localized text is longer.
fn field(text: &[u8]) -> [u8; 18] {
    let mut out = [b' '; 18];
    let n = out.len().min(text.len());
    out[..n].copy_from_slice(&text[..n]);
    out
}

fn count_line(label: &[u8], count: i32, limit: Option<i32>) -> Vec<u8> {
    // The original precision counts digits independently of the sign.
    fn number(n: i32) -> String {
        let sign = if n < 0 { "-" } else { "" };
        format!("{sign}{:04}", n.unsigned_abs())
    }
    let mut line = field(label).to_vec();
    line.extend_from_slice(b"  ");
    line.extend_from_slice(number(count).as_bytes());
    if let Some(limit) = limit {
        line.push(b'/');
        line.extend_from_slice(number(limit).as_bytes());
    }
    line
}

fn epoch_line(label: &[u8], title: &[u8]) -> Vec<u8> {
    let mut line = field(label).to_vec();
    line.push(b' ');
    line.extend_from_slice(&field(title));
    line
}

#[cfg(not(test))]
pub(crate) fn select(world: &ee_sim::World) {
    use crate::iced_ui::hud_model::record_label;
    use crate::ui_host::game_calls::string;
    let wonders = crate::ui_runtime::uit_direct::group_wonders_to_win(world);
    record_label(WONDERS_TO_WIN, &count_line(&string(30409), wonders, None));
    let epoch = ee_sim::world::WorldView::from_world(world)
        .and_then(|view| view.current_player_in(world))
        .and_then(|player| player.player().objects.mTechnologies)
        .map(|id| {
            let tree = world.tech().tree_fields(id);
            world.tech().epoch_title_id(shown_epoch(tree.mStartEpoch, tree.mEndEpoch))
        })
        .expect("a live tech tree");
    record_label(WONDERS_AVAILABLE, &epoch_line(&string(30408), &string(epoch as u32)));
    refresh(world);
}

#[cfg(not(test))]
pub(crate) fn refresh(world: &ee_sim::World) {
    use crate::iced_ui::hud_model::{label_changed, record_label};
    if crate::editor::es_direct::current_player(world) == 0 {
        return;
    }
    let conversions = crate::ui_host::ui15a_direct::group_conversions(world);
    let limit = crate::ui_runtime::uit_lobby::group_conversions_max();
    let line = count_line(&crate::ui_host::game_calls::string(30410), conversions, Some(limit));
    if label_changed(CONVERSIONS, &line) {
        record_label(CONVERSIONS, &line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn epoch_is_two_past_start_bounded_by_end_and_bronze() {
        assert_eq!(shown_epoch(1, 14), 3);
        assert_eq!(shown_epoch(5, 14), 7);
        assert_eq!(shown_epoch(5, 6), 6);
        assert_eq!(shown_epoch(0, 2), 3);
    }

    #[test]
    fn fixed_width_labels_match_the_original_bytes() {
        assert_eq!(count_line(b"Wonders", 2, None), b"Wonders             0002");
        assert_eq!(epoch_line(b"Available in the epoch", b"Bronze"), b"Available in the e Bronze            ");
        assert_eq!(count_line(b"C", 3, Some(25)), b"C                   0003/0025");
        assert_eq!(count_line(b"C", -3, Some(10000)), b"C                   -0003/10000");
        assert_eq!(field(&[0xff; 19]), [0xff; 18]);
    }
}
