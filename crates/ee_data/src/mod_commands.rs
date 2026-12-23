//! A mod's commands (`ee.command`, docs/MODS.md "Commands"): what a player asks of the game through a mod. A command
//! travels as one of the player's inputs, and each player's game runs its handler in the same tick. The limits are
//! OpenEE64's.

/// The values a command carries besides its player.
pub const MOST_VALUES: usize = 5;
/// A command's name and a mod's id, in bytes.
pub const LONGEST_NAME: usize = 64;
/// A text value, in bytes.
pub const LONGEST_TEXT: usize = 255;
/// The whole message, in bytes. A client's packet holds no more.
pub const LONGEST_MESSAGE: usize = 0x200;
/// What of it is the command's: the rest is the header, the selection's number and this part's length.
pub const LONGEST_PAYLOAD: usize = LONGEST_MESSAGE - 9;

#[derive(Clone, Debug, PartialEq)]
pub enum CommandValue {
    Whole(i32),
    /// Never infinite or not a number.
    Number(f64),
    YesNo(bool),
    Text(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModCommand {
    /// The id of the mod whose command it is.
    pub owner: String,
    pub name: String,
    pub values: Vec<CommandValue>,
}

const WHOLE: u8 = 1;
const NUMBER: u8 = 2;
const YES_NO: u8 = 3;
const TEXT: u8 = 4;

/// Why a command cannot have this name.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > LONGEST_NAME {
        return Err(format!("a command's name is 1 to {LONGEST_NAME} bytes"));
    }
    Ok(())
}

impl ModCommand {
    /// The command's part of its message, or why it cannot be sent.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        check_name(&self.name)?;
        if self.owner.is_empty() || self.owner.len() > LONGEST_NAME {
            return Err(format!("a mod with commands has an Id of 1 to {LONGEST_NAME} bytes"));
        }
        if self.values.len() > MOST_VALUES {
            return Err(format!("a command carries {MOST_VALUES} values at most"));
        }
        let mut bytes = Vec::new();
        for text in [&self.owner, &self.name] {
            put_text(&mut bytes, text.as_bytes());
        }
        bytes.push(self.values.len() as u8);
        for value in &self.values {
            match value {
                CommandValue::Whole(n) => {
                    bytes.push(WHOLE);
                    bytes.extend(n.to_le_bytes());
                }
                CommandValue::Number(n) if n.is_finite() => {
                    bytes.push(NUMBER);
                    bytes.extend(n.to_le_bytes());
                }
                CommandValue::Number(_) => return Err("a command's number is finite".to_string()),
                CommandValue::YesNo(b) => bytes.extend([YES_NO, u8::from(*b)]),
                CommandValue::Text(text) if text.len() <= LONGEST_TEXT => {
                    bytes.push(TEXT);
                    put_text(&mut bytes, text);
                }
                CommandValue::Text(_) => return Err(format!("a command's text is {LONGEST_TEXT} bytes at most")),
            }
        }
        if bytes.len() > LONGEST_PAYLOAD {
            return Err(format!(
                "the command's values are longer than a command carries ({LONGEST_MESSAGE} bytes in all)"
            ));
        }
        Ok(bytes)
    }

    /// The command that another player's machine sent; None for bytes that [`Self::encode`] never makes.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > LONGEST_PAYLOAD {
            return None;
        }
        let mut rest = bytes;
        let name = |rest: &mut &[u8]| {
            let text = String::from_utf8(take_text(rest)?.to_vec()).ok()?;
            (1..=LONGEST_NAME).contains(&text.len()).then_some(text)
        };
        let (owner, command) = (name(&mut rest)?, name(&mut rest)?);
        let count = usize::from(take::<1>(&mut rest)?[0]);
        if count > MOST_VALUES {
            return None;
        }
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(match take::<1>(&mut rest)?[0] {
                WHOLE => CommandValue::Whole(i32::from_le_bytes(take(&mut rest)?)),
                NUMBER => CommandValue::Number(Some(f64::from_le_bytes(take(&mut rest)?)).filter(|n| n.is_finite())?),
                YES_NO => match take::<1>(&mut rest)?[0] {
                    0 => CommandValue::YesNo(false),
                    1 => CommandValue::YesNo(true),
                    _ => return None,
                },
                TEXT => CommandValue::Text(take_text(&mut rest)?.to_vec()),
                _ => return None,
            });
        }
        rest.is_empty().then_some(Self { owner, name: command, values })
    }
}

