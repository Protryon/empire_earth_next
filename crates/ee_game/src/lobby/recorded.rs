//! What the recordings of the original's setup (`golden_lobby*.txt`) have of its controls. A text or the visibility of
//! one is the iced screen's now, which shows it from its own snapshot, so the replays compare all but those.

/// Whether a recorded line sets a text or the visibility of one of the setup's controls (the load screen's are recorded
/// as 400 and their number).
pub(crate) fn is_shown_only(line: &str) -> bool {
    let mut words = line.strip_prefix("  ").unwrap_or("").split(' ');
    let what = words.next();
    let of_setup = |control: Option<&str>| control.unwrap().parse::<u32>().unwrap() < 400;
    matches!(what, Some("mode" | "text")) && of_setup(words.next())
}

/// A recording's lines without those, and without the display modes (` m30=1`) among a row's or the form's values.
pub(crate) fn held_values(golden: &str) -> Vec<String> {
    let is_mode = |field: &str| field.strip_prefix('m').is_some_and(|f| f.starts_with(|c: char| c.is_ascii_digit()));
    golden
        .lines()
        .filter(|line| !is_shown_only(line))
        .map(|line| {
            if line.starts_with("  row ") || line.starts_with("  form ") {
                line.split(' ').filter(|field| !is_mode(field)).collect::<Vec<_>>().join(" ")
            } else {
                line.to_owned()
            }
        })
        .collect()
}
