//! Test seams for bodies moved from the C++: a body is generic over a trait of the calls it makes on the objects
//! around it, so that a unit test runs it against a recording fake instead of the live game.
//!
//! [`seam!`](crate::seam) makes from one list of `fn name(args) -> ret = path::to::function;` lines the trait, its
//! implementation on [`Live`] (each call forwards to the named Rust function; absent from a test binary) and its
//! implementation on [`Fake`], which logs every call and answers from per-call queues, so that a unit test asserts
//! the calls a body makes, in order.

use std::collections::BTreeMap;
use std::fmt;

/// A call's argument as the fake sees it: logged with `Debug`; an [`Out`] also gets the call's next out value.
pub trait FakeArg: fmt::Debug + Sized {
    /// The fake's part of the call (an out argument gets the call's next out value).
    fn fake(self, _name: &'static str, _fake: &mut Fake) {}
}

macro_rules! plain_args {
    ($($t:ty),*) => { $(impl FakeArg for $t {})* };
}
plain_args!(u8, u16, u32, i8, i16, i32, u64, i64, usize, isize, f32, f64, bool);

impl<T> FakeArg for *const T {}
impl<T> FakeArg for *mut T {}
impl FakeArg for &core::ffi::CStr {}
impl FakeArg for crate::math::types::GeRectangle {}

/// An out argument (`T*` / `T&` of the original call): the fake writes the call's next out value into it.
pub struct Out<'a, T>(pub &'a mut T);

impl<T> fmt::Debug for Out<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("out")
    }
}

impl<'a, T> Out<'a, T> {
    pub fn of(out: &'a mut T) -> Self {
        Out(out)
    }
}

/// A value the fake can answer or write through an [`Out`].
pub trait FromFake {
    fn from_fake(v: i64) -> Self;
}
macro_rules! from_fake {
    ($($t:ty),*) => { $(impl FromFake for $t { fn from_fake(v: i64) -> Self { v as $t } })* };
}
from_fake!(u8, u16, u32, i8, i16, i32, u64, i64, usize, isize, f32, f64);
impl FromFake for bool {
    fn from_fake(v: i64) -> Self {
        v != 0
    }
}
impl FromFake for () {
    fn from_fake(_: i64) -> Self {}
}
impl<T> FromFake for Option<T> {
    fn from_fake(_: i64) -> Self {
        None
    }
}
impl<T> FromFake for *mut T {
    fn from_fake(v: i64) -> Self {
        std::ptr::without_provenance_mut(v as usize)
    }
}
impl<T> FromFake for *const T {
    fn from_fake(v: i64) -> Self {
        std::ptr::without_provenance(v as usize)
    }
}

impl<T: FromFake> FakeArg for Out<'_, T> {
    fn fake(self, name: &'static str, fake: &mut Fake) {
        let v = fake.outs.get_mut(name).and_then(|q| if q.is_empty() { None } else { Some(q.remove(0)) });
        *self.0 = T::from_fake(v.unwrap_or(0));
    }
}

/// The recording fake: every call logged as `name(args)`; answers and out values from per-call queues (0 once a
/// queue is empty).
#[derive(Default)]
pub struct Fake {
    pub log: Vec<String>,
    pub answers: BTreeMap<&'static str, Vec<i64>>,
    pub outs: BTreeMap<&'static str, Vec<i64>>,
}

impl Fake {
    /// The call `name` answers `values`, one per call.
    pub fn answer(&mut self, name: &'static str, values: &[i64]) -> &mut Self {
        self.answers.entry(name).or_default().extend_from_slice(values);
        self
    }
    /// The call `name`'s out value is `value` (one per call).
    pub fn out(&mut self, name: &'static str, value: i64) -> &mut Self {
        self.outs.entry(name).or_default().push(value);
        self
    }
    /// The next answer of `name` (0 once its queue is empty).
    pub fn next(&mut self, name: &'static str) -> i64 {
        match self.answers.get_mut(name) {
            Some(q) if !q.is_empty() => q.remove(0),
            _ => 0,
        }
    }
    /// The log, each call on its own line.
    pub fn calls(&self) -> String {
        self.log.join("\n")
    }
    /// The calls of the log whose name is `name`.
    pub fn count(&self, name: &str) -> usize {
        self.log.iter().filter(|c| c.split('(').next() == Some(name)).count()
    }
}

/// The live implementation of a [`seam!`](crate::seam) trait: each call forwards to its Rust function.
pub struct Live;

/// `seam! { trait Name; fn name(args) -> ret = path::to::function; ... }`: the trait `Name`, its implementation on
/// [`Live`] (`#[cfg(not(test))]` in the invoking crate), which calls each function (a path of two or more segments,
/// resolved where the macro is invoked) with the same arguments, and on [`Fake`] (`#[cfg(test)]`), which records it.
#[macro_export]
macro_rules! seam {
    (trait $trait:ident; $( fn $name:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)? = $($path:ident)::+ ; )*) => {
        /// The calls a moved body makes.
        #[allow(clippy::too_many_arguments, dead_code)]
        pub trait $trait {
            $( fn $name(&mut self, $($arg: $ty),*) $(-> $ret)?; )*
        }

        #[cfg(not(test))]
        #[allow(clippy::too_many_arguments)]
        impl $trait for $crate::seam::Live {
            $( fn $name(&mut self, $($arg: $ty),*) $(-> $ret)? {
                $($path)::+($($arg),*)
            } )*
        }

        #[cfg(test)]
        #[allow(clippy::too_many_arguments, clippy::unused_unit)]
        impl $trait for $crate::seam::Fake {
            $( fn $name(&mut self, $($arg: $ty),*) $(-> $ret)? {
                let args: Vec<String> = vec![$(format!("{:?}", $arg)),*];
                $( $crate::seam::FakeArg::fake($arg, stringify!($name), self); )*
                self.log.push(format!("{}({})", stringify!($name), args.join(", ")));
                let v = self.next(stringify!($name));
                $crate::seam::FromFake::from_fake(v)
            } )*
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(dead_code)]
    mod live {
        pub fn open(_file: usize, _mode: u32) -> i32 {
            0
        }
        pub fn size(_file: usize, out: super::Out<u32>) {
            *out.0 = 1;
        }
        pub fn close(_file: usize) {}
    }

    crate::seam! {
        trait Demo;
        fn open(file: usize, mode: u32) -> i32 = live::open;
        fn size(file: usize, out: Out<u32>) = live::size;
        fn close(file: usize) = live::close;
    }

    fn body<C: Demo>(c: &mut C, file: usize) -> u32 {
        if c.open(file, 1) != 0 {
            return 0;
        }
        let mut n = 0u32;
        c.size(file, Out::of(&mut n));
        c.close(file);
        n
    }

    #[test]
    fn the_fake_logs_answers_and_writes_outs() {
        let mut f = Fake::default();
        f.out("size", 42);
        assert_eq!(body(&mut f, 7), 42);
        assert_eq!(f.calls(), "open(7, 1)\nsize(7, out)\nclose(7)");
        let mut g = Fake::default();
        g.answer("open", &[5]);
        assert_eq!(body(&mut g, 3), 0);
        assert_eq!(g.calls(), "open(3, 1)");
        assert_eq!(g.count("open"), 1);
    }
}
