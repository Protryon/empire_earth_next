//! Save/load codecs for the engine's math value types (`GETransformation`, `GE3DPoint`, `GEOrientation`,
//! `GERectangle`, `GEColor`) over `FieldIo` and the files. A load returns the value, or the first error with no
//! value (the original kept the fields read before the error; no caller used them).

use ee_base::fs::field_io::{FieldIo, FileFieldIo};
use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, GeRectangle, GeTransformation};

/// `GETransformation::Load(FSFile&)`: the sixteen elements row by row through the file's own float reads.
pub fn transform_read(io: &mut impl FieldIo) -> Result<GeTransformation> {
    let m: [f32; 16] = read_fields(io)?;
    Ok(GeTransformation { m: std::array::from_fn(|row| std::array::from_fn(|column| m[row * 4 + column])) })
}

/// `GETransformation::Save(FSFile&)`: as the load, stopping at the first error.
pub fn transform_write(t: &GeTransformation, io: &mut impl FieldIo) -> Result<()> {
    write_fields(io, t.m.as_flattened())
}

/// [`transform_read`] over a file.
pub fn transform_load(file: &mut (impl FileIo + ?Sized)) -> Result<GeTransformation> {
    transform_read(&mut FileFieldIo(file))
}

/// [`transform_write`] over a file.
pub fn transform_save(t: &GeTransformation, file: &mut (impl FileIo + ?Sized)) -> Result<()> {
    transform_write(t, &mut FileFieldIo(file))
}

/// The value types' fields through the file's own float reads, in the order the caller gives them.
pub fn read_fields<const N: usize>(io: &mut impl FieldIo) -> Result<[f32; N]> {
    let mut fields = [0.0; N];
    for field in &mut fields {
        *field = io.read_f32()?;
    }
    Ok(fields)
}

/// [`read_fields`], the position read first (its error returned as is) and set back after a failed field.
pub fn read_fields_restoring<const N: usize>(io: &mut impl FieldIo) -> Result<[f32; N]> {
    let position = io.position()?;
    read_fields(io).inspect_err(|_| {
        let _ = io.set_position(position);
    })
}

/// The value types' fields through the file's own float writes, stopping at the first error.
pub fn write_fields(io: &mut impl FieldIo, fields: &[f32]) -> Result<()> {
    fields.iter().try_for_each(|&field| io.write_f32(field))
}

/// `GetIsOpen()` (false: `kErrorNotOpen`), asked by every codec here but `GEColor`'s.
fn require_open(file: &(impl FileIo + ?Sized)) -> Result<()> {
    if file.is_open() {
        Ok(())
    } else {
        Err(Error::NotOpen)
    }
}

/// `GE3DPoint::Load(F&)`: x, y, z; `kErrorNotOpen` when the file is not open.
pub fn point_3d_load(file: &mut (impl FileIo + ?Sized)) -> Result<Ge3DPoint> {
    require_open(file)?;
    let [x, y, z] = read_fields(&mut FileFieldIo(file))?;
    Ok(Ge3DPoint { x, y, z })
}

/// `GE3DPoint::Save(F&)`: as the load.
pub fn point_3d_save(v: &Ge3DPoint, file: &mut (impl FileIo + ?Sized)) -> Result<()> {
    require_open(file)?;
    write_fields(&mut FileFieldIo(file), &[v.x, v.y, v.z])
}

/// `GEOrientation::Load(F&)`: yaw, pitch, roll; `kErrorNotOpen` when the file is not open.
pub fn orientation_load(file: &mut (impl FileIo + ?Sized)) -> Result<GeOrientation> {
    require_open(file)?;
    let [yaw, pitch, roll] = read_fields(&mut FileFieldIo(file))?;
    Ok(GeOrientation { yaw, pitch, roll })
}

/// `GEOrientation::Save(F&)`: as the load.
pub fn orientation_save(v: &GeOrientation, file: &mut (impl FileIo + ?Sized)) -> Result<()> {
    require_open(file)?;
    write_fields(&mut FileFieldIo(file), &[v.yaw, v.pitch, v.roll])
}

/// `GERectangle::Load(F&)`: left, top, right, bottom; `kErrorNotOpen` when the file is not open.
pub fn rect_load(file: &mut (impl FileIo + ?Sized)) -> Result<GeRectangle> {
    require_open(file)?;
    let [left, top, right, bottom] = read_fields(&mut FileFieldIo(file))?;
    Ok(GeRectangle { left, top, right, bottom })
}

