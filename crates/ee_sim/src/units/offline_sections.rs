pub(super) fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), &'static str> {
    let len = u32::try_from(bytes.len()).map_err(|_| "oversized checkpoint field")?;
    out.extend(len.to_le_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

pub(super) struct Reader<'a>(pub(super) &'a [u8]);

impl<'a> Reader<'a> {
    pub(super) fn read<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
        let (bytes, tail) = self.0.split_first_chunk::<N>().ok_or("truncated checkpoint")?;
        self.0 = tail;
        Ok(*bytes)
    }

    pub(super) fn bytes(&mut self) -> Result<&'a [u8], &'static str> {
        let length = u32::from_le_bytes(self.read()?) as usize;
        let (bytes, tail) = self.0.split_at_checked(length).ok_or("truncated checkpoint field")?;
        self.0 = tail;
        Ok(bytes)
    }
}
