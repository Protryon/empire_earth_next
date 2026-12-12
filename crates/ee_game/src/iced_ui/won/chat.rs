//! ChatCtrl.cfg gives each input its own 100 sent lines and a 256-character limit.
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recall {
    Older,
    Newer,
}

#[derive(Default)]
pub struct ChatInput {
    pub value: String,
    sent: VecDeque<String>,
    browsing: Option<(usize, String)>,
}

impl ChatInput {
    pub fn edit(&mut self, value: String) {
        self.value = value.chars().take(256).collect();
        self.browsing = None;
    }

    pub fn submit(&mut self) {
        self.browsing = None;
        if self.sent.len() == 100 {
            self.sent.pop_front();
        }
        self.sent.push_back(std::mem::take(&mut self.value));
    }

    pub fn recall(&mut self, direction: Recall) {
        if self.sent.is_empty() {
            return;
        }
        let (index, draft) = match self.browsing.take() {
            Some(state) => state,
            None if direction == Recall::Newer => return,
            None => (self.sent.len(), std::mem::take(&mut self.value)),
        };
        let next = match direction {
            Recall::Older => index.saturating_sub(1),
            Recall::Newer => index + 1,
        };
        if let Some(line) = self.sent.get(next) {
            self.value.clone_from(line);
            self.browsing = Some((next, draft));
        } else {
            self.value = draft;
        }
    }
}

pub fn with_history<'a, M: Clone + 'a, R: ee_iced::UiRenderer + 'a>(
    input: iced_widget::TextInput<'a, M, iced_core::Theme, R>,
    recall: fn(Recall) -> M,
) -> ee_iced::KeyShortcuts<'a, M, R> {
    use iced_core::keyboard::key::Named;
    ee_iced::KeyShortcuts::for_text_input(input)
        .on_key(Named::ArrowUp, recall(Recall::Older))
        .on_key(Named::ArrowDown, recall(Recall::Newer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recall_stops_at_one_hundred_lines_and_restores_the_unsent_draft() {
        let mut field = ChatInput::default();
        for n in 0..103 {
            field.edit(n.to_string());
            field.submit();
        }
        field.edit("draft".into());
        for _ in 0..110 {
            field.recall(Recall::Older);
        }
        assert_eq!(field.value, "3");
        for _ in 0..99 {
            field.recall(Recall::Newer);
        }
        assert_eq!(field.value, "102");
        field.recall(Recall::Newer);
        assert_eq!(field.value, "draft");
        field.recall(Recall::Older);
        field.edit("edited".into());
        field.recall(Recall::Newer);
        assert_eq!(field.value, "edited");
    }
}