/// `GERectangle::Save(F&)`: as the load.
pub fn rect_save(v: &GeRectangle, file: &mut (impl FileIo + ?Sized)) -> Result<()> {
    require_open(file)?;
    write_fields(&mut FileFieldIo(file), &[v.left, v.top, v.right, v.bottom])
}

/// `GEColor::Load(F&)`: red, green, blue (it does not ask whether the file is open).
pub fn color_load(file: &mut (impl FileIo + ?Sized)) -> Result<GeColor> {
    let [red, green, blue] = read_fields(&mut FileFieldIo(file))?;
    Ok(GeColor { red, green, blue })
}

/// `GEColor::Save(F&)`: as the load.
pub fn color_save(c: &GeColor, file: &mut (impl FileIo + ?Sized)) -> Result<()> {
    write_fields(&mut FileFieldIo(file), &[c.red, c.green, c.blue])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::fs::{FsFile, FsWrite};

    #[derive(Default)]
    struct MemIo {
        floats: Vec<f32>,
        cursor: usize,
        fail_at: Option<usize>,
        pos: i32,
    }

    impl FieldIo for MemIo {
        fn read_u8(&mut self) -> Result<u8> {
            unreachable!()
        }
        fn read_u16(&mut self) -> Result<u16> {
            unreachable!()
        }
        fn read_u32(&mut self) -> Result<u32> {
            unreachable!()
        }
        fn write_u8(&mut self, _: u8) -> Result<()> {
            unreachable!()
        }
        fn write_u16(&mut self, _: u16) -> Result<()> {
            unreachable!()
        }
        fn write_u32(&mut self, _: u32) -> Result<()> {
            unreachable!()
        }
        fn read_bytes(&mut self, _: &mut [u8]) -> Result<usize> {
            unreachable!()
        }
        fn write_bytes(&mut self, _: &[u8]) -> Result<usize> {
            unreachable!()
        }
        fn read_f32(&mut self) -> Result<f32> {
            if self.fail_at == Some(self.cursor) {
                return Err(Error::Failed);
            }
            self.cursor += 1;
            Ok(self.floats[self.cursor - 1])
        }
        fn write_f32(&mut self, value: f32) -> Result<()> {
            if self.fail_at == Some(self.floats.len()) {
                return Err(Error::NoMoreFiles);
            }
            self.floats.push(value);
            Ok(())
        }
        fn position(&mut self) -> Result<i32> {
            Ok(self.pos)
        }
        fn set_position(&mut self, position: i32) -> Result<()> {
            self.pos = position;
            Ok(())
        }
    }

    /// A file that is not open: nothing may be read or written.
    struct Closed;

    impl FsFile for Closed {
        fn read_bytes(&mut self, _: &mut [u8]) -> Result<usize> {
            unreachable!()
        }
        fn is_open(&self) -> bool {
            false
        }
    }
    impl FsWrite for Closed {
        fn write_bytes(&mut self, _: &[u8]) -> Result<usize> {
            unreachable!()
        }
    }

    #[test]
    fn transform_io_round_trip() {
        let mut t = GeTransformation::IDENTITY;
        t.m[0][3] = 42.5;
        t.m[2][1] = -3.25;
        let mut io = MemIo::default();
        assert_eq!(transform_write(&t, &mut io), Ok(()));
        assert_eq!(io.floats.len(), 16);
        assert_eq!(transform_read(&mut io), Ok(t));
    }

    #[test]
    fn a_closed_file_is_not_open_but_a_colour_does_not_ask() {
        assert_eq!(point_3d_load(&mut Closed), Err(Error::NotOpen));
        assert_eq!(orientation_save(&GeOrientation::default(), &mut Closed), Err(Error::NotOpen));
        assert_eq!(rect_load(&mut Closed), Err(Error::NotOpen));
    }

    #[test]
    fn a_restoring_read_sets_the_position_back_after_a_failed_field() {
        let mut io = MemIo { floats: vec![1.0, 2.0, 3.0], fail_at: Some(1), pos: 55, ..Default::default() };
        assert_eq!(read_fields_restoring::<2>(&mut io), Err(Error::Failed));
        assert_eq!(io.pos, 55);
    }
}

#[cfg(test)]
#[path = "value_codecs_tests.rs"]
mod buffer_tests;
