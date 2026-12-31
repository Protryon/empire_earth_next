//! Remote input state between batches. The containing save supplies the
//! section length. Keep the remaining packet tape and match rules separate.
use super::{Cursor, DaylightCommand};

impl Cursor {
    /// EERC v2 adds the last player's selection ID after the original
    /// entries for Gaia and players 1..=15. Keep reading v1 checkpoints.
    pub fn checkpoint(&self) -> Result<Vec<u8>, &'static str> {
        let count = u32::try_from(self.pending_daylight.len()).map_err(|_| "daylight queue too long")?;
        let mut bytes = b"EERC\x02".to_vec();
        bytes.extend(self.processed.to_le_bytes());
        bytes.extend(self.selection);
        bytes.extend(count.to_le_bytes());
        bytes.extend(self.pending_daylight.iter().map(|command| match command {
            DaylightCommand::Toggle => 0,
            DaylightCommand::Snap => 1,
        }));
        Ok(bytes)
    }

    pub fn restore(bytes: &[u8]) -> Result<Self, &'static str> {
        let (size, body) = match bytes {
            [b'E', b'E', b'R', b'C', 1, body @ ..] => (16, body),
            [b'E', b'E', b'R', b'C', 2, body @ ..] => (super::SEATS, body),
            _ => return Err("unknown replay cursor version"),
        };
        let (count, body) = body.split_first_chunk::<4>().ok_or("missing command count")?;
        let (saved, body) = body.split_at_checked(size).ok_or("missing selection IDs")?;
        let mut selection = [0; super::SEATS];
        selection[..size].copy_from_slice(saved);
        let (length, queue) = body.split_first_chunk::<4>().ok_or("missing queue length")?;
        if u32::from_le_bytes(*length) as usize != queue.len() {
            return Err("wrong daylight queue length");
        }
        let pending_daylight = queue
            .iter()
            .map(|byte| match byte {
                0 => Ok(DaylightCommand::Toggle),
                1 => Ok(DaylightCommand::Snap),
                _ => Err("unknown daylight action"),
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { processed: i32::from_le_bytes(*count), selection, pending_daylight })
    }
}
