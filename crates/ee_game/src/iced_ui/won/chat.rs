//! ChatCtrl.cfg gives each input its own 100 sent lines and a 256-character limit.
use ee_won_lobby::lanview::WhisperTarget;
use std::collections::VecDeque;

/// Result of parsing a chat input line (a whisper: `/<whisper command> <user> <msg>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParsedChat {
    Room(String),
    Whisper { target: String, text: String },
    Reply(String),
    Clear,
}

/// The whisper commands of a `ChatCommandLogic.Whisper` text ("w, whisper, t, tell"): the names, without the `/`.
pub fn whisper_commands(list: &str) -> impl Iterator<Item = &str> {
    // ChatCommandParser uses its built-in short name when no aliases are configured.
    let list = if list.trim_matches(|c: char| c == ',' || c.is_whitespace()).is_empty() { "w" } else { list };
    list.split(',').map(str::trim).filter(|c| !c.is_empty())
}

/// Parse chat using the installed whisper commands and built-in reply aliases.
pub fn parse_chat_input(raw: &str, whisper: &str) -> Option<ParsedChat> {
    parse_chat_commands(raw, whisper, "", "")
}

pub fn whisper_prefix(aliases: &str, name: &str) -> String {
    let command = whisper_commands(aliases).next().unwrap_or_default();
    if name.contains(char::is_whitespace) || name.contains('"') {
        format!("/{command} \"{}\" ", name.replace('"', "\"\""))
    } else {
        format!("/{command} {name} ")
    }
}

pub fn parse_chat_commands(raw: &str, whisper: &str, reply: &str, clear: &str) -> Option<ParsedChat> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let Some(command) = trimmed.strip_prefix('/') else { return Some(ParsedChat::Room(trimmed.to_owned())) };
    let (name, rest) = command.split_once(char::is_whitespace).unwrap_or((command, ""));
    if ["r", "reply"]
        .into_iter()
        .chain(reply.split(',').map(str::trim))
        .any(|alias| !alias.is_empty() && alias.eq_ignore_ascii_case(name))
    {
        return Some(ParsedChat::Reply(rest.trim().to_owned()));
    }
    if !whisper_commands(whisper).chain(["w", "whisper", "t", "tell"]).any(|c| c.eq_ignore_ascii_case(name)) {
        if ["clr", "cls", "clear"]
            .into_iter()
            .chain(clear.split(',').map(str::trim))
            .any(|alias| !alias.is_empty() && alias.eq_ignore_ascii_case(name))
        {
            return Some(ParsedChat::Clear);
        }
        return Some(ParsedChat::Room(trimmed.to_owned()));
    }
    // GetToken accepts a quoted player name. Never reinterpret an incomplete
    // whisper as a broadcast or silently shorten its recipient to one word.
    let rest = rest.trim_start();
    let (target, msg) = if let Some(mut rest) = rest.strip_prefix('"') {
        let mut target = String::new();
        loop {
            let (part, tail) = rest.split_once('"')?;
            target.push_str(part);
            if let Some(after_quote) = tail.strip_prefix('"') {
                target.push('"');
                rest = after_quote;
            } else {
                break (target, tail.strip_prefix(char::is_whitespace)?);
            }
        }
    } else {
        let (target, msg) = rest.split_once(char::is_whitespace)?;
        (target.to_owned(), msg)
    };
    let msg = msg.trim();
    if target.trim().is_empty() || msg.is_empty() {
        return None;
    }
    Some(ParsedChat::Whisper { target, text: msg.to_owned() })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recall {
    Older,
    Newer,
}

#[derive(Default)]
pub struct ChatInput {
    pub value: String,
    reply_draft: Option<WhisperTarget>,
    sent: VecDeque<String>,
    browsing: Option<(usize, String)>,
}

impl ChatInput {
    pub fn edit(&mut self, value: String) {
        self.value = value.chars().take(256).collect();
        self.browsing = None;
    }

    /// Bind /r at the start of the edit, so incoming chat cannot redirect a draft.
    pub fn edit_message(&mut self, value: String, whisper: &str, reply: &str, peer: Option<&WhisperTarget>) {
        let is_reply =
            |value: &str| matches!(parse_chat_commands(value, whisper, reply, ""), Some(ParsedChat::Reply(_)));
        if is_reply(&value) && !is_reply(&self.value) {
            self.reply_draft = peer.cloned();
        }
        self.edit(value);
    }

    pub fn reply(&mut self, aliases: &str, peer: Option<&WhisperTarget>, text: &str) -> Option<WhisperTarget> {
        let target = self.reply_draft.clone().filter(|t| peer == Some(t))?;
        let prefix = whisper_prefix(aliases, &target.name);
        if text.is_empty() {
            self.edit(prefix);
            return None;
        }
        // Recall the explicit recipient, so history cannot follow a different whisper.
        self.edit(format!("{prefix}{text}"));
        self.submit();
        Some(target)
    }

    pub fn submit(&mut self) {
        self.reply_draft = None;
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