/// (a text's length is checked before: it fits a byte)
fn put_text(bytes: &mut Vec<u8>, text: &[u8]) {
    bytes.push(text.len() as u8);
    bytes.extend(text);
}

fn take<const N: usize>(rest: &mut &[u8]) -> Option<[u8; N]> {
    let (taken, after) = rest.split_first_chunk::<N>()?;
    *rest = after;
    Some(*taken)
}

fn take_text<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let length = usize::from(take::<1>(rest)?[0]);
    let (text, after) = rest.split_at_checked(length)?;
    *rest = after;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(values: Vec<CommandValue>) -> ModCommand {
        ModCommand { owner: "a.mod".into(), name: "buy".into(), values }
    }

    #[test]
    fn a_command_comes_back_as_it_was_sent() {
        for values in [
            vec![],
            vec![
                CommandValue::Whole(i32::MIN),
                CommandValue::Number(-0.1),
                CommandValue::YesNo(true),
                CommandValue::Text(b"a\0\xff".to_vec()),
                CommandValue::Text(Vec::new()),
            ],
            vec![CommandValue::Text(vec![b'x'; LONGEST_TEXT])],
        ] {
            let sent = command(values);
            assert_eq!(ModCommand::decode(&sent.encode().unwrap()), Some(sent));
        }
    }

    #[test]
    fn what_does_not_fit_is_not_sent() {
        let text = |length: usize| CommandValue::Text(vec![b'x'; length]);
        let refused = |c: &ModCommand| c.encode().unwrap_err();
        assert!(refused(&command(vec![CommandValue::YesNo(true); 6])).contains("5 values"));
        assert!(refused(&command(vec![text(256)])).contains("255 bytes"));
        assert!(refused(&command(vec![CommandValue::Number(f64::NAN)])).contains("finite"));
        // the longest that fits, and one byte more
        let used = command(vec![text(255), text(0)]).encode().unwrap().len();
        let last = LONGEST_PAYLOAD - used;
        assert_eq!(command(vec![text(255), text(last)]).encode().unwrap().len(), LONGEST_PAYLOAD);
        assert!(refused(&command(vec![text(255), text(last + 1)])).contains("512 bytes"));
        for name in [String::new(), "n".repeat(65)] {
            assert!(refused(&ModCommand { name, ..command(vec![]) }).contains("name"));
        }
        assert!(refused(&ModCommand { owner: "o".repeat(65), ..command(vec![]) }).contains("Id"));
    }

    #[test]
    fn bytes_that_no_game_sends_are_no_command() {
        let good = command(vec![CommandValue::Whole(7), CommandValue::Text(b"abc".to_vec())]).encode().unwrap();
        for end in 0..good.len() {
            assert_eq!(ModCommand::decode(&good[..end]), None, "cut at {end}");
        }
        assert_eq!(ModCommand::decode(&[&good[..], &[0]].concat()), None, "a byte too many");
        let head = command(vec![]).encode().unwrap();
        let with = |count: u8, values: &[u8]| [&head[..head.len() - 1], &[count], values].concat();
        assert_eq!(ModCommand::decode(&with(6, &[YES_NO, 0].repeat(6))), None, "six values");
        assert_eq!(ModCommand::decode(&with(1, &[9, 0])), None, "no such kind");
        assert_eq!(ModCommand::decode(&with(1, &[YES_NO, 2])), None, "neither yes nor no");
        assert_eq!(ModCommand::decode(&with(1, &[&[NUMBER][..], &f64::INFINITY.to_le_bytes()].concat())), None);
        assert_eq!(ModCommand::decode(&[1, 0xff, 1, b'a', 0]), None, "no UTF-8");
        assert_eq!(ModCommand::decode(&[0, 1, b'a', 0]), None, "no mod");
        assert_eq!(ModCommand::decode(&vec![0; 4096]), None);
        // (any bytes at all: no panic)
        let mut seed = 1u32;
        for length in 0..2000 {
            let bytes: Vec<u8> = (0..length % 80)
                .map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    (seed >> 16) as u8 % 6
                })
                .collect();
            if let Some(command) = ModCommand::decode(&bytes) {
                assert_eq!(command.encode().unwrap(), bytes);
            }
        }
    }
}
