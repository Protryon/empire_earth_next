//! Scalar effect archive I/O shared by the simulation and renderer.
use super::{field_io::FileFieldIo, FileIo, ResultCode};

/// An `FSFile` as the typed reads and writes the effects make (each returns the C++'s `long`; 0: done).
pub trait EffectFile {
    fn is_open(&mut self) -> bool;
    fn read_u32(&mut self, v: &mut u32) -> i32;
    fn read_i32(&mut self, v: &mut i32) -> i32;
    fn read_f32(&mut self, v: &mut f32) -> i32;
    fn read_bool(&mut self, v: &mut bool) -> i32;
    fn write_u32(&mut self, v: u32) -> i32;
    fn write_i32(&mut self, v: i32) -> i32;
    fn write_f32(&mut self, v: f32) -> i32;
    fn write_bool(&mut self, v: bool) -> i32;
}

impl<F: FileIo> EffectFile for FileFieldIo<F> {
    fn is_open(&mut self) -> bool {
        self.0.is_open()
    }
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        self.0.read_u32().store_in(v)
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        self.0.read_i32().store_in(v)
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        self.0.read_f32().store_in(v)
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        self.0.read_bool().store_in(v)
    }
    fn write_u32(&mut self, v: u32) -> i32 {
        self.0.write_u32(v).code()
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        self.0.write_i32(v).code()
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        self.0.write_f32(v).code()
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.0.write_bool(v).code()
    }
}
