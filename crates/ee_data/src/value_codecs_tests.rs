//! `value_codecs.rs`'s tests over a byte buffer (moved from ee_render's `geval/values_tests.rs`): the codecs stop at
//! the first error.

use super::*;
use ee_base::fs::field_io::BufferIo;

fn sample() -> GeTransformation {
    let mut t = GeTransformation::IDENTITY;
    for (i, row) in t.m.iter_mut().enumerate() {
        for (j, e) in row.iter_mut().enumerate() {
            *e = (i * 4 + j) as f32 * 0.5 - 3.0;
        }
    }
    t.m[1][2] = -0.0;
    t.m[2][1] = f32::from_bits(0x7fc0_1234);
    t
}

fn bits(t: &GeTransformation) -> Vec<u32> {
    t.m.iter().flatten().map(|e| e.to_bits()).collect()
}

#[test]
fn a_transformation_saves_row_by_row_and_a_short_file_fails() {
    let s = sample();
    let mut out = BufferIo::writer();
    assert_eq!(transform_write(&s, &mut out), Ok(()));
    assert_eq!(out.bytes.len(), 64);
    assert_eq!(&out.bytes[4..8], &s.m[0][1].to_le_bytes());
    let back = transform_read(&mut BufferIo::reader(out.bytes.clone())).unwrap();
    assert_eq!(bits(&back), bits(&s));
    // 5 floats and a half
    assert_eq!(transform_read(&mut BufferIo::reader(out.bytes[..22].to_vec())), Err(Error::EndOfFile));
    // a write refused at the third float stops there
    let mut limited = BufferIo { write_limit: 10, ..BufferIo::writer() };
    assert_eq!(transform_write(&s, &mut limited), Err(Error::Failed));
    assert_eq!(limited.bytes.len(), 8);
}

#[test]
fn the_fields_go_in_the_order_given_and_stop_at_the_first_error() {
    // GERectangle: left, top, right, bottom (not its member order)
    let mut out = BufferIo::writer();
    assert_eq!(write_fields(&mut out, &[20.0, 10.0, 30.0, 40.0]), Ok(()));
    assert_eq!(&out.bytes[0..4], &20.0f32.to_le_bytes());
    assert_eq!(read_fields::<4>(&mut BufferIo::reader(out.bytes.clone())), Ok([20.0, 10.0, 30.0, 40.0]));
    let mut short = BufferIo::reader(out.bytes[..9].to_vec());
    assert_eq!(read_fields::<4>(&mut short), Err(Error::EndOfFile));
}

#[test]
fn a_failed_texture_coordinate_sets_the_position_back() {
    let mut io = BufferIo::reader(vec![0; 6]);
    io.position = 2;
    assert_eq!(read_fields_restoring::<2>(&mut io), Err(Error::EndOfFile));
    assert_eq!(io.position, 2);
    // without the restore the position stays after the read field
    assert_eq!(read_fields::<2>(&mut io), Err(Error::EndOfFile));
    assert_eq!(io.position, 6);
}
