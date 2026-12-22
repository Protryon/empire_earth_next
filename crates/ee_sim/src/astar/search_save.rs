//! Shared fields for the graph and tile search save formats. Both use little-endian
//! words and distinguish an absent table from a present, empty table.

use crate::units::save_prim::NativeFields;

pub(super) fn write_ints(out: &mut Vec<u8>, values: Option<&[i32]>) {
    out.push(u8::from(values.is_some()));
    if let Some(values) = values {
        out.extend((values.len() as u32).to_le_bytes());
        for value in values {
            out.extend(value.to_le_bytes());
        }
    }
}

pub(super) fn write_flags(out: &mut Vec<u8>, flags: Option<&[u8]>) {
    out.push(u8::from(flags.is_some()));
    if let Some(flags) = flags {
        out.extend((flags.len() as u32).to_le_bytes());
        out.extend_from_slice(flags);
    }
}

pub(super) trait SearchFields {
    fn i32(&mut self) -> Option<i32>;
    fn u32(&mut self) -> Option<u32>;
    fn count(&mut self, element_bytes: usize) -> Option<usize>;
    fn ints(&mut self) -> Option<Option<Vec<i32>>>;
    fn flags(&mut self) -> Option<Option<Vec<u8>>>;
}

impl SearchFields for NativeFields<'_> {
    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.number().ok()
    }

    /// Reject a truncated array before reserving its storage.
    fn count(&mut self, element_bytes: usize) -> Option<usize> {
        let count = self.u32()? as usize;
        (count.checked_mul(element_bytes)? <= self.0.len()).then_some(count)
    }

    fn ints(&mut self) -> Option<Option<Vec<i32>>> {
        if !self.flag().ok()? {
            return Some(None);
        }
        let count = self.count(4)?;
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(self.i32()?);
        }
        Some(Some(values))
    }

    fn flags(&mut self) -> Option<Option<Vec<u8>>> {
        if !self.flag().ok()? {
            return Some(None);
        }
        let count = self.u32()? as usize;
        let (flags, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(Some(flags.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_tables_preserve_presence_counts_and_little_endian_elements() {
        let mut out = Vec::new();
        write_ints(&mut out, None);
        write_ints(&mut out, Some(&[]));
        write_ints(&mut out, Some(&[-2, 0x12345678]));
        write_flags(&mut out, Some(&[0, 255]));
        write_flags(&mut out, Some(&[]));
        write_flags(&mut out, None);
        let bytes = [
            0, 1, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0xfe, 0xff, 0xff, 0xff, 0x78, 0x56, 0x34, 0x12, 1, 2, 0, 0, 0, 0, 255, 1,
            0, 0, 0, 0, 0,
        ];
        assert_eq!(out, bytes);
        let mut fields = NativeFields(&bytes);
        assert_eq!(fields.ints(), Some(None));
        assert_eq!(fields.ints(), Some(Some(vec![])));
        assert_eq!(fields.ints(), Some(Some(vec![-2, 0x12345678])));
        assert_eq!(fields.flags(), Some(Some(vec![0, 255])));
        assert_eq!(fields.flags(), Some(Some(vec![])));
        assert_eq!(fields.flags(), Some(None));
        assert!(fields.0.is_empty());
    }

    #[test]
    fn invalid_presence_and_truncated_or_impossible_counts_are_refused() {
        for bad in [&[2][..], &[1, 0], &[1, 2, 0, 0, 0, 9], &[1, 255, 255, 255, 255]] {
            assert!(NativeFields(bad).ints().is_none());
            assert!(NativeFields(bad).flags().is_none());
        }
        let mut fields = NativeFields(&[1, 0, 0, 0, 1, 2, 3]);
        assert_eq!(fields.count(4), None);
    }
}
