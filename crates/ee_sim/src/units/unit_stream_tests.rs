//! Record file fields alongside the existing section logs. Negative tags
//! distinguish primitive reads and writes from calls to the remaining sections.
use super::EeUnitsUnitSaveIo;
use crate::units::save_prim::Primitive;
pub(crate) const READ_U32: i32 = -1;
pub(crate) const READ_I32: i32 = -2;
pub(crate) const READ_F32: i32 = -3;
pub(crate) const READ_BOOL: i32 = -4;
pub(crate) const READ_U16: i32 = -5;
pub(crate) const WRITE_U32: i32 = -6;
pub(crate) const WRITE_I32: i32 = -7;
pub(crate) const WRITE_F32: i32 = -8;
pub(crate) const WRITE_BOOL: i32 = -9;
pub(crate) const WRITE_U16: i32 = -10;
pub(crate) fn is_read(tag: i32) -> bool {
    (READ_U16..=READ_U32).contains(&tag)
}
pub(crate) fn is_write(tag: i32) -> bool {
    (WRITE_U16..=WRITE_U32).contains(&tag)
}

pub(crate) fn record(field: Primitive<'_>, mut f: impl FnMut(i32, &mut EeUnitsUnitSaveIo) -> i32) -> i32 {
    use Primitive::*;
    let mut io = EeUnitsUnitSaveIo::default();
    let tag = match &field {
        ReadU32(v) => {
            io.i = i64::from(**v);
            READ_U32
        }
        ReadI32(v) => {
            io.i = i64::from(**v);
            READ_I32
        }
        ReadF32(v) => {
            io.f = **v;
            READ_F32
        }
        ReadU16(v) => {
            io.i = i64::from(**v);
            READ_U16
        }
        ReadBool(v) => {
            io.b = u8::from(**v);
            READ_BOOL
        }
        WriteU32(v) => {
            io.i = i64::from(*v);
            WRITE_U32
        }
        WriteI32(v) => {
            io.i = i64::from(*v);
            WRITE_I32
        }
        WriteU16(v) => {
            io.i = i64::from(*v);
            WRITE_U16
        }
        WriteBool(v) => {
            io.b = u8::from(*v);
            WRITE_BOOL
        }
        WriteF32(v) => {
            io.f = *v;
            WRITE_F32
        }
    };
    let status = f(tag, &mut io);
    match field {
        ReadU32(v) => *v = io.i as u32,
        ReadI32(v) => *v = io.i as i32,
        ReadU16(v) => *v = io.i as u16,
        ReadF32(v) => *v = io.f,
        ReadBool(v) => *v = io.b != 0,
        _ => {}
    }
    status
}
