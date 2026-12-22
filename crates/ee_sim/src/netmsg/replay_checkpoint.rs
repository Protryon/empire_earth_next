//! Remote input state between batches. The containing save supplies the
//! section length. Keep the remaining packet tape and match rules separate.
use super::{Cursor, DaylightCommand};

impl Cursor {
    /// EERC v1 stores the wrapping input count, all player selection IDs
    /// and a byte per queued daylight action, in delivery order.
    pub fn checkpoint(&self) -> Result<Vec<u8>, &'static str> {
        let count = u32::try_from(self.pending_daylight.len()).map_err(|_| "daylight queue too long")?;
        let mut bytes = b"EERC\x01".to_vec();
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
        let body = bytes.strip_prefix(b"EERC\x01").ok_or("unknown replay cursor version")?;
        let (count, body) = body.split_first_chunk::<4>().ok_or("missing command count")?;
        let (selection, body) = body.split_first_chunk::<16>().ok_or("missing selection IDs")?;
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
        Ok(Self { processed: i32::from_le_bytes(*count), selection: *selection, pending_daylight })
    }
}
