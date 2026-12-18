//! Format gameplay notices using the receiving game's localized strings.
use super::WorldCell;
use ee_sim::world::{outputs::Acquired, ui_posts::ChatMessage};

/// `sprintf(out, format, text)` for a format of `%s` and `%%` conversions (each `%s` takes `text`).
fn format_result(format: &[u8], text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(format.len() + text.len());
    let mut i = 0;
    while i < format.len() {
        match (format[i], format.get(i + 1)) {
            (b'%', Some(b's')) => {
                out.extend_from_slice(text);
                i += 2;
            }
            (b'%', Some(b'%')) => {
                out.push(b'%');
                i += 2;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[test]
fn result_format_preserves_the_name_and_escaped_percent() {
    let line = format_result(b"Player '%s' is victorious! 100%%", b"Rome - (Ann)");
    assert_eq!(line, b"Player 'Rome - (Ann)' is victorious! 100%");
}

/// Replace the first placeholder only, preserving the localized string's bytes.
fn adaptation_message(format: &[u8], name: &[u8]) -> Vec<u8> {
    let Some(pos) = format.windows(2).position(|w| w == b"%s") else { return format.to_vec() };
    [&format[..pos], name, &format[pos + 2..]].concat()
}

/// Preserve the original resource adapter's inverted result. Finding either
/// string stopped the formatter, leaving the acquisition name empty.
fn upgrade_text(
    value: f32,
    category: Option<Vec<u8>>,
    attribute: impl FnOnce() -> Option<Vec<u8>>,
    power: impl FnOnce() -> bool,
) -> Vec<u8> {
    if category.is_some() || attribute().is_some() || power() {
        return Vec::new();
    }
    let percent = (value * 100. + 0.5) as i32;
    format!(":  {percent}%").into_bytes()
}

fn resource(id: i32) -> Option<Vec<u8>> {
    let Some(mut text) = ee_base::util::strings::resource_string_for_get(id as u16) else {
        ee_base::error::record_native_error(1814);
        return None;
    };
    if let Some(end) = text.iter().position(|&b| b == 0) {
        text.truncate(end);
    }
    Some(text)
}

/// `IDS_YOU_HAVE_RECEIVED`, `IDS_IN_INSURANCE`, `IDS_RESOURCE_NAME_BASE` (ee/EEStringIDs.h)
const IDS_YOU_HAVE_RECEIVED: i64 = 5860;
const IDS_IN_INSURANCE: i64 = 5861;
const IDS_RESOURCE_NAME_BASE: i64 = 30114;

/// PayInsurance's notice "You have received <amount> <resource> in insurance" (NUL-terminated), as the original built
/// it: `gResource->GetString` of each part (a missing string leaves the part as it was), the amount's `"%ld"`.
fn insurance_text(resource: i64, shown: i64) -> Vec<u8> {
    let get = |id: i64| {
        ee_base::util::strings::resource_string_for_get(id as u16).map(|mut text| {
            text.pop();
            text
        })
    };
    let mut text = get(IDS_YOU_HAVE_RECEIVED).unwrap_or_default();
    text.extend_from_slice(format!("{} ", shown as i32).as_bytes());
    let mut part = get(resource.wrapping_add(IDS_RESOURCE_NAME_BASE)).unwrap_or_default();
    text.extend_from_slice(&part);
    if let Some(in_insurance) = get(IDS_IN_INSURANCE) {
        part = in_insurance;
    }
    text.extend_from_slice(&part);
    text.push(0);
    text
}

impl WorldCell {
    pub(crate) fn announce_result(&self, won: bool, name: &[u8]) {
        const GAME: u16 = 31813;
        const DEFEATED: u16 = 31814;
        const VICTORIOUS: u16 = 31815;
        let resource = |id| {
            let mut text = ee_base::util::strings::resource_string_for_get(id).unwrap_or_default();
            text.pop();
            text
        };
        let reason = resource(if won { VICTORIOUS } else { DEFEATED });
        let title = resource(GAME);
        let line = format_result(&reason, name);
        let shared = self.shared();
        let message = ChatMessage::announcement(shared.ui.chat_time(), [1.0; 3], &title, &line);
        shared.ui.post_chat(message);
    }

    pub(super) fn announce_adaptation(&self, colour: [f32; 3], name: &[u8], acquired: Acquired) {
        let label = match acquired {
            Acquired::Power(power) => resource((power as i32).wrapping_add(32780)).unwrap_or_default(),
            Acquired::Upgrade { value, category, attribute, power } => {
                upgrade_text(value, resource(category), || resource(attribute), || power)
            }
            Acquired::Unknown => Vec::new(),
        };
        let text = adaptation_message(&resource(32900).unwrap_or_default(), &label);
        let shared = self.shared();
        shared.ui.post_chat(ChatMessage::announcement(shared.ui.chat_time(), colour, name, &text));
    }

    pub(super) fn announce_insurance(&self, colour: [f32; 3], resource: i64, shown: i32) {
        let text = insurance_text(resource, shown.into());
        self.shared().ui.post_chat(ChatMessage::insurance(colour, text.strip_suffix(&[0]).unwrap_or(&text)));
    }
}

#[test]
fn insurance_amount_precedes_the_resource() {
    let text = insurance_text(3, 100);
    assert_eq!(text.last(), Some(&0));
    let amount = text.windows(4).position(|w| w == b"100 ");
    assert!(amount.is_some(), "{:?}", String::from_utf8_lossy(&text));
}

#[test]
fn adaptation_format_preserves_the_remaining_bytes() {
    assert_eq!(adaptation_message(b"\xff%s:%s", b"name"), b"\xffname:%s");
    assert_eq!(adaptation_message(b"literal", b"name"), b"literal");
}

#[test]
fn upgrade_text_preserves_the_resource_adapters_inverted_result() {
    assert_eq!(upgrade_text(0.105, None, || None, || false), b":  11%");
    assert!(upgrade_text(0.105, Some(vec![1]), || panic!(), || panic!()).is_empty());
    assert!(upgrade_text(0.105, None, || Some(vec![2]), || panic!()).is_empty());
    assert!(upgrade_text(0.105, None, || None, || true).is_empty());
}
